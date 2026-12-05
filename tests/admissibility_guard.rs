//! XCII.102 / T11.1.1 — admissibility is a derived conjunction, never a label.
//!
//! The committed evidence table `research/axis-a/evidence-dimensions.csv` must
//! never report `currently_admissible = yes` unless **every** conjunct is `yes`:
//!
//! ```text
//! admissible(e) ⇔ valid_proof(e) ∧ artifact_bound(e) ∧ statement_bound(e)
//!                 ∧ dependencies_valid(e) ∧ ¬revoked(e)
//! ```
//!
//! In particular admissibility is never `yes` without artifact binding. The
//! generator `tools/evidence_dimensions.py` computes this with three-valued
//! logic (`yes` only if all conjuncts `yes`; `no` if any is `no`; otherwise
//! `unknown`); this guard fails the build if a future regeneration ever lets a
//! `yes` through with a non-`yes` conjunct.
//!
//! It reads only committed CSV, so it is hermetic.

use std::fs;
use std::path::Path;

const TABLE: &str = "research/axis-a/evidence-dimensions.csv";
const COVERAGE: &str = "research/axis-a/coverage.csv";

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Split one RFC-4180-style CSV line, honouring double quotes and `""` escapes.
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => out.push(std::mem::take(&mut cur)),
                _ => cur.push(c),
            }
        }
    }
    out.push(cur);
    out
}

fn column(header: &[String], name: &str) -> usize {
    header
        .iter()
        .position(|h| h == name)
        .unwrap_or_else(|| panic!("{TABLE}: missing column {name:?}"))
}

#[test]
fn admissibility_yes_requires_every_conjunct_yes() {
    let table = fs::read_to_string(repo().join(TABLE))
        .unwrap_or_else(|e| panic!("{}: {e}", repo().join(TABLE).display()));
    let mut lines = table
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty());

    let header = parse_csv_line(lines.next().expect("header line"));
    let i_task = column(&header, "task");
    let i_valid = column(&header, "valid_proof");
    let i_art = column(&header, "artifact_bound");
    let i_stmt = column(&header, "statement_bound");
    let i_dep = column(&header, "dependency_closed");
    let i_rev = column(&header, "revoked");
    let i_adm = column(&header, "currently_admissible");

    let mut rows = 0usize;
    for (n, line) in lines.enumerate() {
        let f = parse_csv_line(line);
        assert_eq!(
            f.len(),
            header.len(),
            "row {}: {} fields vs {} columns",
            n + 1,
            f.len(),
            header.len()
        );
        let task = &f[i_task];
        let adm = &f[i_adm];
        assert!(
            matches!(adm.as_str(), "yes" | "no" | "unknown"),
            "{task}: currently_admissible={adm:?} is not yes/no/unknown"
        );
        if adm == "yes" {
            for (name, idx) in [
                ("valid_proof", i_valid),
                ("artifact_bound", i_art),
                ("statement_bound", i_stmt),
                ("dependency_closed", i_dep),
            ] {
                assert_eq!(
                    f[idx], "yes",
                    "{task}: currently_admissible=yes but {name}={}",
                    f[idx]
                );
            }
            assert_eq!(
                f[i_rev], "no",
                "{task}: currently_admissible=yes but revoked={}",
                f[i_rev]
            );
        }
        rows += 1;
    }

    // One row per accepted answer, so a table that silently drops or duplicates
    // an accepted task is also a failure.
    let coverage = fs::read_to_string(repo().join(COVERAGE))
        .unwrap_or_else(|e| panic!("{}: {e}", repo().join(COVERAGE).display()));
    let mut cov_lines = coverage
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty());
    let cov_header = parse_csv_line(cov_lines.next().expect("coverage header"));
    let i_status = column(&cov_header, "status");
    let accepted = cov_lines
        .filter(|l| {
            let f = parse_csv_line(l);
            f.get(i_status).map(String::as_str) == Some("official_accepted")
        })
        .count();
    assert_eq!(
        rows, accepted,
        "evidence-dimensions.csv has {rows} rows, coverage.csv has {accepted} official_accepted"
    );
}
