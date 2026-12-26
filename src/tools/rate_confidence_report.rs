//! Native port of `tools/rate_confidence_report.py` (T11.131.7b).
//!
//! Builds or checks the committed Wilson confidence-interval report from the
//! committed repository evidence, using the native `rate_stats` Wilson
//! implementation. **Not on the verdict path; no Python runtime dependency.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::measurement_util::{self, py_float_repr, PValue};
use crate::tools::rate_stats;

pub const CONF: f64 = 0.95;
const JSON_OUT_REL: &str = "research/axis-a/rate-confidence-intervals.json";
const MD_OUT_REL: &str = "research/axis-a/rate-confidence-intervals.md";

fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

struct Ctx {
    repo: PathBuf,
}

impl Ctx {
    fn path(&self, rel: &str) -> PathBuf {
        self.repo.join(rel)
    }

    fn read_text(&self, rel: &str) -> Result<String, String> {
        fs::read_to_string(self.path(rel)).map_err(|error| format!("cannot read {rel}: {error}"))
    }

    fn read_json(&self, rel: &str) -> Result<PValue, String> {
        let text = self.read_text(rel)?;
        measurement_util::read_json_str_py(&text)
            .map_err(|error| format!("cannot decode {rel}: {error}"))
    }

    fn find_lines(&self, rel: &str, needle: &str) -> Result<Vec<i64>, String> {
        let text = self.read_text(rel)?;
        let mut out = Vec::new();
        for (index, line) in gov_util::splitlines_py(&text).iter().enumerate() {
            if line.contains(needle) {
                out.push((index + 1) as i64);
            }
        }
        Ok(out)
    }

    fn find_line_one(&self, rel: &str, needle: &str) -> Result<i64, String> {
        let hits = self.find_lines(rel, needle)?;
        hits.first()
            .copied()
            .ok_or_else(|| format!("needle not found in {rel}: {}", gov_util::py_repr(needle)))
    }

    fn read_csv(
        &self,
        rel: &str,
    ) -> Result<Vec<std::collections::BTreeMap<String, String>>, String> {
        let text = self.read_text(rel)?;
        csv::parse_dicts(&text).map_err(|error| format!("cannot parse CSV {rel}: {error}"))
    }
}

fn get_path<'a>(value: &'a PValue, path: &[&str]) -> Result<&'a PValue, String> {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .ok_or_else(|| format!("missing field {key} in {}", path.join(".")))?;
    }
    Ok(current)
}

fn py_int(value: &PValue, label: &str) -> Result<i64, String> {
    match value {
        PValue::Int(number) => Ok(*number),
        PValue::UInt(number) => {
            i64::try_from(*number).map_err(|_| format!("cannot convert {label} to int"))
        }
        PValue::Float(number) => Ok(*number as i64),
        PValue::Bool(flag) => Ok(if *flag { 1 } else { 0 }),
        PValue::Str(text) => text
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("invalid int for {label}: {text}")),
        _ => Err(format!("invalid int for {label}")),
    }
}

fn py_float(value: &PValue, label: &str) -> Result<f64, String> {
    match value {
        PValue::Float(number) => Ok(*number),
        PValue::Int(number) => Ok(*number as f64),
        PValue::UInt(number) => Ok(*number as f64),
        PValue::Str(text) => text
            .trim()
            .parse::<f64>()
            .map_err(|_| format!("invalid float for {label}: {text}")),
        _ => Err(format!("invalid float for {label}")),
    }
}

fn json_int(value: &PValue, path: &[&str]) -> Result<i64, String> {
    py_int(get_path(value, path)?, &path.join("."))
}

fn json_float(value: &PValue, path: &[&str]) -> Result<f64, String> {
    py_float(get_path(value, path)?, &path.join("."))
}

fn json_str<'a>(value: &'a PValue, path: &[&str]) -> Result<&'a str, String> {
    get_path(value, path)?
        .as_str()
        .ok_or_else(|| format!("expected string at {}", path.join(".")))
}

fn src(
    path: &str,
    field: Option<&str>,
    lines: Option<&[i64]>,
    note: Option<&str>,
) -> Result<PValue, String> {
    let mut members: Vec<(String, PValue)> = vec![("path".into(), PValue::str(path))];
    if let Some(field) = field {
        members.push(("field".into(), PValue::str(field)));
    }
    if let Some(lines) = lines {
        if !lines.is_empty() {
            members.push((
                "lines".into(),
                PValue::Arr(lines.iter().map(|line| PValue::Int(*line)).collect()),
            ));
        }
    }
    if let Some(note) = note {
        members.push(("note".into(), PValue::str(note)));
    }
    if field.is_none() && lines.map(|l| l.is_empty()).unwrap_or(true) {
        return Err(format!("source for {path} needs field or lines"));
    }
    Ok(PValue::Obj(members))
}

fn entry(
    id: &str,
    label: &str,
    k: i64,
    n: i64,
    kind: &str,
    scope: &str,
    sources: Vec<PValue>,
    notes: Option<&str>,
) -> Result<PValue, String> {
    let w = rate_stats::wilson_interval(k, n, CONF)
        .map_err(|error| format!("wilson error for {id}: {}", error.message()))?;
    let defined = w.get_bool("defined").unwrap_or(false);
    if !defined {
        return Err(format!("rate {id} has no trials"));
    }
    let mut members: Vec<(String, PValue)> = vec![
        ("id".into(), PValue::str(id)),
        ("label".into(), PValue::str(label)),
        ("k".into(), PValue::Int(k)),
        ("n".into(), PValue::Int(n)),
        ("kind".into(), PValue::str(kind)),
        ("scope".into(), PValue::str(scope)),
        ("source".into(), PValue::Arr(sources)),
        (
            "wilson_95".into(),
            PValue::Obj(vec![
                (
                    "estimate".into(),
                    w.get("estimate").cloned().unwrap_or(PValue::Null),
                ),
                ("low".into(), w.get("low").cloned().unwrap_or(PValue::Null)),
                (
                    "high".into(),
                    w.get("high").cloned().unwrap_or(PValue::Null),
                ),
                ("z".into(), w.get("z").cloned().unwrap_or(PValue::Null)),
                ("defined".into(), PValue::Bool(defined)),
            ]),
        ),
    ];
    if let Some(notes) = notes {
        members.push(("notes".into(), PValue::str(notes)));
    }
    Ok(PValue::Obj(members))
}

fn build_rates(ctx: &Ctx) -> Result<(Vec<PValue>, Vec<PValue>), String> {
    let mut rates: Vec<PValue> = Vec::new();

    // --- mutation evidence (XCII.747) ---
    let fast_path = "research/experiments/xcii747/fast-results.json";
    let fast = ctx.read_json(fast_path)?;
    let killed_fast = json_int(&fast, &["killed_fast"])?;
    let survived_fast = json_int(&fast, &["survived_fast"])?;
    let mutants = json_int(&fast, &["mutant_count"])?;
    if json_str(&fast, &["fast_mutation_score"])? != format!("{killed_fast}/{mutants}") {
        return Err("fast_mutation_score disagrees with killed_fast/mutant_count".into());
    }
    if killed_fast + survived_fast != mutants {
        return Err("killed_fast + survived_fast != mutant_count".into());
    }
    let m_receipt = "research/receipts/xcii747-mutation-harness.md";
    rates.push(entry(
        "mutation_fast_killed",
        "Mutation campaign killed (fast concrete counterexample search)",
        killed_fast,
        mutants,
        "deterministic-campaign",
        "Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; 100 deterministic instruction mutants of the committed private dev-corpus routine, 91 killed by bounded concrete counterexample search (never a proof).",
        vec![
            src(fast_path, Some("killed_fast / mutant_count (and fast_mutation_score)"), None, None)?,
            src(
                m_receipt,
                None,
                Some(&[
                    ctx.find_line_one(m_receipt, "**91/100 were killed**")?,
                    ctx.find_line_one(m_receipt, "fast killed=91/100")?,
                ]),
                None,
            )?,
        ],
        Some("Census of all 100 generated mutants, not a random sample; bounded development oracle."),
    )?);
    rates.push(entry(
        "mutation_fast_survivors",
        "Mutation campaign recorded survivors (equivalence ledger)",
        survived_fast,
        mutants,
        "deterministic-campaign",
        "Same 100-mutant development-fixture campaign; 9 survivors recorded with explicit equivalence reasons under the row precondition/dead final carry, not silently dropped.",
        vec![
            src(fast_path, Some("survived_fast / mutant_count"), None, None)?,
            src(
                m_receipt,
                None,
                Some(&[ctx.find_line_one(m_receipt, "9 recorded equivalent-run survivor entries")?]),
                None,
            )?,
        ],
        Some("Complement of killed_fast in the same deterministic mutant set; equivalence reasons in fast-results.json."),
    )?);

    let kernel_dir = ctx.path("research/experiments/xcii747/kernel");
    let mut kernel_files: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&kernel_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".json") {
                kernel_files.push((name, entry.path()));
            }
        }
    }
    kernel_files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut kernel_records: Vec<PValue> = Vec::new();
    let mut kernel_sources: Vec<PValue> = Vec::new();
    for (name, _path) in &kernel_files {
        let rel = format!("research/experiments/xcii747/kernel/{name}");
        let record = ctx.read_json(&rel)?;
        kernel_sources.push(src(
            &rel,
            Some("killed == true and status == 'killed_kernel_or_adjudicator'"),
            None,
            None,
        )?);
        kernel_records.push(record);
    }
    let kernel_killed = kernel_records
        .iter()
        .filter(|record| {
            record.get_bool("killed") == Some(true)
                && record.get_str("status") == Some("killed_kernel_or_adjudicator")
        })
        .count() as i64;
    kernel_sources.push(src(
        m_receipt,
        None,
        Some(&[
            ctx.find_line_one(m_receipt, "**5-mutant kernel/adjudicator subset was")?,
            ctx.find_line_one(m_receipt, "kernel-subset mutation score is **5/5")?,
        ]),
        None,
    )?);
    rates.push(entry(
        "mutation_kernel_subset_killed",
        "Bounded kernel/adjudicator mutation subset refused (killed)",
        kernel_killed,
        kernel_records.len() as i64,
        "deterministic-subset",
        "Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; bounded 5-mutant representative subset (M013, M043, M050, M052, M059) run through sealed_capture -> HOL kernel -> adjudicate; all 5 refused by kernel/adjudicator.",
        kernel_sources,
        Some("Chosen representative subset, not a random sample; the other 95 mutants have fast-counterexample-only evidence."),
    )?);

    let stmt_path = "research/experiments/xcii747/statements.json";
    let stmt = ctx.read_json(stmt_path)?;
    let stmt_refused = json_int(&stmt, &["refused_count"])?;
    let stmt_total = json_int(&stmt, &["total"])?;
    if json_str(&stmt, &["refusal_score"])? != format!("{stmt_refused}/{stmt_total}") {
        return Err("statement refusal_score disagrees with refused_count/total".into());
    }
    rates.push(entry(
        "mutation_statement_refusal",
        "Weak/loose statement mutants refused",
        stmt_refused,
        stmt_total,
        "deterministic-subset",
        "Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; two deliberately weakened/loosened statement mutants (S1 weaken conclusion, S2 loosen precondition) refused 2/2 by the sealed binding checker (rc=4) and adjudicator ConclusionMismatch (rc=1).",
        vec![
            src(stmt_path, Some("refused_count / total (and refusal_score)"), None, None)?,
            src(
                m_receipt,
                None,
                Some(&[
                    ctx.find_line_one(m_receipt, "mutation_harness: statement refused=2/2")?,
                    ctx.find_line_one(m_receipt, "Statement refusal score: **2/2**")?,
                ]),
                None,
            )?,
        ],
        Some("Deterministic two-mutant specification campaign, not a random sample."),
    )?);

    // --- paired performance gate (XCII.735) ---
    let perf_path = "research/receipts/xcii735-sealed-performance-gate-report.json";
    let perf = ctx.read_json(perf_path)?;
    let ev = get_path(
        &perf,
        &["fields", "improvement_statistically_supported", "evidence"],
    )?;
    let pos = json_int(ev, &["positive_pairs"])?;
    let neg = json_int(ev, &["negative_pairs"])?;
    let ties = json_int(ev, &["ties"])?;
    let samples = json_int(ev, &["samples"])?;
    if pos + neg + ties != samples {
        return Err("paired perf pair counts do not sum to samples".into());
    }
    let perf_receipt = "research/receipts/xcii735-sealed-performance-gate.md";
    rates.push(entry(
        "paired_perf_wins",
        "Paired fresh-process performance wins (optimized vs baseline)",
        pos,
        samples,
        "paired-sample",
        "Sealed performance-gate candidate incremental residual-directed discovery (DSFB) schedule vs full recompute on the committed fixture; 11 paired fresh-process elapsed-time samples with deterministic alternating order; exact two-sided sign test p=0.0009765625.",
        vec![
            src(
                perf_path,
                Some("fields.improvement_statistically_supported.evidence.positive_pairs / .samples (also benchmarks.statistics.positive_pairs / samples)"),
                None,
                None,
            )?,
            src(
                perf_receipt,
                None,
                Some(&[
                    ctx.find_line_one(perf_receipt, "11/11 paired wins")?,
                    ctx.find_line_one(perf_receipt, "positive `11`, negative `0`, ties `0`")?,
                ]),
                None,
            )?,
        ],
        Some("Isolated tool measurement, not a HOL/kernel proof-time claim; all 11 pairs favor optimized."),
    )?);

    // --- private witness kernel checks (XCII.719, XCII.720) ---
    for (id, label, manifest_rel, receipt_rel, theorem_prefix, scope) in [
        (
            "tomont_real_private_witnesses_checked",
            "Private tomont-real witnesses kernel-checked",
            "research/dev-corpus/tomont-real/sealed-manifest.json",
            "research/receipts/xcii719-tomont-real-witnesses.md",
            "P_TOMONT_REAL_",
            "Three private synthetic tomont-real development-corpus witnesses (ARM p384-like, ARM p521-like, x86 p384-like) kernel-checked with ===VERDICT=== status=checked (kernel/adjudicator rc=0); not benchmark targets and not a random sample.",
        ),
        (
            "cmul_real_private_witnesses_checked",
            "Private cmul-real witnesses kernel-checked",
            "research/dev-corpus/cmul-real/sealed-manifest.json",
            "research/receipts/xcii720-cmul-real-witnesses.md",
            "P_CMUL_REAL_",
            "Two private synthetic full-reduction cmul development-corpus witnesses (x86 p384-like, x86 p521-like) kernel-checked with ===VERDICT=== status=checked (kernel/adjudicator rc=0); not benchmark targets and not a random sample.",
        ),
    ] {
        let manifest = ctx.read_json(manifest_rel)?;
        let tasks = manifest
            .get("tasks")
            .and_then(PValue::as_arr)
            .ok_or_else(|| format!("{id}: missing tasks"))?;
        let n = tasks.len() as i64;
        let checked_lines = ctx.find_lines(
            receipt_rel,
            &format!("===VERDICT=== status=checked theorem={theorem_prefix}"),
        )?;
        let k = checked_lines.len() as i64;
        if n != k {
            return Err(format!(
                "{id}: manifest tasks={n} but checked receipt lines={k}"
            ));
        }
        if tasks
            .iter()
            .any(|task| task.get_str("status") != Some("valid"))
        {
            return Err(format!("{id}: manifest task status not valid"));
        }
        rates.push(entry(
            id,
            label,
            k,
            n,
            "deterministic-subset",
            scope,
            vec![
                src(manifest_rel, Some("tasks (all status=valid; length)"), None, None)?,
                src(
                    receipt_rel,
                    Some(&format!(
                        "===VERDICT=== status=checked theorem={theorem_prefix}*"
                    )),
                    Some(&checked_lines),
                    None,
                )?,
            ],
            Some("Development corpus witness check; not benchmark coverage or admission."),
        )?);
    }

    // --- answer self-containment and evidence completeness ---
    let sc_path = "research/axis-a/answer-self-containment.json";
    let sc = ctx.read_json(sc_path)?;
    let sc_sum = get_path(&sc, &["summary"])?;
    let k_sc = json_int(sc_sum, &["self_contained_rows"])?;
    let n_sc = json_int(sc_sum, &["scanned_rows"])?;
    let sc_unbound = json_int(sc_sum, &["unbound_rows"])?;
    let sc_accepted = json_int(sc_sum, &["accepted_rows"])?;
    if sc_unbound + k_sc != n_sc || sc_accepted != n_sc {
        return Err("answer self-containment counts inconsistent".into());
    }
    let sc_report = "research/axis-a/answer-self-containment.md";
    let sc_scope = format!(
        "Static scanner over all {n_sc} accepted rows in research/axis-a/coverage.csv; answer.fed / statement.txt bytes against committed allowlist; {k_sc} self-contained, {sc_unbound} unbound. Not a proof, replay or admission rate."
    );
    let sc_field = format!(
        "summary.self_contained_rows / summary.scanned_rows (summary.accepted_rows={sc_accepted}, summary.unbound_rows={sc_unbound})"
    );
    let sc_lines = vec![
        ctx.find_line_one(sc_report, &format!("- self-contained rows: **{k_sc}**"))?,
        ctx.find_line_one(sc_report, &format!("- accepted rows: **{n_sc}**"))?,
    ];
    rates.push(entry(
        "answer_self_containment",
        "Accepted answers self-contained against public query + allowlist",
        k_sc,
        n_sc,
        "census",
        &sc_scope,
        vec![
            src(sc_path, Some(&sc_field), None, None)?,
            src(sc_report, None, Some(&sc_lines), None)?,
        ],
        Some(
            "Full census of accepted rows; unbound identifiers are fail-closed, not repaired here.",
        ),
    )?);

    let comp_path = "research/axis-a/evidence-record-completeness.json";
    let comp = ctx.read_json(comp_path)?;
    let comp_sum = get_path(&comp, &["summary"])?;
    let k_comp = json_int(comp_sum, &["fully_complete_rows"])?;
    let n_comp = json_int(comp_sum, &["rows"])?;
    let comp_gap_rows = json_int(comp_sum, &["gap_rows"])?;
    let comp_gaps = json_int(comp_sum, &["gaps"])?;
    if k_comp != n_comp - comp_gap_rows {
        return Err("evidence-record completeness counts inconsistent".into());
    }
    let comp_report = "research/axis-a/evidence-record-completeness.md";
    let comp_scope = format!(
        "Audit of recorded component presence and internal consistency over {n_comp} accepted rows and 17 components; {k_comp} fully complete rows, {comp_gap_rows} gap rows ({comp_gaps} named gaps). Establishes recorded digests/internal consistency only, not replay or logical closure."
    );
    let comp_field =
        format!("summary.fully_complete_rows / summary.rows (summary.gap_rows={comp_gap_rows})");
    let comp_lines = ctx.find_lines(
        comp_report,
        &format!("evidence_record_complete {k_comp}/{n_comp}"),
    )?;
    rates.push(entry(
        "evidence_record_completeness",
        "Evidence records complete (17 recorded components, internal consistency)",
        k_comp,
        n_comp,
        "census",
        &comp_scope,
        vec![
            src(comp_path, Some(&comp_field), None, None)?,
            src(comp_report, None, Some(&comp_lines), None)?,
        ],
        Some("Census of recorded evidence metadata, not a re-executed proof rate."),
    )?);

    let replay_path = "research/axis-a/self-containment-replay.json";
    let replay = ctx.read_json(replay_path)?;
    let r_sum = get_path(&replay, &["summary"])?;
    let k_ro = json_int(r_sum, &["overall_pass_rows"])?;
    let n_ro = json_int(r_sum, &["accepted_rows"])?;
    let fail_ro = json_int(r_sum, &["overall_fail_rows"])?;
    let verified_ro = json_int(r_sum, &["replay_verified_rows"])?;
    let evidence_ro = json_int(r_sum, &["evidence_derived_rows"])?;
    if k_ro != json_int(r_sum, &["static_self_contained_rows"])? {
        return Err("replay overall pass differs from static self-contained count".into());
    }
    let replay_scope = format!(
        "All {n_ro} accepted rows in the deterministic self-containment replay matrix: {k_ro} observation-pass/self-contained, {fail_ro} refusal-fail/unbound; {verified_ro} rows re-executed with real no-prefix sealed captures and {evidence_ro} rows are explicitly evidence-derived."
    );
    let replay_field = format!(
        "summary.overall_pass_rows / summary.accepted_rows (summary.overall_fail_rows={fail_ro})"
    );
    let replay_notes = format!(
        "Matrix overall count; only the {verified_ro}-row replay subset is freshly re-executed."
    );
    rates.push(entry(
        "self_containment_replay_overall",
        "Self-containment replay matrix overall pass",
        k_ro,
        n_ro,
        "census",
        &replay_scope,
        vec![src(replay_path, Some(&replay_field), None, None)?],
        Some(replay_notes.as_str()),
    )?);
    let k_rp = json_int(r_sum, &["replay_verified_pass_rows"])?;
    let n_rp = json_int(r_sum, &["replay_verified_rows"])?;
    let fail_rp = json_int(r_sum, &["replay_verified_fail_rows"])?;
    let blocked_rp = json_int(r_sum, &["replay_verified_blocked_rows"])?;
    if fail_rp + k_rp != n_rp {
        return Err("replay subset counts inconsistent".into());
    }
    let subset_scope = format!(
        "Bounded {n_rp}-row subset re-executed with real sequential no-prefix sealed captures ({k_rp} pass, {fail_rp} unbound fail, {blocked_rp} blocked); the other {evidence_ro} rows are evidence-derived, not freshly replayed."
    );
    let subset_field = format!(
        "summary.replay_verified_pass_rows / summary.replay_verified_rows (summary.replay_verified_fail_rows={fail_rp})"
    );
    let subset_notes = format!(
        "Bounded subset selected for re-execution, not a random sample of all {n_ro} rows."
    );
    rates.push(entry(
        "self_containment_replay_subset",
        "Bounded real no-prefix self-containment replay subset passed",
        k_rp,
        n_rp,
        "deterministic-subset",
        &subset_scope,
        vec![src(replay_path, Some(&subset_field), None, None)?],
        Some(subset_notes.as_str()),
    )?);

    // --- coverage ---
    let cov_path = "research/axis-a/coverage-summary.json";
    let cov = ctx.read_json(cov_path)?;
    let k_cov = json_int(&cov, &["official_accepted"])?;
    let n_cov = json_int(&cov, &["total"])?;
    let cov_unsupported = json_int(&cov, &["unsupported"])?;
    let cov_failure = json_int(&cov, &["official_failure"])?;
    let cov_superseded = json_int(&cov, &["superseded"])?;
    let cov_rows = ctx.read_csv("research/axis-a/coverage.csv")?;
    let csv_acc = cov_rows
        .iter()
        .filter(|row| row.get("status").map(String::as_str) == Some("official_accepted"))
        .count() as i64;
    if csv_acc != k_cov || cov_rows.len() as i64 != n_cov {
        return Err(format!(
            "coverage-summary ({k_cov}/{n_cov}) disagrees with coverage.csv ({csv_acc}/{})",
            cov_rows.len()
        ));
    }
    rates.push(entry(
        "coverage_official_accepted",
        "Official-accepted coverage rows",
        k_cov,
        n_cov,
        "census",
        &format!(
            "Committed benchmark task ledger research/axis-a/coverage.csv: {k_cov} official_accepted rows out of {n_cov} tasks ({cov_unsupported} unsupported, {cov_failure} official_failure, {cov_superseded} superseded). Census of the full ledger, not a sampled estimate."
        ),
        vec![
            src(cov_path, Some("official_accepted / total"), None, None)?,
            src(
                "research/axis-a/coverage.csv",
                Some("status column: official_accepted count / total rows"),
                None,
                None,
            )?,
        ],
        Some("Cross-checked against coverage.csv at generation time; no coverage change is claimed by this task."),
    )?);
    for arch in ["arm", "x86"] {
        let a = get_path(&cov, &["by_arch", arch])?;
        let k_a = json_int(a, &["accepted"])?;
        let n_a = json_int(a, &["accepted"])?
            + json_int(a, &["official_failure"])?
            + json_int(a, &["superseded"])?
            + json_int(a, &["unsupported"])?;
        rates.push(entry(
            &format!("coverage_{arch}_accepted"),
            &format!("Official-accepted coverage rows ({arch})"),
            k_a,
            n_a,
            "census",
            &format!(
                "Committed coverage ledger breakdown for {arch}: {k_a} official_accepted of {n_a} {arch} rows."
            ),
            vec![src(
                cov_path,
                Some(&format!(
                    "by_arch.{arch} (accepted / accepted+official_failure+superseded+unsupported)"
                )),
                None,
                None,
            )?],
            Some("Census breakdown of coverage_official_accepted."),
        )?);
    }

    // --- protected reserve attempts and reserve protocol reports ---
    let r1_path = "research/sealed/reserve1/sealed-results.csv";
    let r1_rows = ctx.read_csv(r1_path)?;
    let k_r1 = r1_rows
        .iter()
        .filter(|row| row.get("observed_outcome").map(String::as_str) == Some("proved"))
        .count() as i64;
    let n_r1 = r1_rows.len() as i64;
    let r1_lines: Vec<i64> = (2..(2 + n_r1)).collect();
    rates.push(entry(
        "reserve1_proved",
        "Protected reserve1 jailed run proved",
        k_r1,
        n_r1,
        "protected-reserve-attempt",
        "Reserve1 protected reserve spend: 4 selected targets, one jailed attempt each, all 4 refused at the classifier/emitter (expected_outcome=proved, observed_outcome=refused). Protected reserve attempt, not a development sample.",
        vec![src(
            r1_path,
            Some("observed_outcome column: proved count / 4 rows"),
            Some(&r1_lines),
            None,
        )?],
        Some("Original record in XCII.641; this report only converts the committed CSV counts."),
    )?);

    let r2_path = "research/sealed/reserve2/sealed-results-normalized.csv";
    let r2_rows = ctx.read_csv(r2_path)?;
    let k_r2 = r2_rows
        .iter()
        .filter(|row| row.get("observed_outcome").map(String::as_str) == Some("emitted"))
        .count() as i64;
    let n_r2 = r2_rows.len() as i64;
    if r2_rows
        .iter()
        .any(|row| row.get("kernel_verdict").map(String::as_str) != Some("residual"))
    {
        return Err("unexpected reserve2 normalized kernel_verdict".into());
    }
    let r2_md = "research/axis-a/sealed-reserve.md";
    let r2_lines: Vec<i64> = (2..(2 + n_r2)).collect();
    rates.push(entry(
        "reserve2_emitted",
        "Protected reserve2 jailed run emitted answers",
        k_r2,
        n_r2,
        "protected-reserve-attempt",
        "Reserve2 protected reserve spend: 3 selected x86 de-Montgomery targets, one jailed attempt each; all 3 emitted an answer (emitted 3/3) and all 3 left a DISCH_TAC kernel residual in that run. Emitted is not kernel-checked; later repair/admission is separate history.",
        vec![
            src(
                r2_path,
                Some("observed_outcome column: emitted count / 3 rows (kernel_verdict=residual for all 3)"),
                Some(&r2_lines),
                None,
            )?,
            src(
                r2_md,
                None,
                Some(&[ctx.find_line_one(r2_md, "jailed run emitted 3/3 answers")?]),
                None,
            )?,
        ],
        Some("Protected reserve2 attempt; kernel closure at the recorded run was 0/3 and is not claimed here."),
    )?);

    let rv4_path = "research/axis-a/reserve-target-contracts-v4.json";
    let rv4 = ctx.read_json(rv4_path)?;
    let k_rv4 = json_int(&rv4, &["counts", "v4_supported"])?;
    let n_rv4 = json_int(&rv4, &["counts", "total"])?;
    if k_rv4 + json_int(&rv4, &["counts", "v4_unsupported"])? != n_rv4 {
        return Err("v4 target contract counts inconsistent".into());
    }
    rates.push(entry(
        "reserve_v4_contract_supported",
        "Reserve targets with v4 public-query contracts",
        k_rv4,
        n_rv4,
        "census",
        "Reserve corpus target registry: 5 of 33 reserve targets have a v4 public-query precondition/modulus-class contract; the other 28 are unsupported/fail-closed. Contract coverage census, not spend success or eligibility.",
        vec![src(
            rv4_path,
            Some("counts.v4_supported / counts.total (counts.v4_unsupported=28)"),
            None,
            None,
        )?],
        Some("A v4 contract is a prerequisite for eligibility, not a proof or success rate."),
    )?);

    // --- arm registry coverage and sealed diagnostic populations ---
    let arm_path = "research/axis-a/arm-registry-coverage.json";
    let arm = ctx.read_json(arm_path)?;
    let asum = get_path(&arm, &["summary"])?;
    let k_arm = json_int(asum, &["recognised"])?;
    let n_arm = json_int(asum, &["arm_rows"])?;
    let missing_arm = json_int(asum, &["missing"])?;
    if k_arm + missing_arm != n_arm {
        return Err("arm registry counts inconsistent".into());
    }
    let arm_md = "research/axis-a/arm-registry-coverage.md";
    rates.push(entry(
        "arm_registry_recognised",
        "ARM coverage rows recognised by emitter operation registry",
        k_arm,
        n_arm,
        "census",
        &format!(
            "ARM rows in coverage.csv admitted to the emitter operation registry (not a close and not a checked theorem): {k_arm} recognised of {n_arm} ARM rows, {missing_arm} missing."
        ),
        vec![
            src(
                arm_path,
                Some(&format!(
                    "summary.recognised / summary.arm_rows (summary.missing={missing_arm})"
                )),
                None,
                None,
            )?,
            src(
                arm_md,
                None,
                Some(&[ctx.find_line_one(
                    arm_md,
                    &format!("- Recognised: **{k_arm}/{n_arm}**"),
                )?]),
                None,
            )?,
        ],
        Some("Registry admission census only; no control-flow-close or kernel claim."),
    )?);
    let k_census = json_int(asum, &["census_recognised"])?;
    let n_census = json_int(asum, &["census_rows"])?;
    rates.push(entry(
        "sealed_census_registry_recognised",
        "Sealed diagnostic census rows recognised by emitter registry",
        k_census,
        n_census,
        "census",
        "Diagnostic sealed census (18 rows) recognised by the operation registry; this is a registry admission diagnostic, not a proof outcome.",
        vec![
            src(
                arm_path,
                Some("summary.census_recognised / summary.census_rows"),
                None,
                None,
            )?,
            src(
                arm_md,
                None,
                Some(&[ctx.find_line_one(arm_md, "census_registry_recognised 18/18")?]),
                None,
            )?,
        ],
        Some("Diagnostic census, not independent synthesis."),
    )?);

    let sealed_path = "research/axis-a/sealed-report.json";
    let sealed = ctx.read_json(sealed_path)?;
    for (pop, label) in [
        (
            "pilot",
            "Sealed pilot development-fixture single-attempt success",
        ),
        (
            "population2",
            "Sealed population2 development-fixture single-attempt success",
        ),
    ] {
        let pobj = get_path(&sealed, &["populations", pop])?;
        let k_s = json_int(pobj, &["single_attempt_success"])?;
        let n_s = json_int(pobj, &["targets"])?;
        if json_int(pobj, &["emitted"])? != k_s || json_int(pobj, &["refused"])? != n_s {
            return Err(format!("sealed {pop} counts inconsistent"));
        }
        rates.push(entry(
            &format!("sealed_{pop}_single_attempt_success"),
            label,
            k_s,
            n_s,
            "development-fixture-census",
            &format!(
                "Recorded sealed {pop} diagnostic population ({n_s} targets, one attempt per target at the recorded 8G cap): 0 answers emitted, all refused. Published development fixture; not a protected reserve attempt and not independent synthesis."
            ),
            vec![src(
                sealed_path,
                Some(&format!(
                    "populations.{pop}.single_attempt_success / populations.{pop}.targets"
                )),
                None,
                None,
            )?],
            Some("Diagnostic census only; no kernel verdict asserted."),
        )?);
    }

    let dep_path = "research/axis-a/dependency-sweep.json";
    let dep = ctx.read_json(dep_path)?;
    let k_dep = json_int(&dep, &["totals", "judge_ok"])?;
    let n_dep = json_int(&dep, &["evaluator", "judged"])?;
    if json_int(&dep, &["totals", "judge_fail"])? != 0 {
        return Err("dependency sweep judge_fail is not zero".into());
    }
    rates.push(entry(
        "dependency_sweep_judge_ok",
        "Opt-in dependency-addressed answers judged OK",
        k_dep,
        n_dep,
        "deterministic-subset",
        "Judge sweep of opt-in dependency-addressed answers for 210 generated accepted tasks: 109 answers reached the official judge and all 109 returned OK; 25 were syntactically refused and 76 were not run because the 5400 s wall timeout killed the evaluator. Subset of judged answers, not overall coverage.",
        vec![src(
            dep_path,
            Some("totals.judge_ok / evaluator.judged (totals.judge_fail=0)"),
            None,
            None,
        )?],
        Some("Historical report snapshot; the subset is the 109 judged answers only; not a coverage revision."),
    )?);

    // --- disclosure overlap census ---
    let disc_md = "research/axis-a/disclosure-overlap.md";
    let disc_text = ctx.read_text(disc_md)?;
    let disc_lines: Vec<&str> = gov_util::splitlines_py(&disc_text);
    for (id, label, anchor) in [
        (
            "disclosure_overlap_in_82",
            "Census targets in the 82",
            "Census targets in the 82",
        ),
        (
            "disclosure_already_exposed",
            "Census targets already in the existing exposure ledger",
            "Census targets already in the existing exposure ledger",
        ),
        (
            "disclosure_heldout_marker",
            "Census targets carrying a default held-out marker",
            "Census targets carrying a default held-out marker",
        ),
    ] {
        let hits: Vec<(usize, &str)> = disc_lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.contains(anchor))
            .map(|(index, line)| (index + 1, *line))
            .collect();
        if hits.len() != 1 {
            return Err(format!(
                "disclosure-overlap anchor {} matched {} lines",
                gov_util::py_repr(anchor),
                hits.len()
            ));
        }
        let (lineno, line) = hits[0];
        let Some((k, n)) = extract_ratio(line) else {
            return Err(format!(
                "no k/n in disclosure-overlap line {lineno}: {}",
                gov_util::py_repr(line)
            ));
        };
        rates.push(entry(
            id,
            label,
            k,
            n,
            "census",
            "Disclosure-overlap census of the 35 census targets against the 82-name allowlist, existing exposure ledger and default held-out markers; not a success rate.",
            vec![src(disc_md, Some(anchor), Some(&[lineno as i64]), None)?],
            Some("Derived from the committed diagnostic markdown line with regex-extracted k/n."),
        )?);
    }

    // --- top-level mutation/lifecycle summary reports ---
    let mut_path = "mutation-report.json";
    let mut_doc = ctx.read_json(mut_path)?;
    let k_mut = json_int(&mut_doc, &["killed"])?;
    let n_mut = json_int(&mut_doc, &["valid_mutants"])?;
    if k_mut + json_int(&mut_doc, &["survived"])? + json_int(&mut_doc, &["invalid_mutants"])?
        != n_mut
    {
        return Err("mutation-report counts inconsistent".into());
    }
    if (json_float(&mut_doc, &["mutation_score"])? - (k_mut as f64 / n_mut as f64)).abs() > 1e-12 {
        return Err("mutation-report mutation_score inconsistent".into());
    }
    rates.push(entry(
        "refusal_site_mutation_killed",
        "Refusal-site mutation score (top-level mutation report)",
        k_mut,
        n_mut,
        "deterministic-campaign",
        "Committed top-level mutation-report.json refusal-site campaign: 16 valid mutants, 16 killed, 0 survived, 0 invalid; a complete mutant census, not a sampled estimate.",
        vec![src(
            mut_path,
            Some("killed / valid_mutants (mutation_score, survived, invalid_mutants)"),
            None,
            None,
        )?],
        Some("Small deterministic refusal-site campaign; not a theorem or benchmark coverage rate."),
    )?);

    let life_path = "lifecycle-report.json";
    let life = ctx.read_json(life_path)?;
    let k_life = json_int(&life, &["killed"])?;
    let n_life = json_int(&life, &["valid_mutants"])?;
    if k_life + json_int(&life, &["survived"])? + json_int(&life, &["invalid_mutants"])? != n_life {
        return Err("lifecycle-report counts inconsistent".into());
    }
    if (json_float(&life, &["lifecycle_mutation_score"])? - (k_life as f64 / n_life as f64)).abs()
        > 1e-12
    {
        return Err("lifecycle-report score inconsistent".into());
    }
    rates.push(entry(
        "lifecycle_mutation_killed",
        "Lifecycle mutation score (top-level lifecycle report)",
        k_life,
        n_life,
        "deterministic-campaign",
        "Committed top-level lifecycle-report.json lifecycle mutant campaign: 5 valid mutants, 5 killed, 0 survived, 0 invalid; complete mutant census.",
        vec![src(
            life_path,
            Some("killed / valid_mutants (lifecycle_mutation_score, survived, invalid_mutants)"),
            None,
            None,
        )?],
        Some("Complete lifecycle mutant set, not a sample."),
    )?);
    let parser_score = json_str(&life, &["parser_mutation_score"])?;
    let Some((k_parser, n_parser)) = extract_leading_ratio(parser_score) else {
        return Err("cannot parse lifecycle parser_mutation_score".into());
    };
    rates.push(entry(
        "parser_mutation_killed",
        "Parser mutation score (lifecycle report field)",
        k_parser,
        n_parser,
        "deterministic-campaign",
        "Parser mutation campaign recorded in lifecycle-report.json parser_mutation_score ('16/16 = 1.000'); complete mutant census, not a sampled estimate.",
        vec![src(life_path, Some("parser_mutation_score"), None, None)?],
        Some("Parsed from the committed lifecycle-report.json string field."),
    )?);

    let not_converted = vec![
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/axis-a/performance-ambitions.json")),
            ("related_markdown".into(), PValue::str("research/axis-a/performance-ambitions.md")),
            ("reason".into(), PValue::str("No binomial k/n rate: contains isolated timing medians and speedup ratios (not binomial proportions); no interval converted.")),
        ]),
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/axis-a/lifecycle-perf-receipt.json")),
            ("related_markdown".into(), PValue::str("research/axis-a/lifecycle-perf-receipt.md")),
            ("reason".into(), PValue::str("No binomial k/n rate: contains stage wall/CPU/RSS measurements and counts (runs/stages), not a success proportion.")),
        ]),
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/axis-a/marginal-cost.json")),
            ("related_markdown".into(), PValue::str("research/axis-a/marginal-cost.md")),
            ("reason".into(), PValue::str("No binomial k/n rate: contains row/window/session cost summaries and medians, not a binomial proportion.")),
        ]),
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/axis-a/route-census.json")),
            ("reason".into(), PValue::str(format!("Historical route-census snapshot (accepted=254/898 at an earlier commit) not mixed with the current {k_cov}/{n_cov} coverage rate; revision mixing is forbidden (AGENTS.md section 8)."))),
        ]),
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/sealed/reserve3/preregistration.json")),
            ("reason".into(), PValue::str("OTS-anchored reserve3 attempt-1 preregistration/run-result, attempt-2 preregistration/run-result and void-attempt1 records are excluded from this task's read scope; no reserve3 outcome rate is converted or asserted.")),
        ]),
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/sealed/reserve3/run-result.json")),
            ("reason".into(), PValue::str("OTS-anchored reserve3 attempt-1 result excluded from this task's read scope; no outcome rate is converted or asserted.")),
        ]),
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/sealed/reserve3/attempt2/preregistration.json")),
            ("reason".into(), PValue::str("OTS-anchored reserve3 attempt-2 preregistration excluded from this task's read scope; no outcome rate is converted or asserted.")),
        ]),
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/sealed/reserve3/attempt2/run-result.json")),
            ("reason".into(), PValue::str("OTS-anchored reserve3 attempt-2 result excluded from this task's read scope; no outcome rate is converted or asserted.")),
        ]),
        PValue::Obj(vec![
            ("path".into(), PValue::str("research/sealed/reserve3/void-attempt1.json")),
            ("reason".into(), PValue::str("OTS-anchored reserve3 void record excluded from this task's read scope; no outcome rate is converted or asserted.")),
        ]),
    ];
    Ok((rates, not_converted))
}

fn extract_ratio(line: &str) -> Option<(i64, i64)> {
    if let Some(start) = line.find("**") {
        let rest = &line[start + 2..];
        if let Some(end) = rest.find("**") {
            if let Some((k, n)) = extract_leading_ratio(&rest[..end]) {
                if rest[..end].trim() == format!("{k}/{n}") {
                    return Some((k, n));
                }
            }
        }
    }
    // Fallback: \b(\d+)/(\d+)\b
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'/' {
                let slash = i;
                i += 1;
                let n_start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > n_start {
                    let prev_bound = start == 0 || !is_word_byte(bytes[start - 1]);
                    let next_bound = i >= bytes.len() || !is_word_byte(bytes[i]);
                    if prev_bound && next_bound {
                        let k = line[start..slash].parse::<i64>().ok()?;
                        let n = line[n_start..i].parse::<i64>().ok()?;
                        return Some((k, n));
                    }
                }
            }
            continue;
        }
        i += 1;
    }
    None
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn extract_leading_ratio(text: &str) -> Option<(i64, i64)> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i >= bytes.len() || bytes[i] != b'/' {
        return None;
    }
    let k = text[..i].parse::<i64>().ok()?;
    let slash = i;
    i += 1;
    let start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    let n = text[start..i].parse::<i64>().ok()?;
    let _ = slash;
    Some((k, n))
}

fn render_json(rates: &[PValue], not_converted: &[PValue]) -> String {
    let doc = PValue::Obj(vec![
        (
            "schema".into(),
            PValue::str("tekmerion.rate-confidence-intervals/v1"),
        ),
        (
            "generated_by".into(),
            PValue::str("tools/rate_confidence_report.py"),
        ),
        ("confidence_level".into(), PValue::Float(CONF)),
        ("method".into(), PValue::str(rate_stats::FORMULA_ID)),
        (
            "formula".into(),
            PValue::str("For k successes in n trials with p=k/n and z=Phi^{-1}((1+confidence)/2): centre=(p+z^2/(2n))/(1+z^2/n), half=z/(1+z^2/n)*sqrt(p(1-p)/n+z^2/(4n^2)), low=max(0,centre-half), high=min(1,centre+half). n=0 is explicitly undefined."),
        ),
        (
            "reference".into(),
            PValue::str("Wilson (1927), JASA 22(158):209-212; Newcombe (1998), Statistical Science 13(2):101-133."),
        ),
        ("rates".into(), PValue::Arr(rates.to_vec())),
        (
            "not_converted".into(),
            PValue::Arr(not_converted.to_vec()),
        ),
    ]);
    format!("{}\n", doc.dumps_pretty(2, true, true))
}

fn fmt6(value: f64) -> String {
    format!("{value:.6}")
}

fn render_markdown(rates: &[PValue], not_converted: &[PValue]) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Rate confidence intervals (T11.117.11)".to_string());
    lines.push(String::new());
    lines.push("Generated deterministically by `tools/rate_confidence_report.py` from committed repository evidence. Every k/n and every source path/field/line below is derived from the committed files; no rate is hand-typed.".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- Confidence level: {}% Wilson score interval.",
        (CONF * 100.0) as i64
    ));
    lines.push("- Formula: `centre=(p+z^2/(2n))/(1+z^2/n)`, `half=z/(1+z^2/n)*sqrt(p(1-p)/n+z^2/(4n^2))`, `low=max(0,centre-half)`, `high=min(1,centre+half)`, with `z=Phi^{-1}((1+confidence)/2)`.".to_string());
    lines.push("- Reference: Wilson (1927), Journal of the American Statistical Association 22(158):209-212; Newcombe (1998), Statistical Science 13(2):101-133.".to_string());
    lines.push("- Scope: counts/censuses (`census`), deterministic campaigns/subsets (`deterministic-campaign`, `deterministic-subset`), a paired sample (`paired-sample`) and protected reserve attempts (`protected-reserve-attempt`) are distinguished; no `census` row is a sampled estimate, and no rate claims coverage/admission/reserve success beyond its recorded source.".to_string());
    lines.push("- Reproduce/check: `python3 tools/rate_confidence_report.py --check`.".to_string());
    lines.push(String::new());
    lines.push(format!("## Rates ({})", rates.len()));
    lines.push(String::new());
    lines.push("| id | k/n | estimate | 95% Wilson CI | kind |".to_string());
    lines.push("|---|---:|---:|---|---|".to_string());
    for rate in rates {
        let w = rate.get("wilson_95").cloned().unwrap_or(PValue::Null);
        lines.push(format!(
            "| `{}` | {}/{} | {} | [{}, {}] | `{}` |",
            rate.get_str("id").unwrap_or(""),
            rate.get_i64("k").unwrap_or(0),
            rate.get_i64("n").unwrap_or(0),
            fmt6(w.get_f64("estimate").unwrap_or(0.0)),
            fmt6(w.get_f64("low").unwrap_or(0.0)),
            fmt6(w.get_f64("high").unwrap_or(0.0)),
            rate.get_str("kind").unwrap_or("")
        ));
    }
    lines.push(String::new());
    lines.push("## Details and sources".to_string());
    lines.push(String::new());
    for rate in rates {
        let w = rate.get("wilson_95").cloned().unwrap_or(PValue::Null);
        lines.push(format!(
            "### `{}` — {}",
            rate.get_str("id").unwrap_or(""),
            rate.get_str("label").unwrap_or("")
        ));
        lines.push(String::new());
        lines.push(format!(
            "- Rate: **{}/{}** = {}; 95% Wilson CI **[{}, {}]** (z={}).",
            rate.get_i64("k").unwrap_or(0),
            rate.get_i64("n").unwrap_or(0),
            fmt6(w.get_f64("estimate").unwrap_or(0.0)),
            fmt6(w.get_f64("low").unwrap_or(0.0)),
            fmt6(w.get_f64("high").unwrap_or(0.0)),
            py_float_repr(w.get_f64("z").unwrap_or(0.0))
        ));
        lines.push(format!("- Kind: `{}`.", rate.get_str("kind").unwrap_or("")));
        lines.push(format!("- Scope: {}", rate.get_str("scope").unwrap_or("")));
        lines.push("- Sources:".to_string());
        if let Some(sources) = rate.get("source").and_then(PValue::as_arr) {
            for source in sources {
                let mut bits: Vec<String> =
                    vec![format!("`{}`", source.get_str("path").unwrap_or(""))];
                if let Some(field) = source.get_str("field") {
                    bits.push(format!("field {field}"));
                }
                if let Some(lines_arr) = source.get("lines").and_then(PValue::as_arr) {
                    if !lines_arr.is_empty() {
                        let joined = lines_arr
                            .iter()
                            .filter_map(|value| value.as_i64().map(|n| n.to_string()))
                            .collect::<Vec<_>>()
                            .join(", ");
                        bits.push(format!("line(s) {joined}"));
                    }
                }
                lines.push(format!("  - {}", bits.join("; ")));
            }
        }
        if let Some(notes) = rate.get_str("notes") {
            lines.push(format!("- Notes: {notes}"));
        }
        lines.push(String::new());
    }
    lines.push("## Explicitly not converted".to_string());
    lines.push(String::new());
    lines.push("The following committed evidence does not supply a convertible binomial k/n rate (or is excluded by scope/revision rules); it is listed so the omission is explicit.".to_string());
    lines.push(String::new());
    for item in not_converted {
        let mut bits: Vec<String> = vec![format!("`{}`", item.get_str("path").unwrap_or(""))];
        if let Some(related) = item.get_str("related_markdown") {
            if !related.is_empty() {
                bits.push(format!("`{related}`"));
            }
        }
        lines.push(format!(
            "- {}: {}",
            bits.join("; "),
            item.get_str("reason").unwrap_or("")
        ));
    }
    lines.push(String::new());
    lines.join("\n")
}

fn main_run(repo: &Path, argv: &[String]) -> i32 {
    let mut write = false;
    let mut check = false;
    for arg in argv {
        match arg.as_str() {
            "--write" => write = true,
            "--check" => check = true,
            other => {
                eprintln!("rate_confidence_report: error: unrecognized argument {other}");
                return 2;
            }
        }
    }
    if write && check {
        eprintln!("rate_confidence_report: error: --write and --check are mutually exclusive");
        return 2;
    }
    let ctx = Ctx {
        repo: repo.to_path_buf(),
    };
    let (rates, not_converted) = match build_rates(&ctx) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("rate_confidence_report: error: {error}");
            return 1;
        }
    };
    let json_text = render_json(&rates, &not_converted);
    let md_text = render_markdown(&rates, &not_converted);
    if write {
        if let Some(parent) = ctx.path(JSON_OUT_REL).parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(error) = fs::write(ctx.path(JSON_OUT_REL), &json_text) {
            eprintln!("rate_confidence_report: write failed: {error}");
            return 1;
        }
        if let Err(error) = fs::write(ctx.path(MD_OUT_REL), &md_text) {
            eprintln!("rate_confidence_report: write failed: {error}");
            return 1;
        }
        println!(
            "rate_confidence_report: wrote rates={} not_converted={} json={JSON_OUT_REL} md={MD_OUT_REL}",
            rates.len(),
            not_converted.len()
        );
        return 0;
    }
    if check {
        let mut problems: Vec<String> = Vec::new();
        let json_path = ctx.path(JSON_OUT_REL);
        if !json_path.exists()
            || fs::read_to_string(&json_path).ok().as_deref() != Some(json_text.as_str())
        {
            problems.push(JSON_OUT_REL.to_string());
        }
        let md_path = ctx.path(MD_OUT_REL);
        if !md_path.exists()
            || fs::read_to_string(&md_path).ok().as_deref() != Some(md_text.as_str())
        {
            problems.push(MD_OUT_REL.to_string());
        }
        if !problems.is_empty() {
            println!(
                "rate_confidence_report: check=FAILED mismatch={}",
                problems.join(",")
            );
            return 1;
        }
        println!(
            "rate_confidence_report: check=ok rates={} not_converted={} json={JSON_OUT_REL} md={MD_OUT_REL}",
            rates.len(),
            not_converted.len()
        );
        return 0;
    }
    println!(
        "rate_confidence_report: rates={} not_converted={} (use --write or --check)",
        rates.len(),
        not_converted.len()
    );
    0
}

pub fn run_cli(argv: &[String]) -> i32 {
    main_run(&repo_root(), argv)
}
