//! XCII.30 — identity rebinding guard.
//!
//! The dependency-closed replay evidence (`research/receipts/xcii25-…json`)
//! must name the **same answer identity** as the current provenance audit
//! (`research/receipts/xcii22-provenance-audit.json`).  XCII.25 replayed the
//! historical XCII.21 bytes; after the de-ports the emitter's answer text moved,
//! so the replay evidence drifted on 20 of 121 tasks.  This file makes that
//! drift a test failure rather than something a reader has to notice:
//!
//! 1. the replay set must EQUAL the audit set (exact equality, no subset
//!    relaxation): every accepted answer is dependency-closed replayed.  Both
//!    documents also retain the two historical `bignum_madd` rows that T9.5.1
//!    restored (append-only evidence); they are named in
//!    `research/receipts/supersession-events.json` and are never counted as
//!    accepted, so the equality is over the accepted set plus those two
//!    recorded historical rows;
//! 2. no task id may appear twice in either document; and
//! 3. for every replayed task, the replay row's `answer_sha256` must equal the
//!    audit entry's.
//!
//! XCII.34 replayed the 36 accepted answers the earlier sweep had not covered
//! (four ARM and four x86 fixed-width reductions, 28 byte-order conversions),
//! so at that point the replay and the audit enumerated the same 157 tasks.
//! XCII.35 then added 14 single-word accepted answers to the audit before any
//! dependency-closed replay of them, so the relation was subset until XCII.44
//! replayed the 44 outstanding answers (the copy/digit/even/iszero/mux/
//! nonzero/odd/of_word/optneg and word_* families). The two sets now coincide,
//! and this guard enforces that equality.
//!
//! It is hermetic: it reads only committed JSON.
//!
//! The live variant is opt-in (`TEKMERION_XCII30_LIVE=1`).  It re-emits each
//! task's `inlined_answer` with the current tree, asserts its SHA-256 equals the
//! audit's, and — when `TEKMERION_XCII30_DUMP` names a directory — writes the
//! exact bytes so the XCII.30 replay can insert *the audited artefact* rather
//! than a historical one.  `TEKMERION_XCII30_ONLY` optionally restricts the
//! live run to a newline-separated task list (bounded runtime).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::csv;
use tekmerion::tools::guard;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::sha256;

const AUDIT: &str = "research/receipts/xcii22-provenance-audit.json";
const REPLAY: &str = "research/receipts/xcii25-dependency-closed-replay.json";
const ADMISSION_TRANSACTION: &str = "research/receipts/t11_138_admission_transaction.json";
const PRIOR_ADMISSION_RESULTS: [&str; 3] = [
    "research/receipts/t11_139_official_eval/apply_result.json",
    "research/receipts/t11_139_admission35_measurements/apply_result.json",
    "research/receipts/t11_140_publication_validation_measurements/admission_apply/apply_result.json",
];
const ADMISSION_RECORDS_DIR: &str = "research/receipts/t11_138_admission_records";
const OFFICIAL_EVAL_DIR: &str = "research/receipts/t11_139_official_eval";
const HISTORICAL_AUDIT_ACCEPTED: usize = 279;

const LIVE_ENV: &str = "TEKMERION_XCII30_LIVE";
const DUMP_ENV: &str = "TEKMERION_XCII30_DUMP";
const ONLY_ENV: &str = "TEKMERION_XCII30_ONLY";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read_doc(rel: &str) -> Json {
    let path = repo().join(rel);
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    json::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `(task, answer_sha256)` pairs from an array of task/row entries, rejecting
/// duplicate task ids before they can be collapsed into a map.
fn task_hashes(doc: &Json, array_key: &str, rel: &str) -> Vec<(String, String)> {
    let entries = doc
        .get(array_key)
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("{rel}: missing array {array_key:?}"));
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        let task = entry
            .get("task")
            .and_then(Json::as_str)
            .unwrap_or_else(|| panic!("{rel}: entry without a task id"))
            .to_string();
        assert!(
            seen.insert(task.clone()),
            "{rel}: duplicate task id {task:?}"
        );
        let hash = entry
            .get("answer_sha256")
            .and_then(Json::as_str)
            .unwrap_or_else(|| panic!("{rel}: {task} has no answer_sha256"))
            .to_string();
        out.push((task, hash));
    }
    out
}

#[test]
fn replay_evidence_names_the_current_audit_identities() {
    let audit = read_doc(AUDIT);
    let replay = read_doc(REPLAY);

    // Authority 1: the historical XCII.22 provenance audit is an immutable
    // 279-row manifest of accepted answer identities.
    let audit_hashes = task_hashes(&audit, "tasks", AUDIT);
    assert_eq!(
        audit_hashes.len(),
        HISTORICAL_AUDIT_ACCEPTED,
        "{AUDIT}: historical accepted-identity audit must hold 279 rows"
    );
    // Authority 2: the dependency-closed replay is append-only and now covers
    // the audit rows plus sanctioned admitted rows.
    let replay_hashes = task_hashes(&replay, "rows", REPLAY);
    let audit_map: BTreeMap<_, _> = audit_hashes.into_iter().collect();
    let replay_map: BTreeMap<_, _> = replay_hashes.into_iter().collect();

    assert!(
        replay_map.len() >= audit_map.len(),
        "{REPLAY}: replay set must name every accepted answer in {AUDIT}"
    );
    let missing: Vec<&String> = audit_map
        .keys()
        .filter(|task| !replay_map.contains_key(*task))
        .collect();
    assert!(
        missing.is_empty(),
        "{REPLAY}: replay set is missing audit task(s): {missing:?}"
    );

    let mut drift = Vec::new();
    for (task, audit_hash) in &audit_map {
        let replay_hash = &replay_map[task];
        if replay_hash != audit_hash {
            drift.push(format!(
                "{task}: replay answer_sha256 {replay_hash} != audit {audit_hash}"
            ));
        }
    }
    assert!(
        drift.is_empty(),
        "stale replay evidence (answer identities rebind):\n{}",
        drift.join("\n")
    );

    // Rows beyond the historical audit are NOT ignored: they must equal the
    // sanctioned admission transaction's task set and be corroborated by three
    // independent authorities (the coverage ledger, the isolated official
    // evaluator receipt, and the committed observation answer bytes).
    let extra_tasks: BTreeSet<String> = replay_map
        .keys()
        .filter(|task| !audit_map.contains_key(*task))
        .cloned()
        .collect();
    let transaction = read_doc(ADMISSION_TRANSACTION);
    let mut transaction_tasks: BTreeSet<String> = transaction
        .get("tasks")
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("{ADMISSION_TRANSACTION}: missing tasks array"))
        .iter()
        .map(|entry| {
            entry
                .get("task")
                .and_then(Json::as_str)
                .unwrap_or_else(|| panic!("{ADMISSION_TRANSACTION}: task entry without task id"))
                .to_string()
        })
        .collect();
    // The current transaction file records the latest admission; earlier
    // sanctioned admissions remain recorded in the T11.139 official-eval,
    // T11.139 admission35 and T11.140.1 apply results, and the T11.142.5,
    // T11.145, T11.146 and T11.149 admissions carry committed per-task
    // admission records in t11_138_admission_records. Replay rows outside the
    // historical audit must equal the union of all sanctioned admission tasks.
    for prior_rel in PRIOR_ADMISSION_RESULTS {
        let prior = read_doc(prior_rel);
        for entry in prior
            .get("tasks")
            .and_then(Json::as_array)
            .unwrap_or_else(|| panic!("{prior_rel}: missing tasks array"))
        {
            transaction_tasks.insert(
                entry
                    .get("task")
                    .and_then(Json::as_str)
                    .unwrap_or_else(|| panic!("{prior_rel}: task entry without task id"))
                    .to_string(),
            );
        }
    }
    for entry in
        fs::read_dir(repo().join(ADMISSION_RECORDS_DIR)).expect("read t11_138_admission_records")
    {
        let entry = entry.expect("admission record entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let rel = format!(
            "{ADMISSION_RECORDS_DIR}/{}",
            entry.file_name().to_string_lossy()
        );
        let record = read_doc(&rel);
        transaction_tasks.insert(
            record
                .get("task")
                .and_then(Json::as_str)
                .unwrap_or_else(|| panic!("{rel}: record without task id"))
                .to_string(),
        );
    }
    assert_eq!(
        extra_tasks, transaction_tasks,
        "replay rows outside the historical audit must be exactly the sanctioned admission transaction tasks"
    );

    let coverage_text = fs::read_to_string(repo().join("research/axis-a/coverage.csv"))
        .expect("coverage.csv readable");
    let coverage_rows = csv::parse_dicts(&coverage_text).expect("coverage.csv parses");
    let coverage_status: BTreeMap<String, String> = coverage_rows
        .iter()
        .map(|row| {
            (
                row.get("task").cloned().unwrap_or_default(),
                row.get("status").cloned().unwrap_or_default(),
            )
        })
        .collect();
    let replay_rows = replay
        .get("rows")
        .and_then(Json::as_array)
        .expect("replay rows");
    for task in &extra_tasks {
        assert_eq!(
            coverage_status.get(task).map(String::as_str),
            Some("official_accepted"),
            "{task}: extra replay task must be official_accepted in the live ledger"
        );
        let row = replay_rows
            .iter()
            .find(|row| row.get("task").and_then(Json::as_str) == Some(task.as_str()))
            .unwrap_or_else(|| panic!("{task}: replay row missing"));
        assert_eq!(
            row.get("identity").and_then(Json::as_str),
            Some("sealed-capture-admission"),
            "{task}: extra replay row must carry the sealed-capture-admission identity"
        );
        let admission_receipt = row
            .get("admission_receipt")
            .and_then(Json::as_str)
            .unwrap_or_else(|| panic!("{task}: missing admission_receipt"));
        assert!(
            repo().join(admission_receipt).is_file(),
            "{task}: admission receipt {admission_receipt} must exist"
        );
        let slug = task.replace('.', "__");
        let receipt_rel = format!("{OFFICIAL_EVAL_DIR}/{slug}.json");
        let receipt = read_doc(&receipt_rel);
        assert_eq!(
            receipt.get("task").and_then(Json::as_str),
            Some(task.as_str()),
            "{receipt_rel}: task"
        );
        assert_eq!(receipt.get("verdict").and_then(Json::as_str), Some("OK"));
        assert_eq!(receipt.get("rc").and_then(Json::as_i64), Some(0));
        let receipt_answer = receipt
            .get("answer")
            .and_then(|answer| answer.get("sha256"))
            .and_then(Json::as_str)
            .unwrap_or_else(|| panic!("{receipt_rel}: answer sha256 missing"));
        assert_eq!(
            receipt_answer, replay_map[task],
            "{task}: replay answer_sha256 must match the isolated official evaluator receipt"
        );
        let answer_fed = repo()
            .join("research/axis-a/observations")
            .join(&slug)
            .join("answer.fed");
        let answer_fed_bytes = fs::read(&answer_fed)
            .unwrap_or_else(|error| panic!("{}: {error}", answer_fed.display()));
        assert_eq!(
            sha256::hex(&answer_fed_bytes),
            replay_map[task],
            "{task}: replay answer_sha256 must match the committed observation answer.fed"
        );
    }
}

fn split_task(task: &str) -> Option<(String, String, String)> {
    let (arch, rest) = task.split_once('.')?;
    let (base, _theorem) = rest.split_once('.')?;
    let body = base.strip_prefix("bignum_")?;
    for op in [
        "montmul",
        "montsqr",
        "fromlebytes",
        "tolebytes",
        "frombebytes",
        "tobebytes",
        "littleendian",
        "bigendian",
        "add",
        "sub",
        "neg",
        "double",
        "triple",
        "half",
        "sqr",
        "mul",
        "mod",
    ] {
        // XCII.89: a generic routine (`bignum_add`, `bignum_sub`) has no
        // family suffix.  The emitter derives the family from the object file
        // stem, so an empty family is correct here; this lets the live guard
        // cover the generic arithmetic closes.
        if body == op {
            return Some((arch.to_string(), op.to_string(), String::new()));
        }
        if let Some(family) = body.strip_prefix(op).and_then(|r| r.strip_prefix('_')) {
            if !family.is_empty() {
                return Some((arch.to_string(), op.to_string(), family.to_string()));
            }
        }
    }
    None
}

fn emit_answer(task: &str, policy: &guard::GuardPolicy) -> Result<String, String> {
    let (arch, op, _family) = split_task(task).ok_or_else(|| format!("unparsed task {task}"))?;
    let root = repo();
    let info = match arch.as_str() {
        "arm" => tekmerion::tools::emit::build_arm(&op, task, policy, &root).map(|i| i.tactic),
        "x86" => tekmerion::tools::emit::build_x86(&op, task, policy, &root).map(|i| i.tactic),
        other => return Err(format!("unknown arch {other}")),
    }
    .map_err(|e| format!("{task}: {e}"))?;
    // The audited artefact is `inlined_answer`, exactly as the XCII.22 detector
    // hashed it — not the `--mode answer` CLI, which substitutes the
    // solver-free variant for algebraic routes.
    tekmerion::tools::emit::inlined_answer(&info, &root).map_err(|e| format!("{task}: {e}"))
}

fn collect_spent_ids(dir: &Path, ids: &mut BTreeSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_spent_ids(&path, ids);
        } else if kind.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let Ok(parsed) = json::parse(&bytes) else {
                continue;
            };
            if let Some(spent) = parsed.get("spent").and_then(Json::as_obj) {
                for (id, reason) in spent {
                    if reason.as_str().is_some() {
                        ids.insert(id.clone());
                    }
                }
            }
        }
    }
}

fn union_spent_manifest(dir: &Path) -> PathBuf {
    let mut ids = BTreeSet::new();
    collect_spent_ids(&repo().join("research"), &mut ids);
    assert!(
        !ids.is_empty(),
        "no disclosed spent manifest under research/"
    );
    let mut spent = BTreeMap::new();
    for id in ids {
        spent.insert(
            id,
            Json::Str("XCII.30 identity-rebinding emission permit.".to_string()),
        );
    }
    let mut obj = BTreeMap::new();
    obj.insert(
        "decision".to_string(),
        Json::Str(
            "XCII.30 identity rebinding (research/receipts/xcii30-identity-rebinding.md): union of disclosed spent manifests under research/, used only to re-emit answers the official evaluator already accepted."
                .to_string(),
        ),
    );
    obj.insert("spent".to_string(), Json::Obj(spent));
    let path = dir.join("spent-union.json");
    fs::write(&path, json::encode(&Json::Obj(obj)))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

#[test]
fn live_answers_match_the_audit_identities() {
    if std::env::var(LIVE_ENV).ok().as_deref() != Some("1") {
        return;
    }

    let audit = read_doc(AUDIT);
    let audit_map: BTreeMap<String, String> =
        task_hashes(&audit, "tasks", AUDIT).into_iter().collect();

    let mut tasks: Vec<String> = audit_map.keys().cloned().collect();
    if let Ok(list) = std::env::var(ONLY_ENV) {
        let wanted: BTreeSet<String> = fs::read_to_string(&list)
            .unwrap_or_else(|e| panic!("{list}: {e}"))
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect();
        tasks.retain(|t| wanted.contains(t));
        assert!(!tasks.is_empty(), "{ONLY_ENV}={list}: no known task id");
    }

    let dump = std::env::var(DUMP_ENV).ok().filter(|d| !d.is_empty());
    if let Some(dir) = &dump {
        fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{dir}: {e}"));
    }

    let scratch = std::env::temp_dir().join(format!(
        "tekmerion-xcii30-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&scratch).unwrap_or_else(|e| panic!("{}: {e}", scratch.display()));
    let manifest = union_spent_manifest(&scratch);
    let policy = guard::spent_policy(&manifest, &repo(), &guard::default_held_out())
        .expect("spent union policy");

    let mut failures = Vec::new();
    for task in &tasks {
        let answer = match emit_answer(task, &policy) {
            Ok(a) => a,
            Err(e) => {
                failures.push(e);
                continue;
            }
        };
        let got = sha256::hex(answer.as_bytes());
        let want = &audit_map[task];
        if &got != want {
            failures.push(format!("{task}: emitted {got} != audit {want}"));
            continue;
        }
        if let Some(dir) = &dump {
            let slug = task.replace('.', "_");
            fs::write(Path::new(dir).join(format!("{slug}.txt")), &answer)
                .unwrap_or_else(|e| panic!("{slug}.txt: {e}"));
        }
    }
    let _ = fs::remove_dir_all(&scratch);
    assert!(
        failures.is_empty(),
        "current emitter does not reproduce the audited identities:\n{}",
        failures.join("\n")
    );
}
