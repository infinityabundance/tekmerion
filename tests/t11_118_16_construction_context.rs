//! T11.118.16 tests: shared typed construction context, fail-closed cache
//! capabilities, consumer integration (product-lattice adapter, adaptive exact
//! solver, standalone tools) and the fresh-implementation production-entrypoint
//! demonstration.
//!
//! All inputs are committed fixtures; no HOL kernel run, reserve spend or
//! Python invocation occurs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tekmerion::tools::arith_derive::{
    solve_complete, solve_complete_in_context, BasePoly, LinearEquation, MontOperation, Quantity,
    SearchBudget, SolveStatus,
};
use tekmerion::tools::construction_context::{
    CacheCapability, CanonicalSemantics, ConstructionContext, ContextRefusal, KnowledgeMode,
    PermittedCacheCapabilities, ResidualStatus,
};
use tekmerion::tools::product_lattice_wiring as wiring;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sha256;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_dir() -> PathBuf {
    repo_root().join("tests/fixtures/t11_118_16/arm")
}

fn jint(value: &J, key: &str) -> i64 {
    value
        .get(key)
        .and_then(J::as_i64)
        .unwrap_or_else(|| panic!("missing integer field {key}"))
}

fn run_emit(base: &Path, args: &[String]) -> std::process::Output {
    Command::new(base)
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("run emit")
}

fn emit_args(object: &str, query: &str, extra: &[&str]) -> Vec<String> {
    let dir = fixture_dir();
    let mut args = vec![
        "--task".to_string(),
        "arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT".to_string(),
        "--query".to_string(),
        dir.join(query).to_string_lossy().to_string(),
        "--object".to_string(),
        dir.join(object).to_string_lossy().to_string(),
        "--theorem".to_string(),
        "BIGNUM_MONTMUL_P521_ALT_CORRECT".to_string(),
        "--dev-object-root".to_string(),
        dir.to_string_lossy().to_string(),
        "--plan-only".to_string(),
    ];
    for item in extra {
        args.push((*item).to_string());
    }
    args
}

#[test]
fn context_owns_typed_state_with_deterministic_serialisation() {
    let mut a = ConstructionContext::new(
        KnowledgeMode::Production,
        PermittedCacheCapabilities::from_capabilities(&[
            CacheCapability::ProductLatticeRecognition,
            CacheCapability::AdaptiveExactSolve,
        ]),
    );
    a.record_semantics("semantics.kind", "typed-test").unwrap();
    a.record_exact_int("workspace.width", 64).unwrap();
    a.exact_workspace_mut()
        .insert_rational("workspace.ratio", 6, -8)
        .unwrap();
    a.record_dependency("input", "fixture", "digest-in", &[])
        .unwrap();
    a.record_dependency("output", "result", "digest-out", &["input"])
        .unwrap();
    a.open_residual("r1", "obligation", "open").unwrap();
    a.discharge_residual("r1", "ok").unwrap();
    let grant = a
        .require_capability(CacheCapability::AdaptiveExactSolve, "test")
        .unwrap();
    assert_eq!(grant.capability(), CacheCapability::AdaptiveExactSolve);
    assert_eq!(grant.consumer(), "test");

    let summary = a.summary();
    assert_eq!(summary.mode, KnowledgeMode::Production);
    assert_eq!(summary.semantics_entries, 1);
    assert_eq!(summary.workspace_entries, 2);
    assert_eq!(summary.dependency_nodes, 2);
    assert_eq!(summary.dependency_edges, 1);
    assert_eq!(summary.residual_discharged, 1);
    assert_eq!(summary.grants, 1);
    assert_eq!(summary.digest.len(), 64);
    assert_eq!(
        a.dependency_graph().topological_order(),
        vec!["input".to_string(), "output".to_string()]
    );
    assert_eq!(a.exact_workspace().get_int("workspace.width").unwrap(), 64);
    assert_eq!(
        a.exact_workspace().get("workspace.ratio").unwrap().render(),
        "rational:-3/4"
    );

    let mut b = ConstructionContext::new(
        KnowledgeMode::Production,
        PermittedCacheCapabilities::from_capabilities(&[
            CacheCapability::ProductLatticeRecognition,
            CacheCapability::AdaptiveExactSolve,
        ]),
    );
    b.record_semantics("semantics.kind", "typed-test").unwrap();
    b.record_exact_int("workspace.width", 64).unwrap();
    b.exact_workspace_mut()
        .insert_rational("workspace.ratio", 6, -8)
        .unwrap();
    b.record_dependency("input", "fixture", "digest-in", &[])
        .unwrap();
    b.record_dependency("output", "result", "digest-out", &["input"])
        .unwrap();
    b.open_residual("r1", "obligation", "open").unwrap();
    b.discharge_residual("r1", "ok").unwrap();
    b.require_capability(CacheCapability::AdaptiveExactSolve, "test")
        .unwrap();
    assert_eq!(a.to_canonical_json(), b.to_canonical_json());
    assert_eq!(a.digest(), b.digest());

    // Conflicting re-registrations fail closed.
    assert_eq!(
        a.record_semantics("semantics.kind", "other")
            .unwrap_err()
            .code(),
        "ConstructionSemanticConflict"
    );
    assert_eq!(
        a.record_exact_int("workspace.width", 32)
            .unwrap_err()
            .code(),
        "ConstructionWorkspaceConflict"
    );
    assert_eq!(
        a.record_dependency("output", "result", "different", &["input"])
            .unwrap_err()
            .code(),
        "ConstructionDependencyConflict"
    );
    assert_eq!(
        a.record_dependency("orphan", "result", "d", &["missing"])
            .unwrap_err()
            .code(),
        "ConstructionMissingDependency"
    );
    assert_eq!(
        a.open_residual("r1", "obligation", "again")
            .unwrap_err()
            .code(),
        "ConstructionDuplicateResidual"
    );
    assert_eq!(
        a.discharge_residual("missing", "x").unwrap_err().code(),
        "ConstructionMissingResidual"
    );
    assert_eq!(
        a.discharge_residual("r1", "again").unwrap_err().code(),
        "ConstructionResidualStateConflict"
    );
    assert_eq!(
        a.residual_state().get("r1").unwrap().status,
        ResidualStatus::Discharged
    );

    // Empty capability set refuses every consumer capability with a typed code.
    let mut denied = ConstructionContext::development_with(&[]);
    for capability in CacheCapability::ALL {
        let refusal = denied
            .require_capability(*capability, "test-consumer")
            .unwrap_err();
        assert_eq!(refusal.code(), "ConstructionCapabilityRefused");
        assert!(matches!(
            refusal,
            ContextRefusal::CapabilityNotPermitted { .. }
        ));
    }
    assert!(denied.grants().is_empty());
    assert_eq!(
        CanonicalSemantics::new(KnowledgeMode::Development)
            .register("k", "v")
            .unwrap(),
        ()
    );
}

#[test]
fn product_lattice_consumer_records_context_and_refuses_without_capability() {
    let root = repo_root();
    let fixture = root.join("research/dev-corpus/product-lattice/schoolbook_arm_n3.S");
    let recognition = tekmerion::tools::arith_derive::recognize_product_lattice_file(&fixture)
        .expect("fixture recognized");
    let operation = recognition.mont_operation();
    let contract = operation.preset_contract();

    let mut context =
        ConstructionContext::development_with(&[CacheCapability::ProductLatticeRecognition]);
    let construction = recognition
        .build_construction_in_context(&mut context, operation, contract)
        .expect("permitted context lowers");
    assert_eq!(construction.operation, MontOperation::MontMul);
    let summary = context.summary();
    assert_eq!(summary.dependency_nodes, 3);
    assert_eq!(summary.dependency_edges, 2);
    assert_eq!(summary.residual_open, 0);
    assert_eq!(summary.residual_discharged, 4);
    assert_eq!(summary.residual_residual, 0);
    assert!(summary.semantics_entries >= 12);
    assert!(summary.workspace_entries >= 7);
    assert_eq!(summary.capabilities, vec!["product-lattice-recognition"]);
    assert_eq!(summary.grants, 1);
    assert!(summary.digest.len() == 64);

    // Same construction and context digest as a second run over the same input.
    let mut again =
        ConstructionContext::development_with(&[CacheCapability::ProductLatticeRecognition]);
    let second = recognition
        .build_construction_in_context(&mut again, operation, contract)
        .expect("repeat context lowers");
    assert_eq!(construction, second);
    assert_eq!(context.digest(), again.digest());
    assert_eq!(
        context.canonical_semantics().fingerprint(),
        again.canonical_semantics().fingerprint()
    );
    assert_eq!(
        context.exact_workspace().fingerprint(),
        again.exact_workspace().fingerprint()
    );

    // Fail closed: a context without the capability does not lower and records nothing.
    let mut denied = ConstructionContext::development_with(&[]);
    let refusal = recognition
        .build_construction_in_context(&mut denied, operation, contract)
        .expect_err("capability must be refused");
    assert_eq!(refusal.code, "ConstructionCapabilityRefused");
    assert_eq!(denied.summary().dependency_nodes, 0);
    assert_eq!(denied.summary().residual_open, 0);
    assert!(denied.canonical_semantics().is_empty());
    assert!(denied.exact_workspace().is_empty());

    // The existing convenience constructor routes through the same context:
    // same construction result and refusal shape.
    let direct = recognition
        .build_construction_for(operation, contract)
        .expect("direct construction");
    assert_eq!(direct, construction);
}

#[test]
fn adaptive_exact_solver_consumer_records_context_and_refuses_without_capability() {
    let q = |name: &str| Quantity::value(name);
    let two_term = |a: &str, ca: i64, b: &str, cb: i64| {
        let mut equation = LinearEquation::zero();
        equation.add_term(q(a), BasePoly::constant(ca));
        equation.add_term(q(b), BasePoly::constant(cb));
        equation
    };
    let single = |name: &str, coefficient: i64| {
        let mut equation = LinearEquation::zero();
        equation.add_term(q(name), BasePoly::constant(coefficient));
        equation
    };
    // Documented counterexample: greedy fails, fraction-free finds 1*(2a+b)+(-1)*a.
    let columns = vec![two_term("a", 2, "b", 1), single("a", 1)];
    let target = two_term("a", 1, "b", 1);
    let budget = SearchBudget::unlimited();
    let baseline = solve_complete(&target, &columns, &budget);
    assert_eq!(baseline.status, SolveStatus::Solved);

    let mut context = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
    let in_context = solve_complete_in_context(&mut context, &target, &columns, &budget)
        .expect("permitted context solves");
    assert_eq!(in_context, baseline);
    let summary = context.summary();
    assert_eq!(summary.dependency_nodes, 3);
    assert_eq!(summary.dependency_edges, 2);
    assert_eq!(summary.residual_discharged, 1);
    assert_eq!(summary.residual_residual, 0);
    assert_eq!(summary.capabilities, vec!["adaptive-exact-solve"]);
    assert!(summary.digest.len() == 64);

    // Unsupported shape leaves a residual, not a discharged obligation.
    let unsupported_columns = vec![single("a", 2)];
    let unsupported_target = single("a", 1);
    let unsupported = solve_complete_in_context(
        &mut context,
        &unsupported_target,
        &unsupported_columns,
        &budget,
    )
    .expect("permitted context returns a report");
    assert_eq!(unsupported.status, SolveStatus::UnsupportedAlgebraicShape);
    let summary = context.summary();
    assert_eq!(summary.residual_discharged, 1);
    assert_eq!(summary.residual_residual, 1);

    let mut denied = ConstructionContext::development_with(&[]);
    let refusal = solve_complete_in_context(&mut denied, &target, &columns, &budget)
        .expect_err("capability must be refused");
    assert_eq!(refusal.code(), "ConstructionCapabilityRefused");
    assert!(denied.residual_state().entries().is_empty());
    assert_eq!(denied.summary().dependency_nodes, 0);
}

#[test]
fn standalone_tools_consume_the_shared_context() {
    let root = repo_root();
    let temp = std::env::temp_dir().join(format!("tek-t11-118-16-{}", std::process::id()));
    fs::create_dir_all(&temp).expect("temp dir");
    for (name, source) in [
        ("sparse_linear_cert", "tools/sparse_linear_cert.rs"),
        ("incremental_dsfb", "tools/incremental_dsfb.rs"),
    ] {
        let out = temp.join(format!("{name}_test"));
        let compile = Command::new("rustc")
            .args([
                "--edition",
                "2021",
                "--test",
                &root.join(source).to_string_lossy(),
                "-o",
                &out.to_string_lossy(),
            ])
            .current_dir(&root)
            .output()
            .expect("run rustc");
        assert!(
            compile.status.success(),
            "rustc failed for {source}: {}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let run = Command::new(&out)
            .args([
                "--exact",
                "tests::construction_context_consumer_records_state_and_refuses_missing_capability",
            ])
            .current_dir(&root)
            .output()
            .expect("run tool test");
        let stdout = String::from_utf8_lossy(&run.stdout);
        assert!(
            run.status.success() && stdout.contains("1 passed"),
            "{name} context consumer test failed: rc={:?} stdout={stdout} stderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stderr)
        );
    }
    let _ = fs::remove_dir_all(&temp);
}

fn measurement_line() -> String {
    let root = repo_root();
    let report = wiring::build_report(&root, Path::new(wiring::DEFAULT_FIXTURE_ROOT))
        .expect("product-lattice wiring report");
    let counts = report.get("counts").unwrap();
    let totals = report.get("context_totals").unwrap();
    let fixtures = jint(counts, "fixtures");
    let recognized = jint(counts, "recognized");
    let refused = jint(counts, "refused");
    let wired = jint(counts, "wired");
    let nodes = jint(totals, "dependency_nodes");
    let edges = jint(totals, "dependency_edges");
    let semantics = jint(totals, "semantics_entries");
    let workspace = jint(totals, "workspace_entries");
    let discharged = jint(totals, "residual_discharged");
    let json_bytes = jint(totals, "canonical_json_bytes");
    let context_bytes_per_wired = if wired > 0 { json_bytes / wired } else { 0 };

    let dir = fixture_dir();
    let object_bytes = fs::read(dir.join("bignum_montmul_p521_alt.o")).unwrap();
    let refused_bytes = fs::read(dir.join("bignum_montmul_p521_nostore.o")).unwrap();
    let query_bytes = fs::read(dir.join("query_montmul_p521_alt.txt")).unwrap();
    let bin = env!("CARGO_BIN_EXE_emit");
    let accepted = run_emit(
        Path::new(bin),
        &emit_args(
            "bignum_montmul_p521_alt.o",
            "query_montmul_p521_alt.txt",
            &["--lattice-preflight"],
        ),
    );
    assert!(
        accepted.status.success(),
        "fresh accepted implementation failed: {}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let stdout = String::from_utf8_lossy(&accepted.stdout).to_string();
    let line = stdout
        .lines()
        .find(|line| line.starts_with("LATTICE_PREFLIGHT "))
        .unwrap_or_else(|| panic!("missing LATTICE_PREFLIGHT in {stdout}"));
    assert!(line.contains("task=arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT"));
    assert!(line.contains("op=montmul"));
    assert!(line.contains("basis=decoded-plan"));
    assert!(line.contains("lattice_kind=rectangular"));
    assert!(line.contains("sizes=9,9"));
    assert!(line.contains("obligations=guarded,canonical,bounds,correction"));
    assert!(line.contains("local_ir=true"));
    assert!(line.contains("quotient_ir=true"));
    assert!(line.contains("correction_branches=2"));
    assert!(line.contains("context_nodes=3"));
    assert!(line.contains("context_edges=2"));
    assert!(line.contains("context_residual_open=0"));
    assert!(line.contains("context_residual_discharged=4"));
    assert!(line.contains("context_capabilities=product-lattice-recognition"));
    let digest_token = line
        .split_whitespace()
        .find(|token| token.starts_with("context_digest="))
        .expect("context digest token");
    let context_digest = digest_token.trim_start_matches("context_digest=");
    assert_eq!(context_digest.len(), 64);
    let context_bytes_token = line
        .split_whitespace()
        .find(|token| token.starts_with("context_bytes="))
        .expect("context bytes token");
    let fresh_context_bytes = context_bytes_token
        .trim_start_matches("context_bytes=")
        .parse::<i64>()
        .unwrap();

    let refused_run = run_emit(
        Path::new(bin),
        &emit_args(
            "bignum_montmul_p521_nostore.o",
            "query_montmul_p521_nostore.txt",
            &["--lattice-preflight"],
        ),
    );
    assert!(
        !refused_run.status.success(),
        "fresh defective implementation must refuse"
    );
    let refusal_out = format!(
        "{}{}",
        String::from_utf8_lossy(&refused_run.stdout),
        String::from_utf8_lossy(&refused_run.stderr)
    );
    assert!(
        refusal_out.contains("REFUSED by structure")
            && refusal_out.contains("reason=montgomery-no-result-store"),
        "unexpected refusal: {refusal_out}"
    );

    // Additivity: without the flag, the accepted route output is unchanged
    // except for the LATTICE_PREFLIGHT line.
    let plain = run_emit(
        Path::new(bin),
        &emit_args(
            "bignum_montmul_p521_alt.o",
            "query_montmul_p521_alt.txt",
            &[],
        ),
    );
    assert!(plain.status.success());
    let plain_stdout = String::from_utf8_lossy(&plain.stdout).to_string();
    let filtered: Vec<&str> = stdout
        .lines()
        .filter(|line| !line.starts_with("LATTICE_PREFLIGHT "))
        .collect();
    assert_eq!(filtered.join("\n"), plain_stdout.trim_end());

    let measurement = format!(
        "{{\"schema\":\"tekmerion.construction-context-measurement/v1\",\"task\":\"T11.118.16\",\"product_lattice\":{{\"fixtures\":{fixtures},\"recognized\":{recognized},\"refused\":{refused},\"wired\":{wired},\"context_nodes\":{nodes},\"context_edges\":{edges},\"context_semantics_entries\":{semantics},\"context_workspace_entries\":{workspace},\"context_residual_discharged\":{discharged},\"context_canonical_json_bytes\":{json_bytes},\"context_canonical_json_bytes_per_wired\":{context_bytes_per_wired}}},\"fresh_implementation\":{{\"accepted\":1,\"refused\":1,\"object_sha256\":\"{}\",\"query_sha256\":\"{}\",\"refused_object_sha256\":\"{}\",\"refused_query_sha256\":\"{}\",\"accepted_context_digest\":\"{}\",\"accepted_context_bytes\":{fresh_context_bytes},\"refused_reason\":\"montgomery-no-result-store\"}}}}",
        sha256::hex(&object_bytes),
        sha256::hex(&query_bytes),
        sha256::hex(&refused_bytes),
        sha256::hex(&query_bytes),
        context_digest,
    );
    measurement
}

#[test]
fn production_entrypoint_accepts_fresh_implementation_and_types_fresh_refusal() {
    let measurement = measurement_line();
    println!("T11_118_16_MEASUREMENT {measurement}");
    assert!(measurement.contains("\"accepted\":1"));
    assert!(measurement.contains("\"refused\":1"));
    assert!(measurement.contains("\"fixtures\":23"));
    assert!(measurement.contains("\"recognized\":9"));
    assert!(measurement.contains("\"refused\":14"));
    assert!(measurement.contains("\"wired\":9"));
    assert!(measurement.contains("\"refused_reason\":\"montgomery-no-result-store\""));
}
