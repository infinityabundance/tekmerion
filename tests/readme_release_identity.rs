//! README release identity (T10.6.5).
//!
//! The README names the published release and links the matching crates.io
//! version.  Both must equal the `[package] version` in `Cargo.toml`.  This is
//! hermetic: it reads two committed files and touches no network.
//!
//! It fails in either direction: a stale README (version line or crates.io URL)
//! or a version bump in `Cargo.toml` not carried into the README.
//!
//! XCII.90 adds the same treatment for the headline ledger counts: the accepted
//! and unsupported totals quoted in the README must equal the values derived
//! from `research/axis-a/coverage.csv` in both directions.  A hand-edited count
//! (or a ledger that moved without the README) fails here.

use std::fs;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The `version` under `[package]` in `Cargo.toml`, without a TOML dependency.
fn cargo_version() -> String {
    let text = fs::read_to_string(repo().join("Cargo.toml")).expect("Cargo.toml");
    let mut in_package = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_package = t == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some(rest) = t.strip_prefix("version") else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(rest) = rest.strip_prefix('=') {
            let value = rest.trim().trim_matches('"').trim();
            assert!(!value.is_empty(), "empty [package] version");
            return value.to_string();
        }
    }
    panic!("no [package] version in Cargo.toml");
}

/// The version named in the README's published-release sentence.
fn readme_published_version(readme: &str) -> String {
    let line = readme
        .lines()
        .find(|l| l.contains("The published release is"))
        .expect("README must state the published release");
    let start = line
        .find('`')
        .unwrap_or_else(|| panic!("published-release line has no backticked version: {line}"))
        + 1;
    let rest = &line[start..];
    let end = rest
        .find('`')
        .unwrap_or_else(|| panic!("published-release version is not closed: {line}"));
    rest[..end].to_string()
}

/// The version in the first `crates.io/crates/tekmerion/<version>` link.
fn readme_crates_version(readme: &str) -> String {
    let marker = "crates.io/crates/tekmerion/";
    let idx = readme
        .find(marker)
        .unwrap_or_else(|| panic!("README has no versioned crates.io link ({marker})"))
        + marker.len();
    let rest = &readme[idx..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    let version = &rest[..end];
    assert!(
        !version.is_empty(),
        "README crates.io link has no version after {marker}"
    );
    version.to_string()
}

/// `(accepted, unsupported, superseded, total)` derived from the ledger.
fn coverage_counts() -> (usize, usize, usize, usize) {
    let text =
        fs::read_to_string(repo().join("research/axis-a/coverage.csv")).expect("coverage.csv");
    let mut lines = text.lines();
    let header = lines.next().expect("coverage.csv has a header");
    let status_idx = header
        .split(',')
        .map(|c| c.trim().trim_matches('"'))
        .position(|c| c == "status")
        .expect("coverage.csv has a status column");

    let (mut accepted, mut unsupported, mut superseded, mut total) = (0, 0, 0, 0);
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        total += 1;
        let status = line
            .split(',')
            .nth(status_idx)
            .map(|s| s.trim().trim_matches('"'));
        match status {
            Some("official_accepted") => accepted += 1,
            Some("unsupported") => unsupported += 1,
            Some("superseded") => superseded += 1,
            _ => {}
        }
    }
    (accepted, unsupported, superseded, total)
}

/// Parse a markdown table cell that is a bolded integer, e.g. `**249**`.
fn bold_number(cell: &str) -> usize {
    cell.trim()
        .trim_matches('*')
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("expected a bolded integer cell, got {cell:?}"))
}

/// The bolded integer immediately before `marker` in the line containing it.
fn bold_number_before(readme: &str, marker: &str) -> usize {
    let line = readme
        .lines()
        .find(|l| l.contains(marker))
        .unwrap_or_else(|| panic!("README has no line containing {marker:?}"));
    let idx = line.find(marker).expect("marker offset");
    let prefix = &line[..idx];
    let close = prefix.rfind("**").expect("bolded number before marker");
    let open = prefix[..close]
        .rfind("**")
        .expect("opening ** of the number");
    prefix[open + 2..close]
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("no bolded integer before {marker:?} in {line:?}"))
}

/// The `(**Total**, accepted, total)` cells of the README's architecture table.
fn readme_total_row(readme: &str) -> (usize, usize) {
    let line = readme
        .lines()
        .find(|l| l.trim_start().starts_with("| **Total** |"))
        .expect("README has a `| **Total** |` architecture row");
    let cells: Vec<&str> = line.split('|').collect();
    assert!(cells.len() >= 4, "unexpected Total row shape: {line:?}");
    (bold_number(cells[2]), bold_number(cells[3]))
}

#[test]
fn readme_ledger_counts_equal_coverage_csv() {
    let (accepted, unsupported, superseded, total) = coverage_counts();
    assert_eq!(total, 898, "coverage.csv must still list 898 tasks");
    assert_eq!(
        accepted + unsupported + superseded,
        total,
        "every ledger row must be accepted, unsupported or superseded"
    );

    let readme = fs::read_to_string(repo().join("README.md")).expect("README.md");
    let (readme_accepted, readme_total) = readme_total_row(&readme);

    assert_eq!(
        readme_accepted, accepted,
        "README Total accepted must equal coverage.csv accepted ({accepted})"
    );
    assert_eq!(
        readme_total, total,
        "README Total corpus must equal coverage.csv rows ({total})"
    );
    assert_eq!(
        bold_number_before(&readme, " accepted in total"),
        accepted,
        "README's 'accepted in total' must equal coverage.csv accepted ({accepted})"
    );
    let readme_unsupported = bold_number_before(&readme, " are unsupported");
    assert_eq!(
        readme_unsupported, unsupported,
        "README unsupported count must equal coverage.csv unsupported ({unsupported})"
    );
}

/// The slice after `:"key":`, skipping string occurrences that are not keys.
fn json_value<'a>(text: &'a str, key: &str) -> &'a str {
    let needle = format!("\"{key}\"");
    let mut start = 0usize;
    while let Some(rel) = text[start..].find(&needle) {
        let idx = start + rel + needle.len();
        let rest = text[idx..].trim_start();
        if let Some(rest) = rest.strip_prefix(':') {
            return rest.trim_start();
        }
        start = idx;
    }
    panic!("JSON has no key {key:?}");
}

/// Parse the object body of JSON key `key` (a minimal `{...}` brace matcher;
/// the ledger has no nested strings in object bodies that matter here).
fn json_object<'a>(text: &'a str, key: &str) -> &'a str {
    let rest = json_value(text, key);
    assert!(rest.starts_with('{'), "JSON key {key:?} is not an object");
    let open = text.len() - rest.len();

    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (off, ch) in text[open..].char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    let end = open + off;
                    return &text[open + 1..end];
                }
            }
            _ => {}
        }
    }
    panic!("unterminated JSON object for key {key:?}");
}

/// Parse the non-negative integer value of JSON key `key`.
fn json_usize(text: &str, key: &str) -> usize {
    let rest = json_value(text, key);
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end]
        .parse()
        .unwrap_or_else(|_| panic!("JSON key {key:?} is not an integer"))
}

/// The `(accepted, tasks)` cells of one architecture row in the README table.
fn readme_arch_row(readme: &str, arch: &str) -> (usize, usize) {
    let prefix = format!("| {arch} |");
    let line = readme
        .lines()
        .find(|l| l.trim_start().starts_with(&prefix))
        .unwrap_or_else(|| panic!("README has no `{prefix}` architecture row"));
    let cells: Vec<&str> = line.split('|').collect();
    assert!(cells.len() >= 4, "unexpected {arch} row shape: {line:?}");
    (
        cells[2]
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("bad {arch} accepted cell in {line:?}")),
        cells[3]
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("bad {arch} task-count cell in {line:?}")),
    )
}

/// Count accepted rows in `coverage.csv` whose `column` equals `value`.
fn accepted_with(column: &str, value: &str) -> usize {
    let text =
        fs::read_to_string(repo().join("research/axis-a/coverage.csv")).expect("coverage.csv");
    let mut lines = text.lines();
    let header = lines.next().expect("coverage.csv has a header");
    let fields: Vec<&str> = header
        .split(',')
        .map(|c| c.trim().trim_matches('"'))
        .collect();
    let idx = fields
        .iter()
        .position(|c| *c == column)
        .unwrap_or_else(|| panic!("coverage.csv has no {column} column"));
    let status_idx = fields
        .iter()
        .position(|c| *c == "status")
        .expect("coverage.csv has a status column");
    lines
        .filter(|line| !line.trim().is_empty())
        .filter(|line| {
            let cells: Vec<&str> = line
                .split(',')
                .map(|s| s.trim().trim_matches('"'))
                .collect();
            cells.get(status_idx) == Some(&"official_accepted") && cells.get(idx) == Some(&value)
        })
        .count()
}

#[test]
fn readme_coverage_ledger_matches_summary_and_csv() {
    let summary = fs::read_to_string(repo().join("research/axis-a/coverage-summary.json"))
        .expect("coverage-summary.json");
    let by_arch = json_object(&summary, "by_arch");
    let arm_obj = json_object(by_arch, "arm");
    let x86_obj = json_object(by_arch, "x86");
    let arm_accepted = json_usize(arm_obj, "accepted");
    let x86_accepted = json_usize(x86_obj, "accepted");
    let arm_total = json_usize(&summary, "arm");
    let x86_total = json_usize(&summary, "x86");
    let total = json_usize(&summary, "total");
    let accepted = json_usize(&summary, "official_accepted");
    let unsupported = json_usize(&summary, "unsupported");

    let (csv_accepted, csv_unsupported, _csv_superseded, csv_total) = coverage_counts();
    assert_eq!(
        accepted, csv_accepted,
        "coverage-summary.json official_accepted must equal coverage.csv accepted"
    );
    assert_eq!(
        unsupported, csv_unsupported,
        "coverage-summary.json unsupported must equal coverage.csv unsupported"
    );
    assert_eq!(
        total, csv_total,
        "coverage-summary.json total must equal coverage.csv rows"
    );
    assert_eq!(
        arm_accepted + x86_accepted,
        accepted,
        "by_arch accepted split must sum to official_accepted"
    );

    let provenance = json_object(&summary, "provenance");
    let construction = json_object(&summary, "construction");
    let structural = json_usize(provenance, "structural");
    let ported = json_usize(provenance, "ported");
    let mixed = json_usize(provenance, "mixed");
    let generated = json_usize(construction, "generated");
    let transplanted = json_usize(construction, "transplanted");

    let solver_free = accepted_with("solver", "solver-free");
    let solver_assisted = accepted_with("solver", "solver-assisted");

    let readme = fs::read_to_string(repo().join("README.md")).expect("README.md");
    let (readme_arm_accepted, readme_arm_total) = readme_arch_row(&readme, "ARM");
    let (readme_x86_accepted, readme_x86_total) = readme_arch_row(&readme, "x86");
    assert_eq!(
        readme_arm_accepted, arm_accepted,
        "README ARM accepted must equal coverage-summary.json by_arch.arm.accepted"
    );
    assert_eq!(
        readme_x86_accepted, x86_accepted,
        "README x86 accepted must equal coverage-summary.json by_arch.x86.accepted"
    );
    assert_eq!(
        readme_arm_total, arm_total,
        "README ARM row must equal coverage-summary.json arm"
    );
    assert_eq!(
        readme_x86_total, x86_total,
        "README x86 row must equal coverage-summary.json x86"
    );
    assert!(
        readme.contains(&format!(
            "provenance **{structural} structural / {ported} ported / {mixed} mixed**"
        )),
        "README provenance split must equal coverage-summary.json provenance"
    );
    assert!(
        readme.contains(&format!(
            "construction **{generated} generated / {transplanted} transplanted**"
        )),
        "README construction split must equal coverage-summary.json construction"
    );
    assert!(
        readme.contains(&format!(
            "solver **{solver_free} solver-free / {solver_assisted} solver-assisted**"
        )),
        "README solver split must equal coverage.csv accepted solver counts"
    );
}

#[test]
fn readme_names_the_cargo_version_as_the_published_release() {
    let cargo = cargo_version();
    let readme = fs::read_to_string(repo().join("README.md")).expect("README.md");

    assert_eq!(
        readme_published_version(&readme),
        cargo,
        "README's published-release line must name Cargo.toml's version"
    );
    assert_eq!(
        readme_crates_version(&readme),
        cargo,
        "README's crates.io link version must equal Cargo.toml's version"
    );
    assert!(
        readme.contains(&format!("v{cargo}")),
        "README must name the published tag v{cargo}"
    );
}
