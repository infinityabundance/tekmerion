//! T11.128.2 tests: six timeless laws, seven foundational capabilities,
//! checklist/TODO fail-closed declaration checker, schema, CLI and baseline.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::doctrine_laws as laws;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn schema_path() -> PathBuf {
    repo_root().join("schemas/tekmerion.doctrine-laws-check.v1.json")
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(&schema_path(), report).expect("doctrine laws schema");
}

struct TempRoot {
    path: PathBuf,
}

impl TempRoot {
    fn new(label: &str) -> TempRoot {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11-128-2-{label}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(path.join("research/decisions")).expect("dirs");
        let root = repo_root();
        for relative in [
            "TODO.md",
            "research/DOCTRINE.md",
            "research/doctrine-laws-checklist.json",
            "research/doctrine-laws-todo-baseline.json",
            laws::DECISION_REL,
        ] {
            let source = root.join(relative);
            let destination = path.join(relative);
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent).expect("parent");
            }
            fs::copy(&source, &destination)
                .unwrap_or_else(|error| panic!("copy {}: {error}", source.display()));
        }
        // Archived completed items remain valid checklist references.
        let archive = root.join("research/todo-archive");
        let archive_dest = path.join("research/todo-archive");
        fs::create_dir_all(&archive_dest).expect("archive dir");
        for entry in fs::read_dir(&archive).expect("read archive") {
            let entry = entry.expect("archive entry");
            let src = entry.path();
            if src.extension().and_then(|ext| ext.to_str()) == Some("md") {
                let name = entry.file_name();
                fs::copy(&src, archive_dest.join(name))
                    .unwrap_or_else(|error| panic!("copy {}: {error}", src.display()));
            }
        }
        TempRoot { path }
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path.join(relative)).expect("read")
    }

    fn write(&self, relative: &str, text: &str) {
        let destination = self.path.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(destination, text).expect("write");
    }

    fn append_todo(&self, addition: &str) {
        let mut todo = self.read("TODO.md");
        todo.push('\n');
        todo.push_str(addition);
        self.write("TODO.md", &todo);
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn has_problem(summary: &laws::CheckSummary, needle: &str) -> bool {
    summary
        .problems
        .iter()
        .any(|problem| problem.contains(needle))
}

fn mutate_checklist(root: &Path, mutate: impl FnOnce(&mut Json)) {
    let path = root.join(laws::CHECKLIST_REL);
    let bytes = fs::read(&path).expect("read checklist");
    let mut doc = json::parse(&bytes).expect("checklist json");
    mutate(&mut doc);
    fs::write(&path, json::encode(&doc)).expect("write checklist");
}

#[test]
fn committed_laws_checklist_and_checker_pass() {
    let report = laws::build_report(&repo_root()).expect("report");
    validate_report(&report);
    assert_eq!(report.get_str("schema"), Some(laws::SCHEMA));
    assert_eq!(report.get_str("task"), Some(laws::TASK));
    assert_eq!(
        report.get("laws").and_then(Json::as_array).map(|a| a.len()),
        Some(6)
    );
    assert_eq!(
        report
            .get("capabilities")
            .and_then(Json::as_array)
            .map(|a| a.len()),
        Some(7)
    );
    let check = report.get("check").expect("check");
    assert_eq!(check.get_bool("ok"), Some(true));
    assert_eq!(
        check.get_u64("grandfathered_count"),
        check.get_u64("todo_item_count")
    );
    assert_eq!(check.get_u64("new_declared_count"), Some(0));
    assert_eq!(check.get_u64("checklist_entry_count"), Some(19));
    // Active TODO items shrink as completed milestones are archived (T11.136
    // and T11.137 closed; T11.140.7 archived 15 superseded historical memory
    // items from T11.121–T11.126). The exact live committed count observed on
    // this tree is 78; the floor is the current live count so any missing item
    // fails rather than being masked.
    assert!(check.get_u64("todo_item_count").unwrap_or(0) >= 78);
    let artifacts = report.get("artifacts").expect("artifacts");
    for name in ["decision", "doctrine", "checklist", "baseline", "todo"] {
        assert_eq!(
            artifacts
                .get(name)
                .and_then(|artifact| artifact.get_bool("present")),
            Some(true),
            "{name}"
        );
    }
    let second = laws::build_report(&repo_root()).expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

    let output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["doctrine-laws", "--root", ".", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("cli json");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = json::parse_exact(&output.stdout).expect("cli json");
    validate_report(&parsed);
    assert_eq!(json::encode(&report), json::encode(&parsed));

    let check_output = Command::new(env!("CARGO_BIN_EXE_t11_128"))
        .args(["doctrine-laws", "--root", ".", "--check"])
        .current_dir(repo_root())
        .output()
        .expect("cli check");
    assert!(
        check_output.status.success(),
        "{}",
        String::from_utf8_lossy(&check_output.stderr)
    );
    let stdout = String::from_utf8_lossy(&check_output.stdout);
    assert!(stdout.starts_with("doctrine_laws: OK"), "{stdout}");
    assert!(stdout.contains("laws=6 capabilities=7"), "{stdout}");

    let baseline = laws::build_baseline_document(&repo_root()).expect("baseline");
    let committed =
        json::parse(&fs::read(repo_root().join(laws::BASELINE_REL)).expect("baseline file"))
            .expect("baseline json");
    assert_eq!(json::encode(&baseline), json::encode(&committed));
}

#[test]
fn new_todo_item_requires_declaration_and_accepts_valid_ones() {
    // Missing declaration fails closed.
    let root = TempRoot::new("undeclared");
    root.append_todo(
        "- [ ] **T11.999.1 (P0) Undeclared future addition.** Increment.\n  *Acceptance:* none.\n",
    );
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(has_problem(&summary, "T11.999.1"), "{:?}", summary.problems);
    assert!(has_problem(&summary, "no objective/TBC declaration"));
    assert_eq!(summary.new_declared_count, 0);

    // Valid inline declaration with exactly one objective passes.
    let root = TempRoot::new("declared");
    root.append_todo(
        "- [ ] **T11.999.2 (P0) Declared future addition.** Soundness work.\n  > Doctrine: objective=soundness; tbc_impact=unchanged\n  *Acceptance:* none.\n",
    );
    let summary = laws::check(&root.path);
    assert!(summary.ok, "{:?}", summary.problems);
    assert_eq!(summary.new_declared_count, 1);

    // Approved expansion requires an existing decision record.
    let root = TempRoot::new("expansion");
    root.append_todo(
        "- [ ] **T11.999.3 (P0) Unapproved expansion.**\n  > Doctrine: objective=soundness; tbc_impact=approved_expansion\n  *Acceptance:* none.\n",
    );
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(has_problem(&summary, "requires an explicit tbc_decision"));

    let root = TempRoot::new("approved-expansion");
    root.append_todo(&format!(
        "- [ ] **T11.999.4 (P0) Approved expansion.**\n  > Doctrine: objective=recoverable_foundations; tbc_impact=approved_expansion; tbc_decision={}\n  *Acceptance:* none.\n",
        laws::DECISION_REL
    ));
    let summary = laws::check(&root.path);
    assert!(summary.ok, "{:?}", summary.problems);
}

#[test]
fn declarations_refuse_multiple_unknown_and_malformed_objectives() {
    let cases = [
        (
            "multiple",
            "objective=soundness+formal_evidence_lifecycle; tbc_impact=unchanged",
            "exactly one objective",
        ),
        (
            "unknown",
            "objective=mystery_capability; tbc_impact=unchanged",
            "undeclared objective",
        ),
        (
            "bad-tbc",
            "objective=soundness; tbc_impact=maybe",
            "unknown tbc impact",
        ),
        ("missing-tbc", "objective=soundness", "missing TBC impact"),
        (
            "unknown-key",
            "objective=soundness; tbc_impact=unchanged; nonsense=1",
            "unknown Doctrine declaration key",
        ),
    ];
    for (index, (label, declaration, expected)) in cases.iter().enumerate() {
        let root = TempRoot::new(label);
        root.append_todo(&format!(
            "- [ ] **T11.998.{index} (P0) Bad declaration.**\n  > Doctrine: {declaration}\n  *Acceptance:* none.\n"
        ));
        let summary = laws::check(&root.path);
        assert!(!summary.ok, "{label}: unexpectedly ok");
        assert!(
            has_problem(&summary, expected),
            "{label}: {:?}",
            summary.problems
        );
    }
}

#[test]
fn checklist_and_baseline_fail_closed_on_missing_or_undeclared_entries() {
    // Missing law.
    let root = TempRoot::new("missing-law");
    mutate_checklist(&root.path, |doc| {
        if let Some(laws_array) = doc
            .as_obj_mut()
            .and_then(|obj| obj.get_mut("laws"))
            .and_then(Json::as_array_mut)
        {
            laws_array.pop();
        }
    });
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(
        has_problem(&summary, "missing laws"),
        "{:?}",
        summary.problems
    );

    // Missing capability.
    let root = TempRoot::new("missing-capability");
    mutate_checklist(&root.path, |doc| {
        if let Some(items) = doc
            .as_obj_mut()
            .and_then(|obj| obj.get_mut("capabilities"))
            .and_then(Json::as_array_mut)
        {
            items.pop();
        }
    });
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(
        has_problem(&summary, "missing capabilities"),
        "{:?}",
        summary.problems
    );

    // Missing objective in checklist entry.
    let root = TempRoot::new("entry-missing-objective");
    mutate_checklist(&root.path, |doc| {
        if let Some(entries) = doc
            .as_obj_mut()
            .and_then(|obj| obj.get_mut("entries"))
            .and_then(Json::as_array_mut)
        {
            if let Some(first) = entries.first_mut() {
                if let Some(obj) = first.as_obj_mut() {
                    obj.remove("objective");
                }
            }
        }
    });
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(
        has_problem(&summary, "undeclared objective"),
        "{:?}",
        summary.problems
    );

    // Unknown todo_id in checklist.
    let root = TempRoot::new("entry-unknown-todo");
    mutate_checklist(&root.path, |doc| {
        if let Some(entries) = doc
            .as_obj_mut()
            .and_then(|obj| obj.get_mut("entries"))
            .and_then(Json::as_array_mut)
        {
            if let Some(first) = entries.first_mut() {
                if let Some(obj) = first.as_obj_mut() {
                    obj.insert("todo_id".to_string(), Json::Str("T11.000.0".to_string()));
                }
            }
        }
    });
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(
        has_problem(&summary, "not present in TODO.md"),
        "{:?}",
        summary.problems
    );

    // A checklist todo_id archived after completion stays valid, while an
    // archived entry with an undeclared objective is still refused.
    let root = TempRoot::new("entry-archived-todo");
    root.write(
        "research/todo-archive/T11.900.md",
        "# TODO archive — T11.900\n\n- [x] **T11.900.1 (P0) Completed item.** Done.\n  - **Archive-record:** status=done; source-section=T11.900; receipt/evidence=none\n",
    );
    mutate_checklist(&root.path, |doc| {
        if let Some(entries) = doc
            .as_obj_mut()
            .and_then(|obj| obj.get_mut("entries"))
            .and_then(Json::as_array_mut)
        {
            let entry = Json::object([
                ("id", Json::Str("entry-t11-900-1".to_string())),
                ("todo_id", Json::Str("T11.900.1".to_string())),
                ("objective", Json::Str("soundness".to_string())),
                ("tbc_impact", Json::Str("unchanged".to_string())),
                (
                    "rationale",
                    Json::Str("archived declaration control".to_string()),
                ),
            ]);
            entries.push(entry);
        }
    });
    let summary = laws::check(&root.path);
    assert!(summary.ok, "{:?}", summary.problems);
    mutate_checklist(&root.path, |doc| {
        if let Some(entries) = doc
            .as_obj_mut()
            .and_then(|obj| obj.get_mut("entries"))
            .and_then(Json::as_array_mut)
        {
            if let Some(last) = entries.last_mut() {
                if let Some(obj) = last.as_obj_mut() {
                    obj.remove("objective");
                }
            }
        }
    });
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(
        has_problem(&summary, "undeclared objective"),
        "{:?}",
        summary.problems
    );

    // Baseline item_count mismatch.
    let root = TempRoot::new("baseline-mismatch");
    let path = root.path.join(laws::BASELINE_REL);
    let mut baseline_doc = json::parse(&fs::read(&path).expect("baseline")).expect("json");
    if let Some(obj) = baseline_doc.as_obj_mut() {
        obj.insert("item_count".to_string(), Json::UInt(1));
    }
    fs::write(&path, json::encode(&baseline_doc)).expect("write baseline");
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(
        has_problem(&summary, "item_count"),
        "{:?}",
        summary.problems
    );

    // Decision/doctrine must contain every adopted statement.
    let root = TempRoot::new("doctrine-missing-law");
    let mutated = root.read("research/DOCTRINE.md").replace(
        "Complexity must justify its existence",
        "Complexity is optional",
    );
    root.write("research/DOCTRINE.md", &mutated);
    let summary = laws::check(&root.path);
    assert!(!summary.ok);
    assert!(
        has_problem(&summary, "missing adopted statement for L5"),
        "{:?}",
        summary.problems
    );
}
