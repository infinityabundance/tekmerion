//! Integration test for `src/bin/todo_triage.rs`.
//!
//! A small fixture string exercises one box of each kind the classifier must
//! distinguish: a live box, a box closed by a later `- [x]`, a box closed by a
//! `**Result …**` append, an id-less box, and a heading change. The test runs
//! the real binary (so the CLI, the CSV writer and the counting path are all
//! covered), then reads back the CSV and asserts every classification.
//!
//! The fixture deliberately contains no commas so the assertions below can use
//! a comma split; the binary's CSV quoting is exercised separately by the
//! unit tests in the binary.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static SEQ: AtomicU32 = AtomicU32::new(0);

const FIXTURE: &str = "\
# Part One

## Section A

- [ ] **AAA.1. A live box with no evidence.**
  continuation that says nothing.

- [ ] **BBB.2. A box superseded by a ticked line.**
  some text.

- [x] **BBB.2. done by a later ticked box.**

## Section B

- [ ] **CCC.3. A box superseded by a Result append.**
  some text.

**CCC.3 Result (2026-12-01): finished.**

- [ ] A box with no id at all.

## Section C

- [ ] **DDD.4. A box under a changed heading.**
";

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let serial = SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tek-triage-{}-{}-{}",
            std::process::id(),
            tag,
            serial
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create the fixture directory");
        Tmp(path)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Split one CSV record, honouring `"…"` quoting and `""` escapes.
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    quoted = false;
                }
            }
            '"' => quoted = true,
            ',' if !quoted => fields.push(std::mem::take(&mut current)),
            _ => current.push(character),
        }
    }
    fields.push(current);
    fields
}

#[test]
fn classifies_each_kind_of_box() {
    let dir = Tmp::new("classify");
    fs::write(dir.0.join("TODO.md"), FIXTURE).expect("write the fixture TODO.md");

    let output = Command::new(env!("CARGO_BIN_EXE_todo_triage"))
        .arg("--csv")
        .arg("target/triage.csv")
        .current_dir(&dir.0)
        .output()
        .expect("run todo_triage");

    assert!(
        output.status.success(),
        "todo_triage failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");

    // The summary line is the machine-readable count.
    let summary = stdout
        .lines()
        .find(|line| line.starts_with("TODO_TRIAGE "))
        .expect("a TODO_TRIAGE summary line");
    for expected in [
        "total_boxes=6",
        "ticked=1",
        "unticked=5",
        "live=2",
        "superseded=2",
        "no_id=1",
    ] {
        assert!(
            summary.contains(expected),
            "summary {summary:?} is missing {expected}"
        );
    }

    let csv = fs::read_to_string(dir.0.join("target/triage.csv")).expect("read the CSV");
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("line,id,status,section,text,evidence_line,evidence_text")
    );
    let rows: Vec<Vec<String>> = lines.map(parse_csv_line).collect();
    assert_eq!(rows.len(), 5, "one row per open box");

    let row = |id: &str| {
        rows.iter()
            .find(|fields| fields[1] == id)
            .unwrap_or_else(|| panic!("no CSV row for {id}"))
    };

    // A live box: no evidence.
    let aaa = row("AAA.1");
    assert_eq!(aaa[2], "LIVE");
    assert_eq!(aaa[3], "Section A");
    assert!(aaa[5].is_empty(), "a live box has no evidence line");

    // Superseded by a later `- [x]` naming the id.
    let bbb = row("BBB.2");
    assert_eq!(bbb[2], "SUPERSEDED");
    assert_eq!(bbb[5], "11", "the ticked line is the evidence");
    assert!(bbb[6].contains("- [x]"));

    // Superseded by a `**Result …**` append naming the id.
    let ccc = row("CCC.3");
    assert_eq!(ccc[2], "SUPERSEDED");
    assert_eq!(ccc[5], "18", "the Result append is the evidence");
    assert!(ccc[6].contains("Result"));

    // A heading change is tracked into the section column.
    let ddd = row("DDD.4");
    assert_eq!(ddd[2], "LIVE");
    assert_eq!(ddd[3], "Section C");

    // The id-less box is classified separately, not silently dropped.
    let no_id = rows
        .iter()
        .find(|fields| fields[2] == "NO-ID")
        .expect("the id-less box");
    assert_eq!(no_id[1], "NO-ID");
    assert_eq!(no_id[3], "Section B");
}
