//! Real-kernel residual closed loop (TODO T7.1/T7.3/T7.4/T7.5).
//!
//! This driver is the acceptance-path adapter: every attempt is a real HOL
//! Light run of the emitted answer through `tools/residual_capture.sh`, every
//! refinement is made from the typed residual parsed out of the kernel's own
//! goal stack, and the loop is bounded.  There is no mock prover here.
//!
//! The deliberately deficient first candidate is produced by the emitter with a
//! subset of its invariant conjuncts (`TEKMERION_LOOP_CONJUNCTS`).  The typed
//! residual then selects the next conjunct to restore; the selection is made
//! from the captured goal's symbols, never from a destination substring.
//!
//! Usage (run from the repository root, under `tools/cap.sh`):
//!
//! ```text
//! target/debug/residual_loop \
//!   --task arm.bignum_iszero.BIGNUM_ISZERO_CORRECT --arch arm \
//!   --source x --count k \
//!   --conjunct-names memory,frame,counter,highdigits \
//!   --enable memory,counter \
//!   --out-dir .bench/xcii68/loop_iszero
//! ```

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use tekmerion::tools::closed_loop::{
    measure_from_residual, merge_residual_terms, run_loop, shuffled_search_control, Candidate,
    Outcome, Prover, ResidualMeasure, ResidualTerms, Trajectory, TrustLedger,
};
use tekmerion::tools::residual::{
    classify_goal, parse_capture_output, refine_from_typed_residual, select_typed_conjunct,
    split_conjuncts, Residual, ResidualContext, Symbol, TypedRefinement,
};
use tekmerion::tools::verdict::{adjudicate, ExpectedTheorem};

#[derive(Clone)]
struct Config {
    task: String,
    arch: String,
    emit: PathBuf,
    out_dir: PathBuf,
    repo: PathBuf,
    names: Vec<String>,
    initial: Vec<String>,
    max_iterations: usize,
    source: Option<String>,
    dest: Option<String>,
    count: Option<String>,
    query: Option<PathBuf>,
    partial: bool,
    /// Expected SHA-256 of the proved conclusion term.  Strict adjudication
    /// cannot accept a capture without it: the name alone is not an identity.
    expected_conclusion_sha256: Option<String>,
    /// Wanted SHA-256 of the compiled object; otherwise read from
    /// `research/axis-a/artifact-bindings.csv` for the task.
    object_sha256: Option<String>,
}

impl Config {
    fn parse(args: &[String]) -> Result<Config, String> {
        let repo = std::env::current_dir()
            .map_err(|e| format!("cwd: {e}"))?
            .to_path_buf();
        let mut task = None;
        let mut arch = "arm".to_string();
        let mut emit = None;
        let mut out_dir = None;
        let mut names: Option<Vec<String>> = None;
        let mut enable: Option<Vec<String>> = None;
        let mut max_iterations = 3usize;
        let mut source = None;
        let mut dest = None;
        let mut count = None;
        let mut query = None;
        let mut partial = false;
        let mut expected_conclusion_sha256 = None;
        let mut object_sha256 = None;
        let mut i = 0;
        while i < args.len() {
            let key = &args[i];
            let val = args.get(i + 1).cloned();
            let take = || val.clone().ok_or_else(|| format!("{key} needs a value"));
            match key.as_str() {
                "--task" => task = Some(take()?),
                "--arch" => arch = take()?,
                "--emit" => emit = Some(PathBuf::from(take()?)),
                "--out-dir" => out_dir = Some(PathBuf::from(take()?)),
                "--conjunct-names" => {
                    names = Some(take()?.split(',').map(|s| s.trim().to_string()).collect())
                }
                "--enable" => {
                    enable = Some(take()?.split(',').map(|s| s.trim().to_string()).collect())
                }
                "--max-iterations" => {
                    max_iterations = take()?
                        .parse()
                        .map_err(|e| format!("max-iterations: {e}"))?
                }
                "--source" => source = Some(take()?),
                "--dest" => dest = Some(take()?),
                "--count" => count = Some(take()?),
                "--query" => query = Some(PathBuf::from(take()?)),
                "--expected-conclusion-sha256" => expected_conclusion_sha256 = Some(take()?),
                "--object-sha256" => object_sha256 = Some(take()?),
                "--partial" => {
                    partial = true;
                    i += 1;
                    continue;
                }
                other => return Err(format!("unknown flag {other}")),
            }
            i += 2;
        }
        let task = task.ok_or("--task is required")?;
        let names = names.ok_or("--conjunct-names is required")?;
        let initial = enable.clone().unwrap_or_else(|| names.clone());
        for name in &initial {
            if !names.contains(name) {
                return Err(format!("--enable names unknown conjunct {name:?}"));
            }
        }
        let default_emit = if arch == "x86" {
            repo.join("target/debug/emit_x86")
        } else {
            repo.join("target/debug/emit")
        };
        Ok(Config {
            task,
            arch,
            emit: emit.unwrap_or(default_emit),
            out_dir: out_dir.ok_or("--out-dir is required")?,
            repo,
            names,
            initial,
            max_iterations,
            source,
            dest,
            count,
            query,
            partial,
            expected_conclusion_sha256,
            object_sha256,
        })
    }
}

/// The expected theorem for this task: the last dot-separated component of the
/// task id is the theorem name.  The conclusion hash and the object digest must
/// be supplied; without them the loop cannot bind the proved object to the
/// statement and binary it wanted.  The object digest here is the *expected*
/// binding; the acceptance digest is the one the capture process computes.
fn expected_theorem(cfg: &Config, object_sha256: &str) -> Result<ExpectedTheorem, String> {
    let name = cfg.task.rsplit('.').next().unwrap_or(&cfg.task).to_string();
    let conclusion_sha256 = cfg.expected_conclusion_sha256.clone().ok_or_else(|| {
        "strict adjudication requires --expected-conclusion-sha256; \
         a theorem name alone does not bind the conclusion (T10.5.2)"
            .to_string()
    })?;
    Ok(ExpectedTheorem::new(name, conclusion_sha256, object_sha256).with_source(cfg.task.clone()))
}

/// The compiled-object digest recorded for this task in the artefact bindings.
fn artifact_object_sha(repo: &Path, task: &str) -> Option<String> {
    let csv = fs::read_to_string(repo.join("research/axis-a/artifact-bindings.csv")).ok()?;
    for line in csv.lines().skip(1) {
        let mut fields = line.split(',');
        if fields.next() != Some(task) {
            continue;
        }
        fields.next(); // object_path
        let sha = fields.next()?.trim();
        if !sha.is_empty() {
            return Some(sha.to_string());
        }
    }
    None
}

fn route_field(log: &str, key: &str) -> Option<String> {
    for token in log.split_whitespace() {
        if let Some(rest) = token.strip_prefix(key) {
            return Some(rest.trim_matches('"').to_string());
        }
    }
    None
}

fn route_acc(log: &str) -> Option<String> {
    let token = log.split_whitespace().find(|t| t.starts_with("acc="))?;
    let value = token.trim_start_matches("acc=");
    let value = value.strip_prefix("Some(\"")?.trim_end_matches("\")");
    Some(value.to_string())
}

/// Extract the loop invariant from an emitted answer: the backtick-delimited
/// segment after `ENSURES_WHILE_*_TAC` that contains a state `read` or starts
/// with the `\j s.` binder.
fn extract_invariant(answer: &str) -> Option<String> {
    let pos = answer.find("ENSURES_WHILE_")?;
    let rest = &answer[pos..];
    let mut cursor = 0usize;
    while let Some(open) = rest[cursor..].find('`') {
        let start = cursor + open + 1;
        if let Some(close) = rest[start..].find('`') {
            let segment = &rest[start..start + close];
            let trimmed = segment.trim_start();
            if trimmed.starts_with('\\') || segment.contains("read ") {
                return Some(segment.trim().to_string());
            }
            cursor = start + close + 1;
        } else {
            break;
        }
    }
    None
}

struct AttemptNote {
    iteration: usize,
    enabled: String,
    residual: String,
    transcript: String,
    typed: Option<String>,
    refinement: Option<String>,
    outcome: Outcome,
}

struct HolProver {
    cfg: Config,
    partial: bool,
    calls: usize,
    notes: Rc<RefCell<Vec<AttemptNote>>>,
}

impl Prover for HolProver {
    fn attempt(&mut self, candidate: &Candidate) -> Result<(), String> {
        self.calls += 1;
        let n = self.calls;
        // Bind the expected identities before spending a proof run.  A caller
        // that cannot name the conclusion and the object cannot obtain a
        // checked verdict.  The object digest here is only the *expected*
        // binding; the acceptance digest is computed by the capture process.
        let object_sha256 = self
            .cfg
            .object_sha256
            .clone()
            .or_else(|| artifact_object_sha(&self.cfg.repo, &self.cfg.task))
            .ok_or_else(|| {
                format!(
                    "no object identity for {} in research/axis-a/artifact-bindings.csv",
                    self.cfg.task
                )
            })?;
        let expected = expected_theorem(&self.cfg, &object_sha256)?;
        let answer_path = self.cfg.out_dir.join(format!("attempt_{n}.answer"));
        let mode = if self.partial { "partial" } else { "answer" };
        let mut command = Command::new(&self.cfg.emit);
        command
            .arg("--task")
            .arg(&self.cfg.task)
            .arg("--mode")
            .arg(mode)
            .arg("--out")
            .arg(&answer_path)
            .current_dir(&self.cfg.repo);
        if self.partial {
            // The candidate label is the set of partial-invariant terms.  The
            // initial candidate is `frame` only; refinement adds new terms.
            command
                .env("TEKMERION_PARTIAL", "1")
                .env("TEKMERION_PARTIAL_TERMS", &candidate.label);
        } else {
            command.env("TEKMERION_LOOP_CONJUNCTS", &candidate.label);
        }
        let emit = command.output().map_err(|e| format!("emit spawn: {e}"))?;
        if !emit.status.success() {
            let log = String::from_utf8_lossy(&emit.stderr);
            return Err(format!("EMIT FAILED ({}): {log}", emit.status));
        }
        let capture = Command::new("bash")
            .arg("tools/residual_capture.sh")
            .arg(&self.cfg.task)
            .arg(&self.cfg.arch)
            .arg(&answer_path)
            .current_dir(&self.cfg.repo)
            .output()
            .map_err(|e| format!("capture spawn: {e}"))?;
        let transcript = format!(
            "{}{}",
            String::from_utf8_lossy(&capture.stdout),
            String::from_utf8_lossy(&capture.stderr)
        );
        let _ = fs::write(
            self.cfg.out_dir.join(format!("attempt_{n}.capture")),
            &transcript,
        );
        // Strict adjudication (T7.24/T10.5): acceptance requires a successful
        // process exit, an explicit structured verdict whose name and conclusion
        // hash match the expected theorem, the foundational axiom mask, and the
        // emitted answer/compiled-object identities.  The prose strings
        // (`No subgoals`, `===CLOSED===`) are diagnostics only and are never
        // consulted for a claim.
        let answer_bytes = fs::read(&answer_path)
            .map_err(|e| format!("read emitted answer {}: {e}", answer_path.display()))?;
        if let Ok(_verdict) = adjudicate(
            capture.status.code(),
            capture.status.success(),
            &transcript,
            &expected,
            &answer_bytes,
        ) {
            self.notes.borrow_mut().push(AttemptNote {
                iteration: n,
                enabled: candidate.label.clone(),
                residual: String::new(),
                transcript: transcript.clone(),
                typed: None,
                refinement: None,
                outcome: Outcome::Closed,
            });
            return Ok(());
        }
        // Not accepted.  Anything with a captured goal stack is a diagnostic
        // failure carrying the residual; otherwise fail closed.
        if transcript.contains("===RESIDUAL===") {
            self.notes.borrow_mut().push(AttemptNote {
                iteration: n,
                enabled: candidate.label.clone(),
                residual: residual_block(&transcript),
                transcript: transcript.clone(),
                typed: None,
                refinement: None,
                outcome: Outcome::Failed,
            });
            Err(transcript)
        } else {
            Err(format!(
                "attempt {n}: capture produced no explicit verdict and no residual (rc={:?})\n{transcript}",
                capture.status.code()
            ))
        }
    }
}

fn residual_block(transcript: &str) -> String {
    let Some(start) = transcript.find("===RESIDUAL===") else {
        return String::new();
    };
    let rest = &transcript[start + "===RESIDUAL===".len()..];
    let end = rest.find("===END===").unwrap_or(rest.len());
    rest[..end].trim_matches('\n').to_string()
}

fn context_from(cfg: &Config, full_log: &str) -> ResidualContext {
    let mut ctx = ResidualContext {
        base_register: route_field(full_log, "source_reg="),
        accumulator_register: route_acc(full_log),
        counter_register: route_field(full_log, "counter="),
        ..Default::default()
    };
    if let Some(source) = &cfg.source {
        ctx.source = Some(Symbol::num(source));
    }
    if let Some(dest) = &cfg.dest {
        ctx.destination = Some(Symbol::num(dest));
    }
    if let Some(count) = &cfg.count {
        ctx.count = Some(Symbol::num(count));
    }
    // The partial-emit log names the statement's exits (`stated=0x..`); read
    // them so the control-flow classifier works without the query file.
    for token in full_log.split_whitespace() {
        if let Some(rest) = token.strip_prefix("stated=") {
            for part in rest.split(',') {
                if let Some(hex) = part.strip_prefix("0x") {
                    if let Ok(v) = usize::from_str_radix(hex, 16) {
                        if !ctx.exits.contains(&v) {
                            ctx.exits.push(v);
                        }
                    }
                }
            }
        }
    }
    // Exits are only needed for the control-flow classifier; read them from the
    // query when supplied.
    if let Some(query) = &cfg.query {
        if let Ok(text) = fs::read_to_string(query) {
            let mut cursor = 0usize;
            while let Some(pos) = text[cursor..].find("pc + 0x") {
                let start = cursor + pos + "pc + 0x".len();
                let digits: String = text[start..]
                    .chars()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .collect();
                if let Ok(v) = usize::from_str_radix(&digits, 16) {
                    if !ctx.exits.contains(&v) {
                        ctx.exits.push(v);
                    }
                }
                cursor = start + digits.len();
            }
        }
    }
    ctx
}

fn enabled_indices(cfg: &Config, label: &str) -> BTreeSet<usize> {
    label
        .split(',')
        .filter(|s| !s.trim().is_empty())
        .filter_map(|value| cfg.names.iter().position(|n| n == value.trim()))
        .collect()
}

fn label_for(cfg: &Config, enabled: &BTreeSet<usize>) -> String {
    enabled
        .iter()
        .filter_map(|&i| cfg.names.get(i).cloned())
        .collect::<Vec<_>>()
        .join(",")
}

/// The residual read out of a captured attempt's transcript, on the fixed
/// residual basis (T7.20).
///
/// An unobservable attempt is **not** a solved one: a transcript that does not
/// parse yields `Unobservable`, never a zero residual.  Zero residual / `Closed`
/// requires the independently adjudicated structured verdict (T10.4.5).
enum CapturedResidual {
    /// A parsed residual: its merged scalar terms and each goal's identity with
    /// its own scalar normal form (T10.4.6).
    Observed {
        terms: ResidualTerms,
        obligations: Vec<(String, i128)>,
    },
    /// Independently adjudicated close.
    Closed,
    /// No observation: an unreadable or malformed capture, with the reason.
    Unobservable(String),
}

fn measure_from_transcript(
    ctx: &ResidualContext,
    task: &str,
    transcript: &str,
) -> CapturedResidual {
    let stack = match parse_capture_output(transcript) {
        Ok(stack) => stack,
        Err(failure) => return CapturedResidual::Unobservable(failure.to_string()),
    };
    // Zero residual is a claim, so it requires the structured checked verdict.
    // An empty goal vector alone is not a close.
    if stack.closed() {
        return CapturedResidual::Closed;
    }
    if stack.goals.is_empty() {
        return CapturedResidual::Unobservable(
            "empty goal stack without a structured checked verdict".to_string(),
        );
    }
    let parts: Vec<ResidualTerms> = stack
        .goals
        .iter()
        .map(|goal| measure_from_residual(task, &classify_goal(goal, ctx)))
        .collect();
    let obligations = stack
        .goals
        .iter()
        .zip(parts.iter())
        .map(|(goal, terms)| (goal.conclusion.clone(), terms.measure.normal_form()))
        .collect();
    CapturedResidual::Observed {
        terms: merge_residual_terms(task, &parts),
        obligations,
    }
}

fn observed_value(captured: &CapturedResidual) -> Option<i128> {
    match captured {
        CapturedResidual::Observed { terms, .. } => Some(terms.measure.normal_form()),
        CapturedResidual::Closed => Some(0),
        CapturedResidual::Unobservable(_) => None,
    }
}

/// The four quantities an attempt must report separately (T10.4.6).
///
/// An increase in the residual is not automatically a regression: discovering a
/// new obligation raises the total cost while the discrepancy of the obligations
/// already in scope is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AttemptQuantities {
    /// (a) The scalar mathematical discrepancy the goals currently state.
    unresolved: i128,
    /// (b) Obligations present now and absent from the previous attempt.  `None`
    /// when there is no adjacent previous observation (start of the series or
    /// across a gap).
    newly_discovered: Option<usize>,
    /// (c) Obligations present in the previous attempt and absent now.  `None`
    /// for the same adjacency reason as [`Self::newly_discovered`].
    discharged: Option<usize>,
    /// (d) The total unresolved proof cost: the number of open obligations.
    total_remaining: usize,
}

/// The classification of one adjacent step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trend {
    /// The first observation of the series.
    Initial,
    /// The previous attempt was not observed; no adjacency exists.
    Unknown,
    /// The persisting discrepancy fell.
    Descended,
    /// Nothing changed on the persisting obligations and no obligation appeared
    /// or disappeared.
    Flat,
    /// The total cost rose only because new obligations appeared; the persisting
    /// discrepancy did not grow.  This is progress, not regression.
    Discovered,
    /// The discrepancy of the obligations that were already in scope grew.
    Regressed,
}

impl Trend {
    fn label(self) -> &'static str {
        match self {
            Trend::Initial => "initial",
            Trend::Unknown => "unknown",
            Trend::Descended => "descended",
            Trend::Flat => "flat",
            Trend::Discovered => "discovered",
            Trend::Regressed => "regressed",
        }
    }
}

/// One attempt in temporal position.  Every attempt occupies its slot, even an
/// unobservable one.  `quantities`, `drift` and `slew` are `None` when the
/// attempt was not observed; drift and slew are never taken across a gap and are
/// never zero by substitution (T10.4.4).
#[derive(Debug, Clone, PartialEq, Eq)]
struct AttemptPoint {
    iteration: usize,
    quantities: Option<AttemptQuantities>,
    drift: Option<i128>,
    slew: Option<i128>,
    trend: Trend,
}

/// The scalar residual and per-obligation residual values of one observation.
fn observation_sample(captured: &CapturedResidual) -> Option<(i128, BTreeMap<String, i128>)> {
    match captured {
        CapturedResidual::Observed { terms, obligations } => Some((
            terms.measure.normal_form(),
            obligations.iter().cloned().collect(),
        )),
        CapturedResidual::Closed => Some((0, BTreeMap::new())),
        CapturedResidual::Unobservable(_) => None,
    }
}

/// Build the residual series over the **full** attempt list, in temporal
/// position (T10.4.4).
///
/// A missing observation resets the differencing chain: its own drift and slew
/// are `None`, and the next observation has no adjacent predecessor, so it too
/// has no drift.  The chain restarts one step after the gap.  `newly_discovered`
/// and `discharged` compare against the adjacent previous observation only.
fn quantify_series(series: &[CapturedResidual]) -> Vec<AttemptPoint> {
    struct Prev {
        unresolved: i128,
        total: usize,
        obligations: BTreeMap<String, i128>,
        drift: Option<i128>,
    }

    let mut points = Vec::with_capacity(series.len());
    let mut prev: Option<Prev> = None;
    for (i, captured) in series.iter().enumerate() {
        let iteration = i + 1;
        let Some((unresolved, obligations)) = observation_sample(captured) else {
            points.push(AttemptPoint {
                iteration,
                quantities: None,
                drift: None,
                slew: None,
                trend: Trend::Unknown,
            });
            // A gap destroys adjacency: no delta, drift or slew may span it.
            prev = None;
            continue;
        };
        let total_remaining = obligations.len();
        let (quantities, drift, slew, trend) = match &prev {
            Some(previous) => {
                let newly_discovered = obligations
                    .keys()
                    .filter(|k| !previous.obligations.contains_key(*k))
                    .count();
                let discharged = previous
                    .obligations
                    .keys()
                    .filter(|k| !obligations.contains_key(*k))
                    .count();
                // Compare the discrepancy of the obligations that persist on
                // both sides.  A rise there is a genuine regression; a rise of
                // the total that is entirely new obligations is a discovery.
                let common_previous: i128 = previous
                    .obligations
                    .iter()
                    .filter(|(k, _)| obligations.contains_key(*k))
                    .map(|(_, v)| *v)
                    .sum();
                let common_current: i128 = obligations
                    .iter()
                    .filter(|(k, _)| previous.obligations.contains_key(*k))
                    .map(|(_, v)| *v)
                    .sum();
                let trend = if common_current > common_previous {
                    Trend::Regressed
                } else if common_current < common_previous {
                    Trend::Descended
                } else if total_remaining > previous.total {
                    Trend::Discovered
                } else if total_remaining < previous.total {
                    Trend::Descended
                } else {
                    Trend::Flat
                };
                let drift = Some(unresolved - previous.unresolved);
                let slew = match (drift, previous.drift) {
                    (Some(current), Some(prior)) => Some(current - prior),
                    _ => None,
                };
                (
                    AttemptQuantities {
                        unresolved,
                        newly_discovered: Some(newly_discovered),
                        discharged: Some(discharged),
                        total_remaining,
                    },
                    drift,
                    slew,
                    trend,
                )
            }
            None => {
                let trend = if i == 0 {
                    Trend::Initial
                } else {
                    Trend::Unknown
                };
                (
                    AttemptQuantities {
                        unresolved,
                        newly_discovered: None,
                        discharged: None,
                        total_remaining,
                    },
                    None,
                    None,
                    trend,
                )
            }
        };
        points.push(AttemptPoint {
            iteration,
            quantities: Some(quantities),
            drift,
            slew,
            trend,
        });
        prev = Some(Prev {
            unresolved,
            total: total_remaining,
            obligations,
            drift,
        });
    }
    points
}

/// Record the trust budget from adjacent observations only (T10.4.4).  A gap
/// resets the chain: the previous observed value is never carried across it, so a
/// cumulative change cannot be attributed to one refinement.
fn record_residual_trust(ledger: &mut TrustLedger, series: &[CapturedResidual]) {
    let mut previous: Option<i128> = None;
    for captured in series {
        let Some(missing) = observed_value(captured) else {
            previous = None;
            continue;
        };
        if let Some(prior) = previous {
            ledger.record("residual-refinement", 1, prior - missing);
        }
        previous = Some(missing);
    }
}

fn render_quantity_series(points: &[AttemptPoint]) -> String {
    let mut out = String::new();
    out.push_str("| attempt | unresolved | newly_discovered | discharged | total_remaining | drift | slew | trend |\n");
    out.push_str("|---:|---:|---:|---:|---:|---:|---:|:---|\n");
    let dash = |v: Option<i128>| v.map(|n| n.to_string()).unwrap_or_else(|| "-".to_string());
    let count = |v: Option<usize>| v.map(|n| n.to_string()).unwrap_or_else(|| "-".to_string());
    for point in points {
        match point.quantities {
            Some(q) => out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
                point.iteration,
                q.unresolved,
                count(q.newly_discovered),
                count(q.discharged),
                q.total_remaining,
                dash(point.drift),
                dash(point.slew),
                point.trend.label()
            )),
            None => out.push_str(&format!(
                "| {} | unobservable | - | - | - | - | - | {} |\n",
                point.iteration,
                point.trend.label()
            )),
        }
    }
    out
}

fn run(cfg: Config) -> Result<(), String> {
    fs::create_dir_all(&cfg.out_dir).map_err(|e| format!("out-dir: {e}"))?;
    let mut exit_obligations: Vec<String> = Vec::new();

    // In partial mode the initial candidate is built from the decoded plan and
    // the statement only; there is no complete answer to extract (T7.18).  The
    // probe emission fixes the context (counter register, exits) and proves
    // the candidate can be produced at all.  In the ordinary mode the full
    // emission states what a complete candidate contains.
    let (ctx, conjuncts) = if cfg.partial {
        let probe = cfg.out_dir.join("partial_probe.answer");
        let log_path = cfg.out_dir.join("partial_probe.log");
        let out = Command::new(&cfg.emit)
            .arg("--task")
            .arg(&cfg.task)
            .arg("--mode")
            .arg("partial")
            .arg("--out")
            .arg(&probe)
            .env("TEKMERION_PARTIAL", "1")
            .env("TEKMERION_PARTIAL_TERMS", cfg.initial.join(","))
            .current_dir(&cfg.repo)
            .output()
            .map_err(|e| format!("partial emit spawn: {e}"))?;
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let _ = fs::write(&log_path, &log);
        if !out.status.success() {
            return Err(format!("partial emit failed: {log}"));
        }
        // The typed per-exit obligations the lowering produced.  When the loop
        // later meets an uncovered exit it names these instead of stopping on a
        // bare `{exit}` tag.
        exit_obligations = log
            .lines()
            .filter(|l| l.starts_with("ARITH_EXIT "))
            .map(|l| l.trim().to_string())
            .collect();
        // The typed refinement names the canonical conjuncts directly; the
        // candidate text is the canonical name list.
        (context_from(&cfg, &log), cfg.names.clone())
    } else {
        let full_answer = cfg.out_dir.join("full.answer");
        let full_log_path = cfg.out_dir.join("full.emit.log");
        let emit = Command::new(&cfg.emit)
            .arg("--task")
            .arg(&cfg.task)
            .arg("--mode")
            .arg("answer")
            .arg("--out")
            .arg(&full_answer)
            .current_dir(&cfg.repo)
            .output()
            .map_err(|e| format!("full emit spawn: {e}"))?;
        let full_log = format!(
            "{}{}",
            String::from_utf8_lossy(&emit.stdout),
            String::from_utf8_lossy(&emit.stderr)
        );
        let _ = fs::write(&full_log_path, &full_log);
        if !emit.status.success() {
            return Err(format!("full emit failed: {full_log}"));
        }
        let full_text = fs::read_to_string(&full_answer).map_err(|e| format!("read full: {e}"))?;
        let invariant = extract_invariant(&full_text).ok_or_else(|| {
            "could not locate the loop invariant in the emitted answer".to_string()
        })?;
        let conjuncts = split_conjuncts(&invariant);
        if conjuncts.len() != cfg.names.len() {
            return Err(format!(
                "invariant has {} conjunct(s) but {} names were given: {:?}",
                conjuncts.len(),
                cfg.names.len(),
                conjuncts
            ));
        }
        (context_from(&cfg, &full_log), conjuncts)
    };

    let notes = Rc::new(RefCell::new(Vec::new()));
    let prover_notes = Rc::clone(&notes);
    let mut prover = HolProver {
        cfg: cfg.clone(),
        partial: cfg.partial,
        calls: 0,
        notes: prover_notes,
    };

    // The refinement closure owns the enabled-set bookkeeping.  It reads only
    // the typed residual: parse, classify, then select a conjunct.
    let refine_cfg = Config {
        task: prover.cfg.task.clone(),
        arch: prover.cfg.arch.clone(),
        emit: prover.cfg.emit.clone(),
        out_dir: prover.cfg.out_dir.clone(),
        repo: prover.cfg.repo.clone(),
        names: prover.cfg.names.clone(),
        initial: prover.cfg.initial.clone(),
        max_iterations: prover.cfg.max_iterations,
        source: prover.cfg.source.clone(),
        dest: prover.cfg.dest.clone(),
        count: prover.cfg.count.clone(),
        query: prover.cfg.query.clone(),
        partial: prover.cfg.partial,
        expected_conclusion_sha256: prover.cfg.expected_conclusion_sha256.clone(),
        object_sha256: prover.cfg.object_sha256.clone(),
    };
    let refine_notes = Rc::clone(&notes);
    let refine_ctx = ctx.clone();
    let refine_conjuncts = conjuncts.clone();
    let refine_exits = exit_obligations.clone();
    let initial_label = label_for(
        &refine_cfg,
        &enabled_indices(&refine_cfg, &prover.cfg.initial.join(",")),
    );
    let initial = Candidate::new(&initial_label, &initial_label);

    let trajectory: Trajectory = run_loop(
        &mut prover,
        initial,
        cfg.max_iterations.max(1),
        move |transcript, prev| {
            let stack = parse_capture_output(transcript).ok()?;
            if stack.closed() || stack.goals.is_empty() {
                return None;
            }
            let enabled = enabled_indices(&refine_cfg, &prev.label);
            // T7.19: the typed derivation produces the next candidate.  A
            // multi-goal residual is scanned in order; the first goal whose
            // typed refinement names an unenabled conjunct decides.  The
            // lexical score is only a tie-breaker among the conjuncts the typed
            // refinement names (`select_typed_conjunct`); it cannot choose a
            // conjunct the typed decision did not select.
            let mut first_decision: Option<(String, String)> = None;
            for goal in &stack.goals {
                let typed: Residual = classify_goal(goal, &refine_ctx);
                let decision = refine_from_typed_residual(&refine_ctx, &typed);
                match &decision {
                    TypedRefinement::Candidate(refinement) => {
                        let selected = select_typed_conjunct(
                            goal,
                            &refine_conjuncts,
                            &refine_cfg.names,
                            &enabled,
                            refinement,
                        );
                        if first_decision.is_none() {
                            first_decision = Some((
                                typed.describe(),
                                format!(
                                    "typed candidate {:?} -> selected {:?}",
                                    refinement.candidate_names(),
                                    selected
                                ),
                            ));
                        }
                        if let Some(idx) = selected {
                            if let Some(note) = refine_notes.borrow_mut().last_mut() {
                                note.typed = Some(typed.describe());
                                note.refinement = Some(format!(
                                    "typed candidate {:?} -> enable {}",
                                    refinement.candidate_names(),
                                    refine_cfg.names[idx]
                                ));
                            }
                            let mut next = enabled.clone();
                            next.insert(idx);
                            let label = label_for(&refine_cfg, &next);
                            return Some(Candidate::new(&label, &label));
                        }
                    }
                    TypedRefinement::Refusal { kind, reason } => {
                        if first_decision.is_none() {
                            first_decision = Some((
                                typed.describe(),
                                format!("typed refusal ({kind}): {reason}"),
                            ));
                        }
                    }
                }
            }
            if let Some((typed, refinement)) = first_decision {
                if let Some(note) = refine_notes.borrow_mut().last_mut() {
                    note.typed = Some(typed);
                    if refine_exits.is_empty() {
                        note.refinement =
                            Some(format!("{refinement}; no unenabled typed conjunct"));
                    } else {
                        // The exit residual is resolved by the typed per-exit
                        // obligations, not left as an opaque `{exit}` tag.
                        note.refinement = Some(format!(
                            "{refinement}; no unenabled typed conjunct; resolved exit obligations: [{}]",
                            refine_exits.join(" | ")
                        ));
                    }
                }
            }
            None
        },
    );

    // T7.20: the residual is read out of each captured goal on a fixed basis,
    // not from the loop's enabled-conjunct bookkeeping.  A decrease therefore
    // means the mathematics improved, not that one fewer conjunct was withheld.
    let per_attempt: Vec<CapturedResidual> = notes
        .borrow()
        .iter()
        .map(|n| measure_from_transcript(&ctx, &cfg.task, &n.transcript))
        .collect();

    let mut out = String::new();
    out.push_str("# Residual closed-loop trajectory\n\n");
    out.push_str(&format!("- task: `{}`\n- arch: `{}`\n", cfg.task, cfg.arch));
    out.push_str(&format!(
        "- invariant conjuncts: {}\n",
        cfg.names.join(", ")
    ));
    out.push_str(&format!("- max iterations: {}\n\n", cfg.max_iterations));
    out.push_str("## Attempts\n\n");
    for (note, captured) in notes.borrow().iter().zip(per_attempt.iter()) {
        let (nf, exact, provenance): (String, &[(String, i64)], &[String]) = match captured {
            CapturedResidual::Observed { terms, .. } => (
                terms.measure.normal_form().to_string(),
                terms.exact.as_slice(),
                terms.provenance.as_slice(),
            ),
            CapturedResidual::Closed => ("0 (closed)".to_string(), &[], &[]),
            CapturedResidual::Unobservable(reason) => {
                (format!("unobservable ({reason})"), &[], &[])
            }
        };
        out.push_str(&format!(
            "### Attempt {}\n\n- enabled: `{}`\n- outcome: `{:?}`\n- residual NF(NF(L-R)): {}\n",
            note.iteration, note.enabled, note.outcome, nf
        ));
        if let Some(typed) = &note.typed {
            out.push_str(&format!("- typed residual: `{}`\n", typed));
        }
        if let Some(refinement) = &note.refinement {
            out.push_str(&format!("- refinement: {}\n", refinement));
        }
        if !exact.is_empty() {
            out.push_str("- exact residual terms:\n");
            for (term, coeff) in exact {
                out.push_str(&format!("  - {} ({:+})\n", term, coeff));
            }
            if !provenance.is_empty() {
                out.push_str(&format!("- provenance: {}\n", provenance.join("; ")));
            }
        }
        if !note.residual.is_empty() {
            out.push_str("\nResidual (verbatim):\n\n```\n");
            out.push_str(&note.residual);
            out.push_str("\n```\n");
        }
        out.push('\n');
    }
    out.push_str(&format!(
        "Final: candidate `{}`, closed={}, residual_driven={}\n\n",
        trajectory.final_candidate.label, trajectory.closed, trajectory.residual_driven
    ));

    // T10.4.4: every attempt keeps its temporal position.  A missing
    // observation resets the differencing chain, so no drift or slew is taken
    // across the gap.  T10.4.6: the four quantities are reported separately.
    let unobservable = per_attempt
        .iter()
        .filter(|c| matches!(c, CapturedResidual::Unobservable(_)))
        .count();
    out.push_str(&format!(
        "\n_{unobservable} of {} attempt(s) unobservable; each keeps its position in the series._\n",
        per_attempt.len()
    ));
    let points = quantify_series(&per_attempt);
    out.push_str("\n## Residual quantities\n\n");
    out.push_str(&render_quantity_series(&points));
    out.push_str(
        "\nA `-` is a typed absence, never zero: drift and slew are undefined at the first\nobservation and across a gap. `unresolved` is the scalar discrepancy the goals state;\n`total_remaining` is the number of open obligations. An increase is `discovered` only\nwhen the persisting discrepancy did not grow; growth of that discrepancy is `regressed`.\n",
    );

    // The shuffled control consumes the observed measures only; it makes no
    // adjacency claim, so dropping unobservable attempts does not fabricate one.
    let measures: Vec<ResidualMeasure> = per_attempt
        .iter()
        .filter_map(|c| match c {
            CapturedResidual::Observed { terms, .. } => Some(terms.measure.clone()),
            CapturedResidual::Closed => Some(ResidualTerms::zero(&cfg.task).measure),
            CapturedResidual::Unobservable(_) => None,
        })
        .collect();
    let control = shuffled_search_control(&measures);
    out.push_str(&format!(
        "\nShuffled-residual search control (observed attempts only; no adjacency claim): {}\n",
        control.verdict
    ));
    out.push_str(&format!(
        "- correct path: {:?}\n- shuffled path: {:?}\n",
        control.correct_path, control.shuffled_path
    ));

    // Trust is budget only: forecast/observed effect on the captured residual.
    let mut ledger = TrustLedger::default();
    record_residual_trust(&mut ledger, &per_attempt);
    out.push_str("\n## Trust (budget only)\n\n");
    if let Some(entry) = ledger.entry("residual-refinement") {
        out.push_str(&format!(
            "- mechanism `residual-refinement`: observations={}, forecast_total={}, observed_total={}, budget={}\n",
            entry.observations, entry.forecast_total, entry.observed_total, entry.budget
        ));
    }
    out.push_str(
        "- trust cannot authorise acceptance: the kernel verdict is `Prover::attempt` alone.\n",
    );

    let path = cfg.out_dir.join("trajectory.md");
    fs::write(&path, out).map_err(|e| format!("write trajectory: {e}"))?;
    println!(
        "LOOP_RESULT closed={} iterations={} residual_driven={} trajectory={}",
        trajectory.closed,
        trajectory.records.len(),
        trajectory.residual_driven,
        path.display()
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = match Config::parse(&args) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("residual_loop: {e}");
            std::process::exit(2);
        }
    };
    if let Err(e) = run(cfg) {
        eprintln!("residual_loop: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_context() -> ResidualContext {
        ResidualContext {
            destination: None,
            source: None,
            count: None,
            base_register: None,
            accumulator_register: None,
            counter_register: None,
            carry_register: None,
            exits: Vec::new(),
            phases: 0,
        }
    }

    #[test]
    fn an_unparsable_capture_is_unobservable_and_not_zero() {
        // T8.4.5: a capture we cannot read must never be recorded as a solved
        // (zero) residual.  This was the defect: `ResidualTerms::zero(task)`.
        let captured = measure_from_transcript(&empty_context(), "t", "not a capture");
        match captured {
            CapturedResidual::Unobservable(reason) => {
                assert!(
                    !reason.is_empty(),
                    "an unobservable attempt carries its reason"
                );
            }
            CapturedResidual::Observed { .. } => {
                panic!("unparsable input must not yield observed terms")
            }
            CapturedResidual::Closed => panic!("unparsable input must not be reported as closed"),
        }
    }

    /// Build an observed attempt with the given per-obligation residual values.
    fn observed(obligations: &[(&str, i128)]) -> CapturedResidual {
        let total: i128 = obligations.iter().map(|(_, value)| *value).sum();
        let terms = ResidualTerms {
            measure: ResidualMeasure::with_basis(
                "t",
                &["poly-discrepancy"],
                &[0],
                &[("poly-discrepancy", 0, total as i64)],
            ),
            exact: obligations
                .iter()
                .map(|(name, value)| (format!("obligation: {name}"), *value as i64))
                .collect(),
            provenance: Vec::new(),
        };
        CapturedResidual::Observed {
            terms,
            obligations: obligations
                .iter()
                .map(|(name, value)| ((*name).to_string(), *value))
                .collect(),
        }
    }

    #[test]
    fn a_missing_observation_breaks_the_drift_chain() {
        // T10.4.4: `[8, unobservable, 2]` must never become a single drift of
        // -6 between attempts 1 and 3.  The unobservable attempt keeps its
        // temporal position and the chain is broken on both sides of it.
        let series = vec![
            observed(&[("obligation-a", 8)]),
            CapturedResidual::Unobservable("capture transcript did not parse".to_string()),
            observed(&[("obligation-a", 2)]),
        ];
        let points = quantify_series(&series);
        let drifts: Vec<Option<i128>> = points.iter().map(|p| p.drift).collect();
        assert!(
            !drifts.contains(&Some(-6)),
            "no single drift may span attempts 1 -> 3"
        );
        assert_eq!(points.len(), 3, "every attempt keeps its temporal position");
        assert_eq!(
            drifts,
            vec![None, None, None],
            "drift is undefined at the start and across a gap, never a compressed -6"
        );
        let slews: Vec<Option<i128>> = points.iter().map(|p| p.slew).collect();
        assert_eq!(
            slews,
            vec![None, None, None],
            "slew is undefined across the same gap"
        );
        assert_eq!(points[1].quantities, None, "the gap is not an observation");
        assert_eq!(points[1].trend, Trend::Unknown);
        println!("{}", render_quantity_series(&points));
    }

    #[test]
    fn a_trust_delta_does_not_span_a_gap() {
        // The ledger must not attribute the cumulative 8 -> 2 change to one
        // refinement across the unobservable attempt.
        let series = vec![
            observed(&[("obligation-a", 8)]),
            CapturedResidual::Unobservable("capture transcript did not parse".to_string()),
            observed(&[("obligation-a", 2)]),
        ];
        let mut ledger = TrustLedger::default();
        record_residual_trust(&mut ledger, &series);
        assert!(
            ledger.entry("residual-refinement").is_none(),
            "no adjacent pair exists, so no trust delta may be recorded"
        );
    }

    #[test]
    fn an_increase_from_newly_discovered_obligations_is_not_a_regression() {
        // T10.4.6: the total cost rises from 1 to 2 obligations, but the
        // discrepancy of the obligation already in scope (a = 4) is unchanged.
        // This is a discovery, not a regression.
        let series = vec![
            observed(&[("obligation-a", 4)]),
            observed(&[("obligation-a", 4), ("obligation-b", 4)]),
        ];
        let points = quantify_series(&series);
        let quantities = points[1].quantities.expect("second attempt is observed");
        assert_eq!(quantities.newly_discovered, Some(1));
        assert_eq!(quantities.discharged, Some(0));
        assert_eq!(quantities.total_remaining, 2);
        assert_eq!(points[1].trend, Trend::Discovered);
        assert_ne!(points[1].trend, Trend::Regressed);
        println!("{}", render_quantity_series(&points));
    }

    #[test]
    fn a_growing_unresolved_obligation_is_a_regression() {
        // The same obligation's discrepancy grew from 4 to 6 with no new
        // obligation: this is a genuine regression.
        let series = vec![
            observed(&[("obligation-a", 4)]),
            observed(&[("obligation-a", 6)]),
        ];
        let points = quantify_series(&series);
        let quantities = points[1].quantities.expect("second attempt is observed");
        assert_eq!(quantities.newly_discovered, Some(0));
        assert_eq!(quantities.discharged, Some(0));
        assert_eq!(quantities.unresolved, 6);
        assert_eq!(points[1].trend, Trend::Regressed);
    }
}
