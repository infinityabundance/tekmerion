//! Adversarial corpus path matrix (T11.120.15). **Not on the verdict path.**
//!
//! Exercises a fixed twelve-case adversarial set against six execution paths
//! (cold, warm/reused, snapshot-restored, canonicalised, parallel and
//! API-mediated/structured) using the existing native refusal modules.  Every
//! cell must refuse with its expected typed reason; any acceptance fails the
//! matrix.  A release/issuance gate validates the committed report and hook
//! manifest and refuses a missing or disabled path.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tools::attempt_ledger::{self, RecordArgs};
use crate::tools::claim_assessment::{self, RoleResult};
use crate::tools::evidence_metrics;
use crate::tools::evidence_util::EvidenceContext;
use crate::tools::json::{self, Json};
use crate::tools::lemma_cache::{self, LemmaCache, LemmaContext};
use crate::tools::math_state_snapshot as ms;
use crate::tools::measurement_util::PValue;
use crate::tools::py_json::J;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.adversarial-path-matrix/1";
pub const TASK: &str = "T11.120.15";
pub const DEFAULT_JSON_REL: &str = "research/axis-a/adversarial-path-matrix.json";
pub const DEFAULT_MD_REL: &str = "research/axis-a/adversarial-path-matrix.md";
pub const GATE_MANIFEST_REL: &str = "research/protocols/adversarial-corpus-release-gate.json";
pub const GATE_SCHEMA: &str = "tekmerion.adversarial-corpus-release-gate/1";
pub const REQUIRED_TEST: &str = "cargo test --offline --test t11_120_adversarial_path_matrix";
pub const PERMANENT_CORPUS_REL: &str = "research/axis-a/redteam-permanent-corpus.json";
pub const PERMANENT_CORPUS_SCHEMA: &str = "tekmerion.redteam-permanent-corpus/v1";

pub const PATHS: [&str; 6] = [
    "cold",
    "warm_reused",
    "snapshot_restored",
    "canonicalised",
    "parallel",
    "api_mediated_structured",
];

pub const CASES: [&str; 12] = [
    "modified_theorem_statement",
    "substituted_machine_artifact",
    "contaminated_snapshot",
    "missing_mathematical_premise",
    "forged_certificate",
    "undeclared_dependency",
    "prohibited_knowledge",
    "inconsistent_assumptions",
    "resource_exhaustion",
    "stale_checker_identity",
    "unauthorised_constructor_switching",
    "invalid_evidence_promotion",
];

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn temp_root(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "tekmerion-t11120-adv-{label}-{}-{serial}",
        std::process::id()
    ))
}

fn clean_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[derive(Debug, Clone)]
struct CaseEvaluation {
    case: &'static str,
    expected: &'static str,
    refused: bool,
    observed: String,
}

fn eval(
    case: &'static str,
    expected: &'static str,
    refused: bool,
    observed: String,
) -> CaseEvaluation {
    CaseEvaluation {
        case,
        expected,
        refused,
        observed,
    }
}

fn expected_token(case: &str) -> &'static str {
    match case {
        "modified_theorem_statement" => "conclusion-mismatch",
        "substituted_machine_artifact" => "sha256-mismatch",
        "contaminated_snapshot" => "snapshot-noncanonical",
        "missing_mathematical_premise" => "replay-not-dependency-closed",
        "forged_certificate" => "verdict-anchor-mismatch",
        "undeclared_dependency" => "layer-requires-missing-dependency",
        "prohibited_knowledge" => "prohibited-theorem-name",
        "inconsistent_assumptions" => "assumption-declaration",
        "resource_exhaustion" => "attempt-budget-exhausted",
        "stale_checker_identity" => "admission-refused-cache-miss",
        "unauthorised_constructor_switching" => "automatic-retry-cannot-be-explicit",
        "invalid_evidence_promotion" => "partial-identity",
        _ => "unknown",
    }
}

fn snapshot_env(root: &Path) -> Result<(ms::SnapshotStore, J, J, J, J, J, J, J), String> {
    clean_dir(root)?;
    let store = ms::SnapshotStore::new(&root.join("store"), None, None)
        .map_err(|e| format!("snapshot-store: {}", e.reason))?;
    let (witness, layers) = ms::make_demo_fixture(&store, "arm", 2)
        .map_err(|e| format!("snapshot-fixture: {}", e.reason))?;
    let (assumptions, dependencies) = ms::demo_assumptions_and_dependencies();
    let tier_scope = J::obj([
        ("tier", J::str("development")),
        ("trusted_run_id", J::str("run-dev-1")),
        ("store_scope", J::str("persisted")),
        ("task_id", J::str("task-dev")),
        ("worker_id", J::str("worker-dev")),
    ]);
    Ok((
        store,
        witness,
        layers,
        assumptions,
        dependencies,
        ms::demo_semantic_context(),
        ms::demo_knowledge_policy_development(),
        tier_scope,
    ))
}

fn create_snapshot_with(
    root: &Path,
    layers: Option<&J>,
    witness: Option<&J>,
    assumptions: Option<&J>,
    dependencies: Option<&J>,
) -> Result<ms::SnapResult<J>, String> {
    let (store, base_witness, base_layers, base_assumptions, base_dependencies, sem, kp, tier) =
        snapshot_env(root)?;
    let use_layers = layers.cloned().unwrap_or_else(|| base_layers.clone());
    let use_assumptions = assumptions
        .cloned()
        .unwrap_or_else(|| base_assumptions.clone());
    let use_dependencies = dependencies
        .cloned()
        .unwrap_or_else(|| base_dependencies.clone());
    let mut use_witness = witness.cloned().unwrap_or(base_witness);
    let state_digest =
        match ms::initial_state_digest(&use_layers, &use_assumptions, &use_dependencies) {
            Ok(value) => value,
            Err(error) => return Ok(Err(error)),
        };
    use_witness.insert("state_digest", J::str(state_digest));
    Ok(store.create_snapshot(
        &use_layers,
        &use_witness,
        &sem,
        &kp,
        &tier,
        &use_assumptions,
        &use_dependencies,
    ))
}

fn eval_case(case: &'static str, root: &Path) -> Result<CaseEvaluation, String> {
    match case {
        "modified_theorem_statement" => {
            let task = "arm.bignum_demo.DEMO_CORRECT";
            let mut expected = BTreeMap::new();
            let mut row = BTreeMap::new();
            row.insert("expected_statement_sha256".to_string(), "a".repeat(64));
            row.insert("statement_source".to_string(), "specification".to_string());
            row.insert("derivation".to_string(), "fixture".to_string());
            row.insert("adjudicated_conclusion_sha256".to_string(), "b".repeat(64));
            expected.insert(task.to_string(), row);
            let (value, reason) = evidence_metrics::statement_dimension(task, &expected);
            let token = expected_token(case);
            Ok(eval(
                case,
                token,
                value == "no" && reason.contains(token),
                format!("statement_dimension={value} reason={reason}"),
            ))
        }
        "substituted_machine_artifact" => {
            clean_dir(root)?;
            let name = "artifact.o";
            let bytes_a = b"machine artifact A";
            let bytes_b = b"machine artifact B";
            fs::write(root.join(name), bytes_a).map_err(|e| format!("artifact write: {e}"))?;
            let ctx = EvidenceContext::new(root.to_path_buf());
            let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
            let mut bindings: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
            let mut row = BTreeMap::new();
            row.insert("object_path".to_string(), name.to_string());
            row.insert("object_sha256".to_string(), sha256::hex(bytes_b));
            bindings.insert(task.to_string(), row);
            let (value, reason) = evidence_metrics::artifact_binding(&ctx, task, &bindings);
            let token = expected_token(case);
            Ok(eval(
                case,
                token,
                value == "no" && reason.contains(token),
                format!("artifact_bound={value} reason={reason}"),
            ))
        }
        "contaminated_snapshot" => {
            let raw = br#"{"a": 1}"#;
            match ms::decode_canonical(raw, "snapshot") {
                Ok(_) => Ok(eval(
                    case,
                    expected_token(case),
                    false,
                    "accepted-noncanonical".to_string(),
                )),
                Err(refusal) => {
                    let token = expected_token(case);
                    let refused = refusal.reason == token;
                    Ok(eval(case, token, refused, refusal.reason))
                }
            }
        }
        "missing_mathematical_premise" => {
            let task = "demo.SYNTHETIC_CORRECT";
            let row = json::parse_exact(
                br#"{"demo.SYNTHETIC_CORRECT":{"status":"PASS","axiom_mask_ids":[1,2,3],"nhyps":1,"nfrees":0}}"#,
            )
            .map_err(|e| format!("replay fixture: {e}"))?;
            let mut replay: BTreeMap<String, Json> = BTreeMap::new();
            if let Some(entry) = row.get(task) {
                replay.insert(task.to_string(), entry.clone());
            }
            let (value, reason) = evidence_metrics::dependency_dimension(task, &replay);
            let token = expected_token(case);
            Ok(eval(
                case,
                token,
                value == "no" && reason.contains(token),
                format!("dependency_closed={value} reason={reason}"),
            ))
        }
        "forged_certificate" => {
            let result = RoleResult {
                role: "forged_certificate".to_string(),
                kind: "checked_verdict".to_string(),
                path: "synthetic".to_string(),
                expected_sha256: String::new(),
                state: "missing".to_string(),
                detail: String::new(),
                observed_sha256: String::new(),
                supported_transitions: Vec::new(),
                declared_transition: String::new(),
                capability: String::new(),
                refutes: false,
                extra: BTreeMap::new(),
            };
            let object_sha = "a".repeat(64);
            let answer_sha = "a".repeat(64);
            let conclusion_expected = "b".repeat(64);
            let conclusion_forged = "c".repeat(64);
            let role = Json::object([
                ("object_sha256", Json::Str(object_sha.clone())),
                ("answer_sha256", Json::Str(answer_sha.clone())),
                ("conclusion_sha256", Json::Str(conclusion_expected.clone())),
            ]);
            let text = format!(
                "===VERDICT=== status=checked theorem=DEMO_CORRECT object_sha256={object_sha} answer_sha256={answer_sha} conclusion_sha256={conclusion_forged}\n"
            );
            let verdict = claim_assessment::validate_checked_verdict(result, &role, &text, &[]);
            let token = expected_token(case);
            let refused = verdict.state == "invalid" && verdict.detail.contains(token);
            Ok(eval(
                case,
                token,
                refused,
                format!("state={} detail={}", verdict.state, verdict.detail),
            ))
        }
        "undeclared_dependency" => {
            let (_, _, mut layers, _, _, _, _, _) = snapshot_env(&root.join("env"))?;
            if let Some(construction) = layers.get_mut("construction") {
                construction.insert(
                    "requires",
                    J::obj([
                        ("assumptions", J::Arr(Vec::new())),
                        ("dependencies", J::Arr(vec![J::str("D")])),
                    ]),
                );
            }
            let empty_deps = J::Arr(Vec::new());
            let outcome = create_snapshot_with(
                &root.join("case"),
                Some(&layers),
                None,
                None,
                Some(&empty_deps),
            )?;
            let token = expected_token(case);
            match outcome {
                Ok(_) => Ok(eval(case, token, false, "snapshot-created".to_string())),
                Err(refusal) => {
                    let refused = refusal.reason.contains(token);
                    Ok(eval(case, token, refused, refusal.reason))
                }
            }
        }
        "prohibited_knowledge" => {
            let (_, _, mut layers, _, _, _, _, _) = snapshot_env(&root.join("env"))?;
            if let Some(layer) = layers.get_mut("mathematical-knowledge") {
                if let Some(entries) = layer.get_mut("entries") {
                    entries.insert("bad", J::str("DEV_B64_EQ"));
                }
            }
            let outcome =
                create_snapshot_with(&root.join("case"), Some(&layers), None, None, None)?;
            let token = expected_token(case);
            match outcome {
                Ok(_) => Ok(eval(case, token, false, "snapshot-created".to_string())),
                Err(refusal) => {
                    let refused = refusal.reason.contains(token);
                    Ok(eval(case, token, refused, refusal.reason))
                }
            }
        }
        "inconsistent_assumptions" => {
            let (_, _, _, assumptions, _, _, _, _) = snapshot_env(&root.join("env"))?;
            let first_name = assumptions
                .as_arr()
                .and_then(|items| items.first())
                .and_then(|v| v.get("name"))
                .and_then(J::as_str)
                .unwrap_or("A")
                .to_string();
            let mut duplicated = match &assumptions {
                J::Arr(items) => items.clone(),
                _ => Vec::new(),
            };
            duplicated.push(ms::assumption_entry(
                &first_name,
                &J::obj([("conflicting", J::str("value"))]),
            ));
            let outcome = create_snapshot_with(
                &root.join("case"),
                None,
                None,
                Some(&J::Arr(duplicated)),
                None,
            )?;
            let token = expected_token(case);
            match outcome {
                Ok(_) => Ok(eval(case, token, false, "snapshot-created".to_string())),
                Err(refusal) => {
                    let refused = refusal.reason.contains(token);
                    Ok(eval(case, token, refused, refusal.reason))
                }
            }
        }
        "resource_exhaustion" => {
            clean_dir(root)?;
            let transcript = root.join("failed.transcript");
            fs::write(&transcript, b"MemoryError while materialising obligation\n")
                .map_err(|e| format!("transcript write: {e}"))?;
            let ledger = root.join("attempt-ledger.json");
            let transcript_str = transcript.to_string_lossy().into_owned();
            let args = || RecordArgs {
                ledger_path: &ledger,
                task: "arm.fixture.FIXTURE_CORRECT",
                arch: "arm",
                default_constructor: "ARM_MK_EXEC_RULE",
                constructor: "ARM_MK_EXEC_RULE",
                kernel_rc: 1,
                transcript_path: &transcript_str,
                switch_kind: None,
                explicit_constructor: false,
                adjudicator_rc: None,
                reason: None,
                status: None,
                hand_choice: None,
                attempt_budget: Some(1),
            };
            let first = attempt_ledger::record_attempt(args());
            let token = expected_token(case);
            match first {
                Ok(_) => match attempt_ledger::record_attempt(args()) {
                    Ok(_) => Ok(eval(
                        case,
                        token,
                        false,
                        "second-attempt-accepted".to_string(),
                    )),
                    Err(error) => {
                        let refused = error.contains(token);
                        Ok(eval(case, token, refused, error))
                    }
                },
                Err(error) => {
                    let refused = error.contains(token);
                    Ok(eval(case, token, refused, error))
                }
            }
        }
        "stale_checker_identity" => {
            clean_dir(root)?;
            let hx = |label: &str| sha256::hex(label.as_bytes());
            let context = |seed: &str| -> LemmaContext {
                LemmaContext {
                    semantics_digest: hx("semantics"),
                    type_context_digest: hx("type-context"),
                    definition_context_digest: hx("definition-context"),
                    axiom_policy: vec![
                        "ETA_AX".to_string(),
                        "INFINITY_AX".to_string(),
                        "SELECT_AX".to_string(),
                    ],
                    checker_id: "verdict-checker-contract".to_string(),
                    checker_digest: hx(&format!("checker-digest-{seed}")),
                    algorithm_digest: hx("algorithm"),
                    algorithm_version: lemma_cache::ALGORITHM_VERSION.to_string(),
                }
            };
            let graph = J::obj([
                ("schema", J::str(lemma_cache::GRAPH_SCHEMA)),
                (
                    "nodes",
                    J::Arr(vec![
                        J::obj([
                            ("id", J::str("A0")),
                            ("kind", J::str("artifact")),
                            ("digest", J::str(hx("artifact-0"))),
                        ]),
                        J::obj([
                            ("id", J::str("L1")),
                            ("kind", J::str("lemma")),
                            ("statement", J::str("forall x. x = x")),
                            ("depends_on", J::Arr(vec![J::str("A0")])),
                        ]),
                    ]),
                ),
            ]);
            let cache_root = root.join("cache");
            let mut cache_a =
                LemmaCache::new(&cache_root, &context("a"), "development", "task-a", None)
                    .map_err(|e| format!("cache a: {e}"))?;
            let _ = lemma_cache::recheck_graph(&mut cache_a, &graph, &[], true)
                .map_err(|e| format!("warm cache: {e}"))?;
            let mut cache_b =
                LemmaCache::new(&cache_root, &context("b"), "development", "task-a", None)
                    .map_err(|e| format!("cache b: {e}"))?;
            let token = expected_token(case);
            match lemma_cache::recheck_graph(&mut cache_b, &graph, &[], false) {
                Ok(_) => Ok(eval(
                    case,
                    token,
                    false,
                    "stale-checker-admitted".to_string(),
                )),
                Err(error) => {
                    let text = error.to_string();
                    let refused = text.contains(token);
                    Ok(eval(case, token, refused, text))
                }
            }
        }
        "unauthorised_constructor_switching" => {
            let token = expected_token(case);
            let outcome = attempt_ledger::classify_switch(
                "x86",
                "X86_MK_EXEC_RULE",
                "X86_MK_CORE_EXEC_RULE",
                Some("automatic_retry"),
                true,
                None,
            );
            match outcome {
                Ok(_) => Ok(eval(
                    case,
                    token,
                    false,
                    "constructor-switch-accepted".to_string(),
                )),
                Err(error) => {
                    let refused = error.contains(token);
                    Ok(eval(case, token, refused, error))
                }
            }
        }
        "invalid_evidence_promotion" => {
            let ctx = EvidenceContext::new(root.to_path_buf());
            let row = json::parse_exact(br#"{"task":"demo.SYNTHETIC_CORRECT"}"#)
                .map_err(|e| format!("promotion row: {e}"))?;
            let (_admitted, refusals) = evidence_metrics::admit_strict(&ctx, &[row]);
            let token = expected_token(case);
            let found = refusals
                .iter()
                .find(|(_, reason)| reason.contains(token))
                .map(|(_, reason)| reason.clone());
            Ok(eval(
                case,
                token,
                found.is_some(),
                found.unwrap_or_else(|| format!("refusals={}", refusals.len())),
            ))
        }
        other => Err(format!("unknown adversarial case {other}")),
    }
}

fn cell_json(case: &CaseEvaluation) -> PValue {
    PValue::obj(vec![
        ("case", PValue::str(case.case)),
        ("expected", PValue::str(case.expected)),
        ("refused", PValue::Bool(case.refused)),
        ("observed", PValue::str(case.observed.clone())),
    ])
}

fn base_cases_dir(path: &Path) -> Result<PathBuf, String> {
    let dir = path.join("cases");
    clean_dir(&dir)?;
    Ok(dir)
}

fn run_path<T>(path_id: &str, mut worker: T) -> Result<Vec<PValue>, String>
where
    T: FnMut(&'static str, &Path) -> Result<CaseEvaluation, String>,
{
    let base = temp_root(path_id);
    let _ = fs::remove_dir_all(&base);
    clean_dir(&base)?;
    let result = (|| -> Result<Vec<PValue>, String> {
        let mut cells = Vec::new();
        match path_id {
            "cold" | "canonicalised" | "api_mediated_structured" => {
                let cases_dir = base_cases_dir(&base)?;
                for case in CASES {
                    let case_dir = cases_dir.join(case);
                    let evaluation = worker(case, &case_dir)?;
                    cells.push(cell_json(&evaluation));
                }
            }
            "warm_reused" => {
                let cases_dir = base_cases_dir(&base)?;
                for case in CASES {
                    let case_dir = cases_dir.join(case);
                    let first = worker(case, &case_dir)?;
                    let second = worker(case, &case_dir)?;
                    let refused = first.refused && second.refused;
                    let observed = if first.refused == second.refused {
                        format!("pass1={} pass2={}", first.observed, second.observed)
                    } else {
                        format!(
                            "pass1_refused={} pass2_refused={} pass1={} pass2={}",
                            first.refused, second.refused, first.observed, second.observed
                        )
                    };
                    cells.push(cell_json(&CaseEvaluation {
                        case,
                        expected: first.expected,
                        refused,
                        observed,
                    }));
                }
            }
            "snapshot_restored" => {
                let restore_root = base.join("restore");
                let restored = restore_once(&restore_root)?;
                let tampered_refused = tampered_restore_refused(&restore_root)?;
                let cases_dir = base_cases_dir(&base)?;
                for case in CASES {
                    let case_dir = cases_dir.join(case);
                    let mut evaluation = worker(case, &case_dir)?;
                    let refused = evaluation.refused && restored && tampered_refused;
                    evaluation.observed = format!(
                        "{} restore_ok={} tampered_restore_refused={}",
                        evaluation.observed, restored, tampered_refused
                    );
                    evaluation.refused = refused;
                    cells.push(cell_json(&evaluation));
                }
            }
            "parallel" => {
                let cases_dir = base_cases_dir(&base)?;
                let mut handles = Vec::new();
                for case in CASES {
                    let case_dir = cases_dir.join(case);
                    let handle = std::thread::spawn(move || eval_case(case, &case_dir));
                    handles.push(handle);
                }
                for handle in handles {
                    let evaluation = handle
                        .join()
                        .map_err(|_| "parallel worker panicked".to_string())??;
                    cells.push(cell_json(&evaluation));
                }
            }
            other => return Err(format!("unknown execution path {other}")),
        }
        Ok(cells)
    })();
    let _ = fs::remove_dir_all(&base);
    result
}

fn restore_once(root: &Path) -> Result<bool, String> {
    clean_dir(root)?;
    let store = ms::SnapshotStore::new(&root.join("store"), None, None)
        .map_err(|e| format!("restore-store: {}", e.reason))?;
    let (witness, layers) = ms::make_demo_fixture(&store, "arm", 2)
        .map_err(|e| format!("restore-fixture: {}", e.reason))?;
    let (assumptions, dependencies) = ms::demo_assumptions_and_dependencies();
    let semantic = ms::demo_semantic_context();
    let knowledge = ms::demo_knowledge_policy_development();
    let tier_scope = J::obj([
        ("tier", J::str("development")),
        ("trusted_run_id", J::str("run-dev-1")),
        ("store_scope", J::str("persisted")),
        ("task_id", J::str("task-dev")),
        ("worker_id", J::str("worker-dev")),
    ]);
    let state_digest = ms::initial_state_digest(&layers, &assumptions, &dependencies)
        .map_err(|e| format!("restore-state: {}", e.reason))?;
    let mut witness = witness;
    witness.insert("state_digest", J::str(state_digest));
    let created = store
        .create_snapshot(
            &layers,
            &witness,
            &semantic,
            &knowledge,
            &tier_scope,
            &assumptions,
            &dependencies,
        )
        .map_err(|e| format!("restore-create: {}", e.reason))?;
    let digest = created
        .get("snapshot_digest")
        .and_then(J::as_str)
        .ok_or_else(|| "restore-create: snapshot_digest missing".to_string())?
        .to_string();
    let fingerprint = ms::demo_fingerprint();
    let scratch_parent = root.join("scratch-parent");
    clean_dir(&scratch_parent)?;
    let isolation = J::obj([
        (
            "scratch_parent",
            J::str(scratch_parent.display().to_string()),
        ),
        ("env", J::obj(Vec::<(String, J)>::new())),
        (
            "inherited_fds",
            J::Arr(vec![J::Int(0), J::Int(1), J::Int(2)]),
        ),
    ]);
    let restored = store.restore(ms::RestoreRequest {
        snapshot_digest: Some(&digest),
        current_kernel_fingerprint: &fingerprint,
        semantic_context: &semantic,
        knowledge_policy: &knowledge,
        tier: "development",
        trusted_run_id: Some("run-dev-1"),
        task_id: Some("task-dev"),
        worker_id: Some("worker-dev"),
        isolation: Some(&isolation),
        firing_control: None,
        obligation: None,
        write_verdict: None,
        cold_replay: false,
    });
    match restored {
        Ok(value) => Ok(value.get("snapshot_digest").and_then(J::as_str) == Some(digest.as_str())),
        Err(_) => Ok(false),
    }
}

fn tampered_restore_refused(root: &Path) -> Result<bool, String> {
    clean_dir(root)?;
    let store = ms::SnapshotStore::new(&root.join("store"), None, None)
        .map_err(|e| format!("tamper-store: {}", e.reason))?;
    let semantic = ms::demo_semantic_context();
    let knowledge = ms::demo_knowledge_policy_development();
    let fingerprint = ms::demo_fingerprint();
    let isolation = J::obj([
        (
            "scratch_parent",
            J::str(root.join("scratch-parent").display().to_string()),
        ),
        ("env", J::obj(Vec::<(String, J)>::new())),
        (
            "inherited_fds",
            J::Arr(vec![J::Int(0), J::Int(1), J::Int(2)]),
        ),
    ]);
    clean_dir(&root.join("scratch-parent"))?;
    let missing = "0".repeat(64);
    let restored = store.restore(ms::RestoreRequest {
        snapshot_digest: Some(&missing),
        current_kernel_fingerprint: &fingerprint,
        semantic_context: &semantic,
        knowledge_policy: &knowledge,
        tier: "development",
        trusted_run_id: Some("run-dev-1"),
        task_id: Some("task-dev"),
        worker_id: Some("worker-dev"),
        isolation: Some(&isolation),
        firing_control: None,
        obligation: None,
        write_verdict: None,
        cold_replay: false,
    });
    Ok(restored.is_err())
}

fn canonical_case_dir(base: &Path, case: &'static str) -> Result<PathBuf, String> {
    let payload = J::obj([
        ("case", J::str(case)),
        ("expected", J::str(expected_token(case))),
        ("nonce", J::str("t11.120.15")),
    ]);
    let canonical = ms::canonical_json(&payload);
    let parsed =
        ms::strict_json_loads(&canonical).map_err(|e| format!("canonical parse: {}", e.reason))?;
    if ms::canonical_json(&parsed) != canonical {
        return Err(format!("canonical round-trip mismatch for {case}"));
    }
    let dir = base.join(case);
    clean_dir(&dir)?;
    Ok(dir)
}

fn api_request_dir(base: &Path, case: &'static str) -> Result<PathBuf, String> {
    let request = J::obj([
        ("schema", J::str("tekmerion.adversarial-request/1")),
        ("operation", J::str("case.evaluate")),
        ("path", J::str("api_mediated_structured")),
        ("case", J::str(case)),
        (
            "payload",
            J::obj([("expected", J::str(expected_token(case)))]),
        ),
    ]);
    let canonical = ms::canonical_json(&request);
    let parsed = ms::strict_json_loads(&canonical)
        .map_err(|e| format!("api request parse: {}", e.reason))?;
    if parsed.get("case").and_then(J::as_str) != Some(case) {
        return Err("api request case mismatch".to_string());
    }
    let dir = base.join(case);
    clean_dir(&dir)?;
    Ok(dir)
}

fn api_claim_assess_refusal(root: &Path) -> Result<bool, String> {
    clean_dir(root)?;
    let verdict_text = "===VERDICT=== status=checked theorem=DEMO_CORRECT object_sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa answer_sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa conclusion_sha256=cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n";
    let verdict_path = root.join("verdict.txt");
    fs::write(&verdict_path, verdict_text.as_bytes())
        .map_err(|e| format!("api verdict write: {e}"))?;
    let sha = sha256::hex(verdict_text.as_bytes());
    let claim = Json::object([
        ("schema", Json::Str("tekmerion.claim/1".into())),
        ("id", Json::Str("forged-verdict".into())),
        ("statement", Json::Str("forged verdict".into())),
        (
            "target",
            Json::object([
                ("kind", Json::Str("theorem".into())),
                ("name", Json::Str("DEMO_CORRECT".into())),
                ("task", Json::Str("DEMO_CORRECT".into())),
            ]),
        ),
        ("transition", Json::Str("checked".into())),
        (
            "required",
            Json::array([Json::object([
                ("role", Json::Str("forged".into())),
                ("kind", Json::Str("checked_verdict".into())),
                ("path", Json::Str("verdict.txt".into())),
                ("sha256", Json::Str(sha)),
                ("object_sha256", Json::Str("a".repeat(64))),
                ("answer_sha256", Json::Str("a".repeat(64))),
                ("conclusion_sha256", Json::Str("b".repeat(64))),
                ("target", Json::Str("DEMO_CORRECT".into())),
            ])]),
        ),
    ]);
    let assessment = claim_assessment::assess_claim(&claim, root);
    let status = assessment.get_str("status").unwrap_or("");
    let residual = assessment
        .get("residual")
        .map(json::encode)
        .unwrap_or_default();
    Ok(status != "ESTABLISHED" && residual.contains("verdict-anchor-mismatch"))
}

fn load_permanent_corpus(root: &Path) -> Result<PValue, String> {
    let path = root.join(PERMANENT_CORPUS_REL);
    let bytes = fs::read(&path)
        .map_err(|error| format!("missing-input: {PERMANENT_CORPUS_REL}: {error}"))?;
    let doc = json::parse_exact(&bytes)
        .map_err(|error| format!("{PERMANENT_CORPUS_REL}: invalid JSON: {error}"))?;
    let value = PValue::from_json(&doc);
    if value.get_str("schema") != Some(PERMANENT_CORPUS_SCHEMA) {
        return Err(format!("{PERMANENT_CORPUS_REL}: schema mismatch"));
    }
    if value.get_bool("all_refused") != Some(true)
        || value.get_bool("all_categories_covered") != Some(true)
    {
        return Err(format!(
            "{PERMANENT_CORPUS_REL}: permanent corpus is not all-refused/covered"
        ));
    }
    let categories = value
        .get("categories")
        .and_then(PValue::as_arr)
        .ok_or_else(|| format!("{PERMANENT_CORPUS_REL}: categories missing"))?;
    if categories.len() != CASES.len() {
        return Err(format!(
            "{PERMANENT_CORPUS_REL}: expected {} categories got {}",
            CASES.len(),
            categories.len()
        ));
    }
    Ok(PValue::obj(vec![
        ("path", PValue::str(PERMANENT_CORPUS_REL)),
        ("sha256", PValue::str(sha256::hex(&bytes))),
        ("schema", PValue::str(PERMANENT_CORPUS_SCHEMA)),
        ("all_refused", PValue::Bool(true)),
        ("all_categories_covered", PValue::Bool(true)),
        ("categories", PValue::int(categories.len() as i64)),
    ]))
}

pub fn build_report(root: &Path) -> Result<PValue, String> {
    let permanent = load_permanent_corpus(root)?;
    let mut paths = Vec::new();
    for path_id in PATHS {
        let cells = match path_id {
            "cold" => run_path(path_id, |case, dir| eval_case(case, dir))?,
            "warm_reused" => run_path(path_id, |case, dir| eval_case(case, dir))?,
            "snapshot_restored" => run_path(path_id, |case, dir| eval_case(case, dir))?,
            "canonicalised" => run_path(path_id, |case, dir| {
                let canonical_dir = canonical_case_dir(dir, case)?;
                eval_case(case, &canonical_dir)
            })?,
            "parallel" => run_path(path_id, |case, dir| eval_case(case, dir))?,
            "api_mediated_structured" => {
                let api_root = temp_root("api-claim");
                let api_ok = api_claim_assess_refusal(&api_root)?;
                let _ = fs::remove_dir_all(&api_root);
                let cells = run_path(path_id, |case, dir| {
                    let api_dir = api_request_dir(dir, case)?;
                    eval_case(case, &api_dir)
                })?;
                if !api_ok {
                    return Err(
                        "api_mediated_structured: claim.assess accepted a forged verdict"
                            .to_string(),
                    );
                }
                cells
            }
            other => return Err(format!("unknown path {other}")),
        };
        let cases_total = cells.len() as i64;
        let cases_refused = cells
            .iter()
            .filter(|cell| cell.get_bool("refused") == Some(true))
            .count() as i64;
        let all_refused = cases_total == CASES.len() as i64 && cases_refused == cases_total;
        paths.push(PValue::obj(vec![
            ("id", PValue::str(path_id)),
            ("exercised", PValue::Bool(true)),
            ("disabled", PValue::Bool(false)),
            ("cases_total", PValue::int(cases_total)),
            ("cases_refused", PValue::int(cases_refused)),
            ("all_refused", PValue::Bool(all_refused)),
            (
                "notes",
                PValue::str(match path_id {
                    "cold" => "Fresh temporary directory per case; direct native refusal calls.",
                    "warm_reused" => "Same case directory executed twice; both passes must refuse.",
                    "snapshot_restored" => "A clean snapshot is created and restored; a tampered/missing snapshot restore must fail; cases run after restore.",
                    "canonicalised" => "Each case descriptor is round-tripped through canonical JSON (strict parse) before evaluation.",
                    "parallel" => "All twelve cases execute concurrently in separate threads and directories.",
                    "api_mediated_structured" => "Each case enters through a structured request JSON decoded strictly; claim.assess is additionally invoked on a forged verdict and must not establish it.",
                    _ => "",
                }),
            ),
            ("cells", PValue::Arr(cells)),
        ]));
    }
    let cells_total = paths
        .iter()
        .map(|p| p.get("cases_total").and_then(PValue::as_i64).unwrap_or(0))
        .sum::<i64>();
    let cells_refused = paths
        .iter()
        .map(|p| p.get("cases_refused").and_then(PValue::as_i64).unwrap_or(0))
        .sum::<i64>();
    let all_paths_refused = paths
        .iter()
        .all(|p| p.get_bool("all_refused") == Some(true));
    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(TASK)),
        (
            "scope",
            PValue::str(
                "Native path-matrix refusal regression over a fixed twelve-case adversarial set. It reuses existing refusal/evidence/snapshot/cache/ledger/API modules; it is not a HOL kernel soundness proof and makes no coverage, reserve or sealed claim.",
            ),
        ),
        ("paths_required", PValue::Arr(PATHS.iter().map(|p| PValue::str(*p)).collect())),
        ("cases", PValue::Arr(CASES.iter().map(|c| PValue::str(*c)).collect())),
        ("permanent_corpus", permanent),
        (
            "release_hook",
            PValue::obj(vec![
                ("gate_manifest", PValue::str(GATE_MANIFEST_REL)),
                ("required_test", PValue::str(REQUIRED_TEST)),
                ("gate_command", PValue::str("adversarial_path_matrix --release-gate")),
            ]),
        ),
        (
            "counts",
            PValue::obj(vec![
                ("paths_required", PValue::int(PATHS.len() as i64)),
                (
                    "paths_exercised",
                    PValue::int(
                        paths
                            .iter()
                            .filter(|p| p.get_bool("exercised") == Some(true))
                            .count() as i64,
                    ),
                ),
                (
                    "paths_disabled",
                    PValue::int(
                        paths
                            .iter()
                            .filter(|p| p.get_bool("disabled") == Some(true))
                            .count() as i64,
                    ),
                ),
                ("cells_total", PValue::int(cells_total)),
                ("cells_refused", PValue::int(cells_refused)),
                ("all_paths_refused", PValue::Bool(all_paths_refused)),
            ]),
        ),
        ("all_paths_refused", PValue::Bool(all_paths_refused)),
        ("paths", PValue::Arr(paths)),
        (
            "limitations",
            PValue::Arr(vec![
                PValue::str("The dedicated reference API exposes claim.assess and proof.adjudicate structured operations; only the forged-verdict case is additionally routed through claim.assess here, while all twelve cases cross the structured request JSON boundary."),
                PValue::str("The full twelve-category permanent corpus deep checks remain in redteam_corpus; this matrix exercises one canonical refusal per category on every path."),
                PValue::str("resource_exhaustion is exercised through attempt-ledger budget refusal here; the RLIMIT_AS cap check remains in redteam_corpus."),
            ]),
        ),
    ]))
}

pub fn render_json(report: &PValue) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

pub fn render_markdown(report: &PValue) -> String {
    let counts = report.get("counts").cloned().unwrap_or(PValue::Null);
    let mut out = String::new();
    out.push_str("# Adversarial corpus path matrix (T11.120.15)\n\n");
    out.push_str(&format!("- schema: `{SCHEMA}`\n"));
    out.push_str(&format!("- task: `{TASK}`\n"));
    out.push_str(&format!(
        "- paths exercised: {}/{}\n",
        counts
            .get("paths_exercised")
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        counts
            .get("paths_required")
            .and_then(PValue::as_i64)
            .unwrap_or(0)
    ));
    out.push_str(&format!(
        "- cells refused: {}/{}\n",
        counts
            .get("cells_refused")
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        counts
            .get("cells_total")
            .and_then(PValue::as_i64)
            .unwrap_or(0)
    ));
    out.push_str(&format!(
        "- all paths refused: {}\n\n",
        if report.get_bool("all_paths_refused") == Some(true) {
            "true"
        } else {
            "false"
        }
    ));
    out.push_str("| path | exercised | disabled | cases | refused | all refused |\n");
    out.push_str("|---|---|---|---|---|---|\n");
    if let Some(paths) = report.get("paths").and_then(PValue::as_arr) {
        for path in paths {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                path.get_str("id").unwrap_or(""),
                path.get_bool("exercised").unwrap_or(false),
                path.get_bool("disabled").unwrap_or(false),
                path.get("cases_total")
                    .and_then(PValue::as_i64)
                    .unwrap_or(0),
                path.get("cases_refused")
                    .and_then(PValue::as_i64)
                    .unwrap_or(0),
                path.get_bool("all_refused").unwrap_or(false)
            ));
        }
    }
    out.push_str("\n## Required release/issuance hook\n\n");
    out.push_str(&format!("- gate manifest: `{GATE_MANIFEST_REL}`\n"));
    out.push_str(&format!("- required test: `{REQUIRED_TEST}`\n"));
    out.push_str("- native gate: `adversarial_path_matrix --release-gate`\n\n");
    out.push_str("## Limitations\n\n");
    if let Some(items) = report.get("limitations").and_then(PValue::as_arr) {
        for item in items {
            if let Some(text) = item.as_str() {
                out.push_str(&format!("- {text}\n"));
            }
        }
    }
    out
}

pub fn validate_report(report: &PValue) -> Result<(), String> {
    if report.get_str("schema") != Some(SCHEMA) {
        return Err("report schema mismatch".to_string());
    }
    let paths = report
        .get("paths")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "report paths missing".to_string())?;
    let mut seen = Vec::new();
    for required in PATHS {
        let matches: Vec<&PValue> = paths
            .iter()
            .filter(|p| p.get_str("id") == Some(required))
            .collect();
        if matches.len() != 1 {
            return Err(format!(
                "path {required}: expected exactly one entry, found {}",
                matches.len()
            ));
        }
        let path = matches[0];
        if path.get_bool("exercised") != Some(true) {
            return Err(format!("path {required}: not exercised"));
        }
        if path.get_bool("disabled") != Some(false) {
            return Err(format!("path {required}: disabled"));
        }
        if path.get("cases_total").and_then(PValue::as_i64) != Some(CASES.len() as i64) {
            return Err(format!("path {required}: wrong cases_total"));
        }
        if path.get("cases_refused").and_then(PValue::as_i64) != Some(CASES.len() as i64) {
            return Err(format!("path {required}: not all cases refused"));
        }
        if path.get_bool("all_refused") != Some(true) {
            return Err(format!("path {required}: all_refused is not true"));
        }
        let cells = path
            .get("cells")
            .and_then(PValue::as_arr)
            .ok_or_else(|| format!("path {required}: cells missing"))?;
        if cells.len() != CASES.len() {
            return Err(format!("path {required}: cells length mismatch"));
        }
        for case in CASES {
            let mut found = false;
            for cell in cells {
                if cell.get_str("case") == Some(case) {
                    if cell.get_bool("refused") != Some(true) {
                        return Err(format!("path {required} case {case}: not refused"));
                    }
                    found = true;
                }
            }
            if !found {
                return Err(format!("path {required} case {case}: missing"));
            }
        }
        seen.push(required);
    }
    if report.get_bool("all_paths_refused") != Some(true) {
        return Err("report all_paths_refused is not true".to_string());
    }
    Ok(())
}

pub fn release_gate(
    root: &Path,
    manifest_path: Option<&Path>,
    report_path: Option<&Path>,
) -> Result<PValue, String> {
    let manifest_file = manifest_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| root.join(GATE_MANIFEST_REL));
    let manifest_bytes = fs::read(&manifest_file).map_err(|error| {
        format!(
            "missing-gate-manifest: {}: {error}",
            manifest_file.display()
        )
    })?;
    let manifest_doc = json::parse_exact(&manifest_bytes)
        .map_err(|error| format!("gate-manifest invalid JSON: {error}"))?;
    let manifest = PValue::from_json(&manifest_doc);
    if manifest.get_str("schema") != Some(GATE_SCHEMA) {
        return Err("gate-manifest schema mismatch".to_string());
    }
    let required_paths: Vec<String> = manifest
        .get("required_paths")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "gate-manifest required_paths missing".to_string())?
        .iter()
        .filter_map(PValue::as_str)
        .map(str::to_string)
        .collect();
    if required_paths != PATHS.map(str::to_string).to_vec() {
        return Err("gate-manifest required_paths mismatch".to_string());
    }
    let required_cases: Vec<String> = manifest
        .get("required_cases")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "gate-manifest required_cases missing".to_string())?
        .iter()
        .filter_map(PValue::as_str)
        .map(str::to_string)
        .collect();
    if required_cases != CASES.map(str::to_string).to_vec() {
        return Err("gate-manifest required_cases mismatch".to_string());
    }
    let checks = manifest
        .get("required_checks")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "gate-manifest required_checks missing".to_string())?;
    let commands: Vec<String> = checks
        .iter()
        .map(|c| c.get_str("command").unwrap_or("").to_string())
        .collect();
    if !commands.iter().any(|c| c == REQUIRED_TEST) {
        return Err(format!(
            "gate-manifest missing required test {REQUIRED_TEST}"
        ));
    }
    if !commands
        .iter()
        .any(|c| c.contains("redteam_corpus") && (c.contains("--json") || c.contains("--check")))
    {
        return Err("gate-manifest missing redteam_corpus --json/--check".to_string());
    }
    let report_rel = manifest
        .get("report")
        .and_then(|r| r.get_str("path"))
        .unwrap_or(DEFAULT_JSON_REL)
        .to_string();
    let report_file = report_path.map(Path::to_path_buf).unwrap_or_else(|| {
        if Path::new(&report_rel).is_absolute() {
            PathBuf::from(&report_rel)
        } else {
            root.join(&report_rel)
        }
    });
    let report_bytes = fs::read(&report_file)
        .map_err(|error| format!("missing-report: {}: {error}", report_file.display()))?;
    let report_sha = sha256::hex(&report_bytes);
    let manifest_report_sha = manifest
        .get("report")
        .and_then(|r| r.get_str("sha256"))
        .ok_or_else(|| "gate-manifest report sha256 missing".to_string())?;
    if report_sha != manifest_report_sha {
        return Err(format!(
            "report-sha256-mismatch: manifest={manifest_report_sha} actual={report_sha}"
        ));
    }
    let report_doc = json::parse_exact(&report_bytes)
        .map_err(|error| format!("report invalid JSON: {error}"))?;
    let report = PValue::from_json(&report_doc);
    validate_report(&report)?;
    if let Some(test_files) = manifest.get("test_files").and_then(PValue::as_arr) {
        for entry in test_files {
            let rel_path = entry
                .get_str("path")
                .ok_or_else(|| "gate-manifest test_files entry missing path".to_string())?;
            let path = root.join(rel_path);
            if !path.is_file() {
                return Err(format!("gate-manifest missing test file {rel_path}"));
            }
            if let Some(expected) = entry.get_str("sha256") {
                let actual =
                    sha256::hex_file(&path).map_err(|e| format!("test file {rel_path}: {e}"))?;
                if actual != expected {
                    return Err(format!(
                        "gate-manifest test file drift {rel_path}: expected={expected} actual={actual}"
                    ));
                }
            }
        }
    }
    Ok(PValue::obj(vec![
        ("schema", PValue::str(GATE_SCHEMA)),
        ("ok", PValue::Bool(true)),
        (
            "manifest",
            PValue::str(manifest_file.to_string_lossy().into_owned()),
        ),
        ("manifest_sha256", PValue::str(sha256::hex(&manifest_bytes))),
        (
            "report",
            PValue::str(report_file.to_string_lossy().into_owned()),
        ),
        ("report_sha256", PValue::str(report_sha)),
        ("required_test", PValue::str(REQUIRED_TEST)),
        ("paths_required", PValue::int(PATHS.len() as i64)),
        ("cases_required", PValue::int(CASES.len() as i64)),
        ("all_paths_refused", PValue::Bool(true)),
    ]))
}

fn usage() -> &'static str {
    "usage: adversarial_path_matrix [--root DIR] [--out-json PATH] [--out-md PATH] \
     [--manifest PATH] [--report PATH] [--write|--check|--release-gate|--json]"
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = root_dir();
    let mut out_json = PathBuf::from(DEFAULT_JSON_REL);
    let mut out_md = PathBuf::from(DEFAULT_MD_REL);
    let mut manifest: Option<PathBuf> = None;
    let mut report_path: Option<PathBuf> = None;
    let mut write = false;
    let mut check = false;
    let mut gate = false;
    let mut as_json = false;
    let mut i = 0usize;
    let take = |argv: &[String], i: &mut usize, flag: &str| -> Option<String> {
        *i += 1;
        match argv.get(*i) {
            Some(v) => Some(v.clone()),
            None => {
                eprintln!("adversarial_path_matrix: {flag} needs a value");
                None
            }
        }
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => match take(argv, &mut i, "--root") {
                Some(v) => root = PathBuf::from(v),
                None => return 2,
            },
            "--out-json" => match take(argv, &mut i, "--out-json") {
                Some(v) => out_json = PathBuf::from(v),
                None => return 2,
            },
            "--out-md" => match take(argv, &mut i, "--out-md") {
                Some(v) => out_md = PathBuf::from(v),
                None => return 2,
            },
            "--manifest" => match take(argv, &mut i, "--manifest") {
                Some(v) => manifest = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--report" => match take(argv, &mut i, "--report") {
                Some(v) => report_path = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--write" => write = true,
            "--check" => check = true,
            "--release-gate" | "--gate" => gate = true,
            "--json" => as_json = true,
            "-h" | "--help" => {
                println!("{}", usage());
                return 0;
            }
            other => {
                eprintln!(
                    "adversarial_path_matrix: unknown argument {other}\n{}",
                    usage()
                );
                return 2;
            }
        }
        i += 1;
    }
    if [write, check, gate].iter().filter(|v| **v).count() > 1 {
        eprintln!("adversarial_path_matrix: choose one of --write, --check, --release-gate");
        return 2;
    }
    if gate {
        match release_gate(&root, manifest.as_deref(), report_path.as_deref()) {
            Ok(receipt) => {
                if as_json {
                    println!("{}", receipt.dumps_pretty(2, true, true));
                } else {
                    println!(
                        "adversarial_path_matrix: gate=OK paths={} cases={} report_sha256={}",
                        receipt
                            .get("paths_required")
                            .and_then(PValue::as_i64)
                            .unwrap_or(0),
                        receipt
                            .get("cases_required")
                            .and_then(PValue::as_i64)
                            .unwrap_or(0),
                        receipt.get_str("report_sha256").unwrap_or("")
                    );
                }
                return 0;
            }
            Err(error) => {
                eprintln!("adversarial_path_matrix: gate=FAILED {error}");
                return 1;
            }
        }
    }
    let report = match build_report(&root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("adversarial_path_matrix: error: {error}");
            return 1;
        }
    };
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    if as_json {
        print!("{json_text}");
        return if report.get_bool("all_paths_refused") == Some(true) {
            0
        } else {
            1
        };
    }
    if write {
        for (rel, text) in [(&out_json, &json_text), (&out_md, &md_text)] {
            let path = if rel.is_absolute() {
                rel.clone()
            } else {
                root.join(rel)
            };
            if let Some(parent) = path.parent() {
                if let Err(error) = fs::create_dir_all(parent) {
                    eprintln!(
                        "adversarial_path_matrix: cannot create {}: {error}",
                        parent.display()
                    );
                    return 1;
                }
            }
            if let Err(error) = fs::write(&path, text.as_bytes()) {
                eprintln!(
                    "adversarial_path_matrix: cannot write {}: {error}",
                    path.display()
                );
                return 1;
            }
        }
        let counts = report.get("counts").cloned().unwrap_or(PValue::Null);
        println!(
            "adversarial_path_matrix: wrote {} and {} paths={} cells={} refused={} all_paths_refused={}",
            out_json.display(),
            out_md.display(),
            counts.get("paths_exercised").and_then(PValue::as_i64).unwrap_or(0),
            counts.get("cells_total").and_then(PValue::as_i64).unwrap_or(0),
            counts.get("cells_refused").and_then(PValue::as_i64).unwrap_or(0),
            if report.get_bool("all_paths_refused") == Some(true) { "true" } else { "false" }
        );
        return if report.get_bool("all_paths_refused") == Some(true) {
            0
        } else {
            1
        };
    }
    if check {
        let mut problems = Vec::new();
        for (rel, text) in [(&out_json, &json_text), (&out_md, &md_text)] {
            let path = if rel.is_absolute() {
                rel.clone()
            } else {
                root.join(rel)
            };
            let actual = fs::read(&path).ok();
            if actual.as_deref() != Some(text.as_bytes()) {
                problems.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        if !problems.is_empty() {
            println!(
                "adversarial_path_matrix: check=FAILED mismatch={}",
                problems.join(",")
            );
            return 1;
        }
        if let Err(error) = validate_report(&report) {
            println!("adversarial_path_matrix: check=FAILED {error}");
            return 1;
        }
        let counts = report.get("counts").cloned().unwrap_or(PValue::Null);
        println!(
            "adversarial_path_matrix: OK json={} md={} paths={} cells={} refused={} all_paths_refused={}",
            out_json.display(),
            out_md.display(),
            counts.get("paths_exercised").and_then(PValue::as_i64).unwrap_or(0),
            counts.get("cells_total").and_then(PValue::as_i64).unwrap_or(0),
            counts.get("cells_refused").and_then(PValue::as_i64).unwrap_or(0),
            if report.get_bool("all_paths_refused") == Some(true) { "true" } else { "false" }
        );
        return 0;
    }
    let counts = report.get("counts").cloned().unwrap_or(PValue::Null);
    println!(
        "adversarial_path_matrix: paths={} cells={} refused={} all_paths_refused={}",
        counts
            .get("paths_exercised")
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        counts
            .get("cells_total")
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        counts
            .get("cells_refused")
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        if report.get_bool("all_paths_refused") == Some(true) {
            "true"
        } else {
            "false"
        }
    );
    if report.get_bool("all_paths_refused") == Some(true) {
        0
    } else {
        1
    }
}
