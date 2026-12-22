//! `certificate_ir` native validator and measurement CLI (T11.125.3/.5).
//! **Not on the verdict path.**

use std::fs;
use std::process::ExitCode;

use tekmerion::tools::certificate_ir as ir;
use tekmerion::tools::json::{self, Json};

fn measure_json() -> Result<Json, String> {
    let doc = ir::build_demo_document().map_err(|error| error.to_string())?;
    let summary = ir::validate_document(&doc).map_err(|error| error.to_string())?;
    let sharing = ir::measure_sharing(&doc, &doc.roots).map_err(|error| error.to_string())?;
    let fanout = ir::build_sharing_fixture(8).map_err(|error| error.to_string())?;
    let fanout_sharing =
        ir::measure_sharing(&fanout, &fanout.roots).map_err(|error| error.to_string())?;
    let replay = ir::streaming_replay(&doc, &doc.roots, None).map_err(|error| error.to_string())?;
    let bounded = ir::streaming_replay(&doc, &doc.roots, Some(replay.peak_live_bytes))
        .map_err(|error| error.to_string())?;
    let plan = ir::memory_aware_plan(&doc, &doc.roots).map_err(|error| error.to_string())?;
    let dependency_closure =
        ir::dependency_closure(&doc, &doc.roots).map_err(|error| error.to_string())?;
    let dependent_closure = ir::dependent_closure(&doc, &["o_f_eq_xy".to_string()])
        .map_err(|error| error.to_string())?;
    Ok(Json::object([
        (
            "schema",
            Json::Str("tekmerion.t11-125-3-certificate-ir-measurement/1".to_string()),
        ),
        (
            "ir_schema",
            Json::Str(ir::SCHEMA.to_string()),
        ),
        (
            "scope",
            Json::Str(
                "concrete exact algebraic validator and structural/liveness accounting; not a HOL Light reflective checker, not a kernel proof, and not a verdict path"
                    .to_string(),
            ),
        ),
        (
            "validation",
            Json::object([
                ("ok", Json::Bool(true)),
                ("objects", Json::UInt(summary.object_count as u64)),
                ("nodes", Json::UInt(summary.node_count as u64)),
                ("roots", Json::UInt(summary.root_count as u64)),
                ("checked_nodes", Json::UInt(summary.checked_nodes as u64)),
                (
                    "order",
                    Json::Arr(summary.node_order.iter().map(|id| Json::Str(id.clone())).collect()),
                ),
                ("canonical_bytes", Json::UInt(doc.canonical_json().len() as u64)),
                ("canonical_sha256", Json::Str(doc.canonical_digest())),
            ]),
        ),
        (
            "sharing",
            Json::object([
                ("unique_objects", Json::UInt(sharing.unique_objects as u64)),
                ("unique_nodes", Json::UInt(sharing.unique_nodes as u64)),
                ("reachable_objects", Json::UInt(sharing.reachable_objects as u64)),
                ("reachable_nodes", Json::UInt(sharing.reachable_nodes as u64)),
                ("dependency_edges", Json::UInt(sharing.dependency_edges as u64)),
                ("compact_bytes", Json::UInt(sharing.compact_bytes as u64)),
                ("expanded_bytes", Json::UInt(sharing.expanded_bytes as u64)),
                (
                    "expanded_node_occurrences",
                    Json::UInt(sharing.expanded_node_occurrences as u64),
                ),
                (
                    "expanded_object_occurrences",
                    Json::UInt(sharing.expanded_object_occurrences as u64),
                ),
                ("sharing_ratio_ppm", Json::UInt(sharing.sharing_ratio_ppm)),
            ]),
        ),
        (
            "sharing_fanout",
            Json::object([
                ("copies", Json::UInt(8)),
                ("unique_objects", Json::UInt(fanout_sharing.unique_objects as u64)),
                ("unique_nodes", Json::UInt(fanout_sharing.unique_nodes as u64)),
                ("compact_bytes", Json::UInt(fanout_sharing.compact_bytes as u64)),
                ("expanded_bytes", Json::UInt(fanout_sharing.expanded_bytes as u64)),
                (
                    "expanded_node_occurrences",
                    Json::UInt(fanout_sharing.expanded_node_occurrences as u64),
                ),
                (
                    "expanded_object_occurrences",
                    Json::UInt(fanout_sharing.expanded_object_occurrences as u64),
                ),
                (
                    "sharing_ratio_ppm",
                    Json::UInt(fanout_sharing.sharing_ratio_ppm),
                ),
            ]),
        ),
        (
            "streaming_replay",
            Json::object([
                ("order", Json::Arr(replay.order.iter().map(|id| Json::Str(id.clone())).collect())),
                ("reachable_nodes", Json::UInt(replay.reachable_nodes as u64)),
                ("reachable_objects", Json::UInt(replay.reachable_objects as u64)),
                ("retained_bytes", Json::UInt(replay.retained_bytes as u64)),
                ("retained_nodes", Json::UInt(replay.retained_nodes as u64)),
                ("retained_objects", Json::UInt(replay.retained_objects as u64)),
                ("peak_live_bytes", Json::UInt(replay.peak_live_bytes as u64)),
                ("peak_live_nodes", Json::UInt(replay.peak_live_nodes as u64)),
                ("peak_live_objects", Json::UInt(replay.peak_live_objects as u64)),
                (
                    "total_allocated_bytes",
                    Json::UInt(replay.total_allocated_bytes as u64),
                ),
                ("reclamation_events", Json::UInt(replay.reclamation_events as u64)),
                (
                    "final_retained_bytes",
                    Json::UInt(replay.final_retained_bytes as u64),
                ),
                ("peak_reduction_ppm", Json::UInt(replay.peak_reduction_ppm)),
                ("bounded_at_exact_peak_ok", Json::Bool(true)),
                (
                    "bounded_peak_live_bytes",
                    Json::UInt(bounded.peak_live_bytes as u64),
                ),
            ]),
        ),
        (
            "memory_plan",
            Json::object([
                ("graph_vertices", Json::UInt(plan.graph_vertices as u64)),
                ("schedule_method", Json::Str(plan.schedule.method.clone())),
                (
                    "peak_live_bytes",
                    Json::UInt(plan.schedule.peak_live_bytes),
                ),
                (
                    "declaration_peak_bytes",
                    Json::UInt(plan.schedule.declaration_peak_bytes),
                ),
                ("reduction_ppm", Json::UInt(plan.schedule.reduction_ppm)),
                (
                    "liveness_peak_live_bytes",
                    Json::UInt(plan.liveness.peak_live_bytes),
                ),
            ]),
        ),
        (
            "hooks",
            Json::object([
                (
                    "dependency_closure_count",
                    Json::UInt(dependency_closure.len() as u64),
                ),
                (
                    "dependent_closure_count",
                    Json::UInt(dependent_closure.len() as u64),
                ),
                ("dependent_closure", Json::Arr(dependent_closure.into_iter().map(Json::Str).collect())),
            ]),
        ),
        (
            "reflective_checker",
            Json::Str(
                "open exact blocker: a HOL Light compact-checker specification and soundness proof remains to be formalised; no authoritative verdict path is changed"
                    .to_string(),
            ),
        ),
    ]))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--json" {
        if args.len() > 1 {
            eprintln!("certificate_ir: unexpected arguments");
            return ExitCode::from(2);
        }
        return match measure_json() {
            Ok(doc) => {
                println!("{}", json::encode(&doc));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("certificate_ir: REFUSED {error}");
                ExitCode::from(1)
            }
        };
    }
    match args[0].as_str() {
        "--validate" => {
            let Some(path) = args.get(1) else {
                eprintln!("certificate_ir: --validate needs a path");
                return ExitCode::from(2);
            };
            let bytes = match fs::read(path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    eprintln!("certificate_ir: cannot read {path}: {error}");
                    return ExitCode::from(1);
                }
            };
            let value = match json::parse(&bytes) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("certificate_ir: REFUSED invalid-json {error}");
                    return ExitCode::from(1);
                }
            };
            let doc = match ir::IrDocument::from_json(&value) {
                Ok(doc) => doc,
                Err(error) => {
                    eprintln!("certificate_ir: REFUSED {}: {}", error.code, error.message);
                    return ExitCode::from(1);
                }
            };
            match ir::validate_document(&doc) {
                Ok(summary) => {
                    println!(
                        "certificate_ir: OK nodes={} objects={} roots={} digest={}",
                        summary.node_count,
                        summary.object_count,
                        summary.root_count,
                        doc.canonical_digest()
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("certificate_ir: REFUSED {}: {}", error.code, error.message);
                    ExitCode::from(1)
                }
            }
        }
        "--help" | "-h" => {
            println!(
                "usage: certificate_ir [--json] | [--validate <path>]\n\
                 --json            emit deterministic measurement JSON (default)\n\
                 --validate <path> parse and validate a certificate IR JSON document\n\
                 Not on the verdict path; not a HOL Light reflective checker."
            );
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("certificate_ir: unknown argument {other}");
            ExitCode::from(2)
        }
    }
}
