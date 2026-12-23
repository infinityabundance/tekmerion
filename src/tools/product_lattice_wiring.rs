//! Native product-lattice wiring report (T11.118.9).
//!
//! Runs the product-lattice recogniser over the committed fixtures, lowers
//! every recognised lattice through the typed adapter into the shared
//! [`crate::tools::arith_derive::mont_calculus`] construction core, and emits a
//! deterministic report.  Refusals are preserved verbatim and count as unwired
//! rather than being approximated.  No routine, modulus or register literal is
//! special-cased.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_derive::{
    parse_product_lattice_recognition, product_lattice_recognition_json, LatticeKind, MontOperation,
};
use crate::tools::construction_context::{CacheCapability, ConstructionContext};
use crate::tools::product_lattice as recogniser;
use crate::tools::py_json::{self, J};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.product-lattice-wiring/v1";
pub const TASK: &str = "T11.118.9";
pub const RULE: &str = "No new standalone prototype until it is wired into a production/shared construction path and demonstrably useful.";
pub const DEFAULT_FIXTURE_ROOT: &str = "research/dev-corpus/product-lattice";

fn collect_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_sources(&path, out);
        } else if path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("S"))
                .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

/// Build the deterministic wiring report for the fixture root.
pub fn build_report(root: &Path, fixture_root: &Path) -> Result<J, String> {
    let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let fixture_abs = if fixture_root.is_absolute() {
        fixture_root.to_path_buf()
    } else {
        root.join(fixture_root)
    };
    let mut paths: Vec<PathBuf> = Vec::new();
    collect_sources(&fixture_abs, &mut paths);
    let mut rows: Vec<J> = Vec::new();
    let mut operation_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut recognized = 0i64;
    let mut refused = 0i64;
    let mut wired = 0i64;
    let mut context_nodes_total = 0i64;
    let mut context_edges_total = 0i64;
    let mut context_semantics_total = 0i64;
    let mut context_workspace_total = 0i64;
    let mut context_residual_discharged_total = 0i64;
    let mut context_json_bytes_total = 0i64;
    for path in &paths {
        let rel = rel_path(&root, path);
        let report = recogniser::recognize_file(path);
        let parsed = parse_product_lattice_recognition(&report);
        let mut row = match &parsed {
            Ok(_) => J::obj([
                ("path", J::str(rel.clone())),
                ("status", J::str("recognized")),
            ]),
            Err(_) => J::obj([("path", J::str(rel.clone())), ("status", J::str("refused"))]),
        };
        match &parsed {
            Ok(recognition) => {
                recognized += 1;
                let mut members: Vec<(String, J)> = vec![
                    ("path".to_string(), J::str(rel.clone())),
                    ("status".to_string(), J::str("recognized")),
                    (
                        "recognition".to_string(),
                        product_lattice_recognition_json(&parsed),
                    ),
                ];
                let mut context = ConstructionContext::development_with(&[
                    CacheCapability::ProductLatticeRecognition,
                ]);
                let operation = recognition.mont_operation();
                let contract = operation.preset_contract();
                let built =
                    recognition.build_construction_in_context(&mut context, operation, contract);
                let context_summary = context.summary();
                let context_json_bytes = context.to_canonical_json().len() as i64;
                context_nodes_total += context_summary.dependency_nodes as i64;
                context_edges_total += context_summary.dependency_edges as i64;
                context_semantics_total += context_summary.semantics_entries as i64;
                context_workspace_total += context_summary.workspace_entries as i64;
                context_residual_discharged_total += context_summary.residual_discharged as i64;
                context_json_bytes_total += context_json_bytes;
                match built {
                    Ok(construction) => {
                        wired += 1;
                        let operation = construction.operation;
                        *operation_counts
                            .entry(operation.token().to_string())
                            .or_insert(0) += 1;
                        let local_ir = construction
                            .local_ir()
                            .map(|relation| relation.map(|r| J::str(r.render())).unwrap_or(J::Null))
                            .map_err(|error| error.to_string());
                        let quotient_ir = construction
                            .quotient_ir()
                            .map(|relation| J::str(relation.render()))
                            .map_err(|error| error.to_string());
                        let correction_cases = construction
                            .correction_cases()
                            .map(|cases| cases.map(|_| J::int(2)).unwrap_or(J::Null))
                            .map_err(|error| error.to_string());
                        members.push((
                            "wiring".to_string(),
                            J::obj([
                                ("status", J::str("wired")),
                                ("operation", J::str(operation.token())),
                                (
                                    "arithmetic_kind",
                                    J::str(construction.arithmetic.kind().token()),
                                ),
                                (
                                    "contract_guard",
                                    J::str(construction.contract.guard.token()),
                                ),
                                (
                                    "contract_equality",
                                    J::str(construction.contract.equality.token()),
                                ),
                                (
                                    "contract_correction",
                                    J::str(construction.contract.correction.token()),
                                ),
                                (
                                    "obligations",
                                    J::Arr(
                                        construction
                                            .obligations
                                            .iter()
                                            .map(|o| J::str(o.token()))
                                            .collect(),
                                    ),
                                ),
                                (
                                    "local_relation_present",
                                    J::Bool(construction.local_relation.is_some()),
                                ),
                                (
                                    "local_ir",
                                    match local_ir {
                                        Ok(value) => value,
                                        Err(error) => J::obj([("refused", J::str(error))]),
                                    },
                                ),
                                (
                                    "quotient_ir",
                                    match quotient_ir {
                                        Ok(value) => value,
                                        Err(error) => J::obj([("refused", J::str(error))]),
                                    },
                                ),
                                (
                                    "correction_branches",
                                    match correction_cases {
                                        Ok(value) => value,
                                        Err(error) => J::obj([("refused", J::str(error))]),
                                    },
                                ),
                                (
                                    "context",
                                    J::obj([
                                        ("digest", J::str(context_summary.digest.clone())),
                                        ("mode", J::str(context_summary.mode.token())),
                                        (
                                            "dependency_nodes",
                                            J::int(context_summary.dependency_nodes as i64),
                                        ),
                                        (
                                            "dependency_edges",
                                            J::int(context_summary.dependency_edges as i64),
                                        ),
                                        (
                                            "semantics_entries",
                                            J::int(context_summary.semantics_entries as i64),
                                        ),
                                        (
                                            "workspace_entries",
                                            J::int(context_summary.workspace_entries as i64),
                                        ),
                                        (
                                            "residual_discharged",
                                            J::int(context_summary.residual_discharged as i64),
                                        ),
                                        (
                                            "capabilities",
                                            J::Arr(
                                                context_summary
                                                    .capabilities
                                                    .iter()
                                                    .map(|cap| J::str(*cap))
                                                    .collect(),
                                            ),
                                        ),
                                        ("canonical_json_bytes", J::int(context_json_bytes)),
                                    ]),
                                ),
                            ]),
                        ));
                    }
                    Err(error) => {
                        members.push((
                            "wiring".to_string(),
                            J::obj([
                                ("status", J::str("refused")),
                                ("refusal", error.as_json()),
                                (
                                    "context",
                                    J::obj([
                                        ("digest", J::str(context_summary.digest.clone())),
                                        ("mode", J::str(context_summary.mode.token())),
                                        (
                                            "dependency_nodes",
                                            J::int(context_summary.dependency_nodes as i64),
                                        ),
                                        (
                                            "dependency_edges",
                                            J::int(context_summary.dependency_edges as i64),
                                        ),
                                        (
                                            "semantics_entries",
                                            J::int(context_summary.semantics_entries as i64),
                                        ),
                                        (
                                            "workspace_entries",
                                            J::int(context_summary.workspace_entries as i64),
                                        ),
                                        (
                                            "residual_discharged",
                                            J::int(context_summary.residual_discharged as i64),
                                        ),
                                        (
                                            "capabilities",
                                            J::Arr(
                                                context_summary
                                                    .capabilities
                                                    .iter()
                                                    .map(|cap| J::str(*cap))
                                                    .collect(),
                                            ),
                                        ),
                                        ("canonical_json_bytes", J::int(context_json_bytes)),
                                    ]),
                                ),
                            ]),
                        ));
                    }
                }
                row = J::obj(members);
            }
            Err(error) => {
                refused += 1;
                // Preserve the recogniser refusal exactly, not a re-labelled code.
                let mut members: Vec<(String, J)> = vec![
                    ("path".to_string(), J::str(rel.clone())),
                    ("status".to_string(), J::str("refused")),
                    ("adapter_refusal".to_string(), error.as_json()),
                ];
                if let Some(recognizer_refusal) = report.get("refusal") {
                    members.push(("recognizer_refusal".to_string(), recognizer_refusal.clone()));
                }
                if let Some(recognizer_arch) = report.get("arch") {
                    members.push(("arch".to_string(), recognizer_arch.clone()));
                }
                row = J::obj(members);
            }
        }
        rows.push(row);
    }
    let fixture_manifest: Vec<J> = paths
        .iter()
        .map(|path| {
            let data = fs::read(path).unwrap_or_default();
            J::obj([
                ("path", J::str(rel_path(&root, path))),
                ("bytes", J::int(data.len() as i64)),
                ("sha256", J::str(sha256::hex(&data))),
            ])
        })
        .collect();
    Ok(J::obj([
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        ("rule", J::str(RULE)),
        ("fixture_root", J::str(rel_path(&root, &fixture_abs))),
        (
            "counts",
            J::obj([
                ("fixtures", J::int(rows.len() as i64)),
                ("recognized", J::int(recognized)),
                ("refused", J::int(refused)),
                ("wired", J::int(wired)),
                (
                    "operations",
                    J::Obj(
                        operation_counts
                            .into_iter()
                            .map(|(k, v)| (k, J::int(v)))
                            .collect(),
                    ),
                ),
            ]),
        ),
        ("rows", J::Arr(rows)),
        ("fixtures", J::Arr(fixture_manifest)),
        (
            "context_totals",
            J::obj([
                ("dependency_nodes", J::int(context_nodes_total)),
                ("dependency_edges", J::int(context_edges_total)),
                ("semantics_entries", J::int(context_semantics_total)),
                ("workspace_entries", J::int(context_workspace_total)),
                (
                    "residual_discharged",
                    J::int(context_residual_discharged_total),
                ),
                ("canonical_json_bytes", J::int(context_json_bytes_total)),
            ]),
        ),
    ]))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut fixture_root = PathBuf::from(DEFAULT_FIXTURE_ROOT);
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                let Some(v) = argv.get(i) else {
                    eprintln!("product_lattice_wiring: --root needs a value");
                    return 2;
                };
                root = PathBuf::from(v);
            }
            "--fixture-root" => {
                i += 1;
                let Some(v) = argv.get(i) else {
                    eprintln!("product_lattice_wiring: --fixture-root needs a value");
                    return 2;
                };
                fixture_root = PathBuf::from(v);
            }
            "-h" | "--help" => {
                println!("usage: product_lattice_wiring [--root DIR] [--fixture-root DIR]");
                return 0;
            }
            other => {
                eprintln!("product_lattice_wiring: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    match build_report(&root, &fixture_root) {
        Ok(report) => {
            println!("{}", report.dumps_pretty(2, true, true));
            0
        }
        Err(error) => {
            eprintln!("product_lattice_wiring: {error}");
            1
        }
    }
}

#[allow(dead_code)]
fn _keep_types() {
    let _ = LatticeKind::Rectangular;
    let _ = MontOperation::MontMul;
    let _ = py_json::guard_path_reason;
}
