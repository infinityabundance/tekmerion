//! Native port of `tests/test_reserve_populations.py` (21 tests).
//! Exercises the native `tekmerion::tools::reserve_populations` module and
//! native CLI; all fixture trees are temporary and no proof path is read.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::reserve_populations as rp;
use tekmerion::tools::reserve_scope;

use crate::support::*;

const CLASSES: [&str; 2] = ["shape_alpha", "shape_beta"];

fn verdict_line(theorem: &str) -> String {
    format!(
        "===VERDICT=== status=checked theorem={theorem} \
conclusion_sha256=1111111111111111111111111111111111111111111111111111111111111111 \
hyp=0 frees=0 axiom_mask=1,2,3 \
object_sha256=2222222222222222222222222222222222222222222222222222222222222222"
    )
}

fn fixture_tasks() -> Vec<String> {
    (0..33)
        .map(|i| format!("x86.op{i:02}.T{i:02}_CORRECT"))
        .collect()
}

fn write_json(path: &Path, value: &PValue) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, rp::canonical_text(value)).unwrap();
}

struct Fixture {
    root: PathBuf,
    tasks: Vec<String>,
    reserve_path: PathBuf,
    reserve_file_sha: String,
    task_list_sha: String,
    spent_path: PathBuf,
    classification_path: PathBuf,
    witnesses_path: PathBuf,
    registry_path: PathBuf,
}

impl Fixture {
    fn new(root: &Path) -> Fixture {
        let tasks = fixture_tasks();
        let axis_a = root.join("research/axis-a");
        fs::create_dir_all(&axis_a).unwrap();
        fs::create_dir_all(root.join("research/receipts")).unwrap();
        fs::create_dir_all(root.join("research/experiments/xcii678")).unwrap();
        fs::create_dir_all(root.join("research/sealed")).unwrap();
        let task_list_sha = sha256_text(&format!("{}\n", tasks.join("\n")));
        let reserve = PValue::obj(vec![
            ("schema", PValue::str("tekmerion.sealed-reserve.v1")),
            ("generated_for", PValue::str("fixture")),
            ("seed", PValue::str("fixture")),
            ("seed_sha256", PValue::str("0".repeat(64))),
            ("size", PValue::int(tasks.len() as i64)),
            ("algorithm", PValue::str("fixture")),
            ("filter", PValue::str("fixture")),
            (
                "tasks",
                PValue::Arr(tasks.iter().map(|t| PValue::str(t.clone())).collect()),
            ),
            ("sha256", PValue::str(task_list_sha.clone())),
        ]);
        let reserve_path = axis_a.join("sealed-reserve.json");
        write_json(&reserve_path, &reserve);
        let reserve_file_sha = sha256_file(&reserve_path);

        let spent = PValue::obj(vec![
            ("schema", PValue::str("tekmerion.sealed-reserve-spent/v1")),
            ("generated_for", PValue::str("fixture")),
            ("active_size", PValue::int(tasks.len() as i64)),
            ("active_file_sha256", PValue::str(reserve_file_sha.clone())),
            (
                "active_task_list_sha256",
                PValue::str(task_list_sha.clone()),
            ),
            (
                "spent",
                PValue::obj(vec![(
                    "x86.spent_fixture.SPENT_FIXTURE_CORRECT",
                    PValue::str("fixture spent id (not active)"),
                )]),
            ),
        ]);
        let spent_path = axis_a.join("sealed-reserve-spent.json");
        write_json(&spent_path, &spent);

        let mut rows = Vec::new();
        for (index, task) in tasks.iter().enumerate() {
            let shape = if index < 5 {
                "shape_alpha"
            } else {
                "shape_beta"
            };
            rows.push(PValue::obj(vec![
                ("task", PValue::str(task.clone())),
                ("arch", PValue::str("x86")),
                ("op", PValue::str(format!("op{index:02}"))),
                ("family", PValue::str("")),
                ("query_shape_class", PValue::str(shape)),
                (
                    "query_sha256",
                    PValue::str(sha256_text(&format!("{task} public query"))),
                ),
            ]));
        }
        let classification_path =
            root.join("research/experiments/xcii678/reserve-classification.json");
        write_json(
            &classification_path,
            &PValue::obj(vec![
                ("schema", PValue::str("fixture-classification")),
                ("generated_by", PValue::str("fixture")),
                ("rows", PValue::Arr(rows)),
            ]),
        );
        let witnesses_path = axis_a.join("reserve-shape-witnesses.json");
        let fixture = Fixture {
            root: root.to_path_buf(),
            tasks,
            reserve_path,
            reserve_file_sha,
            task_list_sha,
            spent_path,
            classification_path,
            witnesses_path,
            registry_path: root.join("research/sealed/reserve-populations.json"),
        };
        fixture.write_witnesses(&[]);
        fixture
    }

    fn write_witnesses(&self, entries: &[(&str, Vec<PValue>)]) {
        let mut classes = Vec::new();
        for shape in CLASSES {
            let witnesses = entries
                .iter()
                .find(|(name, _)| *name == shape)
                .map(|(_, w)| w.clone())
                .unwrap_or_default();
            classes.push((
                shape,
                PValue::obj(vec![
                    (
                        "typed_query_shape",
                        PValue::str(format!("fixture typed query shape {shape}")),
                    ),
                    ("witnesses", PValue::Arr(witnesses.clone())),
                    (
                        "reason",
                        PValue::str(if witnesses.is_empty() {
                            "fixture class"
                        } else {
                            "fixture witnesses"
                        }),
                    ),
                ]),
            ));
        }
        write_json(
            &self.witnesses_path,
            &PValue::obj(vec![
                ("schema", PValue::str(reserve_scope::SCHEMA)),
                ("classes", PValue::obj(classes)),
            ]),
        );
    }

    fn make_witness(&self, shape: &str, opts: WOpts<'_>) -> PValue {
        let tag = format!("{shape}_{}", opts.source_class).replace('_', "");
        let task = match opts.task {
            Some(task) => task.to_string(),
            None => format!(
                "x86.{}_routine_{shape}.{}_CORRECT",
                opts.source_class,
                tag.to_uppercase()
            ),
        };
        let theorem = match opts.theorem {
            Some(theorem) => theorem.to_string(),
            None => task.rsplit('.').next().unwrap_or(&task).to_string(),
        };
        let routine = match opts.routine {
            Some(routine) => routine.to_string(),
            None => task
                .rsplit_once('.')
                .map(|(left, _)| left.to_string())
                .unwrap_or_else(|| task.clone()),
        };
        let line = verdict_line(&theorem);
        let hash_tag = &sha256_text(&task)[..12];
        let receipt_rel = format!("research/receipts/fixture-{tag}-{hash_tag}.md");
        let receipt_path = self.root.join(&receipt_rel);
        if let Some(parent) = receipt_path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(
            &receipt_path,
            format!("# Fixture receipt\n\n```text\n{line}\n```\n"),
        )
        .unwrap();
        let mut witness = PValue::obj(vec![
            ("task", PValue::str(task)),
            ("routine", PValue::str(routine)),
            ("theorem", PValue::str(theorem)),
            ("source_class", PValue::str(opts.source_class)),
            ("arch", PValue::str(opts.arch)),
            ("verdict", PValue::str(opts.verdict)),
            ("verdict_line", PValue::str(line)),
            ("verdict_receipt", PValue::str(receipt_rel)),
            (
                "verdict_receipt_sha256",
                PValue::str(sha256_file(&receipt_path)),
            ),
        ]);
        if let Some(human) = opts.human_proof_consulted {
            witness.set("human_proof_consulted", PValue::Bool(human));
        }
        witness
    }

    fn build_and_write(&self, preserve_existing: bool) -> PValue {
        let existing = if preserve_existing && self.registry_path.is_file() {
            Some(parse_pv_file(&self.registry_path))
        } else {
            None
        };
        let doc = rp::build_registry(
            &self.root,
            existing.as_ref(),
            "v1",
            &rp::BuildOverrides::default(),
        )
        .expect("build registry");
        fs::write(&self.registry_path, rp::canonical_text(&doc)).unwrap();
        doc
    }

    fn write_versioned(&self, path: &Path, version: &str, preserve_existing: bool) -> PValue {
        let existing = if preserve_existing && path.is_file() {
            Some(parse_pv_file(path))
        } else {
            None
        };
        let overrides = rp::BuildOverrides::default();
        let doc = match version {
            "v2" => rp::build_registry_v2(&self.root, existing.as_ref(), &overrides),
            "v3" => rp::build_registry_v3(&self.root, existing.as_ref(), &overrides),
            other => panic!("unsupported version {other}"),
        }
        .expect("build versioned registry");
        fs::write(path, rp::canonical_text(&doc)).unwrap();
        doc
    }

    fn make_b_protocol(&self, name: &str) -> PathBuf {
        let protocol_path = self.root.join(format!("research/sealed/{name}.json"));
        let anchor_rel = format!("research/sealed/{name}.json.ots");
        let anchor_path = self.root.join(&anchor_rel);
        if let Some(parent) = anchor_path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&anchor_path, b"fixture-ots-anchor\n").unwrap();
        write_json(
            &protocol_path,
            &PValue::obj(vec![
                ("schema", PValue::str(rp::B_PROTOCOL_SCHEMA)),
                ("population", PValue::str("B")),
                ("status", PValue::str("preregistered")),
                ("preregistered_before_run", PValue::Bool(true)),
                (
                    "registry_sha256",
                    PValue::str(sha256_file(&self.registry_path)),
                ),
                (
                    "reserve_file_sha256",
                    PValue::str(self.reserve_file_sha.clone()),
                ),
                (
                    "reserve_task_list_sha256",
                    PValue::str(self.task_list_sha.clone()),
                ),
                (
                    "anchor",
                    PValue::obj(vec![
                        ("ots_path", PValue::str(anchor_rel)),
                        ("ots_sha256", PValue::str(sha256_file(&anchor_path))),
                    ]),
                ),
            ]),
        );
        protocol_path
    }
}

struct WOpts<'a> {
    source_class: &'a str,
    task: Option<&'a str>,
    routine: Option<&'a str>,
    theorem: Option<&'a str>,
    arch: &'a str,
    human_proof_consulted: Option<bool>,
    verdict: &'a str,
}

impl<'a> Default for WOpts<'a> {
    fn default() -> Self {
        WOpts {
            source_class: "exposed",
            task: None,
            routine: None,
            theorem: None,
            arch: "x86",
            human_proof_consulted: None,
            verdict: "checked",
        }
    }
}

fn sorted_tasks(tasks: &[String]) -> Vec<String> {
    let mut out = tasks.to_vec();
    out.sort();
    out
}

fn expected_prefix(tasks: &[String]) -> Vec<String> {
    sorted_tasks(&tasks[..5].to_vec())
}

fn rows_of(doc: &PValue) -> &[PValue] {
    doc.get("rows").and_then(PValue::as_arr).expect("rows")
}

fn row_for<'a>(doc: &'a PValue, task: &str) -> &'a PValue {
    rows_of(doc)
        .iter()
        .find(|row| row.get_str("task") == Some(task))
        .unwrap_or_else(|| panic!("row {task} missing"))
}

fn assert_selection_err(result: Result<PValue, rp::PopError>, label: &str) {
    match result {
        Err(rp::PopError::Selection(_)) => {}
        other => panic!("{label}: expected selection refusal, got {other:?}"),
    }
}

fn assert_population_err<T: std::fmt::Debug>(result: Result<T, rp::PopError>, label: &str) {
    match result {
        Err(rp::PopError::Population(_)) => {}
        other => panic!("{label}: expected population error, got {other:?}"),
    }
}

fn check_map_hashes(paths: &[&Path]) -> std::collections::BTreeMap<PathBuf, String> {
    paths
        .iter()
        .map(|path| (path.to_path_buf(), sha256_file(path)))
        .collect()
}

#[test]
fn thirty_three_remaining_preserved_and_wrong_size_refused() {
    let tmp = TempDir::new("rp-33");
    let fixture = Fixture::new(tmp.path());
    let doc = fixture.build_and_write(false);
    assert_eq!(pv_i64(&doc, &["counts", "total"]), 33);
    let pa = pv_strings(&doc, &["partition", "A"]);
    let pb = pv_strings(&doc, &["partition", "B"]);
    assert_eq!(pa.len() + pb.len(), 33);
    assert_eq!(pv_i64(&doc, &["partition", "total"]), 33);
    assert_eq!(pv_bool(&doc, &["partition", "disjoint"]), true);
    assert_eq!(pv_bool(&doc, &["partition", "exhaustive"]), true);
    assert_eq!(pv_i64(&doc, &["sources", "reserve", "size"]), 33);
    assert_eq!(pv_i64(&doc, &["sources", "spent", "spent_count"]), 1);
    assert_eq!(pv_bool(&doc, &["spend", "reserve_spent"]), false);
    assert_eq!(pv_i64(&doc, &["counts", "reserve_spent_this_operation"]), 0);

    let mut reserve = parse_pv_file(&fixture.reserve_path);
    let mut tasks = pv_strings(&reserve, &["tasks"]);
    tasks.push("x86.extra.EXTRA_CORRECT".to_string());
    tasks.sort();
    let new_sha = sha256_text(&format!("{}\n", tasks.join("\n")));
    reserve.set(
        "tasks",
        PValue::Arr(tasks.iter().map(|t| PValue::str(t.clone())).collect()),
    );
    reserve.set("size", PValue::int(tasks.len() as i64));
    reserve.set("sha256", PValue::str(new_sha));
    write_json(&fixture.reserve_path, &reserve);
    assert_population_err(rp::load_reserve(&fixture.root, None), "load reserve 34");
}

#[test]
fn partition_is_deterministic_and_all_held_without_witness() {
    let tmp = TempDir::new("rp-partition");
    let fixture = Fixture::new(tmp.path());
    let doc1 = fixture.build_and_write(false);
    let text1 = fs::read(&fixture.registry_path).unwrap();
    let doc2 = fixture.build_and_write(false);
    let text2 = fs::read(&fixture.registry_path).unwrap();
    assert_eq!(text1, text2);
    assert_eq!(rp::canonical_text(&doc1), rp::canonical_text(&doc2));
    assert!(pv_strings(&doc1, &["partition", "A"]).is_empty());
    assert_eq!(
        pv_strings(&doc1, &["partition", "B"]),
        sorted_tasks(&fixture.tasks)
    );
    assert_eq!(pv_i64(&doc1, &["counts", "assigned_A"]), 0);
    assert_eq!(pv_i64(&doc1, &["counts", "assigned_B"]), 33);
    assert_eq!(pv_i64(&doc1, &["counts", "eligible_A"]), 0);
    assert_eq!(pv_i64(&doc1, &["counts", "eligible_B"]), 0);
    assert_eq!(pv_i64(&doc1, &["counts", "spendable_total"]), 0);
    for row in rows_of(&doc1) {
        assert_eq!(row.get_str("assigned_population"), Some("B"));
        assert_eq!(row.get_bool("shape_supported_at_registration"), Some(false));
        assert_eq!(row.get_bool("shape_supported_now"), Some(false));
        assert_eq!(
            row.get("eligibility").and_then(|e| e.get_bool("eligible")),
            Some(false)
        );
        assert_eq!(row.get_bool("spendable"), Some(false));
    }
    let checked =
        rp::verify_registry(&fixture.root, &fixture.registry_path).expect("verify registry");
    assert_eq!(pv_i64(&checked, &["counts", "total"]), 33);
}

#[test]
fn population_a_selection_requires_same_shape_witness() {
    let tmp = TempDir::new("rp-popA");
    let fixture = Fixture::new(tmp.path());
    fixture.build_and_write(false);
    let empty = rp::select_population("A", &fixture.root, None, None, None).expect("select A");
    assert!(pv_strings(&empty, &["eligible_ids_sorted"]).is_empty());
    assert!(pv_strings(&empty, &["selected_task_ids"]).is_empty());
    assert_eq!(pv_bool(&empty, &["spend_permitted"]), false);
    assert_eq!(pv_bool(&empty, &["spent"]), false);

    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness])]);
    let doc = fixture.build_and_write(false);
    let expected_a = expected_prefix(&fixture.tasks);
    assert_eq!(pv_strings(&doc, &["partition", "A"]), expected_a);
    assert_eq!(
        pv_strings(&doc, &["partition", "B"]),
        sorted_tasks(&fixture.tasks[5..])
    );
    assert_eq!(pv_i64(&doc, &["counts", "eligible_A"]), 5);
    for row in rows_of(&doc) {
        let task = row.get_str("task").unwrap_or("");
        if expected_a.iter().any(|t| t == task) {
            assert_eq!(row.get_str("assigned_population"), Some("A"));
            assert_eq!(
                row.get("eligibility").and_then(|e| e.get_bool("eligible")),
                Some(true)
            );
            assert_eq!(row.get_bool("spendable"), Some(true));
        } else {
            assert_eq!(row.get_str("assigned_population"), Some("B"));
            assert_eq!(
                row.get("eligibility").and_then(|e| e.get_bool("eligible")),
                Some(false)
            );
            assert_eq!(row.get_bool("spendable"), Some(false));
        }
    }
    let selected = rp::select_population("A", &fixture.root, None, None, None).expect("select");
    assert_eq!(pv_strings(&selected, &["eligible_ids_sorted"]), expected_a);
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_a[..4].to_vec()
    );
    assert_eq!(pv_bool(&selected, &["spend_permitted"]), true);
    assert_eq!(pv_bool(&selected, &["spent"]), false);
    let selected_two =
        rp::select_population("A", &fixture.root, None, Some(2), None).expect("select 2");
    assert_eq!(
        pv_strings(&selected_two, &["selected_task_ids"]),
        expected_a[..2].to_vec()
    );
    let selected_zero =
        rp::select_population("A", &fixture.root, None, Some(0), None).expect("select 0");
    assert!(pv_strings(&selected_zero, &["selected_task_ids"]).is_empty());
    assert_selection_err(
        rp::select_population("A", &fixture.root, None, Some(5), None),
        "cap 5",
    );
    assert_selection_err(
        rp::select_population("A", &fixture.root, None, Some(-1), None),
        "cap -1",
    );
    let arm_witness = fixture.make_witness(
        "shape_alpha",
        WOpts {
            arch: "arm",
            ..Default::default()
        },
    );
    fixture.write_witnesses(&[("shape_alpha", vec![arm_witness])]);
    let doc_arm = fixture.build_and_write(false);
    assert_eq!(pv_i64(&doc_arm, &["counts", "eligible_A"]), 0);
    let selected_arm = rp::select_population("A", &fixture.root, None, None, None).expect("select");
    assert!(pv_strings(&selected_arm, &["selected_task_ids"]).is_empty());
}

#[test]
fn population_b_refuses_without_private_dev_witness_or_protocol() {
    let tmp = TempDir::new("rp-popB");
    let fixture = Fixture::new(tmp.path());
    fixture.build_and_write(false);
    assert_selection_err(
        rp::select_population("B", &fixture.root, None, None, None),
        "B no protocol",
    );
    let protocol = fixture.make_b_protocol("population-b-protocol");
    assert_selection_err(
        rp::select_population("B", &fixture.root, None, None, Some(&protocol)),
        "B no witness",
    );
    assert_selection_err(
        rp::select_population("B", &fixture.root, None, Some(5), Some(&protocol)),
        "B cap 5",
    );
    let exposed = fixture.make_witness("shape_beta", WOpts::default());
    fixture.write_witnesses(&[("shape_beta", vec![exposed.clone()])]);
    fixture.build_and_write(true);
    let protocol = fixture.make_b_protocol("population-b-protocol-v2");
    assert_selection_err(
        rp::select_population("B", &fixture.root, None, None, Some(&protocol)),
        "B exposed only",
    );
    let bad_private = fixture.make_witness(
        "shape_beta",
        WOpts {
            source_class: "private_dev_corpus",
            human_proof_consulted: Some(true),
            ..Default::default()
        },
    );
    fixture.write_witnesses(&[("shape_beta", vec![exposed.clone(), bad_private])]);
    let doc_bad = fixture.build_and_write(true);
    assert_eq!(
        pv_i64(&doc_bad, &["counts", "private_dev_witness_ready_B"]),
        0
    );
    let protocol = fixture.make_b_protocol("population-b-protocol-v3");
    assert_selection_err(
        rp::select_population("B", &fixture.root, None, None, Some(&protocol)),
        "B human consulted",
    );
    let self_referential = fixture.make_witness(
        "shape_beta",
        WOpts {
            source_class: "private_dev_corpus",
            task: Some(&fixture.tasks[5]),
            human_proof_consulted: Some(false),
            ..Default::default()
        },
    );
    fixture.write_witnesses(&[("shape_beta", vec![exposed.clone(), self_referential])]);
    let doc_self = fixture.build_and_write(true);
    assert_eq!(
        pv_i64(&doc_self, &["counts", "private_dev_witness_ready_B"]),
        0
    );
    let private = fixture.make_witness(
        "shape_beta",
        WOpts {
            source_class: "private_dev_corpus",
            human_proof_consulted: Some(false),
            ..Default::default()
        },
    );
    fixture.write_witnesses(&[("shape_beta", vec![exposed, private])]);
    let doc_private = fixture.build_and_write(true);
    assert!(pv_strings(&doc_private, &["partition", "A"]).is_empty());
    assert_eq!(pv_i64(&doc_private, &["counts", "assigned_B"]), 33);
    assert_eq!(
        pv_i64(&doc_private, &["counts", "private_dev_witness_ready_B"]),
        28
    );
    assert_eq!(pv_i64(&doc_private, &["counts", "eligible_B"]), 0);
    for row in rows_of(&doc_private) {
        let task = row.get_str("task").unwrap_or("");
        if fixture.tasks[5..].iter().any(|t| t == task) {
            assert_eq!(row.get_str("assigned_population"), Some("B"));
            assert_eq!(row.get_bool("private_dev_witness_ready"), Some(true));
            assert_eq!(row.get_bool("migration_blocked"), Some(true));
            assert_eq!(
                row.get("eligibility").and_then(|e| e.get_bool("eligible")),
                Some(false)
            );
            assert_eq!(row.get_bool("spendable"), Some(false));
        }
    }
    let selected_a = rp::select_population("A", &fixture.root, None, None, None).expect("A");
    assert!(pv_strings(&selected_a, &["selected_task_ids"]).is_empty());
    assert_selection_err(
        rp::select_population("B", &fixture.root, None, None, None),
        "B no protocol after witness",
    );
    let protocol = fixture.make_b_protocol("population-b-protocol-final");
    let selected = rp::select_population("B", &fixture.root, None, Some(3), Some(&protocol))
        .expect("B selected");
    let expected_b = sorted_tasks(&fixture.tasks[5..]);
    assert_eq!(pv_strings(&selected, &["eligible_ids_sorted"]), expected_b);
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_b[..3].to_vec()
    );
    assert_eq!(pv_bool(&selected, &["spend_permitted"]), true);
    assert_eq!(pv_bool(&selected, &["spent"]), false);
    let mut protocol_doc = parse_pv_file(&protocol);
    protocol_doc.set("registry_sha256", PValue::str("0".repeat(64)));
    write_json(&protocol, &protocol_doc);
    assert_selection_err(
        rp::select_population("B", &fixture.root, None, None, Some(&protocol)),
        "B stale protocol",
    );
}

#[test]
fn tamper_and_drift_rejection() {
    let tmp = TempDir::new("rp-tamper");
    let fixture = Fixture::new(tmp.path());
    fixture.build_and_write(false);
    rp::verify_registry(&fixture.root, &fixture.registry_path).expect("initial verify");
    let mut doc = parse_pv_file(&fixture.registry_path);
    if let Some(rows) = doc.get_mut("rows").and_then(|v| match v {
        PValue::Arr(items) => Some(items),
        _ => None,
    }) {
        rows[0].set("assigned_population", PValue::str("A"));
    }
    fs::write(&fixture.registry_path, rp::canonical_text(&doc)).unwrap();
    assert_population_err(
        rp::verify_registry(&fixture.root, &fixture.registry_path),
        "tampered assignment",
    );
    assert_population_err(
        rp::select_population("A", &fixture.root, None, None, None),
        "select tampered assignment",
    );
    fixture.build_and_write(false);
    let mut doc = parse_pv_file(&fixture.registry_path);
    if let Some(rows) = doc.get_mut("rows").and_then(|v| match v {
        PValue::Arr(items) => Some(items),
        _ => None,
    }) {
        rows[0].set("spendable", PValue::Bool(true));
    }
    fs::write(&fixture.registry_path, rp::canonical_text(&doc)).unwrap();
    assert_population_err(
        rp::verify_registry(&fixture.root, &fixture.registry_path),
        "tampered spendable",
    );
    fixture.build_and_write(false);
    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness])]);
    assert_population_err(
        rp::verify_registry(&fixture.root, &fixture.registry_path),
        "witness drift",
    );
    assert_population_err(
        rp::select_population("A", &fixture.root, None, None, None),
        "select witness drift",
    );
}

#[test]
fn selection_excludes_spent_and_attempt_history_spent_ids() {
    let tmp = TempDir::new("rp-spent");
    let fixture = Fixture::new(tmp.path());
    fixture.build_and_write(false);
    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness])]);
    fixture.build_and_write(false);
    let expected_a = expected_prefix(&fixture.tasks);
    let spent_target = expected_a[0].clone();
    let archive_reserve = fixture.root.join("research/axis-a/sealed-reserve-v1.json");
    fs::write(&archive_reserve, fs::read(&fixture.reserve_path).unwrap()).unwrap();
    let archive_spent = fixture
        .root
        .join("research/axis-a/sealed-reserve-spent-pre.json");
    fs::write(&archive_spent, fs::read(&fixture.spent_path).unwrap()).unwrap();
    let mut reserve = parse_pv_file(&fixture.reserve_path);
    let remaining: Vec<String> = pv_strings(&reserve, &["tasks"])
        .into_iter()
        .filter(|t| t != &spent_target)
        .collect();
    let new_sha = sha256_text(&format!("{}\n", remaining.join("\n")));
    reserve.set(
        "tasks",
        PValue::Arr(remaining.iter().map(|t| PValue::str(t.clone())).collect()),
    );
    reserve.set("size", PValue::int(remaining.len() as i64));
    reserve.set("sha256", PValue::str(new_sha.clone()));
    write_json(&fixture.reserve_path, &reserve);
    let mut spent = parse_pv_file(&fixture.spent_path);
    spent.set("active_size", PValue::int(remaining.len() as i64));
    spent.set(
        "active_file_sha256",
        PValue::str(sha256_file(&fixture.reserve_path)),
    );
    spent.set("active_task_list_sha256", PValue::str(new_sha));
    if let Some(map) = spent.get_mut("spent").and_then(PValue::as_obj_mut) {
        map.push((spent_target.clone(), PValue::str("fixture spend")));
    }
    spent.set(
        "attempts",
        PValue::Arr(vec![PValue::obj(vec![
            ("attempt", PValue::int(1)),
            ("target", PValue::str(spent_target.clone())),
            ("status", PValue::str("spent")),
        ])]),
    );
    write_json(&fixture.spent_path, &spent);
    let selected =
        rp::select_population("A", &fixture.root, None, None, None).expect("select after spend");
    assert_eq!(
        pv_strings(&selected, &["eligible_ids_sorted"]),
        expected_a[1..].to_vec()
    );
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_a[1..].to_vec()
    );
    assert_eq!(
        pv_strings(&selected, &["spent_excluded_ids_sorted"]),
        vec![spent_target.clone()]
    );
    assert!(!pv_strings(&selected, &["eligible_ids_sorted"]).contains(&spent_target));
    assert!(!pv_strings(&selected, &["selected_task_ids"]).contains(&spent_target));

    if let Some(map) = spent.get_mut("spent").and_then(PValue::as_obj_mut) {
        map.retain(|(key, _)| key != &spent_target);
    }
    write_json(&fixture.spent_path, &spent);
    let analysis = rp::analyze_spent_ledger(&spent).expect("analysis");
    assert!(pv_strings(&analysis, &["current_spent_ids_sorted"]).contains(&spent_target));
    let selected_history =
        rp::select_population("A", &fixture.root, None, None, None).expect("select history");
    assert_eq!(
        pv_strings(&selected_history, &["eligible_ids_sorted"]),
        expected_a[1..].to_vec()
    );
    assert_eq!(
        pv_strings(&selected_history, &["spent_excluded_ids_sorted"]),
        vec![spent_target]
    );
}

#[test]
fn selection_treats_void_restored_target_as_active_and_eligible() {
    let tmp = TempDir::new("rp-void");
    let fixture = Fixture::new(tmp.path());
    fixture.build_and_write(false);
    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness])]);
    fixture.build_and_write(false);
    let expected_a = expected_prefix(&fixture.tasks);
    let restored_target = expected_a[0].clone();
    let archive_spent = fixture
        .root
        .join("research/axis-a/sealed-reserve-spent-pre.json");
    fs::write(&archive_spent, fs::read(&fixture.spent_path).unwrap()).unwrap();
    let mut spent = parse_pv_file(&fixture.spent_path);
    let void_entry = PValue::obj(vec![
        ("attempt", PValue::int(1)),
        ("target", PValue::str(restored_target.clone())),
        ("status", PValue::str("voided")),
        ("returned_to_active_reserve", PValue::Bool(true)),
    ]);
    spent.set("voids", PValue::Arr(vec![void_entry.clone()]));
    spent.set("attempts", PValue::Arr(vec![void_entry]));
    write_json(&fixture.spent_path, &spent);
    let analysis = rp::analyze_spent_ledger(&spent).expect("analysis");
    assert!(pv_strings(&analysis, &["voided_but_restored_ids_sorted"]).contains(&restored_target));
    assert!(!pv_strings(&analysis, &["current_spent_ids_sorted"]).contains(&restored_target));
    let selected =
        rp::select_population("A", &fixture.root, None, None, None).expect("select restored");
    assert_eq!(pv_strings(&selected, &["eligible_ids_sorted"]), expected_a);
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_a[..4].to_vec()
    );
    assert!(pv_strings(&selected, &["spent_excluded_ids_sorted"]).is_empty());
    assert_eq!(
        pv_strings(&selected, &["voided_but_restored_ids_sorted"]),
        vec![restored_target]
    );
}

#[test]
fn selection_and_registration_do_not_mutate_state() {
    let tmp = TempDir::new("rp-nomutate");
    let fixture = Fixture::new(tmp.path());
    fixture.build_and_write(false);
    let protocol = fixture.make_b_protocol("population-b-protocol");
    let watched: Vec<PathBuf> = vec![
        fixture.reserve_path.clone(),
        fixture.spent_path.clone(),
        fixture.witnesses_path.clone(),
        fixture.classification_path.clone(),
        fixture.registry_path.clone(),
    ];
    let watched_refs: Vec<&Path> = watched.iter().map(|p| p.as_path()).collect();
    let before = check_map_hashes(&watched_refs);
    let _ = rp::select_population("A", &fixture.root, None, None, None).expect("select A");
    assert_selection_err(
        rp::select_population("B", &fixture.root, None, None, Some(&protocol)),
        "select B",
    );
    fixture.build_and_write(true);
    let after = check_map_hashes(&watched_refs);
    assert_eq!(before, after);
}

#[test]
fn json_schema_shape_and_protocol_fields() {
    let tmp = TempDir::new("rp-schema");
    let fixture = Fixture::new(tmp.path());
    let doc = fixture.build_and_write(false);
    for key in [
        "schema",
        "generated_for",
        "generated_by",
        "protocol_version",
        "freeze_policy",
        "sources",
        "partition",
        "populations",
        "rules",
        "counts",
        "spend",
        "rows",
    ] {
        assert!(doc.get(key).is_some(), "missing top-level {key}");
    }
    assert_eq!(doc.get_str("schema"), Some(rp::SCHEMA));
    for population in ["A", "B"] {
        let pop = pv_path(&doc, &["populations", population]);
        for key in [
            "label",
            "purpose",
            "definition",
            "assigned_ids_sorted",
            "assigned_count",
            "eligibility_rule",
            "selection_rule",
            "ordering",
            "max_targets",
            "current_eligible_ids_sorted",
            "current_eligible_count",
            "spendable_ids_sorted",
            "spend_permitted",
            "spend_statement",
        ] {
            assert!(pop.get(key).is_some(), "{population}.{key}");
        }
        assert_eq!(pop.get_i64("max_targets"), Some(4));
        assert_eq!(pop.get_bool("spend_permitted"), Some(false));
    }
    assert_eq!(
        pv_bool(
            &doc,
            &["populations", "B", "requires_private_dev_corpus_witness"]
        ),
        true
    );
    assert_eq!(
        pv_bool(
            &doc,
            &[
                "populations",
                "B",
                "requires_separate_preregistered_protocol"
            ]
        ),
        true
    );
    assert_eq!(
        pv_str(&doc, &["populations", "B", "separate_protocol_schema"]),
        rp::B_PROTOCOL_SCHEMA
    );
    let row_fields = [
        "task",
        "arch",
        "op",
        "family",
        "query_shape_class",
        "query_sha256",
        "assigned_population",
        "assignment_reason",
        "shape_supported_at_registration",
        "shape_supported_now",
        "eligibility",
        "spendable",
        "spend_block_reason",
    ];
    for row in rows_of(&doc) {
        for field in row_fields {
            assert!(row.get(field).is_some(), "row missing {field}");
        }
        assert_eq!(row.get_bool("spendable"), Some(false));
    }
    let rules = pv_path(&doc, &["rules"]);
    for key in [
        "ordering",
        "batch_cap",
        "no_retry",
        "no_cherry_pick",
        "no_rerun",
        "no_spend_without_witness",
        "no_silent_migration",
        "static_classification_no_human_proofs",
        "result_schema",
        "exposure_accounting",
        "preflight_gates",
        "isolation_rules",
    ] {
        assert!(rules.get(key).is_some(), "rules missing {key}");
    }
    let columns = pv_strings(&doc, &["rules", "result_schema", "columns"]);
    for name in ["emitted", "kernel_verdict", "session_count"] {
        assert!(columns.iter().any(|c| c == name), "columns missing {name}");
    }
    assert_eq!(
        pv_str(&doc, &["rules", "result_schema", "kernel_verdict_default"]),
        "not-run"
    );
    assert!(
        pv_str(&doc, &["rules", "result_schema", "session_count_note"]).contains("session_count")
    );
    assert!(pv_str(&doc, &["rules", "result_schema", "reporting_rule"]).contains("Never sum A+B"));
    let freeze = pv_path(&doc, &["freeze_policy"]);
    assert_eq!(freeze.get_bool("registry_has_no_self_hash"), Some(true));
    let anchor_sequence = pv_strings(&doc, &["freeze_policy", "anchor_sequence"])
        .join(" ")
        .to_lowercase();
    assert!(anchor_sequence.contains("before preflight"));
    assert!(anchor_sequence.contains("never edit"));
    assert!(anchor_sequence.contains("ots"));
}

#[test]
fn witness_validator_rejects_non_private_and_human_consulted() {
    let tmp = TempDir::new("rp-witness");
    let fixture = Fixture::new(tmp.path());
    let tasks_set: BTreeSet<String> = fixture.tasks.iter().cloned().collect();
    let exposed = fixture.make_witness("shape_beta", WOpts::default());
    let (ok, reason) = rp::validate_private_dev_witness(
        &exposed,
        &tasks_set,
        &tasks_set,
        &fixture.tasks[5],
        &fixture.root,
    );
    assert!(!ok);
    assert!(reason.contains("private_dev_corpus"), "{reason}");
    let private = fixture.make_witness(
        "shape_beta",
        WOpts {
            source_class: "private_dev_corpus",
            human_proof_consulted: Some(false),
            ..Default::default()
        },
    );
    let (ok, reason) = rp::validate_private_dev_witness(
        &private,
        &tasks_set,
        &tasks_set,
        &fixture.tasks[5],
        &fixture.root,
    );
    assert!(ok, "{reason}");
    let mut no_flag = private;
    pv_remove_key(&mut no_flag, "human_proof_consulted");
    let (ok, reason) = rp::validate_private_dev_witness(
        &no_flag,
        &tasks_set,
        &tasks_set,
        &fixture.tasks[5],
        &fixture.root,
    );
    assert!(!ok);
    assert!(reason.contains("human_proof_consulted"), "{reason}");
}

#[test]
fn v2_is_versioned_witness_backed_and_checks_without_spend() {
    let tmp = TempDir::new("rp-v2");
    let fixture = Fixture::new(tmp.path());
    let v2_path = fixture
        .root
        .join("research/sealed/reserve-populations-v2.json");
    fixture.build_and_write(false);
    let v1_bytes = fs::read(&fixture.registry_path).unwrap();
    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness])]);
    let doc = fixture.write_versioned(&v2_path, "v2", false);
    assert_eq!(doc.get_str("schema"), Some(rp::SCHEMA_V2));
    assert_eq!(
        doc.get_str("protocol_version"),
        Some("reserve-populations/v2")
    );
    assert_eq!(pv_i64(&doc, &["counts", "total"]), 33);
    assert_eq!(pv_i64(&doc, &["counts", "assigned_A"]), 5);
    assert_eq!(pv_i64(&doc, &["counts", "assigned_B"]), 28);
    assert_eq!(pv_i64(&doc, &["counts", "eligible_A"]), 5);
    assert_eq!(pv_i64(&doc, &["counts", "eligible_B"]), 0);
    assert_eq!(pv_i64(&doc, &["counts", "reserve_spent_this_operation"]), 0);
    let expected_a = expected_prefix(&fixture.tasks);
    assert_eq!(pv_strings(&doc, &["partition", "A"]), expected_a);
    assert_eq!(fs::read(&fixture.registry_path).unwrap(), v1_bytes);
    let checked = rp::verify_registry(&fixture.root, &v2_path).expect("verify v2");
    assert_eq!(pv_i64(&checked, &["counts", "eligible_A"]), 5);
    let watched = [
        fixture.reserve_path.as_path(),
        fixture.spent_path.as_path(),
        fixture.witnesses_path.as_path(),
        fixture.classification_path.as_path(),
        fixture.registry_path.as_path(),
        v2_path.as_path(),
    ];
    let before = check_map_hashes(&watched);
    let selected =
        rp::select_population("A", &fixture.root, Some(&v2_path), None, None).expect("select v2");
    assert_eq!(pv_strings(&selected, &["eligible_ids_sorted"]), expected_a);
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_a[..4].to_vec()
    );
    assert_eq!(pv_bool(&selected, &["spend_permitted"]), true);
    assert_eq!(pv_bool(&selected, &["spent"]), false);
    assert_eq!(check_map_hashes(&watched), before);
    fixture.write_versioned(&v2_path, "v2", true);
    assert_eq!(
        fs::read_to_string(&v2_path).unwrap(),
        rp::canonical_text(&doc)
    );
}

#[test]
fn v2_rejects_source_drift_and_unknown_schema() {
    let tmp = TempDir::new("rp-v2drift");
    let fixture = Fixture::new(tmp.path());
    let v2_path = fixture
        .root
        .join("research/sealed/reserve-populations-v2.json");
    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness.clone()])]);
    fixture.write_versioned(&v2_path, "v2", false);
    rp::verify_registry(&fixture.root, &v2_path).expect("verify v2");
    let other = fixture.make_witness("shape_beta", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness]), ("shape_beta", vec![other])]);
    assert_population_err(
        rp::verify_registry(&fixture.root, &v2_path),
        "v2 source drift",
    );
    let v1 = fixture.build_and_write(false);
    fs::write(&fixture.registry_path, rp::canonical_text(&v1)).unwrap();
    let rc = rp::run_cli(&strings(&[
        "--root",
        fixture.root.to_str().unwrap(),
        "--write",
        "--schema-version",
        "v2",
        "--registry",
        fixture.registry_path.to_str().unwrap(),
    ]));
    assert_eq!(rc, 1);
    let mut bad = parse_pv_file(&v2_path);
    bad.set("schema", PValue::str("tekmerion.reserve-populations/v9"));
    fs::write(&v2_path, rp::canonical_text(&bad)).unwrap();
    let rc = rp::run_cli(&strings(&[
        "--root",
        fixture.root.to_str().unwrap(),
        "--check",
        "--registry",
        v2_path.to_str().unwrap(),
    ]));
    assert_eq!(rc, 1);
}

#[test]
fn v3_is_versioned_witness_backed_and_checks_without_spend() {
    let tmp = TempDir::new("rp-v3");
    let fixture = Fixture::new(tmp.path());
    let v3_path = fixture
        .root
        .join("research/sealed/reserve-populations-v3.json");
    fixture.build_and_write(false);
    let v1_bytes = fs::read(&fixture.registry_path).unwrap();
    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness])]);
    let doc = fixture.write_versioned(&v3_path, "v3", false);
    assert_eq!(doc.get_str("schema"), Some(rp::SCHEMA_V3));
    assert_eq!(
        doc.get_str("protocol_version"),
        Some("reserve-populations/v3")
    );
    assert_eq!(pv_i64(&doc, &["counts", "total"]), 33);
    assert_eq!(pv_i64(&doc, &["counts", "assigned_A"]), 5);
    assert_eq!(pv_i64(&doc, &["counts", "assigned_B"]), 28);
    assert_eq!(pv_i64(&doc, &["counts", "eligible_A"]), 5);
    assert_eq!(pv_i64(&doc, &["counts", "eligible_B"]), 0);
    assert_eq!(pv_i64(&doc, &["counts", "reserve_spent_this_operation"]), 0);
    let expected_a = expected_prefix(&fixture.tasks);
    assert_eq!(pv_strings(&doc, &["partition", "A"]), expected_a);
    assert_eq!(fs::read(&fixture.registry_path).unwrap(), v1_bytes);
    let checked = rp::verify_registry(&fixture.root, &v3_path).expect("verify v3");
    assert_eq!(pv_i64(&checked, &["counts", "eligible_A"]), 5);
    let watched = [
        fixture.reserve_path.as_path(),
        fixture.spent_path.as_path(),
        fixture.witnesses_path.as_path(),
        fixture.classification_path.as_path(),
        fixture.registry_path.as_path(),
        v3_path.as_path(),
    ];
    let before = check_map_hashes(&watched);
    let selected =
        rp::select_population("A", &fixture.root, Some(&v3_path), None, None).expect("select v3");
    assert_eq!(pv_strings(&selected, &["eligible_ids_sorted"]), expected_a);
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_a[..4].to_vec()
    );
    assert_eq!(pv_bool(&selected, &["spend_permitted"]), true);
    assert_eq!(pv_bool(&selected, &["spent"]), false);
    assert_eq!(check_map_hashes(&watched), before);
    fixture.write_versioned(&v3_path, "v3", true);
    assert_eq!(
        fs::read_to_string(&v3_path).unwrap(),
        rp::canonical_text(&doc)
    );
}

#[test]
fn v3_rejects_source_drift_and_unknown_schema() {
    let tmp = TempDir::new("rp-v3drift");
    let fixture = Fixture::new(tmp.path());
    let v3_path = fixture
        .root
        .join("research/sealed/reserve-populations-v3.json");
    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness.clone()])]);
    fixture.write_versioned(&v3_path, "v3", false);
    rp::verify_registry(&fixture.root, &v3_path).expect("verify v3");
    let other = fixture.make_witness("shape_beta", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness]), ("shape_beta", vec![other])]);
    assert_population_err(
        rp::verify_registry(&fixture.root, &v3_path),
        "v3 source drift",
    );
    let v1 = fixture.build_and_write(false);
    fs::write(&fixture.registry_path, rp::canonical_text(&v1)).unwrap();
    let rc = rp::run_cli(&strings(&[
        "--root",
        fixture.root.to_str().unwrap(),
        "--write",
        "--schema-version",
        "v3",
        "--registry",
        fixture.registry_path.to_str().unwrap(),
    ]));
    assert_eq!(rc, 1);
    let mut bad = parse_pv_file(&v3_path);
    bad.set("schema", PValue::str("tekmerion.reserve-populations/v9"));
    fs::write(&v3_path, rp::canonical_text(&bad)).unwrap();
    let rc = rp::run_cli(&strings(&[
        "--root",
        fixture.root.to_str().unwrap(),
        "--check",
        "--registry",
        v3_path.to_str().unwrap(),
    ]));
    assert_eq!(rc, 1);
}

fn write_v4_contracts(fixture: &Fixture, path: &Path, shape: &str) {
    let classification = parse_pv_file(&fixture.classification_path);
    let mut rows = Vec::new();
    for row in rows_of(&classification) {
        if row.get_str("query_shape_class") != Some(shape) {
            continue;
        }
        rows.push(PValue::obj(vec![
            ("task", row.get("task").unwrap().clone()),
            ("arch", row.get("arch").unwrap().clone()),
            ("query_shape_class", PValue::str(shape)),
            ("query_sha256", row.get("query_sha256").unwrap().clone()),
            ("v4_supported", PValue::Bool(true)),
            (
                "operation_class",
                PValue::str("forward_montgomery_conversion"),
            ),
            (
                "preconditions",
                PValue::obj(vec![
                    ("limb_count", PValue::int(4)),
                    ("guard_shape", PValue::str("unguarded")),
                    ("guard_bound_bits", PValue::Null),
                    (
                        "reduction_requirement",
                        PValue::str("forward_multiply_mod_reduction"),
                    ),
                ]),
            ),
            (
                "modulus_class",
                PValue::obj(vec![
                    ("residue_class", PValue::str("multi_limb")),
                    ("word_boundary_mersenne", PValue::Bool(false)),
                ]),
            ),
            ("derivation_reason", PValue::str("fixture")),
        ]));
    }
    write_json(
        path,
        &PValue::obj(vec![
            (
                "schema",
                PValue::str(reserve_scope::TARGET_CONTRACTS_SCHEMA_V4),
            ),
            (
                "rule_version",
                PValue::str(reserve_scope::WITNESS_RULE_VERSION_V4),
            ),
            ("rows", PValue::Arr(rows)),
        ]),
    );
}

fn matching_metadata() -> PValue {
    PValue::obj(vec![
        (
            "schema",
            PValue::str(reserve_scope::WITNESS_METADATA_SCHEMA_V4),
        ),
        (
            "rule_version",
            PValue::str(reserve_scope::WITNESS_RULE_VERSION_V4),
        ),
        (
            "operation_class",
            PValue::str("forward_montgomery_conversion"),
        ),
        (
            "preconditions",
            PValue::obj(vec![
                ("limb_count", PValue::int(4)),
                ("guard_shape", PValue::str("unguarded")),
                ("guard_bound_bits", PValue::Null),
                (
                    "reduction_requirement",
                    PValue::str("forward_multiply_mod_reduction"),
                ),
            ]),
        ),
        (
            "modulus_class",
            PValue::obj(vec![
                ("residue_class", PValue::str("multi_limb")),
                ("word_boundary_mersenne", PValue::Bool(false)),
            ]),
        ),
    ])
}

#[test]
fn v4_fixture_missing_metadata_refused_and_matching_accepted() {
    let tmp = TempDir::new("rp-v4");
    let fixture = Fixture::new(tmp.path());
    let contracts_path = fixture
        .root
        .join("research/axis-a/reserve-target-contracts-v4.json");
    write_v4_contracts(&fixture, &contracts_path, "shape_alpha");
    let witness = fixture.make_witness("shape_alpha", WOpts::default());
    fixture.write_witnesses(&[("shape_alpha", vec![witness])]);
    let v4_path = fixture
        .root
        .join("research/sealed/reserve-populations-v4.json");
    let overrides = rp::BuildOverrides::default();
    let doc_missing =
        rp::build_registry_v4(&fixture.root, None, &overrides).expect("v4 missing metadata");
    assert_eq!(doc_missing.get_str("schema"), Some(rp::SCHEMA_V4));
    assert_eq!(pv_i64(&doc_missing, &["counts", "eligible_A"]), 0);
    for row in rows_of(&doc_missing) {
        if row.get_str("query_shape_class") == Some("shape_alpha") {
            let reason = row.get_str("v4_reason").unwrap_or("");
            assert!(
                reason.contains("v4 metadata missing"),
                "row v4_reason: {reason}"
            );
        }
    }
    let mut witness_ok = fixture.make_witness("shape_alpha", WOpts::default());
    witness_ok.set("v4_metadata", matching_metadata());
    fixture.write_witnesses(&[("shape_alpha", vec![witness_ok])]);
    let doc = rp::build_registry_v4(&fixture.root, None, &overrides).expect("v4 accepted");
    let expected_a = expected_prefix(&fixture.tasks);
    assert_eq!(pv_i64(&doc, &["counts", "assigned_A"]), 5);
    assert_eq!(pv_i64(&doc, &["counts", "eligible_A"]), 5);
    assert_eq!(pv_strings(&doc, &["partition", "A"]), expected_a);
    if let Some(parent) = v4_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&v4_path, rp::canonical_text(&doc)).unwrap();
    let checked = rp::verify_registry(&fixture.root, &v4_path).expect("verify v4");
    assert_eq!(pv_i64(&checked, &["counts", "eligible_A"]), 5);
    let selected =
        rp::select_population("A", &fixture.root, Some(&v4_path), None, None).expect("select v4");
    assert_eq!(pv_strings(&selected, &["eligible_ids_sorted"]), expected_a);
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_a[..4].to_vec()
    );
    assert_eq!(pv_bool(&selected, &["spend_permitted"]), true);
    assert_eq!(pv_bool(&selected, &["spent"]), false);
    let doc_repeat =
        rp::build_registry_v4(&fixture.root, Some(&doc), &overrides).expect("v4 repeat");
    assert_eq!(rp::canonical_text(&doc_repeat), rp::canonical_text(&doc));
}

#[test]
fn committed_registry_preserves_historical_33_and_current_post_spend_31() {
    let root = repo_root();
    let reserve = parse_pv_file(&root.join("research/axis-a/sealed-reserve.json"));
    let archive = parse_pv_file(&root.join("research/axis-a/sealed-reserve-v3.json"));
    let registry_path = root.join("research/sealed/reserve-populations.json");
    let registry = parse_pv_file(&registry_path);
    assert_eq!(pv_arr(&reserve, &["tasks"]).len(), 31);
    assert_eq!(pv_arr(&archive, &["tasks"]).len(), 33);
    assert_eq!(registry.get_str("schema"), Some(rp::SCHEMA));
    assert_eq!(pv_i64(&registry, &["counts", "total"]), 33);
    let part_a = pv_strings(&registry, &["partition", "A"]);
    let part_b = pv_strings(&registry, &["partition", "B"]);
    let set_a: BTreeSet<&String> = part_a.iter().collect();
    let set_b: BTreeSet<&String> = part_b.iter().collect();
    assert!(set_a.is_disjoint(&set_b));
    let mut combined = part_a.clone();
    combined.extend(part_b.iter().cloned());
    combined.sort();
    let mut archive_tasks = pv_strings(&archive, &["tasks"]);
    archive_tasks.sort();
    assert_eq!(combined, archive_tasks);
    assert_eq!(pv_bool(&registry, &["spend", "reserve_spent"]), false);
    assert_eq!(pv_i64(&registry, &["counts", "spendable_total"]), 0);
    for row in rows_of(&registry) {
        assert_eq!(row.get_bool("spendable"), Some(false));
    }
    let checked = rp::verify_registry(&root, &registry_path).expect("verify committed v1");
    assert_eq!(
        pv_i64(&checked, &["counts", "reserve_spent_this_operation"]),
        0
    );
    let selected_a = rp::select_population("A", &root, None, None, None).expect("select A");
    assert!(pv_strings(&selected_a, &["selected_task_ids"]).is_empty());
    assert_eq!(pv_bool(&selected_a, &["spend_permitted"]), false);
    assert_selection_err(
        rp::select_population("B", &root, None, None, None),
        "select B no protocol",
    );
}

#[test]
fn committed_v2_registry_makes_three_tomont_ids_a_eligible_no_spend() {
    let root = repo_root();
    let v1_path = root.join("research/sealed/reserve-populations.json");
    let v2_path = root.join("research/sealed/reserve-populations-v2.json");
    assert!(v2_path.is_file());
    let v1_sha = sha256_file(&v1_path);
    let v1 = parse_pv_file(&v1_path);
    assert_eq!(v1.get_str("schema"), Some(rp::SCHEMA));
    assert_eq!(pv_i64(&v1, &["counts", "assigned_A"]), 0);
    assert_eq!(pv_i64(&v1, &["counts", "assigned_B"]), 33);
    let v2 = parse_pv_file(&v2_path);
    assert_eq!(v2.get_str("schema"), Some(rp::SCHEMA_V2));
    let expected_a = sorted_tasks(&strings(&[
        "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
        "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    ]));
    assert_eq!(pv_strings(&v2, &["partition", "A"]), expected_a);
    assert_eq!(pv_i64(&v2, &["counts", "assigned_A"]), 3);
    assert_eq!(pv_i64(&v2, &["counts", "assigned_B"]), 30);
    assert_eq!(pv_i64(&v2, &["counts", "eligible_A"]), 3);
    assert_eq!(pv_i64(&v2, &["counts", "eligible_B"]), 0);
    assert_eq!(pv_i64(&v2, &["counts", "reserve_spent_this_operation"]), 0);
    assert_eq!(pv_bool(&v2, &["spend", "reserve_spent"]), false);
    assert_eq!(pv_i64(&v2, &["spend", "spent_this_operation"]), 0);
    for row in rows_of(&v2) {
        let task = row.get_str("task").unwrap_or("");
        if expected_a.iter().any(|t| t == task) {
            assert_eq!(row.get_str("assigned_population"), Some("A"));
            assert_eq!(
                row.get("eligibility").and_then(|e| e.get_bool("eligible")),
                Some(true)
            );
            assert_eq!(
                row.get_str("query_shape_class"),
                Some("forward_montgomery_conversion")
            );
        } else {
            assert_eq!(row.get_str("assigned_population"), Some("B"));
            assert_eq!(
                row.get("eligibility").and_then(|e| e.get_bool("eligible")),
                Some(false)
            );
        }
    }
    let checked = rp::verify_registry(&root, &v2_path).expect("verify v2");
    assert_eq!(pv_i64(&checked, &["counts", "eligible_A"]), 3);
    let watched = [
        root.join("research/axis-a/sealed-reserve.json"),
        root.join("research/axis-a/sealed-reserve-spent.json"),
        root.join("research/axis-a/reserve-shape-witnesses.json"),
        root.join("research/experiments/xcii678/reserve-classification.json"),
        v1_path.clone(),
        v2_path.clone(),
    ];
    let watched_refs: Vec<&Path> = watched.iter().map(|p| p.as_path()).collect();
    let before = check_map_hashes(&watched_refs);
    let selected =
        rp::select_population("A", &root, Some(&v2_path), None, None).expect("select v2");
    let spent_targets = [
        "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    ];
    let expected_unspent: Vec<String> = expected_a
        .iter()
        .filter(|t| !spent_targets.contains(&t.as_str()))
        .cloned()
        .collect();
    assert_eq!(
        pv_strings(&selected, &["eligible_ids_sorted"]),
        expected_unspent
    );
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_unspent
    );
    assert_eq!(pv_bool(&selected, &["spent"]), false);
    assert_eq!(check_map_hashes(&watched_refs), before);
    assert_eq!(sha256_file(&v1_path), v1_sha);
    assert_eq!(
        sha256_file(&v1_path),
        "3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329"
    );
    let spent = parse_pv_file(&root.join("research/axis-a/sealed-reserve-spent.json"));
    let spent_map = spent
        .get("spent")
        .and_then(PValue::as_obj)
        .expect("spent map");
    for task in &expected_a {
        if spent_targets.contains(&task.as_str()) {
            assert!(spent_map.iter().any(|(key, _)| key == task));
        } else {
            assert!(!spent_map.iter().any(|(key, _)| key == task));
        }
    }
}

#[test]
fn committed_v3_registry_makes_five_ids_a_eligible_no_spend() {
    let root = repo_root();
    let v1_path = root.join("research/sealed/reserve-populations.json");
    let v2_path = root.join("research/sealed/reserve-populations-v2.json");
    let v3_path = root.join("research/sealed/reserve-populations-v3.json");
    assert!(v3_path.is_file());
    let v1_sha = sha256_file(&v1_path);
    let v2_sha = sha256_file(&v2_path);
    let v1 = parse_pv_file(&v1_path);
    let v2 = parse_pv_file(&v2_path);
    assert_eq!(v1.get_str("schema"), Some(rp::SCHEMA));
    assert_eq!(pv_i64(&v1, &["counts", "assigned_A"]), 0);
    assert_eq!(v2.get_str("schema"), Some(rp::SCHEMA_V2));
    assert_eq!(pv_i64(&v2, &["counts", "assigned_A"]), 3);
    let v3 = parse_pv_file(&v3_path);
    assert_eq!(v3.get_str("schema"), Some(rp::SCHEMA_V3));
    let expected_a = sorted_tasks(&strings(&[
        "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
        "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
        "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
        "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    ]));
    assert_eq!(pv_strings(&v3, &["partition", "A"]), expected_a);
    assert_eq!(pv_i64(&v3, &["counts", "assigned_A"]), 5);
    assert_eq!(pv_i64(&v3, &["counts", "assigned_B"]), 28);
    assert_eq!(pv_i64(&v3, &["counts", "eligible_A"]), 5);
    assert_eq!(pv_i64(&v3, &["counts", "eligible_B"]), 0);
    assert_eq!(pv_i64(&v3, &["counts", "spendable_total"]), 5);
    assert_eq!(pv_i64(&v3, &["counts", "reserve_spent_this_operation"]), 0);
    assert_eq!(pv_bool(&v3, &["spend", "reserve_spent"]), false);
    assert_eq!(pv_i64(&v3, &["spend", "spent_this_operation"]), 0);
    for row in rows_of(&v3) {
        let task = row.get_str("task").unwrap_or("");
        if expected_a.iter().any(|t| t == task) {
            assert_eq!(row.get_str("assigned_population"), Some("A"));
            assert_eq!(
                row.get("eligibility").and_then(|e| e.get_bool("eligible")),
                Some(true)
            );
            if task.contains("cmul") {
                assert_eq!(
                    row.get_str("query_shape_class"),
                    Some("constant_multiply_mod")
                );
            } else {
                assert_eq!(
                    row.get_str("query_shape_class"),
                    Some("forward_montgomery_conversion")
                );
            }
        } else {
            assert_eq!(row.get_str("assigned_population"), Some("B"));
            assert_eq!(
                row.get("eligibility").and_then(|e| e.get_bool("eligible")),
                Some(false)
            );
        }
    }
    let checked = rp::verify_registry(&root, &v3_path).expect("verify v3");
    assert_eq!(pv_i64(&checked, &["counts", "eligible_A"]), 5);
    let watched = [
        root.join("research/axis-a/sealed-reserve.json"),
        root.join("research/axis-a/sealed-reserve-spent.json"),
        root.join("research/axis-a/reserve-shape-witnesses.json"),
        root.join("research/experiments/xcii678/reserve-classification.json"),
        v1_path.clone(),
        v2_path.clone(),
        v3_path.clone(),
    ];
    let watched_refs: Vec<&Path> = watched.iter().map(|p| p.as_path()).collect();
    let before = check_map_hashes(&watched_refs);
    let selected =
        rp::select_population("A", &root, Some(&v3_path), None, None).expect("select v3");
    let spent_targets = [
        "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    ];
    let expected_unspent: Vec<String> = expected_a
        .iter()
        .filter(|t| !spent_targets.contains(&t.as_str()))
        .cloned()
        .collect();
    assert_eq!(
        pv_strings(&selected, &["eligible_ids_sorted"]),
        expected_unspent
    );
    assert_eq!(
        pv_strings(&selected, &["selected_task_ids"]),
        expected_unspent.clone()
    );
    assert_eq!(pv_bool(&selected, &["spent"]), false);
    assert_eq!(check_map_hashes(&watched_refs), before);
    assert_eq!(sha256_file(&v1_path), v1_sha);
    assert_eq!(sha256_file(&v2_path), v2_sha);
    assert_eq!(
        v1_sha,
        "3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329"
    );
    assert_eq!(
        v2_sha,
        "7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25"
    );
    let spent = parse_pv_file(&root.join("research/axis-a/sealed-reserve-spent.json"));
    let spent_map = spent
        .get("spent")
        .and_then(PValue::as_obj)
        .expect("spent map");
    for task in &expected_a {
        if spent_targets.contains(&task.as_str()) {
            assert!(spent_map.iter().any(|(key, _)| key == task));
        } else {
            assert!(!spent_map.iter().any(|(key, _)| key == task));
        }
    }
}

#[test]
fn old_v1_v2_v3_registries_verify_unchanged() {
    let root = repo_root();
    let expected: Vec<(&str, &str, &str, i64, i64, i64)> = vec![
        (
            "research/sealed/reserve-populations.json",
            "3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329",
            rp::SCHEMA,
            0,
            33,
            0,
        ),
        (
            "research/sealed/reserve-populations-v2.json",
            "7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25",
            rp::SCHEMA_V2,
            3,
            30,
            3,
        ),
        (
            "research/sealed/reserve-populations-v3.json",
            "8d55918b8cda419e45e756b6842d715b6e9389e53b421d534eb7f237f9eef08d",
            rp::SCHEMA_V3,
            5,
            28,
            5,
        ),
    ];
    for (rel, digest, schema, assigned_a, assigned_b, eligible_a) in expected {
        let path = root.join(rel);
        assert_eq!(sha256_file(&path), digest, "{rel}");
        let checked = rp::verify_registry(&root, &path).expect("verify registry");
        assert_eq!(checked.get_str("schema"), Some(schema), "{rel}");
        assert_eq!(
            pv_i64(&checked, &["counts", "assigned_A"]),
            assigned_a,
            "{rel}"
        );
        assert_eq!(
            pv_i64(&checked, &["counts", "assigned_B"]),
            assigned_b,
            "{rel}"
        );
        assert_eq!(
            pv_i64(&checked, &["counts", "eligible_A"]),
            eligible_a,
            "{rel}"
        );
        assert_eq!(
            pv_i64(&checked, &["counts", "reserve_spent_this_operation"]),
            0,
            "{rel}"
        );
    }
}

#[test]
fn v4_rederivation_is_deterministic_and_rejects_previous_easy_witnesses() {
    let root = repo_root();
    let first = rp::rederive_v4_eligibility(&root, None, None, None).expect("rederive 1");
    let second = rp::rederive_v4_eligibility(&root, None, None, None).expect("rederive 2");
    assert_eq!(rp::canonical_text(&first), rp::canonical_text(&second));
    let counts = pv_path(&first, &["counts"]);
    assert_eq!(counts.get_i64("total"), Some(33));
    assert_eq!(counts.get_i64("v4_witness_eligible"), Some(5));
    assert_eq!(counts.get_i64("v4_eligible"), Some(3));
    assert_eq!(counts.get_i64("v4_ineligible"), Some(30));
    assert_eq!(counts.get_i64("eligible_in_active_reserve"), Some(3));
    assert_eq!(counts.get_i64("spent_excluded"), Some(2));
    assert_eq!(counts.get_i64("voided_but_restored"), Some(0));
    assert_eq!(counts.get_i64("previously_v3_eligible"), Some(5));
    assert_eq!(
        counts.get_i64("previously_v3_eligible_still_v4_eligible"),
        Some(3)
    );
    assert_eq!(
        counts.get_i64("previously_v3_eligible_still_v4_witness_eligible"),
        Some(5)
    );
    assert_eq!(
        counts.get_i64("previously_v3_eligible_now_v4_ineligible"),
        Some(2)
    );
    assert_eq!(
        counts.get_i64("previously_v3_eligible_spent_excluded"),
        Some(2)
    );
    assert_eq!(counts.get_i64("reserve_spent_this_operation"), Some(0));
    let spent_target = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";
    let spent_targets = [
        spent_target,
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    ];
    let expected_previous = sorted_tasks(&strings(&[
        spent_target,
        "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
        "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
        "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    ]));
    assert_eq!(
        pv_strings(&first, &["previously_v3_eligible_ids_sorted"]),
        expected_previous
    );
    assert_eq!(
        pv_strings(&first, &["v4_witness_eligible_ids_sorted"]),
        expected_previous
    );
    assert_eq!(
        pv_strings(&first, &["spent_excluded_ids_sorted"]),
        sorted_tasks(
            &expected_previous
                .iter()
                .filter(|t| spent_targets.contains(&t.as_str()))
                .cloned()
                .collect::<Vec<_>>()
        )
    );
    assert!(pv_strings(&first, &["voided_but_restored_ids_sorted"]).is_empty());
    assert_eq!(
        pv_strings(&first, &["voided_history_ids_sorted"]),
        vec![spent_target.to_string()]
    );
    let attempts: Vec<(i64, String)> = pv_arr(&first, &["attempt_history"])
        .iter()
        .map(|entry| {
            (
                entry.get_i64("attempt").unwrap_or(-1),
                entry.get_str("status").unwrap_or("").to_string(),
            )
        })
        .collect();
    assert_eq!(
        attempts,
        vec![
            (1, "voided".to_string()),
            (2, "spent".to_string()),
            (1, "spent".to_string())
        ]
    );
    let eligible_previous: Vec<String> = expected_previous
        .iter()
        .filter(|t| !spent_targets.contains(&t.as_str()))
        .cloned()
        .collect();
    let sorted_eligible_previous = sorted_tasks(&eligible_previous);
    assert_eq!(
        pv_strings(&first, &["v4_eligible_ids_sorted"]),
        sorted_eligible_previous
    );
    assert_eq!(
        pv_strings(&first, &["eligible_in_active_reserve_ids_sorted"]),
        sorted_eligible_previous
    );
    let witness_map: std::collections::BTreeMap<&str, &str> = [
        (
            "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
            "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT",
        ),
        (
            "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
            "arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT",
        ),
        (
            "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
            "x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT",
        ),
        (
            "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
            "x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT",
        ),
        (
            "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
            "x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT",
        ),
    ]
    .into_iter()
    .collect();
    for task in &expected_previous {
        let row = row_for(&first, task);
        assert_eq!(row.get_bool("v4_witness_eligible"), Some(true));
        if spent_targets.contains(&task.as_str()) {
            assert_eq!(row.get_bool("v4_eligible"), Some(false));
            assert_eq!(row.get_bool("in_active_reserve"), Some(false));
            assert_eq!(row.get_bool("currently_spent"), Some(true));
            assert_eq!(row.get_bool("spent_excluded"), Some(true));
            assert_eq!(row.get_str("eligibility_state"), Some("spent_excluded"));
        } else {
            assert_eq!(row.get_bool("v4_eligible"), Some(true));
            assert_eq!(row.get_bool("in_active_reserve"), Some(true));
            assert_eq!(row.get_bool("currently_spent"), Some(false));
            assert_eq!(
                row.get_str("eligibility_state"),
                Some("eligible_in_active_reserve")
            );
        }
        assert_eq!(
            pv_strings(row, &["v4_matching_witnesses"]),
            vec![witness_map[task.as_str()].to_string()]
        );
        assert!(row
            .get_str("v4_reason")
            .unwrap_or("")
            .contains("valid v4 kernel-checked witness"));
    }
    assert_eq!(
        pv_strings(&first, &["previously_v3_eligible_now_v4_ineligible_sorted"]),
        sorted_tasks(
            &spent_targets
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        )
    );
    assert_eq!(
        pv_strings(&first, &["previously_v3_eligible_spent_excluded_sorted"]),
        sorted_tasks(
            &spent_targets
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        )
    );
}

#[test]
fn committed_v4_registry_and_report_no_spend() {
    let root = repo_root();
    let v4_path = root.join("research/sealed/reserve-populations-v4.json");
    let anchored_report_path = root.join("research/sealed/reserve-populations-v4-eligibility.json");
    let report_path = root.join("research/sealed/reserve-populations-v4-eligibility-v2.json");
    assert!(v4_path.is_file());
    assert!(anchored_report_path.is_file());
    assert!(report_path.is_file());
    assert_eq!(
        sha256_file(&anchored_report_path),
        "e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed"
    );
    let registry = rp::verify_registry(&root, &v4_path).expect("verify committed v4");
    assert_eq!(registry.get_str("schema"), Some(rp::SCHEMA_V4));
    assert_eq!(pv_i64(&registry, &["counts", "total"]), 33);
    assert_eq!(pv_i64(&registry, &["counts", "assigned_A"]), 0);
    assert_eq!(pv_i64(&registry, &["counts", "assigned_B"]), 33);
    assert_eq!(pv_i64(&registry, &["counts", "eligible_A"]), 0);
    assert_eq!(pv_i64(&registry, &["counts", "eligible_B"]), 0);
    assert_eq!(pv_i64(&registry, &["counts", "spendable_total"]), 0);
    assert_eq!(
        pv_i64(&registry, &["counts", "reserve_spent_this_operation"]),
        0
    );
    let selected =
        rp::select_population("A", &root, Some(&v4_path), None, None).expect("select v4 A");
    assert!(pv_strings(&selected, &["eligible_ids_sorted"]).is_empty());
    assert!(pv_strings(&selected, &["selected_task_ids"]).is_empty());
    assert_eq!(pv_bool(&selected, &["spend_permitted"]), false);
    assert_eq!(pv_bool(&selected, &["spent"]), false);
    // Historical/live separation: the committed v2 report records the
    // pre-T11.139.40 reserve state (8 spent ids, one spent excluded). Re-derive
    // it byte-identically in a temporary root using the archived pre-spend
    // active reserve and spent ledger; the long-lived report under
    // research/sealed/ is not rewritten.
    let locked_report = fs::read_to_string(&report_path).unwrap();
    let hist = TempDir::new("rp-v4-historical");
    let hist_root = hist.path();
    for rel in [
        "research/axis-a/reserve-target-contracts-v4.json",
        "research/axis-a/reserve-shape-witnesses.json",
        "research/axis-a/sealed-reserve-v3.json",
        "research/experiments/xcii678/reserve-classification.json",
        "research/sealed/reserve-populations-v3.json",
        "research/sealed/reserve-populations-v4.json",
        "research/receipts/xcii570-x86-montgomery.md",
        "research/receipts/xcii668-p384-admission.md",
        "research/receipts/xcii681-x86-deamont-dis-ch-tac.md",
        "research/receipts/xcii715-tomont-private-witness.md",
        "research/receipts/xcii716-cmul-private-witness.md",
        "research/receipts/xcii720-cmul-real-witnesses.md",
        "research/receipts/xcii727-sealed-clean-tomont-reclose.md",
    ] {
        let dest = hist_root.join(rel);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(root.join(rel), &dest).unwrap();
    }
    fs::copy(
        root.join("research/axis-a/sealed-reserve-v6.json"),
        hist_root.join("research/axis-a/sealed-reserve.json"),
    )
    .unwrap();
    fs::copy(
        root.join("research/axis-a/sealed-reserve-spent-pre-t11-139-final-spend.json"),
        hist_root.join("research/axis-a/sealed-reserve-spent.json"),
    )
    .unwrap();
    let historical =
        rp::rederive_v4_eligibility(hist_root, None, None, None).expect("historical rederive");
    assert_eq!(rp::canonical_text(&historical), locked_report);
    let live = rp::rederive_v4_eligibility(&root, None, None, None).expect("live rederive");
    let live_counts = pv_path(&live, &["counts"]);
    assert_eq!(live_counts.get_i64("currently_spent_total"), Some(9));
    assert_eq!(live_counts.get_i64("v4_eligible"), Some(3));
    assert_eq!(live_counts.get_i64("v4_ineligible"), Some(30));
    assert_eq!(live_counts.get_i64("eligible_in_active_reserve"), Some(3));
    assert_eq!(live_counts.get_i64("spent_excluded"), Some(2));
    assert_eq!(
        live_counts.get_i64("previously_v3_eligible_still_v4_eligible"),
        Some(3)
    );
    assert_eq!(
        live_counts.get_i64("previously_v3_eligible_now_v4_ineligible"),
        Some(2)
    );
    assert_eq!(
        live_counts.get_i64("previously_v3_eligible_spent_excluded"),
        Some(2)
    );
    let spent_targets = [
        "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    ];
    assert_eq!(
        pv_strings(&live, &["spent_excluded_ids_sorted"]),
        sorted_tasks(
            &spent_targets
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        )
    );
    let snapshot = root.join("research/sealed/reserve-populations-v4-witnesses.json");
    assert!(snapshot.is_file());
    let spent = parse_pv_file(&root.join("research/axis-a/sealed-reserve-spent.json"));
    let spent_map = spent
        .get("spent")
        .and_then(PValue::as_obj)
        .expect("spent map");
    assert_eq!(spent_map.len(), 9);
    for row in rows_of(&registry) {
        let task = row.get_str("task").unwrap_or("");
        if spent_targets.contains(&task) {
            assert!(spent_map.iter().any(|(key, _)| key == task));
        } else {
            assert!(!spent_map.iter().any(|(key, _)| key == task));
        }
        assert_eq!(row.get_bool("spendable"), Some(false));
    }
}
