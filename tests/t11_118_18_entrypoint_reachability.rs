//! T11.118.18 tests: eligibility reachability through the exact frozen
//! production entry point.  Uses committed private witness records and a
//! committed rehearsal record; tampered records, exposed-only witnesses and
//! protected targets are refused.  No reserve spend or protected target probe
//! occurs.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::reserve_entrypoint_reachability as reach;
use tekmerion::tools::sealed_common;

static COUNTER: AtomicU64 = AtomicU64::new(0);

const ARM_TARGET: &str = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";
const ARM_WITNESS: &str = "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT";
const ARM_P521_TARGET: &str = "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT";
const ARM_P521_WITNESS: &str = "arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT";
const X86_RESERVE_TARGET: &str = "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";
const PROTECTED_RESERVE_TARGET: &str = "arm.bignum_modinv.BIGNUM_MODINV_CORRECT";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let index = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11118-{label}-{}-{index}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    fn write_json(&self, name: &str, doc: &PValue) -> PathBuf {
        let path = self.path.join(name);
        fs::write(&path, format!("{}\n", doc.dumps_pretty(2, true, true))).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn committed_rehearsal(root: &Path) -> PValue {
    sealed_common::read_json_pv(&root.join(reach::DEFAULT_REHEARSAL_REL))
        .expect("committed rehearsal record")
}

fn record_mut(doc: &mut PValue) -> &mut PValue {
    match doc.get_mut("records").unwrap() {
        PValue::Arr(items) => items
            .iter_mut()
            .find(|record| record.get_str("witness_task") == Some(ARM_P521_WITNESS))
            .expect("committed p521 rehearsal record present"),
        _ => panic!("records is not an array"),
    }
}

fn task_row<'a>(report: &'a PValue, task: &str) -> &'a PValue {
    report
        .get_arr("rows")
        .unwrap()
        .iter()
        .find(|row| row.get_str("task") == Some(task))
        .unwrap_or_else(|| panic!("missing row for {task}"))
}

fn reasons(row: &PValue) -> String {
    row.get_arr("reasons")
        .unwrap()
        .iter()
        .filter_map(PValue::as_str)
        .collect::<Vec<_>>()
        .join("; ")
}

fn audit_doc(root: &Path, td: &TempDir, doc: &PValue) -> PValue {
    let path = td.write_json("rehearsal.json", doc);
    reach::audit(root, None, None, Some(&path)).expect("audit runs")
}

#[test]
fn committed_private_rehearsal_makes_only_the_matching_shape_reachable() {
    let root = repo_root();
    let report = reach::audit(&root, None, None, None).expect("audit");
    assert_eq!(report.get_str("schema"), Some(reach::SCHEMA));
    assert_eq!(report.get_str("task"), Some(reach::TASK));
    assert_eq!(report.get_str("rule"), Some(reach::RULE));
    assert_eq!(report.get_bool("private_witness_only"), Some(true));
    assert_eq!(report.get_bool("protected_targets_probed"), Some(false));
    assert_eq!(report.get_bool("reserve_spend_applied"), Some(false));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("targets_total"), Some(33));
    assert_eq!(counts.get_i64("targets_v4_supported"), Some(5));
    assert!(counts.get_i64("private_witness_only").unwrap() >= 5);
    assert_eq!(counts.get_i64("eligible"), Some(1));
    assert_eq!(counts.get_i64("excluded_spent_targets"), Some(2));
    assert_eq!(
        counts.get_i64("excluded_development_exposed_targets"),
        Some(0)
    );
    let arm = task_row(&report, ARM_TARGET);
    assert_eq!(arm.get_bool("eligible"), Some(false));
    assert_eq!(arm.get_bool("exact_entrypoint_reachability"), Some(false));
    assert_eq!(arm.get_bool("spent_target"), Some(true));
    assert_eq!(arm.get_bool("development_exposed_target"), Some(false));
    assert_eq!(arm.get_bool("excluded_by_reserve_metadata"), Some(true));
    assert!(
        reasons(arm).contains("excluded from reserve eligibility"),
        "unexpected reasons: {}",
        reasons(arm)
    );
    assert!(reasons(arm).contains("sealed-reserve-spent.json"));
    let p521 = task_row(&report, ARM_P521_TARGET);
    assert_eq!(p521.get_bool("eligible"), Some(true));
    assert_eq!(p521.get_bool("private_witness_only"), Some(true));
    assert_eq!(p521.get_bool("exact_entrypoint_reachability"), Some(true));
    assert_eq!(p521.get_bool("spent_target"), Some(false));
    assert_eq!(p521.get_bool("excluded_by_reserve_metadata"), Some(false));
    assert!(p521
        .get_arr("rehearsed_entrypoint_tasks")
        .unwrap()
        .iter()
        .any(|task| task.as_str() == Some(ARM_P521_WITNESS)));
    assert!(reasons(p521).contains("eligible: private dev witness"));
    let x86 = task_row(&report, X86_RESERVE_TARGET);
    assert_eq!(x86.get_bool("eligible"), Some(false));
    assert_eq!(x86.get_bool("private_witness_only"), Some(true));
    assert_eq!(x86.get_bool("old_rule_would_accept"), Some(true));
    assert_eq!(x86.get_bool("exact_entrypoint_reachability"), Some(false));
    assert!(reasons(x86).contains("no entrypoint rehearsal record"));
    // Determinism.
    let again = reach::audit(&root, None, None, None).unwrap();
    assert_eq!(
        report.dumps_pretty(2, true, true),
        again.dumps_pretty(2, true, true)
    );
}

#[test]
fn no_rehearsal_is_not_reachable_and_exposed_only_witnesses_do_not_qualify() {
    let root = repo_root();
    let td = TempDir::new("no-rehearsal");
    let empty = PValue::obj(vec![
        ("schema", PValue::str(reach::REHEARSAL_SCHEMA)),
        ("records", PValue::Arr(vec![])),
    ]);
    let report = audit_doc(&root, &td, &empty);
    assert_eq!(report.get("counts").unwrap().get_i64("eligible"), Some(0));
    let arm = task_row(&report, ARM_TARGET);
    assert_eq!(arm.get_bool("eligible"), Some(false));
    assert_eq!(arm.get_bool("spent_target"), Some(true));
    assert_eq!(arm.get_bool("excluded_by_reserve_metadata"), Some(true));
    assert!(reasons(arm).contains("excluded from reserve eligibility"));
    let p521 = task_row(&report, ARM_P521_TARGET);
    assert_eq!(p521.get_bool("eligible"), Some(false));
    assert_eq!(p521.get_bool("private_witness_only"), Some(true));
    assert_eq!(p521.get_bool("old_rule_would_accept"), Some(true));
    assert_eq!(p521.get_bool("exact_entrypoint_reachability"), Some(false));
    assert!(reasons(p521).contains("no entrypoint rehearsal record"));

    // Mark the forward-shape witnesses as exposed-only: even with a committed
    // rehearsal record, the private-witness-only rule refuses the shape.
    let mut witness_doc = tekmerion::tools::reserve_scope::load_witnesses(&root, None).unwrap();
    if let Some(classes) = witness_doc.get_mut("classes").and_then(PValue::as_obj_mut) {
        if let Some((_, entry)) = classes
            .iter_mut()
            .find(|(name, _)| name == "forward_montgomery_conversion")
        {
            if let Some(PValue::Arr(witnesses)) = entry.get_mut("witnesses") {
                for witness in witnesses {
                    witness.set("source_class", PValue::str("exposed"));
                }
            }
        }
    }
    let witness_path = td.write_json("exposed_witnesses.json", &witness_doc);
    let report = reach::audit(&root, Some(&witness_path), None, None).expect("audit exposed only");
    let p521 = task_row(&report, ARM_P521_TARGET);
    assert_eq!(p521.get_bool("private_witness_only"), Some(false));
    assert_eq!(p521.get_bool("old_rule_would_accept"), Some(true));
    assert_eq!(p521.get_bool("eligible"), Some(false));
    assert_eq!(p521.get_bool("exact_entrypoint_reachability"), Some(false));
    assert!(
        reasons(p521).contains("exposed-only witness does not satisfy private-witness-only rule"),
        "unexpected reasons: {}",
        reasons(p521)
    );
}

#[test]
fn tampered_rehearsal_records_are_all_refused() {
    let root = repo_root();
    let td = TempDir::new("tamper");
    let base = committed_rehearsal(&root);
    let base_report = audit_doc(&root, &td, &base);
    assert_eq!(
        task_row(&base_report, ARM_P521_TARGET).get_bool("eligible"),
        Some(true)
    );

    let mutations: Vec<(&str, Box<dyn Fn(&mut PValue)>)> = vec![
        (
            "wrong schema",
            Box::new(|r| r.set("schema", PValue::str("other/v1"))),
        ),
        (
            "wrong witness_task",
            Box::new(|r| r.set("witness_task", PValue::str("other.witness"))),
        ),
        (
            "wrong witness_shape_class",
            Box::new(|r| r.set("witness_shape_class", PValue::str("constant_multiply_mod"))),
        ),
        (
            "wrong arch",
            Box::new(|r| r.set("arch", PValue::str("x86"))),
        ),
        ("wrong op", Box::new(|r| r.set("op", PValue::str("cmul")))),
        (
            "wrong entry_point",
            Box::new(|r| r.set("entry_point", PValue::str("emit"))),
        ),
        (
            "wrong expected_route",
            Box::new(|r| r.set("expected_route", PValue::str("const-mul-mod"))),
        ),
        (
            "wrong observed_route",
            Box::new(|r| r.set("observed_route", PValue::str("const-mul-mod"))),
        ),
        (
            "routes missing expected",
            Box::new(|r| r.set("routes", PValue::Arr(vec![PValue::str("other-route")]))),
        ),
        (
            "wrong jail_path",
            Box::new(|r| r.set("jail_path", PValue::str("tools/other.sh"))),
        ),
        (
            "wrong jail_sha256",
            Box::new(|r| r.set("jail_sha256", PValue::str("00".repeat(32)))),
        ),
        (
            "wrong emitter_sha256",
            Box::new(|r| r.set("emitter_sha256", PValue::str("00".repeat(32)))),
        ),
        (
            "wrong emitter_path",
            Box::new(|r| r.set("emitter_path", PValue::str("target/release/emit_x86"))),
        ),
        (
            "wrong frozen_path",
            Box::new(|r| r.set("frozen_path", PValue::str("research/sealed/other.json"))),
        ),
        (
            "wrong frozen_sha256",
            Box::new(|r| r.set("frozen_sha256", PValue::str("00".repeat(32)))),
        ),
        (
            "object under .ml",
            Box::new(|r| {
                r.set(
                    "object_path",
                    PValue::str("research/dev-corpus/tomont-real/object.ml"),
                )
            }),
        ),
        (
            "object path traversal",
            Box::new(|r| {
                r.set(
                    "object_path",
                    PValue::str("research/dev-corpus/../proofs/object.o"),
                )
            }),
        ),
        (
            "query outside dev corpus",
            Box::new(|r| {
                r.set(
                    "query_path",
                    PValue::str("research/axis-a/reserve-target-contracts-v4.json"),
                )
            }),
        ),
        (
            "wrong object_sha256",
            Box::new(|r| r.set("object_sha256", PValue::str("00".repeat(32)))),
        ),
        (
            "wrong query_sha256",
            Box::new(|r| r.set("query_sha256", PValue::str("00".repeat(32)))),
        ),
        (
            "non-zero returncode",
            Box::new(|r| r.set("returncode", PValue::int(1))),
        ),
        (
            "answer written",
            Box::new(|r| r.set("answer_written", PValue::Bool(true))),
        ),
        (
            "non-empty workdir",
            Box::new(|r| {
                r.set(
                    "workdir_entries",
                    PValue::Arr(vec![PValue::str("answer.txt")]),
                )
            }),
        ),
        (
            "protected target probed",
            Box::new(|r| r.set("protected_target_probed", PValue::Bool(true))),
        ),
        (
            "reserve spend applied",
            Box::new(|r| r.set("reserve_spend_applied", PValue::Bool(true))),
        ),
        (
            "command lacks plan-only",
            Box::new(|r| {
                r.set(
                    "command",
                    PValue::Arr(vec![
                        PValue::str("tools/sealed_jail.sh"),
                        PValue::str(ARM_WITNESS),
                    ]),
                )
            }),
        ),
        (
            "command names reserve target",
            Box::new(|r| {
                let mut command = match r.get("command") {
                    Some(PValue::Arr(items)) => items.clone(),
                    _ => vec![PValue::str("tools/sealed_jail.sh")],
                };
                command.push(PValue::str(PROTECTED_RESERVE_TARGET));
                r.set("command", PValue::Arr(command));
            }),
        ),
    ];

    for (label, mutate) in mutations {
        let mut doc = base.clone();
        mutate(record_mut(&mut doc));
        let report = audit_doc(&root, &td, &doc);
        let p521 = task_row(&report, ARM_P521_TARGET);
        assert_eq!(
            p521.get_bool("eligible"),
            Some(false),
            "tamper `{label}` must make the record ineligible"
        );
        assert_eq!(
            p521.get_bool("exact_entrypoint_reachability"),
            Some(false),
            "tamper `{label}` must not satisfy exact reachability"
        );
        assert!(
            !reasons(p521).contains("eligible: private dev witness"),
            "tamper `{label}` produced an eligibility reason"
        );
    }
}

#[test]
fn rehearse_refuses_protected_targets_and_non_private_paths_without_spawning() {
    let root = repo_root();
    let err = reach::rehearse_private_witness(
        &root,
        PROTECTED_RESERVE_TARGET,
        "arm",
        "tomont",
        "research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o",
        "research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt",
        1,
    )
    .expect_err("protected reserve target must be refused");
    assert!(err.contains("refusing to rehearse a protected reserve target"));

    let err = reach::rehearse_private_witness(
        &root,
        ARM_WITNESS,
        "arm",
        "tomont",
        "research/dev-corpus/tomont-real/bignum_tomont_real_p384.ml",
        "research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt",
        1,
    )
    .expect_err(".ml path must be refused");
    assert!(
        err.contains("forbidden or non-relative private path")
            || err.contains("ends_with .ml")
            || err.contains(".ml")
    );

    let err = reach::rehearse_private_witness(
        &root,
        "unknown.task",
        "arm",
        "tomont",
        "research/dev-corpus/tomont-real/bignum_tomont_real_p384.o",
        "research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt",
        1,
    )
    .expect_err("unknown witness task must be refused");
    assert!(err.contains("no private witness record"));
}
