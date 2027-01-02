//! T11.118.19 — production convergence checks.
//!
//! Concrete integration/measurement checks for the XCII.739–746 convergence
//! priorities: adaptive exact solver wired through the shared construction
//! context in arithmetic generation, sealed acceleration policy compliance and
//! cold/warm semantic equivalence, executable G3 acceptance-path coverage,
//! certified DSFB candidate generation from admissible semantics, full modular
//! cmul production task routing, the integrated compile-memory layout policy
//! measurement, a real machine-code lifecycle benchmark, and the explicit
//! protected-evaluation/coverage blockers.  No protected path is probed, no
//! reserve spend or kernel verdict is claimed.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use tekmerion::tools::acceleration_policy as ap;
use tekmerion::tools::arith_derive::{
    accumulator_certificate_in_context, accumulator_solve_report_in_context, compose_body,
    compose_outer, decoded_madd_relations, generate_candidates_from_semantics, sum_over_bound,
    AccumulatorComponent, Arch, BasePoly, BodyComposition, Fraction, LinearEquation, LinearForm,
    LoopBound, MachineSemantics, OuterLoopContract, Quantity, RelationshipCandidate, SolvePath,
    SolveStatus, SuppliedNonnegativityWitness, VerificationEvidence, VerificationOutcome,
};
use tekmerion::tools::checker_refinement;
use tekmerion::tools::constraint_propagation as cp;
use tekmerion::tools::construction_context::{CacheCapability, ConstructionContext};
use tekmerion::tools::derive;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit;
use tekmerion::tools::guard;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::py_json::J;
use tekmerion::tools::schema_validate;
use tekmerion::tools::sha256;
use tekmerion::tools::tomont_memory_diagnosis as tmd;

// ---------------------------------------------------------------------------
// Counting allocator for the real machine-code lifecycle benchmark
// ---------------------------------------------------------------------------

struct CountingAlloc;

static ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
static DEALLOC_COUNT: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        DEALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        System.alloc_zeroed(layout)
    }
}

#[global_allocator]
static GLOBAL_ALLOC: CountingAlloc = CountingAlloc;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-118-19-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn vmhwm_kb() -> Option<u64> {
    let text = fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

fn reset_alloc_counters() {
    ALLOC_COUNT.store(0, Ordering::Relaxed);
    ALLOC_BYTES.store(0, Ordering::Relaxed);
    DEALLOC_COUNT.store(0, Ordering::Relaxed);
}

fn alloc_counts() -> (u64, u64, u64) {
    (
        ALLOC_COUNT.load(Ordering::Relaxed),
        ALLOC_BYTES.load(Ordering::Relaxed),
        DEALLOC_COUNT.load(Ordering::Relaxed),
    )
}

// ---------------------------------------------------------------------------
// 1. Adaptive exact solver integrated into actual arithmetic generation
// ---------------------------------------------------------------------------

fn madd_slice() -> Vec<derive::Step> {
    let text = "\
0000000000000000 <bignum_madd>:\n\
   0: cbz x0, 0x90 <Lbignum_madd_end>\n\
   4: mov x6, xzr\n\
   8: mov x7, xzr\n\
   c: mov x9, xzr\n\
  10: ldr x8, [x1, x9, lsl #3]\n\
  14: adds x6, x6, x8\n\
  18: adcs x7, x7, xzr\n\
  1c: adc x8, xzr, xzr\n\
  20: add x11, x9, #0x1\n\
  24: cmp x11, x2\n\
  28: csel x12, x11, x2, lo\n\
  2c: subs x11, x11, x4\n\
  30: csel x11, x11, xzr, hs\n\
  34: subs x10, x12, x11\n\
  38: b.ls 0x74 <Lbignum_madd_innerend>\n\
  3c: lsl x14, x11, #3\n\
  40: add x14, x14, x3\n\
  44: sub x15, x9, x12\n\
  48: lsl x15, x15, #3\n\
  4c: add x15, x15, x5\n\
  50: ldr x11, [x14], #0x8\n\
  54: ldr x12, [x15, x10, lsl #3]\n\
  58: mul x13, x11, x12\n\
  5c: umulh x11, x11, x12\n\
  60: adds x6, x6, x13\n\
  64: adcs x7, x7, x11\n\
  68: adc x8, x8, xzr\n\
  6c: subs x10, x10, #0x1\n\
  70: b.ne 0x50 <Lbignum_madd_innerloop>\n\
  74: str x6, [x1, x9, lsl #3]\n\
  78: mov x6, x7\n\
  7c: mov x7, x8\n\
  80: add x9, x9, #0x1\n\
  84: cmp x9, x0\n\
  88: b.lo 0x10 <Lbignum_madd_outerloop>\n\
  8c: mov x0, x6\n\
  90: ret\n";
    parse_disassembly(text)
}

fn decoded_madd_chain() -> (
    tekmerion::tools::arith_derive::Summation,
    tekmerion::tools::arith_derive::OuterComposition,
) {
    let steps = madd_slice();
    let inner: Vec<derive::Step> = steps
        .iter()
        .filter(|step| (0x50..0x6c).contains(&step.address))
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("madd inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded(&steps, "arm", "x10", "N")
        .expect("decoded inner counter bounds the inner loop");
    let summation = sum_over_bound(&composed.relation, &bound).expect("inner recurrence sums");
    let contract = OuterLoopContract::from_decoded(&steps, "arm", "x9", "x10", "P", "N")
        .expect("outer contract is decoded from the CFG");
    let outer = compose_outer(&summation, &contract).expect("inner summary composes");
    (summation, outer)
}

#[test]
fn adaptive_solver_is_wired_into_arithmetic_generation_through_the_shared_context() {
    let (summation, outer) = decoded_madd_chain();
    let relations =
        decoded_madd_relations(&outer, &summation).expect("decoded madd relations exist");
    let mut context = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
    let certificate = accumulator_certificate_in_context(&mut context, &relations)
        .expect("production arithmetic generation accepts the decoded madd relations");
    assert_eq!(
        certificate.coefficients,
        vec![
            BasePoly::constant(1),
            BasePoly::constant(1),
            BasePoly::constant(-1)
        ]
    );
    certificate
        .check()
        .expect("accumulator combination replays");
    assert_eq!(certificate.report.status, SolveStatus::Solved);
    let summary = context.summary();
    println!(
        "T11_118_19_ADAPTIVE path={:?} semantics_entries={} workspace_entries={} dependency_nodes={} dependency_edges={} residual_discharged={} residual_open={} residual_residual={} digest={}",
        certificate.report.path,
        summary.semantics_entries,
        summary.workspace_entries,
        summary.dependency_nodes,
        summary.dependency_edges,
        summary.residual_discharged,
        summary.residual_open,
        summary.residual_residual,
        summary.digest
    );
    assert_eq!(summary.residual_open, 0);
    assert_eq!(summary.residual_residual, 0);
    assert!(summary.residual_discharged >= 2);
    assert!(summary.dependency_nodes >= 4);
    assert!(summary.dependency_edges >= 1);
    assert!(summary.semantics_entries >= 5);
    let semantics = context.canonical_semantics().entries();
    assert!(semantics.contains_key("accumulator.solve.path"));
    assert!(semantics
        .keys()
        .any(|key| key.starts_with("accumulator.relations:")));
    assert!(semantics
        .keys()
        .any(|key| key.starts_with("accumulator.result:")));

    // Force the adaptive exact solver fallback (a Z[B] coefficient is outside
    // the rational linear fragment) and require its context records and
    // residual discharge in the same production context.
    let mut column = LinearEquation::zero();
    column.add_term(Quantity::value("x"), BasePoly::base_pow(1));
    let target = column.clone();
    let components = vec![AccumulatorComponent {
        label: "weighted".to_string(),
        equation: column,
    }];
    let mut fallback =
        ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
    let report = accumulator_solve_report_in_context(&mut fallback, &components, &target)
        .expect("the adaptive exact solver fallback solves the weighted system");
    assert_eq!(report.status, SolveStatus::Solved);
    assert_ne!(report.path, SolvePath::LinearCertificate);
    assert_eq!(
        fallback.canonical_semantics().get("accumulator.solve.path"),
        Some("solve-complete-fallback")
    );
    let fallback_summary = fallback.summary();
    assert_eq!(fallback_summary.residual_open, 0);
    assert_eq!(fallback_summary.residual_residual, 0);
    assert!(fallback
        .canonical_semantics()
        .entries()
        .keys()
        .any(|key| key.starts_with("solve.result:")));
    assert!(fallback
        .exact_workspace()
        .entries()
        .keys()
        .any(|key| key.starts_with("solve.steps:")));

    // Fail closed when the context does not permit the adaptive solver.
    let mut denied = ConstructionContext::development_with(&[]);
    let refusal = accumulator_solve_report_in_context(&mut denied, &components, &target)
        .expect_err("missing capability must refuse");
    assert_eq!(refusal.code(), "ConstructionCapabilityRefused");
    assert!(denied.residual_state().entries().is_empty());
    assert_eq!(denied.summary().dependency_nodes, 0);
}

// ---------------------------------------------------------------------------
// 2. Sealed acceleration policy compliance + cold/warm equivalence
// ---------------------------------------------------------------------------

#[test]
fn sealed_acceleration_firing_control_checks_policy_and_cold_warm_equivalence() {
    let root = repo_root();
    let temp = temp_dir("firing");
    let report = ap::run_firing_control(&root, &temp, "sealed", None)
        .expect("committed policy permits the sealed firing control");
    assert_eq!(
        report.get("schema").and_then(J::as_str),
        Some(ap::FIRING_SCHEMA)
    );
    assert_eq!(
        report.get("policy_compliant").and_then(J::as_bool),
        Some(true)
    );
    let policy_sha = report
        .get("policy_sha256")
        .and_then(J::as_str)
        .expect("policy digest");
    assert_eq!(policy_sha.len(), 64);
    let cold_warm = report
        .get("cold_warm_equivalence")
        .expect("cold/warm summary");
    assert_eq!(cold_warm.get("rows").and_then(J::as_i64), Some(2));
    assert_eq!(
        cold_warm
            .get("cached_equals_uncached_rows")
            .and_then(J::as_i64),
        Some(2)
    );
    assert_eq!(
        cold_warm
            .get("all_cold_warm_semantically_equal")
            .and_then(J::as_bool),
        Some(true)
    );
    let summary = report.get("summary").unwrap();
    assert_eq!(
        summary.get("verdict_identical").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        summary.get("policy_compliant").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        summary
            .get("cold_warm_semantically_equivalent")
            .and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        summary.get("matches_committed_report").and_then(J::as_bool),
        Some(true)
    );
    for row in report.get("rows").and_then(J::as_arr).unwrap() {
        assert_eq!(row.get("verdict").and_then(J::as_str), Some("identical"));
        assert_eq!(
            row.get("cached_equals_uncached").and_then(J::as_bool),
            Some(true)
        );
        assert_eq!(
            row.get("cached_replay_equals_uncached")
                .and_then(J::as_bool),
            Some(true)
        );
    }
    let _ = fs::remove_dir_all(&temp);

    // A root without the committed policy fails closed before any simulation.
    let empty = temp_dir("firing-no-policy");
    let refusal = ap::run_firing_control(&empty, &empty.join("work"), "sealed", None)
        .expect_err("missing acceleration policy must refuse");
    assert_eq!(refusal.reason, "policy-missing");
    let _ = fs::remove_dir_all(&empty);
}

// ---------------------------------------------------------------------------
// 3. Executable soundness G3 coverage for new acceptance paths
// ---------------------------------------------------------------------------

#[test]
fn g3_executable_acceptance_path_obligations_all_pass() {
    let report = checker_refinement::build_report().expect("refinement report");
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.checker-refinement.v1.json"),
        &report,
    )
    .expect("refinement report schema");
    let coverage = report
        .get("g3_acceptance_coverage")
        .expect("g3 acceptance coverage section");
    assert_eq!(
        coverage.get_str("schema"),
        Some("tekmerion.g3-acceptance-coverage/v1")
    );
    assert_eq!(coverage.get_bool("all_passed"), Some(true));
    let count = coverage.get_u64("count").expect("count");
    let passed = coverage.get_u64("passed").expect("passed");
    assert_eq!(count, passed);
    assert!(count >= 10, "expected at least 10 obligations, got {count}");
    println!(
        "T11_118_19_G3 count={} passed={} all_passed={} formal_refinement_status={}",
        count,
        passed,
        coverage.get_bool("all_passed").unwrap_or(false),
        coverage
            .get_str("formal_refinement_status")
            .unwrap_or("unknown")
    );
    let obligations = coverage.get_array("obligations").expect("obligation list");
    let mut ids: Vec<&str> = obligations
        .iter()
        .filter_map(|entry| entry.get_str("obligation_id"))
        .collect();
    ids.sort_unstable();
    for required in [
        "G3.ACC.01",
        "G3.ACC.02",
        "G3.LIN.01",
        "G3.LIN.02",
        "G3.DSFB.01",
        "G3.DSFB.02",
        "G3.COMPACT.01",
        "G3.COMPACT.02",
        "G3.CMUL.01",
        "G3.CMUL.02",
    ] {
        assert!(ids.contains(&required), "missing obligation {required}");
    }
    for entry in obligations {
        assert_eq!(
            entry.get_bool("passed"),
            Some(true),
            "{}",
            json::encode(entry)
        );
    }
    // The formal refinement proof remains explicitly open; executable
    // obligations do not close G3.
    assert_eq!(coverage.get_str("formal_refinement_status"), Some("open"));
    assert_eq!(
        report
            .get("formal_proof_blocker")
            .and_then(|b| b.get_str("status")),
        Some("open")
    );
}

// ---------------------------------------------------------------------------
// 4. Certified DSFB candidate generation from admissible semantics
// ---------------------------------------------------------------------------

#[test]
fn dsfb_candidates_generated_from_admissible_semantics_are_certified() {
    let x_y = LinearForm::zero()
        .with_atom("x", Fraction::one())
        .with_atom("y", Fraction::from_i64(-1));
    let y_z = LinearForm::zero()
        .with_atom("y", Fraction::one())
        .with_atom("z", Fraction::from_i64(-1));
    let carry = LinearForm::zero()
        .with_atom("a", Fraction::one())
        .with_atom("b", Fraction::one())
        .with_constant(Fraction::from_i64(-15));
    let congruence = LinearForm::zero()
        .with_atom("m", Fraction::one())
        .with_atom("n", Fraction::from_i64(-1))
        .with_atom("q", Fraction::from_i64(-11));
    let unit = LinearForm::zero().with_atom("w", Fraction::one());
    let unrepresentable = LinearForm::zero()
        .with_atom("u", Fraction::one())
        .with_atom("v", Fraction::one())
        .with_atom("r", Fraction::one())
        .with_atom("t", Fraction::one());
    let semantics = MachineSemantics::new(vec![
        x_y.clone(),
        y_z.clone(),
        carry,
        congruence,
        unit,
        unrepresentable,
    ])
    .with_nonnegativity(SuppliedNonnegativityWitness::new("b", "fixture-width"));

    let candidates = generate_candidates_from_semantics(&semantics);
    println!(
        "T11_118_19_DSFB generated_candidates={} candidate_classes={:?}",
        candidates.len(),
        candidates
            .iter()
            .map(|candidate| format!("{candidate:?}"))
            .collect::<Vec<_>>()
    );
    assert!(candidates.contains(&RelationshipCandidate::Equality {
        left: "x".to_string(),
        right: "y".to_string(),
    }));
    assert!(candidates.contains(&RelationshipCandidate::Equality {
        left: "y".to_string(),
        right: "z".to_string(),
    }));
    assert!(candidates.contains(&RelationshipCandidate::CarryBound {
        atom: "a".to_string(),
        upper: Fraction::from_i64(15),
        residue_atom: "b".to_string(),
    }));
    assert!(candidates.contains(&RelationshipCandidate::Congruence {
        x: "m".to_string(),
        y: "n".to_string(),
        modulus: Fraction::from_i64(11),
        quotient_atom: Some("q".to_string()),
    }));
    assert!(candidates.contains(&RelationshipCandidate::Unit {
        atom: Some("w".to_string()),
    }));
    // The four-atom fact is outside every faithful typed class and must be
    // skipped, not guessed.
    assert_eq!(candidates.len(), 5, "unexpected candidates: {candidates:?}");

    // Every generated candidate is independently certified by the exact
    // semantics verifier (including the explicit carry witness).
    for candidate in &candidates {
        let outcome = semantics
            .verify_candidate(
                candidate,
                &tekmerion::tools::arith_derive::Budgets::default(),
            )
            .expect("verification does not budget-stop");
        assert!(
            matches!(outcome, VerificationOutcome::Certified { .. }),
            "candidate {candidate:?} was not certified: {outcome:?}"
        );
    }

    // Residual-directed discovery using only the generated candidates closes a
    // target that was obstructed with no supplied candidate list.
    let target = LinearForm::zero()
        .with_atom("x", Fraction::one())
        .with_atom("z", Fraction::from_i64(-1));
    let discovered = semantics
        .discover_from_semantics(
            &[],
            &target,
            &tekmerion::tools::arith_derive::Budgets::default(),
        )
        .expect("generated-candidate discovery runs");
    let discovered = discovered.expect("the target is obstructed at the start");
    assert!(
        discovered.is_closed(),
        "generated candidates must close x - z = 0"
    );
    println!(
        "T11_118_19_DSFB discovered_relationships={} closed={}",
        discovered.relationships.len(),
        discovered.is_closed()
    );
    assert_eq!(discovered.relationships.len(), 2);
    for relationship in &discovered.relationships {
        assert!(matches!(
            relationship.verification,
            VerificationEvidence::ExactLinearSpan { .. }
                | VerificationEvidence::CertifiedCarryBound(_)
                | VerificationEvidence::SuppliedExactWitness { .. }
        ));
    }
}

// ---------------------------------------------------------------------------
// 5. Full modular cmul production task routing
// ---------------------------------------------------------------------------

fn run_bin(bin: &str, args: &[String]) -> std::process::Output {
    Command::new(bin)
        .args(args)
        .current_dir(repo_root())
        .output()
        .unwrap_or_else(|error| panic!("run {bin}: {error}"))
}

#[test]
fn full_modular_cmul_tasks_route_through_the_production_entrypoint() {
    let root = repo_root();
    for (bin, task, query, object, theorem) in [
        (
            env!("CARGO_BIN_EXE_emit"),
            "arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT",
            "research/dev-corpus/cmul/query_cmul_dev_n6.txt",
            "research/dev-corpus/cmul/bignum_cmul_dev_n6.o",
            "P_CMUL_DEV_N6_CORRECT",
        ),
        (
            env!("CARGO_BIN_EXE_emit_x86"),
            "x86.bignum_cmul_x86_n6.P_CMUL_X86_N6_CORRECT",
            "research/dev-corpus/cmul/query_x86_cmul_n6.txt",
            "research/dev-corpus/cmul/bignum_cmul_x86_n6.o",
            "P_CMUL_X86_N6_CORRECT",
        ),
    ] {
        // Production task-id route: `cmul` is registered generically in
        // `BIGNUM_OPS`, so no explicit `--op` is needed.  The route is selected
        // from the parsed conclusion (`class=const-mul-mod`).
        let args = vec![
            "--query".to_string(),
            root.join(query).to_string_lossy().into_owned(),
            "--object".to_string(),
            root.join(object).to_string_lossy().into_owned(),
            "--theorem".to_string(),
            theorem.to_string(),
            "--dev-object-root".to_string(),
            root.join("research/dev-corpus/cmul")
                .to_string_lossy()
                .into_owned(),
            "--plan-only".to_string(),
        ];
        let output = run_bin(bin, &args);
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.status.success(),
            "cmul task did not route: {task}: {text}"
        );
        assert!(
            text.contains("ROUTE_SELECTION basis=conclusion class=const-mul-mod"),
            "missing const-mul-mod route for {task}: {text}"
        );
        assert!(
            text.contains("PLAN_ONLY ") && text.contains("op=cmul"),
            "missing plan-only cmul line for {task}: {text}"
        );
        println!("T11_118_19_CMUL_TASK {}: {}", task, text.trim());
    }

    // The product-bound guard is not full modular reduction and must refuse.
    let query = fs::read_to_string(root.join("research/dev-corpus/cmul/query_cmul_dev_n6.txt"))
        .expect("cmul query");
    let bad_query = query.replace("a < p_cmul_dev_n6", "a < 2 EXP 384");
    assert_ne!(bad_query, query);
    let temp = temp_dir("cmul-guard");
    let bad_path = temp.join("query_bad_guard.txt");
    fs::write(&bad_path, bad_query).expect("write bad query");
    let output = run_bin(
        env!("CARGO_BIN_EXE_emit"),
        &[
            "--op".to_string(),
            "cmul".to_string(),
            "--query".to_string(),
            bad_path.to_string_lossy().into_owned(),
            "--object".to_string(),
            root.join("research/dev-corpus/cmul/bignum_cmul_dev_n6.o")
                .to_string_lossy()
                .into_owned(),
            "--theorem".to_string(),
            "P_CMUL_DEV_N6_CORRECT".to_string(),
            "--dev-object-root".to_string(),
            root.join("research/dev-corpus/cmul")
                .to_string_lossy()
                .into_owned(),
            "--plan-only".to_string(),
        ],
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !output.status.success(),
        "product-bound guard must refuse: {text}"
    );
    assert!(
        text.contains("requires full-reduction guard") || text.contains("REFUSED"),
        "unexpected cmul guard refusal: {text}"
    );
    let _ = fs::remove_dir_all(&temp);
}

// ---------------------------------------------------------------------------
// 6. Memory-layout integration measurement (compiler layout policy) + blocker
// ---------------------------------------------------------------------------

fn read_committed_json(rel: &str) -> Json {
    let bytes = fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
    json::parse(&bytes).unwrap_or_else(|e| panic!("parse {rel}: {e}"))
}

#[test]
fn memory_layout_policy_is_integrated_and_matched_reduction_is_measured() {
    // The native measurement harness applies the semantics-preserving OCaml
    // allocation layout policy (`linscan`, `nodynlink`, `compact`) to the
    // sealed.ml compile/link environment.
    assert_eq!(tmd::COMPILE_OCAMLPARAM, "_,linscan=1,nodynlink=1,compact=1");
    let mut env = std::collections::BTreeMap::new();
    env.insert("OCAMLPARAM".to_string(), "verbose=1".to_string());
    tmd::apply_compile_memory_policy(&mut env);
    assert_eq!(
        env.get("OCAMLPARAM").map(String::as_str),
        Some("verbose=1,_,linscan=1,nodynlink=1,compact=1")
    );

    // Matched clean compile-probe measurement from the committed receipt.
    let summary =
        read_committed_json("research/receipts/t11_126_12-measurements/compile_probe_summary.json");
    let base = summary
        .get("clean_probes")
        .and_then(|p| p.get("clean_new_base"))
        .and_then(|p| p.get("peak_bytes"))
        .and_then(Json::as_u64)
        .expect("clean_new_base peak_bytes");
    let fixed = summary
        .get("clean_probes")
        .and_then(|p| p.get("clean_new_fix"))
        .and_then(|p| p.get("peak_bytes"))
        .and_then(Json::as_u64)
        .expect("clean_new_fix peak_bytes");
    let delta = summary
        .get("fix_delta_clean_new_base_minus_fix_bytes")
        .and_then(Json::as_u64)
        .expect("delta");
    assert_eq!(base, 345_411_584);
    assert_eq!(fixed, 330_047_488);
    assert_eq!(delta, 15_364_096);
    assert_eq!(base - fixed, delta);
    let reduction_ppm = delta * 1_000_000 / base;
    assert_eq!(reduction_ppm, 44_480);
    println!(
        "T11_118_19_MEMORY_LAYOUT {{\"policy\":\"{}\",\"clean_new_base_peak_bytes\":{},\"clean_new_fix_peak_bytes\":{},\"delta_bytes\":{},\"reduction_ppm\":{},\"rust_data_layout_blocker\":\"tools/tiered_exact_arith.rs and memory_efficiency::arithmetic layouts remain off the production solver/verdict path; integrating layout selection into arith_derive::linear_certificate/solve requires re-validating certificate parity and matched RSS.\"}}",
        tmd::COMPILE_OCAMLPARAM, base, fixed, delta, reduction_ppm
    );
}

// ---------------------------------------------------------------------------
// 7. Real machine-code lifecycle benchmark
// ---------------------------------------------------------------------------

fn push_stage(
    stages: &mut Vec<Json>,
    name: &str,
    started: Instant,
    allocations: u64,
    bytes: u64,
    detail: String,
) {
    stages.push(Json::object([
        ("stage", Json::Str(name.to_string())),
        ("wall_s", Json::Num(started.elapsed().as_secs_f64())),
        ("allocations", Json::UInt(allocations)),
        ("alloc_bytes", Json::UInt(bytes)),
        ("detail", Json::Str(detail)),
    ]));
}

#[test]
fn full_lifecycle_benchmark_on_real_machine_code_obligation() {
    let root = repo_root();
    let query_path = root.join("research/dev-corpus/cmul/query_cmul_dev_n6.txt");
    let object_path = root.join("research/dev-corpus/cmul/bignum_cmul_dev_n6.o");
    let theorem = "P_CMUL_DEV_N6_CORRECT";
    let task = "arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT";

    reset_alloc_counters();
    let start_all = Instant::now();
    let mut stages: Vec<Json> = Vec::new();

    // environment_init
    let t = Instant::now();
    let mut policy = guard::develop_policy();
    policy
        .set_dev_object_root(Some(root.join("research/dev-corpus/cmul")))
        .expect("develop dev-object root");
    push_stage(
        &mut stages,
        "environment_init",
        t,
        0,
        0,
        "guard::develop_policy + develop dev-object root".to_string(),
    );

    // input_validation
    let t = Instant::now();
    let before = alloc_counts();
    let query = fs::read_to_string(&query_path).expect("read cmul query");
    let object_bytes = fs::read(&object_path).expect("read cmul object");
    let query_sha = sha256::hex(query.as_bytes());
    let object_sha = sha256::hex(&object_bytes);
    let after = alloc_counts();
    push_stage(
        &mut stages,
        "input_validation",
        t,
        after.0 - before.0,
        after.1 - before.1,
        format!(
            "read query {} bytes sha={} and object {} bytes sha={}",
            query.len(),
            query_sha,
            object_bytes.len(),
            object_sha
        ),
    );

    // decode (real ELF disassembly via the production decoder)
    let t = Instant::now();
    let before = alloc_counts();
    let steps = tekmerion::tools::disasm::disassemble(&object_path, None, Some("arm"))
        .expect("disassemble committed cmul object");
    let after = alloc_counts();
    push_stage(
        &mut stages,
        "decode",
        t,
        after.0 - before.0,
        after.1 - before.1,
        format!(
            "disasm::disassemble produced {} machine instructions",
            steps.len()
        ),
    );

    // semantics_normalise (query parse into typed Spec)
    let t = Instant::now();
    let before = alloc_counts();
    let spec = emit::parse_spec(&query).expect("parse cmul query into typed Spec");
    let after = alloc_counts();
    push_stage(
        &mut stages,
        "semantics_normalise",
        t,
        after.0 - before.0,
        after.1 - before.1,
        format!(
            "emit::parse_spec digits={} limb_bits={} guard={:?}",
            spec.digits, spec.limb_bits, spec.guard
        ),
    );

    // relationships_construct_canonicalise (decoded instruction effects)
    let t = Instant::now();
    let before = alloc_counts();
    let mut semantic_steps = 0usize;
    let mut unsupported_steps = 0usize;
    for step in &steps {
        match derive::instruction_effects(step, "arm") {
            Ok(_) => semantic_steps += 1,
            Err(_) => unsupported_steps += 1,
        }
    }
    let after = alloc_counts();
    push_stage(
        &mut stages,
        "relationships_construct_canonicalise",
        t,
        after.0 - before.0,
        after.1 - before.1,
        format!(
            "derive::instruction_effects decoded={} unsupported={}",
            semantic_steps, unsupported_steps
        ),
    );

    // proof_emit (full production construction + rendered cmul tactic)
    let t = Instant::now();
    let before = alloc_counts();
    let info = emit::build_arm_with_spec(
        "cmul",
        task,
        &policy,
        &root,
        &emit::SpecOverride {
            query: Some(query.clone()),
            theorem: Some(theorem.to_string()),
            object: Some(object_path.clone()),
            op: Some("cmul".to_string()),
        },
    )
    .expect("production build_arm_with_spec emits the cmul tactic");
    let after = alloc_counts();
    assert_eq!(info.op, "cmul");
    assert_eq!(info.spec.digits, 6);
    assert!(info.tactic.contains("BRIDGE_CMUL_TAC"));
    assert!(!info.tactic.contains("CMUL_UNKNOWN"));
    push_stage(
        &mut stages,
        "proof_emit",
        t,
        after.0 - before.0,
        after.1 - before.1,
        format!(
            "emit::build_arm_with_spec op={} digits={} tactic_bytes={} route_contains=BRIDGE_CMUL_TAC",
            info.op,
            info.spec.digits,
            info.tactic.len()
        ),
    );

    // certificate/obstruction/kernel stages are not applicable to this route.
    for name in [
        "certificate_eliminate_reconstruct",
        "obstruction_discovery_search",
        "kernel_init_adjudicate",
    ] {
        stages.push(Json::object([
            ("stage", Json::Str(name.to_string())),
            ("status", Json::Str("not_applicable".to_string())),
            ("detail", Json::Str("cmul decoded route has no external solver stage and no HOL kernel run was executed".to_string())),
        ]));
    }

    // evidence_serialise_replay (canonical digest of the emitted tactic)
    let t = Instant::now();
    let before = alloc_counts();
    let tactic_sha = sha256::hex(info.tactic.as_bytes());
    let after = alloc_counts();
    push_stage(
        &mut stages,
        "evidence_serialise_replay",
        t,
        after.0 - before.0,
        after.1 - before.1,
        format!("tactic sha256={} bytes={}", tactic_sha, info.tactic.len()),
    );

    let total = start_all.elapsed().as_secs_f64();
    let total_alloc = alloc_counts();
    let peak = vmhwm_kb();
    let measurement = Json::object([
        ("schema", Json::Str("tekmerion.t11-118-19-lifecycle-benchmark/v1".to_string())),
        ("task_id", Json::Str("T11.118.19".to_string())),
        ("obligation", Json::Str(task.to_string())),
        ("arch", Json::Str("arm".to_string())),
        ("real_machine_code_object_sha256", Json::Str(object_sha)),
        ("query_sha256", Json::Str(query_sha)),
        ("instructions", Json::UInt(steps.len() as u64)),
        ("semantic_steps", Json::UInt(semantic_steps as u64)),
        ("unsupported_steps", Json::UInt(unsupported_steps as u64)),
        ("tactic_bytes", Json::UInt(info.tactic.len() as u64)),
        ("tactic_sha256", Json::Str(tactic_sha)),
        ("total_wall_s", Json::Num(total)),
        ("allocations", Json::UInt(total_alloc.0)),
        ("alloc_bytes", Json::UInt(total_alloc.1)),
        ("deallocations", Json::UInt(total_alloc.2)),
        ("process_peak_rss_kb", peak.map(Json::UInt).unwrap_or(Json::Null)),
        ("stages", Json::Arr(stages)),
        ("limits", Json::Str("In-process production decode/semantics/build measurement on a committed private machine-code object; no HOL kernel run or kernel-speedup claim. Wall time is machine-dependent.".to_string())),
    ]);
    println!("T11_118_19_LIFECYCLE {}", json::encode(&measurement));
    assert_eq!(steps.len(), 111);
    assert_eq!(spec.digits, 6);
    assert_eq!(semantic_steps + unsupported_steps, steps.len());
    assert!(info.tactic.len() > 500);
    assert!(total > 0.0);
}

// ---------------------------------------------------------------------------
// 8/9. Protected evaluation blocker and coverage progression measurement
// ---------------------------------------------------------------------------

#[test]
fn protected_evaluation_is_blocked_by_private_validation_and_coverage_is_unchanged() {
    // Protected evaluation was not performed and no protected target was
    // probed.  The committed rehearsal record only validates one private
    // same-shape witness through the frozen plan-only entry point.
    let rehearsal = read_committed_json("research/receipts/t11_118_18-entrypoint-rehearsal.json");
    let records = rehearsal
        .get_array("records")
        .expect("rehearsal records array");
    assert!(!records.is_empty(), "missing rehearsal record");
    for record in records {
        assert_eq!(record.get_bool("protected_target_probed"), Some(false));
        assert_eq!(record.get_bool("answer_written"), Some(false));
        assert_eq!(record.get_bool("reserve_spend_applied"), Some(false));
    }
    // Coverage is the committed 293/898 ledger (the fourteen decision-0042/0043-era
    // admissions, including the T11.140.1 x86.bignum_cmul_p384_alt, the
    // T11.142.5 x86.bignum_tomont_p384, the two T11.145, the T11.146, the
    // T11.149 and the T11.151.9 admissions);
    // this task makes no additional kernel-checked admission claim.
    let coverage = read_committed_json("research/axis-a/coverage-summary.json");
    let accepted = coverage
        .get_u64("official_accepted")
        .expect("official_accepted");
    let total = coverage.get_u64("total").expect("total");
    assert_eq!(accepted, 293);
    assert_eq!(total, 898);
    println!(
        "T11_118_19_COVERAGE {{\"official_accepted\":{},\"total\":{},\"new_admissions\":0,\"protected_target_evaluation\":\"blocked: private production-path validation/rehearsal prerequisite only; no protected target was probed and no spend was performed\",\"remaining_coverage_blockers\":\"no new kernel-checked admission; montmul dev widths n4..n9 and madd n4 remain drifted/re-fused in the committed census (T11.137.3); cmul kernel close requires an HOL build not performed here\"}}",
        accepted, total
    );
}

#[test]
fn t11_127_9_propagation_runs_on_decoded_madd_and_records_in_construction_context() {
    let (summation, outer) = decoded_madd_chain();
    let relations =
        decoded_madd_relations(&outer, &summation).expect("decoded madd relations exist");
    let outcome = cp::propagate_madd_relations(&relations).expect("madd propagation");
    assert_eq!(outcome.status, "fixed_point");
    assert!(outcome.obstruction.is_none());
    assert_eq!(outcome.original_affine_count, 11);
    assert!(outcome.remaining_affine_count <= outcome.original_affine_count);
    assert!(outcome.facts.len() >= 22);
    for fact in &outcome.facts {
        cp::check_derivation(fact, &outcome.facts)
            .unwrap_or_else(|error| panic!("derivation {} failed: {error}", fact.id));
    }
    let mut context = ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve]);
    cp::record_propagation_in_context(&mut context, "madd-relations", &outcome)
        .expect("record propagation in context");
    let summary = context.summary();
    assert_eq!(summary.residual_open, 0);
    assert!(summary.residual_discharged >= 1);
    let semantics = context.canonical_semantics().entries();
    assert!(semantics
        .keys()
        .any(|key| key.starts_with("propagation:madd-relations:")));
    println!(
        "T11_127_9_MADD facts={} derived={} iterations={} eliminated={} original_affine={} remaining_affine={} context_digest={}",
        outcome.facts.len(),
        outcome.derived_count,
        outcome.iterations,
        outcome.eliminated_variables.len(),
        outcome.original_affine_count,
        outcome.remaining_affine_count,
        summary.digest
    );
}
