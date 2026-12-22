//! Ported `tests/test_memory_ledger.py` (T11.131.8f).
//!
//! Exercises the native `memory_ledger` library/CLI and the native
//! `tomont_memory_diagnosis` helpers over synthetic measurements and bounded
//! temporary files. No Python runtime, HOL/kernel build, network or protected
//! proof path is opened.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::measurement_util::{py_round, PValue};
use tekmerion::tools::memory_ledger as ml;
use tekmerion::tools::tomont_memory_diagnosis as tmd;

use crate::support::*;

const DECISION_0028_REL: &str =
    "research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md";
const DECISION_0029_REL: &str = "research/decisions/0029-runtime-stage-cgroup-gate.md";
const LIFECYCLE_REL: &str = "research/axis-a/lifecycle-perf-receipt.json";
const PINNED_PATH_REL: &str =
    "research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json";
const POST_REL: &str = "research/receipts/t11_123_9-measurements/dev_real_p384_final.json";
const WITNESS_REL: &str = "research/receipts/t11_126_3-measurements/dev_real_p384.json";
const FAILURE_PROBE_REL: &str =
    "research/receipts/t11_124_3-measurements/failed_proof_heap_probe_single.out";
const COMMITTED_LEDGER_REL: &str = "research/axis-a/mathematical-memory-ledger.json";

fn marker(seq: i64, label: &str) -> PValue {
    let live_words = 1000 + seq * 100;
    let full_live_words = 900 + seq * 80;
    let heap_words = 2000 + seq * 150;
    let ratio = py_round((200 + seq * 2) as f64 / (100 + seq) as f64, 6);
    PValue::obj(vec![
        ("seq", PValue::Int(seq)),
        ("label", PValue::str(label)),
        ("wall_s", PValue::Float(seq as f64 * 0.5)),
        ("gc_live_words", PValue::Int(live_words)),
        ("gc_live_bytes", PValue::Int(live_words * 8)),
        ("gc_full", PValue::Int(1)),
        ("gc_full_live_words", PValue::Int(full_live_words)),
        ("gc_full_live_bytes", PValue::Int(full_live_words * 8)),
        ("gc_full_ms", PValue::Float(5.0)),
        ("gc_heap_words", PValue::Int(heap_words)),
        ("gc_heap_bytes", PValue::Int(heap_words * 8)),
        ("gc_alloc_bytes", PValue::Int(seq * 1_000_000)),
        ("rss_kb", PValue::Int(1000 + seq * 10)),
        ("pss_kb", PValue::Int(900 + seq * 9)),
        ("vmsize_kb", PValue::Int(5000)),
        ("cg_current_bytes", PValue::Int(500_000 + seq * 10_000)),
        ("cg_peak_bytes", PValue::Int(500_000 + seq * 10_000)),
        ("asl_count", PValue::Int(seq)),
        ("hyp_count", PValue::Int(seq)),
        ("thm_count", PValue::Int(seq)),
        ("unique_nodes", PValue::Int(100 + seq)),
        ("total_nodes", PValue::Int(200 + seq * 2)),
        ("unique_node_bytes", PValue::Int((100 + seq) * 32)),
        ("tree_node_bytes", PValue::Int((200 + seq * 2) * 32)),
        ("sharing_ratio", PValue::Float(ratio)),
        ("byte_sharing_ratio", PValue::Float(ratio)),
        ("max_term_depth", PValue::Int(10 + seq)),
        ("unaccounted_live_bytes", PValue::Int(10_000 + seq * 100)),
        ("term_live_ratio", PValue::Float(0.001)),
        ("largest_asl_term_unique_bytes", PValue::Int(128 * seq)),
        ("thm_max_unique_bytes", PValue::Int(128 * seq)),
        ("asl_max_tree_bytes", PValue::Int(256 * seq)),
        ("asl_total_tree_bytes", PValue::Int(512 * seq)),
        ("goal_tree_bytes", PValue::Int(64 * seq)),
        ("tracked_object_count", PValue::Int(1)),
        ("tracked_unique_bytes", PValue::Int(32 * seq)),
        ("tracked_tree_bytes", PValue::Int(64 * seq)),
    ])
}

fn marker_with(seq: i64, label: &str, overrides: &[(&str, PValue)]) -> PValue {
    let mut value = marker(seq, label);
    for (key, item) in overrides {
        value.set(key, item.clone());
    }
    value
}

fn object(
    seq: i64,
    label: &str,
    role: &str,
    idx: i64,
    hash: &str,
    unique_bytes: i64,
    tree_bytes: i64,
    depth: i64,
) -> PValue {
    PValue::obj(vec![
        ("seq", PValue::Int(seq)),
        ("label", PValue::str(label)),
        ("role", PValue::str(role)),
        ("idx", PValue::Int(idx)),
        ("hash", PValue::str(hash)),
        ("tree_nodes", PValue::Int(tree_bytes / 8)),
        ("tree_bytes", PValue::Int(tree_bytes)),
        ("unique_nodes", PValue::Int(unique_bytes / 8)),
        ("unique_bytes", PValue::Int(unique_bytes)),
        ("depth", PValue::Int(depth)),
        ("dep_edges", PValue::Int(tree_bytes / 8)),
    ])
}

fn default_markers() -> Vec<PValue> {
    vec![
        marker_with(
            1,
            "phase:answer_start",
            &[("gc_alloc_bytes", PValue::Int(1_000_000))],
        ),
        marker_with(
            2,
            "phase:05_play",
            &[("gc_alloc_bytes", PValue::Int(2_000_000))],
        ),
        marker_with(
            3,
            "sim_step:1:0",
            &[
                ("gc_alloc_bytes", PValue::Int(3_000_000)),
                ("gc_live_bytes", PValue::Int(2_000_000)),
                ("gc_full_live_bytes", PValue::Int(1_800_000)),
            ],
        ),
        marker_with(
            4,
            "bridge:decoded:entry",
            &[
                ("gc_alloc_bytes", PValue::Int(4_000_000)),
                ("gc_live_bytes", PValue::Int(3_000_000)),
                ("gc_full_live_bytes", PValue::Int(2_600_000)),
            ],
        ),
        marker_with(
            5,
            "bridge:combined",
            &[
                ("gc_alloc_bytes", PValue::Int(5_000_000)),
                ("gc_live_bytes", PValue::Int(3_200_000)),
                ("gc_full_live_bytes", PValue::Int(2_800_000)),
            ],
        ),
        marker_with(
            6,
            "phase:answer_end",
            &[
                ("gc_alloc_bytes", PValue::Int(6_000_000)),
                ("gc_live_bytes", PValue::Int(1_500_000)),
                ("gc_full_live_bytes", PValue::Int(1_400_000)),
            ],
        ),
    ]
}

fn default_objects() -> Vec<PValue> {
    vec![
        object(1, "phase:answer_start", "goal", -1, "goala", 1000, 1500, 10),
        object(2, "phase:05_play", "goal", -1, "goala", 1000, 1500, 10),
        object(2, "phase:05_play", "assumption", 0, "as1", 500, 900, 4),
        object(3, "sim_step:1:0", "goal", -1, "goalb", 1200, 1800, 12),
        object(3, "sim_step:1:0", "assumption", 0, "as1", 500, 900, 4),
        object(
            4,
            "bridge:decoded:entry",
            "goal",
            -1,
            "goalb",
            1200,
            1800,
            12,
        ),
        object(5, "bridge:combined", "goal", -1, "goalc", 2000, 3500, 20),
        object(5, "bridge:combined", "assumption", 0, "as1", 500, 900, 4),
        object(6, "phase:answer_end", "goal", -1, "goalc", 2000, 3500, 20),
    ]
}

fn default_rss_summary(markers: &[PValue]) -> PValue {
    let max_bytes = markers
        .iter()
        .map(|m| {
            m.get("cg_current_bytes")
                .and_then(PValue::as_i64)
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0);
    PValue::obj(vec![
        ("schema", PValue::str("tekmerion.rss-sample-summary/v1")),
        ("n_samples", PValue::Int(10)),
        ("max_bytes", PValue::Int(max_bytes)),
        ("max_peak_bytes", PValue::Int(max_bytes)),
        ("tail_slope_mib_per_s", PValue::Float(0.1)),
        ("overall_slope_mib_per_s", PValue::Float(0.05)),
    ])
}

fn default_cap_lines() -> PValue {
    PValue::Arr(vec![PValue::obj(vec![
        ("source", PValue::str("capture")),
        (
            "line",
            PValue::str(
                "cap_rss.sh: cgroup=/test rss_cap_bytes=2147483648 rss_cap=2G rc=0 memory.max=2147483648 memory.swap.max=0 memory.peak_bytes=1000000 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 decision=none rlimit_as=unlimited",
            ),
        ),
    ])])
}

fn measurement_full(
    workload: &str,
    task: &str,
    kind: &str,
    instruction_count: i64,
    limb_width: i64,
    markers: Vec<PValue>,
    objects: Vec<PValue>,
    rss_summary: Option<PValue>,
    cap_lines: Option<PValue>,
) -> PValue {
    let rss = rss_summary.unwrap_or_else(|| default_rss_summary(&markers));
    let caps = cap_lines.unwrap_or_else(default_cap_lines);
    let meta = PValue::obj(vec![
        (
            "schema",
            PValue::str("tekmerion.tomont-memory-diagnosis/v1"),
        ),
        ("workload", PValue::str(workload)),
        ("task", PValue::str(task)),
        ("kind", PValue::str(kind)),
        ("arch", PValue::str("arm")),
        ("op", PValue::str("tomont")),
        ("emitter_sha256", PValue::str("a".repeat(64))),
        ("object_sha256", PValue::str("b".repeat(64))),
        ("query_sha256", PValue::str("c".repeat(64))),
        ("statement_sha256", PValue::str("d".repeat(64))),
        ("manifest_sha256", PValue::str("e".repeat(64))),
        ("pinned_answer", PValue::Null),
        (
            "phase_answer",
            PValue::obj(vec![
                ("bytes", PValue::Int(430608)),
                (
                    "sha256",
                    PValue::str("0a9689d0e8922bdefca4fc9bd3c2e12e87fe48aa60a724f9f3c6655442954538"),
                ),
                ("wall_s", PValue::Float(0.03)),
                ("child_peak_rss_kb", PValue::Int(113272)),
            ]),
        ),
        (
            "patched_answer",
            PValue::obj(vec![(
                "patch",
                PValue::obj(vec![(
                    "replacements",
                    PValue::Arr(vec![PValue::obj(vec![
                        ("what", PValue::str("simulation_step_wrapper")),
                        ("count", PValue::Int(1)),
                        ("last", PValue::Int(instruction_count)),
                    ])]),
                )]),
            )]),
        ),
        (
            "probe",
            PValue::obj(vec![("source_sha256", PValue::str("f".repeat(64)))]),
        ),
        (
            "run",
            PValue::obj(vec![
                ("rc", PValue::Int(0)),
                ("wall_s", PValue::Float(10.0)),
            ]),
        ),
        (
            "options",
            PValue::obj(vec![
                ("full_gc", PValue::str("all")),
                ("objects", PValue::Int(8)),
                ("trace", PValue::Bool(false)),
                ("skip_decoded", PValue::Bool(false)),
                ("step_stride", PValue::Int(1)),
                ("policy", PValue::str("legacy")),
                ("cap", PValue::str("2G")),
                ("limb_width", PValue::Int(limb_width)),
            ]),
        ),
    ]);
    let parsed = PValue::obj(vec![
        ("markers", PValue::Arr(markers)),
        ("objects", PValue::Arr(objects)),
        ("rss_summary", rss),
        ("cap_lines", caps),
        ("checked", PValue::Bool(true)),
        (
            "verdict_line",
            PValue::str("===VERDICT=== status=checked theorem=TOY_CORRECT"),
        ),
        ("transcript", PValue::str("/tmp/nonexistent-transcript")),
        ("transcript_sha256", PValue::str("1".repeat(64))),
    ]);
    PValue::obj(vec![("meta", meta), ("parsed", parsed)])
}

fn measurement(
    workload: &str,
    task: &str,
    kind: &str,
    instruction_count: i64,
    limb_width: i64,
    markers: Vec<PValue>,
    objects: Vec<PValue>,
) -> PValue {
    measurement_full(
        workload,
        task,
        kind,
        instruction_count,
        limb_width,
        markers,
        objects,
        None,
        None,
    )
}

fn default_measurement() -> PValue {
    measurement(
        "toy",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    )
}

fn add_rss_stage(
    doc: &mut PValue,
    runtime_stage_max_current_bytes: i64,
    compile_stage_samples: i64,
    runtime_stage_samples: i64,
    boundary_epoch_s: f64,
    stage_input: &str,
    overrides: Vec<(&str, PValue)>,
) {
    let overall = pv_path(
        &pv_path(doc, &["parsed"]),
        &["rss_summary", "max_peak_bytes"],
    )
    .as_i64()
    .unwrap_or(0);
    let mut stage = PValue::obj(vec![
        ("schema", PValue::str(ml::RUNTIME_STAGE_ATTRIBUTION_SCHEMA)),
        ("input", PValue::str(stage_input)),
        ("boundary_epoch_s", PValue::Float(boundary_epoch_s)),
        (
            "boundary_source",
            PValue::str("capture/sealed.exe mtime (link completion, before kernel launch)"),
        ),
        ("compile_stage_samples", PValue::Int(compile_stage_samples)),
        ("compile_stage_max_current_bytes", PValue::Int(50_000_000)),
        ("compile_stage_peak_bytes", PValue::Int(50_000_000)),
        ("runtime_stage_samples", PValue::Int(runtime_stage_samples)),
        (
            "runtime_stage_max_current_bytes",
            PValue::Int(runtime_stage_max_current_bytes),
        ),
        ("runtime_stage_cumulative_peak_bytes", PValue::Int(overall)),
        ("first_runtime_sample_peak_bytes", PValue::Int(overall)),
        (
            "peak_through_first_runtime_sample_bytes",
            PValue::Int(overall),
        ),
        ("peak_stage", PValue::str("compile")),
        ("note", PValue::str("test fixture")),
    ]);
    for (key, value) in overrides {
        stage.set(key, value);
    }
    let parsed = pv_path_mut(doc, &["parsed"]);
    parsed.set("rss_stage_attribution", stage);
    let summary = parsed.get_mut("rss_summary").expect("rss_summary");
    summary.set(
        "n_samples",
        PValue::Int(compile_stage_samples + runtime_stage_samples),
    );
    summary.set("path", PValue::str(stage_input));
    summary.set("input", PValue::str(stage_input));
}

fn pv_path_mut<'a>(value: &'a mut PValue, path: &[&str]) -> &'a mut PValue {
    let mut current = value;
    for key in path {
        current = current
            .get_mut(key)
            .unwrap_or_else(|| panic!("missing mutable PValue path {key}"));
    }
    current
}

fn write_doc(root: &Path, name: &str, doc: &PValue) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, format!("{}\n", doc.dumps_pretty(2, true, true))).unwrap();
    path
}

fn run_cli(args: &[String]) -> Run {
    run_bin_in("memory_ledger", args, &repo_root(), &[])
}

fn s(text: &str) -> String {
    text.to_string()
}

fn arr_contains(value: &PValue, path: &[&str], needle: &str) -> bool {
    pv_arr(value, path)
        .iter()
        .any(|item| item.as_str() == Some(needle))
}

fn object_has_key(value: &PValue, path: &[&str], key: &str) -> bool {
    pv_path(value, path)
        .as_obj()
        .map(|items| items.iter().any(|(k, _)| k == key))
        .unwrap_or(false)
}

fn find_record<'a>(items: &'a [PValue], key: &str, value: &str) -> &'a PValue {
    items
        .iter()
        .find(|item| item.get_str(key) == Some(value))
        .unwrap_or_else(|| panic!("missing record {key}={value}"))
}

fn written_path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn build_is_deterministic_and_accounts_objects_and_phases() {
    let tmp = TempDir::new("ledger-build");
    let dir = tmp.path();
    let m1_doc = measurement(
        "toy_a",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    );
    let m2_doc = measurement(
        "toy_b",
        "arm.toy.TOY_CORRECT",
        "dev",
        4,
        3,
        default_markers(),
        default_objects(),
    );
    let m1 = write_doc(dir, "m1.json", &m1_doc);
    let m2 = write_doc(dir, "m2.json", &m2_doc);
    let out1 = dir.join("ledger1.json");
    let out1b = dir.join("ledger1b.json");
    let md1 = dir.join("ledger1.md");
    let args = vec![
        s("build"),
        s("--measurement"),
        written_path(&m1),
        s("--measurement"),
        written_path(&m2),
        s("--out-json"),
        written_path(&out1),
        s("--out-md"),
        written_path(&md1),
        s("--lifecycle-receipt"),
        s("none"),
    ];
    let r1 = run_cli(&args);
    assert_eq!(r1.code, 0, "{}", r1.stderr);
    let args_b = vec![
        s("build"),
        s("--measurement"),
        written_path(&m2),
        s("--measurement"),
        written_path(&m1),
        s("--out-json"),
        written_path(&out1b),
        s("--lifecycle-receipt"),
        s("none"),
    ];
    let r1b = run_cli(&args_b);
    assert_eq!(r1b.code, 0, "{}", r1b.stderr);
    assert_eq!(fs::read(&out1).unwrap(), fs::read(&out1b).unwrap());
    assert!(fs::read_to_string(&md1)
        .unwrap()
        .contains("Mathematical memory ledger"));
    let doc = parse_pv_file(&out1);
    assert_eq!(pv_str(&doc, &["schema"]), ml::SCHEMA);
    let workloads = pv_arr(&doc, &["workloads"]);
    assert_eq!(workloads.len(), 2);
    assert!(!pv_bool(&doc, &["provenance", "protected_paths_read"]));
    assert!(!pv_bool(&doc, &["provenance", "answer_text_read"]));
    assert!(!pv_bool(
        &doc,
        &["provenance", "lifecycle_perf_receipt", "present"]
    ));
    let w = find_record(workloads, "workload", "toy_a");
    assert_eq!(pv_arr(w, &["accounting"]).len(), 6);
    let phases = pv_arr(w, &["phase_accounting"]);
    let phase_names: Vec<&str> = phases.iter().filter_map(|p| p.get_str("phase")).collect();
    for expected in [
        "symbolic_simulation",
        "bridge_arithmetic_normalisation",
        "bridge_final_justification",
    ] {
        assert!(phase_names.contains(&expected), "{phase_names:?}");
    }
    let sym = find_record(phases, "phase", "symbolic_simulation");
    assert_eq!(sym.get_i64("marker_count"), Some(2));
    assert_eq!(sym.get_i64("first_seq"), Some(2));
    let ba = pv_path(w, &["bytes_accounting"]);
    assert_eq!(pv_i64(ba, &["allocated_in_run_bytes"]), 5_000_000);
    assert!(pv_i64(ba, &["retained_growth_bytes_sum"]) > 0);
    assert!(pv_i64(ba, &["released_bytes_sum"]) > 0);
    assert_eq!(pv_i64(ba, &["peak_live_bytes"]), 2_800_000);
    assert_eq!(pv_i64(ba, &["peak_live_bytes_quick"]), 3_200_000);
    let hooks = pv_path(w, &["scaling_hooks"]);
    assert_eq!(pv_i64(hooks, &["instruction_count"]), 3);
    assert_eq!(pv_i64(hooks, &["limb_width"]), 2);
    let ol = pv_path(w, &["object_ledger"]);
    assert!(pv_i64(ol, &["tracked_object_count"]) >= 4);
    assert!(pv_i64(ol, &["retained_at_end_count"]) > 0);
    assert!(pv_i64(ol, &["reclaimed_before_end_count"]) > 0);
    let objects = pv_arr(ol, &["objects"]);
    let goal_a = find_record(objects, "hash", "goala");
    assert_eq!(goal_a.get_i64("creation_seq"), Some(1));
    assert_eq!(goal_a.get_i64("last_seen_seq"), Some(2));
    assert!(pv_bool(goal_a, &["retention", "reclaimed_before_end"]));
    assert!(!pv_bool(goal_a, &["retention", "retained_at_end"]));
    let as1 = find_record(objects, "hash", "as1");
    assert_eq!(as1.get_i64("creation_seq"), Some(2));
    assert_eq!(as1.get_i64("last_seen_seq"), Some(5));
    assert!(pv_bool(as1, &["retention", "reclaimed_before_end"]));

    let rv = run_cli(&[s("validate"), s("--ledger"), written_path(&out1)]);
    assert_eq!(rv.code, 0, "{}", rv.stderr);
    let rc = run_cli(&[
        s("check"),
        s("--ledger"),
        written_path(&out1),
        s("--measurement"),
        written_path(&m1),
        s("--measurement"),
        written_path(&m2),
        s("--lifecycle-receipt"),
        s("none"),
    ]);
    assert_eq!(rc.code, 0, "{}", rc.stderr);
}

#[test]
fn ledger_integration_references_existing_lifecycle_receipt() {
    let root = repo_root();
    assert!(root.join(LIFECYCLE_REL).is_file());
    let tmp = TempDir::new("ledger-lifecycle");
    let m1 = write_doc(tmp.path(), "m1.json", &default_measurement());
    let out = tmp.path().join("ledger.json");
    let r = run_cli(&[
        s("build"),
        s("--measurement"),
        written_path(&m1),
        s("--out-json"),
        written_path(&out),
    ]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let doc = parse_pv_file(&out);
    let reference = pv_path(&doc, &["provenance", "lifecycle_perf_receipt"]);
    assert!(pv_bool(reference, &["present"]));
    assert_eq!(pv_str(reference, &["path"]), LIFECYCLE_REL);
    assert_eq!(
        pv_str(reference, &["schema"]),
        "tekmerion.lifecycle-perf-receipt/v1"
    );
    assert_eq!(pv_str(reference, &["sha256"]).len(), 64);
    assert!(!pv_bool(
        reference,
        &["integration", "modified_existing_receipt"]
    ));
}

#[test]
fn adjudicate_rejects_tampered_ledger() {
    let tmp = TempDir::new("ledger-adj");
    let m1 = write_doc(tmp.path(), "m1.json", &default_measurement());
    let out = tmp.path().join("ledger.json");
    let r = run_cli(&[
        s("build"),
        s("--measurement"),
        written_path(&m1),
        s("--out-json"),
        written_path(&out),
        s("--lifecycle-receipt"),
        s("none"),
    ]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let ra = run_cli(&[
        s("adjudicate"),
        s("--ledger"),
        written_path(&out),
        s("--measurement"),
        written_path(&m1),
        s("--lifecycle-receipt"),
        s("none"),
    ]);
    assert_eq!(ra.code, 0, "{}", ra.stderr);
    assert!(ra.stdout.contains("adjudicate=ok"), "{}", ra.stdout);
    let mut doc = parse_pv_file(&out);
    let field = pv_path_mut(&mut doc, &["workloads"]);
    let first = match field {
        PValue::Arr(items) => &mut items[0],
        _ => panic!("workloads array"),
    };
    let quick = first
        .get_mut("bytes_accounting")
        .unwrap()
        .get_mut("peak_live_bytes_quick")
        .unwrap();
    let value = quick.as_i64().unwrap();
    *quick = PValue::Int(value + 1);
    let tampered = tmp.path().join("tampered.json");
    fs::write(&tampered, format!("{}\n", doc.dumps_canonical(true))).unwrap();
    let rt = run_cli(&[
        s("adjudicate"),
        s("--ledger"),
        written_path(&tampered),
        s("--measurement"),
        written_path(&m1),
        s("--lifecycle-receipt"),
        s("none"),
    ]);
    assert_ne!(rt.code, 0);
    assert!(rt.stderr.contains("FAIL"), "{}", rt.stderr);
}

#[test]
fn hotspot_classification_mechanisms() {
    let tmp = TempDir::new("ledger-hotspot");
    let dir = tmp.path();

    // (c) one arithmetic call allocates gigabytes.
    let markers_c = vec![
        marker(1, "phase:answer_start"),
        marker_with(
            2,
            "bridge:force_atom:prove:entry:46",
            &[
                ("gc_live_bytes", PValue::Int(1_000_000)),
                ("cg_current_bytes", PValue::Int(1_000_000)),
            ],
        ),
    ];
    let rss_c = PValue::obj(vec![
        ("max_bytes", PValue::Int(20_000_000_000)),
        ("max_peak_bytes", PValue::Int(24_000_000_000)),
        ("tail_slope_mib_per_s", PValue::Float(300.0)),
        ("n_samples", PValue::Int(10)),
    ]);
    let caps_c = PValue::Arr(vec![PValue::obj(vec![
        ("source", PValue::str("capture")),
        (
            "line",
            PValue::str(
                "cap_rss.sh: rss_cap_bytes=24696061952 memory.peak_bytes=24000000000 memory.events.oom=1 memory.events.oom_kill=1",
            ),
        ),
    ])]);
    let c_doc = measurement_full(
        "toy",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        markers_c,
        vec![],
        Some(rss_c),
        Some(caps_c),
    );
    let c_path = write_doc(dir, "c.json", &c_doc);
    let out_c = dir.join("c_ledger.json");
    let r = run_cli(&[
        s("build"),
        s("--measurement"),
        written_path(&c_path),
        s("--out-json"),
        written_path(&out_c),
        s("--lifecycle-receipt"),
        s("none"),
    ]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let doc_c = parse_pv_file(&out_c);
    let w = &pv_arr(&doc_c, &["workloads"])[0];
    let hotspot = pv_path(w, &["hotspot"]);
    assert_eq!(
        pv_str(hotspot, &["mechanism"]),
        "one_arithmetic_call_allocates_gigabytes"
    );
    assert!(pv_bool(hotspot, &["has_force_atom_prove_marker"]));
    assert_eq!(pv_i64(hotspot, &["cgroup_events_oom_kill"]), 1);

    // (b) sharing ratio explosion at a rewrite.
    let markers_b = vec![
        marker_with(
            1,
            "phase:answer_start",
            &[
                ("sharing_ratio", PValue::Float(1.0)),
                ("byte_sharing_ratio", PValue::Float(1.0)),
            ],
        ),
        marker_with(
            2,
            "phase:10_bridge",
            &[
                ("sharing_ratio", PValue::Float(4.0)),
                ("byte_sharing_ratio", PValue::Float(4.0)),
            ],
        ),
    ];
    let b_doc = measurement("toy", "arm.toy.TOY_CORRECT", "dev", 3, 2, markers_b, vec![]);
    let b_path = write_doc(dir, "b.json", &b_doc);
    let out_b = dir.join("b_ledger.json");
    let r = run_cli(&[
        s("build"),
        s("--measurement"),
        written_path(&b_path),
        s("--out-json"),
        written_path(&out_b),
        s("--lifecycle-receipt"),
        s("none"),
    ]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let doc_b = parse_pv_file(&out_b);
    assert_eq!(
        pv_str(
            &pv_arr(&doc_b, &["workloads"])[0],
            &["hotspot", "mechanism"]
        ),
        "sharing_ratio_explosion_at_rewrite"
    );

    // (a) smooth full-GC live growth from retained state.
    let markers_a = vec![
        marker_with(
            1,
            "phase:answer_start",
            &[
                ("gc_live_bytes", PValue::Int(1_000_000)),
                ("gc_full_live_bytes", PValue::Int(1_000_000)),
            ],
        ),
        marker_with(
            2,
            "sim_step:1:0",
            &[
                ("gc_live_bytes", PValue::Int(2_000_000)),
                ("gc_full_live_bytes", PValue::Int(2_000_020)),
            ],
        ),
        marker_with(
            3,
            "sim_step:2:0",
            &[
                ("gc_live_bytes", PValue::Int(3_000_000)),
                ("gc_full_live_bytes", PValue::Int(3_000_040)),
            ],
        ),
    ];
    let a_doc = measurement("toy", "arm.toy.TOY_CORRECT", "dev", 3, 2, markers_a, vec![]);
    let a_path = write_doc(dir, "a.json", &a_doc);
    let out_a = dir.join("a_ledger.json");
    let r = run_cli(&[
        s("build"),
        s("--measurement"),
        written_path(&a_path),
        s("--out-json"),
        written_path(&out_a),
        s("--lifecycle-receipt"),
        s("none"),
    ]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let doc_a = parse_pv_file(&out_a);
    assert_eq!(
        pv_str(
            &pv_arr(&doc_a, &["workloads"])[0],
            &["hotspot", "mechanism"]
        ),
        "smooth_live_growth_from_retained_state"
    );
}

fn better_markers() -> Vec<PValue> {
    vec![
        marker_with(
            1,
            "phase:answer_start",
            &[
                ("rss_kb", PValue::Int(90_000)),
                ("gc_live_bytes", PValue::Int(900_000)),
                ("gc_full_live_bytes", PValue::Int(900_000)),
            ],
        ),
        marker_with(
            2,
            "sim_step:1:0",
            &[
                ("rss_kb", PValue::Int(180_000)),
                ("gc_live_bytes", PValue::Int(1_800_000)),
                ("gc_full_live_bytes", PValue::Int(1_800_000)),
                ("sharing_ratio", PValue::Float(3.1)),
                ("byte_sharing_ratio", PValue::Float(3.1)),
            ],
        ),
    ]
}

fn base_gate_markers() -> Vec<PValue> {
    vec![
        marker_with(
            1,
            "phase:answer_start",
            &[
                ("rss_kb", PValue::Int(100_000)),
                ("gc_live_bytes", PValue::Int(1_000_000)),
                ("gc_full_live_bytes", PValue::Int(1_000_000)),
            ],
        ),
        marker_with(
            2,
            "sim_step:1:0",
            &[
                ("rss_kb", PValue::Int(200_000)),
                ("gc_live_bytes", PValue::Int(2_000_000)),
                ("gc_full_live_bytes", PValue::Int(2_000_000)),
                ("sharing_ratio", PValue::Float(3.0)),
                ("byte_sharing_ratio", PValue::Float(3.0)),
            ],
        ),
    ]
}

#[test]
fn regression_gate_and_gate_adjudication() {
    let tmp = TempDir::new("ledger-gate");
    let dir = tmp.path();
    let base = write_doc(
        dir,
        "base.json",
        &measurement(
            "toy",
            "arm.toy.TOY_CORRECT",
            "dev",
            3,
            2,
            base_gate_markers(),
            vec![],
        ),
    );
    let better = write_doc(
        dir,
        "better.json",
        &measurement(
            "toy",
            "arm.toy.TOY_CORRECT",
            "dev",
            3,
            2,
            better_markers(),
            vec![],
        ),
    );
    let gate_json = dir.join("gate.json");
    let rg = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&better),
        s("--out-json"),
        written_path(&gate_json),
    ]);
    assert_eq!(rg.code, 0, "{}", rg.stderr);
    let gate = parse_pv_file(&gate_json);
    assert!(pv_bool(&gate, &["comparable"]));
    assert_eq!(pv_str(&gate, &["overall"]), "pass");
    let metrics = pv_arr(&gate, &["metrics"]);
    assert!(metrics.iter().all(|m| m.get_str("status") == Some("pass")));
    let radj = run_cli(&[s("adjudicate"), s("--gate"), written_path(&gate_json)]);
    assert_eq!(radj.code, 0, "{}", radj.stderr);
    assert!(radj.stdout.contains("adjudicate=ok"), "{}", radj.stdout);

    // Tampered gate fails independent recomputation.
    let mut bad_gate_doc = gate.clone();
    let metric0 = match pv_path_mut(&mut bad_gate_doc, &["metrics"]) {
        PValue::Arr(items) => &mut items[0],
        _ => panic!("metrics"),
    };
    let baseline = metric0.get_i64("baseline").unwrap();
    metric0.set("baseline", PValue::Int(baseline + 1));
    let bad_gate = write_doc(dir, "bad_gate.json", &bad_gate_doc);
    let rbad = run_cli(&[s("adjudicate"), s("--gate"), written_path(&bad_gate)]);
    assert_ne!(rbad.code, 0);

    // Candidate above factor -> fail.
    let worse_markers = vec![
        marker_with(
            1,
            "phase:answer_start",
            &[
                ("rss_kb", PValue::Int(200_000)),
                ("gc_live_bytes", PValue::Int(2_000_000)),
                ("gc_full_live_bytes", PValue::Int(2_000_000)),
            ],
        ),
        marker_with(
            2,
            "sim_step:1:0",
            &[
                ("rss_kb", PValue::Int(300_000)),
                ("gc_live_bytes", PValue::Int(4_000_000)),
                ("gc_full_live_bytes", PValue::Int(4_000_000)),
            ],
        ),
    ];
    let worse = write_doc(
        dir,
        "worse.json",
        &measurement(
            "toy",
            "arm.toy.TOY_CORRECT",
            "dev",
            3,
            2,
            worse_markers,
            vec![],
        ),
    );
    let gate_fail = dir.join("gate_fail.json");
    let rf = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&worse),
        s("--out-json"),
        written_path(&gate_fail),
    ]);
    assert_eq!(rf.code, 1);
    assert_eq!(pv_str(&parse_pv_file(&gate_fail), &["overall"]), "fail");

    // Unmatched workload refuses comparable by default.
    let other = write_doc(
        dir,
        "other.json",
        &measurement(
            "other",
            "arm.other.OTHER_CORRECT",
            "dev",
            5,
            2,
            default_markers(),
            vec![],
        ),
    );
    let gate_nc = dir.join("gate_nc.json");
    let rnc = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&other),
        s("--out-json"),
        written_path(&gate_nc),
    ]);
    assert_eq!(rnc.code, 3);
    assert_eq!(
        pv_str(&parse_pv_file(&gate_nc), &["overall"]),
        "not_comparable"
    );

    // Legacy measurement without skip_decoded normalizes to default.
    let mut legacy_doc = measurement(
        "toy",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        better_markers(),
        vec![],
    );
    pv_remove_key(pv_path_mut(&mut legacy_doc, &["meta"]), "x");
    if let Some(options) = legacy_doc
        .get_mut("meta")
        .and_then(|m| m.get_mut("options"))
    {
        if let PValue::Obj(members) = options {
            members.retain(|(k, _)| k != "skip_decoded");
        }
    }
    let legacy_opt = write_doc(dir, "legacy_opt.json", &legacy_doc);
    let gate_legacy = dir.join("gate_legacy.json");
    let rlg = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&legacy_opt),
        s("--out-json"),
        written_path(&gate_legacy),
    ]);
    assert_eq!(rlg.code, 0, "{}", rlg.stderr);
    let gl = parse_pv_file(&gate_legacy);
    assert!(pv_bool(&gl, &["matched_instrumentation"]));
    assert_eq!(pv_str(&gl, &["overall"]), "pass");

    // Different probe source is not matched instrumentation.
    let mut probe_doc = measurement(
        "toy",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        better_markers(),
        vec![],
    );
    pv_path_mut(&mut probe_doc, &["meta", "probe"])
        .set("source_sha256", PValue::str("e".repeat(64)));
    let probe_diff = write_doc(dir, "probe_diff.json", &probe_doc);
    let gate_probe = dir.join("gate_probe.json");
    let rpd = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&probe_diff),
        s("--out-json"),
        written_path(&gate_probe),
    ]);
    assert_eq!(rpd.code, 3);
    let gp = parse_pv_file(&gate_probe);
    assert!(!pv_bool(&gp, &["matched_instrumentation"]));
    assert_eq!(pv_str(&gp, &["overall"]), "not_comparable");

    // Different marker-patch profile is likewise not matched.
    let mut patch_doc = measurement(
        "toy",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        better_markers(),
        vec![],
    );
    if let PValue::Arr(items) = pv_path_mut(
        &mut patch_doc,
        &["meta", "patched_answer", "patch", "replacements"],
    ) {
        items.push(PValue::obj(vec![
            ("what", PValue::str("extra_marker")),
            ("count", PValue::Int(1)),
        ]));
    }
    let patch_diff = write_doc(dir, "patch_diff.json", &patch_doc);
    let gate_patch = dir.join("gate_patch.json");
    let rpt = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&patch_diff),
        s("--out-json"),
        written_path(&gate_patch),
    ]);
    assert_eq!(rpt.code, 3);
    let gpt = parse_pv_file(&gate_patch);
    assert!(!pv_bool(&gpt, &["matched_instrumentation"]));
    assert_eq!(pv_str(&gpt, &["overall"]), "not_comparable");
}

#[test]
fn pinned_pre_programme_dev_real_p384_baseline() {
    let root = repo_root();
    let entry = ml::pinned_baseline(Some("dev_real_p384")).expect("pinned entry");
    let pinned = ml::pinned_baseline_path(&entry, &root);
    assert!(pinned.is_file());
    assert_eq!(
        pv_i64(&entry, &["expected_metrics", "peak_cgroup_bytes"]),
        404_275_200
    );
    assert_eq!(
        ml::sha256_file(&pinned).unwrap(),
        pv_str(&entry, &["sha256"])
    );
    let pinned_doc = parse_pv_file(&pinned);
    let pinned_analysis = ml::analyze_measurement(&pinned_doc, Some("pinned")).unwrap();
    assert_eq!(
        pv_i64(&pinned_analysis, &["bytes_accounting", "cgroup_peak_bytes"]),
        404_275_200
    );
    assert_eq!(
        pv_i64(&pinned_analysis, &["bytes_accounting", "peak_live_bytes"]),
        105_262_376
    );
    let verified = ml::verify_pinned_baseline(
        Some("dev_real_p384"),
        &pinned,
        &root,
        None,
        Some(&pinned_analysis),
    )
    .expect("verify pinned");
    assert_eq!(verified.expect("entry"), entry);

    let post = root.join(POST_REL);
    let post_doc = parse_pv_file(&post);
    let post_analysis = ml::analyze_measurement(&post_doc, Some("post")).unwrap();
    assert_eq!(
        pv_i64(&post_analysis, &["bytes_accounting", "cgroup_peak_bytes"]),
        454_541_312
    );
    match ml::verify_pinned_baseline(
        Some("dev_real_p384"),
        &post,
        &root,
        Some(&post_doc),
        Some(&post_analysis),
    ) {
        Err(error) => assert!(
            error
                .message()
                .contains("not the pinned pre-programme baseline"),
            "{}",
            error.message()
        ),
        Ok(_) => panic!("post-programme witness accepted as pinned baseline"),
    }

    let tmp = TempDir::new("ledger-pinned");
    let mut drifted_doc = pinned_doc.clone();
    pv_path_mut(&mut drifted_doc, &["parsed", "rss_summary"])
        .set("max_peak_bytes", PValue::Int(454_541_312));
    let drifted = write_doc(tmp.path(), "drifted_pinned.json", &drifted_doc);
    assert!(
        ml::verify_pinned_baseline(Some("dev_real_p384"), &drifted, &root, None, None).is_err()
    );
}

#[test]
fn gate_pins_dev_real_p384_baseline() {
    let root = repo_root();
    let entry = ml::pinned_baseline(Some("dev_real_p384")).expect("pinned entry");
    let pinned = ml::pinned_baseline_path(&entry, &root);
    let tmp = TempDir::new("ledger-gate-pin");
    let dir = tmp.path();
    let pinned_doc = parse_pv_file(&pinned);
    let candidate = write_doc(dir, "dev_real_p384_candidate.json", &pinned_doc);
    let out = dir.join("gate_pinned.json");
    let r = run_cli(&[
        s("gate"),
        s("--candidate-measurement"),
        written_path(&candidate),
        s("--out-json"),
        written_path(&out),
    ]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let gate = parse_pv_file(&out);
    assert_eq!(pv_str(&gate, &["overall"]), "pass");
    assert_eq!(
        pv_str(&gate, &["inputs", "baseline", "path"]),
        pv_str(&entry, &["path"])
    );
    assert_eq!(
        pv_str(&gate, &["inputs", "baseline", "sha256"]),
        pv_str(&entry, &["sha256"])
    );
    assert_eq!(
        pv_str(&gate, &["baseline_pin", "workload"]),
        "dev_real_p384"
    );
    assert_eq!(
        pv_i64(
            &gate,
            &["baseline_pin", "expected_metrics", "peak_cgroup_bytes"]
        ),
        404_275_200
    );
    let cgroup = find_record(pv_arr(&gate, &["metrics"]), "metric", "peak_cgroup_bytes");
    assert_eq!(cgroup.get_i64("baseline"), Some(404_275_200));
    assert_ne!(cgroup.get_i64("baseline"), Some(454_541_312));

    let out_explicit = dir.join("gate_pinned_explicit.json");
    let r_exp = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&pinned),
        s("--candidate-measurement"),
        written_path(&candidate),
        s("--out-json"),
        written_path(&out_explicit),
    ]);
    assert_eq!(r_exp.code, 0, "{}", r_exp.stderr);

    let post = root.join(POST_REL);
    let out_post = dir.join("gate_post.json");
    let r_post = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&post),
        s("--candidate-measurement"),
        written_path(&candidate),
        s("--out-json"),
        written_path(&out_post),
    ]);
    assert_eq!(r_post.code, 2);
    assert!(
        r_post.stderr.contains("pinned baseline"),
        "{}",
        r_post.stderr
    );
    assert!(!out_post.exists());

    let mut bad_gate_doc = gate.clone();
    let baseline = pv_path_mut(&mut bad_gate_doc, &["inputs", "baseline"]);
    baseline.set("path", PValue::str(POST_REL));
    baseline.set("sha256", PValue::str(sha256_file(&post)));
    let bad_gate = write_doc(dir, "gate_post_input.json", &bad_gate_doc);
    let r_adj = run_cli(&[s("adjudicate"), s("--gate"), written_path(&bad_gate)]);
    assert_ne!(r_adj.code, 0);
    assert!(r_adj.stderr.contains("pinned baseline"), "{}", r_adj.stderr);
}

fn legacy_anchor_map() -> BTreeMap<String, String> {
    tmd::legacy_anchors()
        .into_iter()
        .map(|(name, old, _)| (name.to_string(), old.to_string()))
        .collect()
}

#[test]
fn probe_patch_is_measurement_only_and_handles_all_anchors() {
    let mut parts: Vec<String> = vec![
        tmd::CSAT_MARK_OLD.to_string(),
        tmd::CSAT_MARK_AT_OLD.to_string(),
        tmd::CSAT_MARK_GOAL_OLD.to_string(),
        tmd::DECODED_OLD.to_string(),
        tmd::PROPAGATE_OLD.to_string(),
        tmd::PROVE_BOUND_OLD.to_string(),
    ];
    parts.extend(
        tmd::solve_trace_patches()
            .into_iter()
            .map(|(_, old, _)| old.to_string()),
    );
    parts.extend(
        tmd::bridge_stage_patches()
            .into_iter()
            .map(|(_, old, _)| old.to_string()),
    );
    parts.push("ARM_ACCSTEPS_TAC execth [`SP`] (1--3)".to_string());
    let synthetic = parts.join("\n");
    let (patched, meta) = tmd::patch_phase_answer(&synthetic).expect("patch phase answer");
    for token in [
        "Tek_mem_probe.wrap_tactic",
        "Tek_mem_probe.mark_tac",
        "Tek_mem_probe.trace_stage",
        "Tek_mem_probe.step_mark",
    ] {
        assert!(patched.contains(token), "{token}");
    }
    assert_eq!(pv_i64(&meta, &["answer_bytes"]), patched.len() as i64);
    assert_eq!(pv_str(&meta, &["answer_sha256"]), sha256_text(&patched));
    let replacements = pv_arr(&meta, &["replacements"]);
    let whats: Vec<&str> = replacements
        .iter()
        .filter_map(|r| r.get_str("what"))
        .collect();
    assert!(whats.contains(&"trace_unit_elim"), "{whats:?}");
    assert!(whats.contains(&"simulation_step_wrapper"), "{whats:?}");
    assert!(replacements.iter().all(|r| r.get_i64("count") == Some(1)));
    let meta_text = meta.dumps_canonical(true);
    assert!(!meta_text.contains("ARM_ACCSTEPS_TAC"));
    assert!(!meta_text.contains("BRIDGE_FWD_MONT_DECODED_TAC"));
}

#[test]
fn patch_compat_preserves_legacy_code_path() {
    let legacy = legacy_anchor_map();
    let mut parts: Vec<String> = vec![
        tmd::CSAT_MARK_OLD.to_string(),
        tmd::CSAT_MARK_AT_OLD.to_string(),
        tmd::CSAT_MARK_GOAL_OLD.to_string(),
        tmd::DECODED_OLD.to_string(),
        tmd::PROPAGATE_OLD.to_string(),
    ];
    parts.push(legacy["trace_prove_bound"].clone());
    for (what, old, _new) in tmd::solve_trace_patches() {
        parts.push(legacy.get(what).cloned().unwrap_or_else(|| old.to_string()));
    }
    for (what, anchor, _replacement) in tmd::bridge_stage_patches() {
        parts.push(
            legacy
                .get(what)
                .cloned()
                .unwrap_or_else(|| anchor.to_string()),
        );
    }
    parts.push("ARM_ACCSTEPS_TAC execth [`SP`] (1--3)".to_string());
    let (patched, meta) = tmd::patch_phase_answer(&parts.join("\n")).expect("patch legacy");

    let mut current_parts: Vec<String> = vec![
        tmd::CSAT_MARK_OLD.to_string(),
        tmd::CSAT_MARK_AT_OLD.to_string(),
        tmd::CSAT_MARK_GOAL_OLD.to_string(),
        tmd::DECODED_OLD.to_string(),
        tmd::PROPAGATE_OLD.to_string(),
        tmd::PROVE_BOUND_OLD.to_string(),
    ];
    current_parts.extend(
        tmd::solve_trace_patches()
            .into_iter()
            .map(|(_, old, _)| old.to_string()),
    );
    current_parts.extend(
        tmd::bridge_stage_patches()
            .into_iter()
            .map(|(_, anchor, _)| anchor.to_string()),
    );
    current_parts.push("ARM_ACCSTEPS_TAC execth [`SP`] (1--3)".to_string());
    let (_patched_cur, meta_cur) =
        tmd::patch_phase_answer(&current_parts.join("\n")).expect("patch current");
    let profile = |m: &PValue| -> Vec<(String, i64)> {
        pv_arr(m, &["replacements"])
            .iter()
            .map(|r| {
                (
                    r.get_str("what").unwrap_or("").to_string(),
                    r.get_i64("count").unwrap_or(0),
                )
            })
            .collect()
    };
    assert_eq!(profile(&meta), profile(&meta_cur));
    assert!(patched.contains("let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in"));
    assert!(!patched.contains("fwd_prove_imps \"fwd_try_force_atom\""));
}

#[test]
fn compile_memory_policy_adds_linscan_without_clobbering_ocamlparam() {
    assert_eq!(tmd::COMPILE_OCAMLPARAM, "_,linscan=1,nodynlink=1,compact=1");
    let mut env = BTreeMap::new();
    tmd::apply_compile_memory_policy(&mut env);
    assert_eq!(
        env.get("OCAMLPARAM").map(String::as_str),
        Some("_,linscan=1,nodynlink=1,compact=1")
    );
    let mut existing = BTreeMap::new();
    existing.insert("OCAMLPARAM".to_string(), "_,verbose=1".to_string());
    tmd::apply_compile_memory_policy(&mut existing);
    assert_eq!(
        existing.get("OCAMLPARAM").map(String::as_str),
        Some("_,verbose=1,_,linscan=1,nodynlink=1,compact=1")
    );
}

#[test]
fn measurement_taxonomy_report_and_honest_unavailable() {
    let required = [
        "peak_rss_kb",
        "peak_pss_kb",
        "cgroup_memory_peak_bytes",
        "runtime_stage_cgroup_peak_bytes",
        "live_ocaml_heap_bytes",
        "reserved_ocaml_heap_bytes",
        "cumulative_allocations_bytes",
        "post_failure_live_heap_bytes",
        "post_failure_rss_kb",
        "mathematical_node_count",
    ];
    for field_name in required {
        assert!(
            ml::TAXONOMY_FIELD_ORDER.contains(&field_name),
            "{field_name}"
        );
    }
    let fields_spec = ml::taxonomy_fields_pv();
    for field_name in required {
        let spec = pv_path(&fields_spec, &[field_name]);
        for key in [
            "unit",
            "definition",
            "semantics",
            "source_kind",
            "comparable_across_runs",
            "comparability_requirements",
        ] {
            assert!(spec.get(key).is_some(), "{field_name}.{key}");
        }
    }
    let tmp = TempDir::new("ledger-taxonomy");
    let dir = tmp.path();
    let m = write_doc(dir, "m.json", &default_measurement());
    let out_json = dir.join("taxonomy.json");
    let out_md = dir.join("taxonomy.md");
    let failure_probe = repo_root().join(FAILURE_PROBE_REL);
    let mut args = vec![
        s("taxonomy"),
        s("--measurement"),
        written_path(&m),
        s("--out-json"),
        written_path(&out_json),
        s("--out-md"),
        written_path(&out_md),
    ];
    if failure_probe.is_file() {
        args.push(s("--failure-probe"));
        args.push(written_path(&failure_probe));
    }
    let r = run_cli(&args);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("taxonomy=ok"), "{}", r.stdout);
    let doc = parse_pv_file(&out_json);
    assert_eq!(pv_str(&doc, &["schema"]), ml::TAXONOMY_SCHEMA);
    assert!(ml::validate_taxonomy_report(&doc).is_empty());
    assert!(!pv_bool(&doc, &["provenance", "protected_paths_read"]));
    assert!(!pv_bool(&doc, &["provenance", "answer_text_read"]));
    let w = &pv_arr(&doc, &["workloads"])[0];
    let validation = pv_path(w, &["validation"]);
    assert_eq!(pv_bool(validation, &["ok"]), true);
    assert!(pv_arr(validation, &["problems"]).is_empty());
    let fields = pv_path(w, &["fields"]);
    assert_eq!(fields.as_obj().unwrap().len(), required.len());
    for name in required {
        assert!(fields.get(name).is_some(), "missing field {name}");
    }
    assert_eq!(pv_i64(fields, &["peak_rss_kb", "value"]), 1060);
    assert_eq!(pv_str(fields, &["peak_rss_kb", "source_kind"]), "marker");
    assert_eq!(pv_i64(fields, &["peak_pss_kb", "value"]), 954);
    assert_eq!(
        pv_i64(fields, &["cgroup_memory_peak_bytes", "value"]),
        1_000_000
    );
    assert_eq!(
        pv_str(fields, &["cgroup_memory_peak_bytes", "source_kind"]),
        "cgroup"
    );
    let rt = pv_path(fields, &["runtime_stage_cgroup_peak_bytes"]);
    assert!(!pv_bool(rt, &["available"]));
    assert_eq!(pv_str(rt, &["status"]), "unavailable");
    assert!(rt.get("value").unwrap().is_null());
    assert!(pv_str(rt, &["reason"]).contains("rss_stage_attribution"));
    assert_eq!(pv_str(rt, &["source_kind"]), "cgroup");
    assert_eq!(
        pv_i64(fields, &["live_ocaml_heap_bytes", "value"]),
        2_800_000
    );
    assert_eq!(
        pv_str(
            fields,
            &["live_ocaml_heap_bytes", "details", "preferred_live_source"]
        ),
        "full_gc"
    );
    assert_eq!(
        pv_i64(fields, &["reserved_ocaml_heap_bytes", "value"]),
        23_200
    );
    assert_eq!(
        pv_i64(fields, &["cumulative_allocations_bytes", "value"]),
        5_000_000
    );
    assert_eq!(
        pv_str(fields, &["cumulative_allocations_bytes", "source_kind"]),
        "aggregate"
    );
    let node = pv_path(fields, &["mathematical_node_count", "value"]);
    assert_eq!(pv_i64(node, &["unique_nodes"]), 106);
    assert_eq!(pv_i64(node, &["total_nodes"]), 212);
    assert_eq!(pv_f64(node, &["sharing_ratio"]), 2.0);
    assert!(pv_bool(
        fields,
        &[
            "mathematical_node_count",
            "details",
            "not_inferred_from_rss"
        ]
    ));
    for name in ["post_failure_live_heap_bytes", "post_failure_rss_kb"] {
        let f = pv_path(fields, &[name]);
        assert!(!pv_bool(f, &["available"]), "{name}");
        assert_eq!(pv_str(f, &["status"]), "unavailable", "{name}");
        assert!(f.get("value").unwrap().is_null(), "{name}");
        assert!(!pv_str(f, &["reason"]).is_empty(), "{name}");
    }
    let md = fs::read_to_string(&out_md).unwrap();
    assert!(md.contains("Measurement taxonomy"));
    assert!(md.contains("unavailable"));
    if failure_probe.is_file() {
        let aux = pv_path(&doc, &["auxiliary_failure_probe"]);
        let cases = pv_arr(aux, &["cases"]);
        assert!(cases
            .iter()
            .all(|c| pv_path(c, &["raw"]).get("outcome").is_some()));
        assert!(cases.iter().any(|c| {
            let raw = pv_path(c, &["raw"]);
            raw.get_i64("nvars") == Some(5) && raw.get_i64("nassms") == Some(30)
        }));
        assert!(pv_str(aux, &["parser_note"]).contains("post_failure_rss_kb is unavailable"));
    }

    // Validation refuses missing/mismatched fields and fabricated unavailable values.
    let mut bad = doc.clone();
    let workload = match pv_path_mut(&mut bad, &["workloads"]) {
        PValue::Arr(items) => &mut items[0],
        _ => panic!("workloads"),
    };
    if let PValue::Obj(fields_map) = workload.get_mut("fields").unwrap() {
        fields_map.retain(|(k, _)| k != "peak_pss_kb");
    }
    assert!(!ml::validate_taxonomy_report(&bad).is_empty());
    let mut bad = doc.clone();
    pv_path_mut(&mut bad, &["workloads"]);
    let wf = {
        let workloads = match pv_path_mut(&mut bad, &["workloads"]) {
            PValue::Arr(items) => &mut items[0],
            _ => panic!("workloads"),
        };
        workloads.get_mut("fields").unwrap()
    };
    wf.get_mut("post_failure_rss_kb")
        .unwrap()
        .set("value", PValue::Int(123));
    assert!(!ml::validate_taxonomy_report(&bad).is_empty());
    let mut bad = doc.clone();
    let wf = {
        let workloads = match pv_path_mut(&mut bad, &["workloads"]) {
            PValue::Arr(items) => &mut items[0],
            _ => panic!("workloads"),
        };
        workloads.get_mut("fields").unwrap()
    };
    wf.get_mut("peak_rss_kb")
        .unwrap()
        .set("unit", PValue::str("bytes"));
    assert!(!ml::validate_taxonomy_report(&bad).is_empty());

    // Mathematical node count is not inferred from RSS/cgroup when absent.
    let no_nodes_markers = vec![marker_with(
        1,
        "phase:answer_start",
        &[
            ("unique_nodes", PValue::Int(0)),
            ("total_nodes", PValue::Int(0)),
            ("sharing_ratio", PValue::Float(0.0)),
            ("rss_kb", PValue::Int(999_999)),
            ("cg_current_bytes", PValue::Int(999_999_999)),
        ],
    )];
    let no_nodes_rss = PValue::obj(vec![
        ("max_bytes", PValue::Int(999_999_999)),
        ("max_peak_bytes", PValue::Int(999_999_999)),
        ("n_samples", PValue::Int(1)),
    ]);
    let no_nodes = write_doc(
        dir,
        "no_nodes.json",
        &measurement_full(
            "toy",
            "arm.toy.TOY_CORRECT",
            "dev",
            3,
            2,
            no_nodes_markers,
            vec![],
            Some(no_nodes_rss),
            None,
        ),
    );
    let out_nodes = dir.join("taxonomy_no_nodes.json");
    let rn = run_cli(&[
        s("taxonomy"),
        s("--measurement"),
        written_path(&no_nodes),
        s("--out-json"),
        written_path(&out_nodes),
    ]);
    assert_eq!(rn.code, 0, "{}", rn.stderr);
    let doc_node = parse_pv_file(&out_nodes);
    let wf = pv_path(&pv_arr(&doc_node, &["workloads"])[0], &["fields"]);
    assert_eq!(pv_str(wf, &["peak_rss_kb", "status"]), "measured");
    assert!(!pv_bool(wf, &["mathematical_node_count", "available"]));
    assert!(wf
        .get("mathematical_node_count")
        .unwrap()
        .get("value")
        .unwrap()
        .is_null());
    assert!(pv_str(wf, &["mathematical_node_count", "reason"]).contains("unique_nodes"));

    // Structured post-failure record is reported as measured, separately from RSS.
    let mut pf_doc = default_measurement();
    pf_doc.get_mut("meta").unwrap().set(
        "post_failure",
        PValue::obj(vec![
            ("live_heap_bytes", PValue::Int(123_456)),
            ("reserved_heap_bytes", PValue::Int(789_012)),
            ("rss_kb", PValue::Int(4321)),
            ("source", PValue::str("synthetic-failure-probe")),
            ("phase", PValue::str("post_failure")),
        ]),
    );
    let pf_tax = ml::extract_measurement_taxonomy(&pf_doc, None, None).unwrap();
    let pf_fields = pv_path(&pf_tax, &["fields"]);
    assert!(pv_bool(
        pf_fields,
        &["post_failure_live_heap_bytes", "available"]
    ));
    assert_eq!(
        pv_i64(pf_fields, &["post_failure_live_heap_bytes", "value"]),
        123_456
    );
    assert_eq!(pv_i64(pf_fields, &["post_failure_rss_kb", "value"]), 4321);
    assert_eq!(pv_str(pf_fields, &["post_failure_rss_kb", "unit"]), "kB");
    assert!(pv_arr(&pf_tax, &["validation", "problems"]).is_empty());

    // Valid stage attribution exposes the sampled runtime-stage cgroup metric.
    let mut staged_doc = default_measurement();
    pv_path_mut(&mut staged_doc, &["parsed", "rss_summary"])
        .set("max_peak_bytes", PValue::Int(500_000_000));
    pv_path_mut(&mut staged_doc, &["parsed", "rss_summary"])
        .set("max_bytes", PValue::Int(100_000_000));
    add_rss_stage(
        &mut staged_doc,
        100_000_000,
        2,
        8,
        1000.0,
        "/tmp/rss-samples.jsonl",
        vec![],
    );
    let staged_tax = ml::extract_measurement_taxonomy(&staged_doc, None, None).unwrap();
    let sf = pv_path(&staged_tax, &["fields", "runtime_stage_cgroup_peak_bytes"]);
    assert!(pv_bool(sf, &["available"]));
    assert_eq!(pv_str(sf, &["status"]), "measured");
    assert_eq!(pv_i64(sf, &["value"]), 100_000_000);
    assert_eq!(pv_str(sf, &["source_kind"]), "cgroup");
    assert_eq!(
        pv_str(sf, &["provenance", "source_field"]),
        ml::RUNTIME_STAGE_SOURCE_FIELD
    );
    assert!(pv_bool(sf, &["details", "excludes_compile_stage"]));
    assert!(pv_arr(&staged_tax, &["validation", "problems"]).is_empty());
}

#[test]
fn gate_compile_policy_and_taxonomy_classification() {
    let tmp = TempDir::new("ledger-compile-policy");
    let dir = tmp.path();
    let base_doc = measurement(
        "toy_cfg",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    );
    let base = write_doc(dir, "base_cfg.json", &base_doc);
    let mut linscan_doc = base_doc.clone();
    linscan_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![
            ("ocamlparam", PValue::str("_,linscan=1")),
            ("scope", PValue::str("measurement harness compile only")),
        ]),
    );
    let linscan = write_doc(dir, "linscan_cfg.json", &linscan_doc);
    let out = dir.join("gate_cfg.json");
    let r = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&linscan),
        s("--out-json"),
        written_path(&out),
    ]);
    assert_eq!(r.code, 3, "{}", r.stderr);
    let gate = parse_pv_file(&out);
    assert!(!pv_bool(&gate, &["comparable"]));
    assert!(!pv_bool(&gate, &["matched_instrumentation"]));
    assert_eq!(pv_str(&gate, &["overall"]), "not_comparable");
    let cp = pv_path(&gate, &["instrumentation", "compile_memory_policy"]);
    assert!(!pv_bool(cp, &["matched"]));
    assert_eq!(
        pv_str(cp, &["classification"]),
        "mismatch_recorded_vs_unrecorded"
    );
    assert!(pv_arr(&gate, &["comparability_reasons"]).iter().any(|r| r
        .as_str()
        .unwrap_or("")
        .contains("compile_memory_policy_mismatch")));
    assert!(pv_bool(&gate, &["taxonomy", "schema_ok"]));
    assert!(arr_contains(
        &gate,
        &["taxonomy", "both_unavailable_fields"],
        "post_failure_rss_kb"
    ));
    assert!(arr_contains(
        &gate,
        &["taxonomy", "measured_in_both_fields"],
        "peak_rss_kb"
    ));

    let mut base_linscan_doc = base_doc.clone();
    base_linscan_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![
            ("ocamlparam", PValue::str("_,linscan=1")),
            ("scope", PValue::str("measurement harness compile only")),
        ]),
    );
    let base_linscan = write_doc(dir, "base_linscan.json", &base_linscan_doc);
    let out2 = dir.join("gate_cfg_same.json");
    let r2 = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base_linscan),
        s("--candidate-measurement"),
        written_path(&linscan),
        s("--out-json"),
        written_path(&out2),
    ]);
    assert_eq!(r2.code, 0, "{}", r2.stderr);
    let g2 = parse_pv_file(&out2);
    assert!(pv_bool(&g2, &["matched_instrumentation"]));
    assert!(pv_bool(&g2, &["comparable"]));
    assert_eq!(pv_str(&g2, &["overall"]), "pass");
    assert_eq!(
        pv_str(
            &g2,
            &["instrumentation", "compile_memory_policy", "classification"]
        ),
        "matched"
    );

    let mut other_doc = base_doc.clone();
    other_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str("_,compact=1"))]),
    );
    let other = write_doc(dir, "other_cfg.json", &other_doc);
    let out3 = dir.join("gate_cfg_other.json");
    let r3 = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base_linscan),
        s("--candidate-measurement"),
        written_path(&other),
        s("--out-json"),
        written_path(&out3),
    ]);
    assert_eq!(r3.code, 3, "{}", r3.stderr);
    let g3 = parse_pv_file(&out3);
    assert!(!pv_bool(&g3, &["matched_instrumentation"]));
    assert_eq!(
        pv_str(
            &g3,
            &["instrumentation", "compile_memory_policy", "classification"]
        ),
        "mismatch"
    );
}

#[test]
fn pinned_pin_preserved_and_matched_policy_pair() {
    let root = repo_root();
    let entry = ml::pinned_baseline(Some("dev_real_p384")).expect("pinned entry");
    let pinned = ml::pinned_baseline_path(&entry, &root);
    let pinned_doc = parse_pv_file(&pinned);
    let tmp = TempDir::new("ledger-matched-pair");
    let dir = tmp.path();
    let mut cand_doc = pinned_doc.clone();
    cand_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str("_,linscan=1"))]),
    );
    let cand = write_doc(dir, "pinned_candidate_linscan.json", &cand_doc);
    let out = dir.join("gate_pin_policy.json");
    let r = run_cli(&[
        s("gate"),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--out-json"),
        written_path(&out),
    ]);
    assert_eq!(r.code, 3, "{}", r.stderr);
    let gate = parse_pv_file(&out);
    assert_eq!(pv_str(&gate, &["overall"]), "not_comparable");
    assert!(!pv_bool(&gate, &["matched_instrumentation"]));
    assert_eq!(
        pv_str(
            &gate,
            &["instrumentation", "compile_memory_policy", "classification"]
        ),
        "mismatch_recorded_vs_unrecorded"
    );
    assert_eq!(
        pv_i64(
            &gate,
            &["baseline_pin", "expected_metrics", "peak_cgroup_bytes"]
        ),
        404_275_200
    );
    assert_eq!(
        pv_i64(
            &gate,
            &["permanent_pin", "expected_metrics", "peak_cgroup_bytes"]
        ),
        404_275_200
    );
    assert_eq!(
        pv_i64(&entry, &["expected_metrics", "peak_cgroup_bytes"]),
        404_275_200
    );
    assert_eq!(
        ml::sha256_file(&pinned).unwrap(),
        pv_str(&entry, &["sha256"])
    );

    let witness = root.join(WITNESS_REL);
    if witness.is_file() {
        let out_w = dir.join("gate_witness_class.json");
        let rw = run_cli(&[
            s("gate"),
            s("--candidate-measurement"),
            written_path(&witness),
            s("--out-json"),
            written_path(&out_w),
        ]);
        assert_eq!(rw.code, 3, "{}", rw.stderr);
        let gw = parse_pv_file(&out_w);
        assert_eq!(pv_str(&gw, &["overall"]), "not_comparable");
        assert_eq!(
            pv_str(
                &gw,
                &["instrumentation", "compile_memory_policy", "classification"]
            ),
            "mismatch_recorded_vs_unrecorded"
        );
        assert_eq!(
            pv_i64(
                &gw,
                &["permanent_pin", "expected_metrics", "peak_cgroup_bytes"]
            ),
            404_275_200
        );
    }

    let mut base_doc = pinned_doc.clone();
    base_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str("_,linscan=1"))]),
    );
    let matched_base = write_doc(dir, "matched_policy_base.json", &base_doc);
    assert_ne!(sha256_file(&matched_base), pv_str(&entry, &["sha256"]));
    let out_refuse = dir.join("gate_refuse_nonpin.json");
    let rr = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&matched_base),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--out-json"),
        written_path(&out_refuse),
    ]);
    assert_eq!(rr.code, 2);
    assert!(rr.stderr.contains("pinned baseline"), "{}", rr.stderr);
    assert!(!out_refuse.exists());

    let out_pair = dir.join("gate_matched_pair.json");
    let rp = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&matched_base),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--out-json"),
        written_path(&out_pair),
        s("--matched-policy-comparison"),
    ]);
    assert_eq!(rp.code, 0, "{}", rp.stderr);
    let gp = parse_pv_file(&out_pair);
    assert_eq!(pv_str(&gp, &["comparison_mode"]), "matched_policy_pair");
    assert!(pv_bool(&gp, &["comparable"]));
    assert!(pv_bool(&gp, &["matched_instrumentation"]));
    assert!(pv_bool(&gp, &["matched_workload"]));
    assert_eq!(pv_str(&gp, &["overall"]), "pass");
    assert!(!pv_bool(&gp, &["baseline_is_permanent_pin"]));
    assert!(pv_path(&gp, &["baseline_pin"]).is_null());
    assert_eq!(
        pv_i64(
            &gp,
            &["permanent_pin", "expected_metrics", "peak_cgroup_bytes"]
        ),
        404_275_200
    );
    assert!(pv_bool(&gp, &["permanent_pin_verified"]));
    let rpa = run_cli(&[s("adjudicate"), s("--gate"), written_path(&out_pair)]);
    assert_eq!(rpa.code, 0, "{}", rpa.stderr);
    assert!(rpa.stdout.contains("adjudicate=ok"), "{}", rpa.stdout);

    let unrecorded = write_doc(dir, "unrecorded_candidate.json", &pinned_doc);
    let out_bad = dir.join("gate_matched_bad.json");
    let rb = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&matched_base),
        s("--candidate-measurement"),
        written_path(&unrecorded),
        s("--out-json"),
        written_path(&out_bad),
        s("--matched-policy-comparison"),
    ]);
    assert_eq!(rb.code, 2);
    assert!(
        rb.stderr.contains("matched policy comparison"),
        "{}",
        rb.stderr
    );
    assert!(!out_bad.exists());

    let out_nb = dir.join("gate_matched_no_baseline.json");
    let rnb = run_cli(&[
        s("gate"),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--out-json"),
        written_path(&out_nb),
        s("--matched-policy-comparison"),
    ]);
    assert_eq!(rnb.code, 2);
    assert!(
        rnb.stderr
            .contains("requires an explicit --baseline-measurement"),
        "{}",
        rnb.stderr
    );
    assert!(!out_nb.exists());
}

#[test]
fn gate_runtime_stage_scope_supplemental_and_overall_honest() {
    let root = repo_root();
    let entry = ml::pinned_baseline(Some("dev_real_p384")).expect("pinned entry");
    let pinned = ml::pinned_baseline_path(&entry, &root);
    assert_eq!(
        pv_i64(&entry, &["expected_metrics", "peak_cgroup_bytes"]),
        404_275_200
    );
    assert_eq!(
        ml::sha256_file(&pinned).unwrap(),
        pv_str(&entry, &["sha256"])
    );
    let tmp = TempDir::new("ledger-stage-scope");
    let dir = tmp.path();
    let policy = "_,linscan=1,nodynlink=1,compact=1";
    let mut base_doc = measurement(
        "toy_stage",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    );
    base_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str(policy))]),
    );
    pv_path_mut(&mut base_doc, &["parsed", "rss_summary"])
        .set("max_peak_bytes", PValue::Int(500_000_000));
    pv_path_mut(&mut base_doc, &["parsed", "rss_summary"])
        .set("max_bytes", PValue::Int(100_000_000));
    add_rss_stage(
        &mut base_doc,
        100_000_000,
        2,
        8,
        1000.0,
        "/tmp/rss-samples.jsonl",
        vec![],
    );
    let base = write_doc(dir, "stage_base.json", &base_doc);
    let mut cand_doc = measurement(
        "toy_stage",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    );
    cand_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str(policy))]),
    );
    pv_path_mut(&mut cand_doc, &["parsed", "rss_summary"])
        .set("max_peak_bytes", PValue::Int(600_000_000));
    pv_path_mut(&mut cand_doc, &["parsed", "rss_summary"])
        .set("max_bytes", PValue::Int(101_000_000));
    add_rss_stage(
        &mut cand_doc,
        101_000_000,
        2,
        8,
        1000.0,
        "/tmp/rss-samples.jsonl",
        vec![],
    );
    let cand = write_doc(dir, "stage_cand.json", &cand_doc);

    let out_overall = dir.join("gate_overall.json");
    let r = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--matched-policy-comparison"),
        s("--out-json"),
        written_path(&out_overall),
    ]);
    assert_eq!(r.code, 1, "{}", r.stderr);
    let go = parse_pv_file(&out_overall);
    assert_eq!(pv_str(&go, &["gate_scope"]), "overall");
    assert!(!pv_bool(&go, &["gate_scope_info", "supplemental"]));
    assert_eq!(pv_str(&go, &["overall"]), "fail");
    let cg = find_record(pv_arr(&go, &["metrics"]), "metric", "peak_cgroup_bytes");
    assert_eq!(cg.get_i64("baseline"), Some(500_000_000));
    assert_eq!(cg.get_i64("candidate"), Some(600_000_000));
    assert_eq!(cg.get_str("status"), Some("fail"));
    assert_eq!(pv_f64(&go, &["thresholds", "peak_cgroup_factor"]), 1.10);

    let out_stage = dir.join("gate_runtime_stage.json");
    let rs = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--matched-policy-comparison"),
        s("--gate-scope"),
        s("runtime_stage"),
        s("--out-json"),
        written_path(&out_stage),
    ]);
    assert_eq!(rs.code, 0, "{}", rs.stderr);
    let gs = parse_pv_file(&out_stage);
    assert_eq!(pv_str(&gs, &["gate_scope"]), "runtime_stage");
    assert!(pv_bool(&gs, &["gate_scope_info", "supplemental"]));
    assert_eq!(
        pv_str(&gs, &["gate_scope_info", "cgroup_metric"]),
        ml::RUNTIME_STAGE_METRIC
    );
    assert_eq!(pv_str(&gs, &["comparison_mode"]), "matched_policy_pair");
    assert_eq!(pv_str(&gs, &["overall"]), "pass");
    let stage_metric = find_record(
        pv_arr(&gs, &["metrics"]),
        "metric",
        ml::RUNTIME_STAGE_METRIC,
    );
    assert_eq!(stage_metric.get_i64("baseline"), Some(100_000_000));
    assert_eq!(stage_metric.get_i64("candidate"), Some(101_000_000));
    assert_eq!(stage_metric.get_str("status"), Some("pass"));
    assert_eq!(stage_metric.get_f64("ratio"), Some(1.01));
    assert!(!pv_arr(&gs, &["metrics"])
        .iter()
        .any(|m| m.get_str("metric") == Some("peak_cgroup_bytes")));
    assert!(pv_bool(
        &gs,
        &["cgroup_stage_attribution", "baseline", "available"]
    ));
    assert!(pv_bool(
        &gs,
        &["cgroup_stage_attribution", "candidate", "available"]
    ));
    let reference = &pv_arr(&gs, &["reference_metrics"])[0];
    assert_eq!(pv_str(reference, &["metric"]), "peak_cgroup_bytes");
    assert!(!pv_bool(reference, &["gating"]));
    assert_eq!(pv_i64(reference, &["baseline"]), 500_000_000);
    assert_eq!(pv_i64(reference, &["candidate"]), 600_000_000);
    assert_eq!(pv_f64(reference, &["ratio"]), 1.2);
    assert_eq!(
        pv_str(reference, &["status"]),
        "informational_excluded_from_runtime_stage_scope"
    );

    let mut worse_doc = cand_doc.clone();
    pv_path_mut(&mut worse_doc, &["parsed", "rss_stage_attribution"])
        .set("runtime_stage_max_current_bytes", PValue::Int(111_000_000));
    pv_path_mut(&mut worse_doc, &["parsed", "rss_summary"])
        .set("max_bytes", PValue::Int(111_000_000));
    let worse = write_doc(dir, "stage_worse.json", &worse_doc);
    let out_worse = dir.join("gate_runtime_stage_worse.json");
    let rw = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&worse),
        s("--matched-policy-comparison"),
        s("--gate-scope"),
        s("runtime_stage"),
        s("--out-json"),
        written_path(&out_worse),
    ]);
    assert_eq!(rw.code, 1, "{}", rw.stderr);
    let gw = parse_pv_file(&out_worse);
    assert_eq!(pv_str(&gw, &["overall"]), "fail");
    let wm = find_record(
        pv_arr(&gw, &["metrics"]),
        "metric",
        ml::RUNTIME_STAGE_METRIC,
    );
    assert_eq!(wm.get_str("status"), Some("fail"));

    for gate_path in [&out_overall, &out_stage, &out_worse] {
        let ra = run_cli(&[s("adjudicate"), s("--gate"), written_path(gate_path)]);
        assert_eq!(ra.code, 0, "{}", ra.stderr);
        assert!(ra.stdout.contains("adjudicate=ok"), "{}", ra.stdout);
    }
}

#[test]
fn gate_runtime_stage_missing_or_stale_fails_closed() {
    let tmp = TempDir::new("ledger-stage-missing");
    let dir = tmp.path();
    let policy = "_,linscan=1";
    let mut base_doc = measurement(
        "toy_stage_missing",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    );
    base_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str(policy))]),
    );
    let mut cand_doc = measurement(
        "toy_stage_missing",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    );
    cand_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str(policy))]),
    );
    pv_path_mut(&mut cand_doc, &["parsed", "rss_summary"])
        .set("max_peak_bytes", PValue::Int(500_000_000));
    pv_path_mut(&mut cand_doc, &["parsed", "rss_summary"])
        .set("max_bytes", PValue::Int(100_000_000));
    add_rss_stage(
        &mut cand_doc,
        100_000_000,
        2,
        8,
        1000.0,
        "/tmp/rss-samples.jsonl",
        vec![],
    );
    let base = write_doc(dir, "missing_stage_base.json", &base_doc);
    let cand = write_doc(dir, "missing_stage_cand.json", &cand_doc);
    let out = dir.join("gate_missing_stage.json");
    let r = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&base),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--matched-policy-comparison"),
        s("--gate-scope"),
        s("runtime_stage"),
        s("--out-json"),
        written_path(&out),
    ]);
    assert_eq!(r.code, 3, "{}", r.stderr);
    let g = parse_pv_file(&out);
    assert!(!pv_bool(&g, &["comparable"]));
    assert_eq!(pv_str(&g, &["overall"]), "not_comparable");
    assert!(pv_arr(&g, &["comparability_reasons"]).iter().any(|x| x
        .as_str()
        .unwrap_or("")
        .contains("runtime_stage_attribution_unavailable: baseline")));
    let m = find_record(pv_arr(&g, &["metrics"]), "metric", ml::RUNTIME_STAGE_METRIC);
    assert_eq!(m.get_str("status"), Some("not_comparable"));
    assert!(m.get("pass").map(PValue::is_null).unwrap_or(true));
    assert!(m.get("baseline").map(PValue::is_null).unwrap_or(true));
    assert!(!pv_bool(
        &g,
        &["cgroup_stage_attribution", "baseline", "available"]
    ));
    assert!(arr_contains(
        &g,
        &["cgroup_stage_attribution", "baseline", "reasons"],
        "missing parsed.rss_stage_attribution"
    ));
    let ra = run_cli(&[s("adjudicate"), s("--gate"), written_path(&out)]);
    assert_eq!(ra.code, 0, "{}", ra.stderr);
    assert!(ra.stdout.contains("adjudicate=ok"), "{}", ra.stdout);

    let mut valid_base_doc = measurement(
        "toy_stage_stale",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    );
    valid_base_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str(policy))]),
    );
    pv_path_mut(&mut valid_base_doc, &["parsed", "rss_summary"])
        .set("max_peak_bytes", PValue::Int(500_000_000));
    pv_path_mut(&mut valid_base_doc, &["parsed", "rss_summary"])
        .set("max_bytes", PValue::Int(100_000_000));
    add_rss_stage(
        &mut valid_base_doc,
        100_000_000,
        2,
        8,
        1000.0,
        "/tmp/rss-samples.jsonl",
        vec![],
    );
    let valid_base = write_doc(dir, "stale_base.json", &valid_base_doc);
    let mut valid_cand_doc = measurement(
        "toy_stage_stale",
        "arm.toy.TOY_CORRECT",
        "dev",
        3,
        2,
        default_markers(),
        default_objects(),
    );
    valid_cand_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str(policy))]),
    );
    pv_path_mut(&mut valid_cand_doc, &["parsed", "rss_summary"])
        .set("max_peak_bytes", PValue::Int(600_000_000));
    pv_path_mut(&mut valid_cand_doc, &["parsed", "rss_summary"])
        .set("max_bytes", PValue::Int(101_000_000));
    add_rss_stage(
        &mut valid_cand_doc,
        101_000_000,
        2,
        8,
        1000.0,
        "/tmp/rss-samples.jsonl",
        vec![],
    );
    let variants: Vec<(&str, PValue, &str)> = vec![
        (
            "wrong_schema",
            PValue::str("tekmerion.rss-stage-summary/v0"),
            "schema",
        ),
        (
            "stage_error",
            PValue::str("OSError: unreadable rss log"),
            "rss_stage_attribution error",
        ),
        (
            "zero_runtime_samples",
            PValue::Int(0),
            "runtime_stage_samples",
        ),
        (
            "sample_count_mismatch",
            PValue::Int(99),
            "stage sample count",
        ),
        (
            "exceeds_overall",
            PValue::Int(700_000_000),
            "exceeds overall cgroup_peak_bytes",
        ),
        (
            "missing_metric",
            PValue::Null,
            "runtime_stage_max_current_bytes",
        ),
        ("bad_boundary", PValue::Int(-1), "boundary_epoch_s"),
    ];
    for (name, value, expected_reason) in variants {
        let mut vdoc = valid_cand_doc.clone();
        let stage = pv_path_mut(&mut vdoc, &["parsed", "rss_stage_attribution"]);
        match name {
            "wrong_schema" => stage.set("schema", value),
            "stage_error" => stage.set("error", value),
            "zero_runtime_samples" => stage.set("runtime_stage_samples", value),
            "sample_count_mismatch" => stage.set("compile_stage_samples", value),
            "exceeds_overall" => {
                stage.set("runtime_stage_max_current_bytes", value);
                pv_path_mut(&mut vdoc, &["parsed", "rss_summary"])
                    .set("max_bytes", PValue::Int(700_000_000));
            }
            "missing_metric" => stage.set("runtime_stage_max_current_bytes", value),
            "bad_boundary" => stage.set("boundary_epoch_s", value),
            _ => unreachable!(),
        }
        let vpath = write_doc(dir, &format!("stale_{name}.json"), &vdoc);
        let vout = dir.join(format!("gate_stale_{name}.json"));
        let rv = run_cli(&[
            s("gate"),
            s("--baseline-measurement"),
            written_path(&valid_base),
            s("--candidate-measurement"),
            written_path(&vpath),
            s("--matched-policy-comparison"),
            s("--gate-scope"),
            s("runtime_stage"),
            s("--out-json"),
            written_path(&vout),
        ]);
        assert_eq!(rv.code, 3, "{name}: {}", rv.stderr);
        let gv = parse_pv_file(&vout);
        assert!(!pv_bool(&gv, &["comparable"]), "{name}");
        assert_eq!(pv_str(&gv, &["overall"]), "not_comparable", "{name}");
        assert!(
            !pv_bool(&gv, &["cgroup_stage_attribution", "candidate", "available"]),
            "{name}"
        );
        let reasons = pv_arr(&gv, &["cgroup_stage_attribution", "candidate", "reasons"]);
        assert!(
            reasons
                .iter()
                .any(|x| x.as_str().unwrap_or("").contains(expected_reason)),
            "{name}: {reasons:?}"
        );
        let vm = find_record(
            pv_arr(&gv, &["metrics"]),
            "metric",
            ml::RUNTIME_STAGE_METRIC,
        );
        assert_eq!(vm.get_str("status"), Some("not_comparable"), "{name}");
        assert!(
            vm.get("pass").map(PValue::is_null).unwrap_or(true),
            "{name}"
        );
    }

    let mut mismatch_doc = valid_cand_doc.clone();
    mismatch_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![("ocamlparam", PValue::str("_,compact=1"))]),
    );
    let mismatch = write_doc(dir, "stage_mismatch_policy.json", &mismatch_doc);
    let out_mismatch = dir.join("gate_stage_mismatch_policy.json");
    let rm = run_cli(&[
        s("gate"),
        s("--baseline-measurement"),
        written_path(&valid_base),
        s("--candidate-measurement"),
        written_path(&mismatch),
        s("--matched-policy-comparison"),
        s("--gate-scope"),
        s("runtime_stage"),
        s("--out-json"),
        written_path(&out_mismatch),
    ]);
    assert_eq!(rm.code, 2, "{}", rm.stderr);
    assert!(
        rm.stderr.contains("matched policy comparison"),
        "{}",
        rm.stderr
    );
    assert!(!out_mismatch.exists());
}

#[test]
fn runtime_stage_scope_historical_pin_missing_stage_not_comparable() {
    let root = repo_root();
    let entry = ml::pinned_baseline(Some("dev_real_p384")).expect("pinned entry");
    let pinned = ml::pinned_baseline_path(&entry, &root);
    let pinned_doc = parse_pv_file(&pinned);
    assert!(pv_path(&pinned_doc, &["parsed"])
        .get("rss_stage_attribution")
        .is_none());
    let tmp = TempDir::new("ledger-pin-stage");
    let dir = tmp.path();
    let mut cand_doc = pinned_doc.clone();
    cand_doc.get_mut("meta").unwrap().set(
        "compile_memory_policy",
        PValue::obj(vec![(
            "ocamlparam",
            PValue::str("_,linscan=1,nodynlink=1,compact=1"),
        )]),
    );
    let stage_input = pv_path(&pinned_doc, &["parsed", "rss_summary"])
        .get_str("path")
        .unwrap_or("/tmp/rss-samples.jsonl")
        .to_string();
    add_rss_stage(
        &mut cand_doc,
        355_246_080,
        4,
        168,
        1000.0,
        &stage_input,
        vec![],
    );
    let cand = write_doc(dir, "pinned_with_stage_candidate.json", &cand_doc);
    let out = dir.join("gate_pin_runtime_stage.json");
    let r = run_cli(&[
        s("gate"),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--gate-scope"),
        s("runtime_stage"),
        s("--out-json"),
        written_path(&out),
    ]);
    assert_eq!(r.code, 3, "{}", r.stderr);
    let g = parse_pv_file(&out);
    assert_eq!(pv_str(&g, &["comparison_mode"]), "permanent_pin");
    assert_eq!(pv_str(&g, &["gate_scope"]), "runtime_stage");
    assert_eq!(pv_str(&g, &["overall"]), "not_comparable");
    assert!(!pv_bool(&g, &["matched_instrumentation"]));
    assert_eq!(
        pv_str(
            &g,
            &["instrumentation", "compile_memory_policy", "classification"]
        ),
        "mismatch_recorded_vs_unrecorded"
    );
    let reasons = pv_arr(&g, &["comparability_reasons"])
        .iter()
        .filter_map(PValue::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        reasons.contains("compile_memory_policy_mismatch"),
        "{reasons}"
    );
    assert!(
        reasons.contains("runtime_stage_attribution_unavailable: baseline"),
        "{reasons}"
    );
    assert!(
        reasons.contains("missing parsed.rss_stage_attribution"),
        "{reasons}"
    );
    assert_eq!(
        pv_i64(
            &g,
            &["permanent_pin", "expected_metrics", "peak_cgroup_bytes"]
        ),
        404_275_200
    );
    assert!(pv_bool(&g, &["permanent_pin_verified"]));
    assert_eq!(pv_f64(&g, &["thresholds", "peak_cgroup_factor"]), 1.10);
    assert!(!pv_bool(
        &g,
        &["cgroup_stage_attribution", "baseline", "available"]
    ));
    assert!(pv_bool(
        &g,
        &["cgroup_stage_attribution", "candidate", "available"]
    ));
    assert_eq!(
        pv_i64(&entry, &["expected_metrics", "peak_cgroup_bytes"]),
        404_275_200
    );
    assert_eq!(
        ml::sha256_file(&pinned).unwrap(),
        pv_str(&entry, &["sha256"])
    );

    let out_overall = dir.join("gate_pin_overall.json");
    let ro = run_cli(&[
        s("gate"),
        s("--candidate-measurement"),
        written_path(&cand),
        s("--out-json"),
        written_path(&out_overall),
    ]);
    assert_eq!(ro.code, 3, "{}", ro.stderr);
    let go = parse_pv_file(&out_overall);
    assert_eq!(pv_str(&go, &["gate_scope"]), "overall");
    assert_eq!(pv_str(&go, &["overall"]), "not_comparable");
    assert!(pv_bool(&go, &["permanent_pin_verified"]));
    assert_eq!(
        pv_i64(
            &go,
            &["permanent_pin", "expected_metrics", "peak_cgroup_bytes"]
        ),
        404_275_200
    );
}

#[test]
fn parse_objects_and_rss_summary() {
    let tmp = TempDir::new("ledger-parse");
    let dir = tmp.path();
    let transcript = dir.join("verdict.transcript");
    fs::write(
        &transcript,
        "TEK_MEM label=phase:answer_start seq=1 gc_live_bytes=1000\nTEK_OBJ seq=1 label=phase:answer_start role=goal idx=-1 hash=abcd tree_nodes=5 tree_bytes=40 unique_nodes=4 unique_bytes=32 depth=3 dep_edges=5\nirrelevant line\n",
    )
    .unwrap();
    let mem = tmd::parse_mem_lines(&transcript);
    let objs = tmd::parse_obj_lines(&transcript);
    assert_eq!(mem.len(), 1);
    assert_eq!(mem[0].get_i64("gc_live_bytes"), Some(1000));
    assert_eq!(objs.len(), 1);
    assert_eq!(objs[0].get_str("role"), Some("goal"));
    assert_eq!(objs[0].get_str("hash"), Some("abcd"));
    let rss = dir.join("rss.jsonl");
    fs::write(
        &rss,
        "{\"elapsed_s\": 0.0, \"epoch_s\": 1.0, \"memory_current_bytes\": 100, \"memory_peak_bytes\": 100, \"sample_index\": 0}\n{\"elapsed_s\": 1.0, \"epoch_s\": 2.0, \"memory_current_bytes\": 300, \"memory_peak_bytes\": 300, \"sample_index\": 1}\n",
    )
    .unwrap();
    let summary = tmd::summarize_rss_log(Some(&rss)).expect("rss summary");
    assert_eq!(summary.get_i64("max_bytes"), Some(300));
    assert_eq!(summary.get_i64("n_samples"), Some(2));
}

#[test]
fn probe_source_has_required_accounting_fields() {
    let text = fs::read_to_string(repo_root().join("tools/tomont_memory_probe.ml")).unwrap();
    for token in [
        "Gc.stat ()",
        "gc_full_live_bytes",
        "gc_live_bytes",
        "gc_alloc_bytes",
        "unique_node_bytes",
        "tree_node_bytes",
        "byte_sharing_ratio",
        "goal_unique_bytes",
        "largest_asl_term_unique_bytes",
        "thm_max_unique_bytes",
        "hyps_total_tree_bytes",
        "TEK_OBJ",
        "TEK_MEM",
        "read_file_opt \"/proc/self/smaps_rollup\"",
        "memory.current",
        "TEK_MEMPROF",
        "Gc.Memprof",
        "TEK_MEM_PROBE_TRACE",
    ] {
        assert!(text.contains(token), "{token}");
    }
}

#[test]
fn decision_0028_scope_and_authorization() {
    let text = fs::read_to_string(repo_root().join(DECISION_0028_REL)).unwrap();
    let has_authorized = text.lines().any(|line| {
        line.starts_with("authorized-max-gb:")
            && line
                .split_once(':')
                .map(|(_, value)| value.trim() == "23")
                .unwrap_or(false)
    });
    assert!(has_authorized, "authorized-max-gb: 23 missing");
    assert!(!text
        .lines()
        .any(|line| line.starts_with("authorized-hard-max-gb:")));
    let normalized = text
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for phrase in [
        "development diagnosis only",
        "not a sealed attempt",
        "no sealed claim",
        "cgroup-only",
        "reserve",
        "swap",
        "competitor",
        "never bypassed",
    ] {
        assert!(normalized.contains(phrase), "{phrase}");
    }
}

#[test]
fn decision_0029_runtime_stage_gate_scope() {
    let text = fs::read_to_string(repo_root().join(DECISION_0029_REL)).unwrap();
    let normalized = text
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for phrase in [
        "404,275,200",
        "supplemental",
        "runtime_stage",
        "not_comparable",
        "fail closed",
        "never inferred",
        "unchanged",
        "waiver",
    ] {
        assert!(normalized.contains(phrase), "{phrase}");
    }
}

#[test]
fn proof_consultations_log_stays_empty() {
    let path = repo_root().join("research/axis-a/proof-consultations.jsonl");
    assert!(path.is_file());
    assert_eq!(fs::read_to_string(&path).unwrap(), "");
}

#[test]
fn committed_ledger_if_present_is_fresh_and_valid() {
    let root = repo_root();
    let ledger = root.join(COMMITTED_LEDGER_REL);
    if !ledger.is_file() {
        return;
    }
    let doc = parse_pv_file(&ledger);
    assert!(ml::validate_ledger(&doc).is_empty());
    let r = run_cli(&[s("adjudicate"), s("--ledger"), written_path(&ledger)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("adjudicate=ok"), "{}", r.stdout);
}
