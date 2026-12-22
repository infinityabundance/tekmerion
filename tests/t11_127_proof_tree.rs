//! T11.127.2 tests: native proof-tree metrics tracker, committed-log parsing,
//! rising-tree refusal and fail-closed malformed counters.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::proof_tree_metrics as ptm;
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.proof-tree-metrics.v1.json"),
        report,
    )
    .expect("report validates against schema");
}

fn counters(outer: i64, completions: i64, splits: i64, atoms: i64) -> ptm::TreeCounters {
    ptm::TreeCounters {
        outer_branches: outer,
        branch_completions: completions,
        split_nodes: splits,
        max_binary_atoms_per_branch: atoms,
    }
}

#[test]
fn parses_actual_committed_logs_and_derives_exact_counters() {
    let fix = repo_root().join("research/receipts/t11_135_1-measurements/branch33_fix_dev_run.out");
    let (fix_counters, format) = ptm::parse_log_file(&fix).expect("parse branch33_fix");
    assert_eq!(format, ptm::LogFormat::DiagnosticSummary);
    assert_eq!(fix_counters, counters(33, 32, 41, 34));

    let dev = repo_root().join("research/receipts/t11_135_1-measurements/dev_run.out");
    let (dev_counters, _) = ptm::parse_log_file(&dev).expect("parse dev_run");
    assert_eq!(dev_counters, counters(33, 32, 40, 34));

    let marker =
        repo_root().join("research/receipts/t11_135_1-measurements/dev_run_marker_summary.txt");
    let (marker_counters, marker_format) =
        ptm::parse_log_file(&marker).expect("parse marker summary");
    assert_eq!(marker_format, ptm::LogFormat::CaptureMarkerSummary);
    assert_eq!(marker_counters, counters(33, 32, 40, 34));

    let report = ptm::build_report(&repo_root()).expect("report");
    validate_report(&report);
    let logs = report.get_array("logs").expect("logs");
    assert_eq!(logs.len(), ptm::COMMITTED_LOG_PATHS.len());
    for log in logs {
        assert_eq!(log.get_u64("bytes").unwrap_or(0) > 0, true);
        assert_eq!(log.get_str("sha256").unwrap_or("").len(), 64);
    }
    let comparisons = report.get_array("comparisons").expect("comparisons");
    assert!(!comparisons.is_empty());
    for comparison in comparisons {
        // The committed fix run increased split_nodes from 40 to 41 with
        // unchanged max atoms, so it must not be presented as progress.
        assert_eq!(comparison.get_bool("progress"), Some(false));
        assert_eq!(comparison.get_str("verdict"), Some("tree_rising"));
    }
}

#[test]
fn metrics_fall_as_elimination_progresses_and_rising_tree_is_not_progress() {
    let baseline_text = "\
TEK_MEM label=bridge:entry rss_kb=1
TEK_MEM label=bridge:solve_residual:bad_nonempty:12 rss_kb=1
TEK_MEM label=bridge:solve_residual:bad_nonempty:7 rss_kb=1
TEK_MEM label=bridge:split:node rss_kb=1
TEK_MEM label=bridge:solve_residual:bad_nonempty:5 rss_kb=1
TEK_MEM label=bridge:done rss_kb=1
TEK_MEM label=bridge:entry rss_kb=1
TEK_MEM label=bridge:solve_residual:bad_nonempty:9 rss_kb=1
TEK_MEM label=bridge:done rss_kb=1
";
    let candidate_text = "\
TEK_MEM label=bridge:entry rss_kb=1
TEK_MEM label=bridge:solve_residual:bad_nonempty:4 rss_kb=1
TEK_MEM label=bridge:done rss_kb=1
TEK_MEM label=bridge:entry rss_kb=1
TEK_MEM label=bridge:solve_residual:bad_nonempty:2 rss_kb=1
TEK_MEM label=bridge:done rss_kb=1
";
    let baseline = ptm::parse_markers(baseline_text).expect("baseline markers");
    let candidate = ptm::parse_markers(candidate_text).expect("candidate markers");
    assert_eq!(baseline, counters(2, 2, 1, 12));
    assert_eq!(candidate, counters(2, 2, 0, 4));
    let comparison = ptm::compare_runs(&baseline, &candidate).expect("compare");
    assert!(comparison.progress);
    assert!(!comparison.tree_rising);
    assert_eq!(comparison.verdict, "progress");
    assert_eq!(comparison.atoms_reduced, 8);
    assert_eq!(comparison.split_nodes_delta, -1);
    assert_eq!(comparison.atoms_reduced_percent_x100, 6666);

    // Rising tree with lower atoms is still not progress.
    let rising_tree = compare_rising(&baseline, &counters(3, 2, 2, 2));
    assert!(!rising_tree.progress);
    assert!(rising_tree.tree_rising);
    assert_eq!(rising_tree.verdict, "tree_rising");

    // Rising atoms alone is a rising tree.
    let rising_atoms = ptm::compare_runs(&baseline, &counters(2, 2, 1, 13)).unwrap();
    assert!(!rising_atoms.progress);
    assert_eq!(rising_atoms.verdict, "tree_rising");

    // Equal tree with no atom decrease is not progress.
    let flat = ptm::compare_runs(&baseline, &baseline).unwrap();
    assert!(!flat.progress);
    assert_eq!(flat.verdict, "not_progress");
}

fn compare_rising(
    baseline: &ptm::TreeCounters,
    candidate: &ptm::TreeCounters,
) -> ptm::EliminationComparison {
    ptm::compare_runs(baseline, candidate).expect("compare")
}

#[test]
fn malformed_and_inconsistent_counters_fail_closed() {
    // Malformed summary line fields.
    assert!(ptm::parse_summary_line(
        "tomont_memory_diagnosis: tree_counters=outer_branches=x branch_completions=1 split_nodes=0 max_binary_atoms_per_branch=0"
    )
    .is_err());
    assert!(ptm::parse_summary_line(
        "tomont_memory_diagnosis: tree_counters=outer_branches=1 branch_completions=1 split_nodes=0"
    )
    .is_err());
    assert!(ptm::parse_summary_line(
        "tomont_memory_diagnosis: tree_counters=outer_branches=1 branch_completions=1 split_nodes=0 max_binary_atoms_per_branch=0 extra=1"
    )
    .is_err());
    // Negative counters and completions exceeding entries.
    assert!(ptm::parse_summary_line(
        "tomont_memory_diagnosis: tree_counters=outer_branches=-1 branch_completions=0 split_nodes=0 max_binary_atoms_per_branch=0"
    )
    .is_err());
    assert!(ptm::parse_summary_line(
        "tomont_memory_diagnosis: tree_counters=outer_branches=1 branch_completions=2 split_nodes=0 max_binary_atoms_per_branch=0"
    )
    .is_err());
    // Marker stream: bad count, done without entry, unknown label.
    assert!(ptm::parse_markers("bridge:entry\nbridge:solve_residual:bad_nonempty:x\n").is_err());
    assert!(ptm::parse_markers("bridge:done\n").is_err());
    assert!(ptm::parse_markers("bridge:entry\nbridge:unknown:thing\n").is_err());
    assert!(ptm::parse_markers("bridge:entry\nbridge:solve_residual:bad_nonempty:-2\n").is_err());
    // Conflicting summary vs marker stream must fail closed.
    let conflicting = "\
tomont_memory_diagnosis: tree_counters=outer_branches=2 branch_completions=2 split_nodes=1 max_binary_atoms_per_branch=3
TEK_MEM label=bridge:entry
TEK_MEM label=bridge:split:node
TEK_MEM label=bridge:done
TEK_MEM label=bridge:entry
TEK_MEM label=bridge:done
";
    assert!(ptm::parse_log_text(conflicting).is_err());
    // Missing counters entirely.
    assert!(ptm::parse_log_text("no counters here\n").is_err());
    // Missing input file.
    assert!(ptm::parse_log_file(&PathBuf::from("/nonexistent/proof-tree.log")).is_err());
}

#[test]
fn capture_marker_summary_is_parsed_and_report_markdown_is_deterministic() {
    let text = fs::read_to_string(
        repo_root().join("research/receipts/t11_135_1-measurements/branch33_capture_markers.txt"),
    )
    .expect("capture markers");
    let summary = ptm::parse_capture_marker_summary(&text).expect("summary");
    assert_eq!(summary.outer_branches, 33);
    assert_eq!(summary.branch_completions, 32);
    assert_eq!(summary.split_nodes, 40);
    let (parsed, _) = ptm::parse_log_text(&text).expect("parse capture marker file");
    assert_eq!(parsed, summary);
    // The last-branch marker sequence is validated but not added to totals.
    assert_eq!(summary.max_binary_atoms_per_branch, 0);

    let report = ptm::build_report(&repo_root()).expect("report");
    let markdown = ptm::render_markdown(&report);
    assert!(markdown.contains("T11.127.2 proof-tree metrics"));
    assert!(markdown.contains("tree_rising"));
    let second = ptm::build_report(&repo_root()).expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["proof-tree-metrics", "--root", "."])
        .current_dir(&repo_root())
        .output()
        .expect("run t11_127");
    assert!(out.status.success());
    let cli_report = json::parse_exact(&out.stdout).expect("cli json");
    validate_report(&cli_report);
    assert_eq!(json::encode(&report), json::encode(&cli_report));
}
