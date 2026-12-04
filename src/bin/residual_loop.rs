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
    run_loop, shuffled_control, trajectory_channels, Candidate, Outcome, Prover, ResidualMeasure,
    Trajectory, TrustLedger,
};
use tekmerion::tools::residual::{
    classify_goal, parse_capture_output, refine_from_typed_residual, select_conjunct_for_residual,
    split_conjuncts, Goal, Residual, ResidualContext, Symbol,
};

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
    typed: Option<String>,
    refinement: Option<String>,
    outcome: Outcome,
}

struct HolProver {
    cfg: Config,
    calls: usize,
    notes: Rc<RefCell<Vec<AttemptNote>>>,
}

impl Prover for HolProver {
    fn attempt(&mut self, candidate: &Candidate) -> Result<(), String> {
        self.calls += 1;
        let n = self.calls;
        let answer_path = self.cfg.out_dir.join(format!("attempt_{n}.answer"));
        let emit = Command::new(&self.cfg.emit)
            .arg("--task")
            .arg(&self.cfg.task)
            .arg("--mode")
            .arg("answer")
            .arg("--out")
            .arg(&answer_path)
            .env("TEKMERION_LOOP_CONJUNCTS", &candidate.label)
            .current_dir(&self.cfg.repo)
            .output()
            .map_err(|e| format!("emit spawn: {e}"))?;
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
        // A tactic exception is never a close, even if the goal stack happens
        // to be empty afterwards: the official path requires the tactic to
        // return normally.  `===CLOSED===` is printed by
        // `tools/residual_capture.sh` only when the top goalstate's goal list
        // is empty; the `No subgoals` string is the diagnostic fallback.
        let had_exception = transcript.contains("===TACTIC EXCEPTION===");
        if !had_exception
            && (transcript.contains("===CLOSED===") || transcript.contains("No subgoals"))
        {
            self.notes.borrow_mut().push(AttemptNote {
                iteration: n,
                enabled: candidate.label.clone(),
                residual: String::new(),
                typed: None,
                refinement: None,
                outcome: Outcome::Closed,
            });
            Ok(())
        } else if transcript.contains("===RESIDUAL===") {
            self.notes.borrow_mut().push(AttemptNote {
                iteration: n,
                enabled: candidate.label.clone(),
                residual: residual_block(&transcript),
                typed: None,
                refinement: None,
                outcome: Outcome::Failed,
            });
            Err(transcript)
        } else {
            Err(format!(
                "attempt {n}: capture produced neither a residual nor a close (rc={:?})\n{transcript}",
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

fn measure_for(cfg: &Config, enabled: &BTreeSet<usize>) -> ResidualMeasure {
    let terms: Vec<(&str, usize, i64)> = cfg
        .names
        .iter()
        .enumerate()
        .filter(|(i, _)| !enabled.contains(i))
        .map(|(_, n)| (n.as_str(), 0usize, 1i64))
        .collect();
    let atoms: Vec<&str> = cfg.names.iter().map(|s| s.as_str()).collect();
    ResidualMeasure::with_basis("loop-invariant", &atoms, &[0], &terms)
}

fn run(cfg: Config) -> Result<(), String> {
    fs::create_dir_all(&cfg.out_dir).map_err(|e| format!("out-dir: {e}"))?;

    // A full-conjunct emission gives the invariant, the route facts and the
    // baseline answer.  It is not an attempt; it is the statement of what a
    // complete candidate contains.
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
    let invariant = extract_invariant(&full_text)
        .ok_or_else(|| "could not locate the loop invariant in the emitted answer".to_string())?;
    let conjuncts = split_conjuncts(&invariant);
    if conjuncts.len() != cfg.names.len() {
        return Err(format!(
            "invariant has {} conjunct(s) but {} names were given: {:?}",
            conjuncts.len(),
            cfg.names.len(),
            conjuncts
        ));
    }
    let ctx = context_from(&cfg, &full_log);

    let notes = Rc::new(RefCell::new(Vec::new()));
    let prover_notes = Rc::clone(&notes);
    let mut prover = HolProver {
        cfg: cfg.clone(),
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
    };
    let refine_notes = Rc::clone(&notes);
    let refine_ctx = ctx.clone();
    let refine_conjuncts = conjuncts.clone();
    let initial_label = label_for(&refine_cfg, &enabled_indices(&refine_cfg, &prover.cfg.initial.join(",")));
    let initial = Candidate::new(&initial_label, &initial_label);

    let trajectory: Trajectory = run_loop(
        &mut prover,
        initial,
        cfg.max_iterations.max(1),
        move |transcript, prev| {
            let stack = parse_capture_output(transcript)?;
            let goal: &Goal = stack.goals.first()?;
            let typed: Residual = classify_goal(goal, &refine_ctx);
            let enabled = enabled_indices(&refine_cfg, &prev.label);
            let selected = select_conjunct_for_residual(goal, &refine_conjuncts, &enabled);
            let mut next = enabled.clone();
            if let Some(idx) = selected {
                next.insert(idx);
                let refinement = format!(
                    "enable conjunct {} ({:?})",
                    idx, refine_conjuncts[idx]
                );
                let label = label_for(&refine_cfg, &next);
                if let Some(note) = refine_notes.borrow_mut().last_mut() {
                    note.typed = Some(typed.describe());
                    note.refinement = Some(refinement);
                }
                return Some(Candidate::new(&label, &label));
            }
            // Fall back to the semantic refinement when no invariant conjunct
            // matches (e.g. a shift carry boundary).
            let semantic = refine_from_typed_residual(&refine_ctx, &typed);
            if let Some(note) = refine_notes.borrow_mut().last_mut() {
                note.typed = Some(typed.describe());
                note.refinement = semantic
                    .map(|r| format!("{:?}", r.conjuncts))
                    .or(Some("none".to_string()));
            }
            let _ = semantic;
            None
        },
    );

    // Attach the typed classifications that were computed in the final
    // refinement attempt (the loop pushes notes as attempts happen).
    let mut out = String::new();
    out.push_str("# Residual closed-loop trajectory\n\n");
    out.push_str(&format!("- task: `{}`\n- arch: `{}`\n", cfg.task, cfg.arch));
    out.push_str(&format!(
        "- invariant conjuncts: {}\n",
        cfg.names.join(", ")
    ));
    out.push_str(&format!("- max iterations: {}\n\n", cfg.max_iterations));
    out.push_str("## Attempts\n\n");
    for note in notes.borrow().iter() {
        out.push_str(&format!(
            "### Attempt {}\n\n- enabled: `{}`\n- outcome: `{:?}`\n",
            note.iteration, note.enabled, note.outcome
        ));
        if let Some(typed) = &note.typed {
            out.push_str(&format!("- typed residual: `{}`\n", typed));
        }
        if let Some(refinement) = &note.refinement {
            out.push_str(&format!("- refinement: {}\n", refinement));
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

    // Trajectory channels over the invariant-deficit measure.
    let measures: Vec<ResidualMeasure> = trajectory
        .records
        .iter()
        .map(|r| measure_for(&cfg, &enabled_indices(&cfg, &r.candidate)))
        .collect();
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
    let control = shuffled_control(&measures);
    out.push_str(&format!(
        "\nShuffled-residual control: {}\n",
        control.verdict
    ));

    // Trust is budget only: forecast/observed effect on the deficit.
    let mut ledger = TrustLedger::default();
    let mut prev_missing: Option<i128> = None;
    for note in notes.borrow().iter() {
        let missing = measure_for(&cfg, &enabled_indices(&cfg, &note.enabled))
            .normal_form();
        if let Some(previous) = prev_missing {
            ledger.record("conjunct-selection", 1, previous - missing);
        }
        prev_missing = Some(missing);
    }
    out.push_str("\n## Trust (budget only)\n\n");
    if let Some(entry) = ledger.entry("conjunct-selection") {
        out.push_str(&format!(
            "- mechanism `conjunct-selection`: observations={}, forecast_total={}, observed_total={}, budget={}\n",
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
