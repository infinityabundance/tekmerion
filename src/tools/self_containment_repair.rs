//! T11.120.8 — sanctioned repair plan and enforcement for the 33 pending
//! self-containment rows.
//!
//! This module derives a deterministic per-row repair plan from the committed
//! pending-repair ledger, scanner/status reports and observation artefacts. It
//! never edits raw answers, coverage, observations or protected ledgers: every
//! write target is checked by `pending_repair_ledger::refuse_raw_mutation`, and
//! a row can only transition out of `pending_repair` with complete sanctioned
//! repair evidence (`pending_repair_ledger::require_sanctioned_repair`).
//!
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::tools::answer_self_containment as asc;
use crate::tools::json::Json;
use crate::tools::pending_repair_ledger as prl;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.self-containment-pending-repair-plan.v1";
pub const TASK: &str = "T11.120.8";
pub const PLAN_JSON_REL: &str = "research/axis-a/self-containment-pending-repair-plan.json";
pub const PLAN_MD_REL: &str = "research/axis-a/self-containment-pending-repair-plan.md";

pub const DISPOSITION_BLOCKED: &str = "needs_emitter_change_and_refreeze";
pub const DISPOSITION_NEEDS_EMITTER_REFRESH: &str = DISPOSITION_BLOCKED;
pub const DISPOSITION_REPAIRABLE: &str = "repairable_pending_admission";
pub const DISPOSITION_REPAIRED: &str = "repaired_sanctioned";

pub const BLOCKER_CONSULTED: &str = "template-ported-from-consulted-proof";
pub const BLOCKER_SRC_CHANGE: &str = "src-change-requires-identity-refreeze-new-emission";
pub const BLOCKER_EMITTER_UNBOUND: &str = "sanctioned-emitter-output-still-unbound";
pub const BLOCKER_EMITTED_MISSING: &str = "committed-emitted-answer-missing";
pub const BLOCKER_SPENT_MANIFEST: &str = "spent-manifest-not-committed";
pub const BLOCKER_UNREGISTERED: &str = "unregistered-identifier-strategy";
pub const BLOCKER_EVIDENCE: &str = "sanctioned-repair-evidence-missing";
pub const BLOCKER_PROBE_FAILED: &str = "sanctioned-generation-probe-failed";

const PROTECTED_OUTPUT_ROOTS: [&str; 2] = ["research/axis-a/observations", ".bench"];

fn j_str(value: Option<&J>) -> String {
    value.and_then(J::as_str).unwrap_or("").to_string()
}

fn j_i64(value: Option<&J>) -> i64 {
    value.and_then(J::as_i64).unwrap_or(0)
}

fn j_bool(value: Option<&J>, default: bool) -> bool {
    value.and_then(J::as_bool).unwrap_or(default)
}

fn j_array<'a>(value: Option<&'a J>) -> &'a [J] {
    value.and_then(J::as_arr).unwrap_or(&[])
}

fn j_strings(value: Option<&J>) -> Vec<String> {
    j_array(value).iter().map(J::py_str).collect()
}

fn parse_json_file(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    py_json::parse(&text, ParseOptions::strict_wire())
        .map_err(|e| format!("{}: {e:?}", path.display()))
}

fn blocker_detail(code: &str) -> (&'static str, &'static str) {
    match code {
        BLOCKER_CONSULTED => (
            "The unbound name originates in an emitter/template ported from earlier consulted-proof work; evidence-refusals.csv classifies the upstream helper forbidden/target-local and decisions 0015/0016 forbid loading or copying it.",
            "research/axis-a/evidence-refusals.csv",
        ),
        BLOCKER_SRC_CHANGE => (
            "The repair site is in src/tools/emit.rs or src/tools/shift_ir.rs; changing it requires the repository identity/refreeze protocol, a fresh sanctioned emission and re-verification.",
            "research/decisions/0015-answer-self-containment-audit.md",
        ),
        BLOCKER_EMITTER_UNBOUND => (
            "The current sanctioned emitter output (committed emitted.answer, byte-identical to answer.fed) still contains the unbound proof-local identifiers, so regeneration alone cannot repair the row.",
            "research/axis-a/observations/*/emitted.answer",
        ),
        BLOCKER_EMITTED_MISSING => (
            "No committed emitted.answer exists for this row, so the sanctioned emission output cannot be scanned from committed data.",
            "research/axis-a/observations",
        ),
        BLOCKER_SPENT_MANIFEST => (
            "The committed emit.log requires a spent manifest under .bench/ (git-ignored, outside the committed tree); deterministic regeneration from the committed tree cannot supply it unless the same permit is committed at research/axis-a/spent-union.json.",
            "research/axis-a/observations/*/emit.log",
        ),
        BLOCKER_UNREGISTERED => (
            "No sanctioned repair strategy is registered for this unbound identifier; a decision record is required before changing the emitter.",
            "research/axis-a/self-containment-pending-repair.json",
        ),
        BLOCKER_EVIDENCE => (
            "No complete sanctioned repair evidence is committed for this row: emission commit/receipt, evaluator OK/receipt, sealed-replay receipt, sanctioned admission channel/receipt, new answer digest and clean live scanner status are all required.",
            "research/receipts/xcii755-self-containment-replay-gate.md",
        ),
        BLOCKER_PROBE_FAILED => (
            "The sanctioned emitter probe failed or refused to produce an output for this row; the exact probe stderr is recorded in the row.",
            "self_containment_repair --probe-generation",
        ),
        _ => (
            "Exact blocker recorded by the pending repair plan.",
            "research/axis-a/self-containment-pending-repair-plan.json",
        ),
    }
}

fn blocker_obj(code: &str, reason: Option<String>) -> J {
    let (default_reason, evidence) = blocker_detail(code);
    J::obj(vec![
        ("code", J::str(code)),
        (
            "reason",
            J::str(reason.unwrap_or_else(|| default_reason.to_string())),
        ),
        ("evidence", J::str(evidence)),
    ])
}

/// Pure disposition classification used by both the committed plan and tests.
/// A row is never `repaired_sanctioned` without complete sanctioned evidence.
pub fn classify_repair_outcome(
    generated_self_contained: bool,
    strategy_registered: bool,
    evidence_complete: bool,
) -> &'static str {
    if evidence_complete {
        DISPOSITION_REPAIRED
    } else if strategy_registered && generated_self_contained {
        DISPOSITION_REPAIRABLE
    } else {
        DISPOSITION_BLOCKED
    }
}

/// Refuse any raw edit to a protected accepted-answer/ledger path. Exposed for
/// tests and tooling that stage repair artefacts.
pub fn refuse_raw_edit(path: &str) -> Result<(), prl::RepairError> {
    prl::refuse_raw_mutation(path)
}

/// Write a sanctioned derived report path after the protected-path guard.
/// Refuses absolute paths, `..` traversal, `.bench` and protected evidence.
pub fn sanctioned_write_text(root: &Path, rel: &str, text: &str) -> Result<(), prl::RepairError> {
    prl::refuse_raw_mutation(rel)?;
    let path = Path::new(rel);
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(prl::RepairError::RawMutation(format!(
            "raw-mutation-refused: {rel} is not a safe repository-relative report path"
        )));
    }
    let normalized = rel.replace('\\', "/");
    for prefix in PROTECTED_OUTPUT_ROOTS {
        if normalized == prefix || normalized.starts_with(&format!("{prefix}/")) {
            return Err(prl::RepairError::RawMutation(format!(
                "raw-mutation-refused: {rel} is under reserved root {prefix}"
            )));
        }
    }
    let target = root.join(path);
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&target, text).map_err(|e| prl::RepairError::Ledger(format!("{rel}: {e}")))
}

fn scan_unbound_names(
    task: &str,
    answer_text: &str,
    query_text: &str,
    symbols: &BTreeSet<String>,
) -> Result<(bool, Vec<String>), String> {
    let result = asc::scan_answer(task, answer_text, query_text, symbols);
    let status = result.get_str("status").unwrap_or("").to_string();
    let mut names: Vec<String> = result
        .get("unbound_identifiers")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get_str("name").map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names.dedup();
    let prohibited = result
        .get("prohibited_constructs")
        .and_then(Json::as_array)
        .map(|items| !items.is_empty())
        .unwrap_or(false);
    Ok((
        status == "self_contained" && names.is_empty() && !prohibited,
        names,
    ))
}

fn emitted_answer_rel(answer_rel: &str) -> Option<String> {
    let suffix = "/answer.fed";
    answer_rel
        .strip_suffix(suffix)
        .map(|stem| format!("{stem}/emitted.answer"))
}

fn emit_log_requires_spent_manifest(emit_log_path: &Path) -> Option<String> {
    let text = fs::read_to_string(emit_log_path).ok()?;
    let first = text.lines().next().unwrap_or("");
    let mut tokens = first.split_whitespace();
    while let Some(token) = tokens.next() {
        if token == "--spent-manifest" {
            return tokens.next().map(str::to_string);
        }
    }
    None
}

struct RowContext<'a> {
    root: &'a Path,
    task: &'a str,
    answer_rel: &'a str,
    answer_sha: &'a str,
    query_rel: &'a str,
    reply_ledger_row: &'a J,
    symbols: &'a BTreeSet<String>,
}

fn inspect_committed_emission(
    ctx: &RowContext<'_>,
    blockers: &mut BTreeMap<String, String>,
) -> Result<J, String> {
    let Some(emitted_rel) = emitted_answer_rel(ctx.answer_rel) else {
        blockers.insert(
            BLOCKER_EMITTED_MISSING.to_string(),
            "answer_path does not end with /answer.fed".to_string(),
        );
        return Ok(J::obj(vec![
            ("path", J::Null),
            ("exists", J::Bool(false)),
            ("matches_answer", J::Bool(false)),
            ("self_contained", J::Bool(false)),
            ("unbound_identifiers", J::arr(vec![])),
        ]));
    };
    let emitted_path = ctx.root.join(&emitted_rel);
    let query_text = match fs::read_to_string(ctx.root.join(ctx.query_rel)) {
        Ok(text) => text,
        Err(error) => {
            blockers.insert(
                "query-file-missing".to_string(),
                format!("cannot read committed query {}: {error}", ctx.query_rel),
            );
            String::new()
        }
    };
    if !emitted_path.is_file() {
        blockers.insert(BLOCKER_EMITTED_MISSING.to_string(), String::new());
        return Ok(J::obj(vec![
            ("path", J::str(emitted_rel)),
            ("exists", J::Bool(false)),
            ("matches_answer", J::Bool(false)),
            ("self_contained", J::Bool(false)),
            ("unbound_identifiers", J::arr(vec![])),
        ]));
    }
    let bytes = fs::read(&emitted_path)
        .map_err(|e| format!("cannot read committed emission {emitted_rel}: {e}"))?;
    let emitted_sha = sha256::hex(&bytes);
    let text = String::from_utf8_lossy(&bytes);
    let (self_contained, names) = scan_unbound_names(ctx.task, &text, &query_text, ctx.symbols)?;
    let matches_answer = emitted_sha == ctx.answer_sha;
    if !self_contained {
        let listing = names.join(", ");
        let reason = format!(
            "committed emitted.answer is {} bytes sha256 {} and still has unbound proof-local identifiers: {}",
            bytes.len(),
            emitted_sha,
            if listing.is_empty() {
                "(prohibited construct)".to_string()
            } else {
                listing
            }
        );
        blockers.insert(BLOCKER_EMITTER_UNBOUND.to_string(), reason);
    }
    Ok(J::obj(vec![
        ("path", J::str(emitted_rel)),
        ("exists", J::Bool(true)),
        ("bytes", J::Int(bytes.len() as i64)),
        ("sha256", J::str(emitted_sha)),
        ("matches_answer", J::Bool(matches_answer)),
        ("self_contained", J::Bool(self_contained)),
        (
            "unbound_identifiers",
            J::arr(names.iter().map(|n| J::str(n)).collect()),
        ),
    ]))
}

fn committed_spent_permit(root: &Path, task: &str) -> bool {
    let path = root.join("research/axis-a/spent-union.json");
    let Ok(doc) = parse_json_file(&path) else {
        return false;
    };
    doc.get("spent").and_then(|spent| spent.get(task)).is_some()
}

fn inspect_emit_log(ctx: &RowContext<'_>, blockers: &mut BTreeMap<String, String>) {
    let Some(emitted_rel) = emitted_answer_rel(ctx.answer_rel) else {
        return;
    };
    let Some(dir) = Path::new(&emitted_rel).parent() else {
        return;
    };
    let log_path = ctx.root.join(dir).join("emit.log");
    if let Some(manifest) = emit_log_requires_spent_manifest(&log_path) {
        if (manifest.starts_with(".bench/") || manifest.contains("/.bench/"))
            && !committed_spent_permit(ctx.root, ctx.task)
        {
            blockers.insert(
                BLOCKER_SPENT_MANIFEST.to_string(),
                format!(
                    "committed emit.log requires --spent-manifest {manifest} (git-ignored .bench path) and no committed permit research/axis-a/spent-union.json lists this task"
                ),
            );
        }
    }
}

fn normalize_unbound(row: &J) -> J {
    let mut items: Vec<J> = j_array(row.get("unbound_identifiers"))
        .iter()
        .map(|item| {
            let mut lines: Vec<i64> = j_array(item.get("lines"))
                .iter()
                .filter_map(J::as_i64)
                .collect();
            lines.sort_unstable();
            let first_line = item
                .get("first_line")
                .and_then(J::as_i64)
                .or_else(|| lines.first().copied())
                .unwrap_or(0);
            J::obj(vec![
                ("name", J::str(j_str(item.get("name")))),
                (
                    "occurrences",
                    J::Int(item.get("occurrences").and_then(J::as_i64).unwrap_or(0)),
                ),
                ("first_line", J::Int(first_line)),
                ("lines", J::arr(lines.into_iter().map(J::Int).collect())),
            ])
        })
        .collect();
    items.sort_by(|a, b| {
        j_str(a.get("name"))
            .cmp(&j_str(b.get("name")))
            .then_with(|| j_i64(a.get("first_line")).cmp(&j_i64(b.get("first_line"))))
    });
    J::arr(items)
}

fn build_row_plan(
    ctx: &RowContext<'_>,
    _ledger_plan_blockers: &BTreeMap<String, J>,
) -> Result<J, String> {
    let row = ctx.reply_ledger_row;
    let mut blockers: BTreeMap<String, String> = BTreeMap::new();
    let changes = j_array(row.get("required_template_changes"));
    let mut change_classes: BTreeSet<String> = BTreeSet::new();
    let mut repair_sites: BTreeSet<String> = BTreeSet::new();
    let mut strategy_registered = !changes.is_empty();
    let mut needs_src_change = false;
    let mut consulted_derived = false;
    for change in changes {
        let class = j_str(change.get("change_class"));
        if class == "unregistered_repair_strategy" || class.is_empty() {
            strategy_registered = false;
        }
        if !class.is_empty() {
            change_classes.insert(class);
        }
        let source = j_str(change.get("template_source"));
        let symbol = j_str(change.get("template_symbol"));
        let line = j_i64(change.get("template_declaration_line"));
        if !source.is_empty() && !symbol.is_empty() && line > 0 {
            repair_sites.insert(format!("{source}:{symbol}@{line}"));
        }
        if (source == prl::EMIT_RS_REL || source == prl::SHIFT_IR_REL)
            && !j_array(change.get("name_occurrence_lines_in_template")).is_empty()
        {
            needs_src_change = true;
        }
        if j_array(change.get("blocker_codes"))
            .iter()
            .any(|code| code.as_str() == Some(BLOCKER_CONSULTED))
        {
            consulted_derived = true;
        }
    }
    if !strategy_registered {
        blockers.insert(BLOCKER_UNREGISTERED.to_string(), String::new());
    }
    if needs_src_change {
        blockers.insert(BLOCKER_SRC_CHANGE.to_string(), String::new());
    }
    let row_blocker_codes = j_strings(row.get("blocker_codes"));
    if consulted_derived
        || row_blocker_codes.iter().any(|c| c == BLOCKER_CONSULTED)
        || row
            .get("evidence_refusal")
            .and_then(|r| r.get("class"))
            .and_then(J::as_str)
            .map(|c| c.starts_with("forbidden/"))
            .unwrap_or(false)
    {
        blockers.insert(BLOCKER_CONSULTED.to_string(), String::new());
    }
    let emission = inspect_committed_emission(ctx, &mut blockers)?;
    inspect_emit_log(ctx, &mut blockers);
    let generated_self_contained = j_bool(emission.get("self_contained"), false);
    blockers.insert(BLOCKER_EVIDENCE.to_string(), String::new());

    let disposition = classify_repair_outcome(generated_self_contained, strategy_registered, false);
    let repaired = disposition == DISPOSITION_REPAIRED;
    let pending = !repaired;
    let exact_blockers: Vec<J> = blockers
        .iter()
        .map(|(code, reason)| {
            blocker_obj(
                code,
                if reason.is_empty() {
                    None
                } else {
                    Some(reason.clone())
                },
            )
        })
        .collect();
    let blocker_codes: Vec<J> = blockers.keys().map(|code| J::str(code)).collect();

    let unbound = normalize_unbound(row);
    Ok(J::obj(vec![
        ("task", J::str(ctx.task)),
        ("arch", J::str(j_str(row.get("arch")))),
        ("base", J::str(j_str(row.get("base")))),
        ("theorem", J::str(j_str(row.get("theorem")))),
        ("answer_path", J::str(ctx.answer_rel)),
        ("answer_sha256", J::str(ctx.answer_sha)),
        (
            "answer_bytes",
            J::Int(row.get("answer_bytes").and_then(J::as_i64).unwrap_or(0)),
        ),
        ("query_path", J::str(ctx.query_rel)),
        ("unbound_identifiers", unbound),
        (
            "unbound_count",
            J::Int(row.get("unbound_count").and_then(J::as_i64).unwrap_or(0)),
        ),
        (
            "repair_status",
            J::str(if repaired {
                DISPOSITION_REPAIRED
            } else {
                "pending_repair"
            }),
        ),
        ("pending_repair", J::Bool(pending)),
        ("strict_admission_eligible", J::Bool(repaired)),
        (
            "classification",
            J::str(if repaired {
                "self_contained_accepted"
            } else {
                "pending_repair_unbound"
            }),
        ),
        ("disposition", J::str(disposition)),
        (
            "repairable_via_existing_generation",
            J::Bool(disposition == DISPOSITION_REPAIRABLE),
        ),
        ("repaired", J::Bool(repaired)),
        ("repair_strategy_registered", J::Bool(strategy_registered)),
        (
            "repair_change_classes",
            J::arr(change_classes.into_iter().map(J::str).collect()),
        ),
        (
            "repair_sites",
            J::arr(repair_sites.into_iter().map(J::str).collect()),
        ),
        ("exact_blockers", J::arr(exact_blockers)),
        ("blocker_codes", J::arr(blocker_codes)),
        ("sanctioned_generation", emission),
        ("repair_evidence", J::Null),
    ]))
}

fn ledger_plan_blocker_details(ledger: &J) -> BTreeMap<String, J> {
    let mut out = BTreeMap::new();
    if let Some(plan) = ledger.get("repair_plan") {
        for blocker in j_array(plan.get("blockers")) {
            if let Some(code) = blocker.get("code").and_then(J::as_str) {
                out.insert(code.to_string(), blocker.clone());
            }
        }
    }
    out
}

/// Derive the deterministic plan from committed data only. No emitter process
/// is started and no raw artefact is modified.
pub fn derive_repair_plan(root: &Path) -> Result<J, String> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let ledger = prl::derive_ledger(&root).map_err(|e| e.message().to_string())?;
    let status_report = parse_json_file(&root.join(prl::STATUS_REPORT_REL))
        .map_err(|e| format!("strict status report unavailable: {e}"))?;
    let status_summary = status_report
        .get("summary")
        .ok_or_else(|| "strict status report summary missing".to_string())?;
    let status_headline = j_str(status_summary.get("strict_headline"));
    let status_self = j_i64(status_summary.get("self_contained_accepted"));
    let status_pending = j_i64(status_summary.get("pending_repair_unbound"));
    let official_coverage = ledger.get("official_coverage").cloned().unwrap_or(J::Null);

    let (symbols, _) = asc::load_allowlist_cached(&root)
        .map_err(|e| format!("scanner allowlist unavailable: {e}"))?;
    let ledger_rows = j_array(ledger.get("rows"));
    if ledger_rows.is_empty() {
        return Err("pending repair ledger has no rows".to_string());
    }
    let ledger_plan_blockers = ledger_plan_blocker_details(&ledger);
    let mut rows: Vec<J> = Vec::new();
    for row in ledger_rows {
        let task = j_str(row.get("task"));
        let answer_rel = j_str(row.get("answer_path"));
        let answer_sha = j_str(row.get("answer_sha256"));
        let query_rel = j_str(row.get("query_path"));
        if task.is_empty() || answer_rel.is_empty() || answer_sha.is_empty() {
            return Err("pending repair ledger row missing task/answer identity".to_string());
        }
        let ctx = RowContext {
            root: &root,
            task: &task,
            answer_rel: &answer_rel,
            answer_sha: &answer_sha,
            query_rel: &query_rel,
            reply_ledger_row: row,
            symbols: &symbols,
        };
        rows.push(build_row_plan(&ctx, &ledger_plan_blockers)?);
    }
    rows.sort_by(|a, b| j_str(a.get("task")).cmp(&j_str(b.get("task"))));

    let mut disposition_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut blocker_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut change_class_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut repaired = 0i64;
    let mut repairable = 0i64;
    let mut blocked = 0i64;
    let mut pending_after = 0i64;
    let mut eligible = 0i64;
    let mut unbound_occurrences = 0i64;
    let mut distinct_names: BTreeSet<String> = BTreeSet::new();
    for row in &rows {
        let disposition = j_str(row.get("disposition"));
        *disposition_counts.entry(disposition.clone()).or_insert(0) += 1;
        match disposition.as_str() {
            DISPOSITION_REPAIRED => repaired += 1,
            DISPOSITION_REPAIRABLE => repairable += 1,
            _ => blocked += 1,
        }
        if j_bool(row.get("pending_repair"), true) {
            pending_after += 1;
        }
        if j_bool(row.get("strict_admission_eligible"), false) {
            eligible += 1;
        }
        for code in j_strings(row.get("blocker_codes")) {
            *blocker_counts.entry(code).or_insert(0) += 1;
        }
        for class in j_strings(row.get("repair_change_classes")) {
            *change_class_counts.entry(class).or_insert(0) += 1;
        }
        for item in j_array(row.get("unbound_identifiers")) {
            let name = j_str(item.get("name"));
            if !name.is_empty() {
                distinct_names.insert(name);
            }
            unbound_occurrences += j_i64(item.get("occurrences"));
        }
    }
    let ledger_summary = ledger.get("summary").cloned().unwrap_or(J::Null);
    let expected_pending = j_i64(ledger_summary.get("pending_repair_rows"));
    if expected_pending != rows.len() as i64 {
        return Err(format!(
            "plan rows {} disagree with pending ledger summary {}",
            rows.len(),
            expected_pending
        ));
    }
    let headline_changed = repaired > 0;
    if headline_changed {
        return Err(
            "derive_repair_plan has no sanctioned repair evidence input; repaired count cannot be non-zero"
                .to_string(),
        );
    }
    let official_accepted = j_i64(official_coverage.get("official_accepted_rows"));
    let headline_statement = format!(
        "Strict headline remains \"{status_headline}\": {repaired} sanctioned repairs applied, {pending_after} rows still pending, {blocked} need emitter change and refreeze, {repairable} repairable via current sanctioned generation. It is not raised toward {official_accepted} without sanctioned evidence."
    );
    // The clean-provenance third headline is derived by its own native tool
    // from committed data and is reported separately: proving a row's lemma
    // makes its answer self-contained but does not make its template origin
    // clean (decision 0002 post-lock rule).
    let clean_report = parse_json_file(&root.join("research/axis-a/clean-provenance-status.json"))
        .map_err(|e| format!("clean-provenance status report unavailable: {e}"))?;
    let clean_counts = clean_report.get("counts");
    let clean_provenance = J::obj(vec![
        ("source", J::str("research/axis-a/clean-provenance-status.json")),
        (
            "headline",
            J::str(j_str(clean_report.get("headline"))),
        ),
        (
            "strict_self_contained_accepted",
            J::Int(j_i64(clean_counts.and_then(|c| c.get("strict_self_contained_accepted")))),
        ),
        (
            "strict_pending_repair",
            J::Int(j_i64(clean_counts.and_then(|c| c.get("strict_pending_repair")))),
        ),
        (
            "included_rows",
            J::Int(j_i64(clean_counts.and_then(|c| c.get("included_rows")))),
        ),
        ("separate_from_strict_self_containment", J::Bool(true)),
        (
            "note",
            J::str(
                "Proving a row's lemma makes its answer self-contained but does not make its template origin clean; the strict self-contained count and the post-lock clean-provenance count are reported separately.",
            ),
        ),
    ]);
    let source_hashes = ledger
        .get("source_hashes")
        .cloned()
        .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));

    let summary = J::obj(vec![
        ("pending_repair_rows", J::Int(rows.len() as i64)),
        (
            "distinct_unbound_identifiers",
            J::Int(distinct_names.len() as i64),
        ),
        (
            "unbound_identifier_occurrences",
            J::Int(unbound_occurrences),
        ),
        (
            "repair_status_counts",
            J::obj(vec![("pending_repair", J::Int(pending_after))]),
        ),
        ("disposition_counts", obj_from_map(&disposition_counts)),
        ("blocker_counts", obj_from_map(&blocker_counts)),
        (
            "repair_change_class_counts",
            obj_from_map(&change_class_counts),
        ),
        ("repaired_by_sanctioned_tooling", J::Int(repaired)),
        ("repairable_via_existing_generation", J::Int(repairable)),
        ("needs_emitter_change_and_refreeze_rows", J::Int(blocked)),
        ("pending_after_repair", J::Int(pending_after)),
        ("strict_admission_eligible_rows_in_plan", J::Int(eligible)),
    ]);

    let strict_admission = J::obj(vec![
        ("self_contained_accepted", J::Int(status_self)),
        ("pending_repair_unbound", J::Int(status_pending)),
        (
            "strict_admission_eligible_rows",
            J::Int(j_i64(status_summary.get("strict_admission_eligible_rows"))),
        ),
        (
            "strict_admission_ineligible_rows",
            J::Int(j_i64(
                status_summary.get("strict_admission_ineligible_rows"),
            )),
        ),
        ("repaired_by_sanctioned_tooling", J::Int(repaired)),
        ("repairable_via_existing_generation", J::Int(repairable)),
        ("needs_emitter_change_and_refreeze_rows", J::Int(blocked)),
        ("pending_after_repair", J::Int(pending_after)),
        ("status_report_unchanged", J::Bool(true)),
    ]);

    let headline_update = J::obj(vec![
        ("previous", J::str(status_headline.clone())),
        ("current", J::str(status_headline.clone())),
        ("changed", J::Bool(headline_changed)),
        ("honest", J::Bool(true)),
        ("statement", J::str(headline_statement)),
        (
            "reason",
            J::str(
                "No row has complete sanctioned repair evidence; raw answer/ledger edits are refused, so the strict headline is reported unchanged rather than inflated.",
            ),
        ),
    ]);

    let sanctioned_path = J::obj(vec![
        (
            "raw_mutation_policy",
            J::str(
                "Raw mutation of answer.fed, coverage.csv, observations, scanner/status reports, allowlist, evidence-refusals or emitter sources is refused by refuse_raw_mutation/refuse_raw_edit. Repairs must use sanctioned generation and admission.",
            ),
        ),
        (
            "evidence_keys",
            J::arr(prl::REPAIR_EVIDENCE_KEYS.iter().map(|k| J::str(*k)).collect()),
        ),
        (
            "workflow",
            J::arr(vec![
                J::str("1. Change the emitter/template source so each unbound helper is defined or derived from allowed library primitives; record the identity/refreeze decision."),
                J::str("2. Regenerate with the sanctioned emitter into a non-protected staging path and scan the new bytes; only a self_contained answer can proceed."),
                J::str("3. Run the official evaluator and dependency-closed/sealed replay on the new answer bytes and record receipts under research/receipts/."),
                J::str("4. Admit through sanctioned admission and supply complete repair evidence; never edit answer.fed or coverage.csv directly."),
            ]),
        ),
        (
            "protected_write_patterns",
            J::arr(prl::PROTECTED_WRITE_PATTERNS.iter().map(|p| J::str(*p)).collect()),
        ),
    ]);

    Ok(J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        ("dimension", J::str("self_containment_pending_repair_plan")),
        (
            "note",
            J::str(
                "Deterministic per-row repair plan for the pending self-containment rows. It reads committed data only, starts no proof/kernel work, and never edits raw answers or ledger records.",
            ),
        ),
        ("strict_headline", J::str(status_headline)),
        ("strict_headline_honest", J::Bool(true)),
        ("headline_updated", J::Bool(headline_changed)),
        ("headline_update", headline_update),
        ("official_coverage", official_coverage),
        ("strict_admission", strict_admission),
        ("clean_provenance", clean_provenance),
        ("summary", summary),
        ("source_hashes", source_hashes),
        ("sanctioned_path", sanctioned_path),
        ("expected", ledger.get("expected").cloned().unwrap_or(J::Null)),
        ("rows", J::arr(rows)),
    ]))
}

fn obj_from_map(map: &BTreeMap<String, i64>) -> J {
    J::obj(
        map.iter()
            .map(|(key, value)| (key.clone(), J::Int(*value)))
            .collect::<Vec<_>>(),
    )
}

/// Run the sanctioned emitter for one plan row into a staging directory,
/// refusing any protected write target, then scan the produced answer.
pub fn probe_row_generation(
    root: &Path,
    row: &J,
    out_dir: &Path,
    arm_bin: &Path,
    x86_bin: &Path,
) -> Result<J, String> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let task = j_str(row.get("task"));
    let arch = j_str(row.get("arch"));
    let answer_rel = j_str(row.get("answer_path"));
    let answer_sha = j_str(row.get("answer_sha256"));
    let query_rel = j_str(row.get("query_path"));
    if task.is_empty() || arch.is_empty() || answer_rel.is_empty() {
        return Err("probe row missing task/arch/answer_path".to_string());
    }
    let safe_name: String = task
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let out_path = out_dir.join(format!("{safe_name}.answer"));
    ensure_staging_target(&root, &out_path)?;
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create probe dir {}: {e}", parent.display()))?;
    }
    let bin = if arch == "x86" { x86_bin } else { arm_bin };
    let mut args: Vec<String> = vec![
        "--task".to_string(),
        task.clone(),
        "--mode".to_string(),
        "answer".to_string(),
        "--out".to_string(),
        out_path.display().to_string(),
    ];
    // Reproduce the sanctioned held-out flags recorded in the committed
    // emit.log (these are routing flags, not proof text).
    if let Some(emitted_rel) = emitted_answer_rel(&answer_rel) {
        if let Some(dir) = Path::new(&emitted_rel).parent() {
            let log = root.join(dir).join("emit.log");
            if let Some(text) = fs::read_to_string(&log).ok() {
                let first = text.lines().next().unwrap_or("");
                let tokens: Vec<&str> = first.split_whitespace().collect();
                let mut i = 0;
                while i < tokens.len() {
                    if tokens[i] == "--spent" {
                        args.push("--spent".to_string());
                    } else if tokens[i] == "--spent-manifest" && i + 1 < tokens.len() {
                        let logged = tokens[i + 1];
                        let committed = "research/axis-a/spent-union.json";
                        let manifest = if (logged.starts_with(".bench/")
                            || logged.contains("/.bench/"))
                            && !root.join(logged).is_file()
                            && root.join(committed).is_file()
                        {
                            committed
                        } else {
                            logged
                        };
                        args.push("--spent-manifest".to_string());
                        args.push(manifest.to_string());
                        i += 1;
                    }
                    i += 1;
                }
            }
        }
    }
    let output = match Command::new(bin).args(&args).output() {
        Ok(output) => output,
        Err(error) => {
            return Ok(J::obj(vec![
                (
                    "command",
                    J::str(format!("{} {}", bin.display(), args.join(" "))),
                ),
                ("rc", J::Int(-1)),
                ("ok", J::Bool(false)),
                ("error", J::str(format!("cannot execute emitter: {error}"))),
                ("self_contained", J::Bool(false)),
                ("matches_answer", J::Bool(false)),
                ("unbound_identifiers", J::arr(vec![])),
            ]))
        }
    };
    let rc = output.status.code().unwrap_or(-1);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if rc != 0 || !out_path.is_file() {
        let tail: String = stderr
            .lines()
            .filter(|line| !line.trim().is_empty())
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        return Ok(J::obj(vec![
            (
                "command",
                J::str(format!("{} {}", bin.display(), args.join(" "))),
            ),
            ("rc", J::Int(rc as i64)),
            ("ok", J::Bool(false)),
            (
                "error",
                J::str(if tail.is_empty() {
                    "emitter failed without stderr".to_string()
                } else {
                    tail
                }),
            ),
            ("self_contained", J::Bool(false)),
            ("matches_answer", J::Bool(false)),
            ("unbound_identifiers", J::arr(vec![])),
        ]));
    }
    let bytes = fs::read(&out_path).map_err(|e| format!("cannot read probe output: {e}"))?;
    let generated_sha = sha256::hex(&bytes);
    let query_text = fs::read_to_string(root.join(&query_rel)).unwrap_or_default();
    let (symbols, _) = asc::load_allowlist_cached(&root)?;
    let text = String::from_utf8_lossy(&bytes);
    let (self_contained, names) = scan_unbound_names(&task, &text, &query_text, &symbols)?;
    let matches_answer = generated_sha == answer_sha;
    Ok(J::obj(vec![
        (
            "command",
            J::str(format!("{} {}", bin.display(), args.join(" "))),
        ),
        ("rc", J::Int(rc as i64)),
        ("ok", J::Bool(true)),
        ("generated_path", J::str(out_path.display().to_string())),
        ("generated_bytes", J::Int(bytes.len() as i64)),
        ("generated_sha256", J::str(generated_sha)),
        ("matches_answer", J::Bool(matches_answer)),
        ("self_contained", J::Bool(self_contained)),
        (
            "unbound_identifiers",
            J::arr(names.into_iter().map(J::str).collect()),
        ),
    ]))
}

fn ensure_staging_target(root: &Path, out_path: &Path) -> Result<(), String> {
    let normalized = out_path
        .components()
        .fold(PathBuf::new(), |mut acc, component| {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    acc.pop();
                }
                other => acc.push(other.as_os_str()),
            }
            acc
        });
    if let Ok(rel) = normalized.strip_prefix(root) {
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if let Err(error) = prl::refuse_raw_mutation(&rel_str) {
            return Err(error.message().to_string());
        }
        for prefix in PROTECTED_OUTPUT_ROOTS {
            if rel_str == prefix || rel_str.starts_with(&format!("{prefix}/")) {
                return Err(format!(
                    "raw-mutation-refused: probe output {rel_str} is under reserved root {prefix}"
                ));
            }
        }
    }
    let text = normalized.to_string_lossy().replace('\\', "/");
    for prefix in PROTECTED_OUTPUT_ROOTS {
        if text.contains(&format!("/{prefix}/")) {
            return Err(format!(
                "raw-mutation-refused: probe output {text} is under reserved root {prefix}"
            ));
        }
    }
    Ok(())
}

/// Validate complete sanctioned repair evidence for one pending row. Never
/// mutates raw artifacts; successful validation only records an evidence-
/// complete transition and leaves the strict headline unchanged until the
/// sanctioned admission tooling is run by the orchestrator.
pub fn apply_sanctioned_evidence(
    root: &Path,
    task: &str,
    evidence: &J,
) -> Result<J, prl::RepairError> {
    let plan = derive_repair_plan(root).map_err(prl::RepairError::Ledger)?;
    let row = j_array(plan.get("rows"))
        .iter()
        .find(|row| j_str(row.get("task")) == task)
        .cloned()
        .ok_or_else(|| {
            prl::RepairError::Ledger(format!(
                "sanctioned-repair: task {task} is not in the pending repair plan"
            ))
        })?;
    let transition = prl::require_sanctioned_repair(&row, Some(evidence))?;
    for key in [
        "emission_receipt",
        "evaluator_receipt",
        "sealed_replay_receipt",
        "admission_receipt",
    ] {
        let rel = evidence
            .get(key)
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        if !rel.starts_with("research/receipts/")
            || rel.contains("..")
            || Path::new(&rel).is_absolute()
        {
            return Err(prl::RepairError::RawMutation(format!(
                "raw-repair-refused:{key}-not-a-receipt:task={task}"
            )));
        }
        let path = root.join(&rel);
        let ok = path.is_file()
            && fs::metadata(&path)
                .map(|meta| meta.len() > 0)
                .unwrap_or(false);
        if !ok {
            return Err(prl::RepairError::RawMutation(format!(
                "raw-repair-refused:receipt-missing:task={task}:key={key}:path={rel}"
            )));
        }
    }
    let mut fields: Vec<(String, J)> = vec![
        ("task".to_string(), J::str(task)),
        (
            "transition".to_string(),
            transition
                .get("transition")
                .cloned()
                .unwrap_or_else(|| J::str("pending_repair -> sanctioned_repair_evidence_complete")),
        ),
        ("raw_mutation".to_string(), J::Bool(false)),
        (
            "new_answer_sha256".to_string(),
            transition
                .get("new_answer_sha256")
                .cloned()
                .unwrap_or(J::Null),
        ),
        ("receipts_verified".to_string(), J::Bool(true)),
        ("strict_headline_unchanged".to_string(), J::Bool(true)),
        (
            "note".to_string(),
            J::str(
                "Evidence-complete transition validated. Raw answer/coverage/status artifacts are untouched; the orchestrator must run the sanctioned admission tooling before the strict headline can change.",
            ),
        ),
    ];
    fields.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(J::obj(fields))
}

pub fn render_json(report: &J) -> String {
    let mut text = report.dumps_pretty(1, true, true);
    text.push('\n');
    text
}

fn md_cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

pub fn render_markdown(report: &J) -> String {
    let summary = report.get("summary").cloned().unwrap_or(J::Null);
    let strict = report.get("strict_admission").cloned().unwrap_or(J::Null);
    let headline_update = report.get("headline_update").cloned().unwrap_or(J::Null);
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Pending self-containment repair plan (T11.120.8)".to_string());
    lines.push(String::new());
    lines.push(
        "Deterministic per-row repair plan for the 33 pending self-containment rows. Generated by the native `self_containment_repair` tool from committed data only; no raw answer, coverage, observation or ledger file is edited."
            .to_string(),
    );
    lines.push(String::new());
    lines.push(format!(
        "- official coverage: **{}**",
        report
            .get("official_coverage")
            .and_then(|c| c.get("headline"))
            .map(J::py_str)
            .unwrap_or_default()
    ));
    lines.push(format!(
        "- strict headline: **{}** (honest: {}, updated: {})",
        report
            .get("strict_headline")
            .map(J::py_str)
            .unwrap_or_default(),
        j_bool(report.get("strict_headline_honest"), false),
        j_bool(report.get("headline_updated"), false)
    ));
    lines.push(format!(
        "- pending rows: **{}**; distinct unbound identifiers: **{}**; occurrences: **{}**",
        j_i64(summary.get("pending_repair_rows")),
        j_i64(summary.get("distinct_unbound_identifiers")),
        j_i64(summary.get("unbound_identifier_occurrences"))
    ));
    lines.push(format!(
        "- dispositions: `needs_emitter_change_and_refreeze` **{}** (the plan's reasons are rules/missing work, not mathematical hardness), `repairable_pending_admission` **{}**, `repaired_sanctioned` **{}**; pending after plan: **{}**",
        j_i64(summary.get("needs_emitter_change_and_refreeze_rows")),
        j_i64(summary.get("repairable_via_existing_generation")),
        j_i64(summary.get("repaired_by_sanctioned_tooling")),
        j_i64(summary.get("pending_after_repair"))
    ));
    lines.push(format!(
        "- strict admission (status report): self-contained accepted **{}**, pending repair **{}**, eligible **{}**, ineligible **{}**",
        j_i64(strict.get("self_contained_accepted")),
        j_i64(strict.get("pending_repair_unbound")),
        j_i64(strict.get("strict_admission_eligible_rows")),
        j_i64(strict.get("strict_admission_ineligible_rows"))
    ));
    lines.push(format!(
        "- clean-provenance headline (separate third headline): **{}**; post-lock clean-provenance self-contained accepted rows **{}**; strict self-contained accepted **{}**, pending repair **{}**",
        report
            .get("clean_provenance")
            .and_then(|c| c.get("headline"))
            .map(J::py_str)
            .unwrap_or_default(),
        report
            .get("clean_provenance")
            .and_then(|c| c.get("included_rows"))
            .map(|v| j_i64(Some(v)))
            .unwrap_or(0),
        report
            .get("clean_provenance")
            .and_then(|c| c.get("strict_self_contained_accepted"))
            .map(|v| j_i64(Some(v)))
            .unwrap_or(0),
        report
            .get("clean_provenance")
            .and_then(|c| c.get("strict_pending_repair"))
            .map(|v| j_i64(Some(v)))
            .unwrap_or(0)
    ));
    lines.push("- Note: proving a row's lemma makes its answer self-contained but does not make its template origin clean; strict and clean-provenance counts stay separate.".to_string());
    lines.push(String::new());
    lines.push("## Honest headline update".to_string());
    lines.push(String::new());
    lines.push(format!(
        "{}",
        headline_update
            .get("statement")
            .map(J::py_str)
            .unwrap_or_default()
    ));
    lines.push(String::new());
    lines.push(format!(
        "Reason: {}",
        headline_update
            .get("reason")
            .map(J::py_str)
            .unwrap_or_default()
    ));
    lines.push(String::new());
    lines.push("## Blocker counts".to_string());
    lines.push(String::new());
    lines.push("| blocker | rows |".to_string());
    lines.push("|---|---:|".to_string());
    let blocker_counts = summary.get("blocker_counts").cloned().unwrap_or(J::Null);
    if let Some(members) = blocker_counts.as_obj() {
        for (code, value) in members {
            lines.push(format!("| `{}` | {} |", code, j_i64(Some(value))));
        }
    }
    lines.push(String::new());
    lines.push("## Per-row repair plan".to_string());
    lines.push(String::new());
    lines.push(
        "| task | unbound (name x occurrences) | disposition | exact blockers | repair sites |"
            .to_string(),
    );
    lines.push("|---|---|---|---|---|".to_string());
    for row in j_array(report.get("rows")) {
        let unbound = j_array(row.get("unbound_identifiers"))
            .iter()
            .map(|u| {
                format!(
                    "`{}` x{}",
                    j_str(u.get("name")),
                    j_i64(u.get("occurrences"))
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let blockers = j_strings(row.get("blocker_codes"))
            .iter()
            .map(|code| format!("`{code}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let sites = j_strings(row.get("repair_sites"))
            .iter()
            .map(|site| format!("`{site}`"))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "| `{}` | {} | `{}` | {} | {} |",
            md_cell(&j_str(row.get("task"))),
            md_cell(&unbound),
            md_cell(&j_str(row.get("disposition"))),
            md_cell(&blockers),
            md_cell(&sites)
        ));
    }
    lines.push(String::new());
    lines.push("## Sanctioned workflow".to_string());
    lines.push(String::new());
    let workflow = report
        .get("sanctioned_path")
        .and_then(|p| p.get("workflow"))
        .cloned()
        .unwrap_or(J::Null);
    for item in j_array(Some(&workflow)) {
        lines.push(format!("- {}", item.py_str()));
    }
    lines.push(String::new());
    lines.push(format!(
        "Raw-mutation policy: {}",
        report
            .get("sanctioned_path")
            .and_then(|p| p.get("raw_mutation_policy"))
            .map(J::py_str)
            .unwrap_or_default()
    ));
    lines.push(String::new());
    lines.join("\n") + "\n"
}

fn set_obj_field(value: &mut J, key: &str, new_value: J) {
    if let J::Obj(members) = value {
        if let Some(entry) = members.iter_mut().find(|(k, _)| k == key) {
            entry.1 = new_value;
        } else {
            members.push((key.to_string(), new_value));
        }
    }
}

/// Merge live sanctioned-generation probe outcomes into the plan and recompute
/// the honest accounting. A self-contained probe output becomes a
/// `repairable_pending_admission` candidate (never `repaired` without evidence);
/// a still-unbound or failed probe stays `needs_emitter_change_and_refreeze`.
fn probe_updated_report(report: &J, probes: &BTreeMap<String, J>) -> J {
    let mut rows_new: Vec<J> = Vec::new();
    for row in j_array(report.get("rows")) {
        let task = j_str(row.get("task"));
        let mut row_new = row.clone();
        if let Some(probe) = probes.get(&task) {
            if let J::Obj(members) = &mut row_new {
                members.push(("probe".to_string(), probe.clone()));
            }
            let ok = j_bool(probe.get("ok"), false);
            let clean = j_bool(probe.get("self_contained"), false);
            let mut blockers: Vec<J> = j_array(row.get("exact_blockers")).to_vec();
            if ok && clean {
                blockers.retain(|b| j_str(b.get("code")) != BLOCKER_EMITTER_UNBOUND);
                set_obj_field(&mut row_new, "disposition", J::str(DISPOSITION_REPAIRABLE));
                set_obj_field(
                    &mut row_new,
                    "repairable_via_existing_generation",
                    J::Bool(true),
                );
            } else if !ok {
                let reason = format!(
                    "probe failed rc={} error={}",
                    j_i64(probe.get("rc")),
                    j_str(probe.get("error"))
                );
                if !blockers
                    .iter()
                    .any(|b| j_str(b.get("code")) == BLOCKER_PROBE_FAILED)
                {
                    blockers.push(blocker_obj(BLOCKER_PROBE_FAILED, Some(reason)));
                }
            }
            blockers.sort_by(|a, b| j_str(a.get("code")).cmp(&j_str(b.get("code"))));
            let codes: Vec<J> = blockers
                .iter()
                .map(|b| J::str(j_str(b.get("code"))))
                .collect();
            set_obj_field(&mut row_new, "exact_blockers", J::arr(blockers));
            set_obj_field(&mut row_new, "blocker_codes", J::arr(codes));
        }
        rows_new.push(row_new);
    }

    let mut disposition_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut blocker_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut blocked = 0i64;
    let mut repairable = 0i64;
    let mut pending_after = 0i64;
    for row in &rows_new {
        let disposition = j_str(row.get("disposition"));
        *disposition_counts.entry(disposition.clone()).or_insert(0) += 1;
        if disposition == DISPOSITION_REPAIRABLE {
            repairable += 1;
        } else {
            blocked += 1;
        }
        if j_bool(row.get("pending_repair"), true) {
            pending_after += 1;
        }
        for code in j_strings(row.get("blocker_codes")) {
            *blocker_counts.entry(code).or_insert(0) += 1;
        }
    }
    let mut updated = report.clone();
    set_obj_field(&mut updated, "rows", J::arr(rows_new));
    let headline = j_str(updated.get("strict_headline"));
    let official_accepted = j_i64(
        updated
            .get("official_coverage")
            .and_then(|c| c.get("official_accepted_rows")),
    );
    if let Some(members) = updated.as_obj_mut() {
        if let Some((_, J::Obj(summary_members))) = members.iter_mut().find(|(k, _)| k == "summary")
        {
            let set = |members: &mut Vec<(String, J)>, key: &str, value: J| {
                if let Some(entry) = members.iter_mut().find(|(k, _)| k == key) {
                    entry.1 = value;
                } else {
                    members.push((key.to_string(), value));
                }
            };
            set(
                summary_members,
                "disposition_counts",
                obj_from_map(&disposition_counts),
            );
            set(
                summary_members,
                "blocker_counts",
                obj_from_map(&blocker_counts),
            );
            set(
                summary_members,
                "needs_emitter_change_and_refreeze_rows",
                J::Int(blocked),
            );
            set(
                summary_members,
                "repairable_via_existing_generation",
                J::Int(repairable),
            );
            set(
                summary_members,
                "pending_after_repair",
                J::Int(pending_after),
            );
        }
        if let Some((_, J::Obj(strict_members))) =
            members.iter_mut().find(|(k, _)| k == "strict_admission")
        {
            let set = |members: &mut Vec<(String, J)>, key: &str, value: J| {
                if let Some(entry) = members.iter_mut().find(|(k, _)| k == key) {
                    entry.1 = value;
                } else {
                    members.push((key.to_string(), value));
                }
            };
            set(
                strict_members,
                "needs_emitter_change_and_refreeze_rows",
                J::Int(blocked),
            );
            set(
                strict_members,
                "repairable_via_existing_generation",
                J::Int(repairable),
            );
            set(
                strict_members,
                "pending_after_repair",
                J::Int(pending_after),
            );
        }
        let statement = format!(
            "Strict headline remains \"{headline}\": 0 sanctioned repairs applied, {pending_after} rows still pending, {blocked} need emitter change and refreeze, {repairable} repairable via current sanctioned generation. It is not raised toward {official_accepted} without sanctioned evidence."
        );
        if let Some((_, J::Obj(update_members))) =
            members.iter_mut().find(|(k, _)| k == "headline_update")
        {
            let set = |members: &mut Vec<(String, J)>, key: &str, value: J| {
                if let Some(entry) = members.iter_mut().find(|(k, _)| k == key) {
                    entry.1 = value;
                } else {
                    members.push((key.to_string(), value));
                }
            };
            set(update_members, "statement", J::str(statement));
        }
    }
    updated
}

fn default_emit_bin(root: &Path, name: &str) -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    root.join("target/debug").join(name)
}

fn summary_line(report: &J) -> String {
    let summary = report.get("summary").cloned().unwrap_or(J::Null);
    let headline = report
        .get("strict_headline")
        .map(J::py_str)
        .unwrap_or_default();
    format!(
        "self_containment_repair: pending={} needs_emitter_change_and_refreeze={} repairable={} repaired={} pending_after={} strict_headline={:?} headline_updated={}",
        j_i64(summary.get("pending_repair_rows")),
        j_i64(summary.get("needs_emitter_change_and_refreeze_rows")),
        j_i64(summary.get("repairable_via_existing_generation")),
        j_i64(summary.get("repaired_by_sanctioned_tooling")),
        j_i64(summary.get("pending_after_repair")),
        headline,
        j_bool(report.get("headline_updated"), false)
    )
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root_arg = prl::default_repo_root().display().to_string();
    let mut write = false;
    let mut check = false;
    let mut json_arg = PLAN_JSON_REL.to_string();
    let mut md_arg = PLAN_MD_REL.to_string();
    let mut probe = false;
    let mut probe_out: Option<String> = None;
    let mut emit_bin: Option<String> = None;
    let mut emit_x86_bin: Option<String> = None;
    let mut evidence_arg: Option<String> = None;
    let mut task_arg: Option<String> = None;
    let mut index = 0usize;
    while index < argv.len() {
        let argument = &argv[index];
        let (flag, inline_value) = match argument.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (argument.as_str(), None),
        };
        let mut take_value = |name: &str| -> Option<String> {
            if let Some(value) = inline_value.clone() {
                return Some(value);
            }
            if index + 1 < argv.len() {
                index += 1;
                Some(argv[index].clone())
            } else {
                eprintln!("self_containment_repair: error: argument {name}: expected one argument");
                None
            }
        };
        match flag {
            "--root" => {
                let Some(value) = take_value("--root") else {
                    return 2;
                };
                root_arg = value;
            }
            "--write" => {
                if inline_value.is_some() {
                    eprintln!(
                        "self_containment_repair: error: argument --write: ignored explicit argument"
                    );
                    return 2;
                }
                write = true;
            }
            "--check" => {
                if inline_value.is_some() {
                    eprintln!(
                        "self_containment_repair: error: argument --check: ignored explicit argument"
                    );
                    return 2;
                }
                check = true;
            }
            "--json" => {
                let Some(value) = take_value("--json") else {
                    return 2;
                };
                json_arg = value;
            }
            "--md" => {
                let Some(value) = take_value("--md") else {
                    return 2;
                };
                md_arg = value;
            }
            "--probe-generation" => {
                if inline_value.is_some() {
                    eprintln!(
                        "self_containment_repair: error: argument --probe-generation: ignored explicit argument"
                    );
                    return 2;
                }
                probe = true;
            }
            "--probe-out" => {
                let Some(value) = take_value("--probe-out") else {
                    return 2;
                };
                probe_out = Some(value);
            }
            "--emit-bin" => {
                let Some(value) = take_value("--emit-bin") else {
                    return 2;
                };
                emit_bin = Some(value);
            }
            "--emit-x86-bin" => {
                let Some(value) = take_value("--emit-x86-bin") else {
                    return 2;
                };
                emit_x86_bin = Some(value);
            }
            "--evidence" => {
                let Some(value) = take_value("--evidence") else {
                    return 2;
                };
                evidence_arg = Some(value);
            }
            "--task" => {
                let Some(value) = take_value("--task") else {
                    return 2;
                };
                task_arg = Some(value);
            }
            other => {
                eprintln!("self_containment_repair: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        index += 1;
    }
    let root = PathBuf::from(&root_arg)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(&root_arg));
    if let Some(evidence_path) = evidence_arg {
        let evidence = match parse_json_file(Path::new(&evidence_path)) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("self_containment_repair: REFUSED: evidence unreadable: {error}");
                return 2;
            }
        };
        let task = task_arg
            .or_else(|| evidence.get("task").map(J::py_str))
            .unwrap_or_default();
        if task.is_empty() {
            eprintln!("self_containment_repair: REFUSED: --task or evidence.task is required");
            return 2;
        }
        match apply_sanctioned_evidence(&root, &task, &evidence) {
            Ok(transition) => {
                println!(
                    "self_containment_repair: evidence=validated task={task} raw_mutation=false strict_headline_unchanged=true"
                );
                println!("{}", transition.dumps_canonical(true));
                return 0;
            }
            Err(error) => {
                eprintln!("self_containment_repair: REFUSED: {}", error.message());
                return 2;
            }
        }
    }
    if !write && !check {
        for target in [&json_arg, &md_arg] {
            if let Err(error) = refuse_raw_edit(target) {
                eprintln!("self_containment_repair: REFUSED: {}", error.message());
                return 2;
            }
        }
    }
    let report = match derive_repair_plan(&root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("self_containment_repair: REFUSED: {error}");
            return 2;
        }
    };
    if probe {
        let Some(out_dir) = probe_out.as_deref() else {
            eprintln!("self_containment_repair: error: --probe-generation requires --probe-out");
            return 2;
        };
        let out_dir = PathBuf::from(out_dir);
        if let Err(error) = ensure_staging_target(&root, &out_dir.join("probe.answer")) {
            eprintln!("self_containment_repair: REFUSED: {error}");
            return 2;
        }
        let arm_bin = emit_bin
            .map(PathBuf::from)
            .unwrap_or_else(|| default_emit_bin(&root, "emit"));
        let x86_bin = emit_x86_bin
            .map(PathBuf::from)
            .unwrap_or_else(|| default_emit_bin(&root, "emit_x86"));
        let mut probe_counts: BTreeMap<String, i64> = BTreeMap::new();
        let mut probe_rows: Vec<J> = Vec::new();
        let mut probe_map: BTreeMap<String, J> = BTreeMap::new();
        for row in j_array(report.get("rows")).to_vec() {
            let task = j_str(row.get("task"));
            match probe_row_generation(&root, &row, &out_dir, &arm_bin, &x86_bin) {
                Ok(result) => {
                    let key = if j_bool(result.get("ok"), false) {
                        if j_bool(result.get("self_contained"), false) {
                            "self_contained".to_string()
                        } else {
                            "unbound".to_string()
                        }
                    } else {
                        "failed".to_string()
                    };
                    *probe_counts.entry(key).or_insert(0) += 1;
                    probe_map.insert(task.clone(), result.clone());
                    probe_rows.push(J::obj(vec![("task", J::str(task)), ("probe", result)]));
                }
                Err(error) => {
                    *probe_counts.entry("error".to_string()).or_insert(0) += 1;
                    let result = J::obj(vec![("ok", J::Bool(false)), ("error", J::str(error))]);
                    probe_map.insert(task.clone(), result.clone());
                    probe_rows.push(J::obj(vec![("task", J::str(task)), ("probe", result)]));
                }
            }
        }
        // Attach probe results and recompute per-row dispositions/counts; the
        // strict headline only changes with complete sanctioned evidence.
        let mut updated = probe_updated_report(&report, &probe_map);
        if let J::Obj(members) = &mut updated {
            members.push((
                "probe".to_string(),
                J::obj(vec![
                    ("command", J::str("--probe-generation")),
                    ("probe_out", J::str(out_dir.display().to_string())),
                    ("counts", obj_from_map(&probe_counts)),
                    ("rows", J::arr(probe_rows)),
                ]),
            ));
        }
        let counts_line = probe_counts
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        println!("self_containment_repair: probe {counts_line}");
        println!("{}", summary_line(&updated));
        if write || check {
            // Probe mode is diagnostic; never write probe-dependent bytes to
            // the committed deterministic plan files.
            eprintln!("self_containment_repair: probe mode does not write plan files");
            return 2;
        }
        return 0;
    }
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    if write {
        let ledger = match prl::derive_ledger(&root) {
            Ok(ledger) => ledger,
            Err(error) => {
                eprintln!("self_containment_repair: REFUSED: {}", error.message());
                return 2;
            }
        };
        if let Err(error) = prl::verify_dry_run_plan(&root, &ledger) {
            eprintln!("self_containment_repair: REFUSED: {}", error.message());
            return 2;
        }
        if let Err(error) = sanctioned_write_text(&root, &json_arg, &json_text) {
            eprintln!("self_containment_repair: REFUSED: {}", error.message());
            return 2;
        }
        if let Err(error) = sanctioned_write_text(&root, &md_arg, &md_text) {
            eprintln!("self_containment_repair: REFUSED: {}", error.message());
            return 2;
        }
        println!(
            "self_containment_repair: wrote {} ({} bytes), {} ({} bytes)",
            json_arg,
            json_text.len(),
            md_arg,
            md_text.len()
        );
        println!("{}", summary_line(&report));
        return 0;
    }
    if check {
        let json_path = root.join(&json_arg);
        let md_path = root.join(&md_arg);
        let mut drift: Vec<String> = Vec::new();
        if fs::read_to_string(&json_path)
            .map(|t| t == json_text)
            .unwrap_or(false)
            == false
        {
            drift.push(json_arg.clone());
        }
        if fs::read_to_string(&md_path)
            .map(|t| t == md_text)
            .unwrap_or(false)
            == false
        {
            drift.push(md_arg.clone());
        }
        if !drift.is_empty() {
            eprintln!("self_containment_repair: DRIFT: {}", drift.join(", "));
            return 1;
        }
        let ledger = match prl::derive_ledger(&root) {
            Ok(ledger) => ledger,
            Err(error) => {
                eprintln!("self_containment_repair: REFUSED: {}", error.message());
                return 2;
            }
        };
        if let Err(error) = prl::verify_dry_run_plan(&root, &ledger) {
            eprintln!("self_containment_repair: REFUSED: {}", error.message());
            return 2;
        }
        println!("{}", summary_line(&report));
        println!("self_containment_repair: OK plan drift=false");
        return 0;
    }
    println!("{}", summary_line(&report));
    0
}
