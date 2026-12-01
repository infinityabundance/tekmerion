//! `todo_triage` — classify the open boxes of `TODO.md`.
//!
//! `TODO.md` is an append-only log. A box is supposed to be ticked when its work
//! lands, but many items are closed by a later `Result`/`Update`/`DONE` append
//! while the original `- [ ]` line is never edited. This tool reconstructs which
//! boxes are actually still open.
//!
//! Rules (kept deliberately small so they can be argued with):
//!
//! * a line beginning `- [ ]` is an **open box**;
//! * its **id** is the first `**ID…` token whose `ID` matches
//!   `[A-Z][A-Za-z0-9]*(\.[A-Za-z0-9]+)+` (e.g. `XCII.1a`, `ALE.S3`, `RV.54`);
//! * a later line is **evidence** the box was superseded when it names the id and
//!   is a `- [x]` box, or names the id and carries a completion marker, or is a
//!   `**ID …**` heading followed within ten lines by such a marker;
//! * a box with no id is `NO-ID`; otherwise no evidence means `LIVE`.
//!
//! The classifier is a heuristic: it misses closures stated without the id and
//! can be fooled by a cross-reference that mentions the id next to a marker.
//! `research/receipts/todo-open-report.md` therefore audits every `LIVE` box in
//! the current programme by hand and records the failure modes.
//!
//! usage: `todo_triage [--csv <path>] [--since <line>]`
//!
//! Reads `TODO.md` from the current directory. Prints the counts and every
//! `LIVE` item; `--csv` additionally writes one row per open box with its
//! classification and evidence.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Completion markers. Case matters: `DONE` and `done` are both listed because
/// authors use both, but `Result` is not `result` — the programme writes
/// `**Result …**`, and matching bare `result` would fire on ordinary prose.
const MARKERS: &[&str] = &[
    "DONE",
    "done",
    "complete",
    "COMPLETE",
    "closed",
    "fixed",
    "landed",
    "provisioned",
    "accepted",
    "Result",
    "RESULT",
    "Update",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Live,
    Superseded,
    NoId,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Live => "LIVE",
            Status::Superseded => "SUPERSEDED",
            Status::NoId => "NO-ID",
        }
    }
}

struct BoxItem {
    /// 1-based line number in `TODO.md`.
    line: usize,
    id: Option<String>,
    section: String,
    text: String,
}

struct Classified {
    item: BoxItem,
    status: Status,
    evidence_line: Option<usize>,
    evidence_text: String,
}

/// True when `start` is a token boundary on the left. A `.` before the id is
/// part of a longer id only when it is itself preceded by an id character, so
/// `B.2` does not match inside `X.B.2` but does match after `(` or a space.
fn boundary_before(bytes: &[u8], start: usize) -> bool {
    if start == 0 {
        return true;
    }
    let previous = bytes[start - 1];
    if previous.is_ascii_alphanumeric() || previous == b'_' {
        return false;
    }
    if previous == b'.' {
        return !matches!(
            start.checked_sub(2).map(|index| bytes[index]),
            Some(byte) if byte.is_ascii_alphanumeric() || byte == b'_'
        );
    }
    true
}

/// True when `end` is a token boundary on the right. A trailing `.` is
/// sentence punctuation unless an alphanumeric follows it (a longer id), so
/// `RV.4` matches in `RV.4.` but not in `RV.4.1`.
fn boundary_after(bytes: &[u8], end: usize) -> bool {
    match bytes.get(end) {
        None => true,
        Some(byte) if byte.is_ascii_alphanumeric() || *byte == b'_' => false,
        Some(byte) if *byte == b'.' => {
            !matches!(bytes.get(end + 1), Some(next) if next.is_ascii_alphanumeric())
        }
        _ => true,
    }
}

/// Match `[A-Z][A-Za-z0-9]*(\.[A-Za-z0-9]+)+` at the start of `text`.
fn leading_id(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_uppercase() {
        return None;
    }
    let mut end = 1;
    while end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
        end += 1;
    }
    let mut groups = 0;
    while end < bytes.len() && bytes[end] == b'.' {
        if end + 1 < bytes.len() && bytes[end + 1].is_ascii_alphanumeric() {
            end += 1;
            while end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
                end += 1;
            }
            groups += 1;
        } else {
            break;
        }
    }
    if groups == 0 {
        None
    } else {
        Some(text[..end].to_string())
    }
}

/// The first `**ID…` token on `line` whose id matches the pattern.
fn extract_id(line: &str) -> Option<String> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'*' && bytes[i + 1] == b'*' {
            let rest = &line[i + 2..];
            if let Some(id) = leading_id(rest) {
                return Some(id);
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    None
}

fn has_marker(line: &str) -> bool {
    MARKERS.iter().any(|marker| line.contains(marker))
}

/// True when `line` names `id` as a whole token.
fn names_id(line: &str, id: &str) -> bool {
    let bytes = line.as_bytes();
    let id_bytes = id.as_bytes();
    let mut from = 0;
    while let Some(offset) = line[from..].find(id) {
        let start = from + offset;
        let end = start + id_bytes.len();
        if boundary_before(bytes, start) && boundary_after(bytes, end) {
            return true;
        }
        from = start + 1;
        if from > line.len() {
            break;
        }
    }
    false
}

/// A bold id heading: `**ID …**` with the id terminated by a non-id character
/// and a closing `**` later on the line.
fn is_bold_id_heading(line: &str, id: &str) -> bool {
    let needle = format!("**{id}");
    let Some(pos) = line.find(&needle) else {
        return false;
    };
    let end = pos + needle.len();
    if !boundary_after(line.as_bytes(), end) {
        return false;
    }
    line[end..].contains("**")
}

/// Find the first later line that closes the box named `id`.
fn find_evidence(lines: &[&str], box_index: usize, id: &str) -> Option<(usize, String)> {
    for (offset, line) in lines[box_index + 1..].iter().enumerate() {
        let index = box_index + 1 + offset;
        if !names_id(line, id) {
            continue;
        }
        if line.trim_start().starts_with("- [x]") || has_marker(line) {
            return Some((index + 1, line.trim().to_string()));
        }
        if is_bold_id_heading(line, id) {
            let end = (index + 11).min(lines.len());
            for (ahead, candidate) in lines[index + 1..end].iter().enumerate() {
                if has_marker(candidate) {
                    return Some((index + 2 + ahead, candidate.trim().to_string()));
                }
            }
        }
    }
    None
}

/// Classify every open box at or after `since` (1-based; `0` means all).
fn classify(lines: &[&str], since: usize) -> Vec<Classified> {
    let mut section = String::from("(no heading)");
    let mut out = Vec::new();
    for (index, raw) in lines.iter().enumerate() {
        let line_no = index + 1;
        let line = raw.trim_end();
        let heading = line.trim_start();
        if heading.starts_with('#') {
            section = heading.trim_start_matches('#').trim().to_string();
            continue;
        }
        let Some(rest) = line.strip_prefix("- [ ]") else {
            continue;
        };
        if line_no < since {
            continue;
        }
        let text = rest.trim().to_string();
        let id = extract_id(line);
        let (status, evidence_line, evidence_text) = match &id {
            None => (Status::NoId, None, String::new()),
            Some(id) => match find_evidence(lines, index, id) {
                Some((evidence_line, evidence_text)) => {
                    (Status::Superseded, Some(evidence_line), evidence_text)
                }
                None => (Status::Live, None, String::new()),
            },
        };
        out.push(Classified {
            item: BoxItem {
                line: line_no,
                id,
                section: section.clone(),
                text,
            },
            status,
            evidence_line,
            evidence_text,
        });
    }
    out
}

fn csv_field(field: &str) -> String {
    let needs_quotes = field.contains(',')
        || field.contains('"')
        || field.contains('\n')
        || field.contains('\r')
        || field.starts_with(' ')
        || field.ends_with(' ');
    if needs_quotes {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn usage() {
    eprintln!("usage: todo_triage [--csv <path>] [--since <line>]");
    eprintln!("reads TODO.md from the current directory");
}

fn write_csv(path: &Path, classified: &[Classified]) {
    let mut out = String::from("line,id,status,section,text,evidence_line,evidence_text\n");
    for item in classified {
        let id = item.item.id.as_deref().unwrap_or("NO-ID");
        let evidence_line = item
            .evidence_line
            .map(|line| line.to_string())
            .unwrap_or_default();
        let fields = [
            item.item.line.to_string(),
            id.to_string(),
            item.status.as_str().to_string(),
            item.item.section.clone(),
            item.item.text.clone(),
            evidence_line,
            item.evidence_text.clone(),
        ];
        let row = fields
            .iter()
            .map(|field| csv_field(field))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&row);
        out.push('\n');
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::write(path, out.as_bytes()) {
        Ok(()) => println!(
            "TODO_TRIAGE_CSV wrote {} rows={}",
            path.display(),
            classified.len()
        ),
        Err(error) => eprintln!("TODO_TRIAGE_FAIL cannot write {}: {error}", path.display()),
    }
}

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let mut csv: Option<PathBuf> = None;
    let mut since = 0usize;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--csv" => match arguments.next() {
                Some(value) => csv = Some(PathBuf::from(value)),
                None => {
                    eprintln!("todo_triage: --csv needs a path");
                    return ExitCode::from(2);
                }
            },
            "--since" => match arguments.next() {
                Some(value) => match value.parse::<usize>() {
                    Ok(number) => since = number,
                    Err(_) => {
                        eprintln!("todo_triage: --since needs a line number, got {value}");
                        return ExitCode::from(2);
                    }
                },
                None => {
                    eprintln!("todo_triage: --since needs a line number");
                    return ExitCode::from(2);
                }
            },
            "-h" | "--help" => {
                usage();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("todo_triage: unknown argument {other}");
                usage();
                return ExitCode::from(2);
            }
        }
    }

    let input = Path::new("TODO.md");
    let text = match std::fs::read_to_string(input) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("TODO_TRIAGE_FAIL cannot read {}: {error}", input.display());
            return ExitCode::FAILURE;
        }
    };
    let lines: Vec<&str> = text.lines().collect();
    let classified = classify(&lines, since);

    let mut ticked = 0usize;
    for (index, line) in lines.iter().enumerate() {
        if index + 1 >= since && line.starts_with("- [x]") {
            ticked += 1;
        }
    }
    let unticked = classified.len();
    let live = classified
        .iter()
        .filter(|item| item.status == Status::Live)
        .count();
    let superseded = classified
        .iter()
        .filter(|item| item.status == Status::Superseded)
        .count();
    let no_id = classified
        .iter()
        .filter(|item| item.status == Status::NoId)
        .count();

    println!(
        "TODO_TRIAGE input={} since={} total_boxes={} ticked={} unticked={} superseded={} live={} no_id={}",
        input.display(),
        since,
        ticked + unticked,
        ticked,
        unticked,
        superseded,
        live,
        no_id
    );
    for item in &classified {
        if item.status != Status::Live {
            continue;
        }
        let id = item.item.id.as_deref().unwrap_or("NO-ID");
        println!(
            "LIVE\t{}\t{}\t{}\t{}",
            item.item.line, id, item.item.section, item.item.text
        );
    }

    if let Some(path) = &csv {
        write_csv(path, &classified);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{classify, extract_id, Status};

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

    #[test]
    fn extracts_the_first_dotted_bold_id() {
        assert_eq!(
            extract_id("- [ ] **XCII.1a (P0). Dispatch**").as_deref(),
            Some("XCII.1a")
        );
        assert_eq!(
            extract_id("- [ ] **ALE.S3. Executable reference checker.**").as_deref(),
            Some("ALE.S3")
        );
        assert_eq!(extract_id("- [ ] no bold id here").as_deref(), None);
        assert_eq!(extract_id("- [ ] **A. no dot group**").as_deref(), None);
    }

    #[test]
    fn classifies_live_superseded_and_no_id_boxes() {
        let lines: Vec<&str> = FIXTURE.lines().collect();
        let items = classify(&lines, 0);
        let by_id = |id: &str| {
            items
                .iter()
                .find(|item| item.item.id.as_deref() == Some(id))
                .unwrap_or_else(|| panic!("no box for {id}"))
        };

        assert_eq!(by_id("AAA.1").status, Status::Live);
        assert_eq!(by_id("BBB.2").status, Status::Superseded);
        assert_eq!(by_id("CCC.3").status, Status::Superseded);
        assert_eq!(by_id("DDD.4").status, Status::Live);

        let no_id: Vec<_> = items
            .iter()
            .filter(|item| item.status == Status::NoId)
            .collect();
        assert_eq!(no_id.len(), 1);
    }

    #[test]
    fn heading_changes_update_the_section() {
        let lines: Vec<&str> = FIXTURE.lines().collect();
        let items = classify(&lines, 0);
        let ddd = items
            .iter()
            .find(|item| item.item.id.as_deref() == Some("DDD.4"))
            .expect("DDD.4");
        assert_eq!(ddd.item.section, "Section C");
        let aaa = items
            .iter()
            .find(|item| item.item.id.as_deref() == Some("AAA.1"))
            .expect("AAA.1");
        assert_eq!(aaa.item.section, "Section A");
    }

    #[test]
    fn counts_add_up() {
        let lines: Vec<&str> = FIXTURE.lines().collect();
        let items = classify(&lines, 0);
        let live = items.iter().filter(|i| i.status == Status::Live).count();
        let superseded = items
            .iter()
            .filter(|i| i.status == Status::Superseded)
            .count();
        let no_id = items.iter().filter(|i| i.status == Status::NoId).count();
        assert_eq!(items.len(), 5);
        assert_eq!((live, superseded, no_id), (2, 2, 1));
    }
}
