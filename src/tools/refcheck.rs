//! RV.27: the stage-by-stage diagnostic harness for one native certificate.
//!
//! [`diagnose`] reads a single certificate file and reports every acceptance stage
//! independently, in production order, so a compatibility gap is discovered by
//! execution instead of by review. It is a diagnostic tool: the verdict that
//! matters is still [`crate::native::check`]. **Not on the verdict path.**
//!
//! The stages are
//!
//! 1. [`Stage::Read`] — the exact bytes, their length and whole-file SHA-256;
//! 2. [`Stage::Parse`] — [`Certificate::parse`];
//! 3. [`Stage::Digests`] — every blob's recomputed digest and payload length
//!    against the declared values, one row per blob;
//! 4. [`Stage::Cnf`] — [`Cnf::parse_dimacs`] on the CNF blob;
//! 5. [`Stage::Encoding`] — the step's conclusion re-bit-blasted in-process and
//!    compared byte for byte with the decoded CNF;
//! 6. [`Stage::LratGrammar`] — [`crate::native::lrat::check`], whose single pass
//!    parses **and** replays. Its time is therefore labelled `parse+replay`, not
//!    grammar-only (RV.34), and when a logical refusal stops the pass, grammar is
//!    reported as accepted only *through the point of refusal* (RV.36);
//! 7. [`Stage::LratAccept`] — the logical verdict;
//! 8. [`Stage::Root`] — the theorem step exists, is one of the checked bitblast
//!    steps (statement binding), and returns its own conclusion;
//! 9. [`Stage::Result`] — the proposition and its digest.
//!
//! Stages 4–7 are attributed to every bitblast step id independently
//! ([`StageResult::step_id`], RV.35), not only to one located step. A stage after
//! a refusal is [`Outcome::NotAttempted`]; its detail names the stage that
//! stopped the pipeline. Each stage has exactly one outcome per step, so invalid
//! UTF-8 is a single `parse` refusal and is never also skipped (RV.33).
//!
//! ## The one re-attribution, stated explicitly
//!
//! The strict container parser verifies blob identity inline: a certificate whose
//! declared blob digest or length does not name its bytes is refused by
//! [`Certificate::parse`] itself (`R-N33`/`R-N34`), before any later stage can
//! run. The harness still reports that refusal at [`Stage::Digests`], because that
//! is what the refusal *is*. To keep the parse verdict honest, the text is
//! re-parsed with the declared blob digests and lengths normalised to the
//! recomputed values: only if that repaired text parses is [`Stage::Parse`]
//! reported `Ok` (the grammar was accepted; identity is the digests stage's
//! concern). If a structural error remains after repair, it is reported at
//! [`Stage::Parse`]. See [`is_identity_refusal`].
//!
//! ## `--rehash` support
//!
//! [`rehash_lrat`] performs the malicious-evidence control: it changes one
//! antecedent of the empty-clause derivation to a different existing clause id
//! that is not unit under the empty assignment, then recomputes the LRAT blob
//! digest and the step's declared digest and re-renders the certificate. The
//! result is self-consistent bytes; every sound checker must refuse it at the
//! logical stage, not at the digest stage.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::native::logic::decode_hex;
use crate::native::lrat::{self, LratError};
use crate::native::{
    bitblast_controlled, blob_digest, check_controlled, Blob, BlobKind, Certificate, Cnf,
    Controlled, Error, Rule, Step,
};
use crate::tools::sha256;
use crate::Digest;

// ---------------------------------------------------------------------------
// Stages and outcomes
// ---------------------------------------------------------------------------

/// One acceptance stage, in production order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Read,
    Parse,
    Digests,
    Cnf,
    Encoding,
    LratGrammar,
    LratAccept,
    Root,
    Result,
}

impl Stage {
    /// Every stage, in order. [`diagnose`] records exactly these.
    pub const ALL: [Stage; 9] = [
        Stage::Read,
        Stage::Parse,
        Stage::Digests,
        Stage::Cnf,
        Stage::Encoding,
        Stage::LratGrammar,
        Stage::LratAccept,
        Stage::Root,
        Stage::Result,
    ];

    /// The stable table name of the stage (`lrat_grammar`, `lrat_accept`, …).
    pub fn name(self) -> &'static str {
        match self {
            Stage::Read => "read",
            Stage::Parse => "parse",
            Stage::Digests => "digests",
            Stage::Cnf => "cnf",
            Stage::Encoding => "encoding",
            Stage::LratGrammar => "lrat_grammar",
            Stage::LratAccept => "lrat_accept",
            Stage::Root => "root",
            Stage::Result => "result",
        }
    }

    /// What the recorded elapsed time actually measures (RV.34).
    ///
    /// [`Stage::LratGrammar`] runs the single-pass [`lrat::check`], which parses
    /// and replays in one walk: its time is **parse+replay**, not grammar alone.
    /// Every other stage times one operation and is labelled `wall`.
    pub fn measurement(self) -> &'static str {
        match self {
            Stage::LratGrammar => "parse+replay",
            _ => "wall",
        }
    }

    /// Stages whose result is attributed to one bitblast step (RV.35).
    pub fn is_per_step(self) -> bool {
        matches!(
            self,
            Stage::Cnf | Stage::Encoding | Stage::LratGrammar | Stage::LratAccept
        )
    }
}

/// The independent outcome of one stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The stage ran and accepted its input.
    Ok,
    /// The stage ran and refused its input, for the stated reason.
    Refused(String),
    /// The stage was cooperatively interrupted inside a long operation at a
    /// bounded checkpoint. This is neither acceptance nor refusal: no verdict
    /// about the stage's input is implied.
    Interrupted(String),
    /// The stage did not run because an earlier stage refused or execution was
    /// interrupted.
    NotAttempted,
}

impl Outcome {
    /// Short label for the fixed-width table.
    pub fn label(&self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Refused(_) => "refused",
            Outcome::Interrupted(_) => "interrupted",
            Outcome::NotAttempted => "not attempted",
        }
    }

    /// Whether the stage accepted.
    pub fn is_ok(&self) -> bool {
        matches!(self, Outcome::Ok)
    }

    /// The refusal reason, when the stage refused.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Outcome::Refused(reason) => Some(reason),
            _ => None,
        }
    }

    /// Whether the stage was interrupted inside a checkpointed operation.
    pub fn is_interrupted(&self) -> bool {
        matches!(self, Outcome::Interrupted(_))
    }
}

/// One stage's recorded result.
#[derive(Clone, Debug)]
pub struct StageResult {
    pub stage: Stage,
    /// The bitblast step this result is attributed to (RV.35), for the
    /// per-step stages [`Stage::Cnf`], [`Stage::Encoding`],
    /// [`Stage::LratGrammar`] and [`Stage::LratAccept`]. `None` for the
    /// certificate-wide stages.
    pub step_id: Option<u32>,
    pub outcome: Outcome,
    pub detail: String,
    pub elapsed: Duration,
}

impl StageResult {
    /// Elapsed wall time of the stage, in milliseconds.
    pub fn millis(&self) -> f64 {
        self.elapsed.as_secs_f64() * 1000.0
    }
}

/// One blob's identity check, reported separately as stage 3 requires.
#[derive(Clone, Debug)]
pub struct BlobCheck {
    /// `cnf` or `lrat`.
    pub kind: String,
    /// The digest the certificate declares.
    pub declared_digest: String,
    /// The digest recomputed from the payload (`""` if the hex is invalid).
    pub computed_digest: String,
    /// The length the certificate declares.
    pub declared_len: usize,
    /// The decoded payload length.
    pub actual_len: usize,
    /// Declared digest equals the recomputed digest.
    pub digest_ok: bool,
    /// Declared length equals the decoded payload length.
    pub length_ok: bool,
    /// Why the payload could not be decoded as lowercase hex, if it could not.
    pub decode_error: Option<String>,
}

impl BlobCheck {
    /// Both identity checks passed and the payload decoded.
    pub fn ok(&self) -> bool {
        self.decode_error.is_none() && self.digest_ok && self.length_ok
    }

    /// A one-line explanation of the first failed check.
    pub fn failure(&self) -> String {
        match &self.decode_error {
            Some(error) => format!("blob {}: payload is not canonical hex: {error}", self.kind),
            None if !self.digest_ok => format!(
                "blob {}: declared digest {} but recomputed {}",
                self.kind, self.declared_digest, self.computed_digest
            ),
            None => format!(
                "blob {}: declared length {} but payload is {} bytes",
                self.kind, self.declared_len, self.actual_len
            ),
        }
    }
}

/// The complete diagnostic report for one certificate file.
#[derive(Clone, Debug)]
pub struct Report {
    /// The certificate file the report is about.
    pub path: PathBuf,
    /// Bytes read (0 when reading failed).
    pub file_len: usize,
    /// Lowercase SHA-256 of the whole file (`None` when reading failed).
    pub file_digest: Option<String>,
    /// Exactly [`Stage::ALL`], one result each, in order.
    pub stages: Vec<StageResult>,
    /// One row per `blob` record found in the certificate text.
    pub blobs: Vec<BlobCheck>,
    /// Number of `<id> d <ids> 0` annotated-deletion records in the LRAT payload.
    pub annotated_deletions: Option<usize>,
    /// The proposition returned by the root step, when the result stage ran.
    pub proposition: Option<String>,
    /// The proposition's digest, when the result stage ran.
    pub proposition_digest: Option<String>,
}

impl Report {
    /// The recorded result for `stage`.
    ///
    /// # Panics
    ///
    /// Panics if `stage` was not recorded, which cannot happen for a report
    /// returned by [`diagnose`].
    pub fn stage(&self, stage: Stage) -> &StageResult {
        self.stages
            .iter()
            .find(|result| result.stage == stage)
            .expect("diagnose records every stage")
    }

    /// The outcome of `stage`.
    pub fn outcome(&self, stage: Stage) -> &Outcome {
        &self.stage(stage).outcome
    }

    /// True only when every stage accepted.
    pub fn accepted(&self) -> bool {
        self.stages.iter().all(|result| result.outcome.is_ok())
    }

    /// `ACCEPTED`, `REFUSED AT <stage>`, `INTERRUPTED AT <stage>`, or
    /// `INCOMPLETE` if no stage refused or was interrupted but some stage did
    /// not run (defensive; unreachable for [`diagnose`] output).
    pub fn verdict(&self) -> String {
        if self.accepted() {
            return "ACCEPTED".to_string();
        }
        if let Some(result) = self
            .stages
            .iter()
            .find(|result| matches!(result.outcome, Outcome::Refused(_)))
        {
            return format!("REFUSED AT {}", result.stage.name());
        }
        if let Some(result) = self
            .stages
            .iter()
            .find(|result| matches!(result.outcome, Outcome::Interrupted(_)))
        {
            return format!("INTERRUPTED AT {}", result.stage.name());
        }
        "INCOMPLETE".to_string()
    }
}

// ---------------------------------------------------------------------------
// diagnose
// ---------------------------------------------------------------------------

/// Diagnose one certificate file, stage by stage.
pub fn diagnose(path: &Path) -> Report {
    diagnose_with_control(path, |_| true)
}

/// Diagnose one certificate file with a live observer after every recorded
/// stage result. Returning `false` from the observer requests a stop at the
/// next consistent stage boundary: remaining stages are recorded as
/// `NotAttempted` with an `interrupted at consistent boundary` detail. This is
/// the observability hook used by the Rust CLI; it does not change the
/// acceptance logic of [`diagnose`] (which always returns `true`).
pub fn diagnose_with_control<F>(path: &Path, observer: F) -> Report
where
    F: FnMut(&StageResult) -> bool,
{
    diagnose_with_control_and_cancel(path, observer, || false)
}

/// Diagnose one certificate file with a live observer and a cooperative
/// cancellation probe.
///
/// The observer still requests a stop at stage boundaries. In addition,
/// `cancelled` is sampled at bounded checkpoints inside the long native stages
/// (CNF parse/canonical render, bit-blast encoding, LRAT parse+replay and the
/// root `native::check` replay). When it fires, the in-progress stage is
/// recorded as [`Outcome::Interrupted`] (never `Ok` or `Refused`), remaining
/// stages are recorded `NotAttempted` with an interrupted detail, and the
/// report is never accepted. Semantics are unchanged when `cancelled` returns
/// false (the pure [`diagnose`] path passes `|| false`).
pub fn diagnose_with_control_and_cancel<F, C>(path: &Path, mut observer: F, cancelled: C) -> Report
where
    F: FnMut(&StageResult) -> bool,
    C: Fn() -> bool,
{
    diagnose_inner(path, &mut observer, &cancelled)
}

struct StageSink<'a> {
    stages: Vec<StageResult>,
    observer: &'a mut dyn FnMut(&StageResult) -> bool,
    cancelled: bool,
}

impl<'a> StageSink<'a> {
    fn new(observer: &'a mut dyn FnMut(&StageResult) -> bool) -> Self {
        StageSink {
            stages: Vec::with_capacity(Stage::ALL.len()),
            observer,
            cancelled: false,
        }
    }

    fn push(&mut self, result: StageResult) {
        let cancelled = self.cancelled;
        self.stages.push(result);
        if !cancelled {
            let result = self.stages.last().expect("just pushed");
            if !(self.observer)(result) {
                self.cancelled = true;
            }
        }
    }
}

fn diagnose_inner(
    path: &Path,
    observer: &mut dyn FnMut(&StageResult) -> bool,
    cancelled: &dyn Fn() -> bool,
) -> Report {
    let mut sink = StageSink::new(observer);
    let mut blobs: Vec<BlobCheck> = Vec::new();
    let mut annotated_deletions: Option<usize> = None;
    let mut proposition: Option<String> = None;
    let mut proposition_digest: Option<String> = None;
    let mut blocked: Option<Stage> = None;

    // ---- 1. read ----------------------------------------------------------
    let start = Instant::now();
    let mut file_len = 0usize;
    let mut file_digest: Option<String> = None;
    let mut bytes: Option<Vec<u8>> = None;
    match fs::read(path) {
        Ok(payload) => {
            file_len = payload.len();
            let digest = sha256::hex(&payload);
            file_digest = Some(digest.clone());
            record(
                &mut sink,
                Stage::Read,
                Outcome::Ok,
                format!("{file_len} bytes sha256={digest}"),
                start,
            );
            bytes = Some(payload);
        }
        Err(error) => {
            let detail = format!("cannot read {}: {error}", path.display());
            record(
                &mut sink,
                Stage::Read,
                Outcome::Refused(detail.clone()),
                detail,
                start,
            );
            blocked = Some(Stage::Read);
        }
    }

    // ---- 2. parse ---------------------------------------------------------
    // Invalid UTF-8 is a parse refusal and is recorded exactly once here. It
    // must not also be skipped as if an earlier stage had blocked, which is the
    // double-`parse` defect RV.33.
    let mut text: Option<&str> = None;
    let mut parsed: Option<Certificate> = None;
    if sink.cancelled && blocked.is_none() {
        skip_interrupted(
            &mut sink,
            Stage::Parse,
            "not attempted: interrupted at consistent boundary after read",
        );
    } else if let Some(prior) = blocked {
        skip(&mut sink, Stage::Parse, prior);
    } else {
        let raw = bytes.as_deref().expect("the read stage accepted");
        let start = Instant::now();
        match std::str::from_utf8(raw) {
            Err(error) => {
                let detail = format!("certificate is not UTF-8: {error}");
                record(
                    &mut sink,
                    Stage::Parse,
                    Outcome::Refused(detail.clone()),
                    detail,
                    start,
                );
                blocked = Some(Stage::Parse);
            }
            Ok(source) => {
                text = Some(source);
                match Certificate::parse(source) {
                    Ok(certificate) => {
                        let detail = format!(
                            "theorem step {}, {} step(s), {} blob(s)",
                            certificate.theorem_id(),
                            certificate.steps().len(),
                            certificate.blobs().len()
                        );
                        record(&mut sink, Stage::Parse, Outcome::Ok, detail, start);
                        parsed = Some(certificate);
                    }
                    Err(error) if is_identity_refusal(&error) => {
                        match normalize_blob_identity(source) {
                            Some(repaired) => match Certificate::parse(&repaired) {
                                Ok(_) => {
                                    let detail = format!(
                                        "container grammar accepted; blob identity is judged at \
                                         the digests stage ({error})"
                                    );
                                    record(&mut sink, Stage::Parse, Outcome::Ok, detail, start);
                                }
                                Err(structural) => {
                                    let detail = format!(
                                        "malformed after blob identity is repaired: {structural}"
                                    );
                                    record(
                                        &mut sink,
                                        Stage::Parse,
                                        Outcome::Refused(detail.clone()),
                                        detail,
                                        start,
                                    );
                                    blocked = Some(Stage::Parse);
                                }
                            },
                            None => {
                                let detail = format!("{error}");
                                record(
                                    &mut sink,
                                    Stage::Parse,
                                    Outcome::Refused(detail.clone()),
                                    detail,
                                    start,
                                );
                                blocked = Some(Stage::Parse);
                            }
                        }
                    }
                    Err(error) => {
                        let detail = format!("{error}");
                        record(
                            &mut sink,
                            Stage::Parse,
                            Outcome::Refused(detail.clone()),
                            detail,
                            start,
                        );
                        blocked = Some(Stage::Parse);
                    }
                }
            }
        }
    }

    // ---- 3. digests -------------------------------------------------------
    if sink.cancelled && blocked.is_none() {
        skip_interrupted(
            &mut sink,
            Stage::Digests,
            "not attempted: interrupted at consistent boundary after parse",
        );
    } else if let Some(prior) = blocked {
        skip(&mut sink, Stage::Digests, prior);
    } else {
        let source = text.expect("read and UTF-8 decoding succeeded");
        let start = Instant::now();
        blobs = scan_blobs(source);
        let failures: Vec<String> = blobs
            .iter()
            .filter(|blob| !blob.ok())
            .map(BlobCheck::failure)
            .collect();
        if failures.is_empty() {
            let detail = format!(
                "{} blob(s) match their declared digest and length",
                blobs.len()
            );
            record(&mut sink, Stage::Digests, Outcome::Ok, detail, start);
        } else {
            let detail = failures.join("; ");
            record(
                &mut sink,
                Stage::Digests,
                Outcome::Refused(detail.clone()),
                detail,
                start,
            );
            blocked = Some(Stage::Digests);
        }
    }

    // ---- 4-7. per bitblast step: CNF, encoding, LRAT grammar, LRAT accept --
    //
    // Each per-step stage is attributed to the bitblast step id it actually
    // checked (RV.35). Digests are certificate-wide and stay unattributed.
    let mut bitblast_ids: Vec<u32> = Vec::new();
    if sink.cancelled && blocked.is_none() {
        for stage in [
            Stage::Cnf,
            Stage::Encoding,
            Stage::LratGrammar,
            Stage::LratAccept,
        ] {
            skip_interrupted(
                &mut sink,
                stage,
                "not attempted: interrupted at consistent boundary after digests",
            );
        }
    } else if let Some(prior) = blocked {
        for stage in [
            Stage::Cnf,
            Stage::Encoding,
            Stage::LratGrammar,
            Stage::LratAccept,
        ] {
            skip(&mut sink, stage, prior);
        }
    } else {
        let certificate = parsed.as_ref().expect("the parse stage accepted");
        let bitblast_steps: Vec<(u32, Digest, Digest)> = certificate
            .steps()
            .iter()
            .filter_map(|step| match step.rule() {
                Rule::Bitblast { cnf, lrat } => Some((step.id(), *cnf, *lrat)),
                _ => None,
            })
            .collect();
        bitblast_ids = bitblast_steps.iter().map(|(id, _, _)| *id).collect();

        if bitblast_steps.is_empty() {
            let detail = "the certificate has no bitblast step".to_string();
            record(
                &mut sink,
                Stage::Cnf,
                Outcome::Refused(detail.clone()),
                detail,
                Instant::now(),
            );
            blocked = Some(Stage::Cnf);
            for stage in [Stage::Encoding, Stage::LratGrammar, Stage::LratAccept] {
                skip(&mut sink, stage, Stage::Cnf);
            }
        } else {
            for (step_id, cnf_digest, lrat_digest) in &bitblast_steps {
                let step_id = *step_id;
                if sink.cancelled && blocked.is_none() {
                    for stage in [
                        Stage::Cnf,
                        Stage::Encoding,
                        Stage::LratGrammar,
                        Stage::LratAccept,
                    ] {
                        skip_step_interrupted(
                            &mut sink,
                            stage,
                            step_id,
                            "not attempted: interrupted at consistent boundary",
                        );
                    }
                    continue;
                }
                if let Some(prior) = blocked {
                    for stage in [
                        Stage::Cnf,
                        Stage::Encoding,
                        Stage::LratGrammar,
                        Stage::LratAccept,
                    ] {
                        skip_step(&mut sink, stage, step_id, prior);
                    }
                    continue;
                }

                // ---- 4. cnf (step-scoped) ----------------------------------
                let start = Instant::now();
                let parsed_cnf = match certificate.blob(*cnf_digest, BlobKind::Cnf) {
                    Ok(blob) => {
                        let probe = || cancelled();
                        Cnf::parse_dimacs_controlled(blob.bytes(), &probe)
                    }
                    Err(error) => Controlled::Complete(Err(error)),
                };
                let attached = match parsed_cnf {
                    Controlled::Interrupted {
                        checkpoint,
                        progress,
                    } => {
                        let detail = format!(
                            "step {step_id}: interrupted within cnf parse ({checkpoint} after \
                             {progress} unit(s)); no parse verdict"
                        );
                        record_step(
                            &mut sink,
                            Stage::Cnf,
                            step_id,
                            Outcome::Interrupted(detail.clone()),
                            detail,
                            start,
                        );
                        sink.cancelled = true;
                        for stage in [Stage::Encoding, Stage::LratGrammar, Stage::LratAccept] {
                            skip_step_interrupted(
                                &mut sink,
                                stage,
                                step_id,
                                "not attempted: interrupted within cnf",
                            );
                        }
                        continue;
                    }
                    Controlled::Complete(result) => match result {
                        Ok(cnf) => {
                            let detail = format!(
                                "step {step_id}: num_vars={} clause_count={}",
                                cnf.num_vars(),
                                cnf.clauses().len()
                            );
                            record_step(&mut sink, Stage::Cnf, step_id, Outcome::Ok, detail, start);
                            cnf
                        }
                        Err(error) => {
                            let detail = format!("step {step_id}: {error}");
                            record_step(
                                &mut sink,
                                Stage::Cnf,
                                step_id,
                                Outcome::Refused(detail.clone()),
                                detail,
                                start,
                            );
                            blocked = Some(Stage::Cnf);
                            for stage in [Stage::Encoding, Stage::LratGrammar, Stage::LratAccept] {
                                skip_step(&mut sink, stage, step_id, Stage::Cnf);
                            }
                            continue;
                        }
                    },
                };
                if sink.cancelled && blocked.is_none() {
                    for stage in [Stage::Encoding, Stage::LratGrammar, Stage::LratAccept] {
                        skip_step_interrupted(
                            &mut sink,
                            stage,
                            step_id,
                            "not attempted: interrupted at consistent boundary",
                        );
                    }
                    continue;
                }

                // ---- 5. encoding (step-scoped) ------------------------------
                let start = Instant::now();
                let step = certificate.step(step_id).expect("the bitblast step exists");
                let expected = match {
                    let probe = || cancelled();
                    bitblast_controlled(step.conclusion(), &probe)
                } {
                    Controlled::Interrupted {
                        checkpoint,
                        progress,
                    } => {
                        let detail = format!(
                            "step {step_id}: interrupted within re-encode/bitblast ({checkpoint} \
                             after {progress} unit(s)); no encoding verdict"
                        );
                        record_step(
                            &mut sink,
                            Stage::Encoding,
                            step_id,
                            Outcome::Interrupted(detail.clone()),
                            detail,
                            start,
                        );
                        sink.cancelled = true;
                        for stage in [Stage::LratGrammar, Stage::LratAccept] {
                            skip_step_interrupted(
                                &mut sink,
                                stage,
                                step_id,
                                "not attempted: interrupted within encoding",
                            );
                        }
                        continue;
                    }
                    Controlled::Complete(Ok(expected)) => expected,
                    Controlled::Complete(Err(error)) => {
                        let detail = format!("step {step_id}: re-encode failed: {error}");
                        record_step(
                            &mut sink,
                            Stage::Encoding,
                            step_id,
                            Outcome::Refused(detail.clone()),
                            detail,
                            start,
                        );
                        blocked = Some(Stage::Encoding);
                        for stage in [Stage::LratGrammar, Stage::LratAccept] {
                            skip_step(&mut sink, stage, step_id, Stage::Encoding);
                        }
                        continue;
                    }
                };
                if cancelled() {
                    let detail = format!(
                        "step {step_id}: interrupted before CNF comparison; no encoding verdict"
                    );
                    record_step(
                        &mut sink,
                        Stage::Encoding,
                        step_id,
                        Outcome::Interrupted(detail.clone()),
                        detail,
                        start,
                    );
                    sink.cancelled = true;
                    for stage in [Stage::LratGrammar, Stage::LratAccept] {
                        skip_step_interrupted(
                            &mut sink,
                            stage,
                            step_id,
                            "not attempted: interrupted within encoding",
                        );
                    }
                    continue;
                }
                if let Some(detail) = compare_cnf(&attached, &expected) {
                    let detail = format!("step {step_id}: {detail}");
                    record_step(
                        &mut sink,
                        Stage::Encoding,
                        step_id,
                        Outcome::Refused(detail.clone()),
                        detail,
                        start,
                    );
                    blocked = Some(Stage::Encoding);
                    for stage in [Stage::LratGrammar, Stage::LratAccept] {
                        skip_step(&mut sink, stage, step_id, Stage::Encoding);
                    }
                    continue;
                }
                let detail = format!(
                    "step {step_id}: re-encoded canonical DIMACS matches the blob byte for \
                     byte ({} variables, {} clauses)",
                    expected.num_vars(),
                    expected.clauses().len()
                );
                record_step(
                    &mut sink,
                    Stage::Encoding,
                    step_id,
                    Outcome::Ok,
                    detail,
                    start,
                );
                if sink.cancelled && blocked.is_none() {
                    for stage in [Stage::LratGrammar, Stage::LratAccept] {
                        skip_step_interrupted(
                            &mut sink,
                            stage,
                            step_id,
                            "not attempted: interrupted at consistent boundary",
                        );
                    }
                    continue;
                }

                // ---- 6. lrat grammar + replay (one combined pass, RV.34) ----
                let start = Instant::now();
                let payload: &str = match certificate.blob(*lrat_digest, BlobKind::Lrat) {
                    Ok(blob) => match std::str::from_utf8(blob.bytes()) {
                        Ok(payload) => payload,
                        Err(error) => {
                            let detail =
                                format!("step {step_id}: LRAT payload is not UTF-8: {error}");
                            record_step(
                                &mut sink,
                                Stage::LratGrammar,
                                step_id,
                                Outcome::Refused(detail.clone()),
                                detail,
                                start,
                            );
                            blocked = Some(Stage::LratGrammar);
                            skip_step(&mut sink, Stage::LratAccept, step_id, Stage::LratGrammar);
                            continue;
                        }
                    },
                    Err(error) => {
                        let detail = format!("step {step_id}: {error}");
                        record_step(
                            &mut sink,
                            Stage::LratGrammar,
                            step_id,
                            Outcome::Refused(detail.clone()),
                            detail,
                            start,
                        );
                        blocked = Some(Stage::LratGrammar);
                        skip_step(&mut sink, Stage::LratAccept, step_id, Stage::LratGrammar);
                        continue;
                    }
                };
                let annotated = count_annotated_deletions(payload);
                annotated_deletions = Some(annotated);
                let verdict = {
                    let probe = || cancelled();
                    lrat::check_controlled(&expected, payload, &probe)
                };
                let verdict = match verdict {
                    Controlled::Interrupted {
                        checkpoint,
                        progress,
                    } => {
                        let detail = format!(
                            "step {step_id}: interrupted within LRAT parse+replay ({checkpoint} \
                             after {progress} unit(s)); no logical verdict; {annotated} annotated \
                             deletion record(s) counted"
                        );
                        record_step(
                            &mut sink,
                            Stage::LratGrammar,
                            step_id,
                            Outcome::Interrupted(detail.clone()),
                            detail,
                            start,
                        );
                        sink.cancelled = true;
                        skip_step_interrupted(
                            &mut sink,
                            Stage::LratAccept,
                            step_id,
                            "not attempted: interrupted within lrat_grammar",
                        );
                        continue;
                    }
                    Controlled::Complete(result) => result,
                };
                match &verdict {
                    Ok(stats) => {
                        let detail = format!(
                            "step {step_id}: parse+replay accepted to EOF (combined \
                             measurement); {annotated} annotated deletion record(s); {} \
                             addition(s)",
                            stats.additions
                        );
                        record_step(
                            &mut sink,
                            Stage::LratGrammar,
                            step_id,
                            Outcome::Ok,
                            detail,
                            start,
                        );
                    }
                    Err(error) if is_logical_lrat_refusal(error) => {
                        // A logical failure stops the single pass. Grammar is
                        // accepted only *through* that line (RV.36).
                        let line = lrat_refusal_line(error).unwrap_or(0);
                        let detail = format!(
                            "step {step_id}: parse+replay accepted only through line {line} \
                             (combined measurement; a logical refusal stops the scan: {error}); \
                             {annotated} annotated deletion record(s)"
                        );
                        record_step(
                            &mut sink,
                            Stage::LratGrammar,
                            step_id,
                            Outcome::Ok,
                            detail,
                            start,
                        );
                    }
                    Err(error) => {
                        let detail = format!(
                            "step {step_id}: grammatical refusal: {error}; {annotated} \
                             annotated deletion record(s)"
                        );
                        record_step(
                            &mut sink,
                            Stage::LratGrammar,
                            step_id,
                            Outcome::Refused(detail.clone()),
                            detail,
                            start,
                        );
                        blocked = Some(Stage::LratGrammar);
                        skip_step(&mut sink, Stage::LratAccept, step_id, Stage::LratGrammar);
                        continue;
                    }
                }

                if sink.cancelled && blocked.is_none() {
                    skip_step_interrupted(
                        &mut sink,
                        Stage::LratAccept,
                        step_id,
                        "not attempted: interrupted at consistent boundary",
                    );
                    continue;
                }

                // ---- 7. lrat accept (step-scoped) --------------------------–
                let start = Instant::now();
                match &verdict {
                    Ok(stats) => {
                        let detail = format!(
                            "step {step_id}: RUP refutation accepted: {} addition(s), {} \
                             deletion(s), {} hint(s), max clause id {}",
                            stats.additions, stats.deletions, stats.hints, stats.max_clause_id
                        );
                        record_step(
                            &mut sink,
                            Stage::LratAccept,
                            step_id,
                            Outcome::Ok,
                            detail,
                            start,
                        );
                    }
                    Err(error) => {
                        let detail = format!("logical refusal: step {step_id}: {error}");
                        record_step(
                            &mut sink,
                            Stage::LratAccept,
                            step_id,
                            Outcome::Refused(detail.clone()),
                            detail,
                            start,
                        );
                        blocked = Some(Stage::LratAccept);
                    }
                }
            }
        }
    }

    // ---- 8. root ----------------------------------------------------------
    let mut theorem: Option<crate::native::Theorem> = None;
    if sink.cancelled && blocked.is_none() {
        skip_interrupted(
            &mut sink,
            Stage::Root,
            "not attempted: interrupted at consistent boundary after LRAT stages",
        );
    } else if let Some(prior) = blocked {
        skip(&mut sink, Stage::Root, prior);
    } else {
        let certificate = parsed.as_ref().expect("the accept stage ran");
        let start = Instant::now();
        let checked = {
            let probe = || cancelled();
            check_controlled(certificate, &probe)
        };
        match checked {
            Controlled::Interrupted {
                checkpoint,
                progress,
            } => {
                let detail = format!(
                    "interrupted within root checker replay ({checkpoint} after {progress} \
                     unit(s)); no theorem returned"
                );
                record(
                    &mut sink,
                    Stage::Root,
                    Outcome::Interrupted(detail.clone()),
                    detail,
                    start,
                );
                sink.cancelled = true;
            }
            Controlled::Complete(Err(error)) => {
                let detail = format!("checker refused: {error}");
                record(
                    &mut sink,
                    Stage::Root,
                    Outcome::Refused(detail.clone()),
                    detail,
                    start,
                );
                blocked = Some(Stage::Root);
            }
            Controlled::Complete(Ok(result)) => match certificate.step(certificate.theorem_id()) {
                Some(step) if step.conclusion() == result.proposition() => {
                    // Statement binding (RV.44): the root must be a step whose
                    // proof the encoding/LRAT stages actually checked. A
                    // `theorem` id naming a different, otherwise valid step is
                    // refused here rather than silently retargeting the claim.
                    if !bitblast_ids.contains(&certificate.theorem_id()) {
                        let detail = format!(
                            "theorem step {} is not a bitblast step whose proof was checked \
                             (bitblast steps: {:?})",
                            certificate.theorem_id(),
                            bitblast_ids
                        );
                        record(
                            &mut sink,
                            Stage::Root,
                            Outcome::Refused(detail.clone()),
                            detail,
                            start,
                        );
                        blocked = Some(Stage::Root);
                    } else {
                        let detail = format!(
                            "theorem step {} is the checked bitblast step and returns its own \
                             conclusion",
                            certificate.theorem_id()
                        );
                        record(&mut sink, Stage::Root, Outcome::Ok, detail, start);
                        theorem = Some(result);
                    }
                }
                _ => {
                    let detail = format!(
                        "theorem step {} is missing or its conclusion is not the returned \
                         proposition",
                        certificate.theorem_id()
                    );
                    record(
                        &mut sink,
                        Stage::Root,
                        Outcome::Refused(detail.clone()),
                        detail,
                        start,
                    );
                    blocked = Some(Stage::Root);
                }
            },
        }
    }

    // ---- 9. result --------------------------------------------------------
    if sink.cancelled && blocked.is_none() {
        skip_interrupted(
            &mut sink,
            Stage::Result,
            "not attempted: interrupted at consistent boundary after root",
        );
    } else if let Some(prior) = blocked {
        skip(&mut sink, Stage::Result, prior);
    } else {
        let start = Instant::now();
        match theorem.as_ref() {
            None => {
                let detail = "no theorem is available for the result stage".to_string();
                record(
                    &mut sink,
                    Stage::Result,
                    Outcome::Refused(detail.clone()),
                    detail,
                    start,
                );
                blocked = Some(Stage::Result);
            }
            Some(result) => {
                let rendered = result.render();
                let digest = result.digest().hex();
                let detail = format!("{rendered} [{digest}]");
                record(&mut sink, Stage::Result, Outcome::Ok, detail, start);
                proposition = Some(rendered);
                proposition_digest = Some(digest);
            }
        }
    }

    debug_assert!(Stage::ALL
        .iter()
        .all(|stage| sink.stages.iter().any(|result| result.stage == *stage)));
    debug_assert!(
        blocked.is_some() || sink.cancelled || sink.stages.iter().all(|s| s.outcome.is_ok())
    );

    Report {
        path: path.to_path_buf(),
        file_len,
        file_digest,
        stages: sink.stages,
        blobs,
        annotated_deletions,
        proposition,
        proposition_digest,
    }
}

fn record(
    sink: &mut StageSink,
    stage: Stage,
    outcome: Outcome,
    detail: impl Into<String>,
    start: Instant,
) {
    push(sink, stage, None, outcome, detail, start.elapsed());
}

/// Record a per-step result attributed to `step_id` (RV.35).
fn record_step(
    sink: &mut StageSink,
    stage: Stage,
    step_id: u32,
    outcome: Outcome,
    detail: impl Into<String>,
    start: Instant,
) {
    push(sink, stage, Some(step_id), outcome, detail, start.elapsed());
}

fn push(
    sink: &mut StageSink,
    stage: Stage,
    step_id: Option<u32>,
    outcome: Outcome,
    detail: impl Into<String>,
    elapsed: Duration,
) {
    sink.push(StageResult {
        stage,
        step_id,
        outcome,
        detail: detail.into(),
        elapsed,
    });
}

fn skip(sink: &mut StageSink, stage: Stage, prior: Stage) {
    push(
        sink,
        stage,
        None,
        Outcome::NotAttempted,
        format!("not attempted: {} refused", prior.name()),
        Duration::ZERO,
    );
}

fn skip_interrupted(sink: &mut StageSink, stage: Stage, detail: &str) {
    push(
        sink,
        stage,
        None,
        Outcome::NotAttempted,
        detail.to_string(),
        Duration::ZERO,
    );
}

fn skip_step_interrupted(sink: &mut StageSink, stage: Stage, step_id: u32, detail: &str) {
    push(
        sink,
        stage,
        Some(step_id),
        Outcome::NotAttempted,
        format!("step {step_id}: {detail}"),
        Duration::ZERO,
    );
}

fn skip_step(sink: &mut StageSink, stage: Stage, step_id: u32, prior: Stage) {
    push(
        sink,
        stage,
        Some(step_id),
        Outcome::NotAttempted,
        format!("step {step_id}: not attempted: {} refused", prior.name()),
        Duration::ZERO,
    );
}

// ---------------------------------------------------------------------------
// Stage helpers
// ---------------------------------------------------------------------------

/// A blob digest or length mismatch is the digests stage's concern, not the
/// grammar's. Everything else the container parser reports is a parse refusal.
fn is_identity_refusal(error: &Error) -> bool {
    matches!(
        error,
        Error::BlobDigestMismatch(_) | Error::BlobLengthMismatch { .. }
    )
}

/// Re-render the certificate text with every blob's declared digest and declared
/// length replaced by the values recomputed from its payload. Used only to decide
/// whether the *grammar* is sound when the container parser stopped at identity.
///
/// Returns `None` when a payload is not decodable as canonical lowercase hex; the
/// digests stage reports that.
fn normalize_blob_identity(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut repaired = false;
    let mut first = true;
    for line in text.split('\n') {
        if !first {
            out.push('\n');
        }
        first = false;
        match line.strip_prefix("blob ") {
            None => out.push_str(line),
            Some(rest) => {
                let mut fields = rest.splitn(4, ' ');
                let kind = fields.next()?;
                let _declared = fields.next()?;
                let _len = fields.next()?;
                let hex = fields.next()?;
                let payload = decode_hex(hex).ok()?;
                out.push_str(&format!(
                    "blob {kind} {} {} {hex}",
                    blob_digest(&payload).hex(),
                    payload.len()
                ));
                repaired = true;
            }
        }
    }
    if repaired {
        Some(out)
    } else {
        None
    }
}

/// Every `blob` record in the text, with its declared and recomputed identity.
fn scan_blobs(text: &str) -> Vec<BlobCheck> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("blob ") else {
            continue;
        };
        let mut fields = rest.splitn(4, ' ');
        let kind = fields.next().unwrap_or_default().to_string();
        let declared_digest = fields.next().unwrap_or_default().to_string();
        let declared_len_text = fields.next().unwrap_or_default();
        let hex = fields.next().unwrap_or_default();
        let decoded = decode_hex(hex);
        let decode_error = decoded.as_ref().err().map(|error| error.to_string());
        let payload = decoded.as_ref().ok();
        let computed = payload.map(|bytes| blob_digest(bytes));
        let declared = Digest::parse_hex(&declared_digest).ok();
        let digest_ok = matches!((declared, computed), (Some(a), Some(b)) if a == b);
        let declared_len = declared_len_text.parse::<usize>().ok();
        let length_ok = matches!((declared_len, payload), (Some(declared), Some(bytes)) if declared == bytes.len());
        out.push(BlobCheck {
            kind,
            declared_digest,
            computed_digest: computed.map(|digest| digest.hex()).unwrap_or_default(),
            declared_len: declared_len.unwrap_or(0),
            actual_len: payload.map(|bytes| bytes.len()).unwrap_or(0),
            digest_ok,
            length_ok,
            decode_error,
        });
    }
    out
}

/// The certificate's bitblast step, preferring the theorem step.
fn locate_bitblast(certificate: &Certificate) -> Result<(&Step, Digest, Digest), String> {
    let step = certificate
        .step(certificate.theorem_id())
        .filter(|step| matches!(step.rule(), Rule::Bitblast { .. }))
        .or_else(|| {
            certificate
                .steps()
                .iter()
                .find(|step| matches!(step.rule(), Rule::Bitblast { .. }))
        })
        .ok_or_else(|| "the certificate has no bitblast step".to_string())?;
    match step.rule() {
        Rule::Bitblast { cnf, lrat } => Ok((step, *cnf, *lrat)),
        _ => unreachable!("filtered to bitblast steps"),
    }
}

/// `None` when the attached CNF is byte-for-byte the canonical DIMACS of the
/// re-encoding; otherwise a diagnosis naming the first differing clause.
fn compare_cnf(attached: &Cnf, expected: &Cnf) -> Option<String> {
    if attached.to_dimacs() == expected.to_dimacs() {
        return None;
    }
    let attached_clauses = attached.clauses();
    let expected_clauses = expected.clauses();
    let shared = attached_clauses.len().min(expected_clauses.len());
    let differing = (0..shared).find(|&index| attached_clauses[index] != expected_clauses[index]);
    Some(match differing {
        Some(index) => format!(
            "attached CNF differs from the re-encoding at clause index {index} \
             ({} vs {} clauses, {} vs {} variables)",
            attached_clauses.len(),
            expected_clauses.len(),
            attached.num_vars(),
            expected.num_vars()
        ),
        None if attached_clauses.len() != expected_clauses.len() => format!(
            "clause counts differ ({} attached, {} re-encoded)",
            attached_clauses.len(),
            expected_clauses.len()
        ),
        None => format!(
            "variable counts differ ({} attached, {} re-encoded)",
            attached.num_vars(),
            expected.num_vars()
        ),
    })
}

/// RUP validity failures are logical; everything else the LRAT checker reports is
/// a grammatical (or trusted-base) refusal.
fn is_logical_lrat_refusal(error: &LratError) -> bool {
    matches!(error, LratError::BadHint { .. } | LratError::NotRup { .. })
}

/// The line at which a logical LRAT refusal occurred. The single LRAT pass stops
/// there, so grammar is only known to hold *through* this line (RV.36).
fn lrat_refusal_line(error: &LratError) -> Option<usize> {
    match error {
        LratError::BadHint { line, .. } | LratError::NotRup { line } => Some(*line),
        _ => None,
    }
}

/// Count `<id> d <ids> 0` annotated-deletion records in an LRAT payload.
///
/// A plain deletion (`d <ids> 0`) has `d` as its first token and is not counted.
pub fn count_annotated_deletions(text: &str) -> usize {
    text.lines()
        .filter(|line| {
            let mut fields = line.split(' ');
            match (fields.next(), fields.next()) {
                (Some(id), Some("d")) => {
                    !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())
                }
                _ => false,
            }
        })
        .count()
}

// ---------------------------------------------------------------------------
// The `--rehash` control
// ---------------------------------------------------------------------------

/// Rewrite a certificate so its LRAT payload is syntactically valid but logically
/// wrong, with **all digests recomputed and declared correctly**.
///
/// One antecedent of the empty-clause derivation is replaced by a different
/// existing clause id whose clause is not unit under the empty assignment. The
/// LRAT blob digest and the step's declared digest are recomputed, so the result
/// must be refused at [`Stage::LratAccept`], never at [`Stage::Digests`].
///
/// Returns the re-rendered certificate text, or a reason the control could not be
/// constructed.
pub fn rehash_lrat(text: &str) -> Result<String, String> {
    let certificate = Certificate::parse(text).map_err(|error| error.to_string())?;
    let (_, cnf_digest, lrat_digest) = locate_bitblast(&certificate)?;
    let cnf = Cnf::parse_dimacs(
        certificate
            .blob(cnf_digest, BlobKind::Cnf)
            .map_err(|error| error.to_string())?
            .bytes(),
    )
    .map_err(|error| error.to_string())?;
    let lrat_blob = certificate
        .blob(lrat_digest, BlobKind::Lrat)
        .map_err(|error| error.to_string())?;
    let mutated = perturb_lrat(lrat_blob.bytes(), &cnf)?;
    let replacement = Blob::new(BlobKind::Lrat, mutated);
    let new_digest = replacement.digest();

    let steps: Vec<Step> = certificate
        .steps()
        .iter()
        .map(|step| match step.rule() {
            Rule::Bitblast { cnf, lrat } if *lrat == lrat_digest => {
                Step::bitblast(step.id(), *cnf, new_digest, step.conclusion().clone())
            }
            _ => step.clone(),
        })
        .collect();
    let blobs: Vec<Blob> = certificate
        .blobs()
        .iter()
        .filter(|blob| blob.digest() != lrat_digest)
        .cloned()
        .chain(std::iter::once(replacement))
        .collect();
    let rebuilt = Certificate::new(certificate.theorem_id(), steps, blobs)
        .map_err(|error| error.to_string())?;
    Ok(rebuilt.render())
}

/// Change one antecedent of the empty-clause derivation to a different existing
/// clause id that is not unit under the empty assignment.
fn perturb_lrat(bytes: &[u8], cnf: &Cnf) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| format!("LRAT payload is not UTF-8: {error}"))?;
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let index = lines
        .iter()
        .rposition(|line| {
            let mut fields = line.split(' ');
            matches!(
                (fields.next(), fields.next()),
                (Some(id), Some("0")) if !id.is_empty()
                    && id.bytes().all(|byte| byte.is_ascii_digit())
            )
        })
        .ok_or_else(|| "no empty-clause addition to perturb".to_string())?;
    let mut fields: Vec<String> = lines[index].split(' ').map(str::to_string).collect();
    if fields.len() < 3 {
        return Err("the empty-clause record has no antecedent to perturb".to_string());
    }
    let first = fields[2]
        .parse::<u64>()
        .map_err(|_| format!("antecedent {:?} is not a clause id", fields[2]))?;
    let candidate = (1..=cnf.clauses().len() as u64)
        .find(|&id| id != first && cnf.clauses()[(id - 1) as usize].len() >= 2)
        .ok_or_else(|| "no clause id with at least two literals is available".to_string())?;
    fields[2] = candidate.to_string();
    lines[index] = fields.join(" ");
    let mut out = lines.join("\n");
    out.push('\n');
    Ok(out.into_bytes())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotated_deletion_counter_ignores_plain_deletions() {
        let payload = "1 2 0 0\n3 d 1 0\nd 2 0\n4 0 3 0\n";
        assert_eq!(count_annotated_deletions(payload), 1);
    }

    #[test]
    fn stage_names_are_distinct() {
        for (index, stage) in Stage::ALL.iter().enumerate() {
            assert_eq!(
                Stage::ALL
                    .iter()
                    .filter(|other| other.name() == stage.name())
                    .count(),
                1
            );
            assert_eq!(*stage, Stage::ALL[index]);
        }
    }
}
