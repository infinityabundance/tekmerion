//! Typed certificate adjudication record (XCII.280).
//!
//! A [`CertificateRecord`] travels with a generated answer so the sealed pilot
//! can count a strict, *observed* close without re-deriving it from a loose
//! flag plus a side file. Each record names one obligation, the construction
//! that discharged it, the emitted artifact digest, whether strict adjudication
//! was requested and what outcome was actually observed.
//!
//! This module is additive: it never changes the tactic string. It only
//! serialises a deterministic ledger when the CLI asks for one.
//!
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::json::{self, Json};

/// The fixed ledger schema version. Bumping it is a decision record, never a
/// convenience.
pub const SCHEMA: &str = "tekmerion.certificate-ledger.v1";

/// How an obligation was discharged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    Discovered,
    CertifiedTemplate,
    TemplatedWithDiscoveredGhost,
    Templated,
    Unknown,
}

impl Provenance {
    /// Stable lowercase token used in the serialised ledger.
    pub fn token(self) -> &'static str {
        match self {
            Provenance::Discovered => "discovered",
            Provenance::CertifiedTemplate => "certified-template",
            Provenance::TemplatedWithDiscoveredGhost => "template-with-discovered-ghost",
            Provenance::Templated => "templated",
            Provenance::Unknown => "unknown",
        }
    }

    /// Inverse of [`Provenance::token`]; `None` for an unknown token.
    pub fn from_token(token: &str) -> Option<Provenance> {
        match token {
            "discovered" => Some(Provenance::Discovered),
            "certified-template" => Some(Provenance::CertifiedTemplate),
            "template-with-discovered-ghost" => Some(Provenance::TemplatedWithDiscoveredGhost),
            "templated" => Some(Provenance::Templated),
            "unknown" => Some(Provenance::Unknown),
            _ => None,
        }
    }
}

/// What was observed when a strict adjudication was attempted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adjudication {
    /// Strict was requested but no outcome has been recorded yet.
    Pending,
    /// The record is not strict; no adjudication was run.
    NotRun,
    /// Strict was requested and the capture closed.
    StrictClosed,
    /// Strict was requested and the tactic failed or left a residual.
    StrictFailed,
    /// Strict was requested but the outcome could not be observed.
    Unobservable,
}

impl Adjudication {
    /// Stable lowercase token used in the serialised ledger.
    pub fn token(self) -> &'static str {
        match self {
            Adjudication::Pending => "pending",
            Adjudication::NotRun => "not-run",
            Adjudication::StrictClosed => "strict-closed",
            Adjudication::StrictFailed => "strict-failed",
            Adjudication::Unobservable => "unobservable",
        }
    }

    /// Inverse of [`Adjudication::token`]; `None` for an unknown token.
    pub fn from_token(token: &str) -> Option<Adjudication> {
        match token {
            "pending" => Some(Adjudication::Pending),
            "not-run" => Some(Adjudication::NotRun),
            "strict-closed" => Some(Adjudication::StrictClosed),
            "strict-failed" => Some(Adjudication::StrictFailed),
            "unobservable" => Some(Adjudication::Unobservable),
            _ => None,
        }
    }
}

/// The observed outcome of a capture, as classified by `capture_outcome`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observed {
    Closed,
    TacticFailed,
    Residual,
    ProcessFailed,
    Unobservable,
}

/// One obligation and its adjudication state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateRecord {
    /// Stable id, e.g. `"arm.bignum_add.arithmetic-close"`.
    pub obligation: String,
    pub task: String,
    pub op: String,
    pub arch: String,
    pub provenance: Provenance,
    /// The constructor/theorem that discharged the obligation.
    pub certificate: String,
    /// SHA-256 of the emitted tactic bytes (64 lowercase hex chars).
    pub artifact_digest: String,
    pub strict: bool,
    pub adjudication: Adjudication,
    /// Whether the source ledger declared `strict` explicitly. The emitter
    /// always writes it; a hand-written ledger may omit it, in which case
    /// [`adjudicate_ledger`] applies `strict_default`.
    declared_strict: bool,
}

impl CertificateRecord {
    /// Construct a record whose `strict` flag is explicitly declared.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        obligation: String,
        task: String,
        op: String,
        arch: String,
        provenance: Provenance,
        certificate: String,
        artifact_digest: String,
        strict: bool,
        adjudication: Adjudication,
    ) -> CertificateRecord {
        CertificateRecord {
            obligation,
            task,
            op,
            arch,
            provenance,
            certificate,
            artifact_digest,
            strict,
            adjudication,
            declared_strict: true,
        }
    }

    fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert(
            "adjudication".to_string(),
            Json::Str(self.adjudication.token().to_string()),
        );
        m.insert("arch".to_string(), Json::Str(self.arch.clone()));
        m.insert(
            "artifact_digest".to_string(),
            Json::Str(self.artifact_digest.clone()),
        );
        m.insert(
            "certificate".to_string(),
            Json::Str(self.certificate.clone()),
        );
        m.insert("obligation".to_string(), Json::Str(self.obligation.clone()));
        m.insert("op".to_string(), Json::Str(self.op.clone()));
        m.insert(
            "provenance".to_string(),
            Json::Str(self.provenance.token().to_string()),
        );
        m.insert("strict".to_string(), Json::Bool(self.strict));
        m.insert("task".to_string(), Json::Str(self.task.clone()));
        Json::Obj(m)
    }
}

/// A deterministic list of certificate records. `schema` is fixed; `records`
/// keep insertion order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateLedger {
    pub schema: String,
    pub records: Vec<CertificateRecord>,
}

impl CertificateLedger {
    /// An empty ledger carrying the fixed schema version.
    pub fn new() -> CertificateLedger {
        CertificateLedger {
            schema: SCHEMA.to_string(),
            records: Vec::new(),
        }
    }

    /// The canonical JSON value. Object keys are `BTreeMap`-sorted; the
    /// `records` array keeps insertion order.
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("schema".to_string(), Json::Str(self.schema.clone()));
        m.insert(
            "records".to_string(),
            Json::Arr(self.records.iter().map(|r| r.to_json()).collect()),
        );
        Json::Obj(m)
    }

    /// The canonical serialisation, terminated by a newline.
    pub fn render(&self) -> String {
        let mut out = json::encode(&self.to_json());
        out.push('\n');
        out
    }

    /// Parse a ledger, refusing an unknown schema, unknown provenance or
    /// adjudication token, duplicate obligation ids, and non-hex or
    /// wrong-length digests.
    pub fn parse(bytes: &[u8]) -> Result<CertificateLedger, String> {
        let root = json::parse(bytes).map_err(|e| format!("invalid JSON: {e}"))?;
        let obj = root
            .as_obj()
            .ok_or_else(|| "ledger must be a JSON object".to_string())?;
        let schema = obj
            .get("schema")
            .and_then(Json::as_str)
            .ok_or_else(|| "ledger is missing a string \"schema\"".to_string())?;
        if schema != SCHEMA {
            return Err(format!("unknown schema {schema:?} (expected {SCHEMA:?})"));
        }
        let records_json = obj
            .get("records")
            .and_then(Json::as_array)
            .ok_or_else(|| "ledger is missing a \"records\" array".to_string())?;

        let mut records = Vec::with_capacity(records_json.len());
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for (index, value) in records_json.iter().enumerate() {
            let record = value
                .as_obj()
                .ok_or_else(|| format!("record {index} is not an object"))?;
            let obligation = field_str(record, "obligation", index)?;
            let task = field_str(record, "task", index)?;
            let op = field_str(record, "op", index)?;
            let arch = field_str(record, "arch", index)?;
            let provenance_token = field_str(record, "provenance", index)?;
            let provenance = Provenance::from_token(&provenance_token).ok_or_else(|| {
                format!("record {index}: unknown provenance {provenance_token:?}")
            })?;
            let certificate = field_str(record, "certificate", index)?;
            let artifact_digest = field_str(record, "artifact_digest", index)?;
            if !is_sha256_hex(&artifact_digest) {
                return Err(format!(
                    "record {index}: artifact_digest must be 64 lowercase hex characters"
                ));
            }
            let (strict, declared_strict) = match record.get("strict") {
                Some(Json::Bool(value)) => (*value, true),
                Some(_) => {
                    return Err(format!("record {index}: \"strict\" must be a boolean"));
                }
                // A hand-written ledger may not declare it; adjudication then
                // applies `strict_default`.
                None => (false, false),
            };
            let adjudication_token = field_str(record, "adjudication", index)?;
            let adjudication = Adjudication::from_token(&adjudication_token).ok_or_else(|| {
                format!("record {index}: unknown adjudication {adjudication_token:?}")
            })?;
            if !seen.insert(obligation.clone()) {
                return Err(format!("duplicate obligation id {obligation:?}"));
            }
            records.push(CertificateRecord {
                obligation,
                task,
                op,
                arch,
                provenance,
                certificate,
                artifact_digest,
                strict,
                adjudication,
                declared_strict,
            });
        }
        Ok(CertificateLedger {
            schema: schema.to_string(),
            records,
        })
    }
}

impl Default for CertificateLedger {
    fn default() -> CertificateLedger {
        CertificateLedger::new()
    }
}

fn field_str(record: &BTreeMap<String, Json>, key: &str, index: usize) -> Result<String, String> {
    record
        .get(key)
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("record {index}: missing string {key:?}"))
}

/// True iff `digest` is exactly 64 lowercase hexadecimal characters.
fn is_sha256_hex(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Apply one observed outcome to every record in the ledger.
///
/// A non-strict record is `NotRun`; a strict record maps the observation to the
/// corresponding strict outcome. `strict_default` only initialises records that
/// did not declare a `strict` flag. An unobserved outcome is never turned into a
/// closed one.
pub fn adjudicate_ledger(ledger: &mut CertificateLedger, observed: Observed, strict_default: bool) {
    for record in &mut ledger.records {
        let strict = if record.declared_strict {
            record.strict
        } else {
            strict_default
        };
        record.strict = strict;
        record.declared_strict = true;
        record.adjudication = if !strict {
            Adjudication::NotRun
        } else {
            match observed {
                Observed::Closed => Adjudication::StrictClosed,
                Observed::TacticFailed | Observed::Residual => Adjudication::StrictFailed,
                Observed::ProcessFailed | Observed::Unobservable => Adjudication::Unobservable,
            }
        };
    }
}

/// The arithmetic close record shared by every answer.
fn arithmetic_close_record(
    arch: &str,
    task: &str,
    op: &str,
    digest: &str,
    strict: bool,
) -> CertificateRecord {
    let adjudication = if strict {
        Adjudication::Pending
    } else {
        Adjudication::NotRun
    };
    CertificateRecord::new(
        format!("{arch}.{op}.arithmetic-close"),
        task.to_string(),
        op.to_string(),
        arch.to_string(),
        Provenance::CertifiedTemplate,
        "arithmetic-close".to_string(),
        digest.to_string(),
        strict,
        adjudication,
    )
}

/// The decoded arithmetic route an answer was emitted from.
///
/// Classification is by the parsed `Conclusion`, never by the benchmark task id,
/// so a record set is a property of the route and not of the task registry. The
/// emitter derives this token from `info.spec.conclusion` after the body has
/// decoded; a task id alone can never select it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerRoute {
    /// Every route other than the decoded `muladd_const` close.
    Generic,
    /// The decoded `VarArith::MulAddConst` close (the exposed x86 analogue).
    MulAddConst,
}

/// Build the ledger emitted with an answer.
///
/// Every answer carries one `arithmetic-close` record. The `madd` answer also
/// carries the three obligations recorded in
/// `research/axis-a/madd-obligations.json`. An answer decoded from the
/// `muladd_const` route (XCII.323) carries five additional obligation records
/// for the same artifact, all sharing the artifact digest and the strict flag.
/// Other operations carry only the arithmetic close: their per-obligation
/// provenance is deferred (T11.50.5.1).
///
/// `strict_applied` is true **iff the route actually applied a strict contract
/// to this artifact** (XCII.326). It is a property of the route decision, never
/// of the ambient environment: setting `TEKMERION_STRICT_CERT` on a route with
/// no wrapper produces `strict:false` and `adjudication:not-run`, not a false
/// assurance record.
pub fn build_answer_ledger(
    arch: &str,
    task: &str,
    op: &str,
    tactic: &str,
    strict_applied: bool,
    route: AnswerRoute,
) -> CertificateLedger {
    let digest = crate::tools::sha256::hex(tactic.as_bytes());
    let mut records = vec![arithmetic_close_record(
        arch,
        task,
        op,
        &digest,
        strict_applied,
    )];
    if op == "madd" {
        let adjudication = if strict_applied {
            Adjudication::Pending
        } else {
            Adjudication::NotRun
        };
        let obligations: [(&str, Provenance, &str); 3] = [
            ("inner-conservation", Provenance::Discovered, "P3"),
            (
                "accumulator",
                Provenance::CertifiedTemplate,
                "MADD_ACC_FOLD_STATEFREE",
            ),
            (
                "zero-trip-conservation",
                Provenance::TemplatedWithDiscoveredGhost,
                "inner_padown_close_checked",
            ),
        ];
        for (suffix, provenance, certificate) in obligations {
            records.push(CertificateRecord::new(
                format!("{arch}.{op}.{suffix}"),
                task.to_string(),
                op.to_string(),
                arch.to_string(),
                provenance,
                certificate.to_string(),
                digest.clone(),
                strict_applied,
                adjudication,
            ));
        }
    } else if route == AnswerRoute::MulAddConst {
        // XCII.323: the decoded `muladd_const` close has five named components.
        // The forward fold is the kernel-checked `MULADD_FOLD_N`; the other four
        // are templated, and none of them carries a discovered ghost in the
        // emitted zero-trip branch (so `zero-trip` stays `Templated`). Insertion
        // order is fixed and deterministic.
        let adjudication = if strict_applied {
            Adjudication::Pending
        } else {
            Adjudication::NotRun
        };
        let obligations: [(&str, Provenance, &str); 5] = [
            ("entry-base", Provenance::Templated, "entry-base"),
            (
                "forward-fold",
                Provenance::CertifiedTemplate,
                "MULADD_FOLD_N",
            ),
            ("backward-step", Provenance::Templated, "backward-step"),
            ("exit-split", Provenance::Templated, "exit-split"),
            ("zero-trip", Provenance::Templated, "zero-trip"),
        ];
        for (suffix, provenance, certificate) in obligations {
            records.push(CertificateRecord::new(
                format!("{arch}.{op}.{suffix}"),
                task.to_string(),
                op.to_string(),
                arch.to_string(),
                provenance,
                certificate.to_string(),
                digest.clone(),
                strict_applied,
                adjudication,
            ));
        }
    }
    CertificateLedger {
        schema: SCHEMA.to_string(),
        records,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: &str = "arm.bignum_madd.BIGNUM_MADD_CORRECT";

    fn sample() -> CertificateLedger {
        build_answer_ledger(
            "arm",
            TASK,
            "madd",
            "the emitted tactic\n",
            true,
            AnswerRoute::Generic,
        )
    }

    #[test]
    fn render_parse_render_is_byte_identical() {
        let ledger = sample();
        let first = ledger.render();
        let parsed = CertificateLedger::parse(first.as_bytes()).expect("parses");
        let second = parsed.render();
        assert_eq!(first, second);
    }

    #[test]
    fn object_keys_are_sorted_and_record_order_preserved() {
        let ledger = sample();
        let text = ledger.render();
        // Top-level object keys are sorted: records < schema.
        assert!(
            text.starts_with("{\"records\":["),
            "unexpected prefix: {text:.80}"
        );
        assert!(text.contains("],\"schema\":\"tekmerion.certificate-ledger.v1\"}"));
        // Each record's keys are sorted.
        assert!(
            text.contains("{\"adjudication\":\"pending\",\"arch\":\"arm\",\"artifact_digest\":")
        );
        // Records keep insertion order: arithmetic-close, inner, accum, zero-trip.
        let close = text.find("arm.madd.arithmetic-close").unwrap();
        let inner = text.find("arm.madd.inner-conservation").unwrap();
        let accum = text.find("arm.madd.accumulator").unwrap();
        let zero = text.find("arm.madd.zero-trip-conservation").unwrap();
        assert!(close < inner && inner < accum && accum < zero);
    }

    #[test]
    fn duplicate_obligation_is_refused() {
        let mut ledger = sample();
        ledger.records.push(ledger.records[0].clone());
        let text = ledger.render();
        let err = CertificateLedger::parse(text.as_bytes()).unwrap_err();
        assert!(err.contains("duplicate obligation id"), "{err}");
    }

    #[test]
    fn unknown_schema_is_refused() {
        let text = sample().render().replace(
            "tekmerion.certificate-ledger.v1",
            "tekmerion.certificate-ledger.v2",
        );
        let err = CertificateLedger::parse(text.as_bytes()).unwrap_err();
        assert!(err.contains("unknown schema"), "{err}");
    }

    #[test]
    fn unknown_tokens_are_refused() {
        let text = sample().render().replace("certified-template", "made-up");
        let err = CertificateLedger::parse(text.as_bytes()).unwrap_err();
        assert!(err.contains("unknown provenance"), "{err}");

        let text = sample().render().replace("\"pending\"", "\"half-open\"");
        let err = CertificateLedger::parse(text.as_bytes()).unwrap_err();
        assert!(err.contains("unknown adjudication"), "{err}");
    }

    #[test]
    fn malformed_digest_is_refused() {
        let text = sample().render().replace(
            &crate::tools::sha256::hex(b"the emitted tactic\n"),
            &"Z".repeat(64),
        );
        let err = CertificateLedger::parse(text.as_bytes()).unwrap_err();
        assert!(err.contains("artifact_digest"), "{err}");

        let short = sample()
            .render()
            .replace(&crate::tools::sha256::hex(b"the emitted tactic\n"), "abcd");
        let err = CertificateLedger::parse(short.as_bytes()).unwrap_err();
        assert!(err.contains("artifact_digest"), "{err}");
    }

    fn one(strict: bool) -> CertificateLedger {
        let mut ledger = CertificateLedger::new();
        ledger.records.push(CertificateRecord::new(
            "arm.x.y".to_string(),
            "t".to_string(),
            "x".to_string(),
            "arm".to_string(),
            Provenance::CertifiedTemplate,
            "arithmetic-close".to_string(),
            "a".repeat(64),
            strict,
            if strict {
                Adjudication::Pending
            } else {
                Adjudication::NotRun
            },
        ));
        ledger
    }

    #[test]
    fn adjudication_table() {
        let cases = [
            (true, Observed::Closed, Adjudication::StrictClosed),
            (true, Observed::TacticFailed, Adjudication::StrictFailed),
            (true, Observed::Residual, Adjudication::StrictFailed),
            (true, Observed::ProcessFailed, Adjudication::Unobservable),
            (true, Observed::Unobservable, Adjudication::Unobservable),
            (false, Observed::Closed, Adjudication::NotRun),
            (false, Observed::TacticFailed, Adjudication::NotRun),
        ];
        for (strict, observed, expected) in cases {
            let mut ledger = one(strict);
            adjudicate_ledger(&mut ledger, observed, true);
            assert_eq!(
                ledger.records[0].adjudication, expected,
                "strict={strict} observed={observed:?}"
            );
        }
    }

    #[test]
    fn strict_default_only_initialises_undeclared_records() {
        // A hand-written ledger without a strict flag takes the default.
        let text = sample().render().replace("\"strict\":true,", "");
        let mut ledger = CertificateLedger::parse(text.as_bytes()).expect("parses");
        adjudicate_ledger(&mut ledger, Observed::Closed, true);
        for record in &ledger.records {
            assert_eq!(record.adjudication, Adjudication::StrictClosed);
        }

        // An explicitly non-strict record ignores the default.
        let text = sample()
            .render()
            .replace("\"strict\":true,", "\"strict\":false,");
        let mut ledger = CertificateLedger::parse(text.as_bytes()).expect("parses");
        adjudicate_ledger(&mut ledger, Observed::Closed, true);
        for record in &ledger.records {
            assert_eq!(record.adjudication, Adjudication::NotRun);
        }
    }

    #[test]
    fn madd_ledger_has_four_known_obligations() {
        let ledger = sample();
        assert_eq!(ledger.records.len(), 4);
        let digest = crate::tools::sha256::hex(b"the emitted tactic\n");
        let expected = [
            (
                "arm.madd.arithmetic-close",
                Provenance::CertifiedTemplate,
                "arithmetic-close",
            ),
            ("arm.madd.inner-conservation", Provenance::Discovered, "P3"),
            (
                "arm.madd.accumulator",
                Provenance::CertifiedTemplate,
                "MADD_ACC_FOLD_STATEFREE",
            ),
            (
                "arm.madd.zero-trip-conservation",
                Provenance::TemplatedWithDiscoveredGhost,
                "inner_padown_close_checked",
            ),
        ];
        for (record, (obligation, provenance, certificate)) in ledger.records.iter().zip(expected) {
            assert_eq!(record.obligation, obligation);
            assert_eq!(record.provenance, provenance);
            assert_eq!(record.certificate, certificate);
            assert_eq!(record.artifact_digest, digest);
            assert_eq!(record.task, TASK);
            assert_eq!(record.op, "madd");
            assert_eq!(record.arch, "arm");
        }
    }

    #[test]
    fn non_madd_answer_has_only_the_arithmetic_close() {
        let ledger = build_answer_ledger(
            "arm",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "add",
            "t",
            false,
            AnswerRoute::Generic,
        );
        assert_eq!(ledger.records.len(), 1);
        assert_eq!(ledger.records[0].obligation, "arm.add.arithmetic-close");
        assert_eq!(ledger.records[0].provenance, Provenance::CertifiedTemplate);
        assert_eq!(ledger.records[0].adjudication, Adjudication::NotRun);
        // XCII.326: a route that did not apply a strict contract is not strict.
        assert!(!ledger.records[0].strict);
    }

    #[test]
    fn strict_applied_drives_both_the_record_flag_and_adjudication() {
        // XCII.326: the ledger flag follows the route decision, not the
        // environment. A non-strict route writes strict:false / not-run; an add
        // route that applied the wrapper writes strict:true / pending.
        let off = build_answer_ledger(
            "arm",
            "arm.bignum_modsub.BIGNUM_MODSUB_CORRECT",
            "modsub",
            "t",
            false,
            AnswerRoute::Generic,
        );
        for record in &off.records {
            assert!(!record.strict, "{} claimed strict", record.obligation);
            assert_eq!(record.adjudication, Adjudication::NotRun);
        }

        let on = build_answer_ledger(
            "arm",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "add",
            "t",
            true,
            AnswerRoute::Generic,
        );
        for record in &on.records {
            assert!(record.strict, "{} was not strict", record.obligation);
            assert_eq!(record.adjudication, Adjudication::Pending);
        }
    }

    #[test]
    fn digest_is_the_sha256_of_the_tactic_bytes() {
        let tactic = "exact tactic bytes";
        let ledger = build_answer_ledger(
            "x86",
            "x86.bignum_add.BIGNUM_ADD_CORRECT",
            "add",
            tactic,
            false,
            AnswerRoute::Generic,
        );
        assert_eq!(
            ledger.records[0].artifact_digest,
            crate::tools::sha256::hex(tactic.as_bytes())
        );
    }

    #[test]
    fn muladd_const_route_has_six_strict_records_and_round_trips() {
        let tactic = "the decoded muladd answer\n";
        let ledger = build_answer_ledger(
            "x86",
            "x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT",
            "muladd10",
            tactic,
            true,
            AnswerRoute::MulAddConst,
        );
        assert_eq!(ledger.records.len(), 6);
        let digest = crate::tools::sha256::hex(tactic.as_bytes());
        let expected = [
            (
                "x86.muladd10.arithmetic-close",
                Provenance::CertifiedTemplate,
                "arithmetic-close",
            ),
            (
                "x86.muladd10.entry-base",
                Provenance::Templated,
                "entry-base",
            ),
            (
                "x86.muladd10.forward-fold",
                Provenance::CertifiedTemplate,
                "MULADD_FOLD_N",
            ),
            (
                "x86.muladd10.backward-step",
                Provenance::Templated,
                "backward-step",
            ),
            (
                "x86.muladd10.exit-split",
                Provenance::Templated,
                "exit-split",
            ),
            ("x86.muladd10.zero-trip", Provenance::Templated, "zero-trip"),
        ];
        for (record, (obligation, provenance, certificate)) in ledger.records.iter().zip(expected) {
            assert_eq!(record.obligation, obligation);
            assert_eq!(record.provenance, provenance);
            assert_eq!(record.certificate, certificate);
            assert_eq!(record.artifact_digest, digest);
            assert!(record.strict);
            assert_eq!(record.adjudication, Adjudication::Pending);
        }
        // Every record carries the same artifact digest and strict flag.
        assert!(ledger.records.iter().all(|r| r.artifact_digest == digest));
        // The canonical form round-trips byte-identically.
        let first = ledger.render();
        let parsed = CertificateLedger::parse(first.as_bytes()).expect("parses");
        assert_eq!(parsed.records.len(), 6);
        assert_eq!(first, parsed.render());
    }

    #[test]
    fn a_task_id_alone_does_not_select_the_muladd_route() {
        // The route token is explicit: a muladd task id with the generic route
        // gets only the arithmetic close, proving classification is not by id.
        let ledger = build_answer_ledger(
            "x86",
            "x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT",
            "muladd10",
            "t",
            true,
            AnswerRoute::Generic,
        );
        assert_eq!(ledger.records.len(), 1);
        assert_eq!(
            ledger.records[0].obligation,
            "x86.muladd10.arithmetic-close"
        );
    }
}
