//! Ported `dev/e2e_demo/test_demo.py` (T11.131.8c).
//!
//! The live prototype demo copies a 145 MB committed bundle whose bound
//! observation references the protected `.bench` semantics path and stops at
//! `admit-observation-real` in this environment. This port builds a bounded
//! synthetic repository (a small synthetic ELF object, tiny bundle files, and a
//! native generated bound-observation record) and runs the full native
//! `dev_e2e_demo` lifecycle against it. No protected path, real answer text,
//! kernel, HOL build or Python runtime is touched.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::dev_e2e_demo_demo;
use tekmerion::tools::failure_store::{self, FailureStore};
use tekmerion::tools::py_json::J;
use tekmerion::tools::redteam_common;
use tekmerion::tools::sha256;

use crate::support::*;

const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
const OBS_REL: &str =
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json";
const BUNDLE_REL: &str = "research/evidence/x86.bignum_madd";

fn put_u16(out: &mut [u8], offset: usize, value: u16) {
    out[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(out: &mut [u8], offset: usize, value: u32) {
    out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u64(out: &mut [u8], offset: usize, value: u64) {
    out[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

/// Minimal little-endian ELF64 object with a non-empty `.text` section and a
/// `.shstrtab` section, sufficient for `controlled_flip`.
fn synthetic_elf_with_text() -> Vec<u8> {
    let text = b"SYNTHETIC_MADD_TEXT";
    let shstr = b"\0.text\0.shstrtab\0";
    let text_off = 64usize;
    let shstr_off = text_off + text.len();
    let shoff = shstr_off + shstr.len();
    let mut out = vec![0u8; shoff + 3 * 64];
    let ident: [u8; 16] = [0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    out[..16].copy_from_slice(&ident);
    put_u16(&mut out, 0x10, 1); // ET_REL
    put_u16(&mut out, 0x12, 62); // EM_X86_64
    put_u32(&mut out, 0x14, 1);
    put_u64(&mut out, 0x28, shoff as u64);
    put_u16(&mut out, 0x34, 64);
    put_u16(&mut out, 0x3a, 64);
    put_u16(&mut out, 0x3c, 3);
    put_u16(&mut out, 0x3e, 2);
    out[text_off..text_off + text.len()].copy_from_slice(text);
    out[shstr_off..shstr_off + shstr.len()].copy_from_slice(shstr);
    // Section 1: .text
    let s1 = shoff + 64;
    put_u32(&mut out, s1, 1);
    put_u32(&mut out, s1 + 4, 1);
    put_u64(&mut out, s1 + 8, 6);
    put_u64(&mut out, s1 + 24, text_off as u64);
    put_u64(&mut out, s1 + 32, text.len() as u64);
    put_u64(&mut out, s1 + 48, 16);
    // Section 2: .shstrtab
    let s2 = shoff + 128;
    put_u32(&mut out, s2, 7);
    put_u32(&mut out, s2 + 4, 3);
    put_u64(&mut out, s2 + 24, shstr_off as u64);
    put_u64(&mut out, s2 + 32, shstr.len() as u64);
    put_u64(&mut out, s2 + 48, 1);
    out
}

fn file_entry(name: &str, bytes: &[u8]) -> tekmerion::tools::json::Json {
    use tekmerion::tools::json::Json;
    Json::object([
        ("name", Json::Str(name.to_string())),
        ("sha256", Json::Str(sha256::hex(bytes))),
        ("bytes", Json::Int(bytes.len() as i64)),
        ("source", Json::Str("synthetic fixture".into())),
    ])
}

fn build_synthetic_repo(tmp: &TempDir) -> PathBuf {
    use tekmerion::tools::json::Json;
    let repo = tmp.path().join("repo");
    let bundle_rel = repo.join(BUNDLE_REL);
    fs::create_dir_all(&bundle_rel).unwrap();
    let object_bytes = synthetic_elf_with_text();
    let answer_bytes = b"(fun g -> g)\n";
    let statement_bytes = b"`!x. x = x`\n";
    let raw_transcript = b"synthetic capture transcript\n";
    let transcript_xz = redteam_common::xz_compress(raw_transcript).expect("xz transcript");
    let conclusion_sha = sha256::hex(b"synthetic-conclusion");
    let answer_sha = sha256::hex(answer_bytes);
    let object_sha = sha256::hex(&object_bytes);
    let verdict_text = format!(
        "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256={conclusion_sha} answer_sha256={answer_sha} object_sha256={object_sha} hyp=0 frees=0 mask=[1, 2, 3] source={TASK}\nsealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
    );
    let files: Vec<(&str, &[u8])> = vec![
        ("README.md", b"synthetic bundle for T11.131.8c\n"),
        ("answer.answer", answer_bytes),
        ("object.o", &object_bytes),
        ("sealed.transcript.xz", &transcript_xz),
        ("statement.query.txt", statement_bytes),
        ("verdict.txt", verdict_text.as_bytes()),
    ];
    let mut entries = Vec::new();
    for (name, bytes) in &files {
        write_file(&bundle_rel, name, bytes);
        entries.push(file_entry(name, bytes));
    }
    let manifest = Json::object([
        ("schema", Json::Str("tekmerion.evidence-bundle/1".into())),
        ("task", Json::Str(TASK.into())),
        ("created_utc", Json::Str("2026-12-11T00:00:00Z".into())),
        ("files", Json::array(entries)),
        (
            "digests",
            Json::object([
                ("object_sha256", Json::Str(object_sha)),
                (
                    "statement_file_sha256",
                    Json::Str(sha256::hex(statement_bytes)),
                ),
                ("conclusion_sha256", Json::Str(conclusion_sha)),
                ("answer_sha256", Json::Str(answer_sha)),
            ]),
        ),
        (
            "transcript",
            Json::object([
                ("raw_bytes", Json::Int(raw_transcript.len() as i64)),
                ("raw_sha256", Json::Str(sha256::hex(raw_transcript))),
            ]),
        ),
    ]);
    let pretty = format!(
        "{}\n",
        tekmerion::tools::gov_util::encode_pretty_sorted(&manifest, 1, true)
    );
    fs::write(bundle_rel.join("MANIFEST.json"), pretty).unwrap();
    let observations_root = repo.join("research/axis-a/observations");
    let _fixture = build_bound_fixture(
        &repo_root(),
        &repo.join("obs-data"),
        TASK,
        Some(&object_bytes),
        Some(&observations_root),
    );
    assert!(repo.join(OBS_REL).is_file());
    repo
}

fn run_demo(repo: &Path, workspace: &Path) -> (Run, J) {
    let repo_text = repo.to_string_lossy().into_owned();
    let evidence_bin = env!("CARGO_BIN_EXE_evidence_dimensions");
    let run = run_bin_in(
        "dev_e2e_demo",
        &[
            "--workspace".to_string(),
            workspace.to_string_lossy().into_owned(),
        ],
        repo,
        &[
            ("TEKMERION_REPO_ROOT", repo_text.as_str()),
            ("TEKMERION_EVIDENCE_DIMENSIONS_BIN", evidence_bin),
        ],
    );
    let log_path = workspace.join("demo-log.json");
    assert!(
        log_path.is_file(),
        "missing demo log; rc={} stdout={} stderr={}",
        run.code,
        run.stdout,
        run.stderr
    );
    let log = parse_j_file(&log_path);
    (run, log)
}

fn all_steps<'a>(log: &'a J) -> Vec<&'a J> {
    let mut steps: Vec<&J> = Vec::new();
    if let Some(run_steps) = log
        .get("run")
        .and_then(|run| run.get("steps"))
        .and_then(J::as_arr)
    {
        steps.extend(run_steps.iter());
    }
    if let Some(restoration_steps) = log
        .get("restoration")
        .and_then(|restoration| restoration.get("steps"))
        .and_then(J::as_arr)
    {
        steps.extend(restoration_steps.iter());
    }
    steps
}

fn step<'a>(log: &'a J, step_id: &str) -> &'a J {
    all_steps(log)
        .into_iter()
        .find(|row| row.get("id").and_then(J::as_str) == Some(step_id))
        .unwrap_or_else(|| panic!("no step {step_id:?} in the run log"))
}

fn defect<'a>(log: &'a J) -> &'a J {
    j_path(log, &["run", "controlled_defect"])
}

fn fresh_demo(tag: &str) -> (TempDir, PathBuf, J, Run) {
    let tmp = TempDir::new(tag);
    let repo = build_synthetic_repo(&tmp);
    let ws = tmp.path().join("ws");
    let (run, log) = run_demo(&repo, &ws);
    (tmp, ws, log, run)
}

#[test]
fn test_bundle_passes_before_defect() {
    let (_tmp, _ws, log, run) = fresh_demo("e2e-pristine");
    assert_eq!(run.code, 0, "{}", run.combined());
    let check = step(&log, "check-bundle-pristine");
    assert_eq!(check.get("ok").and_then(J::as_bool), Some(true));
    assert_eq!(check.get("exit_code").and_then(J::as_i64), Some(0));
    let output = check.get("output").and_then(J::as_str).unwrap_or("");
    assert!(output.contains("admitted 1"), "{output}");
}

#[test]
fn test_observation_admits_before_defect() {
    let (_tmp, _ws, log, run) = fresh_demo("e2e-admit");
    assert_eq!(run.code, 0, "{}", run.combined());
    let admit = step(&log, "admit-observation-real");
    assert_eq!(admit.get("ok").and_then(J::as_bool), Some(true));
    assert_eq!(admit.get("exit_code").and_then(J::as_i64), Some(0));
    let output = admit.get("output").and_then(J::as_str).unwrap_or("");
    assert!(output.contains("admitted 1"), "{output}");
    assert!(output.contains("K_proof"), "{output}");
}

#[test]
fn test_defect_is_detected_by_bundle_check() {
    let (_tmp, _ws, log, run) = fresh_demo("e2e-defect");
    assert_eq!(run.code, 0, "{}", run.combined());
    let check = step(&log, "check-bundle-modified");
    assert_eq!(check.get("exit_code").and_then(J::as_i64), Some(1));
    let output = check.get("output").and_then(J::as_str).unwrap_or("");
    assert!(
        output.contains("evidence-bundle-file-sha256-mismatch:object.o"),
        "{output}"
    );
    let defect = defect(&log);
    let modified = defect.get("modified_sha256").and_then(J::as_str).unwrap();
    let original = defect.get("original_sha256").and_then(J::as_str).unwrap();
    assert!(output.contains(modified), "{output}");
    assert_ne!(original, modified);
}

#[test]
fn test_modified_copy_is_refused_by_admission() {
    let (_tmp, _ws, log, run) = fresh_demo("e2e-modified-admit");
    assert_eq!(run.code, 0, "{}", run.combined());
    let admit = step(&log, "admit-observation-probe-modified");
    assert_eq!(admit.get("exit_code").and_then(J::as_i64), Some(1));
    let output = admit.get("output").and_then(J::as_str).unwrap_or("");
    assert!(output.contains("artifact:sha256-mismatch"), "{output}");
    let defect = defect(&log);
    let original = defect.get("original_sha256").and_then(J::as_str).unwrap();
    let modified = defect.get("modified_sha256").and_then(J::as_str).unwrap();
    assert!(output.contains(original), "{output}");
    assert!(output.contains(modified), "{output}");
    assert_ne!(original, modified);
}

#[test]
fn test_failure_event_recorded_with_modified_digest() {
    let (_tmp, ws, log, run) = fresh_demo("e2e-failure-event");
    assert_eq!(run.code, 0, "{}", run.combined());
    let event = log.get("failure_event").expect("failure_event");
    let body = event.get("body").expect("event body");
    let outcome = body.get("outcome").expect("outcome");
    let outcome_json = tekmerion::tools::json::Json::object([
        (
            "type",
            tekmerion::tools::json::Json::Str(
                outcome
                    .get("type")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
        ),
        (
            "expected",
            tekmerion::tools::json::Json::Str(
                outcome
                    .get("expected")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
        ),
        (
            "actual",
            tekmerion::tools::json::Json::Str(
                outcome
                    .get("actual")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
        ),
    ]);
    let derived = failure_store::classify(&outcome_json).expect("classify outcome");
    assert_eq!(
        outcome.get("type").and_then(J::as_str),
        Some("representation_mismatch")
    );
    assert_eq!(derived.category, "typed-residual");
    assert!(!derived.logical_invalidity);
    let defect = defect(&log);
    let original = defect.get("original_sha256").and_then(J::as_str).unwrap();
    let modified = defect.get("modified_sha256").and_then(J::as_str).unwrap();
    assert_eq!(outcome.get("expected").and_then(J::as_str), Some(original));
    assert_eq!(outcome.get("actual").and_then(J::as_str), Some(modified));
    let observation = body.get("observation").expect("observation");
    assert_eq!(
        observation
            .get("modified_object_sha256")
            .and_then(J::as_str),
        Some(modified)
    );
    assert_eq!(
        observation.get("byte_offset").and_then(J::as_i64),
        defect.get("offset").and_then(J::as_i64)
    );

    // The id is the content address of the canonical body.
    let body_json = body.to_pvalue().ok().map(|_| ());
    let _ = body_json;
    let canonical_body = json_j_to_native(body);
    let expected_id = sha256::hex(&failure_store::canonical_bytes(&canonical_body));
    let event_id = event.get("id").and_then(J::as_str).unwrap();
    assert_eq!(event_id, expected_id);

    // Provenance binds the demo log, the pristine bytes and the modified bytes.
    let mut roles: BTreeMap<String, &J> = BTreeMap::new();
    for entry in body.get("provenance").and_then(J::as_arr).unwrap() {
        let role = entry.get("role").and_then(J::as_str).unwrap_or("");
        roles.insert(role.to_string(), entry);
    }
    assert!(roles.contains_key("demo-log"));
    assert_eq!(
        roles["artifact-modified"].get("sha256").and_then(J::as_str),
        Some(modified)
    );
    assert_eq!(
        roles["artifact-pristine"].get("sha256").and_then(J::as_str),
        Some(original)
    );

    let record_path = ws.join("failures/events").join(format!("{event_id}.json"));
    assert!(record_path.is_file());
    assert_eq!(sha256_file(&record_path), event_id);
    let store = FailureStore::new(ws.join("failures"), Some(ws.clone()));
    assert_eq!(store.verify(), Vec::<String>::new());
}

fn json_j_to_native(value: &J) -> tekmerion::tools::json::Json {
    match value {
        J::Null => tekmerion::tools::json::Json::Null,
        J::Bool(b) => tekmerion::tools::json::Json::Bool(*b),
        J::Int(n) => tekmerion::tools::json::Json::Int(*n),
        J::UInt(n) => tekmerion::tools::json::Json::UInt(*n),
        J::BigInt(text) => tekmerion::tools::json::Json::Str(text.clone()),
        J::Float(n) => tekmerion::tools::json::Json::Num(*n),
        J::Str(s) => tekmerion::tools::json::Json::Str(s.clone()),
        J::Arr(items) => {
            tekmerion::tools::json::Json::Arr(items.iter().map(json_j_to_native).collect())
        }
        J::Obj(members) => tekmerion::tools::json::Json::Obj(
            members
                .iter()
                .map(|(k, v)| (k.clone(), json_j_to_native(v)))
                .collect(),
        ),
        J::IntKeyObj(members) => tekmerion::tools::json::Json::Obj(
            members
                .iter()
                .map(|(k, v)| (k.to_string(), json_j_to_native(v)))
                .collect(),
        ),
    }
}

#[test]
fn test_restoration_passes_again() {
    let (_tmp, ws, log, run) = fresh_demo("e2e-restoration");
    assert_eq!(run.code, 0, "{}", run.combined());
    let bundle_step = step(&log, "check-bundle-restored");
    let admit_step = step(&log, "admit-observation-probe-restored");
    assert_eq!(bundle_step.get("ok").and_then(J::as_bool), Some(true));
    assert_eq!(admit_step.get("ok").and_then(J::as_bool), Some(true));
    assert!(bundle_step
        .get("output")
        .and_then(J::as_str)
        .unwrap_or("")
        .contains("admitted 1"));
    assert!(admit_step
        .get("output")
        .and_then(J::as_str)
        .unwrap_or("")
        .contains("admitted 1"));
    let restoration = log.get("restoration").expect("restoration");
    assert_eq!(restoration.get("restored").and_then(J::as_bool), Some(true));
    let defect = defect(&log);
    let original = defect.get("original_sha256").and_then(J::as_str).unwrap();
    assert_eq!(
        restoration.get("restored_sha256").and_then(J::as_str),
        Some(original)
    );
    assert_eq!(sha256_file(&ws.join("bundle/object.o")), original);
}

#[test]
fn test_stale_or_forged_digest_is_refused() {
    let tmp = TempDir::new("e2e-forged");
    let repo = build_synthetic_repo(&tmp);
    let observation = repo.join(OBS_REL);
    let pristine = repo.join(BUNDLE_REL).join("object.o");
    let probe = tmp.path().join("forged-probe.json");
    dev_e2e_demo_demo::build_probe_record(&observation, &pristine, &probe).expect("probe clone");
    let forged = "f".repeat(64);
    let size = fs::metadata(&pristine).unwrap().len();
    let mut probe_doc = parse_json_file(&probe);
    if let Some(artifact) = probe_doc.get_mut("artifact").and_then(|v| v.as_obj_mut()) {
        artifact.insert(
            "sha256".to_string(),
            tekmerion::tools::json::Json::Str(forged.clone()),
        );
        artifact.insert(
            "bytes".to_string(),
            tekmerion::tools::json::Json::Int(size as i64),
        );
    }
    fs::write(
        &probe,
        format!("{}\n", tekmerion::tools::json::encode_pretty(&probe_doc, 1)),
    )
    .unwrap();
    let result = run_bin(
        "evidence_dimensions",
        &[
            "--admit-observation".to_string(),
            probe.to_string_lossy().into_owned(),
        ],
    );
    assert_ne!(result.code, 0, "{}", result.combined());
    assert!(
        result.stdout.contains("artifact:sha256-mismatch"),
        "{}",
        result.combined()
    );
    assert!(result.stdout.contains(&forged), "{}", result.combined());
    assert!(
        result.stdout.contains(&sha256_file(&pristine)),
        "{}",
        result.combined()
    );
}

#[test]
fn test_log_is_deterministic_apart_from_temp_path() {
    let tmp = TempDir::new("e2e-deterministic");
    let repo = build_synthetic_repo(&tmp);
    let ws1 = tmp.path().join("run1");
    let ws2 = tmp.path().join("run2");
    let (run1, log1) = run_demo(&repo, &ws1);
    let (run2, log2) = run_demo(&repo, &ws2);
    assert_eq!(run1.code, 0, "{}", run1.combined());
    assert_eq!(run2.code, 0, "{}", run2.combined());
    let mut left = log1.clone();
    let mut right = log2.clone();
    let left_ws = left
        .get("workspace")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    let right_ws = right
        .get("workspace")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    assert_ne!(left_ws, right_ws);
    if let Some(members) = left.as_obj_mut() {
        members.retain(|(key, _)| key != "workspace");
    }
    if let Some(members) = right.as_obj_mut() {
        members.retain(|(key, _)| key != "workspace");
    }
    assert_eq!(left, right);
    assert_eq!(
        j_str(&left, &["failure_event", "id"]),
        j_str(&right, &["failure_event", "id"])
    );
}

#[test]
fn test_main_exits_zero_and_writes_log() {
    let tmp = TempDir::new("e2e-main");
    let repo = build_synthetic_repo(&tmp);
    let ws = tmp.path().join("run3");
    let (run, _log) = run_demo(&repo, &ws);
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(run.stdout.contains("OUTCOME: PASS"), "{}", run.stdout);
    let log_path = ws.join("demo-log.json");
    assert!(log_path.is_file());
    let written = parse_j_file(&log_path);
    assert_eq!(written.get("outcome").and_then(J::as_str), Some("PASS"));
}

#[test]
fn test_optional_kernel_recheck_is_skipped_by_default() {
    let (tmp, ws, log, run) = fresh_demo("e2e-kernel-skipped");
    assert_eq!(run.code, 0, "{}", run.combined());
    let kernel_step = step(&log, "kernel-recheck");
    assert_eq!(kernel_step.get("kind").and_then(J::as_str), Some("skipped"));
    assert_eq!(kernel_step.get("ok").and_then(J::as_bool), Some(true));
    assert!(kernel_step
        .get("observed")
        .and_then(J::as_str)
        .unwrap_or("")
        .contains("skipped"));
    assert!(!ws.join("kernel").exists());
    let _ = tmp;
}
