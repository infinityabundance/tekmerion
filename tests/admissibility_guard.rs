//! XCII.102 / T11.1.1 and XCII.104 / T11.16.2, T11.16.5 — admissibility is a
//! derived conjunction, never a label, and the accepted set is compared by
//! **exact task-key equality**, never by row count.
//!
//! The committed evidence table `research/axis-a/evidence-dimensions.csv` must
//! never report `currently_admissible = yes` unless **every** conjunct is `yes`:
//!
//! ```text
//! admissible(e) ⇔ valid_proof(e) ∧ artifact_bound(e) ∧ statement_bound(e)
//!                 ∧ dependencies_valid(e) ∧ ¬revoked(e)
//! ```
//!
//! T11.16.5: one duplicated task plus one omitted task preserves the row count,
//! so a count check cannot catch it.  This guard rejects duplicate task keys and
//! requires the evidence task set to **equal** the `official_accepted` ledger
//! set.  The `exact_task_set_equality_not_cardinality` control feeds it a table
//! with one duplicate and one omission (same cardinality) and requires failure.
//!
//! T11.16.2: every accepted task whose coverage row records
//! `construction = transplanted:<receipt>` must be `independently_constructed =
//! no` — a disclosed transplant is non-independent by definition.
//!
//! It reads only committed CSV, so it is hermetic.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const TABLE: &str = "research/axis-a/evidence-dimensions.csv";
const COVERAGE: &str = "research/axis-a/coverage.csv";

fn repo() -> PathBuf {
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

fn parse_table(text: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let mut lines = text
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty());
    let header = parse_csv_line(lines.next().expect("header line"));
    let rows = lines.map(parse_csv_line).collect();
    (header, rows)
}

fn column(header: &[String], name: &str) -> Option<usize> {
    header.iter().position(|h| h == name)
}

/// The whole guard, as a pure function of two CSV texts, so the negative
/// control can hand it a synthetic table without touching the committed files.
fn check_guard(evidence_text: &str, coverage_text: &str) -> Result<(), String> {
    let (header, rows) = parse_table(evidence_text);
    let need = |name: &str| {
        column(&header, name).ok_or_else(|| format!("evidence table: missing column {name:?}"))
    };
    let i_task = need("task")?;
    let i_valid = need("valid_proof")?;
    let i_art = need("artifact_bound")?;
    let i_stmt = need("statement_bound")?;
    let i_dep = need("dependency_closed")?;
    let i_rev = need("revoked")?;
    let i_adm = need("currently_admissible")?;
    let i_indep = column(&header, "independently_constructed");

    let mut problems: Vec<String> = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut evidence_tasks: BTreeSet<String> = BTreeSet::new();
    let mut by_task: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (n, f) in rows.iter().enumerate() {
        if f.len() != header.len() {
            problems.push(format!(
                "row {}: {} fields vs {} columns",
                n + 1,
                f.len(),
                header.len()
            ));
            continue;
        }
        let task = &f[i_task];
        *seen.entry(task.clone()).or_insert(0) += 1;
        evidence_tasks.insert(task.clone());
        by_task.insert(task.clone(), f.clone());

        let adm = &f[i_adm];
        if !matches!(adm.as_str(), "yes" | "no" | "unknown") {
            problems.push(format!(
                "{task}: currently_admissible={adm:?} is not yes/no/unknown"
            ));
        }
        if adm == "yes" {
            for (name, idx) in [
                ("valid_proof", i_valid),
                ("artifact_bound", i_art),
                ("statement_bound", i_stmt),
                ("dependency_closed", i_dep),
            ] {
                if f[idx] != "yes" {
                    problems.push(format!(
                        "{task}: currently_admissible=yes but {name}={}",
                        f[idx]
                    ));
                }
            }
            if f[i_rev] != "no" {
                problems.push(format!(
                    "{task}: currently_admissible=yes but revoked={}",
                    f[i_rev]
                ));
            }
        }
    }

    for (task, count) in &seen {
        if *count > 1 {
            problems.push(format!("duplicate task {task} ({count} rows)"));
        }
    }

    // The accepted ledger and its disclosed transplants.
    let (cov_header, cov_rows) = parse_table(coverage_text);
    let c_task = column(&cov_header, "task")
        .ok_or_else(|| "coverage: missing column \"task\"".to_string())?;
    let c_status = column(&cov_header, "status")
        .ok_or_else(|| "coverage: missing column \"status\"".to_string())?;
    let c_construction = column(&cov_header, "construction");
    let mut accepted: BTreeSet<String> = BTreeSet::new();
    let mut accepted_transplanted: BTreeSet<String> = BTreeSet::new();
    for f in &cov_rows {
        if f.get(c_status).map(String::as_str) != Some("official_accepted") {
            continue;
        }
        let task = f[c_task].clone();
        if let Some(idx) = c_construction {
            if f.get(idx)
                .map(|c| c.starts_with("transplanted:"))
                .unwrap_or(false)
            {
                accepted_transplanted.insert(task.clone());
            }
        }
        accepted.insert(task);
    }

    // Exact set equality, not cardinality.
    for task in accepted.difference(&evidence_tasks) {
        problems.push(format!("missing accepted task {task}"));
    }
    for task in evidence_tasks.difference(&accepted) {
        problems.push(format!("extra task not official_accepted {task}"));
    }

    // T11.16.2: a disclosed transplant is never independent.
    if let Some(ii) = i_indep {
        for task in &accepted_transplanted {
            if let Some(row) = by_task.get(task) {
                if row[ii] != "no" {
                    problems.push(format!(
                        "{task}: transplanted construction but independently_constructed={}",
                        row[ii]
                    ));
                }
            }
        }
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

#[test]
fn admissibility_yes_requires_every_conjunct_yes() {
    let evidence = fs::read_to_string(repo().join(TABLE))
        .unwrap_or_else(|e| panic!("{}: {e}", repo().join(TABLE).display()));
    let coverage = fs::read_to_string(repo().join(COVERAGE))
        .unwrap_or_else(|e| panic!("{}: {e}", repo().join(COVERAGE).display()));
    check_guard(&evidence, &coverage).unwrap_or_else(|e| panic!("admissibility guard: {e}"));
}

#[test]
fn exact_task_set_equality_not_cardinality() {
    // Three evidence rows (a, b, b) and three accepted tasks (a, b, c): one
    // duplicated key and one omission, so the cardinality is identical.
    let header = "task,historically_accepted,valid_proof,currently_reproducible,\
dependency_closed,artifact_bound,independently_constructed,statement_bound,revoked,\
currently_admissible\n";
    let row = |t: &str| {
        format!("{t},unknown,unknown,unknown,unknown,unknown,unknown,unknown,no,unknown\n")
    };
    let evidence = format!("{header}{}{}{}", row("a"), row("b"), row("b"));
    let coverage = "task,status,construction\n\
a,official_accepted,generated:x\n\
b,official_accepted,generated:x\n\
c,official_accepted,generated:x\n";
    let err = check_guard(&evidence, coverage)
        .expect_err("a duplicate plus an omission must fail despite equal cardinality");
    eprintln!("negative control refusal: {err}");
    assert!(
        err.contains("duplicate task b"),
        "expected the duplicate to be named, got: {err}"
    );
    assert!(
        err.contains("missing accepted task c"),
        "expected the omission to be named, got: {err}"
    );
}
