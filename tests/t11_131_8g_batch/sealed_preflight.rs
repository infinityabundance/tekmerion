//! Native port of `tests/test_sealed_preflight.py` (18 tests).
//!
//! Builds a minimal self-contained git fixture repository in a bounded temp
//! directory and drives the native `sealed_preflight` and `sealed_bench`
//! binaries. No Python runtime is invoked.

use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::py_json::J;

use crate::support::*;

const TASK: &str = "arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT";
const OP: &str = "demont";

fn write_json_j(path: &Path, doc: &J) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, format!("{}\n", doc.dumps_pretty(2, true, true))).unwrap();
}

struct Fixture {
    root: PathBuf,
    reserve_task: String,
    reserve_path: PathBuf,
    allowlist_path: PathBuf,
    freeze: PathBuf,
    manifest: PathBuf,
    guard: PathBuf,
    attestation: PathBuf,
    prereg: PathBuf,
    commit: String,
    tag: String,
    prereg_doc: J,
}

impl Fixture {
    fn new(
        root: &Path,
        relaxation: bool,
        freeze_tag: Option<&str>,
        receipts_text: &str,
    ) -> Fixture {
        let receipts = root.join("research/receipts");
        fs::create_dir_all(&receipts).unwrap();
        fs::write(receipts.join("note.md"), receipts_text).unwrap();

        let axis_a = root.join("research/axis-a");
        fs::create_dir_all(&axis_a).unwrap();
        let reserve_task = "arm.bignum_reserve_fixture.BIGNUM_RESERVE_FIXTURE_CORRECT".to_string();
        let reserve_path = axis_a.join("sealed-reserve.json");
        let allowlist_path = axis_a.join("disclosed-development-allowlist.json");

        init_git_repo(root);
        fs::write(root.join("README"), "fixture\n").unwrap();
        git(root, &["add", "README"], &[]);
        let commit = commit_all(root, "init");
        git(root, &["branch", "staging"], &[]);
        git(root, &["tag", "sealed-test"], &[]);
        let tag = freeze_tag.unwrap_or(&commit).to_string();

        let freeze = root.join("frozen.json");
        write_json_j(&freeze, &J::obj(vec![("schema", J::str("test-freeze"))]));
        let object = root.join("object.o");
        fs::write(&object, b"\x00object").unwrap();
        let statement = root.join("query.txt");
        fs::write(&statement, "forall z x a pc. ensures arm ...\n").unwrap();

        let manifest = root.join("harness-manifest.json");
        let manifest_doc = J::obj(vec![
            ("protocol", J::str("tekmerion-sealed")),
            ("version", J::int(1)),
            ("synthetic", J::bool(false)),
            (
                "tasks",
                J::arr(vec![J::obj(vec![
                    ("task", J::str(TASK)),
                    ("arch", J::str("arm")),
                    ("object_path", J::str("object.o")),
                    ("object_sha256", J::str(sha256_file(&object))),
                    ("statement_path", J::str("query.txt")),
                    ("statement_sha256", J::str(sha256_file(&statement))),
                    ("status", J::str("invalid_spec")),
                ])]),
            ),
            (
                "sealed_guard",
                J::obj(vec![
                    ("manifest", J::str("guard-manifest.json")),
                    ("freeze_tag", J::str(tag.clone())),
                    ("freeze_attestation", J::str("freeze-attestation.json")),
                ]),
            ),
        ]);
        write_json_j(&manifest, &manifest_doc);

        let guard = root.join("guard-manifest.json");
        let guard_doc = J::obj(vec![
            ("freeze_commit", J::str(commit.clone())),
            ("freeze_tag", J::str(tag.clone())),
            ("sealed_ids", J::arr(vec![J::str(TASK)])),
            ("note", J::str("test fixture")),
        ]);
        write_json_j(&guard, &guard_doc);

        let attestation = root.join("freeze-attestation.json");
        let attestation_doc = J::obj(vec![
            ("protocol", J::str("tekmerion-freeze-attestation")),
            ("version", J::int(2)),
            ("manifest_path", J::str("guard-manifest.json")),
            ("manifest_sha256", J::str(sha256_file(&guard))),
            ("freeze_tag", J::str(tag.clone())),
            ("freeze_commit", J::str(commit.clone())),
            ("source_commit", J::str(commit.clone())),
            ("tools_tree_digest", J::str("0".repeat(64))),
            ("population_manifest_path", J::str("harness-manifest.json")),
            ("population_manifest_sha256", J::str(sha256_file(&manifest))),
            (
                "emitters",
                J::obj(vec![(
                    "arm",
                    J::obj(vec![
                        ("path", J::str("emit")),
                        ("sha256", J::str("1".repeat(64))),
                    ]),
                )]),
            ),
            ("note", J::str("test fixture")),
        ]);
        write_json_j(&attestation, &attestation_doc);

        let prereg = root.join("preregistration.json");
        let mut prereg_fields = vec![
            (
                "schema",
                J::str("tekmerion-sealed-population3-preregistration/v2"),
            ),
            (
                "digests",
                J::obj(vec![
                    ("frozen_json_sha256", J::str(sha256_file(&freeze))),
                    ("guard_manifest_sha256", J::str(sha256_file(&guard))),
                    (
                        "freeze_attestation_sha256",
                        J::str(sha256_file(&attestation)),
                    ),
                    ("harness_manifest_sha256", J::str(sha256_file(&manifest))),
                ]),
            ),
            (
                "blindness_check",
                J::obj(vec![("selected_ops_named", J::arr(vec![J::str(OP)]))]),
            ),
        ];
        if relaxation {
            prereg_fields.push((
                "relaxations",
                J::arr(vec![J::obj(vec![
                    ("kind", J::str("op-level-exclusion")),
                    ("ops", J::arr(vec![J::str(OP)])),
                ])]),
            ));
        }
        let prereg_doc = J::obj(prereg_fields);
        write_json_j(&prereg, &prereg_doc);

        let mut fixture = Fixture {
            root: root.to_path_buf(),
            reserve_task,
            reserve_path,
            allowlist_path,
            freeze,
            manifest,
            guard,
            attestation,
            prereg,
            commit,
            tag,
            prereg_doc,
        };
        fixture.write_reserve(&[fixture.reserve_task.clone()], None);
        fixture.write_allowlist(&[]);
        fixture
    }

    fn write_reserve(&self, tasks: &[String], size: Option<i64>) {
        let mut sorted: Vec<String> = tasks.to_vec();
        sorted.sort();
        let material: String = sorted.iter().map(|t| format!("{t}\n")).collect();
        let digest = sha256_text(&material);
        let doc = J::obj(vec![
            ("schema", J::str("tekmerion.sealed-reserve.v1")),
            ("seed", J::str("fixture seed")),
            ("size", J::int(size.unwrap_or(sorted.len() as i64))),
            ("tasks", J::arr(sorted.into_iter().map(J::str).collect())),
            ("sha256", J::str(digest)),
        ]);
        write_json_j(&self.reserve_path, &doc);
    }

    fn write_allowlist(&self, spent: &[&str]) {
        let mut members: Vec<(String, J)> = Vec::new();
        for entry in spent {
            members.push(((*entry).to_string(), J::str("leaked")));
        }
        let doc = J::obj(vec![
            ("decision", J::str("fixture under research/receipts/")),
            ("spent", J::obj(members)),
        ]);
        write_json_j(&self.allowlist_path, &doc);
    }

    fn write_prereg(&self) {
        write_json_j(&self.prereg, &self.prereg_doc);
    }

    fn append_relaxation(&mut self, entry: J) {
        if let Some(J::Arr(items)) = self.prereg_doc.get_mut("relaxations") {
            items.push(entry);
        } else {
            self.prereg_doc.insert("relaxations", J::arr(vec![entry]));
        }
        self.write_prereg();
    }

    fn run_preflight(&self, extra: &[&str], stamp: Option<&Path>) -> Run {
        let mut args = vec![
            "--preregistration".to_string(),
            self.prereg.to_string_lossy().into_owned(),
            "--manifest".to_string(),
            self.manifest.to_string_lossy().into_owned(),
            "--guards".to_string(),
            self.guard.to_string_lossy().into_owned(),
            "--freeze".to_string(),
            self.freeze.to_string_lossy().into_owned(),
            "--repo-root".to_string(),
            self.root.to_string_lossy().into_owned(),
            "--receipts".to_string(),
            self.root
                .join("research/receipts")
                .to_string_lossy()
                .into_owned(),
            "--jail-selftest".to_string(),
            "/bin/true".to_string(),
            "--no-cap-selftest".to_string(),
        ];
        if let Some(stamp) = stamp {
            args.push("--stamp".to_string());
            args.push(stamp.to_string_lossy().into_owned());
        }
        args.extend(extra.iter().map(|s| (*s).to_string()));
        run_bin("sealed_preflight", &args)
    }

    fn run_bench(&self, extra: &[&str]) -> Run {
        let mut args = vec![
            "--manifest".to_string(),
            self.manifest.to_string_lossy().into_owned(),
            "--compiler".to_string(),
            "true".to_string(),
            "--out".to_string(),
            self.root.join("results.csv").to_string_lossy().into_owned(),
            "--workdir".to_string(),
            self.root.join("wd").to_string_lossy().into_owned(),
        ];
        args.extend(extra.iter().map(|s| (*s).to_string()));
        run_bin("sealed_bench", &args)
    }
}

#[test]
fn relaxation_permits_op_token() {
    let tmp = TempDir::new("pre-relax");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(result.stdout.contains("PREFLIGHT OK"), "{}", result.stdout);
    assert!(result.stdout.contains("blindness OK"), "{}", result.stdout);
    assert!(
        result.stdout.contains("relaxation_recorded=true"),
        "{}",
        result.stdout
    );
}

#[test]
fn relaxation_still_fails_on_named_selected_task_id() {
    let tmp = TempDir::new("pre-relax-task");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("ran {TASK}\n"));
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("PREFLIGHT FAIL"),
        "{}",
        result.stdout
    );
    assert!(
        result.stdout.contains("selected task id"),
        "{}",
        result.stdout
    );
    assert!(result.stdout.contains(TASK), "{}", result.stdout);
}

#[test]
fn task_id_relaxation_permits_named_selected_task_id() {
    let tmp = TempDir::new("pre-task-relax");
    let mut fixture = Fixture::new(tmp.path(), true, None, &format!("ran {TASK}\n"));
    fixture.append_relaxation(J::obj(vec![
        ("kind", J::str("publicly-enumerated-reserve")),
        ("tasks", J::arr(vec![J::str(TASK)])),
    ]));
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(result.stdout.contains("PREFLIGHT OK"), "{}", result.stdout);
    assert!(result.stdout.contains("blindness OK"), "{}", result.stdout);
    assert!(
        result
            .stdout
            .contains(&format!("relaxed_task_ids=[{TASK}]")),
        "{}",
        result.stdout
    );
    assert!(
        result
            .stdout
            .contains("relaxation_kinds=[publicly-enumerated-reserve]"),
        "{}",
        result.stdout
    );
}

#[test]
fn task_ids_key_relaxation_permits_named_selected_task_id() {
    let tmp = TempDir::new("pre-taskids-relax");
    let mut fixture = Fixture::new(tmp.path(), true, None, &format!("ran {TASK}\n"));
    fixture.append_relaxation(J::obj(vec![
        ("kind", J::str("publicly-enumerated-reserve")),
        ("task_ids", J::arr(vec![J::str(TASK)])),
    ]));
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(result.stdout.contains("PREFLIGHT OK"), "{}", result.stdout);
    assert!(
        result
            .stdout
            .contains(&format!("relaxed_task_ids=[{TASK}]")),
        "{}",
        result.stdout
    );
}

#[test]
fn task_id_relaxation_for_other_id_does_not_cover_named_task() {
    let tmp = TempDir::new("pre-other-relax");
    let mut fixture = Fixture::new(tmp.path(), true, None, &format!("ran {TASK}\n"));
    fixture.append_relaxation(J::obj(vec![
        ("kind", J::str("publicly-enumerated-reserve")),
        (
            "tasks",
            J::arr(vec![J::str("arm.bignum_other.BIGNUM_OTHER_CORRECT")]),
        ),
    ]));
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("PREFLIGHT FAIL"),
        "{}",
        result.stdout
    );
    assert!(
        result.stdout.contains("selected task id"),
        "{}",
        result.stdout
    );
    assert!(result.stdout.contains(TASK), "{}", result.stdout);
}

#[test]
fn malformed_task_id_relaxation_is_ignored() {
    let tmp = TempDir::new("pre-bad-relax");
    let mut fixture = Fixture::new(tmp.path(), true, None, &format!("ran {TASK}\n"));
    fixture.append_relaxation(J::str("not-an-object"));
    fixture.append_relaxation(J::obj(vec![
        ("kind", J::str("publicly-enumerated-reserve")),
        ("tasks", J::str("not-a-list")),
    ]));
    fixture.append_relaxation(J::obj(vec![
        ("kind", J::str("")),
        ("tasks", J::arr(vec![J::str(TASK)])),
    ]));
    fixture.append_relaxation(J::obj(vec![
        ("kind", J::str("publicly-enumerated-reserve")),
        ("tasks", J::arr(vec![J::str(TASK), J::int(123)])),
    ]));
    fixture.append_relaxation(J::obj(vec![
        ("kind", J::str("publicly-enumerated-reserve")),
        ("tasks", J::arr(Vec::new())),
    ]));
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("PREFLIGHT FAIL"),
        "{}",
        result.stdout
    );
    assert!(
        result.stdout.contains("selected task id"),
        "{}",
        result.stdout
    );
    assert!(result.stdout.contains(TASK), "{}", result.stdout);
    assert!(
        result.stdout.contains("relaxed_task_ids=[]"),
        "{}",
        result.stdout
    );
}

#[test]
fn unrecorded_relaxation_fails_on_op_token() {
    let tmp = TempDir::new("pre-unrecorded");
    let fixture = Fixture::new(tmp.path(), false, None, &format!("notes on {OP}\n"));
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("PREFLIGHT FAIL"),
        "{}",
        result.stdout
    );
    assert!(
        result.stdout.contains("without a recorded relaxation"),
        "{}",
        result.stdout
    );
}

#[test]
fn branch_freeze_tag_fails() {
    let tmp = TempDir::new("pre-branch");
    let fixture = Fixture::new(
        tmp.path(),
        true,
        Some("staging"),
        &format!("notes on {OP}\n"),
    );
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("freeze_identity FAIL"),
        "{}",
        result.stdout
    );
    assert!(result.stdout.contains("branch name"), "{}", result.stdout);
}

#[test]
fn commit_sha_freeze_tag_passes() {
    let tmp = TempDir::new("pre-sha");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("freeze_identity OK"),
        "{}",
        result.stdout
    );
    assert!(result.stdout.contains(&fixture.commit), "{}", result.stdout);
}

#[test]
fn resolvable_tag_freeze_tag_passes() {
    let tmp = TempDir::new("pre-tag");
    let fixture = Fixture::new(
        tmp.path(),
        true,
        Some("sealed-test"),
        &format!("notes on {OP}\n"),
    );
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("freeze_identity OK"),
        "{}",
        result.stdout
    );
    assert!(
        result
            .stdout
            .contains(&format!("resolved={}", fixture.commit)),
        "{}",
        result.stdout
    );
}

#[test]
fn reserve_leak_in_disclosed_allowlist_fails() {
    let tmp = TempDir::new("pre-allow-leak");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    fixture.write_allowlist(&[&fixture.reserve_task]);
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(result.stdout.contains("reserve FAIL"), "{}", result.stdout);
    assert!(result.stdout.contains("reserve id in"), "{}", result.stdout);
    assert!(
        result.stdout.contains(&fixture.reserve_task),
        "{}",
        result.stdout
    );
}

#[test]
fn reserve_leak_in_selected_population_fails() {
    let tmp = TempDir::new("pre-selected-leak");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    fixture.write_reserve(&[TASK.to_string()], None);
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(result.stdout.contains("reserve FAIL"), "{}", result.stdout);
    assert!(
        result.stdout.contains("selected_population"),
        "{}",
        result.stdout
    );
}

#[test]
fn reserve_leak_in_extra_spent_manifest_fails() {
    let tmp = TempDir::new("pre-spent-leak");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    let spent = fixture.root.join("spent.json");
    write_json_j(
        &spent,
        &J::obj(vec![
            ("decision", J::str("fixture under research/receipts/")),
            (
                "spent",
                J::obj(vec![(fixture.reserve_task.clone(), J::str("leaked"))]),
            ),
        ]),
    );
    let spent_arg = spent.to_string_lossy().into_owned();
    let result = fixture.run_preflight(&["--spent-manifest", &spent_arg], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(result.stdout.contains("reserve FAIL"), "{}", result.stdout);
    assert!(result.stdout.contains("reserve id in"), "{}", result.stdout);
}

#[test]
fn malformed_reserve_fails() {
    let tmp = TempDir::new("pre-malformed-reserve");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    write_json_j(
        &fixture.reserve_path,
        &J::obj(vec![("schema", J::str("wrong"))]),
    );
    let result = fixture.run_preflight(&[], None);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(result.stdout.contains("reserve FAIL"), "{}", result.stdout);
}

#[test]
fn refuses_without_a_stamp() {
    let tmp = TempDir::new("pre-nostamp");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    let missing = fixture
        .root
        .join("does-not-exist.json")
        .to_string_lossy()
        .into_owned();
    for extra in [
        vec!["--preflight", missing.as_str()],
        vec!["--require-preflight"],
    ] {
        let result = fixture.run_bench(&extra);
        assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
        assert!(
            result.stderr.contains("SEALED_REFUSED"),
            "{}",
            result.stderr
        );
        assert!(
            result.stderr.contains("preflight stamp not found"),
            "{}",
            result.stderr
        );
    }
}

#[test]
fn refuses_a_stale_stamp() {
    let tmp = TempDir::new("pre-stale");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    let stamp = fixture.root.join("stamp.json");
    let pre = fixture.run_preflight(&[], Some(&stamp));
    assert_eq!(pre.code, 0, "{}{}", pre.stdout, pre.stderr);
    assert!(pre.stdout.contains("PREFLIGHT OK"), "{}", pre.stdout);
    let mut manifest = fs::OpenOptions::new()
        .append(true)
        .open(&fixture.manifest)
        .unwrap();
    use std::io::Write;
    manifest.write_all(b"\n").unwrap();
    let stamp_arg = stamp.to_string_lossy().into_owned();
    let result = fixture.run_bench(&["--preflight", &stamp_arg]);
    assert_eq!(result.code, 2, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stderr.contains("SEALED_REFUSED"),
        "{}",
        result.stderr
    );
    assert!(result.stderr.contains("stale"), "{}", result.stderr);
}

#[test]
fn accepts_a_matching_stamp() {
    let tmp = TempDir::new("pre-match");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    let stamp = fixture.root.join("stamp.json");
    let pre = fixture.run_preflight(&[], Some(&stamp));
    assert_eq!(pre.code, 0, "{}{}", pre.stdout, pre.stderr);
    let stamp_arg = stamp.to_string_lossy().into_owned();
    let result = fixture.run_bench(&["--preflight", &stamp_arg]);
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("SEALED_PREFLIGHT"),
        "{}",
        result.stdout
    );
    assert!(result.stdout.contains("ok=true"), "{}", result.stdout);
}

#[test]
fn warns_loudly_without_the_flag() {
    let tmp = TempDir::new("pre-warn");
    let fixture = Fixture::new(tmp.path(), true, None, &format!("notes on {OP}\n"));
    let result = fixture.run_bench(&[]);
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(result.stderr.contains("UNGATED"), "{}", result.stderr);
}
