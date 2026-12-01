//! RV.27: `refcheck <cert> [--rehash]`.
//!
//! Prints the stage-by-stage diagnostic table for one native certificate and
//! exits 0 only when the certificate is accepted end to end.
//!
//! The table carries a `step` column, so the CNF/encoding/LRAT stages are
//! attributed to the bitblast step id they checked (RV.35), and a `measure`
//! column that labels `lrat_grammar` as `parse+replay` rather than grammar-only
//! (RV.34).
//!
//! `--rehash` runs the malicious-evidence control: the LRAT payload is changed in
//! a syntactically valid but logically wrong way, every affected digest is
//! recomputed (blob digest and the step's declared digest), and the diagnosis is
//! run on the re-rendered certificate. The control succeeds when the digests stage
//! is `ok` and the refusal lands at `lrat_accept`. The exit status still reports
//! the diagnosed certificate, so the control exits 1.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::refcheck::{diagnose, rehash_lrat, Outcome, Report, Stage};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args));
}

fn run(args: &[String]) -> i32 {
    let rehash = args.iter().any(|argument| argument == "--rehash");
    let mut positional: Vec<&String> = Vec::new();
    for argument in args {
        match argument.as_str() {
            "--rehash" => {}
            "-h" | "--help" => {
                usage();
                return 0;
            }
            other if other.starts_with('-') => {
                eprintln!("refcheck: unknown option {other}");
                usage();
                return 2;
            }
            _ => positional.push(argument),
        }
    }
    if positional.len() != 1 {
        usage();
        return 2;
    }
    let certificate = PathBuf::from(positional[0]);
    if rehash {
        rehash_control(&certificate)
    } else {
        plain(&certificate)
    }
}

fn usage() {
    eprintln!("usage: refcheck <cert> [--rehash]");
}

fn plain(path: &Path) -> i32 {
    let report = diagnose(path);
    println!("refcheck: {}", path.display());
    println!("{}", table(&report));
    print_blobs(&report);
    println!("verdict: {}", report.verdict());
    if report.accepted() {
        0
    } else {
        1
    }
}

fn rehash_control(path: &Path) -> i32 {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("refcheck: cannot read {}: {error}", path.display());
            return 2;
        }
    };
    let mutated = match rehash_lrat(&source) {
        Ok(mutated) => mutated,
        Err(reason) => {
            eprintln!("refcheck: cannot build the rehash control: {reason}");
            return 2;
        }
    };
    let temp = temp_path();
    if let Err(error) = std::fs::write(&temp, &mutated) {
        eprintln!("refcheck: cannot write {}: {error}", temp.display());
        return 2;
    }
    let report = diagnose(&temp);
    let digests_ok = report.outcome(Stage::Digests) == &Outcome::Ok;
    let accept_refused = matches!(report.outcome(Stage::LratAccept), Outcome::Refused(_));

    println!(
        "refcheck --rehash: {} (LRAT antecedent changed; blob and declared digests recomputed)",
        path.display()
    );
    println!("control file: {}", temp.display());
    println!("{}", table(&report));
    print_blobs(&report);
    println!("verdict: {}", report.verdict());
    if digests_ok && accept_refused {
        println!(
            "control: digests=ok lrat_accept=refused (the refusal is logical, not a hash mismatch)"
        );
    } else {
        println!("control: FAILED (digests_ok={digests_ok} lrat_accept_refused={accept_refused})");
    }

    let _ = std::fs::remove_file(&temp);
    if report.accepted() {
        0
    } else {
        1
    }
}

fn temp_path() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "tekmerion-refcheck-{}-{nanos}.cert",
        std::process::id()
    ))
}

fn table(report: &Report) -> String {
    let header = ["stage", "step", "measure", "outcome", "detail", "ms"];
    let rows: Vec<Vec<String>> = report
        .stages
        .iter()
        .map(|stage| {
            vec![
                stage.stage.name().to_string(),
                stage
                    .step_id
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                stage.stage.measurement().to_string(),
                stage.outcome.label().to_string(),
                stage.detail.clone(),
                format!("{:.3}", stage.millis()),
            ]
        })
        .collect();

    let columns = header.len();
    let mut widths = vec![0usize; columns];
    for (index, cell) in header.iter().enumerate() {
        widths[index] = cell.chars().count();
    }
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.chars().count());
        }
    }

    let header_cells: Vec<String> = header.iter().map(|cell| cell.to_string()).collect();
    let rule: Vec<String> = widths.iter().map(|width| "-".repeat(*width)).collect();
    let mut out = String::new();
    out.push_str(&row(&header_cells, &widths));
    out.push_str(&row(&rule, &widths));
    for cells in &rows {
        out.push_str(&row(cells, &widths));
    }
    out
}

fn row(cells: &[String], widths: &[usize]) -> String {
    let mut out = String::new();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            out.push_str(" | ");
        }
        out.push_str(&pad(cell, widths[index]));
    }
    out.push('\n');
    out
}

fn pad(cell: &str, width: usize) -> String {
    let mut out = cell.to_string();
    out.push_str(&" ".repeat(width.saturating_sub(cell.chars().count())));
    out
}

fn print_blobs(report: &Report) {
    if report.blobs.is_empty() {
        println!("blobs: none");
    } else {
        println!("blobs:");
        for blob in &report.blobs {
            println!(
                "  {} declared={} computed={} length={}/{} {}",
                blob.kind,
                blob.declared_digest,
                blob.computed_digest,
                blob.declared_len,
                blob.actual_len,
                if blob.ok() { "ok" } else { "REFUSED" }
            );
        }
    }
    match report.annotated_deletions {
        Some(count) => println!("annotated_deletions: {count}"),
        None => println!("annotated_deletions: n/a"),
    }
}
