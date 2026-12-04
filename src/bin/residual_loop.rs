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
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

use tekmerion::tools::closed_loop::{
    measure_from_residual, merge_residual_terms, run_loop, shuffled_search_control,
    trajectory_channels, Candidate, Outcome, Prover, ResidualMeasure, ResidualTerms, Trajectory,
    TrustLedger,
};
use tekmerion::tools::residual::{
    classify_goal, parse_capture_output, refine_from_typed_residual, select_typed_conjunct,
    split_conjuncts, Residual, ResidualContext, Symbol, TypedRefinement,
};
use tekmerion::tools::verdict::adjudicate;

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
        let mut i = 0;
        while i < args.len() {
            let key = &args[i];
            let val = args.get(i + 1).cloned();
            let take = || {
                val.clone()
                    .ok_or_else(|| format!("{key} needs a value"))
            };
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
                    max_iterations = take()?.parse().map_err(|e| format!("max-iterations: {e}"))?
                }
                "--source" => source = Some(take()?),
                "--dest" => dest = Some(take()?),
                "--count" => count = Some(take()?),
                "--query" => query = Some(PathBuf::from(take()?)),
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
        })
    }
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
    let token = log
        .split_whitespace()
        .find(|t| t.starts_with("acc="))?;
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
        let _ = fs::write(self.cfg.out_dir.join(format!("attempt_{n}.capture")), &transcript);
        // Strict adjudication (T7.24): acceptance requires a successful process
        // exit AND an explicit checked verdict naming the theorem.  The prose
        // strings (`No subgoals`, `===CLOSED===`) are diagnostics only and are
        // never consulted for a claim.
        if let Ok(_verdict) = adjudicate(
            capture.status.code(),
            capture.status.success(),
            &transcript,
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
/// parse yields `Unobservable`, never a zero residual.  Only a parsed stack
/// with no goals (`Closed`) legitimately has no residual.
enum CapturedResidual {
    Observed(ResidualTerms),
    Closed,
    Unobservable(String),
}

fn measure_from_transcript(
    ctx: &ResidualContext,
    task: &str,
    transcript: &str,
) -> CapturedResidual {
    let Some(stack) = parse_capture_output(transcript) else {
        return CapturedResidual::Unobservable("capture transcript did not parse".into());
    };
    if stack.goals.is_empty() {
        return CapturedResidual::Closed;
    }
    let parts: Vec<ResidualTerms> = stack
        .goals
        .iter()
        .map(|goal| measure_from_residual(task, &classify_goal(goal, ctx)))
        .collect();
    CapturedResidual::Observed(merge_residual_terms(task, &parts))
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
        let full_text =
            fs::read_to_string(&full_answer).map_err(|e| format!("read full: {e}"))?;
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
    };
    let refine_notes = Rc::clone(&notes);
    let refine_ctx = ctx.clone();
    let refine_conjuncts = conjuncts.clone();
    let refine_exits = exit_obligations.clone();
    let initial_label = label_for(&refine_cfg, &enabled_indices(&refine_cfg, &prover.cfg.initial.join(",")));
    let initial = Candidate::new(&initial_label, &initial_label);

    let trajectory: Trajectory = run_loop(
        &mut prover,
        initial,
        cfg.max_iterations.max(1),
        move |transcript, prev| {
            let stack = parse_capture_output(transcript)?;
            if stack.goals.is_empty() {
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
            CapturedResidual::Observed(t) => (
                t.measure.normal_form().to_string(),
                t.exact.as_slice(),
                t.provenance.as_slice(),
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

    // Trajectory channels over the captured-goal residual measure.  An
    // unobservable attempt is excluded, not counted as zero: a capture we could
    // not read is not evidence that the residual fell.
    let unobservable = per_attempt
        .iter()
        .filter(|c| matches!(c, CapturedResidual::Unobservable(_)))
        .count();
    let measures: Vec<ResidualMeasure> = per_attempt
        .iter()
        .filter_map(|c| match c {
            CapturedResidual::Observed(t) => Some(t.measure.clone()),
            CapturedResidual::Closed => Some(ResidualTerms::zero(&cfg.task).measure),
            CapturedResidual::Unobservable(_) => None,
        })
        .collect();
    out.push_str(&format!(
        "\n_{unobservable} of {} attempt(s) unobservable; excluded from the channel series._\n",
        per_attempt.len()
    ));
    let channels = trajectory_channels(&measures);
    out.push_str("## Trajectory channels\n\n");
    out.push_str("| t | r_t | d_t | s_t |\n|---:|---:|---:|---:|\n");
    for point in &channels.points {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            point.iteration,
            point.r,
            point.d.map(|d| d.to_string()).unwrap_or_else(|| "-".to_string()),
            point.s.map(|s| s.to_string()).unwrap_or_else(|| "-".to_string())
        ));
    }
    for refusal in &channels.refusals {
        out.push_str(&format!("\n- refused: {}\n", refusal.reason));
    }
    let control = shuffled_search_control(&measures);
    out.push_str(&format!(
        "\nShuffled-residual search control: {}\n",
        control.verdict
    ));
    out.push_str(&format!(
        "- correct path: {:?}\n- shuffled path: {:?}\n",
        control.correct_path, control.shuffled_path
    ));

    // Trust is budget only: forecast/observed effect on the captured residual.
    let mut ledger = TrustLedger::default();
    let mut prev_missing: Option<i128> = None;
    for captured in &per_attempt {
        // Only an observed or genuinely closed attempt yields a residual
        // observation.  `Closed` is legitimately zero; an unobservable attempt
        // yields none at all, so it records no delta and leaves the previous
        // value untouched.  It can therefore never be counted as a fall.
        let missing = match captured {
            CapturedResidual::Observed(t) => Some(t.measure.normal_form()),
            CapturedResidual::Closed => Some(0),
            CapturedResidual::Unobservable(_) => None,
        };
        let Some(missing) = missing else { continue };
        if let Some(previous) = prev_missing {
            ledger.record("residual-refinement", 1, previous - missing);
        }
        prev_missing = Some(missing);
    }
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
                assert!(!reason.is_empty(), "an unobservable attempt carries its reason");
            }
            CapturedResidual::Observed(_) => panic!("unparsable input must not yield observed terms"),
            CapturedResidual::Closed => panic!("unparsable input must not be reported as closed"),
        }
    }
}
