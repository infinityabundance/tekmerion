//! Revised priority order and continuous-foundations ledger (T11.121.9).
//!
//! The ledger is embedded, deterministic and validated against committed
//! evidence paths. Every direction names at least one tracked task, evidence
//! path, or explicit blocker. No protected proof path or answer text is read.

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::py_json::J;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.priority-order-ledger/1";
pub const TASK: &str = "T11.121.9";
pub const DEFAULT_JSON_REL: &str = "research/axis-a/priority-order-ledger.json";
pub const DEFAULT_MD_REL: &str = "research/axis-a/priority-order-ledger.md";
pub const MATHEMATICAL_VERDICT_FIRST: &str =
    "Get the mathematical verdict first and optimise memory afterwards; never confuse resource failure with mathematical failure.";
pub const RESOURCE_FAILURE_NOT_MATHEMATICAL_FAILURE: &str =
    "A resource-limited run that reaches no verdict is no_verdict_resource, not a mathematical refutation or failure of the target.";

struct Entry {
    order: u32,
    id: &'static str,
    direction: &'static str,
    status: &'static str,
    tasks: &'static [&'static str],
    evidence: &'static [&'static str],
    blocker: Option<&'static str>,
}

const DIRECTIONS: [Entry; 9] = [
    Entry {
        order: 1,
        id: "production-snapshots",
        direction: "Production snapshots",
        status: "prototype-blocked",
        tasks: &["T11.121.8", "T11.119.9", "T11.120.9"],
        evidence: &[
            "research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md",
            "src/tools/math_state_snapshot.rs",
            "research/receipts/xcii757-math-state-snapshots-with-trust-fence.md",
        ],
        blocker: Some(
            "Prototype restore/cold ratio is approximately 0.99 (no speedup yet) and there is no HOL kernel-state serialization; production integration remains open.",
        ),
    },
    Entry {
        order: 2,
        id: "certified-canonicalisation",
        direction: "Certified canonicalisation",
        status: "prototype",
        tasks: &["T11.118.11", "T11.118.12"],
        evidence: &[
            "research/receipts/t11_118_canonicalisation_wiring_and_worker_scaling.md",
            "src/tools/canonical_equivalence.rs",
            "tests/t11_118_11_canonical_equivalence.rs",
        ],
        blocker: Some(
            "Proof-preserving canonical equivalence recognition is a prototype and is not claimed as a general semantic equivalence proof; hash/content identity never implies semantic equality.",
        ),
    },
    Entry {
        order: 3,
        id: "bounded-live-state-construction",
        direction: "Bounded-live-state construction",
        status: "implemented-native-prototype",
        tasks: &["T11.121.4", "T11.122.3", "T11.123.4", "T11.123.10", "T11.123.11"],
        evidence: &[
            "research/receipts/t11_123_memory_foundations.md",
            "research/receipts/t11_123_memory_efficiency_part2.md",
            "src/tools/memory_efficiency/mod.rs",
            "tests/t11_123_memory_efficiency.rs",
            "research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md",
        ],
        blocker: Some(
            "Native Rust DAG/liveness/scheduler/space-certificate mechanisms are measured on matched native obligations; emitted HOL Light/OCaml script order is not integrated and no HOL memory improvement is claimed.",
        ),
    },
    Entry {
        order: 4,
        id: "repair-33-pending-rows",
        direction: "Repair the 33 pending rows",
        status: "open-with-ledger",
        tasks: &["T11.120.6", "T11.134"],
        evidence: &[
            "research/axis-a/self-containment-pending-repair.md",
            "research/axis-a/self-containment-pending-repair.json",
            "src/tools/pending_repair_ledger.rs",
            "research/receipts/xcii768-self-containment-pending-repair-ledger.md",
        ],
        blocker: Some(
            "33 pending-repair rows remain unbound (12 distinct unbound identifiers); repair requires sanctioned evidence repair, not a coverage-cell edit.",
        ),
    },
    Entry {
        order: 5,
        id: "certified-generalisation",
        direction: "Certified generalisation",
        status: "prototype",
        tasks: &["T11.113.4", "T11.118.13", "T11.121.4"],
        evidence: &[
            "research/receipts/xcii729-width-generic-instantiation.md",
            "research/receipts/xcii712-amontsqr-production-generalisation.md",
            "research/receipts/xcii544-exit-generalisation.md",
        ],
        blocker: Some(
            "Width-generic and production-generalisation evidence exists for selected routes, but no {total}-task certified generalisation is established; {unsupported} tasks remain unsupported.",
        ),
    },
    Entry {
        order: 6,
        id: "integrated-bound-synthesis",
        direction: "Integrated bound synthesis",
        status: "prototype",
        tasks: &["T11.123.10", "T11.126", "T11.121.4"],
        evidence: &[
            "src/tools/linear_bound_cert.rs",
            "research/receipts/xcii756-linear-bound-cert.md",
            "research/receipts/t11_123_memory_foundations.md",
        ],
        blocker: Some(
            "Bound certificates and modeled space certificates are native prototypes; they are not yet attached to emitted HOL Light proofs or the production emitter.",
        ),
    },
    Entry {
        order: 7,
        id: "dependency-directed-invalidation",
        direction: "Dependency-directed invalidation",
        status: "prototype",
        tasks: &["T11.126", "T11.118"],
        evidence: &[
            "src/tools/dependency_closure.rs",
            "research/receipts/xcii532-dependency-closure.md",
            "research/receipts/xcii255-madd-dependency-replay.md",
            "src/tools/incremental_dsfb_bench.rs",
            "research/receipts/xcii734-incremental-dsfb.md",
        ],
        blocker: Some(
            "Dependency closure and incremental DSFB prototype measurements exist; production-emitter dependency-directed invalidation remains open.",
        ),
    },
    Entry {
        order: 8,
        id: "dsfb-production-integration",
        direction: "DSFB production integration",
        status: "prototype",
        tasks: &["T11.121.9", "T11.126"],
        evidence: &[
            "src/tools/dev_dsfb_discovery_discovery.rs",
            "research/receipts/xcii744-dsfb-discovery.md",
            "research/receipts/xcii498-dsfb-discovery.md",
            "research/receipts/xcii289-madd-dsfb-ablation.md",
        ],
        blocker: Some(
            "Residual-directed discovery has evidence on development fixtures; autonomous close and causal advantage are not established and it is not production-integrated across 898 obligations.",
        ),
    },
    Entry {
        order: 9,
        id: "capability-portfolio-execution",
        direction: "Capability-portfolio execution",
        status: "prototype",
        tasks: &["T11.126", "T11.130"],
        evidence: &[
            "research/axis-a/capability-portfolio.json",
            "src/tools/coverage_frontier.rs",
            "research/receipts/xcii760-coverage-frontier-levels-2-4.md",
            "research/receipts/xcii499-capability-hypergraph.md",
        ],
        blocker: Some(
            "The capability hypergraph/portfolio is computed over committed coverage; execution of a portfolio still requires per-obligation construction and independent admission.",
        ),
    },
];

const CONTINUOUS: [Entry; 2] = [
    Entry {
        order: 0,
        id: "g3-executable-refinement",
        direction: "G3 executable refinement (continuous)",
        status: "continuous-open-refinement",
        tasks: &["T11.121.9"],
        evidence: &[
            "research/receipts/xcii627-rust-refinement.md",
            "tests/xcii627_refinement.rs",
            "research/receipts/xcii696-rust-refinement-progress.md",
            "research/receipts/xcii673-release-0.5.5-prep.md",
        ],
        blocker: Some(
            "Executable-refinement evidence and refinement tests exist, but a formal Rust-checker refinement proof remains conditional/open; no formal verification of the Rust checker is claimed.",
        ),
    },
    Entry {
        order: 0,
        id: "independent-adjudication",
        direction: "Independent adjudication (continuous)",
        status: "continuous-gate",
        tasks: &["T11.121.9"],
        evidence: &[
            "src/tools/evidence_adjudication.rs",
            "research/decisions/0016-self-containment-admission-condition.md",
            "research/axis-a/self-containment-admission-status.json",
            "research/receipts/xcii93-adjudication.md",
            "research/receipts/xcii762-engine-result-prediction-and-calibration.md",
        ],
        blocker: Some(
            "Independent adjudication remains a non-negotiable gate for every verdict; efficiency or resource outcomes cannot replace it.",
        ),
    },
];

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn entry_json(entry: &Entry, total_rows: i64, unsupported_rows: i64) -> J {
    let blocker = entry
        .blocker
        .map(|text| {
            text.replace("{total}", &total_rows.to_string())
                .replace("{unsupported}", &unsupported_rows.to_string())
        })
        .map(|text| J::str(text))
        .unwrap_or(J::Null);
    J::obj(vec![
        ("order", J::int(entry.order as i64)),
        ("id", J::str(entry.id)),
        ("direction", J::str(entry.direction)),
        ("status", J::str(entry.status)),
        (
            "tasks",
            J::Arr(entry.tasks.iter().map(|t| J::str(*t)).collect()),
        ),
        (
            "evidence",
            J::Arr(entry.evidence.iter().map(|p| J::str(*p)).collect()),
        ),
        ("blocker", blocker),
    ])
}

/// Derive the unsupported-task count from the committed coverage ledger so the
/// ledger wording cannot silently drift from the authoritative ledger.
fn coverage_counts(root: &Path) -> Result<(i64, i64), String> {
    let rel = "research/axis-a/coverage.csv";
    let path = root.join(rel);
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("coverage ledger unavailable ({}): {e}", path.display()))?;
    let rows = crate::tools::csv::parse_dicts(&text)
        .map_err(|e| format!("coverage ledger malformed: {e}"))?;
    let total = rows.len() as i64;
    let accepted = rows
        .iter()
        .filter(|row| row.get("status").map(|s| s.as_str()) == Some("official_accepted"))
        .count() as i64;
    Ok((total, total - accepted))
}

pub fn validate_evidence(root: &Path, entries: &[Entry]) -> Result<(), String> {
    for entry in entries {
        if entry.tasks.is_empty() && entry.evidence.is_empty() && entry.blocker.is_none() {
            return Err(format!(
                "entry {} has no tracked task, evidence or named blocker",
                entry.id
            ));
        }
        for rel in entry.evidence {
            let path = root.join(rel);
            if !path.is_file() {
                return Err(format!(
                    "entry {} references missing evidence path {}",
                    entry.id, rel
                ));
            }
        }
    }
    Ok(())
}

pub fn build_report(root: &Path) -> Result<J, String> {
    validate_evidence(root, &DIRECTIONS)?;
    validate_evidence(root, &CONTINUOUS)?;
    let (total_rows, unsupported_rows) = coverage_counts(root)?;
    let mut body = J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        (
            "principle",
            J::obj(vec![
                ("mathematical_verdict_first", J::str(MATHEMATICAL_VERDICT_FIRST)),
                (
                    "resource_failure_is_not_mathematical_failure",
                    J::str(RESOURCE_FAILURE_NOT_MATHEMATICAL_FAILURE),
                ),
            ]),
        ),
        (
            "priority_order",
            J::Arr(
                DIRECTIONS
                    .iter()
                    .map(|e| entry_json(e, total_rows, unsupported_rows))
                    .collect(),
            ),
        ),
        (
            "continuous_foundations",
            J::Arr(
                CONTINUOUS
                    .iter()
                    .map(|e| entry_json(e, total_rows, unsupported_rows))
                    .collect(),
            ),
        ),
        (
            "scope",
            J::str(
                "Explicit mapping of the reviewed 9 directions plus continuous G3 executable refinement and independent adjudication to existing tasks, committed evidence/receipts, or named blockers. No coverage, reserve, admission or verdict is changed by this ledger.",
            ),
        ),
    ]);
    let digest = sha256::hex(body.dumps_canonical(true).as_bytes());
    if let J::Obj(members) = &mut body {
        members.push(("ledger_digest_sha256".to_string(), J::str(digest)));
    }
    Ok(body)
}

pub fn render_markdown(report: &J) -> String {
    let mut out = String::new();
    out.push_str("# T11.121.9 revised priority order and continuous foundations\n\n");
    out.push_str("- **Task:** `T11.121.9`\n");
    out.push_str("- **Schema:** `");
    out.push_str(report.get("schema").and_then(J::as_str).unwrap_or(""));
    out.push_str("`\n");
    out.push_str(&format!(
        "- **Mathematical verdict first:** {}\n",
        MATHEMATICAL_VERDICT_FIRST
    ));
    out.push_str(&format!(
        "- **Resource failure is not mathematical failure:** {}\n\n",
        RESOURCE_FAILURE_NOT_MATHEMATICAL_FAILURE
    ));
    for (title, key) in [
        ("Priority order", "priority_order"),
        ("Continuous foundations", "continuous_foundations"),
    ] {
        out.push_str(&format!("## {title}\n\n"));
        if let Some(rows) = report.get(key).and_then(J::as_arr) {
            for row in rows {
                let cell = |name: &str| -> String {
                    match row.get(name) {
                        Some(J::Arr(items)) => items
                            .iter()
                            .map(|v| v.py_str())
                            .collect::<Vec<_>>()
                            .join("`, `"),
                        Some(value) => value.py_str(),
                        None => String::new(),
                    }
                };
                let order = row.get("order").and_then(J::as_i64).unwrap_or(0);
                let prefix = if order > 0 {
                    format!("{order}. ")
                } else {
                    "- ".to_string()
                };
                out.push_str(&format!(
                    "{prefix}**{}** (`{}`) — status: `{}`\n",
                    cell("direction"),
                    cell("id"),
                    cell("status")
                ));
                out.push_str(&format!("   - tasks: `{}`\n", cell("tasks")));
                out.push_str(&format!("   - evidence: `{}`\n", cell("evidence")));
                let blocker = cell("blocker");
                if !blocker.is_empty() && blocker != "null" {
                    out.push_str(&format!("   - blocker: {blocker}\n"));
                }
            }
        }
        out.push('\n');
    }
    if let Some(digest) = report.get("ledger_digest_sha256").and_then(J::as_str) {
        out.push_str(&format!("- **Ledger digest (SHA-256):** `{digest}`\n"));
    }
    out
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = root_dir();
    let mut out_json = root.join(DEFAULT_JSON_REL);
    let mut out_md = root.join(DEFAULT_MD_REL);
    let mut write = false;
    let mut check = false;
    let mut as_json = false;
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--root" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("priority_order_ledger: --root needs a value");
                    return 2;
                };
                root = PathBuf::from(value);
                out_json = root.join(DEFAULT_JSON_REL);
                out_md = root.join(DEFAULT_MD_REL);
                index += 2;
            }
            "--json-out" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("priority_order_ledger: --json-out needs a value");
                    return 2;
                };
                out_json = PathBuf::from(value);
                index += 2;
            }
            "--md-out" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("priority_order_ledger: --md-out needs a value");
                    return 2;
                };
                out_md = PathBuf::from(value);
                index += 2;
            }
            "--write" => {
                write = true;
                index += 1;
            }
            "--check" => {
                check = true;
                index += 1;
            }
            "--json" => {
                as_json = true;
                index += 1;
            }
            "-h" | "--help" => {
                println!("usage: priority_order_ledger [--root DIR] [--json-out PATH] [--md-out PATH] [--write|--check|--json]");
                return 0;
            }
            other => {
                eprintln!("priority_order_ledger: unknown argument {other}");
                return 2;
            }
        }
    }
    if write && check {
        eprintln!("priority_order_ledger: --write and --check are mutually exclusive");
        return 2;
    }
    let report = match build_report(&root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("priority_order_ledger: error: {error}");
            return 1;
        }
    };
    let json_text = format!("{}\n", report.dumps_pretty(2, true, true));
    let md_text = render_markdown(&report);
    if as_json {
        print!("{json_text}");
        return 0;
    }
    if write {
        if let Err(error) = write_file(&out_json, &json_text) {
            eprintln!("priority_order_ledger: {error}");
            return 1;
        }
        if let Err(error) = write_file(&out_md, &md_text) {
            eprintln!("priority_order_ledger: {error}");
            return 1;
        }
        println!(
            "priority_order_ledger: wrote {} and {}",
            out_json.display(),
            out_md.display()
        );
        return 0;
    }
    if check {
        let json_actual = fs::read(&out_json).ok();
        let md_actual = fs::read(&out_md).ok();
        let json_ok = json_actual.as_deref() == Some(json_text.as_bytes());
        let md_ok = md_actual.as_deref() == Some(md_text.as_bytes());
        if !json_ok || !md_ok {
            println!("priority_order_ledger: check=FAILED json_match={json_ok} md_match={md_ok}");
            return 1;
        }
        println!(
            "priority_order_ledger: OK json={} md={} directions=9 continuous=2",
            out_json.display(),
            out_md.display()
        );
        return 0;
    }
    println!(
        "priority_order_ledger: directions=9 continuous=2 digest={}",
        report
            .get("ledger_digest_sha256")
            .and_then(J::as_str)
            .unwrap_or("?")
    );
    0
}
