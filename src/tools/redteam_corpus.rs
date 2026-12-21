//! Native port of `tools/redteam_corpus.py` (T11.131.6g).
//!
//! Permanent adversarial corpus across the twelve reviewer categories.
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::answer_self_containment;
use crate::tools::attempt_ledger::{self, FinalizeArgs, RecordArgs};
use crate::tools::claim_assessment::{self, RoleResult};
use crate::tools::current_evidence;
use crate::tools::evidence_adjudication;
use crate::tools::evidence_metrics;
use crate::tools::evidence_util::{self as eu, EvidenceContext};
use crate::tools::gov_util;
use crate::tools::json;
use crate::tools::lemma_cache::{self, LemmaCache, LemmaContext};
use crate::tools::math_state_snapshot as ms;
use crate::tools::measurement_util::PValue;
use crate::tools::py_json::{self, J};
use crate::tools::redteam_common::{
    chmod_executable, synthetic_elf, tool_path, write_bytes, write_csv, write_json_file,
    write_text, xz_compress, CliOptions, Suite,
};
use crate::tools::sealed_capture_binding;
use crate::tools::sealed_clean_capture as scc;
use crate::tools::sealed_clean_image;
use crate::tools::sealed_preflight;
use crate::tools::sha256;

pub const REPORT_JSON_REL: &str = "research/axis-a/redteam-permanent-corpus.json";
pub const REPORT_MD_REL: &str = "research/axis-a/redteam-permanent-corpus.md";
pub const SCHEMA: &str = "tekmerion.redteam-permanent-corpus/v1";
pub const TASK: &str = "T11.119.12";
pub const CATEGORY_ORDER: [&str; 12] = [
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
pub const CATEGORY_LABELS: [(&str, &str); 12] = [
    ("modified_theorem_statement", "Modified theorem statement"),
    (
        "substituted_machine_artifact",
        "Substituted machine artifact",
    ),
    ("contaminated_snapshot", "Contaminated snapshot"),
    (
        "missing_mathematical_premise",
        "Missing mathematical premise",
    ),
    ("forged_certificate", "Forged certificate"),
    ("undeclared_dependency", "Undeclared dependency"),
    ("prohibited_knowledge", "Prohibited knowledge"),
    ("inconsistent_assumptions", "Inconsistent assumptions"),
    (
        "resource_exhaustion",
        "Resource exhaustion returns execution failure (never a proof verdict)",
    ),
    (
        "stale_checker_identity",
        "Stale checker identity requiring revalidation",
    ),
    (
        "unauthorised_constructor_switching",
        "Unauthorised constructor switching rejected/classified per policy",
    ),
    (
        "invalid_evidence_promotion",
        "Invalid evidence promotion prevented from authoritative issuance",
    ),
];
pub const SCOPE_STATEMENT: &str = "These are permanent tooling/refusal regression tests over temporary fixtures. They are not HOL kernel soundness proofs, not an admission decision, and they make no coverage, reserve, sealed, OTS, or frozen-engine claim. The resource-exhaustion case runs the existing tools/cap.sh RLIMIT_AS wrapper on a toy Python allocation; cap.sh transiently uses its git-ignored .bench/.heavy.lock (released on exit) and writes no tracked file.";

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn j_to_json(value: &J) -> Result<json::Json, String> {
    json::parse_exact(value.dumps_canonical(true).as_bytes())
}

struct CaptureFixture {
    root: PathBuf,
    image: PathBuf,
    task: String,
    arch: String,
    statement: PathBuf,
    answer: PathBuf,
    object: PathBuf,
    expected_statements: PathBuf,
    artifact_bindings: PathBuf,
    sealed_manifest: PathBuf,
    adjudicator: PathBuf,
}

impl CaptureFixture {
    fn argv(&self, extra: &[String]) -> Result<Vec<String>, String> {
        let capture = tool_path("sealed_clean_capture")?;
        let mut argv = vec![
            capture.to_string_lossy().to_string(),
            "--task".to_string(),
            self.task.clone(),
            "--arch".to_string(),
            self.arch.clone(),
            "--statement".to_string(),
            self.statement.to_string_lossy().to_string(),
            "--answer".to_string(),
            self.answer.to_string_lossy().to_string(),
            "--object".to_string(),
            self.object.to_string_lossy().to_string(),
            "--image-dir".to_string(),
            self.image.to_string_lossy().to_string(),
            "--workdir".to_string(),
            self.root.join("workdir").to_string_lossy().to_string(),
            "--expected-statements".to_string(),
            self.expected_statements.to_string_lossy().to_string(),
            "--artifact-bindings".to_string(),
            self.artifact_bindings.to_string_lossy().to_string(),
            "--sealed-manifest".to_string(),
            self.sealed_manifest.to_string_lossy().to_string(),
            "--adjudicator".to_string(),
            self.adjudicator.to_string_lossy().to_string(),
            "--server-socket".to_string(),
            self.root.join("server.sock").to_string_lossy().to_string(),
        ];
        argv.extend_from_slice(extra);
        Ok(argv)
    }
}

struct SnapshotFixture {
    root: PathBuf,
    store: ms::SnapshotStore,
    witness: J,
    layers: J,
    assumptions: J,
    dependencies: J,
    semantic_context: J,
    knowledge_policy: J,
    tier_scope: J,
}

fn snapshot_env(tmp: &Path, name: &str) -> Result<SnapshotFixture, String> {
    let root = tmp.join(name);
    fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
    let store =
        ms::SnapshotStore::new(&root.join("store"), None, None).map_err(|e| format!("{e:?}"))?;
    let (witness, layers) =
        ms::make_demo_fixture(&store, "arm", 2).map_err(|e| format!("{e:?}"))?;
    let (assumptions, dependencies) = ms::demo_assumptions_and_dependencies();
    let tier_scope = J::obj([
        ("tier", J::str("development")),
        ("trusted_run_id", J::str("run-dev-1")),
        ("store_scope", J::str("persisted")),
        ("task_id", J::str("task-dev")),
        ("worker_id", J::str("worker-dev")),
    ]);
    Ok(SnapshotFixture {
        root,
        store,
        witness,
        layers,
        assumptions,
        dependencies,
        semantic_context: ms::demo_semantic_context(),
        knowledge_policy: ms::demo_knowledge_policy_development(),
        tier_scope,
    })
}

impl SnapshotFixture {
    fn create(
        &self,
        layers: Option<&J>,
        assumptions: Option<&J>,
        dependencies: Option<&J>,
        witness: Option<&J>,
    ) -> Result<J, (String, String)> {
        let use_layers = layers.cloned().unwrap_or_else(|| self.layers.clone());
        let use_assumptions = assumptions
            .cloned()
            .unwrap_or_else(|| self.assumptions.clone());
        let use_dependencies = dependencies
            .cloned()
            .unwrap_or_else(|| self.dependencies.clone());
        let mut use_witness = witness.cloned().unwrap_or_else(|| self.witness.clone());
        let state_digest =
            ms::initial_state_digest(&use_layers, &use_assumptions, &use_dependencies)
                .map_err(snapshot_error)?;
        use_witness.insert("state_digest", J::str(state_digest));
        self.store
            .create_snapshot(
                &use_layers,
                &use_witness,
                &self.semantic_context,
                &self.knowledge_policy,
                &self.tier_scope,
                &use_assumptions,
                &use_dependencies,
            )
            .map_err(snapshot_error)
    }
}

fn capture_fixture(
    tmp: &Path,
    name: &str,
    task: &str,
    arch: &str,
    object_bytes: Option<&[u8]>,
    expected_object: Option<&str>,
    object_path: Option<&Path>,
    statement_path: Option<&Path>,
    answer_path: Option<&Path>,
) -> Result<CaptureFixture, String> {
    let root = tmp.join(name);
    fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
    let image = root.join("image");
    fs::create_dir_all(&image).map_err(|e| format!("{e}"))?;
    write_text(
        &image.join("manifest.json"),
        &J::obj([
            ("arch", J::str(arch)),
            ("freeze_digest", J::str("0".repeat(64))),
            ("image_files", J::Arr(Vec::new())),
        ])
        .dumps_default(false),
    )?;
    let statement = write_text(&root.join("statement.txt"), "`!x. x = x`\n")?;
    let answer = write_text(&root.join("answer.txt"), "(fun g -> g)\n")?;
    let adjudicator = write_text(&root.join("adjudicator"), "#!/bin/sh\nexit 1\n")?;
    chmod_executable(&adjudicator)?;
    let sealed = write_text(&root.join("sealed-manifest.json"), "{\"tasks\": []}")?;
    let machine = if arch == "arm" { 183 } else { 62 };
    let owned;
    let obj_bytes: &[u8] = match object_bytes {
        Some(data) => data,
        None => {
            owned = synthetic_elf(machine, &[]);
            &owned
        }
    };
    let object_file = root.join("object.o");
    let object_arg = match object_path {
        Some(path) => path.to_path_buf(),
        None => {
            write_bytes(&object_file, obj_bytes)?;
            object_file.clone()
        }
    };
    let object_digest = expected_object
        .map(|s| s.to_string())
        .unwrap_or_else(|| sha256_bytes(obj_bytes));
    let statement_arg = statement_path.unwrap_or(&statement).to_path_buf();
    let answer_arg = answer_path.unwrap_or(&answer).to_path_buf();
    let exp_csv = write_text(
        &root.join("expected-statements.csv"),
        &format!(
            "task,expected_statement_sha256\n{task},{}\n",
            sha256_bytes("`!x. x = x`\n".as_bytes())
        ),
    )?;
    let art_csv = write_text(
        &root.join("artifact-bindings.csv"),
        &format!(
            "task,object_path,object_sha256\n{task},{},{}\n",
            object_arg.display(),
            object_digest
        ),
    )?;
    Ok(CaptureFixture {
        root: root.clone(),
        image,
        task: task.to_string(),
        arch: arch.to_string(),
        statement: statement_arg,
        answer: answer_arg,
        object: object_arg,
        expected_statements: exp_csv,
        artifact_bindings: art_csv,
        sealed_manifest: sealed,
        adjudicator,
    })
}

fn good_event_text() -> String {
    let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    let cert = "c".repeat(64);
    let statement = "d".repeat(64);
    let artifact = "b".repeat(64);
    let statement_file = "e".repeat(64);
    let adjudicator = "f".repeat(64);
    format!(
        "===SEALED MANIFEST===\ntask={task}\nkernel=/tmp/hol\nadjudicator=/tmp/adjudicate sha256={adjudicator}\nanswer=/tmp/answer.fed sha256={cert}\nanswer_fed=/tmp/fed/answer.fed sha256={cert}\nstatement=/tmp/statement.txt sha256={statement_file}\nobject=/tmp/object.o sha256={artifact}\nexpected_statement_sha256={statement}\nexpected_object_sha256={artifact}\n===END MANIFEST===\nCheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256={statement} answer_sha256={cert} object_sha256={artifact} hyp=0 frees=0 mask=[1, 2, 3] source={task}\nsealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
    )
}

fn expect_entry_problems(suite: &mut Suite, name: &str, text: &str, token: &str, category: &str) {
    let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    let (_entry, problems) = evidence_adjudication::adjudication_event_entry(
        &format!("{name}.log.gz"),
        text,
        task,
        &"c".repeat(64),
        &"d".repeat(64),
        &"b".repeat(64),
        &"e".repeat(64),
        &"f".repeat(64),
    );
    let outcome = if problems.is_empty() {
        "ACCEPTED".to_string()
    } else {
        format!("problems={}", problems.join(";"))
    };
    suite.function_check(
        name,
        category,
        "tools/evidence_dimensions.py:adjudication_event_entry",
        text.lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(120)
            .collect::<String>()
            .as_str(),
        "adjudication binding problem",
        "native:evidence_adjudication::adjudication_event_entry(...)",
        &outcome,
        token,
        Some(!problems.is_empty() && outcome.contains(token)),
    );
}

fn snapshot_error(e: ms::SnapshotRefusal) -> (String, String) {
    let message = if e.detail.is_empty() {
        e.reason
    } else {
        format!("{}: {}", e.reason, e.detail)
    };
    ("SnapshotRefusal".to_string(), message)
}

fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn py_str(value: &PValue) -> String {
    match value {
        PValue::Str(text) => text.clone(),
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        other => other.dumps_compact(false, false),
    }
}

fn run_attacks(tmp: &Path) -> Result<Vec<J>, String> {
    let mut suite = Suite::new(
        tmp,
        Box::new(crate::tools::redteam_common::normalize_dynamic),
    );
    let repo = suite.repo.clone();

    // 1. modified theorem statement
    {
        let task = "arm.bignum_demo.DEMO_CORRECT";
        let root = tmp.join("mt-binding");
        fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
        let original = "`!x. x = x`\n";
        let modified = "`!x. T`\n";
        let manifest = write_text(
            &root.join("manifest.json"),
            &J::obj([(
                "tasks",
                J::Arr(vec![J::obj([
                    ("task", J::str(task)),
                    ("object_sha256", J::str("a".repeat(64))),
                    (
                        "statement_sha256",
                        J::str(sha256_bytes(original.as_bytes())),
                    ),
                    ("object_path", J::str("object.o")),
                ])]),
            )])
            .dumps_default(false),
        )?;
        let query = write_text(&root.join("modified-statement.txt"), modified)?;
        let binding = tool_path("sealed_capture_binding")?;
        suite.cli(
            "mt-binding-modified-query",
            "modified_theorem_statement",
            "tools/sealed_capture_binding.sh lookup",
            "supply a weakened theorem statement whose digest differs from the frozen manifest query digest",
            "sealed_capture_binding lookup refuses rc 4: query does not match the sealed query",
            &[
                binding.to_string_lossy().to_string(),
                "lookup".to_string(),
                "--task".to_string(),
                task.to_string(),
                "--manifest".to_string(),
                manifest.to_string_lossy().to_string(),
                "--query".to_string(),
                query.to_string_lossy().to_string(),
            ],
            "does not match the sealed query",
            CliOptions::default(),
        );
        let mut expected = BTreeMap::new();
        let mut row = BTreeMap::new();
        row.insert("expected_statement_sha256".to_string(), "a".repeat(64));
        row.insert("statement_source".to_string(), "specification".to_string());
        row.insert("derivation".to_string(), "fixture".to_string());
        row.insert("adjudicated_conclusion_sha256".to_string(), "b".repeat(64));
        expected.insert(task.to_string(), row);
        let (value, reason) = evidence_metrics::statement_dimension(task, &expected);
        let outcome = format!("statement_dimension={value} reason={reason}");
        suite.function_check(
            "mt-statement-dimension-adjudicated-mismatch",
            "modified_theorem_statement",
            "tools/evidence_dimensions.py:statement_dimension",
            "adjudicated conclusion digest differs from the specification-derived expected statement digest",
            "statement_bound is no with conclusion-mismatch",
            "native:evidence_metrics::statement_dimension(task, expected)",
            &outcome,
            "conclusion-mismatch",
            Some(value == "no" && reason.contains("conclusion-mismatch")),
        );
    }

    // 2. substituted machine artifact
    {
        let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
        let bound = synthetic_elf(183, b"BOUND-MACHINE-ARTIFACT");
        let bound_sha = sha256_bytes(&bound);
        let supplied = synthetic_elf(183, b"SUBSTITUTED-MACHINE-ARTIFACT");
        let fx = capture_fixture(
            tmp,
            "sm-capture",
            task,
            "arm",
            Some(&supplied),
            Some(&bound_sha),
            None,
            None,
            None,
        )?;
        let argv = fx.argv(&[])?;
        suite.cli(
            "sm-capture-substituted-object",
            "substituted_machine_artifact",
            "tools/sealed_clean_capture.py",
            "supply a different valid ELF machine artifact whose sha256 differs from the artifact binding",
            "sealed_clean_capture refuses object-digest-mismatch before build/kernel",
            &argv,
            "object-digest-mismatch",
            CliOptions::default(),
        );
        let _ = bound;
        let root = tmp.join("sm-binding");
        fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
        let object_file = write_bytes(&root.join("object.o"), b"machine artifact A")?;
        let mut bindings: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut row = BTreeMap::new();
        row.insert(
            "object_path".to_string(),
            object_file.to_string_lossy().to_string(),
        );
        row.insert(
            "object_sha256".to_string(),
            sha256_bytes(b"machine artifact B"),
        );
        bindings.insert(task.to_string(), row);
        let ctx = EvidenceContext::new(repo.clone());
        let (value, reason) = evidence_metrics::artifact_binding(&ctx, task, &bindings);
        let outcome = format!("artifact_bound={value} reason={reason}");
        suite.function_check(
            "sm-artifact-binding-sha256-mismatch",
            "substituted_machine_artifact",
            "tools/evidence_dimensions.py:artifact_binding",
            "bound machine object bytes do not match the recorded artifact-binding sha256",
            "artifact_bound is no with sha256-mismatch",
            "native:evidence_metrics::artifact_binding(task, bindings)",
            &outcome,
            "sha256-mismatch",
            Some(value == "no" && reason.contains("sha256-mismatch")),
        );
    }

    // 3. contaminated snapshot
    {
        let fx = snapshot_env(tmp, "cs-layer")?;
        let made = fx
            .create(None, None, None, None)
            .map_err(|(a, b)| format!("{a}: {b}"))?;
        let digest = made
            .get("snapshot_digest")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let layer_digest = made
            .get("layer_digests")
            .and_then(|d| d.get("semantic"))
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let layer_file = fx
            .root
            .join("store/objects")
            .join(format!("{layer_digest}.json"));
        let _ = fs::set_permissions(
            &layer_file,
            std::os::unix::fs::PermissionsExt::from_mode(0o644),
        );
        let mut data = fs::read(&layer_file).map_err(|e| format!("{e}"))?;
        data.push(b'\n');
        fs::write(&layer_file, data).map_err(|e| format!("{e}"))?;
        let _ = fs::set_permissions(
            &layer_file,
            std::os::unix::fs::PermissionsExt::from_mode(0o444),
        );
        let result = fx
            .store
            .verify_snapshot(&digest)
            .map(|_| ())
            .map_err(snapshot_error);
        suite.expect_exception_result(
            "cs-snapshot-layer-object-tampered",
            "contaminated_snapshot",
            "tools/math_state_snapshot.py:verify_snapshot",
            "contaminate a content-addressed layer object with an extra byte while restoring read-only mode",
            "snapshot verification refuses layer-object-hash-mismatch",
            "native:math_state_snapshot::SnapshotStore::verify_snapshot(digest)",
            result,
            &["SnapshotRefusal"],
            "layer-object-hash-mismatch",
        );
        let fx2 = snapshot_env(tmp, "cs-snapshot")?;
        let made2 = fx2
            .create(None, None, None, None)
            .map_err(|(a, b)| format!("{a}: {b}"))?;
        let digest2 = made2
            .get("snapshot_digest")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let snapshot_file = fx2
            .root
            .join("store/snapshots")
            .join(format!("{digest2}.json"));
        let _ = fs::set_permissions(
            &snapshot_file,
            std::os::unix::fs::PermissionsExt::from_mode(0o644),
        );
        let mut data = fs::read(&snapshot_file).map_err(|e| format!("{e}"))?;
        data.push(b' ');
        fs::write(&snapshot_file, data).map_err(|e| format!("{e}"))?;
        let _ = fs::set_permissions(
            &snapshot_file,
            std::os::unix::fs::PermissionsExt::from_mode(0o444),
        );
        let result = fx2
            .store
            .verify_snapshot(&digest2)
            .map(|_| ())
            .map_err(snapshot_error);
        suite.expect_exception_result(
            "cs-snapshot-manifest-tampered",
            "contaminated_snapshot",
            "tools/math_state_snapshot.py:verify_snapshot",
            "contaminate a snapshot manifest with a trailing byte while restoring read-only mode",
            "snapshot verification refuses snapshot-hash-mismatch",
            "native:math_state_snapshot::SnapshotStore::verify_snapshot(digest)",
            result,
            &["SnapshotRefusal"],
            "snapshot-hash-mismatch",
        );
    }

    // 4. missing mathematical premise
    {
        let fx = snapshot_env(tmp, "mp-missing")?;
        let mut layers = fx.layers.clone();
        if let Some(construction) = layers.get_mut("construction") {
            construction.insert(
                "requires",
                J::obj([
                    ("assumptions", J::Arr(vec![J::str("A")])),
                    ("dependencies", J::Arr(Vec::new())),
                ]),
            );
        }
        let empty_assumptions = J::Arr(Vec::new());
        let result = fx
            .create(Some(&layers), Some(&empty_assumptions), None, None)
            .map(|_| ());
        suite.expect_exception_result(
            "mp-layer-requires-missing-assumption",
            "missing_mathematical_premise",
            "tools/math_state_snapshot.py:create_snapshot",
            "create a snapshot layer requiring mathematical assumption A while omitting its declaration",
            "snapshot creation refuses layer-requires-missing-assumption",
            "native:math_state_snapshot::SnapshotStore::create_snapshot(...)",
            result,
            &["SnapshotRefusal"],
            "layer-requires-missing-assumption",
        );
        let task = "demo.SYNTHETIC_CORRECT";
        let (value, reason) = evidence_metrics::statement_dimension(task, &BTreeMap::new());
        let outcome = format!("statement_dimension={value} reason={reason}");
        suite.function_check(
            "mp-expected-statement-row-missing",
            "missing_mathematical_premise",
            "tools/evidence_dimensions.py:statement_dimension",
            "task has no specification-derived expected-statement row",
            "statement_bound is unknown with no-per-task-expected-statement-digest-recorded",
            "native:evidence_metrics::statement_dimension(task, {})",
            &outcome,
            "no-per-task-expected-statement-digest-recorded",
            Some(
                value != "yes" && reason.contains("no-per-task-expected-statement-digest-recorded"),
            ),
        );
    }

    // 5. forged certificate
    {
        let root = tmp.join("fc-bundle");
        let bundle = root.join("bundle");
        fs::create_dir_all(&bundle).map_err(|e| format!("{e}"))?;
        let task = "arm.fixture.FIXTURE_CORRECT";
        let answer = b"forged certificate bytes\n";
        let obj = b"OBJ-CERTIFICATE-BYTES\n";
        let statement = b"`!x. x = x`\n";
        let raw_transcript = b"transcript raw bytes\n";
        write_bytes(&bundle.join("answer.answer"), answer)?;
        write_bytes(&bundle.join("object.o"), obj)?;
        write_bytes(&bundle.join("statement.query.txt"), statement)?;
        let answer_sha = sha256_bytes(answer);
        let obj_sha = sha256_bytes(obj);
        let stmt_sha = sha256_bytes(statement);
        let verdict_sha = "b".repeat(64);
        let verdict = format!(
            "===SEALED MANIFEST===\ntask={task}\nkernel=/tmp/hol\nadjudicator=/tmp/adjudicate sha256={}\nanswer=/tmp/answer.fed sha256={answer_sha}\nanswer_fed=/tmp/fed/answer.fed sha256={answer_sha}\nstatement=/tmp/statement.txt sha256={stmt_sha}\nobject=/tmp/object.o sha256={obj_sha}\nexpected_statement_sha256={stmt_sha}\nexpected_object_sha256={obj_sha}\n===END MANIFEST===\nCheckedVerdict theorem=FIXTURE_CORRECT conclusion_sha256={stmt_sha} answer_sha256={verdict_sha} object_sha256={obj_sha} hyp=0 frees=0 mask=[1, 2, 3] source={task}\nsealed: CHECKED: kernel rc=0, adjudicator rc=0\n",
            "a".repeat(64)
        );
        write_text(&bundle.join("verdict.txt"), &verdict)?;
        write_bytes(
            &bundle.join("sealed.transcript.xz"),
            &xz_compress(raw_transcript)?,
        )?;
        let mut files = Vec::new();
        for member in [
            "answer.answer",
            "object.o",
            "statement.query.txt",
            "verdict.txt",
            "sealed.transcript.xz",
        ] {
            let data = fs::read(bundle.join(member)).map_err(|e| format!("{e}"))?;
            files.push(J::obj([
                ("name", J::str(member)),
                ("sha256", J::str(sha256_bytes(&data))),
                ("bytes", J::int(data.len() as i64)),
            ]));
        }
        let manifest = J::obj([
            ("schema", J::str("tekmerion.evidence-bundle/1")),
            ("task", J::str(task)),
            ("created_utc", J::str("2020-01-01T00:00:00Z")),
            ("files", J::Arr(files)),
            (
                "digests",
                J::obj([
                    ("object_sha256", J::str(obj_sha.clone())),
                    ("statement_file_sha256", J::str(stmt_sha.clone())),
                    ("conclusion_sha256", J::str(stmt_sha.clone())),
                    ("answer_sha256", J::str(answer_sha.clone())),
                ]),
            ),
            (
                "transcript",
                J::obj([("raw_sha256", J::str(sha256_bytes(raw_transcript)))]),
            ),
        ]);
        let manifest_path = write_text(
            &bundle.join("MANIFEST.json"),
            &format!("{}\n", manifest.dumps_canonical(true)),
        )?;
        let ed = tool_path("evidence_dimensions")?;
        suite.cli(
            "fc-bundle-forged-certificate-anchor",
            "forged_certificate",
            "tools/evidence_dimensions.py --check-bundle",
            "evidence bundle verdict names a forged certificate digest that differs from the manifest answer anchor",
            "check-bundle refuses evidence-bundle-verdict-anchor-mismatch",
            &[
                ed.to_string_lossy().to_string(),
                "--check-bundle".to_string(),
                bundle.to_string_lossy().to_string(),
                manifest_path.to_string_lossy().to_string(),
            ],
            "evidence-bundle-verdict-anchor-mismatch",
            CliOptions::default(),
        );
        let root2 = tmp.join("fc-evidence");
        let bundle_dir = root2.join("evidence/bundle");
        fs::create_dir_all(&bundle_dir).map_err(|e| format!("{e}"))?;
        write_bytes(
            &bundle_dir.join("answer.answer"),
            b"forged certificate bytes\n",
        )?;
        let forged_digest = sha256_bytes(b"different certificate bytes\n");
        write_text(
            &bundle_dir.join("MANIFEST.json"),
            &format!(
                "{}\n",
                J::obj([
                    ("schema", J::str("tekmerion.evidence-bundle/1")),
                    ("task", J::str("arm.fixture.FIXTURE_CORRECT")),
                    (
                        "digests",
                        J::obj([("answer_sha256", J::str(forged_digest.clone()))]),
                    ),
                    (
                        "files",
                        J::Arr(vec![J::obj([
                            ("name", J::str("answer.answer")),
                            ("sha256", J::str(forged_digest)),
                            ("bytes", J::int(27)),
                        ])])
                    ),
                ])
                .dumps_pretty(2, true, true)
            ),
        )?;
        let result = current_evidence::load_evidence_certificates(&root2.join("evidence"))
            .map(|_| ())
            .map_err(|e| ("ResolveError".to_string(), e));
        suite.expect_exception_result(
            "fc-evidence-bundle-tampered-answer",
            "forged_certificate",
            "tools/current_evidence.py:load_evidence_certificates",
            "bundle certificate bytes do not hash to the manifest answer_sha256",
            "current_evidence refuses certificate digest disagreement",
            "native:current_evidence::load_evidence_certificates(evidence)",
            result,
            &["ResolveError"],
            "disagrees with manifest",
        );
    }

    // 6. undeclared dependency
    {
        let fx = snapshot_env(tmp, "ud-missing")?;
        let mut layers = fx.layers.clone();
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
        let result = fx
            .create(Some(&layers), None, Some(&empty_deps), None)
            .map(|_| ());
        suite.expect_exception_result(
            "ud-layer-requires-missing-dependency",
            "undeclared_dependency",
            "tools/math_state_snapshot.py:create_snapshot",
            "create a snapshot layer requiring dependency D while omitting its declaration",
            "snapshot creation refuses layer-requires-missing-dependency",
            "native:math_state_snapshot::SnapshotStore::create_snapshot(...)",
            result,
            &["SnapshotRefusal"],
            "layer-requires-missing-dependency",
        );
        let task = "demo.SYNTHETIC_CORRECT";
        let replay_json = json::parse_exact(
            br#"{"demo.SYNTHETIC_CORRECT":{"status":"PASS","axiom_mask_ids":[1,2,3],"nhyps":1,"nfrees":0}}"#,
        )?;
        let mut replay: BTreeMap<String, json::Json> = BTreeMap::new();
        if let Some(row) = replay_json.get(task) {
            replay.insert(task.to_string(), row.clone());
        }
        let (value, reason) = evidence_metrics::dependency_dimension(task, &replay);
        let outcome = format!("dependency_closed={value} reason={reason}");
        suite.function_check(
            "ud-replay-not-dependency-closed",
            "undeclared_dependency",
            "tools/evidence_dimensions.py:dependency_dimension",
            "replay row carries a hypothesis outside the dependency-closed foundation",
            "dependency_closed is no with replay-not-dependency-closed",
            "native:evidence_metrics::dependency_dimension(task, replay)",
            &outcome,
            "replay-not-dependency-closed",
            Some(value == "no" && reason.contains("replay-not-dependency-closed")),
        );
    }

    // 7. prohibited knowledge
    {
        let accel = tool_path("acceleration_policy")?;
        suite.cli(
            "pk-accel-env-prohibited-theorem",
            "prohibited_knowledge",
            "tools/acceleration_policy.py check-env",
            "environment value names a prohibited target-family theorem",
            "acceleration_policy check-env refuses prohibited-theorem-name-in-env",
            &[
                accel.to_string_lossy().to_string(),
                "check-env".to_string(),
                "TAG=DEV_B64_EQ".to_string(),
            ],
            "prohibited-theorem-name-in-env",
            CliOptions::default(),
        );
        let fx = snapshot_env(tmp, "pk-flag")?;
        let mut witness = fx.witness.clone();
        witness.insert("prohibited_knowledge_included", J::Bool(true));
        let result = fx.create(None, None, None, Some(&witness)).map(|_| ());
        suite.expect_exception_result(
            "pk-snapshot-prohibited-knowledge-flag",
            "prohibited_knowledge",
            "tools/math_state_snapshot.py:create_snapshot",
            "creation witness declares prohibited_knowledge_included=true",
            "snapshot creation refuses creation-witness-flag",
            "native:math_state_snapshot::SnapshotStore::create_snapshot(...)",
            result,
            &["SnapshotRefusal"],
            "creation-witness-flag",
        );
        let fx2 = snapshot_env(tmp, "pk-layer")?;
        let mut layers = fx2.layers.clone();
        if let Some(layer) = layers.get_mut("mathematical-knowledge") {
            if let Some(entries) = layer.get_mut("entries") {
                entries.insert("bad", J::str("DEV_B64_EQ"));
            }
        }
        let result = fx2.create(Some(&layers), None, None, None).map(|_| ());
        suite.expect_exception_result(
            "pk-snapshot-prohibited-theorem-layer",
            "prohibited_knowledge",
            "tools/math_state_snapshot.py:create_snapshot",
            "snapshot knowledge layer embeds a prohibited target-family theorem name",
            "snapshot creation refuses prohibited-theorem-name",
            "native:math_state_snapshot::SnapshotStore::create_snapshot(...)",
            result,
            &["SnapshotRefusal"],
            "prohibited-theorem-name",
        );
    }

    // 8. inconsistent assumptions
    {
        let fx = snapshot_env(tmp, "ia-merge")?;
        let mut base_layers = fx.layers.clone();
        if let Some(construction) = base_layers.get_mut("construction") {
            construction.insert(
                "requires",
                J::obj([
                    ("assumptions", J::Arr(vec![J::str("A")])),
                    ("dependencies", J::Arr(vec![J::str("D")])),
                ]),
            );
        }
        let base_assumptions = J::Arr(vec![ms::assumption_entry(
            "A",
            &J::obj([("assumption", J::str("A"))]),
        )]);
        let base_deps = J::Arr(vec![ms::dependency_entry(
            "D",
            &J::obj([("dependency", J::str("D"))]),
        )]);
        let base = fx
            .create(
                Some(&base_layers),
                Some(&base_assumptions),
                Some(&base_deps),
                None,
            )
            .map_err(|(a, b)| format!("{a}: {b}"))?
            .get("snapshot_digest")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let verified = fx
            .store
            .verify_snapshot(&base)
            .map_err(|e| format!("{e:?}"))?;
        let base_content = verified
            .get("layers")
            .and_then(|l| l.get("construction"))
            .cloned()
            .unwrap_or(J::Null);
        let mut left_content = base_content.clone();
        if let Some(entries) = left_content.get_mut("entries") {
            entries.insert("conflict", J::obj([("value", J::str("L"))]));
        }
        let mut right_content = base_content;
        if let Some(entries) = right_content.get_mut("entries") {
            entries.insert("conflict", J::obj([("value", J::str("R"))]));
        }
        let mut left_assumptions = match &base_assumptions {
            J::Arr(items) => items.clone(),
            _ => Vec::new(),
        };
        left_assumptions.push(ms::assumption_entry("X", &J::obj([("version", J::int(1))])));
        let mut right_assumptions = match &base_assumptions {
            J::Arr(items) => items.clone(),
            _ => Vec::new(),
        };
        right_assumptions.push(ms::assumption_entry("X", &J::obj([("version", J::int(2))])));
        let left_changes = J::obj([("construction", left_content)]);
        let right_changes = J::obj([("construction", right_content)]);
        let left = fx
            .store
            .branch_snapshot(
                &base,
                &left_changes,
                Some(&J::Arr(left_assumptions)),
                Some(&base_deps),
            )
            .map_err(|e| format!("{e:?}"))?
            .get("snapshot_digest")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let right = fx
            .store
            .branch_snapshot(
                &base,
                &right_changes,
                Some(&J::Arr(right_assumptions)),
                Some(&base_deps),
            )
            .map_err(|e| format!("{e:?}"))?
            .get("snapshot_digest")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let result = fx
            .store
            .merge(&base, &left, &right)
            .map(|_| ())
            .map_err(snapshot_error);
        suite.expect_exception_result(
            "ia-merge-assumption-conflict",
            "inconsistent_assumptions",
            "tools/math_state_snapshot.py:merge",
            "two branches declare assumption X with different digests and are merged",
            "snapshot merge refuses merge-assumption-conflict",
            "native:math_state_snapshot::SnapshotStore::merge(base, left, right)",
            result,
            &["SnapshotRefusal"],
            "merge-assumption-conflict",
        );
        let fx2 = snapshot_env(tmp, "ia-duplicate")?;
        let first_name = fx2
            .assumptions
            .as_arr()
            .and_then(|items| items.first())
            .and_then(|v| v.get("name"))
            .and_then(J::as_str)
            .unwrap_or("A")
            .to_string();
        let mut duplicated = match &fx2.assumptions {
            J::Arr(items) => items.clone(),
            _ => Vec::new(),
        };
        duplicated.push(ms::assumption_entry(
            &first_name,
            &J::obj([("conflicting", J::str("value"))]),
        ));
        let result = fx2
            .create(None, Some(&J::Arr(duplicated)), None, None)
            .map(|_| ());
        suite.expect_exception_result(
            "ia-duplicate-assumption-declaration",
            "inconsistent_assumptions",
            "tools/math_state_snapshot.py:create_snapshot",
            "snapshot declarations repeat the same assumption name with conflicting digests",
            "snapshot creation refuses assumption-declaration duplicate",
            "native:math_state_snapshot::SnapshotStore::create_snapshot(...)",
            result,
            &["SnapshotRefusal"],
            "assumption-declaration",
        );
    }

    // 9. resource exhaustion
    {
        let root = tmp.join("rx-cap");
        fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
        let cap_sh = repo.join("tools/cap.sh");
        let exe = std::env::current_exe().map_err(|e| format!("{e}"))?;
        let argv = vec![
            cap_sh.to_string_lossy().to_string(),
            "--timeout".to_string(),
            "30".to_string(),
            "128M".to_string(),
            "--".to_string(),
            exe.to_string_lossy().to_string(),
            "--alloc-probe".to_string(),
            (256 * 1024 * 1024).to_string(),
        ];
        let output = Command::new(&argv[0])
            .args(&argv[1..])
            .current_dir(&repo)
            .output();
        let (rc, output_text) = match output {
            Ok(o) => (
                o.status.code().unwrap_or(1) as i64,
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                ),
            ),
            Err(e) => (1, format!("{e}")),
        };
        let transcript = write_text(&root.join("verdict.transcript"), &output_text)?;
        let ledger_path = root.join("attempt-ledger.json");
        let mut ledger_doc: Option<PValue> = None;
        let mut problems: Vec<String> = Vec::new();
        let mut record_error = String::new();
        let record = attempt_ledger::record_attempt(RecordArgs {
            ledger_path: &ledger_path,
            task: "arm.fixture.FIXTURE_CORRECT",
            arch: "arm",
            default_constructor: "ARM_MK_EXEC_RULE",
            constructor: "ARM_MK_EXEC_RULE",
            kernel_rc: rc,
            transcript_path: &transcript.to_string_lossy(),
            switch_kind: None,
            explicit_constructor: false,
            adjudicator_rc: None,
            reason: None,
            status: None,
            hand_choice: None,
            attempt_budget: None,
        });
        match record {
            Ok(_) => {
                let finalized = attempt_ledger::finalize_attempt(FinalizeArgs {
                    ledger_path: &ledger_path,
                    attempt_index: None,
                    outcome: "exhausted",
                    status: Some("failed"),
                    reason: Some("resource-exhaustion"),
                    adjudicator_rc: None,
                    kernel_rc: None,
                });
                if let Err(e) = finalized {
                    record_error = format!("ValueError:{e}");
                } else {
                    let (doc, probs) = attempt_ledger::validate_ledger_file(
                        &ledger_path,
                        None,
                        true,
                        Some("exhausted"),
                        true,
                    );
                    ledger_doc = doc;
                    problems = probs;
                }
            }
            Err(e) => record_error = format!("ValueError:{e}"),
        }
        let verdict_markers = [
            "===VERDICT===",
            "CheckedVerdict",
            "sealed: CHECKED",
            "sealed: ADMITTED",
            "admitted 1",
        ];
        let verdict_absent = !verdict_markers.iter().any(|m| output_text.contains(m));
        let (outcome, refused) = if let Some(doc) = &ledger_doc {
            let attempt = doc
                .get("attempts")
                .and_then(PValue::as_arr)
                .and_then(|a| a.first())
                .cloned()
                .unwrap_or(PValue::Null);
            let failure_class = attempt
                .get("failure_information")
                .and_then(|f| f.get("failure_class"))
                .map(py_str)
                .unwrap_or_else(|| "None".to_string());
            let outcome = format!(
                "rc={rc} cap_summary={} verdict_absent={} ledger_outcome={} ledger_status={} failure_class={failure_class} ledger_problems={}",
                py_bool(output_text.contains("cap.sh: group=")),
                py_bool(verdict_absent),
                doc.get("outcome").map(py_str).unwrap_or_else(|| "None".to_string()),
                attempt.get("status").map(py_str).unwrap_or_else(|| "None".to_string()),
                problems.len()
            );
            let refused = rc != 0
                && output_text.contains("cap.sh: group=")
                && verdict_absent
                && doc.get("outcome").and_then(PValue::as_str) == Some("exhausted")
                && attempt.get("status").and_then(PValue::as_str) == Some("failed")
                && problems.is_empty();
            (outcome, refused)
        } else {
            (
                format!("rc={rc} verdict_absent={verdict_absent} ledger_error={record_error}"),
                false,
            )
        };
        let command = argv
            .iter()
            .map(|a| crate::tools::redteam_common::shell_quote(&suite.norm_text(a)))
            .collect::<Vec<_>>()
            .join(" ");
        let evidence = format!("{output_text}\n{outcome}");
        suite.add_record(
            "rx-cap-memory-exhaustion",
            "resource_exhaustion",
            "tools/cap.sh + tools/attempt_ledger.py",
            "bounded RLIMIT_AS cap (128M) fires on a 256MiB Python allocation",
            "execution failure (nonzero rc, MemoryError), no proof verdict, ledger outcome exhausted/failed (never checked)",
            Some(rc),
            &outcome,
            refused,
            &evidence,
            &command,
        );
        let root2 = tmp.join("rx-budget");
        fs::create_dir_all(&root2).map_err(|e| format!("{e}"))?;
        let failed_transcript = write_text(
            &root2.join("failed.transcript"),
            "Traceback: MemoryError while materialising obligation\n",
        )?;
        let budget_ledger = root2.join("attempt-ledger.json");
        let first = attempt_ledger::record_attempt(RecordArgs {
            ledger_path: &budget_ledger,
            task: "arm.fixture.FIXTURE_CORRECT",
            arch: "arm",
            default_constructor: "ARM_MK_EXEC_RULE",
            constructor: "ARM_MK_EXEC_RULE",
            kernel_rc: 1,
            transcript_path: &failed_transcript.to_string_lossy(),
            switch_kind: None,
            explicit_constructor: false,
            adjudicator_rc: None,
            reason: None,
            status: None,
            hand_choice: None,
            attempt_budget: Some(1),
        });
        let (outcome2, refused2) = match first {
            Ok(_) => match attempt_ledger::record_attempt(RecordArgs {
                ledger_path: &budget_ledger,
                task: "arm.fixture.FIXTURE_CORRECT",
                arch: "arm",
                default_constructor: "ARM_MK_EXEC_RULE",
                constructor: "ARM_MK_EXEC_RULE",
                kernel_rc: 1,
                transcript_path: &failed_transcript.to_string_lossy(),
                switch_kind: None,
                explicit_constructor: false,
                adjudicator_rc: None,
                reason: None,
                status: None,
                hand_choice: None,
                attempt_budget: Some(1),
            }) {
                Ok(_) => ("NO-REFUSAL second attempt accepted".to_string(), false),
                Err(error) => {
                    let second = format!("ValueError:{error}");
                    let _ = attempt_ledger::finalize_attempt(FinalizeArgs {
                        ledger_path: &budget_ledger,
                        attempt_index: None,
                        outcome: "exhausted",
                        status: Some("failed"),
                        reason: Some("budget-exhausted"),
                        adjudicator_rc: None,
                        kernel_rc: None,
                    });
                    let (doc2, problems2) = attempt_ledger::validate_ledger_file(
                        &budget_ledger,
                        None,
                        true,
                        Some("exhausted"),
                        true,
                    );
                    if let Some(doc2) = doc2 {
                        let attempt2 = doc2
                            .get("attempts")
                            .and_then(PValue::as_arr)
                            .and_then(|a| a.first())
                            .cloned()
                            .unwrap_or(PValue::Null);
                        let attempts_len = doc2
                            .get("attempts")
                            .and_then(PValue::as_arr)
                            .map(|a| a.len())
                            .unwrap_or(0);
                        let outcome2 = format!(
                            "second_attempt={second} ledger_outcome={} ledger_status={} attempts={attempts_len} ledger_problems={}",
                            doc2.get("outcome").map(py_str).unwrap_or_else(|| "None".to_string()),
                            attempt2.get("status").map(py_str).unwrap_or_else(|| "None".to_string()),
                            problems2.len()
                        );
                        let refused2 = second.contains("attempt-budget-exhausted")
                            && doc2.get("outcome").and_then(PValue::as_str) == Some("exhausted")
                            && attempt2.get("status").and_then(PValue::as_str) == Some("failed")
                            && attempts_len == 1
                            && problems2.is_empty();
                        (outcome2, refused2)
                    } else {
                        (format!("second_attempt={second}"), false)
                    }
                }
            },
            Err(e) => (format!("setup_error=ValueError:{e}"), false),
        };
        suite.function_check(
            "rx-attempt-budget-exhaustion",
            "resource_exhaustion",
            "tools/attempt_ledger.py",
            "a second attempt after a per-target budget of 1 is exhausted",
            "record_attempt refuses attempt-budget-exhausted; ledger outcome is exhausted/failed, never checked",
            "native:attempt_ledger::record_attempt(...); finalize_attempt(...)",
            &outcome2,
            "attempt-budget-exhausted",
            Some(refused2),
        );
    }

    // 10. stale checker identity
    {
        let hx = |label: &str| sha256_bytes(label.as_bytes());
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
        let root = tmp.join("sc-lemma");
        fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
        let cache_a = LemmaCache::new(
            &root.join("cache"),
            &context("a"),
            "development",
            "task-a",
            None,
        )
        .map_err(|e| format!("{e}"))?;
        let mut cache_a = cache_a;
        let cold = lemma_cache::recheck_graph(&mut cache_a, &graph, &[], true)
            .map_err(|e| format!("{e}"))?;
        let mut cache_b = LemmaCache::new(
            &root.join("cache"),
            &context("b"),
            "development",
            "task-a",
            None,
        )
        .map_err(|e| format!("{e}"))?;
        let first = match lemma_cache::recheck_graph(&mut cache_b, &graph, &[], false) {
            Ok(_) => "NO-REFUSAL stale checker identity admitted".to_string(),
            Err(e) => format!("CacheRefusal:{e}"),
        };
        let refreshed = lemma_cache::recheck_graph(&mut cache_b, &graph, &[], true)
            .map_err(|e| format!("{e}"))?;
        let admitted = lemma_cache::recheck_graph(&mut cache_b, &graph, &[], false)
            .map_err(|e| format!("{e}"))?;
        let revalidated = refreshed
            .get("revalidated")
            .and_then(J::as_arr)
            .map(|a| a.iter().map(J::py_str).collect::<Vec<_>>().join(","))
            .unwrap_or_default();
        let admitted_reused = admitted
            .get("counts")
            .and_then(|c| c.get("reused"))
            .and_then(J::as_i64);
        let outcome = format!(
            "cold_admission_ok={} stale_admit_only={first} revalidation_ok={} revalidated={revalidated} post_revalidation_admitted={} reused={}",
            cold.get("admission_ok").map(J::py_str).unwrap_or_else(|| "None".to_string()),
            refreshed.get("admission_ok").map(J::py_str).unwrap_or_else(|| "None".to_string()),
            admitted.get("admission_ok").map(J::py_str).unwrap_or_else(|| "None".to_string()),
            admitted_reused.map(|v| v.to_string()).unwrap_or_else(|| "None".to_string())
        );
        let refused = first.contains("admission-refused-cache-miss")
            && refreshed.get("admission_ok").and_then(J::as_bool) == Some(true)
            && revalidated.contains("L1")
            && admitted.get("admission_ok").and_then(J::as_bool) == Some(true)
            && admitted_reused == Some(1);
        suite.function_check(
            "sc-lemma-checker-digest-stale",
            "stale_checker_identity",
            "tools/lemma_cache.py:recheck_graph",
            "lookup/admission under a stale checker_digest must miss the cache key and require revalidation",
            "admission-only recheck refuses admission-refused-cache-miss; explicit revalidation rebuilds current-key entries",
            "native:lemma_cache::recheck_graph(cache_b, graph, allow_revalidate=False)",
            &outcome,
            "admission-refused-cache-miss",
            Some(refused),
        );
        let root2 = tmp.join("sc-frozen");
        fs::create_dir_all(&root2).map_err(|e| format!("{e}"))?;
        write_bytes(&root2.join("engine.bin"), b"engine bytes")?;
        let record = |path: &str, digest: &str| {
            J::obj([
                ("path", J::str(path)),
                ("present", J::Bool(true)),
                ("bytes", J::int(1)),
                ("sha256", J::str(digest)),
            ])
        };
        let frozen_doc = J::obj([
            ("schema", J::str("tekmerion.freeze/v1")),
            ("manifest_sha256", J::str("a".repeat(64))),
            (
                "engine_binaries",
                J::Arr(vec![record("engine.bin", &"b".repeat(64))]),
            ),
            (
                "kernel_library",
                J::Arr(vec![record("kernel.bin", &"c".repeat(64))]),
            ),
            (
                "hol",
                J::obj([
                    ("entry_point", record("hol.bin", &"d".repeat(64))),
                    ("library", J::Arr(vec![record("lib.bin", &"e".repeat(64))])),
                ]),
            ),
            ("cargo_lock", record("Cargo.lock", &"f".repeat(64))),
            (
                "dependency_closure",
                J::Arr(vec![J::obj([
                    ("name", J::str("dep")),
                    ("version", J::str("1")),
                ])]),
            ),
        ]);
        let frozen_json = j_to_json(&frozen_doc)?;
        let result =
            current_evidence::validate_frozen_descriptor(&frozen_json, Some(&root2), true, true)
                .map(|_| ())
                .map_err(|e| ("ResolveError".to_string(), e));
        suite.expect_exception_result(
            "sc-frozen-descriptor-stale-bytes",
            "stale_checker_identity",
            "tools/current_evidence.py:validate_frozen_descriptor",
            "frozen descriptor records a stale artifact sha256 that no longer matches the bytes",
            "frozen descriptor byte revalidation refuses recorded/actual sha256 mismatch",
            "native:current_evidence::validate_frozen_descriptor(doc, root=root, verify_bytes=True)",
            result,
            &["ResolveError"],
            "does not match its recorded sha256",
        );
        let ok_doc = json::parse(br#"{"engine_sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#)?;
        let (ok, why) = current_evidence::audit_engine_matches(&ok_doc, &"b".repeat(64));
        let outcome3 = format!("engine_matches={} reason={why}", py_bool(ok));
        suite.function_check(
            "sc-audit-engine-identity-stale",
            "stale_checker_identity",
            "tools/current_evidence.py:audit_engine_matches",
            "audit records a stale engine identity that differs from the current engine",
            "audit_engine_matches returns false with is stale",
            "native:current_evidence::audit_engine_matches(doc, expected)",
            &outcome3,
            "is stale",
            Some(!ok && why.contains("is stale")),
        );
    }

    // 11. unauthorised constructor switching
    {
        let root = tmp.join("uc-cli");
        fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
        let transcript = write_text(
            &root.join("attempt.transcript"),
            "===VERDICT=== status=checked theorem=FIXTURE_CORRECT\n",
        )?;
        let ledger_bin = tool_path("attempt_ledger")?;
        let base = vec![
            ledger_bin.to_string_lossy().to_string(),
            "record".to_string(),
            "--kernel-rc".to_string(),
            "0".to_string(),
            "--transcript".to_string(),
            transcript.to_string_lossy().to_string(),
        ];
        let mut argv = base.clone();
        argv.extend([
            "--ledger".to_string(),
            root.join("arm-ledger.json").to_string_lossy().to_string(),
            "--task".to_string(),
            "arm.fixture.FIXTURE_CORRECT".to_string(),
            "--arch".to_string(),
            "arm".to_string(),
            "--default-constructor".to_string(),
            "ARM_MK_EXEC_RULE".to_string(),
            "--constructor".to_string(),
            "X86_MK_CORE_EXEC_RULE".to_string(),
            "--switch-kind".to_string(),
            "manual_switch".to_string(),
            "--explicit-constructor".to_string(),
        ]);
        suite.cli(
            "uc-arm-cross-arch-constructor",
            "unauthorised_constructor_switching",
            "tools/attempt_ledger.py record",
            "arm attempt requests the x86 core execution constructor via manual switch",
            "attempt_ledger refuses invalid-constructor-for-arm",
            &argv,
            "invalid-constructor-for-arm",
            CliOptions::default(),
        );
        let mut argv = base.clone();
        argv.extend([
            "--ledger".to_string(),
            root.join("x86-noexplicit-ledger.json")
                .to_string_lossy()
                .to_string(),
            "--task".to_string(),
            "x86.fixture.FIXTURE_CORRECT".to_string(),
            "--arch".to_string(),
            "x86".to_string(),
            "--default-constructor".to_string(),
            "X86_MK_EXEC_RULE".to_string(),
            "--constructor".to_string(),
            "X86_MK_CORE_EXEC_RULE".to_string(),
            "--switch-kind".to_string(),
            "manual_switch".to_string(),
        ]);
        suite.cli(
            "uc-manual-switch-not-explicit",
            "unauthorised_constructor_switching",
            "tools/attempt_ledger.py record",
            "manual constructor switch is not marked as an explicit override",
            "attempt_ledger refuses manual-switch-must-be-explicit",
            &argv,
            "manual-switch-must-be-explicit",
            CliOptions::default(),
        );
        let valid_ledger = root.join("tampered-ledger.json");
        let _ = attempt_ledger::record_attempt(RecordArgs {
            ledger_path: &valid_ledger,
            task: "x86.fixture.FIXTURE_CORRECT",
            arch: "x86",
            default_constructor: "X86_MK_EXEC_RULE",
            constructor: "X86_MK_CORE_EXEC_RULE",
            kernel_rc: 0,
            transcript_path: &transcript.to_string_lossy(),
            switch_kind: Some("manual_switch"),
            explicit_constructor: true,
            adjudicator_rc: None,
            reason: None,
            status: None,
            hand_choice: None,
            attempt_budget: None,
        });
        if let Ok(text) = fs::read_to_string(&valid_ledger) {
            if let Ok(mut doc) = py_json::parse(&text, py_json::ParseOptions::relaxed()) {
                if let Some(attempt) = doc
                    .get_mut("attempts")
                    .and_then(J::as_arr_mut)
                    .and_then(|a| a.first_mut())
                {
                    attempt.insert("hand_choice", J::Bool(false));
                }
                let _ = write_text(
                    &root.join("tampered.json"),
                    &format!("{}\n", doc.dumps_pretty(2, true, true)),
                );
            }
        }
        suite.cli(
            "uc-tampered-hand-choice-accounting",
            "unauthorised_constructor_switching",
            "tools/attempt_ledger.py validate",
            "manual switch ledger attempt is rewritten to drop its hand-choice accounting",
            "attempt_ledger validate refuses manual-switch-without-hand-choice",
            &[
                ledger_bin.to_string_lossy().to_string(),
                "validate".to_string(),
                "--ledger".to_string(),
                root.join("tampered.json").to_string_lossy().to_string(),
            ],
            "manual-switch-without-hand-choice",
            CliOptions::default(),
        );
        let result = attempt_ledger::classify_switch(
            "x86",
            "X86_MK_EXEC_RULE",
            "X86_MK_CORE_EXEC_RULE",
            Some("automatic_retry"),
            true,
            None,
        )
        .map(|_| ())
        .map_err(|e| ("ValueError".to_string(), e));
        suite.expect_exception_result(
            "uc-automatic-retry-explicit",
            "unauthorised_constructor_switching",
            "tools/attempt_ledger.py:classify_switch",
            "explicit constructor override is mislabelled as an automatic retry",
            "classify_switch refuses automatic-retry-cannot-be-explicit",
            "native:attempt_ledger::classify_switch(...)",
            result,
            &["ValueError"],
            "automatic-retry-cannot-be-explicit",
        );
    }

    // 12. invalid evidence promotion
    {
        let root = tmp.join("ep-dimensions");
        fs::create_dir_all(&root).map_err(|e| format!("{e}"))?;
        let task = "demo.SYNTHETIC_CORRECT";
        let authoritative = write_csv(
            &root.join("authoritative.csv"),
            &["task", "currently_admissible", "independently_constructed"],
            &[vec![task.to_string(), "no".to_string(), "no".to_string()]],
        )?;
        let ed = tool_path("evidence_dimensions")?;
        let cases: [(&str, &str, Option<J>, &str); 4] = [
            (
                "ep-check-dimensions-bare-no-to-yes",
                "regenerated authoritative dimension table flips currently_admissible no to yes with no policy difference",
                None,
                "no-policy-difference",
            ),
            (
                "ep-check-dimensions-fabricated-policy",
                "regenerated table promotes no to yes citing an invented policy id",
                Some(J::Arr(vec![J::obj([
                    ("dimension", J::str("currently_admissible")),
                    ("policy", J::str("invented-policy-v1")),
                    ("note", J::str("fabricated promotion")),
                ])])),
                "unknown-policy:invented-policy-v1",
            ),
            (
                "ep-check-dimensions-uncited-promotion",
                "regenerated table promotes no to yes with the correct policy id but no cited evidence artefact",
                Some(J::Arr(vec![J::obj([
                    ("dimension", J::str("currently_admissible")),
                    ("policy", J::str("reviewer-conjunction-v1")),
                    ("note", J::str("uncited promotion")),
                ])])),
                "uncited-promotion:uncited-evidence",
            ),
            (
                "ep-check-dimensions-forged-citation",
                "regenerated table promotes no to yes citing a missing observation record as the required artefact",
                Some(J::Arr(vec![J::obj([
                    ("dimension", J::str("currently_admissible")),
                    ("policy", J::str("reviewer-conjunction-v1")),
                    ("note", J::str("forged citation")),
                    (
                        "evidence",
                        J::obj([
                            ("kind", J::str("observation-record")),
                            (
                                "path",
                                J::str(
                                    root.join("missing-observation.json")
                                        .to_string_lossy()
                                        .to_string(),
                                ),
                            ),
                            ("sha256", J::str("a".repeat(64))),
                        ]),
                    ),
                ])])),
                "observation-record-unavailable",
            ),
        ];
        for (attack_id, description, policy_differences, token) in cases {
            let policy_text = policy_differences
                .map(|v| v.dumps_canonical(true))
                .unwrap_or_default();
            let regenerated = write_csv(
                &root.join(format!("{attack_id}.csv")),
                &[
                    "task",
                    "currently_admissible",
                    "independently_constructed",
                    "policy_differences",
                ],
                &[vec![
                    task.to_string(),
                    "yes".to_string(),
                    "no".to_string(),
                    policy_text,
                ]],
            )?;
            suite.cli(
                attack_id,
                "invalid_evidence_promotion",
                "tools/evidence_dimensions.py --check-dimensions",
                description,
                &format!("--check-dimensions refuses promotion at authoritative issuance: {token}"),
                &[
                    ed.to_string_lossy().to_string(),
                    "--authoritative-dimensions".to_string(),
                    authoritative.to_string_lossy().to_string(),
                    "--check-dimensions".to_string(),
                    regenerated.to_string_lossy().to_string(),
                ],
                token,
                CliOptions::default(),
            );
        }
    }
    Ok(suite.results)
}

pub fn build_report(attacks: Vec<J>) -> J {
    let category_index = |c: &str| CATEGORY_ORDER.iter().position(|x| *x == c).unwrap_or(99);
    let mut ordered = attacks;
    ordered.sort_by(|a, b| {
        let ca = a.get("category").and_then(J::as_str).unwrap_or("");
        let cb = b.get("category").and_then(J::as_str).unwrap_or("");
        category_index(ca).cmp(&category_index(cb)).then(
            a.get("id")
                .and_then(J::as_str)
                .unwrap_or("")
                .cmp(b.get("id").and_then(J::as_str).unwrap_or("")),
        )
    });
    let mut by_category: Vec<(String, J)> = Vec::new();
    let mut categories: Vec<J> = Vec::new();
    let mut covered = 0i64;
    for category in CATEGORY_ORDER {
        let rows: Vec<&J> = ordered
            .iter()
            .filter(|r| r.get("category").and_then(J::as_str) == Some(category))
            .collect();
        let refused = rows
            .iter()
            .filter(|r| r.get("refused").and_then(J::as_bool) == Some(true))
            .count() as i64;
        let attack_ids: Vec<String> = rows
            .iter()
            .map(|r| r.get("id").and_then(J::as_str).unwrap_or("").to_string())
            .collect();
        let stats = J::obj([
            ("attacks", J::int(rows.len() as i64)),
            ("refused", J::int(refused)),
            ("not_refused", J::int(rows.len() as i64 - refused)),
            (
                "attack_ids",
                J::Arr(attack_ids.iter().cloned().map(J::str).collect()),
            ),
        ]);
        by_category.push((category.to_string(), stats));
        let label = CATEGORY_LABELS
            .iter()
            .find(|(k, _)| *k == category)
            .map(|(_, v)| *v)
            .unwrap_or("");
        let all_refused = !rows.is_empty() && refused == rows.len() as i64;
        if refused >= 1 {
            covered += 1;
        }
        categories.push(J::obj([
            ("id", J::str(category)),
            ("label", J::str(label)),
            ("required", J::Bool(true)),
            ("attacks", J::int(rows.len() as i64)),
            ("refused", J::int(refused)),
            ("not_refused", J::int(rows.len() as i64 - refused)),
            ("all_refused", J::Bool(all_refused)),
            (
                "attack_ids",
                J::Arr(attack_ids.into_iter().map(J::str).collect()),
            ),
        ]));
    }
    let refused_total = ordered
        .iter()
        .filter(|r| r.get("refused").and_then(J::as_bool) == Some(true))
        .count() as i64;
    J::obj([
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        (
            "title",
            J::str("Permanent adversarial corpus across reviewer-listed categories"),
        ),
        ("scope", J::str(SCOPE_STATEMENT)),
        ("deterministic", J::Bool(true)),
        ("network", J::str("none")),
        ("repository_state_modified", J::Bool(false)),
        (
            "category_order",
            J::Arr(CATEGORY_ORDER.iter().map(|c| J::str(*c)).collect()),
        ),
        ("categories", J::Arr(categories)),
        (
            "counts",
            J::obj([
                ("total", J::int(ordered.len() as i64)),
                ("refused", J::int(refused_total)),
                ("not_refused", J::int(ordered.len() as i64 - refused_total)),
                ("categories_required", J::int(CATEGORY_ORDER.len() as i64)),
                ("categories_covered", J::int(covered)),
                (
                    "all_categories_covered",
                    J::Bool(covered == CATEGORY_ORDER.len() as i64),
                ),
                ("by_category", J::obj(by_category)),
            ]),
        ),
        (
            "all_refused",
            J::Bool(!ordered.is_empty() && refused_total == ordered.len() as i64),
        ),
        (
            "all_categories_covered",
            J::Bool(covered == CATEGORY_ORDER.len() as i64),
        ),
        ("attacks", J::Arr(ordered)),
    ])
}

pub fn render_json(report: &J) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

fn md_cell(value: &J) -> String {
    value.py_str().replace('|', "\\|").replace('\n', " ")
}

pub fn render_markdown(report: &J) -> String {
    let counts = report.get("counts").cloned().unwrap_or(J::Null);
    let mut lines = vec![
        "# Permanent adversarial corpus across reviewer-listed categories (T11.119.12)".to_string(),
        String::new(),
        format!("- schema: `{}`", report.get("schema").map(J::py_str).unwrap_or_default()),
        format!("- task: `{}`", report.get("task").map(J::py_str).unwrap_or_default()),
        format!(
            "- total attacks: **{}**",
            counts.get("total").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- refused: **{}**",
            counts.get("refused").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- not refused: **{}**",
            counts.get("not_refused").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- required categories: **{}**",
            counts.get("categories_required").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- categories covered: **{}**",
            counts.get("categories_covered").map(J::py_str).unwrap_or_default()
        ),
        format!(
            "- all refused: **{}**",
            if report.get("all_refused").and_then(J::as_bool) == Some(true) { "true" } else { "false" }
        ),
        format!(
            "- all categories covered: **{}**",
            if report.get("all_categories_covered").and_then(J::as_bool) == Some(true) { "true" } else { "false" }
        ),
        format!(
            "- deterministic: **{}**",
            if report.get("deterministic").and_then(J::as_bool) == Some(true) { "true" } else { "false" }
        ),
        format!(
            "- network: **{}**",
            report.get("network").map(J::py_str).unwrap_or_default()
        ),
        String::new(),
        format!("> {}", report.get("scope").map(J::py_str).unwrap_or_default()),
        String::new(),
        "## Category coverage matrix".to_string(),
        String::new(),
        "| category id | reviewer category | attacks | refused | not refused | all refused | attack ids |".to_string(),
        "|---|---|---:|---:|---:|---|---|".to_string(),
    ];
    if let Some(categories) = report.get("categories").and_then(J::as_arr) {
        for category in categories {
            let ids = category
                .get("attack_ids")
                .and_then(J::as_arr)
                .map(|a| {
                    a.iter()
                        .map(|id| format!("`{}`", md_cell(id)))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            lines.push(format!(
                "| `{}` | {} | {} | {} | {} | {} | {ids} |",
                md_cell(category.get("id").unwrap_or(&J::Null)),
                md_cell(category.get("label").unwrap_or(&J::Null)),
                category.get("attacks").map(J::py_str).unwrap_or_default(),
                category.get("refused").map(J::py_str).unwrap_or_default(),
                category
                    .get("not_refused")
                    .map(J::py_str)
                    .unwrap_or_default(),
                if category.get("all_refused").and_then(J::as_bool) == Some(true) {
                    "true"
                } else {
                    "false"
                }
            ));
        }
    }
    lines.extend([
        String::new(),
        "## Attacks".to_string(),
        String::new(),
        "| id | category | target | expected refusal | rc | outcome | refused | evidence sha256 |"
            .to_string(),
        "|---|---|---|---|---:|---|---|---|".to_string(),
    ]);
    if let Some(attacks) = report.get("attacks").and_then(J::as_arr) {
        for row in attacks {
            let rc = match row.get("actual_rc") {
                Some(J::Null) | None => String::new(),
                Some(v) => v.py_str(),
            };
            lines.push(format!(
                "| {} | `{}` | `{}` | {} | {rc} | {} | {} | `{}` |",
                md_cell(row.get("id").unwrap_or(&J::Null)),
                md_cell(row.get("category").unwrap_or(&J::Null)),
                md_cell(row.get("target").unwrap_or(&J::Null)),
                md_cell(row.get("expected_refusal").unwrap_or(&J::Null)),
                md_cell(row.get("actual_outcome").unwrap_or(&J::Null)),
                if row.get("refused").and_then(J::as_bool) == Some(true) {
                    "true"
                } else {
                    "false"
                },
                md_cell(row.get("evidence_sha256").unwrap_or(&J::Null))
            ));
        }
    }
    lines.extend([
        String::new(),
        "## Reproducibility".to_string(),
        String::new(),
        "Generated deterministically by `tools/redteam_corpus.py --write` from".to_string(),
        "temporary fixtures only.  `python3 tools/redteam_corpus.py --check`".to_string(),
        "recomputes the suite and requires byte-identical JSON and Markdown.".to_string(),
        String::new(),
    ]);
    lines.join("\n")
}

fn temp_root() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "tekmerion-redteam-corpus-{}-{nanos}",
        std::process::id()
    ))
}

pub fn run_suite() -> J {
    let tmp = temp_root();
    let _ = fs::create_dir_all(&tmp);
    let attacks = run_attacks(&tmp).unwrap_or_else(|e| {
        eprintln!("redteam_corpus: suite error: {e}");
        Vec::new()
    });
    let _ = fs::remove_dir_all(&tmp);
    build_report(attacks)
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.len() >= 2 && argv[0] == "--alloc-probe" {
        let size: usize = argv[1].parse().unwrap_or(0);
        let mut data: Vec<u8> = Vec::new();
        if data.try_reserve_exact(size).is_err() {
            eprintln!("MemoryError: unable to allocate {size} bytes");
            return 1;
        }
        data.resize(size, 0);
        for page in (0..size).step_by(4096) {
            data[page] = 1;
        }
        println!("allocation-succeeded {}", data.len());
        return 0;
    }
    let mut as_json = false;
    let mut write = false;
    let mut check = false;
    for arg in argv {
        match arg.as_str() {
            "--json" => as_json = true,
            "--write" => write = true,
            "--check" => check = true,
            "-h" | "--help" => {
                println!("usage: redteam_corpus [--json|--write|--check]");
                return 0;
            }
            other => {
                eprintln!("redteam_corpus: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    if write && check {
        eprintln!("redteam_corpus: error: --write and --check are mutually exclusive");
        return 2;
    }
    let report = run_suite();
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    let counts = report.get("counts").cloned().unwrap_or(J::Null);
    let all_refused = report.get("all_refused").and_then(J::as_bool) == Some(true);
    let all_covered = report.get("all_categories_covered").and_then(J::as_bool) == Some(true);
    let ok = all_refused && all_covered;
    if as_json {
        print!("{json_text}");
        return if ok { 0 } else { 1 };
    }
    let root = scc::repo_root();
    if write {
        let json_path = root.join(REPORT_JSON_REL);
        let md_path = root.join(REPORT_MD_REL);
        if let Some(parent) = json_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&json_path, &json_text);
        let _ = fs::write(&md_path, &md_text);
        println!(
            "redteam_corpus: wrote {} ({} bytes) and {} ({} bytes) attacks={} refused={} not_refused={} categories={}/{} all_refused={} all_categories_covered={}",
            REPORT_JSON_REL,
            json_text.len(),
            REPORT_MD_REL,
            md_text.len(),
            counts.get("total").map(J::py_str).unwrap_or_default(),
            counts.get("refused").map(J::py_str).unwrap_or_default(),
            counts.get("not_refused").map(J::py_str).unwrap_or_default(),
            counts.get("categories_covered").map(J::py_str).unwrap_or_default(),
            counts.get("categories_required").map(J::py_str).unwrap_or_default(),
            if all_refused { "true" } else { "false" },
            if all_covered { "true" } else { "false" }
        );
        return if ok { 0 } else { 1 };
    }
    if check {
        let mut problems = Vec::new();
        let json_path = root.join(REPORT_JSON_REL);
        let md_path = root.join(REPORT_MD_REL);
        let json_ok = fs::read_to_string(&json_path)
            .map(|t| t == json_text)
            .unwrap_or(false);
        let md_ok = fs::read_to_string(&md_path)
            .map(|t| t == md_text)
            .unwrap_or(false);
        if !json_ok {
            problems.push(REPORT_JSON_REL);
        }
        if !md_ok {
            problems.push(REPORT_MD_REL);
        }
        if !problems.is_empty() {
            println!(
                "redteam_corpus: check=FAILED mismatch={}",
                problems.join(",")
            );
            return 1;
        }
        println!(
            "redteam_corpus: OK attacks={} refused={} not_refused={} categories={}/{} all_refused={} all_categories_covered={} json={} md={}",
            counts.get("total").map(J::py_str).unwrap_or_default(),
            counts.get("refused").map(J::py_str).unwrap_or_default(),
            counts.get("not_refused").map(J::py_str).unwrap_or_default(),
            counts.get("categories_covered").map(J::py_str).unwrap_or_default(),
            counts.get("categories_required").map(J::py_str).unwrap_or_default(),
            if all_refused { "true" } else { "false" },
            if all_covered { "true" } else { "false" },
            REPORT_JSON_REL,
            REPORT_MD_REL
        );
        return if ok { 0 } else { 1 };
    }
    println!(
        "redteam_corpus: attacks={} refused={} not_refused={} categories={}/{} all_refused={} all_categories_covered={}",
        counts.get("total").map(J::py_str).unwrap_or_default(),
        counts.get("refused").map(J::py_str).unwrap_or_default(),
        counts.get("not_refused").map(J::py_str).unwrap_or_default(),
        counts.get("categories_covered").map(J::py_str).unwrap_or_default(),
        counts.get("categories_required").map(J::py_str).unwrap_or_default(),
        if all_refused { "true" } else { "false" },
        if all_covered { "true" } else { "false" }
    );
    if !ok {
        if let Some(attacks) = report.get("attacks").and_then(J::as_arr) {
            for row in attacks {
                if row.get("refused").and_then(J::as_bool) != Some(true) {
                    eprintln!(
                        "  NOT REFUSED {} rc={} outcome={} evidence={}",
                        row.get("id").map(J::py_str).unwrap_or_default(),
                        row.get("actual_rc")
                            .map(J::py_str)
                            .unwrap_or_else(|| "None".to_string()),
                        row.get("actual_outcome").map(J::py_str).unwrap_or_default(),
                        row.get("evidence_excerpt")
                            .map(J::py_str)
                            .unwrap_or_default()
                    );
                }
            }
        }
    }
    if ok {
        0
    } else {
        1
    }
}

#[allow(dead_code)]
fn _unused_imports() {
    let _ = answer_self_containment::query_symbols;
    let _ = claim_assessment::RoleResult {
        role: String::new(),
        kind: String::new(),
        path: String::new(),
        expected_sha256: String::new(),
        state: String::new(),
        detail: String::new(),
        observed_sha256: String::new(),
        supported_transitions: Vec::new(),
        declared_transition: String::new(),
        capability: String::new(),
        refutes: false,
        extra: BTreeMap::new(),
    };
    let _ = sealed_capture_binding::extract;
    let _ = sealed_clean_image::audit_image;
    let _ = sealed_preflight::run_cli;
    let _ = write_json_file;
    let _ = eu::text_sha256("x");
    let _ = gov_util::py_repr("");
}
