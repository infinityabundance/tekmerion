//! `memory_ledger` — deterministic mathematical memory ledger, phase accounting
//! and regression gates.
//!
//! Native Rust port of `tools/memory_ledger.py` (T11.131.3). Consumes aggregate
//! measurement JSON only; no answer text, no protected proof paths, no network.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_util::{
    abs_norm, default_root, py_float_repr, py_round, read_json_str_py_loose, sha256_bytes, PValue,
};

pub const SCHEMA: &str = "tekmerion.mathematical-memory-ledger/v1";
pub const GATE_SCHEMA: &str = "tekmerion.memory-regression-gate/v1";
pub const TAXONOMY_SCHEMA: &str = "tekmerion.measurement-taxonomy/v1";
pub const TASK: &str = "T11.123.2";
pub const GENERATED_BY: &str = "tools/memory_ledger.py";
pub const DEFAULT_LIFECYCLE_RECEIPT: &str = "research/axis-a/lifecycle-perf-receipt.json";
pub const RUNTIME_STAGE_ATTRIBUTION_SCHEMA: &str = "tekmerion.rss-stage-summary/v1";
pub const RUNTIME_STAGE_METRIC: &str = "runtime_stage_cgroup_peak_bytes";
pub const RUNTIME_STAGE_SOURCE_FIELD: &str =
    "parsed.rss_stage_attribution.runtime_stage_max_current_bytes";
pub const GATE_SCOPE_DECISION: &str = "research/decisions/0029-runtime-stage-cgroup-gate.md";

const PINNED_WORKLOAD: &str = "dev_real_p384";
const PINNED_TASK: &str = "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT";
const PINNED_PATH: &str = "research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json";
const PINNED_SHA256: &str = "bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a";
const PINNED_SOURCE: &str =
    "pre-programme matched baseline (old code, same probe and marker patch; T11.124.3)";

pub const PHASE_ORDER: [&str; 7] = [
    "setup_rewrite",
    "symbolic_simulation",
    "post_simulation_finalisation",
    "bridge_arithmetic_normalisation",
    "bridge_final_justification",
    "answer_end",
    "other_phase",
];

const MARKER_FIELDS: &[&str] = &[
    "seq",
    "label",
    "phase",
    "wall_s",
    "cpu_s",
    "gc_live_words",
    "gc_live_bytes",
    "gc_live_blocks",
    "gc_full",
    "gc_full_live_words",
    "gc_full_live_bytes",
    "gc_full_live_blocks",
    "gc_full_ms",
    "gc_full_calls",
    "gc_heap_words",
    "gc_heap_bytes",
    "gc_top_heap_words",
    "gc_free_words",
    "gc_compactions",
    "gc_minor_collections",
    "gc_major_collections",
    "gc_forced_major",
    "gc_alloc_bytes",
    "rss_kb",
    "vmhwm_kb",
    "vmsize_kb",
    "vmpeak_kb",
    "pss_kb",
    "pss_anon_kb",
    "pss_file_kb",
    "cg_current_bytes",
    "cg_peak_bytes",
    "cg_max_bytes",
    "cg_events_max",
    "cg_events_oom",
    "cg_events_oom_kill",
    "unique_nodes",
    "total_nodes",
    "unique_node_bytes",
    "tree_node_bytes",
    "sharing_ratio",
    "byte_sharing_ratio",
    "sharing_savings",
    "byte_sharing_savings",
    "max_term_depth",
    "truncated",
    "amp",
    "goal_total_nodes",
    "goal_unique_nodes",
    "goal_unique_bytes",
    "goal_tree_bytes",
    "goal_sharing_ratio",
    "goal_depth",
    "goal_hash",
    "asl_count",
    "hyp_count",
    "thm_count",
    "goals_count",
    "asl_total_tree_nodes",
    "asl_total_tree_bytes",
    "asl_max_tree_nodes",
    "asl_max_tree_bytes",
    "asl_max_unique_nodes",
    "asl_max_unique_bytes",
    "asl_max_depth",
    "asl_max_hash",
    "largest_asl_term_tree_nodes",
    "largest_asl_term_tree_bytes",
    "largest_asl_term_unique_nodes",
    "largest_asl_term_unique_bytes",
    "largest_asl_term_depth",
    "thm_max_tree_bytes",
    "thm_max_unique_bytes",
    "thm_max_concl_tree_bytes",
    "thm_max_concl_unique_bytes",
    "hyps_total_tree_nodes",
    "hyps_total_tree_bytes",
    "hyps_max_tree_nodes",
    "hyps_max_tree_bytes",
    "unaccounted_live_bytes",
    "term_live_ratio",
    "mp_samples",
    "mp_words",
    "mp_minor",
    "mp_major",
    "mp_promote",
    "mp_normal",
    "mp_other",
];

const OBJECT_FIELDS: [&str; 11] = [
    "seq",
    "label",
    "role",
    "idx",
    "hash",
    "tree_nodes",
    "tree_bytes",
    "unique_nodes",
    "unique_bytes",
    "depth",
    "dep_edges",
];

const TAXONOMY_PRINCIPLES: [&str; 6] = [
    "Mathematical complexity (term/DAG node counts, sharing ratios) is measured from the term walk at probe markers and is never inferred from RSS, PSS, cgroup or heap bytes.",
    "GC reclaim (live_words dropping after a major/full GC) is a heap-liveness observation and is not OS memory return; reserved OCaml heap, process RSS/PSS and cgroup memory peak are tracked separately.",
    "All performance claims require matched workload (task, arch, op, limb width, instruction count), matched instrumentation (probe source, marker patch profile, options) and matched compile-memory policy (effective OCAMLPARAM register-allocator/flags).",
    "Unavailable fields are represented as value=null with status=unavailable and a reason; they are never fabricated, zero-filled or silently substituted from another metric.",
    "OS/cgroup high-water marks include compile-stage and wrapper processes as well as the measured runtime; phase attribution requires the compile/runtime logs and is not inferred from a single total.",
    "Runtime-stage cgroup memory is a separate sampled metric (maximum memory.current after the capture build/link boundary), is never inferred from the whole-run cgroup peak, and is compared only through the explicit supplemental runtime-stage gate scope; missing or stale stage attribution fails closed as not_comparable.",
];

pub const TAXONOMY_FIELD_ORDER: [&str; 10] = [
    "peak_rss_kb",
    "peak_pss_kb",
    "cgroup_memory_peak_bytes",
    "runtime_stage_cgroup_peak_bytes",
    "live_ocaml_heap_bytes",
    "reserved_ocaml_heap_bytes",
    "cumulative_allocations_bytes",
    "post_failure_live_heap_bytes",
    "post_failure_rss_kb",
    "mathematical_node_count",
];

struct TaxSpec {
    name: &'static str,
    unit: &'static str,
    definition: &'static str,
    semantics: &'static str,
    source_kind: &'static str,
    source_detail: &'static str,
    comparable_across_runs: bool,
    comparability_requirements: &'static str,
    cautions: &'static [&'static str],
}

fn tax_specs() -> Vec<TaxSpec> {
    vec![
        TaxSpec {
            name: "peak_rss_kb",
            unit: "kB",
            definition: "Maximum process resident set size (VmRSS) observed at TEK_MEM probe markers.",
            semantics: "Marker aggregate of /proc/self/status VmRSS at probe instants for the measured process only. It is not a continuous sampler, does not include child/compiler processes, and can miss a transient peak between markers.",
            source_kind: "marker",
            source_detail: "max TEK_MEM rss_kb",
            comparable_across_runs: true,
            comparability_requirements: "same workload, probe source, marker patch profile, instrumentation options and compile-memory policy",
            cautions: &[
                "Never infer mathematical complexity or retained live heap from RSS.",
                "The cgroup high-water mark includes compile/wrapper processes and is tracked separately as cgroup_memory_peak_bytes.",
            ],
        },
        TaxSpec {
            name: "peak_pss_kb",
            unit: "kB",
            definition: "Maximum proportional set size (Pss) observed at TEK_MEM probe markers.",
            semantics: "Marker aggregate of /proc/self/smaps_rollup Pss at probe instants; shared pages are divided proportionally among sharers. It measures current process residency attribution, not retained heap ownership and not cgroup peak.",
            source_kind: "marker",
            source_detail: "max TEK_MEM pss_kb",
            comparable_across_runs: true,
            comparability_requirements: "same workload, probe source, marker patch profile, instrumentation options and compile-memory policy",
            cautions: &[
                "smaps_rollup may be unavailable; a zero/absent probe value is reported as unavailable, not measured.",
                "PSS is not a mathematical complexity measure.",
            ],
        },
        TaxSpec {
            name: "cgroup_memory_peak_bytes",
            unit: "bytes",
            definition: "Cgroup v2 memory high-water mark (memory.peak) for the wrapper cgroup scope.",
            semantics: "Whole-scope high-water mark reported by the cgroup memory controller and/or the 1 s rss_summary max_peak_bytes; includes page cache charged to the cgroup and all processes in the scope (compiler, wrapper, proof runtime). It is not process RSS and its time attribution requires the compile/runtime logs.",
            source_kind: "cgroup",
            source_detail: "max(rss_summary.max_peak_bytes, cap_rss.sh memory.peak_bytes)",
            comparable_across_runs: true,
            comparability_requirements: "same cgroup cap/scope/policy, same compile-memory policy and matched workload/instrumentation",
            cautions: &[
                "OS/cgroup memory return is separate from GC reclaim; a GC live-heap drop does not imply cgroup or RSS return.",
                "Compile-stage memory of the measurement harness is included in the high-water mark.",
            ],
        },
        TaxSpec {
            name: "runtime_stage_cgroup_peak_bytes",
            unit: "bytes",
            definition: "Maximum sampled cgroup v2 memory.current strictly after the capture build/link boundary (runtime stage).",
            semantics: "Maximum of rss_sampler cgroup memory.current samples whose epoch_s is greater than the capture/sealed.exe link-completion mtime, as recorded in parsed.rss_stage_attribution.runtime_stage_max_current_bytes. It excludes the harness compile stage by construction but is sampled at the 1 s interval and can miss sub-second peaks; it is not the cumulative whole-run memory.peak_bytes high-water mark. It is unavailable for measurements that do not carry valid stage attribution; no value is inferred from the overall cgroup peak or marker data.",
            source_kind: "cgroup",
            source_detail: "parsed.rss_stage_attribution.runtime_stage_max_current_bytes (max sampled cgroup memory.current after build boundary)",
            comparable_across_runs: true,
            comparability_requirements: "same cgroup cap/scope/policy, same compile-memory policy, matched workload/instrumentation and valid rss_stage_attribution on both sides",
            cautions: &[
                "Sampled at 1 s; sub-second runtime peaks between samples are not captured.",
                "Excludes the harness compile stage; it is not a whole-capture cgroup peak and does not replace the permanent overall-cgroup pin or gate.",
                "Missing, malformed or stale stage attribution is unavailable and fails closed as not_comparable; it is never fabricated or inferred.",
            ],
        },
        TaxSpec {
            name: "live_ocaml_heap_bytes",
            unit: "bytes",
            definition: "Maximum live OCaml heap (Gc live words * word bytes) observed at TEK_MEM probe markers.",
            semantics: "Marker aggregate. When a full major GC live measurement is present (gc_full_live_bytes from Gc.stat().live_words) that peak is preferred; otherwise the quick Gc.quick_stat().live_words peak is reported and labelled. This is the reachable OCaml heap at the marker, not reserved heap capacity and not OS RSS.",
            source_kind: "marker",
            source_detail: "max gc_full_live_bytes preferred, else max gc_live_bytes",
            comparable_across_runs: true,
            comparability_requirements: "same workload, probe source, marker patch profile, full_gc/options and compile-memory policy",
            cautions: &[
                "Full-GC reachable live words dropping is GC reclaim, not proof that the OS returned pages.",
                "Quick live words include uncollected garbage; never compare quick against full-GC as if identical.",
            ],
        },
        TaxSpec {
            name: "reserved_ocaml_heap_bytes",
            unit: "bytes",
            definition: "Maximum reserved OCaml major heap size (Gc heap_words * word bytes) observed at TEK_MEM probe markers.",
            semantics: "Marker aggregate of Gc.quick_stat().heap_words * word bytes, i.e. the major heap capacity reserved by the OCaml runtime including free/fragmented words. It is larger than the live set and is separate from process RSS/PSS and OS page return.",
            source_kind: "marker",
            source_detail: "max TEK_MEM gc_heap_bytes (gc_heap_words * word bytes)",
            comparable_across_runs: true,
            comparability_requirements: "same workload, probe source, marker patch profile, GC options and compile-memory policy",
            cautions: &[
                "Reserved heap retention is not a live-object leak by itself and does not measure OS return.",
            ],
        },
        TaxSpec {
            name: "cumulative_allocations_bytes",
            unit: "bytes",
            definition: "Cumulative OCaml mutator allocation bytes over the measured marker span (last gc_alloc_bytes minus first gc_alloc_bytes).",
            semantics: "Aggregate delta of the monotonic GC allocation counter between the first and last TEK_MEM markers. It includes transient garbage that was reclaimed during the run; it is not live heap and not OS memory. Process-start cumulative counter values are recorded as details.",
            source_kind: "aggregate",
            source_detail: "last marker gc_alloc_bytes - first marker gc_alloc_bytes",
            comparable_across_runs: true,
            comparability_requirements: "same workload, probe source, marker patch profile, step_stride/options and compile-memory policy",
            cautions: &[
                "High cumulative allocations do not imply high retained live state or mathematical complexity.",
            ],
        },
        TaxSpec {
            name: "post_failure_live_heap_bytes",
            unit: "bytes",
            definition: "Live OCaml heap measured by a dedicated probe after a failed construction/proof attempt.",
            semantics: "Post-failure probe field (immediate quick live heap and/or full-GC live heap after failure). The standard TEK_MEM marker stream does not emit a post-failure probe, so the field is unavailable/null for normal workload measurements unless a structured post_failure record is present.",
            source_kind: "failure_probe",
            source_detail: "structured meta/parsed post_failure record from a dedicated failure probe",
            comparable_across_runs: true,
            comparability_requirements: "same failure probe workload, probe source and failure policy",
            cautions: &[
                "A full-GC drop after failure is GC reclaim; OS return must be read separately as post_failure_rss_kb.",
                "A synthetic failed-proof probe is not comparable to a different workload marker run.",
            ],
        },
        TaxSpec {
            name: "post_failure_rss_kb",
            unit: "kB",
            definition: "Process RSS (VmRSS) measured by a dedicated probe after a failed construction/proof attempt.",
            semantics: "Post-failure probe process RSS. It is separate from GC live-heap reclaim and from cgroup peak; unavailable/null when the failure probe does not read /proc/self/status.",
            source_kind: "failure_probe",
            source_detail: "structured meta/parsed post_failure record rss_kb from a dedicated failure probe",
            comparable_across_runs: true,
            comparability_requirements: "same failure probe workload, probe source and failure policy",
            cautions: &[
                "Do not infer OS RSS return from a GC live-heap drop.",
            ],
        },
        TaxSpec {
            name: "mathematical_node_count",
            unit: "nodes_and_ratio",
            definition: "Term-DAG node counts and sharing ratios reachable from probe roots at the peak-unique-nodes TEK_MEM marker.",
            semantics: "Value object {unique_nodes, total_nodes, sharing_ratio, byte_sharing_ratio}: unique physical DAG nodes, tree-expansion nodes without sharing, total_nodes/unique_nodes and tree_bytes/shared_bytes. Measured by the probe term walk, not by memory accounting.",
            source_kind: "marker",
            source_detail: "TEK_MEM unique_nodes/total_nodes/sharing_ratio/byte_sharing_ratio at peak unique_nodes marker",
            comparable_across_runs: true,
            comparability_requirements: "same workload, probe roots, probe source, marker patch profile, step_stride/options and compile-memory policy",
            cautions: &[
                "Never infer mathematical complexity from RSS, PSS, cgroup memory or OCaml heap bytes.",
                "Node counts cover roots presented to the probe; loaded HOL Light kernel/library state is not included.",
            ],
        },
    ]
}

fn spec_for(name: &str) -> &'static TaxSpec {
    // Leak once; the taxonomy spec table is immutable for the process lifetime.
    static SPECS: std::sync::OnceLock<Vec<TaxSpec>> = std::sync::OnceLock::new();
    let specs = SPECS.get_or_init(tax_specs);
    specs
        .iter()
        .find(|s| s.name == name)
        .expect("taxonomy field spec")
}

pub fn taxonomy_fields_pv() -> PValue {
    let mut members: Vec<(String, PValue)> = Vec::new();
    for spec in tax_specs() {
        let entry = PValue::obj(vec![
            ("unit", PValue::str(spec.unit)),
            ("definition", PValue::str(spec.definition)),
            ("semantics", PValue::str(spec.semantics)),
            ("source_kind", PValue::str(spec.source_kind)),
            ("source_detail", PValue::str(spec.source_detail)),
            (
                "comparable_across_runs",
                PValue::Bool(spec.comparable_across_runs),
            ),
            (
                "comparability_requirements",
                PValue::str(spec.comparability_requirements),
            ),
            (
                "cautions",
                PValue::Arr(spec.cautions.iter().map(|c| PValue::str(*c)).collect()),
            ),
        ]);
        members.push((spec.name.to_string(), entry));
    }
    PValue::Obj(members)
}

// ---------------------------------------------------------------------------
// numeric helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Num {
    Int(i64),
    Float(f64),
}

impl Num {
    fn as_f64(self) -> f64 {
        match self {
            Num::Int(i) => i as f64,
            Num::Float(f) => f,
        }
    }
    fn as_i64(self) -> i64 {
        match self {
            Num::Int(i) => i,
            Num::Float(f) => f as i64,
        }
    }
    fn is_zero(self) -> bool {
        self.as_f64() == 0.0
    }
    fn is_finite(self) -> bool {
        match self {
            Num::Int(_) => true,
            Num::Float(f) => f.is_finite(),
        }
    }
    fn sub(self, other: Num) -> Num {
        match (self, other) {
            (Num::Int(a), Num::Int(b)) => Num::Int(a.wrapping_sub(b)),
            _ => Num::Float(self.as_f64() - other.as_f64()),
        }
    }
    fn add(self, other: Num) -> Num {
        match (self, other) {
            (Num::Int(a), Num::Int(b)) => Num::Int(a.wrapping_add(b)),
            _ => Num::Float(self.as_f64() + other.as_f64()),
        }
    }
    fn to_pv(self) -> PValue {
        match self {
            Num::Int(i) => PValue::Int(i),
            Num::Float(f) => PValue::Float(f),
        }
    }
    fn to_i_pv(self) -> PValue {
        PValue::Int(self.as_i64())
    }
}

fn parse_py_number_str(text: &str) -> Option<Num> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(i) = trimmed.parse::<i64>() {
        return Some(Num::Int(i));
    }
    if let Ok(f) = trimmed.parse::<f64>() {
        return Some(Num::Float(f));
    }
    None
}

fn num_val(value: Option<&PValue>, default: Num) -> Num {
    match value {
        None | Some(PValue::Null) => default,
        Some(PValue::Bool(b)) => Num::Int(if *b { 1 } else { 0 }),
        Some(PValue::Int(i)) => Num::Int(*i),
        Some(PValue::UInt(u)) => Num::Int(*u as i64),
        Some(PValue::Float(f)) => {
            if f.is_nan() || f.is_infinite() {
                default
            } else {
                Num::Float(*f)
            }
        }
        Some(PValue::Str(s)) => parse_py_number_str(s).unwrap_or(default),
        Some(_) => default,
    }
}

fn num(value: Option<&PValue>) -> Num {
    num_val(value, Num::Int(0))
}

fn num_with_default(value: Option<&PValue>, default: i64) -> Num {
    num_val(value, Num::Int(default))
}

fn get_num(value: &PValue, key: &str) -> Num {
    num(value.get(key))
}

fn get_num_default(value: &PValue, key: &str, default: i64) -> Num {
    num_val(value.get(key), Num::Int(default))
}

fn has_key(value: &PValue, key: &str) -> bool {
    value.get(key).is_some()
}

fn ratio_num(a: Num, b: Num) -> Option<f64> {
    if b.is_zero() || !b.is_finite() {
        return None;
    }
    Some(py_round(a.as_f64() / b.as_f64(), 6))
}

fn ratio_pv(a: Option<&PValue>, b: Option<&PValue>) -> PValue {
    match ratio_num(num(a), num(b)) {
        Some(v) => PValue::Float(v),
        None => PValue::Null,
    }
}

fn ratio_nums(a: Num, b: Num) -> PValue {
    match ratio_num(a, b) {
        Some(v) => PValue::Float(v),
        None => PValue::Null,
    }
}

fn py_str(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => py_float_repr(*f),
        PValue::Str(s) => s.clone(),
        other => other.dumps_compact(false, true),
    }
}

fn py_repr_string(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python `repr(value)` for markdown interpolations of dicts/lists/bools/strings.
fn py_repr(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => py_float_repr(*f),
        PValue::Str(s) => py_repr_string(s),
        PValue::Arr(items) => {
            let parts: Vec<String> = items.iter().map(py_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        PValue::Obj(members) => {
            let parts: Vec<String> = members
                .iter()
                .map(|(k, v)| format!("{}: {}", py_repr_string(k), py_repr(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(i) => *i != 0,
        PValue::UInt(u) => *u != 0,
        PValue::Float(f) => *f != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(sha256_bytes(&data))
}

fn rel_or_str(path: &Path, root: &Path) -> String {
    let resolved = abs_norm(path);
    let root_resolved = abs_norm(root);
    match resolved.strip_prefix(&root_resolved) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

#[derive(Debug)]
pub enum LedgerError {
    Pinned(String),
    ComparisonRefusal(String),
    Other(String),
}

impl LedgerError {
    pub fn message(&self) -> &str {
        match self {
            LedgerError::Pinned(m) | LedgerError::ComparisonRefusal(m) | LedgerError::Other(m) => m,
        }
    }
}

pub fn pinned_baseline(workload: Option<&str>) -> Option<PValue> {
    let workload = workload?;
    if workload.is_empty() || workload != PINNED_WORKLOAD {
        return None;
    }
    Some(PValue::obj(vec![
        ("workload", PValue::str(PINNED_WORKLOAD)),
        ("task", PValue::str(PINNED_TASK)),
        ("path", PValue::str(PINNED_PATH)),
        ("sha256", PValue::str(PINNED_SHA256)),
        ("source", PValue::str(PINNED_SOURCE)),
        (
            "expected_metrics",
            PValue::obj(vec![
                ("peak_live_bytes", PValue::Int(105262376)),
                ("peak_rss_kb", PValue::Int(237560)),
                ("allocated_in_run_bytes", PValue::Int(23175948472)),
                ("peak_cgroup_bytes", PValue::Int(404275200)),
                ("peak_sharing_ratio", PValue::Float(3.816796)),
            ]),
        ),
    ]))
}

pub fn pinned_baseline_path(entry: &PValue, root: &Path) -> PathBuf {
    let path = entry.get_str("path").unwrap_or("");
    let p = PathBuf::from(path);
    if p.is_absolute() {
        p
    } else {
        root.join(p)
    }
}

fn baseline_metric_value(analysis: &PValue, metric: &str) -> PValue {
    if let Some(ba) = analysis.get("bytes_accounting") {
        if let Some(v) = ba.get(metric) {
            return v.clone();
        }
    }
    analysis
        .get("scaling_hooks")
        .and_then(|s| s.get(metric))
        .cloned()
        .unwrap_or(PValue::Null)
}

fn num_pv_equal(a: &PValue, b: &PValue) -> bool {
    match (a, b) {
        (PValue::Int(x), PValue::Int(y)) => x == y,
        (PValue::UInt(x), PValue::UInt(y)) => x == y,
        (PValue::Int(x), PValue::Float(y)) | (PValue::Float(y), PValue::Int(x)) => {
            (*x as f64) == *y
        }
        (PValue::UInt(x), PValue::Float(y)) | (PValue::Float(y), PValue::UInt(x)) => {
            (*x as f64) == *y
        }
        (PValue::Float(x), PValue::Float(y)) => x == y,
        _ => false,
    }
}

fn load_measurement(path: &Path, root: &Path) -> Result<(PValue, String), LedgerError> {
    let text = fs::read_to_string(path)
        .map_err(|e| LedgerError::Other(format!("{}: {e}", path.display())))?;
    let data = read_json_str_py_loose(&text)
        .map_err(|e| LedgerError::Other(format!("{}: {e}", path.display())))?;
    if data.as_obj().is_none() {
        return Err(LedgerError::Other(format!(
            "measurement is not a JSON object: {}",
            path.display()
        )));
    }
    let rel = rel_or_str(path, root);
    let bytes = fs::metadata(path)
        .map(|m| m.len())
        .map_err(|e| LedgerError::Other(format!("{}: {e}", path.display())))?;
    let _ = bytes;
    Ok((data, rel))
}

fn measurement_meta(doc: &PValue) -> PValue {
    doc.get("meta")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]))
}

pub fn verify_pinned_baseline(
    workload: Option<&str>,
    baseline_path: &Path,
    root: &Path,
    document: Option<&PValue>,
    analysis: Option<&PValue>,
) -> Result<Option<PValue>, LedgerError> {
    let Some(entry) = pinned_baseline(workload) else {
        return Ok(None);
    };
    let expected_path = pinned_baseline_path(&entry, root);
    let wl = workload.unwrap_or("");
    if !baseline_path.is_file() {
        return Err(LedgerError::Pinned(format!(
            "workload {}: missing pinned baseline {} (candidate baseline path was {})",
            py_repr_string(wl),
            expected_path.display(),
            baseline_path.display()
        )));
    }
    let mut problems: Vec<String> = Vec::new();
    let actual_sha = sha256_file(baseline_path)
        .map_err(|e| LedgerError::Other(format!("{}: {e}", baseline_path.display())))?;
    let pinned_sha = entry.get_str("sha256").unwrap_or("");
    if actual_sha != pinned_sha {
        problems.push(format!("sha256={actual_sha} != pinned {pinned_sha}"));
    }
    let loaded;
    let analysis_owned;
    let analysis_ref: &PValue = if let Some(a) = analysis {
        a
    } else {
        let doc_ref: &PValue = if let Some(d) = document {
            d
        } else {
            let (doc, _rel) = load_measurement(baseline_path, root)?;
            loaded = doc;
            &loaded
        };
        analysis_owned = analyze_measurement(doc_ref, Some(&rel_or_str(baseline_path, root)))?;
        &analysis_owned
    };
    let entry_wl = entry.get_str("workload").unwrap_or("");
    let analysis_wl = analysis_ref.get_str("workload").unwrap_or("");
    if analysis_ref.get("workload") != entry.get("workload") {
        problems.push(format!(
            "workload={} != pinned {}",
            match analysis_ref.get("workload") {
                None | Some(PValue::Null) => "None".to_string(),
                Some(PValue::Str(s)) => py_repr_string(s),
                Some(v) => py_repr(v),
            },
            py_repr_string(entry_wl)
        ));
    }
    let _ = analysis_wl;
    if let Some(task) = entry.get_str("task") {
        if !task.is_empty() && analysis_ref.get_str("task") != Some(task) {
            problems.push(format!(
                "task={} != pinned {}",
                match analysis_ref.get("task") {
                    None | Some(PValue::Null) => "None".to_string(),
                    Some(PValue::Str(s)) => py_repr_string(s),
                    Some(v) => py_repr(v),
                },
                py_repr_string(task)
            ));
        }
    }
    if let Some(expected_metrics) = entry.get("expected_metrics").and_then(PValue::as_obj) {
        let mut pairs: Vec<(&String, &PValue)> =
            expected_metrics.iter().map(|(k, v)| (k, v)).collect();
        pairs.sort_by(|a, b| a.0.cmp(b.0));
        for (metric, expected) in pairs {
            let actual = baseline_metric_value(analysis_ref, metric);
            if !num_pv_equal(&actual, expected) {
                problems.push(format!(
                    "{metric}={} != pinned {}",
                    py_str(&actual),
                    py_str(expected)
                ));
            }
        }
    }
    if !problems.is_empty() {
        return Err(LedgerError::Pinned(format!(
            "workload {}: baseline {} is not the pinned pre-programme baseline {}: {}",
            py_repr_string(wl),
            rel_or_str(baseline_path, root),
            entry.get_str("path").unwrap_or(""),
            problems.join("; ")
        )));
    }
    Ok(Some(entry))
}

fn runtime_stage_attribution_info(doc: &PValue, analysis: Option<&PValue>) -> PValue {
    let parsed = doc
        .get("parsed")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let stage_val = parsed.get("rss_stage_attribution");
    let rss_summary = parsed.get("rss_summary");
    let mut reasons: Vec<String> = Vec::new();
    let caveats = [
        "Sampled at the 1 s rss_sampler interval; can miss sub-second peaks.",
        "Maximum sampled cgroup memory.current strictly after the capture/sealed.exe link-completion boundary; excludes the harness compile stage by construction.",
        "Not the cumulative whole-run memory.peak_bytes high-water mark and never inferred from it.",
    ];
    let empty_stage = PValue::obj(vec![]);
    let stage: &PValue = match stage_val {
        Some(s) if s.as_obj().is_some() => s,
        _ => {
            reasons.push("missing parsed.rss_stage_attribution".to_string());
            &empty_stage
        }
    };
    if stage_val.map(|s| s.as_obj().is_some()).unwrap_or(false) {
        if let Some(err) = stage.get("error") {
            if truthy(err) {
                reasons.push(format!("rss_stage_attribution error: {}", py_str(err)));
            }
        }
        let schema = stage.get("schema").cloned().unwrap_or(PValue::Null);
        if schema.as_str() != Some(RUNTIME_STAGE_ATTRIBUTION_SCHEMA) {
            reasons.push(format!(
                "rss_stage_attribution schema {} != {}",
                py_repr_string(
                    &schema
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| py_str(&schema))
                ),
                py_repr_string(RUNTIME_STAGE_ATTRIBUTION_SCHEMA)
            ));
        }
        let boundary = stage.get("boundary_epoch_s");
        let boundary_valid = match boundary {
            Some(PValue::Int(i)) => *i > 0,
            Some(PValue::UInt(u)) => *u > 0,
            Some(PValue::Float(f)) => f.is_finite() && *f > 0.0,
            _ => false,
        };
        if !boundary_valid {
            reasons.push("boundary_epoch_s missing or invalid".to_string());
        }
        let boundary_source = stage.get("boundary_source");
        let source_ok = boundary_source
            .and_then(PValue::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !source_ok {
            reasons.push("boundary_source missing or empty".to_string());
        }
        let compile_samples = stage.get("compile_stage_samples");
        let runtime_samples = stage.get("runtime_stage_samples");
        let compile_int = match compile_samples {
            Some(PValue::Int(i)) => Some(*i),
            Some(PValue::UInt(u)) if *u <= i64::MAX as u64 => Some(*u as i64),
            _ => None,
        };
        let runtime_int = match runtime_samples {
            Some(PValue::Int(i)) => Some(*i),
            Some(PValue::UInt(u)) if *u <= i64::MAX as u64 => Some(*u as i64),
            _ => None,
        };
        let compile_ok = compile_int.map(|n| n >= 0).unwrap_or(false);
        let runtime_ok = runtime_int.map(|n| n > 0).unwrap_or(false);
        if !compile_ok {
            reasons.push("compile_stage_samples missing or invalid".to_string());
        }
        if !runtime_ok {
            reasons.push("runtime_stage_samples missing or non-positive".to_string());
        }
        let value = stage.get("runtime_stage_max_current_bytes");
        let value_int = match value {
            Some(PValue::Int(i)) => Some(*i),
            Some(PValue::UInt(u)) if *u <= i64::MAX as u64 => Some(*u as i64),
            _ => None,
        };
        let value_ok = value_int.map(|v| v > 0).unwrap_or(false);
        if !value_ok {
            reasons.push("runtime_stage_max_current_bytes missing or non-positive".to_string());
        }
        if let Some(summary) = rss_summary.filter(|v| v.as_obj().is_some()) {
            if let Some(n_samples) = summary.get("n_samples") {
                let n_int = match n_samples {
                    PValue::Int(i) => Some(*i),
                    PValue::UInt(u) if *u <= i64::MAX as u64 => Some(*u as i64),
                    _ => None,
                };
                if let (Some(n), Some(c), Some(r)) = (n_int, compile_int, runtime_int) {
                    if compile_ok && runtime_ok && c + r != n {
                        reasons.push(format!(
                            "stage sample count {c}+{r} != rss_summary.n_samples={n}"
                        ));
                    }
                }
            }
            let stage_input = stage.get("input");
            let summary_path = summary
                .get("path")
                .filter(|v| truthy(v))
                .or_else(|| summary.get("input").filter(|v| truthy(v)));
            if let (Some(PValue::Str(si)), Some(PValue::Str(sp))) = (stage_input, summary_path) {
                if !si.is_empty() && !sp.is_empty() && si != sp {
                    reasons.push(format!(
                        "stage attribution input {:?} != rss_summary path {:?}",
                        py_repr_string(si),
                        py_repr_string(sp)
                    ));
                }
            }
        }
        if let Some(a) = analysis {
            if let Some(PValue::Int(overall)) = a
                .get("bytes_accounting")
                .and_then(|b| b.get("cgroup_peak_bytes"))
            {
                if value_ok && value_int.unwrap_or(0) > *overall {
                    reasons.push(format!(
                        "runtime_stage_max_current_bytes {} exceeds overall cgroup_peak_bytes {}",
                        value_int.unwrap(),
                        overall
                    ));
                }
            } else if let Some(PValue::Float(overall)) = a
                .get("bytes_accounting")
                .and_then(|b| b.get("cgroup_peak_bytes"))
            {
                if value_ok && value_int.unwrap_or(0) > (*overall as i64) {
                    reasons.push(format!(
                        "runtime_stage_max_current_bytes {} exceeds overall cgroup_peak_bytes {}",
                        value_int.unwrap(),
                        py_float_repr(*overall)
                    ));
                }
            }
        }
    }
    let available = reasons.is_empty();
    let stage_field = |key: &str| -> PValue { stage.get(key).cloned().unwrap_or(PValue::Null) };
    let overall_peak_value = analysis
        .and_then(|a| a.get("bytes_accounting"))
        .and_then(|b| b.get("cgroup_peak_bytes"))
        .cloned()
        .unwrap_or(PValue::Null);
    let provenance = PValue::obj(vec![
        ("schema", stage_field("schema")),
        ("source_field", PValue::str(RUNTIME_STAGE_SOURCE_FIELD)),
        ("boundary_epoch_s", stage_field("boundary_epoch_s")),
        ("boundary_source", stage_field("boundary_source")),
        (
            "compile_stage_samples",
            stage_field("compile_stage_samples"),
        ),
        (
            "runtime_stage_samples",
            stage_field("runtime_stage_samples"),
        ),
        (
            "compile_stage_peak_bytes",
            stage_field("compile_stage_peak_bytes"),
        ),
        (
            "compile_stage_max_current_bytes",
            stage_field("compile_stage_max_current_bytes"),
        ),
        (
            "first_runtime_sample_peak_bytes",
            stage_field("first_runtime_sample_peak_bytes"),
        ),
        (
            "runtime_stage_cumulative_peak_bytes",
            stage_field("runtime_stage_cumulative_peak_bytes"),
        ),
        ("peak_stage", stage_field("peak_stage")),
        ("stage_attribution_input", stage_field("input")),
        ("overall_cgroup_peak_bytes", overall_peak_value),
    ]);
    PValue::obj(vec![
        ("metric", PValue::str(RUNTIME_STAGE_METRIC)),
        (
            "value",
            if available {
                stage_field("runtime_stage_max_current_bytes")
            } else {
                PValue::Null
            },
        ),
        ("available", PValue::Bool(available)),
        (
            "status",
            PValue::str(if available { "measured" } else { "unavailable" }),
        ),
        ("source_field", PValue::str(RUNTIME_STAGE_SOURCE_FIELD)),
        (
            "reasons",
            PValue::Arr(reasons.into_iter().map(PValue::Str).collect()),
        ),
        ("provenance", provenance),
        (
            "caveats",
            PValue::Arr(caveats.iter().map(|c| PValue::str(*c)).collect()),
        ),
    ])
}

fn classify_phase(label: &str) -> &'static str {
    if label.starts_with("sim_step:") || label == "phase:05_play" {
        return "symbolic_simulation";
    }
    if label == "phase:answer_start" || label == "phase:init_finalisation" {
        return "setup_rewrite";
    }
    if let Some(rest) = label.strip_prefix("phase:") {
        if let Some(underscore) = rest.find('_') {
            let digits = &rest[..underscore];
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(n) = digits.parse::<u64>() {
                    if n <= 4 {
                        return "setup_rewrite";
                    }
                    if (6..=9).contains(&n) {
                        return "post_simulation_finalisation";
                    }
                    if n == 10 {
                        return "bridge_arithmetic_normalisation";
                    }
                }
            }
        }
        if label == "phase:answer_end" {
            return "answer_end";
        }
        return "other_phase";
    }
    if label.starts_with("bridge:decoded:") {
        return "bridge_arithmetic_normalisation";
    }
    if label.starts_with("bridge:") {
        return "bridge_final_justification";
    }
    "other_phase"
}

fn instruction_count(meta: &PValue, markers: &[&PValue]) -> Option<i64> {
    if let Some(repls) = meta
        .get("patched_answer")
        .and_then(|p| p.get("patch"))
        .and_then(|p| p.get("replacements"))
        .and_then(PValue::as_arr)
    {
        for rec in repls {
            if rec.get_str("what") == Some("simulation_step_wrapper") && rec.get("last").is_some() {
                return Some(num(rec.get("last")).as_i64());
            }
        }
    }
    let mut nums: Vec<i64> = Vec::new();
    for marker in markers {
        let label = marker
            .get("label")
            .map(py_str)
            .unwrap_or_else(|| "None".to_string());
        if let Some(rest) = label.strip_prefix("sim_step:") {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                if let Ok(n) = digits.parse::<i64>() {
                    nums.push(n);
                }
            }
        }
    }
    if !nums.is_empty() {
        return nums.into_iter().max();
    }
    for key in ["instruction_count", "executed"] {
        if let Some(PValue::Int(i)) = meta.get(key) {
            return Some(*i);
        }
        if let Some(PValue::UInt(u)) = meta.get(key) {
            return Some(*u as i64);
        }
    }
    if let Some(opts) = meta.get("options") {
        if let Some(PValue::Int(i)) = opts.get("instruction_count") {
            return Some(*i);
        }
        if let Some(PValue::UInt(u)) = opts.get("instruction_count") {
            return Some(*u as i64);
        }
    }
    None
}

fn parse_cap_summary(cap_lines: &[PValue]) -> PValue {
    let keys = [
        "rss_cap",
        "rss_cap_bytes",
        "memory.max",
        "memory.swap.max",
        "memory.peak_bytes",
        "memory.peak_kb",
        "memory.events.max",
        "memory.events.oom",
        "memory.events.oom_kill",
        "memory.events.oom_group_kill",
        "rss_samples",
        "rss_sampler_rc",
        "decision",
        "rlimit_as",
    ];
    let mut out = PValue::obj(vec![]);
    for entry in cap_lines {
        let line = entry
            .get("line")
            .map(py_str)
            .unwrap_or_else(|| "".to_string());
        if !line.starts_with("cap_rss.sh:") {
            continue;
        }
        for key in keys {
            let needle = format!("{key}=");
            let mut found: Option<String> = None;
            let bytes = line.as_bytes();
            let mut pos = 0;
            while let Some(idx) = line[pos..].find(&needle) {
                let at = pos + idx;
                if at == 0 || bytes[at - 1] == b' ' {
                    let value_start = at + needle.len();
                    let value_end = line[value_start..]
                        .find(' ')
                        .map(|i| value_start + i)
                        .unwrap_or(line.len());
                    found = Some(line[value_start..value_end].to_string());
                    break;
                }
                pos = at + 1;
            }
            if let Some(val) = found {
                let parsed = if !val.is_empty()
                    && val
                        .trim_start_matches('-')
                        .chars()
                        .all(|c| c.is_ascii_digit())
                    && val.chars().any(|c| c.is_ascii_digit())
                {
                    match val.parse::<i64>() {
                        Ok(i) => PValue::Int(i),
                        Err(_) => PValue::Str(val),
                    }
                } else {
                    PValue::Str(val)
                };
                out.set(key, parsed);
            }
        }
        out.set("line", PValue::Str(line));
        out.set(
            "source",
            entry.get("source").cloned().unwrap_or(PValue::Null),
        );
    }
    out
}

fn normalize_signature_options(options: &PValue) -> PValue {
    let empty_opts = PValue::obj(vec![]);
    let opts = if options.as_obj().is_some() {
        options
    } else {
        &empty_opts
    };
    let pick = |key: &str, default: PValue| -> PValue {
        match opts.get(key) {
            None | Some(PValue::Null) => default,
            Some(v) => v.clone(),
        }
    };
    let as_bool = |key: &str, default: bool| -> bool {
        let v = pick(key, PValue::Bool(default));
        truthy(&v)
    };
    let as_int = |key: &str, default: i64| -> i64 {
        let v = pick(key, PValue::Int(default));
        match &v {
            PValue::Null => default,
            PValue::Bool(b) => {
                if *b {
                    1
                } else {
                    0
                }
            }
            PValue::Int(i) => *i,
            PValue::UInt(u) => *u as i64,
            PValue::Float(f) => *f as i64,
            PValue::Str(s) => s
                .trim()
                .parse::<i64>()
                .or_else(|_| s.trim().parse::<f64>().map(|f| f as i64))
                .unwrap_or(default),
            _ => default,
        }
    };
    PValue::obj(vec![
        (
            "full_gc",
            PValue::Str(py_str(&pick("full_gc", PValue::str("auto")))),
        ),
        ("objects", PValue::Int(as_int("objects", 0))),
        ("trace", PValue::Bool(as_bool("trace", false))),
        ("skip_decoded", PValue::Bool(as_bool("skip_decoded", false))),
        ("step_stride", PValue::Int(as_int("step_stride", 1))),
        ("memprof", PValue::Bool(as_bool("memprof", false))),
        (
            "memprof_sites",
            PValue::Bool(as_bool("memprof_sites", false)),
        ),
        ("force_gc", PValue::Bool(as_bool("force_gc", false))),
        (
            "policy",
            PValue::Str(py_str(&pick("policy", PValue::str("legacy")))),
        ),
        ("cap", pick("cap", PValue::Null)),
    ])
}

fn patch_profile(meta: &PValue) -> PValue {
    let mut profile: Vec<(String, i64)> = Vec::new();
    if let Some(repls) = meta
        .get("patched_answer")
        .and_then(|p| p.get("patch"))
        .and_then(|p| p.get("replacements"))
        .and_then(PValue::as_arr)
    {
        for rec in repls {
            if rec.as_obj().is_none() {
                continue;
            }
            let Some(what) = rec.get("what").and_then(PValue::as_str) else {
                continue;
            };
            let count = match rec.get("count") {
                None => 1,
                Some(PValue::Int(i)) => *i,
                Some(PValue::UInt(u)) => *u as i64,
                Some(PValue::Float(f)) => *f as i64,
                Some(PValue::Str(s)) => s.trim().parse::<i64>().unwrap_or(0),
                Some(PValue::Bool(b)) => {
                    if *b {
                        1
                    } else {
                        0
                    }
                }
                _ => 0,
            };
            profile.push((what.to_string(), count));
        }
    }
    profile.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    PValue::Arr(
        profile
            .into_iter()
            .map(|(what, count)| {
                PValue::obj(vec![
                    ("what", PValue::Str(what)),
                    ("count", PValue::Int(count)),
                ])
            })
            .collect(),
    )
}

fn compile_memory_policy_signature(meta: &PValue) -> Option<PValue> {
    if meta.as_obj().is_none() || !has_key(meta, "compile_memory_policy") {
        return None;
    }
    let raw = meta.get("compile_memory_policy")?;
    if raw.is_null() {
        return None;
    }
    if raw.as_obj().is_some() {
        let val = raw
            .get("effective_ocamlparam")
            .filter(|v| !v.is_null())
            .or_else(|| raw.get("ocamlparam").filter(|v| !v.is_null()))
            .or_else(|| raw.get("OCAMLPARAM").filter(|v| !v.is_null()));
        let Some(val) = val else {
            return Some(PValue::obj(vec![
                ("ocamlparam", PValue::Null),
                ("malformed", PValue::Bool(true)),
            ]));
        };
        return Some(PValue::obj(vec![("ocamlparam", PValue::Str(py_str(val)))]));
    }
    Some(PValue::obj(vec![("ocamlparam", PValue::Str(py_str(raw)))]))
}

fn compile_memory_policy_info(meta: &PValue) -> PValue {
    let unrecorded = || {
        PValue::obj(vec![
            ("recorded", PValue::Bool(false)),
            ("ocamlparam", PValue::Null),
            ("normalized", PValue::Null),
            (
                "interpretation",
                PValue::str("unrecorded_legacy_default_flags"),
            ),
        ])
    };
    if meta.as_obj().is_none() || !has_key(meta, "compile_memory_policy") {
        return unrecorded();
    }
    let raw = meta.get("compile_memory_policy").unwrap();
    if raw.is_null() {
        return unrecorded();
    }
    let sig = compile_memory_policy_signature(meta);
    let ocamlparam = sig.as_ref().and_then(|s| s.get("ocamlparam")).cloned();
    let scope = if raw.as_obj().is_some() {
        raw.get("scope").cloned()
    } else {
        None
    };
    let interpretation = match &ocamlparam {
        Some(PValue::Str(s)) => format!("explicit_ocamlparam:{s}"),
        Some(v) if !v.is_null() => format!("explicit_ocamlparam:{}", py_str(v)),
        _ => "recorded_malformed_policy".to_string(),
    };
    let mut info = PValue::obj(vec![
        ("recorded", PValue::Bool(true)),
        ("ocamlparam", ocamlparam.unwrap_or(PValue::Null)),
        ("normalized", sig.unwrap_or(PValue::Null)),
        ("interpretation", PValue::Str(interpretation)),
    ]);
    if raw.as_obj().is_some() {
        if let Some(eff) = raw.get("effective_ocamlparam").filter(|v| !v.is_null()) {
            info.set("effective_ocamlparam", PValue::Str(py_str(eff)));
        }
    }
    if let Some(sc) = scope {
        if !sc.is_null() {
            info.set("scope", sc);
        }
    }
    info
}

fn instrumentation_signature(meta: &PValue) -> PValue {
    let probe_sha = meta
        .get("probe")
        .and_then(|p| p.get("source_sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let options = meta
        .get("options")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let mut sig = PValue::obj(vec![
        ("options", normalize_signature_options(&options)),
        ("probe_source_sha256", probe_sha),
        ("patch_profile", patch_profile(meta)),
    ]);
    if let Some(policy) = compile_memory_policy_signature(meta) {
        sig.set("compile_memory_policy", policy);
    }
    sig
}

fn normalize_objects(objects: &[PValue]) -> Vec<PValue> {
    let mut out: Vec<PValue> = Vec::new();
    for rec in objects {
        if rec.as_obj().is_none() {
            continue;
        }
        let mut cleaned = PValue::obj(vec![]);
        for key in OBJECT_FIELDS {
            if let Some(v) = rec.get(key) {
                cleaned.set(key, v.clone());
            }
        }
        if !has_key(&cleaned, "seq") || !has_key(&cleaned, "role") || !has_key(&cleaned, "hash") {
            continue;
        }
        let seq = num_with_default(cleaned.get("seq"), 0).as_i64();
        let idx = num_with_default(cleaned.get("idx"), -1).as_i64();
        let tree_nodes = num_with_default(cleaned.get("tree_nodes"), 0).as_i64();
        let tree_bytes = num_with_default(cleaned.get("tree_bytes"), 0).as_i64();
        let unique_nodes = num_with_default(cleaned.get("unique_nodes"), 0).as_i64();
        let unique_bytes = num_with_default(cleaned.get("unique_bytes"), 0).as_i64();
        let depth = num_with_default(cleaned.get("depth"), 0).as_i64();
        let dep_edges = num_with_default(cleaned.get("dep_edges"), 0).as_i64();
        let label = cleaned
            .get("label")
            .map(py_str)
            .unwrap_or_else(|| "".to_string());
        let role = cleaned
            .get("role")
            .map(py_str)
            .unwrap_or_else(|| "None".to_string());
        let hash = cleaned
            .get("hash")
            .map(py_str)
            .unwrap_or_else(|| "None".to_string());
        let mut c = PValue::obj(vec![
            ("seq", PValue::Int(seq)),
            ("idx", PValue::Int(idx)),
            ("tree_nodes", PValue::Int(tree_nodes)),
            ("tree_bytes", PValue::Int(tree_bytes)),
            ("unique_nodes", PValue::Int(unique_nodes)),
            ("unique_bytes", PValue::Int(unique_bytes)),
            ("depth", PValue::Int(depth)),
            ("dep_edges", PValue::Int(dep_edges)),
            ("label", PValue::Str(label)),
            ("role", PValue::Str(role)),
            ("hash", PValue::Str(hash)),
        ]);
        // Preserve any other declared fields present in the input (the cleaned
        // object in Python keeps all OBJECT_FIELDS keys before coercion).
        for key in OBJECT_FIELDS {
            if let Some(v) = rec.get(key) {
                c.set(key, v.clone());
            }
        }
        c.set("seq", PValue::Int(seq));
        c.set("idx", PValue::Int(idx));
        c.set("tree_nodes", PValue::Int(tree_nodes));
        c.set("tree_bytes", PValue::Int(tree_bytes));
        c.set("unique_nodes", PValue::Int(unique_nodes));
        c.set("unique_bytes", PValue::Int(unique_bytes));
        c.set("depth", PValue::Int(depth));
        c.set("dep_edges", PValue::Int(dep_edges));
        c.set(
            "label",
            PValue::Str(c.get("label").map(py_str).unwrap_or_default()),
        );
        c.set(
            "role",
            PValue::Str(c.get("role").map(py_str).unwrap_or_default()),
        );
        c.set(
            "hash",
            PValue::Str(c.get("hash").map(py_str).unwrap_or_default()),
        );
        out.push(c);
    }
    out.sort_by(|a, b| {
        let ka = (
            get_num(a, "seq").as_i64(),
            a.get("role").map(py_str).unwrap_or_default(),
            get_num(a, "idx").as_i64(),
            a.get("hash").map(py_str).unwrap_or_default(),
        );
        let kb = (
            get_num(b, "seq").as_i64(),
            b.get("role").map(py_str).unwrap_or_default(),
            get_num(b, "idx").as_i64(),
            b.get("hash").map(py_str).unwrap_or_default(),
        );
        ka.cmp(&kb)
    });
    out
}

fn marker_ref(rec: Option<&PValue>) -> PValue {
    let Some(rec) = rec.filter(|r| r.as_obj().is_some()) else {
        return PValue::Null;
    };
    let label = rec
        .get("label")
        .map(py_str)
        .unwrap_or_else(|| "".to_string());
    let phase = rec
        .get("phase")
        .filter(|v| truthy(v))
        .cloned()
        .unwrap_or_else(|| PValue::str(classify_phase(&label)));
    PValue::obj(vec![
        ("seq", PValue::Int(get_num(rec, "seq").as_i64())),
        ("label", PValue::Str(label)),
        ("phase", phase),
    ])
}

fn marker_simple_ref(rec: Option<&PValue>) -> PValue {
    match rec {
        None => PValue::Null,
        Some(r) => PValue::obj(vec![
            ("seq", PValue::Int(get_num(r, "seq").as_i64())),
            (
                "label",
                r.get("label").cloned().unwrap_or_else(|| PValue::str("")),
            ),
        ]),
    }
}

fn max_marker<'a>(accounting: &'a [PValue], field: &str) -> Option<&'a PValue> {
    let mut best: Option<&PValue> = None;
    for rec in accounting {
        if !has_key(rec, field) {
            continue;
        }
        let val = get_num(rec, field);
        match best {
            None => best = Some(rec),
            Some(b) if val.as_f64() > get_num(b, field).as_f64() => best = Some(rec),
            _ => {}
        }
    }
    best
}

fn max_marker_positive<'a>(accounting: &'a [PValue], field: &str) -> Option<&'a PValue> {
    let mut best: Option<&PValue> = None;
    for rec in accounting {
        if !has_key(rec, field) {
            continue;
        }
        let val = get_num(rec, field);
        if val.as_f64() <= 0.0 {
            continue;
        }
        match best {
            None => best = Some(rec),
            Some(b) if val.as_f64() > get_num(b, field).as_f64() => best = Some(rec),
            _ => {}
        }
    }
    best
}

fn max_num_of<'a>(iter: impl Iterator<Item = Num>) -> Option<Num> {
    let mut best: Option<Num> = None;
    for v in iter {
        match best {
            None => best = Some(v),
            Some(b) if v.as_f64() > b.as_f64() => best = Some(v),
            _ => {}
        }
    }
    best
}

pub fn analyze_measurement(doc: &PValue, source_path: Option<&str>) -> Result<PValue, LedgerError> {
    let meta = {
        let m = doc
            .get("meta")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        if m.as_obj().is_some() {
            m
        } else {
            PValue::obj(vec![])
        }
    };
    let parsed = {
        let p = doc
            .get("parsed")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        if p.as_obj().is_some() {
            p
        } else {
            PValue::obj(vec![])
        }
    };
    let raw_markers: Vec<PValue> = parsed
        .get("markers")
        .and_then(PValue::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    let raw_objects: Vec<PValue> = parsed
        .get("objects")
        .and_then(PValue::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    let mut markers: Vec<PValue> = raw_markers
        .into_iter()
        .filter(|m| m.as_obj().is_some())
        .collect();
    markers.sort_by(|a, b| {
        num_with_default(a.get("seq"), 0)
            .as_i64()
            .cmp(&num_with_default(b.get("seq"), 0).as_i64())
    });
    let objects = normalize_objects(&raw_objects);
    let rss_summary: Option<PValue> = parsed
        .get("rss_summary")
        .filter(|v| v.as_obj().is_some())
        .cloned();
    let cap_lines: Vec<PValue> = parsed
        .get("cap_lines")
        .and_then(PValue::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    let cap_summary = parse_cap_summary(&cap_lines);

    let mut obj_by_seq: BTreeMap<i64, Vec<&PValue>> = BTreeMap::new();
    for rec in &objects {
        obj_by_seq
            .entry(get_num(rec, "seq").as_i64())
            .or_default()
            .push(rec);
    }

    let mut accounting: Vec<PValue> = Vec::new();
    let mut prev: Option<PValue> = None;
    for raw in &markers {
        let label = if let Some(v) = raw.get("label") {
            py_str(v)
        } else {
            "".to_string()
        };
        let phase = classify_phase(&label);
        let mut rec = PValue::obj(vec![]);
        for key in MARKER_FIELDS {
            if *key == "phase" {
                rec.set("phase", PValue::str(phase));
            } else if let Some(v) = raw.get(key) {
                rec.set(key, v.clone());
            }
        }
        let seq = num_with_default(raw.get("seq"), 0).as_i64();
        rec.set("seq", PValue::Int(seq));
        rec.set("label", PValue::Str(label));
        if !has_key(&rec, "gc_live_bytes") && has_key(&rec, "gc_live_words") {
            let words = num_with_default(rec.get("gc_live_words"), 0).as_i64();
            rec.set("gc_live_bytes", PValue::Int(words * 8));
        }
        if !has_key(&rec, "gc_heap_bytes") && has_key(&rec, "gc_heap_words") {
            let words = num_with_default(rec.get("gc_heap_words"), 0).as_i64();
            rec.set("gc_heap_bytes", PValue::Int(words * 8));
        }
        let empty: Vec<&PValue> = Vec::new();
        let seq_objs = obj_by_seq.get(&seq).unwrap_or(&empty);
        rec.set("tracked_object_count", PValue::Int(seq_objs.len() as i64));
        let unique_bytes_sum: i64 = seq_objs
            .iter()
            .map(|o| num(o.get("unique_bytes")).as_i64())
            .sum();
        let tree_bytes_sum: i64 = seq_objs
            .iter()
            .map(|o| num(o.get("tree_bytes")).as_i64())
            .sum();
        rec.set("tracked_unique_bytes", PValue::Int(unique_bytes_sum));
        rec.set("tracked_tree_bytes", PValue::Int(tree_bytes_sum));

        let alloc = num(rec.get("gc_alloc_bytes"));
        let live = num(rec.get("gc_live_bytes"));
        let full = num_with_default(rec.get("gc_full_live_bytes"), -1);
        let rss = num(rec.get("rss_kb"));
        let cg = num(rec.get("cg_current_bytes"));
        if prev.is_none() {
            rec.set("alloc_delta_bytes", PValue::Int(0));
            rec.set("live_delta_bytes", PValue::Int(0));
            rec.set("full_live_delta_bytes", PValue::Null);
            rec.set("rss_delta_kb", PValue::Int(0));
            rec.set("cg_delta_bytes", PValue::Int(0));
            rec.set("retained_growth_bytes", PValue::Int(0));
            rec.set("released_bytes", PValue::Int(0));
            rec.set("representation_amplification", PValue::Null);
            rec.set("sharing_ratio_delta", PValue::Null);
        } else {
            let prev_rec = prev.as_ref().unwrap();
            let pa = num(prev_rec.get("gc_alloc_bytes"));
            let pl = num(prev_rec.get("gc_live_bytes"));
            let pf = num_with_default(prev_rec.get("gc_full_live_bytes"), -1);
            let pr = num(prev_rec.get("rss_kb"));
            let pc = num(prev_rec.get("cg_current_bytes"));
            rec.set("alloc_delta_bytes", alloc.sub(pa).to_pv());
            rec.set("live_delta_bytes", live.sub(pl).to_pv());
            let full_delta = if full.as_f64() >= 0.0 && pf.as_f64() >= 0.0 {
                full.sub(pf).to_pv()
            } else {
                PValue::Null
            };
            rec.set("full_live_delta_bytes", full_delta);
            rec.set("rss_delta_kb", rss.sub(pr).to_pv());
            rec.set("cg_delta_bytes", cg.sub(pc).to_pv());
            let growth = live.sub(pl);
            rec.set(
                "retained_growth_bytes",
                if growth.as_f64() > 0.0 {
                    growth.to_pv()
                } else {
                    PValue::Int(0)
                },
            );
            let released = pl.sub(live);
            rec.set(
                "released_bytes",
                if released.as_f64() > 0.0 {
                    released.to_pv()
                } else {
                    PValue::Int(0)
                },
            );
            rec.set(
                "representation_amplification",
                if pl.as_f64() > 0.0 {
                    ratio_nums(live, pl)
                } else {
                    PValue::Null
                },
            );
            let share_delta =
                if has_key(&rec, "sharing_ratio") && has_key(prev_rec, "sharing_ratio") {
                    let cur = num(rec.get("sharing_ratio")).as_f64();
                    let old = num(prev_rec.get("sharing_ratio")).as_f64();
                    PValue::Float(py_round(cur - old, 6))
                } else {
                    PValue::Null
                };
            rec.set("sharing_ratio_delta", share_delta);
        }
        accounting.push(rec.clone());
        prev = Some(rec);
    }

    // Phase aggregation.
    let mut by_phase: BTreeMap<String, Vec<&PValue>> = BTreeMap::new();
    for rec in &accounting {
        by_phase
            .entry(rec.get_str("phase").unwrap_or("").to_string())
            .or_default()
            .push(rec);
    }
    let mut phase_names: Vec<String> = PHASE_ORDER.iter().map(|s| s.to_string()).collect();
    for key in by_phase.keys() {
        if !PHASE_ORDER.contains(&key.as_str()) {
            phase_names.push(key.clone());
        }
    }
    let mut phases: Vec<PValue> = Vec::new();
    for phase in phase_names {
        let Some(recs) = by_phase.get(&phase) else {
            continue;
        };
        if recs.is_empty() {
            continue;
        }
        let first = recs[0];
        let last = recs[recs.len() - 1];
        let max_field = |name: &str| -> Num {
            let vals: Vec<Num> = recs
                .iter()
                .filter(|r| has_key(r, name))
                .map(|r| get_num(r, name))
                .collect();
            max_num_of(vals.into_iter()).unwrap_or(Num::Int(0))
        };
        let peak_marker = |name: &str| -> PValue {
            let mut best: Option<&PValue> = None;
            for r in recs {
                if !has_key(r, name) {
                    continue;
                }
                match best {
                    None => best = Some(r),
                    Some(b) if get_num(r, name).as_f64() > get_num(b, name).as_f64() => {
                        best = Some(r)
                    }
                    _ => {}
                }
            }
            marker_simple_ref(best)
        };
        let full_vals: Vec<Num> = recs
            .iter()
            .map(|r| num_with_default(r.get("gc_full_live_bytes"), -1))
            .filter(|v| v.as_f64() >= 0.0)
            .collect();
        let start_full = recs
            .iter()
            .map(|r| num_with_default(r.get("gc_full_live_bytes"), -1))
            .find(|v| v.as_f64() >= 0.0);
        let end_full = recs
            .iter()
            .rev()
            .map(|r| num_with_default(r.get("gc_full_live_bytes"), -1))
            .find(|v| v.as_f64() >= 0.0);
        let alloc_delta = num(last.get("gc_alloc_bytes")).sub(num(first.get("gc_alloc_bytes")));
        let start_live = num(first.get("gc_live_bytes"));
        let end_live = num(last.get("gc_live_bytes"));
        let peak_live =
            max_num_of(recs.iter().map(|r| num(r.get("gc_live_bytes")))).unwrap_or(Num::Int(0));
        let peak_full = max_num_of(full_vals.iter().copied());
        let peak_rss = max_num_of(recs.iter().map(|r| num(r.get("rss_kb")))).unwrap_or(Num::Int(0));
        let peak_cg =
            max_num_of(recs.iter().map(|r| num(r.get("cg_current_bytes")))).unwrap_or(Num::Int(0));
        phases.push(PValue::obj(vec![
            ("phase", PValue::Str(phase)),
            ("marker_count", PValue::Int(recs.len() as i64)),
            ("first_seq", PValue::Int(get_num(first, "seq").as_i64())),
            ("last_seq", PValue::Int(get_num(last, "seq").as_i64())),
            (
                "first_label",
                first
                    .get("label")
                    .cloned()
                    .unwrap_or_else(|| PValue::str("")),
            ),
            (
                "last_label",
                last.get("label")
                    .cloned()
                    .unwrap_or_else(|| PValue::str("")),
            ),
            ("start_wall_s", num(first.get("wall_s")).to_pv()),
            ("end_wall_s", num(last.get("wall_s")).to_pv()),
            (
                "wall_delta_s",
                PValue::Float(py_round(
                    num(last.get("wall_s")).as_f64() - num(first.get("wall_s")).as_f64(),
                    6,
                )),
            ),
            ("alloc_delta_bytes", alloc_delta.to_pv()),
            ("start_live_bytes", start_live.to_pv()),
            ("end_live_bytes", end_live.to_pv()),
            ("peak_live_bytes", peak_live.to_pv()),
            ("peak_live_marker", peak_marker("gc_live_bytes")),
            (
                "start_full_live_bytes",
                start_full.map(|v| v.to_pv()).unwrap_or(PValue::Null),
            ),
            (
                "end_full_live_bytes",
                end_full.map(|v| v.to_pv()).unwrap_or(PValue::Null),
            ),
            (
                "peak_full_live_bytes",
                peak_full.map(|v| v.to_pv()).unwrap_or(PValue::Null),
            ),
            ("peak_full_live_marker", peak_marker("gc_full_live_bytes")),
            (
                "live_state_amplification",
                if start_live.as_f64() > 0.0 {
                    ratio_nums(end_live, start_live)
                } else {
                    PValue::Null
                },
            ),
            ("peak_rss_kb", peak_rss.to_pv()),
            ("peak_cgroup_current_bytes", peak_cg.to_pv()),
            ("max_unique_nodes", max_field("unique_nodes").to_pv()),
            ("max_total_nodes", max_field("total_nodes").to_pv()),
            (
                "max_unique_node_bytes",
                max_field("unique_node_bytes").to_pv(),
            ),
            ("max_tree_node_bytes", max_field("tree_node_bytes").to_pv()),
            ("max_sharing_ratio", max_field("sharing_ratio").to_pv()),
            (
                "max_byte_sharing_ratio",
                max_field("byte_sharing_ratio").to_pv(),
            ),
            ("max_term_depth", max_field("max_term_depth").to_pv()),
            ("max_asl_count", max_field("asl_count").to_pv()),
            ("max_goal_tree_bytes", max_field("goal_tree_bytes").to_pv()),
            (
                "max_asl_total_tree_bytes",
                max_field("asl_total_tree_bytes").to_pv(),
            ),
            (
                "max_asl_max_tree_bytes",
                max_field("asl_max_tree_bytes").to_pv(),
            ),
            (
                "max_largest_asl_term_tree_bytes",
                max_field("largest_asl_term_tree_bytes").to_pv(),
            ),
            (
                "max_thm_max_tree_bytes",
                max_field("thm_max_tree_bytes").to_pv(),
            ),
        ]));
    }

    // Bytes / peak accounting.
    let peak_live_marker = max_marker(&accounting, "gc_live_bytes");
    let peak_full_marker = max_marker(&accounting, "gc_full_live_bytes");
    let peak_rss_marker = max_marker(&accounting, "rss_kb");
    let peak_cg_marker = max_marker(&accounting, "cg_current_bytes");
    let peak_unique_marker = max_marker(&accounting, "unique_node_bytes");
    let peak_tree_marker = max_marker(&accounting, "tree_node_bytes");
    let peak_asl_marker = max_marker(&accounting, "asl_max_tree_bytes");
    let first = accounting.first();
    let last = accounting.last();
    let full_live_vals: Vec<Num> = accounting
        .iter()
        .map(|r| num_with_default(r.get("gc_full_live_bytes"), -1))
        .filter(|v| v.as_f64() >= 0.0)
        .collect();
    let peak_live_val =
        max_num_of(accounting.iter().map(|r| num(r.get("gc_live_bytes")))).unwrap_or(Num::Int(0));
    let peak_full_val = max_num_of(full_live_vals.iter().copied());
    let peak_live_effective = peak_full_val.unwrap_or(peak_live_val);
    let alloc_start = first
        .map(|f| num(f.get("gc_alloc_bytes")))
        .unwrap_or(Num::Int(0));
    let alloc_end = last
        .map(|l| num(l.get("gc_alloc_bytes")))
        .unwrap_or(Num::Int(0));
    let retained_growth = accounting
        .iter()
        .map(|r| num(r.get("retained_growth_bytes")).as_f64())
        .sum::<f64>();
    let released_sum = accounting
        .iter()
        .map(|r| num(r.get("released_bytes")).as_f64())
        .sum::<f64>();
    // The sums above are over integer marker fields in practice; preserve exact
    // integers when all inputs are integers.
    let sum_num_preserving = |field: &str| -> Num {
        let mut acc = Num::Int(0);
        for r in &accounting {
            acc = acc.add(num(r.get(field)));
        }
        acc
    };
    let retained_growth = sum_num_preserving("retained_growth_bytes");
    let released_sum = sum_num_preserving("released_bytes");
    let _ = (retained_growth, released_sum);
    // keep exact variables used below
    let retained_growth_num = retained_growth;
    let released_sum_num = released_sum;

    // Amplification boundaries.
    let mut boundaries: Vec<PValue> = Vec::new();
    let mut prev_rec: Option<&PValue> = None;
    for r in &accounting {
        if let Some(prev_r) = prev_rec {
            let amp = get_num(r, "representation_amplification");
            let amp_f = if truthy(
                r.get("representation_amplification")
                    .unwrap_or(&PValue::Null),
            ) {
                amp.as_f64()
            } else {
                0.0
            };
            if amp_f > 0.0 || get_num(r, "alloc_delta_bytes").as_f64() > 0.0 {
                let tree_before = num(prev_r.get("tree_node_bytes"));
                let tree_after = num(r.get("tree_node_bytes"));
                boundaries.push(PValue::obj(vec![
                    ("from_seq", PValue::Int(get_num(prev_r, "seq").as_i64())),
                    (
                        "from_label",
                        prev_r
                            .get("label")
                            .cloned()
                            .unwrap_or_else(|| PValue::str("")),
                    ),
                    ("to_seq", PValue::Int(get_num(r, "seq").as_i64())),
                    (
                        "to_label",
                        r.get("label").cloned().unwrap_or_else(|| PValue::str("")),
                    ),
                    ("phase", r.get("phase").cloned().unwrap_or(PValue::Null)),
                    (
                        "live_before_bytes",
                        num(prev_r.get("gc_live_bytes")).to_pv(),
                    ),
                    ("live_after_bytes", num(r.get("gc_live_bytes")).to_pv()),
                    (
                        "representation_amplification",
                        r.get("representation_amplification")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    ("alloc_delta_bytes", num(r.get("alloc_delta_bytes")).to_pv()),
                    (
                        "sharing_ratio_delta",
                        r.get("sharing_ratio_delta")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    ("tree_bytes_before", tree_before.to_pv()),
                    ("tree_bytes_after", tree_after.to_pv()),
                    (
                        "tree_amplification",
                        if tree_before.as_f64() > 0.0 {
                            ratio_nums(tree_after, tree_before)
                        } else {
                            PValue::Null
                        },
                    ),
                ]));
            }
        }
        prev_rec = Some(r);
    }
    let mut top_amp: Vec<&PValue> = boundaries
        .iter()
        .filter(|b| {
            b.get("representation_amplification")
                .map(|v| !v.is_null())
                .unwrap_or(false)
        })
        .collect();
    top_amp.sort_by(|a, b| {
        let ka = (
            get_num(a, "representation_amplification").as_f64(),
            get_num(a, "alloc_delta_bytes").as_f64(),
        );
        let kb = (
            get_num(b, "representation_amplification").as_f64(),
            get_num(b, "alloc_delta_bytes").as_f64(),
        );
        kb.partial_cmp(&ka).unwrap_or(std::cmp::Ordering::Equal)
    });
    let top_amp: Vec<PValue> = top_amp.into_iter().take(8).cloned().collect();
    let mut top_alloc: Vec<&PValue> = boundaries.iter().collect();
    top_alloc.sort_by(|a, b| {
        let ka = get_num(a, "alloc_delta_bytes").as_f64();
        let kb = get_num(b, "alloc_delta_bytes").as_f64();
        kb.partial_cmp(&ka).unwrap_or(std::cmp::Ordering::Equal)
    });
    let top_alloc: Vec<PValue> = top_alloc.into_iter().take(8).cloned().collect();
    let mut top_share: Vec<&PValue> = boundaries
        .iter()
        .filter(|b| {
            b.get("sharing_ratio_delta")
                .map(|v| !v.is_null())
                .unwrap_or(false)
        })
        .collect();
    top_share.sort_by(|a, b| {
        let ka = get_num(a, "sharing_ratio_delta").as_f64().abs();
        let kb = get_num(b, "sharing_ratio_delta").as_f64().abs();
        kb.partial_cmp(&ka).unwrap_or(std::cmp::Ordering::Equal)
    });
    let top_share: Vec<PValue> = top_share.into_iter().take(8).cloned().collect();

    // Object lifecycle.
    type ObjKey = (String, i64, String);
    let mut obj_life: BTreeMap<ObjKey, PValue> = BTreeMap::new();
    let mut seqs_present: BTreeMap<ObjKey, Vec<i64>> = BTreeMap::new();
    for rec in &objects {
        let role = rec.get("role").map(py_str).unwrap_or_else(|| "None".into());
        let idx = get_num(rec, "idx").as_i64();
        let hash = rec.get("hash").map(py_str).unwrap_or_else(|| "None".into());
        let key = (role.clone(), idx, hash.clone());
        let seq = get_num(rec, "seq").as_i64();
        let label = rec.get("label").map(py_str).unwrap_or_else(|| "".into());
        let tree_nodes = get_num(rec, "tree_nodes").as_i64();
        let tree_bytes = get_num(rec, "tree_bytes").as_i64();
        let unique_nodes = get_num(rec, "unique_nodes").as_i64();
        let unique_bytes = get_num(rec, "unique_bytes").as_i64();
        let depth = get_num(rec, "depth").as_i64();
        let dep_edges = get_num(rec, "dep_edges").as_i64();
        let entry = obj_life.entry(key.clone()).or_insert_with(|| {
            PValue::obj(vec![
                ("object_id", PValue::Str(format!("{role}:{idx}:{hash}"))),
                ("role", PValue::Str(role.clone())),
                ("idx", PValue::Int(idx)),
                ("hash", PValue::Str(hash.clone())),
                (
                    "provenance",
                    PValue::obj(vec![
                        ("first_label", PValue::Str(label.clone())),
                        ("first_seq", PValue::Int(seq)),
                        ("role", PValue::Str(role.clone())),
                    ]),
                ),
                ("creation_seq", PValue::Int(seq)),
                ("creation_label", PValue::Str(label.clone())),
                ("last_seen_seq", PValue::Int(seq)),
                ("last_seen_label", PValue::Str(label.clone())),
                ("seen_markers", PValue::Int(0)),
                ("peak_tree_nodes", PValue::Int(tree_nodes)),
                ("peak_tree_bytes", PValue::Int(tree_bytes)),
                ("peak_unique_nodes", PValue::Int(unique_nodes)),
                ("peak_unique_bytes", PValue::Int(unique_bytes)),
                ("peak_depth", PValue::Int(depth)),
                ("peak_dep_edges", PValue::Int(dep_edges)),
                (
                    "dependencies",
                    PValue::obj(vec![
                        ("dep_edges_peak", PValue::Int(dep_edges)),
                        ("unique_nodes_peak", PValue::Int(unique_nodes)),
                    ]),
                ),
            ])
        });
        seqs_present.entry(key).or_default().push(seq);
        entry.set("last_seen_seq", PValue::Int(seq));
        entry.set("last_seen_label", PValue::Str(label));
        let seen = get_num(entry, "seen_markers").as_i64() + 1;
        entry.set("seen_markers", PValue::Int(seen));
        for (field, value) in [
            ("peak_tree_nodes", tree_nodes),
            ("peak_tree_bytes", tree_bytes),
            ("peak_unique_nodes", unique_nodes),
            ("peak_unique_bytes", unique_bytes),
            ("peak_depth", depth),
            ("peak_dep_edges", dep_edges),
        ] {
            let current = get_num(entry, field).as_i64();
            if value > current {
                entry.set(field, PValue::Int(value));
            }
        }
        let peak_dep = get_num(entry, "peak_dep_edges").as_i64();
        let peak_unique = get_num(entry, "peak_unique_nodes").as_i64();
        if let Some(deps) = entry.get_mut("dependencies") {
            deps.set("dep_edges_peak", PValue::Int(peak_dep));
            deps.set("unique_nodes_peak", PValue::Int(peak_unique));
        }
    }
    let final_seq: Option<i64> = last.map(|l| get_num(l, "seq").as_i64());
    for (key, entry) in obj_life.iter_mut() {
        let seqs_raw = seqs_present.get(key).cloned().unwrap_or_default();
        let mut seqs: Vec<i64> = seqs_raw;
        seqs.sort();
        seqs.dedup();
        let mut gaps = 0i64;
        for pair in seqs.windows(2) {
            if pair[1] - pair[0] > 1 {
                gaps += 1;
            }
        }
        let creation_seq = get_num(entry, "creation_seq").as_i64();
        let last_seen_seq = get_num(entry, "last_seen_seq").as_i64();
        entry.set(
            "seen_seq_min",
            PValue::Int(seqs.first().copied().unwrap_or(creation_seq)),
        );
        entry.set(
            "seen_seq_max",
            PValue::Int(seqs.last().copied().unwrap_or(last_seen_seq)),
        );
        let retained = final_seq.map(|f| last_seen_seq == f).unwrap_or(false);
        let reclaimed = final_seq.map(|f| last_seen_seq < f).unwrap_or(false);
        entry.set(
            "retention",
            PValue::obj(vec![
                ("first_seen_seq", PValue::Int(creation_seq)),
                ("final_use_seq", PValue::Int(last_seen_seq)),
                ("retained_at_end", PValue::Bool(retained)),
                ("reclaimed_before_end", PValue::Bool(reclaimed)),
                ("reappearance_gaps", PValue::Int(gaps)),
            ]),
        );
    }
    let mut object_list: Vec<PValue> = obj_life.into_values().collect();
    object_list.sort_by(|a, b| {
        let ka = (
            get_num(a, "creation_seq").as_i64(),
            a.get("role").map(py_str).unwrap_or_default(),
            get_num(a, "idx").as_i64(),
            a.get("hash").map(py_str).unwrap_or_default(),
        );
        let kb = (
            get_num(b, "creation_seq").as_i64(),
            b.get("role").map(py_str).unwrap_or_default(),
            get_num(b, "idx").as_i64(),
            b.get("hash").map(py_str).unwrap_or_default(),
        );
        ka.cmp(&kb)
    });
    let retained_objects: Vec<&PValue> = object_list
        .iter()
        .filter(|o| {
            o.get("retention")
                .and_then(|r| r.get("retained_at_end"))
                .and_then(PValue::as_bool)
                == Some(true)
        })
        .collect();
    let reclaimed_objects: Vec<&PValue> = object_list
        .iter()
        .filter(|o| {
            o.get("retention")
                .and_then(|r| r.get("reclaimed_before_end"))
                .and_then(PValue::as_bool)
                == Some(true)
        })
        .collect();
    let mut top_objects_ref: Vec<&PValue> = object_list.iter().collect();
    top_objects_ref.sort_by(|a, b| {
        let ka = (
            get_num(a, "peak_unique_bytes").as_f64(),
            get_num(a, "peak_tree_bytes").as_f64(),
        );
        let kb = (
            get_num(b, "peak_unique_bytes").as_f64(),
            get_num(b, "peak_tree_bytes").as_f64(),
        );
        kb.partial_cmp(&ka).unwrap_or(std::cmp::Ordering::Equal)
    });
    let top_objects: Vec<PValue> = top_objects_ref.into_iter().take(12).cloned().collect();

    // Memory per relationship.
    let mut memory_per_relationship: Vec<PValue> = Vec::new();
    for r in &accounting {
        let asl = std::cmp::max(1, num(r.get("asl_count")).as_i64());
        let tracked_n = std::cmp::max(1, num(r.get("tracked_object_count")).as_i64());
        let live_bytes = num(r.get("gc_live_bytes"));
        memory_per_relationship.push(PValue::obj(vec![
            ("seq", PValue::Int(get_num(r, "seq").as_i64())),
            (
                "label",
                r.get("label").cloned().unwrap_or_else(|| PValue::str("")),
            ),
            ("phase", r.get("phase").cloned().unwrap_or(PValue::Null)),
            ("asl_count", PValue::Int(num(r.get("asl_count")).as_i64())),
            ("live_bytes", live_bytes.to_pv()),
            (
                "live_bytes_per_assumption",
                PValue::Int((live_bytes.as_f64() / asl as f64) as i64),
            ),
            (
                "term_unique_bytes_per_assumption",
                PValue::Int((num(r.get("unique_node_bytes")).as_f64() / asl as f64) as i64),
            ),
            (
                "asl_tree_bytes_per_assumption",
                PValue::Int((num(r.get("asl_total_tree_bytes")).as_f64() / asl as f64) as i64),
            ),
            (
                "tracked_unique_bytes_per_object",
                PValue::Int(
                    (num(r.get("tracked_unique_bytes")).as_f64() / tracked_n as f64) as i64,
                ),
            ),
            (
                "largest_asl_term_unique_bytes",
                num(r.get("largest_asl_term_unique_bytes")).to_pv(),
            ),
            (
                "thm_max_unique_bytes",
                num(r.get("thm_max_unique_bytes")).to_pv(),
            ),
        ]));
    }
    let peak_rel: PValue = {
        let mut best: Option<&PValue> = None;
        for rec in &memory_per_relationship {
            match best {
                None => best = Some(rec),
                Some(b) => {
                    let ka = (
                        get_num(rec, "live_bytes_per_assumption").as_i64(),
                        get_num(rec, "largest_asl_term_unique_bytes").as_f64(),
                    );
                    let kb = (
                        get_num(b, "live_bytes_per_assumption").as_i64(),
                        get_num(b, "largest_asl_term_unique_bytes").as_f64(),
                    );
                    if ka > kb {
                        best = Some(rec);
                    }
                }
            }
        }
        best.cloned().unwrap_or(PValue::Null)
    };
    let _ = &memory_per_relationship;

    // Hotspot detection.
    let max_jump_live: Option<&PValue> = {
        let mut best: Option<&PValue> = None;
        for r in &accounting {
            let v = get_num(r, "live_delta_bytes").as_f64();
            match best {
                None => best = Some(r),
                Some(b) if v > get_num(b, "live_delta_bytes").as_f64() => best = Some(r),
                _ => {}
            }
        }
        best
    };
    let max_jump_alloc: Option<&PValue> = {
        let mut best: Option<&PValue> = None;
        for r in &accounting {
            let v = get_num(r, "alloc_delta_bytes").as_f64();
            match best {
                None => best = Some(r),
                Some(b) if v > get_num(b, "alloc_delta_bytes").as_f64() => best = Some(r),
                _ => {}
            }
        }
        best
    };
    let max_jump_full: Option<&PValue> = {
        let mut best: Option<&PValue> = None;
        for r in &accounting {
            if r.get("full_live_delta_bytes")
                .map(|v| v.is_null())
                .unwrap_or(true)
            {
                continue;
            }
            let v = get_num(r, "full_live_delta_bytes").as_f64();
            match best {
                None => best = Some(r),
                Some(b) if v > get_num(b, "full_live_delta_bytes").as_f64() => best = Some(r),
                _ => {}
            }
        }
        best
    };
    let max_share_jump: Option<&PValue> = {
        let mut best: Option<&PValue> = None;
        for r in &accounting {
            if r.get("sharing_ratio_delta")
                .map(|v| v.is_null())
                .unwrap_or(true)
            {
                continue;
            }
            let v = get_num(r, "sharing_ratio_delta").as_f64().abs();
            match best {
                None => best = Some(r),
                Some(b) if v > get_num(b, "sharing_ratio_delta").as_f64().abs() => best = Some(r),
                _ => {}
            }
        }
        best
    };
    let max_share_increase: Option<&PValue> = {
        let mut best: Option<&PValue> = None;
        for r in &accounting {
            if r.get("sharing_ratio_delta")
                .map(|v| v.is_null())
                .unwrap_or(true)
            {
                continue;
            }
            let v = get_num(r, "sharing_ratio_delta").as_f64();
            match best {
                None => best = Some(r),
                Some(b) if v > get_num(b, "sharing_ratio_delta").as_f64() => best = Some(r),
                _ => {}
            }
        }
        best
    };
    let rss_max_bytes: PValue = rss_summary
        .as_ref()
        .and_then(|s| s.get("max_bytes").cloned())
        .unwrap_or(PValue::Null);
    let rss_max_peak_bytes: PValue = rss_summary
        .as_ref()
        .and_then(|s| s.get("max_peak_bytes").cloned())
        .unwrap_or(PValue::Null);
    let last_marker_cg = last
        .map(|l| num(l.get("cg_current_bytes")))
        .unwrap_or(Num::Int(0));
    let last_marker_rss_kb = last.map(|l| num(l.get("rss_kb"))).unwrap_or(Num::Int(0));
    let mut cgroup_peak: Option<i64> = None;
    match &rss_max_peak_bytes {
        PValue::Int(i) => cgroup_peak = Some(*i),
        PValue::UInt(u) => cgroup_peak = Some(*u as i64),
        PValue::Float(f) => cgroup_peak = Some(*f as i64),
        _ => {}
    }
    if let Some(PValue::Int(v)) = cap_summary.get("memory.peak_bytes") {
        cgroup_peak = Some(std::cmp::max(cgroup_peak.unwrap_or(0), *v));
    }
    let after_last_growth: i64 = if !rss_max_bytes.is_null() && last.is_some() {
        std::cmp::max(
            0,
            num(Some(&rss_max_bytes)).as_i64() - last_marker_cg.as_i64(),
        )
    } else {
        0
    };
    let labels: Vec<String> = accounting
        .iter()
        .map(|r| r.get("label").map(py_str).unwrap_or_default())
        .collect();
    let has_force_atom_prove = labels.iter().any(|l| l.contains("force_atom:prove"));
    let last_label = last
        .map(|l| l.get("label").map(py_str).unwrap_or_default())
        .unwrap_or_default();
    let arithmetic_hotspot = has_force_atom_prove
        || ["prove", "cert", "arith", "force_atom", "solve_residual"]
            .iter()
            .any(|k| last_label.contains(k));
    let max_alloc_jump_bytes = max_jump_alloc
        .map(|r| get_num(r, "alloc_delta_bytes").as_f64())
        .unwrap_or(0.0);
    let (mechanism, mechanism_detail) = if (after_last_growth >= 1_000_000_000
        || max_alloc_jump_bytes >= 1_000_000_000.0)
        && arithmetic_hotspot
    {
        (
            "one_arithmetic_call_allocates_gigabytes",
            "Growth after the last marker (or between markers) is >= 1 GB in the bridge final-justification / arithmetic decision-procedure region; the trace markers localise it to prove(mk_imps ths goal, INT_ARITH_TAC) inside fwd_try_force_atom.",
        )
    } else if max_share_increase
        .map(|r| get_num(r, "sharing_ratio_delta").as_f64() >= 2.0)
        .unwrap_or(false)
    {
        (
            "sharing_ratio_explosion_at_rewrite",
            "A single rewrite/normalisation boundary changes sharing ratio by >= 2.0.",
        )
    } else if max_jump_full
        .map(|r| get_num(r, "full_live_delta_bytes").as_f64() > 0.0)
        .unwrap_or(false)
    {
        (
            "smooth_live_growth_from_retained_state",
            "Full-GC live heap grows smoothly across instruction/tactic prefixes without a single gigabyte arithmetic call.",
        )
    } else {
        (
            "mixed_or_insufficient_evidence",
            "Measurements do not satisfy a single dominant mechanism threshold.",
        )
    };

    // Rust / boundary representation metrics.
    let phase_answer = meta.get("phase_answer").filter(|v| v.as_obj().is_some());
    let pinned = meta.get("pinned_answer").filter(|v| v.as_obj().is_some());
    let mut rust_boundary = PValue::obj(vec![
        (
            "emitter_sha256",
            meta.get("emitter_sha256").cloned().unwrap_or(PValue::Null),
        ),
        (
            "emitter_wall_s",
            phase_answer
                .map(|p| num(p.get("wall_s")).to_pv())
                .unwrap_or(PValue::Null),
        ),
        (
            "emitter_peak_rss_kb",
            phase_answer
                .map(|p| num(p.get("child_peak_rss_kb")).to_pv())
                .unwrap_or(PValue::Null),
        ),
        (
            "phase_answer_bytes",
            phase_answer
                .map(|p| num(p.get("bytes")).to_pv())
                .unwrap_or(PValue::Null),
        ),
        (
            "phase_answer_sha256",
            phase_answer
                .and_then(|p| p.get("sha256"))
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "pinned_answer_bytes",
            pinned
                .map(|p| num(p.get("bytes")).to_pv())
                .unwrap_or(PValue::Null),
        ),
        (
            "pinned_answer_sha256",
            pinned
                .and_then(|p| p.get("sha256"))
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "phase_minus_pinned_bytes",
            if let (Some(pa), Some(pn)) = (phase_answer, pinned) {
                num(pa.get("bytes")).sub(num(pn.get("bytes"))).to_pv()
            } else {
                PValue::Null
            },
        ),
        (
            "object_bytes",
            if has_key(&meta, "object_bytes") {
                num(meta.get("object_bytes")).to_pv()
            } else {
                PValue::Null
            },
        ),
        (
            "query_bytes",
            if has_key(&meta, "query_bytes") {
                num(meta.get("query_bytes")).to_pv()
            } else {
                PValue::Null
            },
        ),
        (
            "allocation_profiler",
            meta.get("rust_allocation_profiler")
                .cloned()
                .unwrap_or_else(|| PValue::str("unavailable-not-probed")),
        ),
    ]);
    let phase_bytes_truthy = truthy(
        rust_boundary
            .get("phase_answer_bytes")
            .unwrap_or(&PValue::Null),
    );
    let object_bytes_truthy = truthy(rust_boundary.get("object_bytes").unwrap_or(&PValue::Null));
    let query_bytes_truthy = truthy(rust_boundary.get("query_bytes").unwrap_or(&PValue::Null));
    if phase_bytes_truthy && object_bytes_truthy {
        let a = rust_boundary
            .get("phase_answer_bytes")
            .cloned()
            .unwrap_or(PValue::Null);
        let b = rust_boundary
            .get("object_bytes")
            .cloned()
            .unwrap_or(PValue::Null);
        rust_boundary.set("phase_answer_to_object_ratio", ratio_pv(Some(&a), Some(&b)));
    }
    if phase_bytes_truthy && query_bytes_truthy {
        let a = rust_boundary
            .get("phase_answer_bytes")
            .cloned()
            .unwrap_or(PValue::Null);
        let b = rust_boundary
            .get("query_bytes")
            .cloned()
            .unwrap_or(PValue::Null);
        rust_boundary.set("phase_answer_to_query_ratio", ratio_pv(Some(&a), Some(&b)));
    }

    // Scaling hooks.
    let limbs = meta
        .get("options")
        .and_then(|o| o.get("limb_width"))
        .cloned()
        .unwrap_or(PValue::Null);
    let marker_refs: Vec<&PValue> = markers.iter().collect();
    let instr = instruction_count(&meta, &marker_refs);
    let peak_rels = accounting
        .iter()
        .map(|r| num(r.get("asl_count")).as_i64())
        .max()
        .unwrap_or(0);
    let limbs_num = if limbs.is_null() {
        None
    } else {
        Some(num(Some(&limbs)))
    };
    let scaling = PValue::obj(vec![
        ("limb_width", limbs.clone()),
        (
            "instruction_count",
            instr.map(PValue::Int).unwrap_or(PValue::Null),
        ),
        ("max_relationships", PValue::Int(peak_rels)),
        ("peak_live_bytes", peak_live_effective.to_pv()),
        (
            "peak_rss_kb",
            peak_rss_marker
                .map(|m| num(m.get("rss_kb")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        (
            "peak_cgroup_bytes",
            cgroup_peak.map(PValue::Int).unwrap_or(PValue::Null),
        ),
        (
            "peak_unique_nodes",
            peak_unique_marker
                .map(|m| num(m.get("unique_nodes")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        (
            "peak_total_nodes",
            peak_unique_marker
                .map(|m| num(m.get("total_nodes")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        (
            "peak_sharing_ratio",
            peak_unique_marker
                .map(|m| num(m.get("sharing_ratio")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        (
            "peak_live_bytes_per_instruction",
            match instr {
                Some(i) if i != 0 => ratio_nums(peak_live_effective, Num::Int(i)),
                _ => PValue::Null,
            },
        ),
        (
            "peak_live_bytes_per_limb",
            match limbs_num {
                Some(l) if l.as_f64() != 0.0 => ratio_nums(peak_live_effective, l),
                _ => PValue::Null,
            },
        ),
        (
            "allocated_bytes_per_instruction",
            match instr {
                Some(i) if i != 0 => ratio_nums(alloc_end.sub(alloc_start), Num::Int(i)),
                _ => PValue::Null,
            },
        ),
        (
            "peak_live_bytes_per_relationship",
            if peak_rels != 0 {
                ratio_nums(peak_live_effective, Num::Int(peak_rels))
            } else {
                PValue::Null
            },
        ),
    ]);

    let run_obj = meta.get("run").filter(|v| v.as_obj().is_some());
    let phase_answer_prov = phase_answer
        .map(|p| {
            PValue::obj(vec![
                ("sha256", p.get("sha256").cloned().unwrap_or(PValue::Null)),
                ("bytes", p.get("bytes").cloned().unwrap_or(PValue::Null)),
                ("wall_s", p.get("wall_s").cloned().unwrap_or(PValue::Null)),
                (
                    "child_peak_rss_kb",
                    p.get("child_peak_rss_kb").cloned().unwrap_or(PValue::Null),
                ),
            ])
        })
        .unwrap_or(PValue::Null);
    let options_obj = meta
        .get("options")
        .filter(|v| v.as_obj().is_some())
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let max_accounting_num = |field: &str, default: Num| -> Num {
        max_num_of(accounting.iter().map(|r| num(r.get(field)))).unwrap_or(default)
    };
    let post_ratio = if last_marker_cg.as_f64() > 0.0 && !rss_max_bytes.is_null() {
        ratio_nums(num(Some(&rss_max_bytes)), last_marker_cg)
    } else {
        PValue::Null
    };
    let alloc_delta = alloc_end.sub(alloc_start);
    let allocated_in_run = if alloc_delta.as_f64() > 0.0 {
        alloc_delta.to_pv()
    } else {
        PValue::Int(0)
    };
    let boundary_num = |m: Option<&PValue>, field: &str, key: &str| -> PValue {
        match m {
            None => PValue::Null,
            Some(r) => PValue::obj(vec![
                ("seq", PValue::Int(get_num(r, "seq").as_i64())),
                (
                    "label",
                    r.get("label").cloned().unwrap_or_else(|| PValue::str("")),
                ),
                (key, r.get(field).cloned().unwrap_or(PValue::Null)),
            ]),
        }
    };
    let last_marker_obj = marker_simple_ref(last);
    let bytes_accounting = PValue::obj(vec![
        ("cumulative_alloc_bytes_start", alloc_start.to_pv()),
        ("cumulative_alloc_bytes_end", alloc_end.to_pv()),
        ("allocated_in_run_bytes", allocated_in_run),
        ("retained_growth_bytes_sum", retained_growth_num.to_pv()),
        ("released_bytes_sum", released_sum_num.to_pv()),
        ("peak_live_bytes_quick", peak_live_val.to_pv()),
        (
            "peak_live_bytes_full_gc",
            peak_full_val.map(|v| v.to_pv()).unwrap_or(PValue::Null),
        ),
        ("peak_live_bytes", peak_live_effective.to_pv()),
        ("peak_live_marker", marker_simple_ref(peak_live_marker)),
        ("peak_full_gc_marker", marker_simple_ref(peak_full_marker)),
        (
            "peak_rss_kb",
            peak_rss_marker
                .map(|m| num(m.get("rss_kb")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        ("peak_rss_marker", marker_simple_ref(peak_rss_marker)),
        (
            "peak_pss_kb",
            max_accounting_num("pss_kb", Num::Int(0)).to_pv(),
        ),
        (
            "peak_vmsize_kb",
            max_accounting_num("vmsize_kb", Num::Int(0)).to_pv(),
        ),
        (
            "peak_cgroup_current_bytes",
            peak_cg_marker
                .map(|m| num(m.get("cg_current_bytes")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        ("peak_cgroup_marker", marker_simple_ref(peak_cg_marker)),
        (
            "cgroup_peak_bytes",
            cgroup_peak.map(PValue::Int).unwrap_or(PValue::Null),
        ),
        ("cgroup_cap", cap_summary.clone()),
        (
            "rss_log_summary",
            rss_summary.clone().unwrap_or(PValue::Null),
        ),
        (
            "last_marker_gc_live_bytes",
            last.map(|l| num(l.get("gc_live_bytes")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        ("last_marker_cgroup_bytes", last_marker_cg.to_pv()),
        ("last_marker_rss_kb", last_marker_rss_kb.to_pv()),
        (
            "post_last_marker_unmeasured_growth_bytes",
            PValue::Int(after_last_growth),
        ),
        ("post_last_marker_unmeasured_growth_ratio", post_ratio),
        (
            "non_root_retained_live_bytes_peak",
            max_accounting_num("unaccounted_live_bytes", Num::Int(0)).to_pv(),
        ),
        (
            "term_live_ratio_peak",
            max_accounting_num("term_live_ratio", Num::Int(0)).to_pv(),
        ),
        (
            "term_live_ratio_at_peak_live",
            peak_live_marker
                .and_then(|m| m.get("term_live_ratio"))
                .cloned()
                .unwrap_or(PValue::Null),
        ),
    ]);

    let hotspot = PValue::obj(vec![
        ("mechanism", PValue::str(mechanism)),
        ("detail", PValue::str(mechanism_detail)),
        ("last_marker", last_marker_obj),
        (
            "max_live_jump_marker",
            boundary_num(max_jump_live, "live_delta_bytes", "delta_bytes"),
        ),
        (
            "max_full_live_jump_marker",
            boundary_num(max_jump_full, "full_live_delta_bytes", "delta_bytes"),
        ),
        (
            "max_alloc_jump_marker",
            boundary_num(max_jump_alloc, "alloc_delta_bytes", "delta_bytes"),
        ),
        (
            "max_sharing_jump_marker",
            boundary_num(max_share_jump, "sharing_ratio_delta", "delta"),
        ),
        (
            "max_sharing_increase_marker",
            boundary_num(max_share_increase, "sharing_ratio_delta", "delta"),
        ),
        (
            "has_force_atom_prove_marker",
            PValue::Bool(has_force_atom_prove),
        ),
        ("rss_max_bytes", rss_max_bytes.clone()),
        ("rss_max_peak_bytes", rss_max_peak_bytes.clone()),
        (
            "cgroup_peak_bytes",
            cgroup_peak.map(PValue::Int).unwrap_or(PValue::Null),
        ),
        (
            "cgroup_events_oom",
            cap_summary
                .get("memory.events.oom")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "cgroup_events_oom_kill",
            cap_summary
                .get("memory.events.oom_kill")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "post_last_marker_unmeasured_growth_bytes",
            PValue::Int(after_last_growth),
        ),
        (
            "rss_tail_slope_mib_per_s",
            rss_summary
                .as_ref()
                .and_then(|s| s.get("tail_slope_mib_per_s"))
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "trace_tail_labels",
            PValue::Arr(
                labels
                    .iter()
                    .skip(labels.len().saturating_sub(12))
                    .map(|l| PValue::Str(l.clone()))
                    .collect(),
            ),
        ),
    ]);

    let amplification = PValue::obj(vec![
        ("top_live_amplification_boundaries", PValue::Arr(top_amp)),
        ("top_allocation_boundaries", PValue::Arr(top_alloc)),
        ("top_sharing_ratio_boundaries", PValue::Arr(top_share)),
        (
            "allocation_to_peak_unique_ratio",
            ratio_nums(alloc_delta, peak_live_effective),
        ),
        (
            "allocation_to_peak_term_unique_bytes_ratio",
            ratio_nums(
                alloc_delta,
                peak_unique_marker
                    .map(|m| num(m.get("unique_node_bytes")))
                    .unwrap_or(Num::Int(0)),
            ),
        ),
        (
            "peak_live_to_startup_live_ratio",
            ratio_nums(
                peak_live_effective,
                first
                    .map(|f| num(f.get("gc_live_bytes")))
                    .unwrap_or(Num::Int(0)),
            ),
        ),
        (
            "peak_unique_bytes",
            peak_unique_marker
                .map(|m| num(m.get("unique_node_bytes")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        (
            "peak_tree_bytes",
            peak_tree_marker
                .map(|m| num(m.get("tree_node_bytes")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        (
            "least_sharing_ratio_at_high_depth",
            PValue::obj(vec![
                (
                    "seq",
                    peak_tree_marker
                        .map(|m| PValue::Int(get_num(m, "seq").as_i64()))
                        .unwrap_or(PValue::Null),
                ),
                (
                    "label",
                    peak_tree_marker
                        .and_then(|m| m.get("label"))
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "sharing_ratio",
                    peak_tree_marker
                        .and_then(|m| m.get("sharing_ratio"))
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "byte_sharing_ratio",
                    peak_tree_marker
                        .and_then(|m| m.get("byte_sharing_ratio"))
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "max_term_depth",
                    peak_tree_marker
                        .and_then(|m| m.get("max_term_depth"))
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
            ]),
        ),
    ]);

    let memory_per_relationship_out = PValue::obj(vec![
        ("peak_relationship_marker", peak_rel),
        (
            "max_asl_max_tree_bytes",
            peak_asl_marker
                .map(|m| num(m.get("asl_max_tree_bytes")).to_pv())
                .unwrap_or(PValue::Int(0)),
        ),
        (
            "max_largest_asl_term_unique_bytes",
            max_accounting_num("largest_asl_term_unique_bytes", Num::Int(0)).to_pv(),
        ),
        (
            "max_thm_max_unique_bytes",
            max_accounting_num("thm_max_unique_bytes", Num::Int(0)).to_pv(),
        ),
    ]);

    let object_ledger = PValue::obj(vec![
        ("tracked_object_count", PValue::Int(object_list.len() as i64)),
        (
            "retained_at_end_count",
            PValue::Int(retained_objects.len() as i64),
        ),
        (
            "reclaimed_before_end_count",
            PValue::Int(reclaimed_objects.len() as i64),
        ),
        ("top_by_peak_unique_bytes", PValue::Arr(top_objects)),
        ("objects", PValue::Arr(object_list)),
        (
            "note",
            PValue::str(
                "Object identity is (role, relationship index, structural term hash) from aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred only for objects emitted by the bounded top-N object probe, not for every internal kernel/OCaml object.",
            ),
        ),
    ]);

    let workload = PValue::obj(vec![
        (
            "source",
            source_path.map(PValue::str).unwrap_or(PValue::Null),
        ),
        (
            "workload",
            meta.get("workload").cloned().unwrap_or(PValue::Null),
        ),
        ("task", meta.get("task").cloned().unwrap_or(PValue::Null)),
        ("kind", meta.get("kind").cloned().unwrap_or(PValue::Null)),
        ("arch", meta.get("arch").cloned().unwrap_or(PValue::Null)),
        ("op", meta.get("op").cloned().unwrap_or(PValue::Null)),
        (
            "schema",
            meta.get("schema").cloned().unwrap_or(PValue::Null),
        ),
        ("marker_count", PValue::Int(accounting.len() as i64)),
        ("object_record_count", PValue::Int(objects.len() as i64)),
        (
            "checked",
            PValue::Bool(parsed.get("checked").map(truthy).unwrap_or(false)),
        ),
        (
            "verdict_line",
            parsed.get("verdict_line").cloned().unwrap_or(PValue::Null),
        ),
        (
            "run",
            PValue::obj(vec![
                (
                    "rc",
                    run_obj
                        .and_then(|r| r.get("rc"))
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "wall_s",
                    run_obj
                        .map(|r| num(r.get("wall_s")).to_pv())
                        .unwrap_or(PValue::Null),
                ),
            ]),
        ),
        ("options", options_obj),
        (
            "provenance",
            PValue::obj(vec![
                (
                    "emitter_sha256",
                    meta.get("emitter_sha256").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "object_sha256",
                    meta.get("object_sha256").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "query_sha256",
                    meta.get("query_sha256").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "statement_sha256",
                    meta.get("statement_sha256")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "manifest_sha256",
                    meta.get("manifest_sha256").cloned().unwrap_or(PValue::Null),
                ),
                ("pinned_answer", pinned.cloned().unwrap_or(PValue::Null)),
                ("phase_answer", phase_answer_prov),
                (
                    "probe_source_sha256",
                    meta.get("probe")
                        .and_then(|p| p.get("source_sha256"))
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                ("patch_profile", patch_profile(&meta)),
            ]),
        ),
        (
            "instrumentation_signature",
            instrumentation_signature(&meta),
        ),
        ("bytes_accounting", bytes_accounting),
        ("phase_accounting", PValue::Arr(phases)),
        ("hotspot", hotspot),
        ("amplification", amplification),
        ("memory_per_relationship", memory_per_relationship_out),
        ("object_ledger", object_ledger),
        ("accounting", PValue::Arr(accounting)),
        ("scaling_hooks", scaling),
        ("rust_boundary", rust_boundary),
    ]);
    Ok(workload)
}

// ---------------------------------------------------------------------------
// measurement taxonomy
// ---------------------------------------------------------------------------

fn tax_entry(
    field_name: &str,
    value: PValue,
    available: bool,
    status: &str,
    source: String,
    phase: PValue,
    provenance: PValue,
    reason: Option<&str>,
    details: Option<PValue>,
    source_kind: Option<&str>,
) -> PValue {
    let spec = spec_for(field_name);
    let mut entry = PValue::obj(vec![
        ("field", PValue::str(field_name)),
        ("value", if available { value } else { PValue::Null }),
        ("unit", PValue::str(spec.unit)),
        ("available", PValue::Bool(available)),
        ("status", PValue::str(status)),
        (
            "source_kind",
            PValue::str(source_kind.unwrap_or(spec.source_kind)),
        ),
        ("source", PValue::Str(source)),
        ("phase", phase),
        ("provenance", provenance),
        (
            "comparable_across_runs",
            PValue::Bool(spec.comparable_across_runs),
        ),
        (
            "comparability_requirements",
            PValue::str(spec.comparability_requirements),
        ),
        (
            "reason",
            if available {
                PValue::Null
            } else {
                reason.map(PValue::str).unwrap_or(PValue::Null)
            },
        ),
    ]);
    if let Some(d) = details {
        let truthy_details = match &d {
            PValue::Obj(o) => !o.is_empty(),
            PValue::Arr(a) => !a.is_empty(),
            PValue::Null => false,
            _ => true,
        };
        if truthy_details {
            entry.set("details", d);
        }
    }
    entry
}

fn post_failure_record(meta: &PValue, parsed: &PValue) -> Option<(PValue, String)> {
    for (label, container) in [("meta", meta), ("parsed", parsed)] {
        if container.as_obj().is_none() {
            continue;
        }
        for key in ["post_failure", "post_failure_measurement"] {
            if let Some(rec) = container.get(key) {
                if rec.as_obj().is_some() {
                    return Some((rec.clone(), format!("{label}.{key}")));
                }
            }
        }
    }
    None
}

fn int_or_null(v: Option<&PValue>) -> PValue {
    match v {
        None => PValue::Null,
        Some(x) => PValue::Int(num(Some(x)).as_i64()),
    }
}

pub fn extract_measurement_taxonomy(
    doc: &PValue,
    analysis: Option<&PValue>,
    source_path: Option<&str>,
) -> Result<PValue, LedgerError> {
    let meta = {
        let m = doc
            .get("meta")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        if m.as_obj().is_some() {
            m
        } else {
            PValue::obj(vec![])
        }
    };
    let parsed = {
        let p = doc
            .get("parsed")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        if p.as_obj().is_some() {
            p
        } else {
            PValue::obj(vec![])
        }
    };
    let analysis_owned;
    let analysis_ref: &PValue = if let Some(a) = analysis {
        a
    } else {
        analysis_owned = analyze_measurement(doc, source_path)?;
        &analysis_owned
    };
    let empty_obj = PValue::obj(vec![]);
    let ba = analysis_ref
        .get("bytes_accounting")
        .filter(|v| v.as_obj().is_some())
        .unwrap_or(&empty_obj);
    let accounting: Vec<PValue> = analysis_ref
        .get("accounting")
        .and_then(PValue::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    let mut fields: Vec<(String, PValue)> = Vec::new();
    let fields_set = |fields: &mut Vec<(String, PValue)>, name: &str, v: PValue| {
        if let Some((_, existing)) = fields.iter_mut().find(|(k, _)| k == name) {
            *existing = v;
        } else {
            fields.push((name.to_string(), v));
        }
    };

    let rss_marker = max_marker_positive(&accounting, "rss_kb");
    let (peak_rss_pv, peak_rss_phase) = match rss_marker {
        Some(m) => {
            let v = PValue::Int(get_num(m, "rss_kb").as_i64());
            let phase = m.get("phase").cloned().unwrap_or(PValue::Null);
            let entry = tax_entry(
                "peak_rss_kb",
                v.clone(),
                true,
                "measured",
                "max TEK_MEM rss_kb (/proc/self/status VmRSS at markers)".to_string(),
                phase,
                marker_ref(Some(m)),
                None,
                Some(PValue::obj(vec![
                    ("marker_rss_kb", v),
                    (
                        "sampling_scope",
                        PValue::str(
                            "process marker only; excludes compiler/child processes and cgroup total",
                        ),
                    ),
                ])),
                None,
            );
            (entry, PValue::Null)
        }
        None => (
            tax_entry(
                "peak_rss_kb",
                PValue::Null,
                false,
                "unavailable",
                "TEK_MEM rss_kb not available".to_string(),
                PValue::Null,
                PValue::obj(vec![]),
                Some("no TEK_MEM marker reported a positive rss_kb"),
                None,
                None,
            ),
            PValue::Null,
        ),
    };
    let _ = peak_rss_phase;
    fields_set(&mut fields, "peak_rss_kb", peak_rss_pv);

    let pss_marker = max_marker_positive(&accounting, "pss_kb");
    let pss_entry = match pss_marker {
        Some(m) => {
            let marker_pss = get_num(m, "pss_kb").as_i64();
            tax_entry(
                "peak_pss_kb",
                PValue::Int(marker_pss),
                true,
                "measured",
                "max TEK_MEM pss_kb (/proc/self/smaps_rollup Pss at markers)".to_string(),
                m.get("phase").cloned().unwrap_or(PValue::Null),
                marker_ref(Some(m)),
                None,
                Some(PValue::obj(vec![
                    ("marker_pss_kb", PValue::Int(marker_pss)),
                    (
                        "pss_anon_kb",
                        if has_key(m, "pss_anon_kb") {
                            int_or_null(m.get("pss_anon_kb"))
                        } else {
                            PValue::Null
                        },
                    ),
                    (
                        "pss_file_kb",
                        if has_key(m, "pss_file_kb") {
                            int_or_null(m.get("pss_file_kb"))
                        } else {
                            PValue::Null
                        },
                    ),
                ])),
                None,
            )
        }
        None => tax_entry(
            "peak_pss_kb",
            PValue::Null,
            false,
            "unavailable",
            "TEK_MEM pss_kb not available".to_string(),
            PValue::Null,
            PValue::obj(vec![]),
            Some("no TEK_MEM marker reported a positive pss_kb (smaps_rollup may be unavailable)"),
            None,
            None,
        ),
    };
    fields_set(&mut fields, "peak_pss_kb", pss_entry);

    let cg_val = ba.get("cgroup_peak_bytes");
    let rss_summary_tax = ba
        .get("rss_log_summary")
        .filter(|v| v.as_obj().is_some())
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let cap_summary_tax = ba
        .get("cgroup_cap")
        .filter(|v| v.as_obj().is_some())
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let cg_numeric = matches!(
        cg_val,
        Some(PValue::Int(_)) | Some(PValue::UInt(_)) | Some(PValue::Float(_))
    );
    let cg_entry = if cg_numeric {
        let cg_int = num(cg_val).as_i64();
        let rss_log_path = rss_summary_tax
            .get("input")
            .filter(|v| truthy(v))
            .or_else(|| rss_summary_tax.get("path").filter(|v| truthy(v)))
            .cloned()
            .unwrap_or(PValue::Null);
        tax_entry(
            "cgroup_memory_peak_bytes",
            PValue::Int(cg_int),
            true,
            "measured",
            "cgroup memory.peak / rss_summary.max_peak_bytes".to_string(),
            PValue::str("whole_run_cgroup_high_water"),
            PValue::obj(vec![
                ("rss_log_path", rss_log_path),
                (
                    "rss_log_sha256",
                    rss_summary_tax
                        .get("sha256")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "rss_samples",
                    rss_summary_tax
                        .get("n_samples")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "cgroup_cap_source",
                    cap_summary_tax
                        .get("source")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "cgroup_cap_line",
                    cap_summary_tax.get("line").cloned().unwrap_or(PValue::Null),
                ),
            ]),
            None,
            Some(PValue::obj(vec![
                (
                    "rss_summary_max_peak_bytes",
                    rss_summary_tax
                        .get("max_peak_bytes")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "rss_summary_max_current_bytes",
                    rss_summary_tax
                        .get("max_bytes")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "cap_memory_peak_bytes",
                    cap_summary_tax
                        .get("memory.peak_bytes")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "cap_memory_max_bytes",
                    cap_summary_tax
                        .get("memory.max")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "cap_decision",
                    cap_summary_tax
                        .get("decision")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                ("includes_page_cache", PValue::Bool(true)),
                ("includes_compile_stage", PValue::Bool(true)),
            ])),
            None,
        )
    } else {
        tax_entry(
            "cgroup_memory_peak_bytes",
            PValue::Null,
            false,
            "unavailable",
            "cgroup memory.peak / rss summary not available".to_string(),
            PValue::str("whole_run_cgroup_high_water"),
            PValue::obj(vec![]),
            Some("no cgroup memory.peak_bytes or rss_summary.max_peak_bytes recorded"),
            None,
            None,
        )
    };
    fields_set(&mut fields, "cgroup_memory_peak_bytes", cg_entry);

    let stage_info = runtime_stage_attribution_info(doc, Some(analysis_ref));
    let stage_available = stage_info.get_bool("available").unwrap_or(false);
    let stage_entry = if stage_available {
        let value = PValue::Int(num(stage_info.get("value")).as_i64());
        let caveat0 = stage_info
            .get("caveats")
            .and_then(PValue::as_arr)
            .and_then(|a| a.first())
            .cloned()
            .unwrap_or(PValue::Null);
        tax_entry(
            "runtime_stage_cgroup_peak_bytes",
            value,
            true,
            "measured",
            "max sampled cgroup memory.current after capture/sealed.exe link boundary (rss_stage_attribution.runtime_stage_max_current_bytes)".to_string(),
            PValue::str("runtime_stage_after_compile_boundary"),
            stage_info.get("provenance").cloned().unwrap_or_else(|| PValue::obj(vec![])),
            None,
            Some(PValue::obj(vec![
                (
                    "metric",
                    stage_info.get("metric").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "source_field",
                    stage_info.get("source_field").cloned().unwrap_or(PValue::Null),
                ),
                ("excludes_compile_stage", PValue::Bool(true)),
                ("sampled_interval_note", caveat0),
                ("not_whole_run_peak", PValue::Bool(true)),
            ])),
            None,
        )
    } else {
        let reasons_join = stage_info
            .get("reasons")
            .and_then(PValue::as_arr)
            .map(|a| {
                a.iter()
                    .filter_map(PValue::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        let reason = if reasons_join.is_empty() {
            "runtime-stage cgroup attribution unavailable".to_string()
        } else {
            reasons_join
        };
        tax_entry(
            "runtime_stage_cgroup_peak_bytes",
            PValue::Null,
            false,
            "unavailable",
            "parsed.rss_stage_attribution.runtime_stage_max_current_bytes not available"
                .to_string(),
            PValue::str("runtime_stage_after_compile_boundary"),
            stage_info
                .get("provenance")
                .cloned()
                .unwrap_or_else(|| PValue::obj(vec![])),
            Some(&reason),
            None,
            None,
        )
    };
    fields_set(&mut fields, "runtime_stage_cgroup_peak_bytes", stage_entry);

    let quick_live = ba
        .get("peak_live_bytes_quick")
        .cloned()
        .unwrap_or(PValue::Null);
    let full_live = ba
        .get("peak_live_bytes_full_gc")
        .cloned()
        .unwrap_or(PValue::Null);
    let effective_live = ba.get("peak_live_bytes").cloned().unwrap_or(PValue::Null);
    let has_live = accounting
        .iter()
        .any(|r| has_key(r, "gc_live_bytes") || has_key(r, "gc_full_live_bytes"));
    let live_entry = if has_live && !effective_live.is_null() {
        let full_numeric = matches!(
            full_live,
            PValue::Int(_) | PValue::UInt(_) | PValue::Float(_)
        ) && num(Some(&full_live)).as_f64() >= 0.0;
        let preferred = if full_numeric { "full_gc" } else { "quick_gc" };
        let ref_raw = if preferred == "full_gc" {
            ba.get("peak_full_gc_marker")
        } else {
            ba.get("peak_live_marker")
        };
        let ref_val = if let Some(r) = ref_raw.filter(|v| v.as_obj().is_some()) {
            let label = r.get("label").map(py_str).unwrap_or_else(|| "".into());
            PValue::obj(vec![
                ("seq", PValue::Int(get_num(r, "seq").as_i64())),
                ("label", PValue::Str(label.clone())),
                ("phase", PValue::str(classify_phase(&label))),
            ])
        } else {
            ref_raw.cloned().unwrap_or(PValue::Null)
        };
        let phase = if ref_val.as_obj().is_some() {
            ref_val.get("phase").cloned().unwrap_or(PValue::Null)
        } else {
            PValue::Null
        };
        let provenance = if ref_val.as_obj().is_some() {
            ref_val.clone()
        } else {
            PValue::obj(vec![])
        };
        tax_entry(
            "live_ocaml_heap_bytes",
            PValue::Int(num(Some(&effective_live)).as_i64()),
            true,
            "measured",
            "max TEK_MEM full-GC live heap (Gc.stat live_words) preferred, else quick_stat live_words".to_string(),
            phase,
            provenance,
            None,
            Some(PValue::obj(vec![
                ("preferred_live_source", PValue::str(preferred)),
                (
                    "peak_live_bytes_quick",
                    if matches!(quick_live, PValue::Int(_) | PValue::UInt(_) | PValue::Float(_)) {
                        PValue::Int(num(Some(&quick_live)).as_i64())
                    } else {
                        PValue::Null
                    },
                ),
                (
                    "peak_live_bytes_full_gc",
                    if matches!(full_live, PValue::Int(_) | PValue::UInt(_) | PValue::Float(_))
                        && num(Some(&full_live)).as_f64() >= 0.0
                    {
                        PValue::Int(num(Some(&full_live)).as_i64())
                    } else {
                        PValue::Null
                    },
                ),
                (
                    "gc_reclaim_is_not_os_return",
                    PValue::str("a full-GC live drop is GC reclaim; RSS/cgroup/OS return is tracked separately"),
                ),
            ])),
            None,
        )
    } else {
        tax_entry(
            "live_ocaml_heap_bytes",
            PValue::Null,
            false,
            "unavailable",
            "TEK_MEM live heap not available".to_string(),
            PValue::Null,
            PValue::obj(vec![]),
            Some("no TEK_MEM marker reported gc live heap"),
            None,
            None,
        )
    };
    fields_set(&mut fields, "live_ocaml_heap_bytes", live_entry);

    let reserved_marker = max_marker_positive(&accounting, "gc_heap_bytes");
    let reserved_entry = match reserved_marker {
        Some(m) => {
            let top_words = if has_key(m, "gc_top_heap_words")
                && m.get("gc_top_heap_words")
                    .map(|v| !v.is_null())
                    .unwrap_or(false)
            {
                Some(num(m.get("gc_top_heap_words")).as_f64())
            } else {
                None
            };
            tax_entry(
                "reserved_ocaml_heap_bytes",
                PValue::Int(get_num(m, "gc_heap_bytes").as_i64()),
                true,
                "measured",
                "max TEK_MEM gc_heap_bytes (Gc.quick_stat().heap_words * word bytes)".to_string(),
                m.get("phase").cloned().unwrap_or(PValue::Null),
                marker_ref(Some(m)),
                None,
                Some(PValue::obj(vec![
                    (
                        "gc_top_heap_bytes_at_marker",
                        match top_words {
                            Some(w) => PValue::Int((w * 8.0) as i64),
                            None => PValue::Null,
                        },
                    ),
                    (
                        "gc_free_words_at_marker",
                        if has_key(m, "gc_free_words") {
                            int_or_null(m.get("gc_free_words"))
                        } else {
                            PValue::Null
                        },
                    ),
                    (
                        "note",
                        PValue::str("reserved major-heap capacity including free/fragmented words; separate from live heap and OS RSS/PSS"),
                    ),
                ])),
                None,
            )
        }
        None => tax_entry(
            "reserved_ocaml_heap_bytes",
            PValue::Null,
            false,
            "unavailable",
            "TEK_MEM gc_heap_bytes not available".to_string(),
            PValue::Null,
            PValue::obj(vec![]),
            Some("no TEK_MEM marker reported gc_heap_bytes/heap_words"),
            None,
            None,
        ),
    };
    fields_set(&mut fields, "reserved_ocaml_heap_bytes", reserved_entry);

    let has_alloc = accounting.iter().any(|r| has_key(r, "gc_alloc_bytes"));
    let alloc_entry = if has_alloc {
        let alloc_val = num(ba.get("allocated_in_run_bytes")).as_i64();
        tax_entry(
            "cumulative_allocations_bytes",
            PValue::Int(alloc_val),
            true,
            "measured",
            "last-first marker gc_alloc_bytes delta (cumulative GC allocation counter)".to_string(),
            PValue::str("span_first_to_last_marker"),
            PValue::obj(vec![
                ("first_marker", marker_ref(accounting.first())),
                ("last_marker", marker_ref(accounting.last())),
            ]),
            None,
            Some(PValue::obj(vec![
                (
                    "cumulative_alloc_bytes_start",
                    PValue::Int(num(ba.get("cumulative_alloc_bytes_start")).as_i64()),
                ),
                (
                    "cumulative_alloc_bytes_end",
                    PValue::Int(num(ba.get("cumulative_alloc_bytes_end")).as_i64()),
                ),
                (
                    "scope",
                    PValue::str(
                        "marker-span delta; includes transient garbage; not live heap or OS memory",
                    ),
                ),
            ])),
            None,
        )
    } else {
        tax_entry(
            "cumulative_allocations_bytes",
            PValue::Null,
            false,
            "unavailable",
            "TEK_MEM gc_alloc_bytes not available".to_string(),
            PValue::str("span_first_to_last_marker"),
            PValue::obj(vec![]),
            Some("no TEK_MEM marker reported gc_alloc_bytes"),
            None,
            None,
        )
    };
    fields_set(&mut fields, "cumulative_allocations_bytes", alloc_entry);

    let pf = post_failure_record(&meta, &parsed);
    let pf_int = |keys: &[&str]| -> (Option<i64>, Option<String>) {
        let Some((rec, _)) = &pf else {
            return (None, None);
        };
        for key in keys {
            if let Some(v) = rec.get(key) {
                if !v.is_null() {
                    return (Some(num(Some(v)).as_i64()), Some(key.to_string()));
                }
            }
        }
        (None, None)
    };
    let (pf_live, pf_live_key) = pf_int(&[
        "live_heap_bytes",
        "live_heap_after_full_gc_bytes",
        "live_heap_quick_bytes",
        "post_failure_live_heap_bytes",
    ]);
    let (pf_reserved, pf_reserved_key) = pf_int(&["reserved_heap_bytes", "heap_bytes"]);
    let pf_loc = pf.as_ref().map(|(_, l)| l.clone());
    let pf_phase = |rec: &PValue| -> PValue {
        match rec.get("phase") {
            Some(v) if truthy(v) => v.clone(),
            _ => PValue::str("post_failure"),
        }
    };
    let pf_live_entry = if let Some(pf_live) = pf_live.filter(|v| *v >= 0) {
        let (pf_rec, pf_loc_s) = pf.as_ref().unwrap();
        let key = pf_live_key.clone().unwrap_or_default();
        tax_entry(
            "post_failure_live_heap_bytes",
            PValue::Int(pf_live),
            true,
            "measured",
            format!("{pf_loc_s}.{key} (dedicated post-failure probe)"),
            pf_phase(pf_rec),
            PValue::obj(vec![
                ("record_location", PValue::str(pf_loc_s.clone())),
                ("field", PValue::str(key)),
                (
                    "probe_source",
                    pf_rec.get("source").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "provenance",
                    pf_rec.get("provenance").cloned().unwrap_or(PValue::Null),
                ),
            ]),
            None,
            Some(PValue::obj(vec![
                (
                    "reserved_heap_bytes",
                    pf_reserved.map(PValue::Int).unwrap_or(PValue::Null),
                ),
                (
                    "reserved_heap_field",
                    pf_reserved_key
                        .clone()
                        .map(PValue::Str)
                        .unwrap_or(PValue::Null),
                ),
                (
                    "note",
                    PValue::str("GC live-heap measurement after failure; OS RSS return is post_failure_rss_kb when separately measured"),
                ),
            ])),
            None,
        )
    } else {
        let reason = match (&pf, &pf_loc) {
            (Some(_), Some(loc)) => format!("{loc} present but has no live-heap field"),
            _ => "standard TEK_MEM marker stream does not emit a post-failure probe; no structured post_failure record present".to_string(),
        };
        let provenance = match &pf_loc {
            Some(loc) => PValue::obj(vec![("record_location", PValue::str(loc.clone()))]),
            None => PValue::obj(vec![]),
        };
        tax_entry(
            "post_failure_live_heap_bytes",
            PValue::Null,
            false,
            "unavailable",
            "no structured post_failure record in measurement".to_string(),
            PValue::str("post_failure"),
            provenance,
            Some(&reason),
            None,
            None,
        )
    };
    fields_set(&mut fields, "post_failure_live_heap_bytes", pf_live_entry);

    let (pf_rss, pf_rss_key) = pf_int(&["rss_kb", "post_failure_rss_kb"]);
    let pf_rss_entry = if let Some(pf_rss) = pf_rss.filter(|v| *v > 0) {
        let (pf_rec, pf_loc_s) = pf.as_ref().unwrap();
        let key = pf_rss_key.clone().unwrap_or_default();
        tax_entry(
            "post_failure_rss_kb",
            PValue::Int(pf_rss),
            true,
            "measured",
            format!("{pf_loc_s}.{key} (dedicated post-failure probe)"),
            pf_phase(pf_rec),
            PValue::obj(vec![
                ("record_location", PValue::str(pf_loc_s.clone())),
                ("field", PValue::str(key)),
                (
                    "probe_source",
                    pf_rec.get("source").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "provenance",
                    pf_rec.get("provenance").cloned().unwrap_or(PValue::Null),
                ),
            ]),
            None,
            Some(PValue::obj(vec![(
                "note",
                PValue::str("process RSS after failure; separate from GC live-heap reclaim and from cgroup high-water"),
            )])),
            None,
        )
    } else {
        let provenance = match &pf_loc {
            Some(loc) => PValue::obj(vec![("record_location", PValue::str(loc.clone()))]),
            None => PValue::obj(vec![]),
        };
        tax_entry(
            "post_failure_rss_kb",
            PValue::Null,
            false,
            "unavailable",
            "no structured post_failure RSS record in measurement".to_string(),
            PValue::str("post_failure"),
            provenance,
            Some("no post-failure RSS reading in this measurement record (the standard marker stream and failed_proof_heap_probe do not read /proc/self/status RSS)"),
            None,
            None,
        )
    };
    fields_set(&mut fields, "post_failure_rss_kb", pf_rss_entry);

    let node_markers: Vec<&PValue> = accounting
        .iter()
        .filter(|r| get_num(r, "unique_nodes").as_f64() > 0.0)
        .collect();
    let node_entry = if !node_markers.is_empty() {
        let mut best = node_markers[0];
        for r in node_markers.iter().skip(1) {
            let ka = (
                get_num(r, "unique_nodes").as_f64(),
                get_num(r, "unique_node_bytes").as_f64(),
                get_num(r, "seq").as_i64(),
            );
            let kb = (
                get_num(best, "unique_nodes").as_f64(),
                get_num(best, "unique_node_bytes").as_f64(),
                get_num(best, "seq").as_i64(),
            );
            if ka > kb {
                best = r;
            }
        }
        let unique = get_num(best, "unique_nodes").as_i64();
        let total = get_num(best, "total_nodes").as_i64();
        let max_sharing = max_num_of(
            accounting
                .iter()
                .filter(|r| has_key(r, "sharing_ratio"))
                .map(|r| get_num(r, "sharing_ratio")),
        );
        let max_total_nodes = max_num_of(
            accounting
                .iter()
                .map(|r| Num::Int(get_num(r, "total_nodes").as_i64())),
        )
        .unwrap_or(Num::Int(0));
        tax_entry(
            "mathematical_node_count",
            PValue::obj(vec![
                ("unique_nodes", PValue::Int(unique)),
                ("total_nodes", PValue::Int(total)),
                (
                    "sharing_ratio",
                    best.get("sharing_ratio").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "byte_sharing_ratio",
                    best.get("byte_sharing_ratio")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
            ]),
            true,
            "measured",
            "TEK_MEM term-DAG walk at peak unique_nodes marker".to_string(),
            best.get("phase").cloned().unwrap_or(PValue::Null),
            marker_ref(Some(best)),
            None,
            Some(PValue::obj(vec![
                (
                    "max_sharing_ratio_across_markers",
                    max_sharing.map(|v| v.to_pv()).unwrap_or(PValue::Null),
                ),
                ("max_total_nodes_across_markers", max_total_nodes.to_pv()),
                ("not_inferred_from_rss", PValue::Bool(true)),
            ])),
            None,
        )
    } else {
        tax_entry(
            "mathematical_node_count",
            PValue::Null,
            false,
            "unavailable",
            "TEK_MEM term-DAG walk not available".to_string(),
            PValue::Null,
            PValue::obj(vec![]),
            Some("no TEK_MEM marker reported positive unique_nodes (term-DAG walk unavailable or roots empty)"),
            None,
            None,
        )
    };
    fields_set(&mut fields, "mathematical_node_count", node_entry);

    let source_value = match source_path {
        Some(s) if !s.is_empty() => PValue::str(s),
        _ => analysis_ref.get("source").cloned().unwrap_or(PValue::Null),
    };
    let existing_sig = analysis_ref.get("instrumentation_signature");
    let sig_value = match existing_sig {
        Some(v) if truthy(v) => v.clone(),
        _ => instrumentation_signature(&meta),
    };
    let mut entry = PValue::obj(vec![
        (
            "workload",
            analysis_ref
                .get("workload")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "task",
            analysis_ref.get("task").cloned().unwrap_or(PValue::Null),
        ),
        ("source", source_value),
        ("compile_memory_policy", compile_memory_policy_info(&meta)),
        ("instrumentation_signature", sig_value),
        ("fields", PValue::Obj(fields)),
    ]);
    let problems = validate_taxonomy_workload(&entry);
    entry.set(
        "validation",
        PValue::obj(vec![
            ("ok", PValue::Bool(problems.is_empty())),
            (
                "problems",
                PValue::Arr(problems.into_iter().map(PValue::Str).collect()),
            ),
        ]),
    );
    Ok(entry)
}

fn repr_msg(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Str(s)) => py_repr_string(s),
        Some(v) => py_repr(v),
    }
}

fn validate_taxonomy_workload(entry: &PValue) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    if entry.as_obj().is_none() {
        return vec!["taxonomy workload entry is not an object".to_string()];
    }
    let Some(fields) = entry.get("fields").filter(|f| f.as_obj().is_some()) else {
        return vec!["taxonomy workload entry missing fields object".to_string()];
    };
    for name in TAXONOMY_FIELD_ORDER {
        let spec = spec_for(name);
        let Some(f) = fields.get(name).filter(|v| v.as_obj().is_some()) else {
            problems.push(format!("missing taxonomy field {name}"));
            continue;
        };
        if f.get("field") != Some(&PValue::str(name)) {
            problems.push(format!(
                "{name}: field name mismatch {}",
                repr_msg(f.get("field"))
            ));
        }
        match f.get("unit") {
            Some(PValue::Str(u)) if u == spec.unit => {}
            other => problems.push(format!(
                "{name}: unit {} != {}",
                repr_msg(other),
                py_repr_string(spec.unit)
            )),
        }
        match f.get("source_kind") {
            Some(PValue::Str(s)) if !s.is_empty() => {}
            _ => problems.push(format!("{name}: missing source_kind")),
        }
        if !matches!(f.get("comparable_across_runs"), Some(PValue::Bool(_))) {
            problems.push(format!("{name}: comparable_across_runs must be bool"));
        }
        if !matches!(f.get("available"), Some(PValue::Bool(_))) {
            problems.push(format!("{name}: available must be bool"));
        }
        let status = f.get("status").cloned().unwrap_or(PValue::Null);
        let status_str = status.as_str().map(str::to_string);
        if !matches!(
            status_str.as_deref(),
            Some("measured") | Some("unavailable")
        ) {
            problems.push(format!(
                "{name}: invalid status {}",
                repr_msg(Some(&status))
            ));
        }
        if matches!(f.get("available"), Some(PValue::Bool(true))) {
            if status_str.as_deref() != Some("measured") {
                problems.push(format!("{name}: available field must have status=measured"));
            }
            if f.get("value").map(|v| v.is_null()).unwrap_or(true) {
                problems.push(format!("{name}: available field has null value"));
            }
            if name == "mathematical_node_count" {
                match f.get("value") {
                    Some(v) if v.as_obj().is_some() => {
                        for sub in ["unique_nodes", "total_nodes", "sharing_ratio"] {
                            if !has_key(v, sub) {
                                problems.push(format!("{name}: value missing {sub}"));
                            }
                        }
                    }
                    _ => problems.push(format!("{name}: value must be an object")),
                }
            }
        } else {
            if status_str.as_deref() != Some("unavailable") {
                problems.push(format!(
                    "{name}: unavailable field must have status=unavailable"
                ));
            }
            if !f.get("value").map(|v| v.is_null()).unwrap_or(true) {
                problems.push(format!("{name}: unavailable field has non-null value"));
            }
            let reason_ok = f
                .get("reason")
                .and_then(PValue::as_str)
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            if !reason_ok {
                problems.push(format!("{name}: unavailable field missing reason"));
            }
        }
    }
    if let Some(members) = fields.as_obj() {
        let mut extras: Vec<String> = members
            .iter()
            .map(|(k, _)| k.clone())
            .filter(|k| !TAXONOMY_FIELD_ORDER.contains(&k.as_str()))
            .collect();
        extras.sort();
        for name in extras {
            problems.push(format!("unexpected taxonomy field {name}"));
        }
    }
    problems
}

fn summarize_failure_probe(path: &Path, root: &Path) -> Result<PValue, LedgerError> {
    if !path.is_file() {
        return Err(LedgerError::Other(format!(
            "failure probe evidence not found: {}",
            path.display()
        )));
    }
    let text = fs::read_to_string(path)
        .map_err(|e| LedgerError::Other(format!("{}: {e}", path.display())))?;
    let mut cases: Vec<PValue> = Vec::new();
    for raw_line in crate::tools::gov_util::splitlines_py(&text) {
        let line = raw_line.trim();
        let rest = if let Some(after) = line.strip_prefix('#') {
            after.trim_start_matches(char::is_whitespace)
        } else {
            line
        };
        let Some(after_case) = rest.strip_prefix("CASE") else {
            continue;
        };
        if !after_case.starts_with(char::is_whitespace) {
            continue;
        }
        let payload = after_case.trim_start_matches(char::is_whitespace);
        let mut rec = PValue::obj(vec![]);
        let mut tag: Option<String> = None;
        for tok in payload.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                let parsed = if !v.is_empty()
                    && v.trim_start_matches('-')
                        .chars()
                        .all(|c| c.is_ascii_digit())
                    && v.chars().any(|c| c.is_ascii_digit())
                {
                    match v.parse::<i64>() {
                        Ok(i) => PValue::Int(i),
                        Err(_) => PValue::Str(v.to_string()),
                    }
                } else if let Ok(f) = v.parse::<f64>() {
                    PValue::Float(f)
                } else {
                    PValue::Str(v.to_string())
                };
                rec.set(k, parsed);
            } else if tag.is_none() {
                tag = Some(tok.to_string());
            }
        }
        if let Some(t) = tag {
            rec.set("tag", PValue::Str(t));
        }
        if !has_key(&rec, "outcome") {
            continue;
        }
        let mut derived = PValue::obj(vec![]);
        if let Some(members) = rec.as_obj() {
            for (k, v) in members {
                if k.ends_with("_gb") {
                    if let PValue::Float(f) = v {
                        let bytes = (f * 1073741824.0).round() as i64;
                        let key = format!("{}_gb_bytes_approx", &k[..k.len() - 3]);
                        derived.set(&key, PValue::Int(bytes));
                    } else if let PValue::Int(i) = v {
                        let bytes = ((*i as f64) * 1073741824.0).round() as i64;
                        let key = format!("{}_gb_bytes_approx", &k[..k.len() - 3]);
                        derived.set(&key, PValue::Int(bytes));
                    }
                }
            }
        }
        cases.push(PValue::obj(vec![
            ("raw", rec),
            ("derived_bytes_approx", derived),
        ]));
    }
    let full =
        fs::read(path).map_err(|e| LedgerError::Other(format!("{}: {e}", path.display())))?;
    Ok(PValue::obj(vec![
        ("schema", PValue::str("tekmerion.failure-probe-summary/v1")),
        ("path", PValue::Str(rel_or_str(path, root))),
        ("sha256", PValue::Str(sha256_bytes(&full))),
        ("bytes", PValue::Int(full.len() as i64)),
        ("cases", PValue::Arr(cases)),
        (
            "parser_note",
            PValue::str("CASE lines parsed read-only from the existing failure probe receipt; *_gb values are printed by the probe to 3 decimals and bytes are approximate (GiB * 1073741824). The probe records OCaml heap/live words but not post-failure RSS, so post_failure_rss_kb is unavailable there."),
        ),
    ]))
}

fn build_taxonomy_report(
    measurements: &[PathBuf],
    root: &Path,
    failure_probe: Option<&Path>,
) -> Result<PValue, LedgerError> {
    let mut sorted_paths: Vec<(String, PathBuf)> = measurements
        .iter()
        .map(|p| (abs_norm(p).to_string_lossy().into_owned(), p.clone()))
        .collect();
    sorted_paths.sort_by(|a, b| a.0.cmp(&b.0));
    let mut inputs: Vec<PValue> = Vec::new();
    let mut workloads: Vec<PValue> = Vec::new();
    for (_key, path) in sorted_paths {
        let (document, rel) = load_measurement(&path, root)?;
        let raw =
            fs::read(&path).map_err(|e| LedgerError::Other(format!("{}: {e}", path.display())))?;
        let sha = sha256_bytes(&raw);
        let bytes = raw.len() as i64;
        let analysis = analyze_measurement(&document, Some(&rel))?;
        let mut tax = extract_measurement_taxonomy(&document, Some(&analysis), Some(&rel))?;
        let measurement = PValue::obj(vec![
            ("path", PValue::Str(rel.clone())),
            ("sha256", PValue::Str(sha.clone())),
            ("bytes", PValue::Int(bytes)),
            ("role", PValue::str("raw_measurement")),
        ]);
        tax.set("measurement", measurement.clone());
        inputs.push(measurement);
        workloads.push(tax);
    }
    let auxiliary = match failure_probe {
        None => PValue::Null,
        Some(fp) => {
            let resolved = if fp.is_absolute() {
                fp.to_path_buf()
            } else {
                root.join(fp)
            };
            summarize_failure_probe(&resolved, root)?
        }
    };
    Ok(PValue::obj(vec![
        ("schema", PValue::str(TAXONOMY_SCHEMA)),
        ("generated_by", PValue::str(GENERATED_BY)),
        ("task", PValue::str(TASK)),
        (
            "principles",
            PValue::Arr(
                TAXONOMY_PRINCIPLES
                    .iter()
                    .map(|p| PValue::str(*p))
                    .collect(),
            ),
        ),
        ("definitions", taxonomy_fields_pv()),
        ("workloads", PValue::Arr(workloads)),
        ("auxiliary_failure_probe", auxiliary),
        (
            "provenance",
            PValue::obj(vec![
                ("inputs", PValue::Arr(inputs)),
                ("protected_paths_read", PValue::Bool(false)),
                ("answer_text_read", PValue::Bool(false)),
                (
                    "proof_consultations_log",
                    PValue::str("research/axis-a/proof-consultations.jsonl"),
                ),
            ]),
        ),
        (
            "limits",
            PValue::Arr(vec![
                PValue::str("Taxonomy values are extracted from aggregate measurement JSON only; answer text and protected proof paths are never read."),
                PValue::str("Unavailable fields are honest nulls with explicit reasons and are not inferred from RSS/cgroup/heap numbers."),
                PValue::str("Post-failure live heap and RSS require a dedicated failure probe record; normal TEK_MEM marker streams do not emit one."),
                PValue::str("Matched performance claims require the same workload, instrumentation signature (including compile-memory policy) and valuation methodology."),
            ]),
        ),
    ]))
}

pub fn validate_taxonomy_report(doc: &PValue) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    if doc.as_obj().is_none() {
        return vec!["taxonomy report is not an object".to_string()];
    }
    for key in [
        "schema",
        "generated_by",
        "task",
        "principles",
        "definitions",
        "workloads",
        "provenance",
        "limits",
    ] {
        if !has_key(doc, key) {
            problems.push(format!("missing key: {key}"));
        }
    }
    if doc.get_str("schema") != Some(TAXONOMY_SCHEMA) {
        problems.push("wrong schema".to_string());
    }
    if doc.get_str("generated_by") != Some(GENERATED_BY) {
        problems.push("wrong generated_by".to_string());
    }
    match doc.get("definitions") {
        Some(defs) if defs.as_obj().is_some() => {
            for name in TAXONOMY_FIELD_ORDER {
                let spec = spec_for(name);
                let Some(d) = defs.get(name).filter(|v| v.as_obj().is_some()) else {
                    problems.push(format!("definitions missing {name}"));
                    continue;
                };
                for key in [
                    "unit",
                    "definition",
                    "semantics",
                    "source_kind",
                    "comparable_across_runs",
                ] {
                    if !has_key(d, key) {
                        problems.push(format!("definition {name} missing {key}"));
                    }
                }
                if d.get_str("unit") != Some(spec.unit) {
                    problems.push(format!("definition {name} unit mismatch"));
                }
            }
        }
        _ => problems.push("definitions must be an object".to_string()),
    }
    let wls = doc.get("workloads").and_then(PValue::as_arr);
    let Some(wls) = wls else {
        problems.push("workloads must be a non-empty list".to_string());
        return problems;
    };
    if wls.is_empty() {
        problems.push("workloads must be a non-empty list".to_string());
        return problems;
    }
    for (i, w) in wls.iter().enumerate() {
        for p in validate_taxonomy_workload(w) {
            problems.push(format!("workload {i}: {p}"));
        }
    }
    if let Some(prov) = doc.get("provenance").filter(|v| v.as_obj().is_some()) {
        if prov.get("protected_paths_read") != Some(&PValue::Bool(false)) {
            problems.push("provenance.protected_paths_read must be false".to_string());
        }
        if prov.get("answer_text_read") != Some(&PValue::Bool(false)) {
            problems.push("provenance.answer_text_read must be false".to_string());
        }
    }
    problems
}

fn taxonomy_comparability(baseline_tax: &PValue, candidate_tax: &PValue) -> PValue {
    let mut fields: Vec<(String, PValue)> = Vec::new();
    for name in TAXONOMY_FIELD_ORDER {
        let spec = spec_for(name);
        let bf = baseline_tax
            .get("fields")
            .and_then(|f| f.get(name))
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let cf = candidate_tax
            .get("fields")
            .and_then(|f| f.get(name))
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let b_avail = bf.get_bool("available").unwrap_or(false);
        let c_avail = cf.get_bool("available").unwrap_or(false);
        let entry = PValue::obj(vec![
            (
                "baseline_status",
                bf.get("status").cloned().unwrap_or(PValue::Null),
            ),
            (
                "candidate_status",
                cf.get("status").cloned().unwrap_or(PValue::Null),
            ),
            ("baseline_available", PValue::Bool(b_avail)),
            ("candidate_available", PValue::Bool(c_avail)),
            ("both_measured", PValue::Bool(b_avail && c_avail)),
            ("both_unavailable", PValue::Bool(!b_avail && !c_avail)),
            (
                "baseline_value",
                if b_avail {
                    bf.get("value").cloned().unwrap_or(PValue::Null)
                } else {
                    PValue::Null
                },
            ),
            (
                "candidate_value",
                if c_avail {
                    cf.get("value").cloned().unwrap_or(PValue::Null)
                } else {
                    PValue::Null
                },
            ),
            ("unit", PValue::str(spec.unit)),
            (
                "comparable_across_runs",
                PValue::Bool(spec.comparable_across_runs),
            ),
        ]);
        fields.push((name.to_string(), entry));
    }
    let mut problems: Vec<String> = Vec::new();
    for (label, tax) in [("baseline", baseline_tax), ("candidate", candidate_tax)] {
        for p in validate_taxonomy_workload(tax) {
            problems.push(format!("{label}: {p}"));
        }
    }
    let fields_obj = PValue::Obj(fields.clone());
    let names_where = |pred: &dyn Fn(&PValue) -> bool| -> PValue {
        PValue::Arr(
            TAXONOMY_FIELD_ORDER
                .iter()
                .filter(|n| fields_obj.get(n).map(pred).unwrap_or(false))
                .map(|n| PValue::str(*n))
                .collect(),
        )
    };
    PValue::obj(vec![
        ("schema", PValue::str(TAXONOMY_SCHEMA)),
        (
            "schema_problems",
            PValue::Arr(problems.iter().cloned().map(PValue::Str).collect()),
        ),
        ("schema_ok", PValue::Bool(problems.is_empty())),
        ("fields", fields_obj.clone()),
        (
            "both_unavailable_fields",
            names_where(&|f| f.get_bool("both_unavailable").unwrap_or(false)),
        ),
        (
            "measured_in_both_fields",
            names_where(&|f| f.get_bool("both_measured").unwrap_or(false)),
        ),
        (
            "baseline_only_measured_fields",
            names_where(&|f| {
                f.get_bool("baseline_available").unwrap_or(false)
                    && !f.get_bool("candidate_available").unwrap_or(false)
            }),
        ),
        (
            "candidate_only_measured_fields",
            names_where(&|f| {
                f.get_bool("candidate_available").unwrap_or(false)
                    && !f.get_bool("baseline_available").unwrap_or(false)
            }),
        ),
        (
            "note",
            PValue::str("Fields unavailable in both are honest nulls, not matched measurements; they do not silently contribute a gate value."),
        ),
    ])
}

fn lifecycle_reference(root: &Path, path: Option<&Path>) -> Result<PValue, LedgerError> {
    let candidate: Option<PathBuf> = match path {
        None => {
            let default = root.join(DEFAULT_LIFECYCLE_RECEIPT);
            if default.is_file() {
                Some(default)
            } else {
                None
            }
        }
        Some(p) => {
            let resolved = if p.is_absolute() {
                p.to_path_buf()
            } else {
                root.join(p)
            };
            Some(resolved)
        }
    };
    let Some(p) = candidate.filter(|p| p.is_file()) else {
        return Ok(PValue::obj(vec![
            ("present", PValue::Bool(false)),
            ("expected_path", PValue::str(DEFAULT_LIFECYCLE_RECEIPT)),
        ]));
    };
    let doc = match fs::read_to_string(&p) {
        Ok(text) => read_json_str_py_loose(&text).unwrap_or_else(|_| PValue::obj(vec![])),
        Err(_) => PValue::obj(vec![]),
    };
    let raw = fs::read(&p).map_err(|e| LedgerError::Other(format!("{}: {e}", p.display())))?;
    Ok(PValue::obj(vec![
        ("present", PValue::Bool(true)),
        ("path", PValue::Str(rel_or_str(&p, root))),
        ("sha256", PValue::Str(sha256_bytes(&raw))),
        ("bytes", PValue::Int(raw.len() as i64)),
        (
            "schema",
            doc.get("schema").cloned().unwrap_or(PValue::Null),
        ),
        ("task", doc.get("task").cloned().unwrap_or(PValue::Null)),
        (
            "integration",
            PValue::obj(vec![
                (
                    "pattern",
                    PValue::str(
                        "deterministic build/validate/check mirroring tools/lifecycle_perf_receipt.py",
                    ),
                ),
                (
                    "measurement_transport",
                    PValue::str("tools/rss_sampler.py summarize + TEK_MEM/TEK_OBJ probe lines"),
                ),
                (
                    "gate_adjudication",
                    PValue::str("tools/memory_ledger.py gate/adjudicate recompute from raw measurements"),
                ),
                ("modified_existing_receipt", PValue::Bool(false)),
            ]),
        ),
    ]))
}

fn build_default_gates(workloads: &[PValue]) -> PValue {
    let mut gates: Vec<PValue> = Vec::new();
    for w in workloads {
        let wl_name = match w.get("workload").filter(|v| truthy(v)) {
            Some(v) => py_str(v),
            None => w.get("task").map(py_str).unwrap_or_else(|| "None".into()),
        };
        let empty = PValue::obj(vec![]);
        let ba = w
            .get("bytes_accounting")
            .filter(|v| v.as_obj().is_some())
            .unwrap_or(&empty);
        let sh = w
            .get("scaling_hooks")
            .filter(|v| v.as_obj().is_some())
            .unwrap_or(&empty);
        let threshold_le = "candidate <= 1.10 * baseline (matched workload required)";
        let threshold_ge = "candidate >= 0.90 * baseline (matched workload required)";
        gates.push(PValue::obj(vec![
            ("gate_id", PValue::Str(format!("peak_live:{wl_name}"))),
            ("metric", PValue::str("peak_live_bytes")),
            (
                "current",
                ba.get("peak_live_bytes").cloned().unwrap_or(PValue::Null),
            ),
            ("status", PValue::str("baseline_recorded")),
            ("threshold", PValue::str(threshold_le)),
        ]));
        gates.push(PValue::obj(vec![
            ("gate_id", PValue::Str(format!("peak_rss:{wl_name}"))),
            ("metric", PValue::str("peak_rss_kb")),
            (
                "current",
                ba.get("peak_rss_kb").cloned().unwrap_or(PValue::Null),
            ),
            ("status", PValue::str("baseline_recorded")),
            ("threshold", PValue::str(threshold_le)),
        ]));
        gates.push(PValue::obj(vec![
            ("gate_id", PValue::Str(format!("allocated:{wl_name}"))),
            ("metric", PValue::str("allocated_in_run_bytes")),
            (
                "current",
                ba.get("allocated_in_run_bytes")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            ("status", PValue::str("baseline_recorded")),
            ("threshold", PValue::str(threshold_le)),
        ]));
        gates.push(PValue::obj(vec![
            ("gate_id", PValue::Str(format!("sharing_ratio:{wl_name}"))),
            ("metric", PValue::str("peak_sharing_ratio")),
            (
                "current",
                sh.get("peak_sharing_ratio")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            ("status", PValue::str("baseline_recorded")),
            ("threshold", PValue::str(threshold_ge)),
        ]));
        gates.push(PValue::obj(vec![
            ("gate_id", PValue::Str(format!("peak_cgroup:{wl_name}"))),
            ("metric", PValue::str("peak_cgroup_bytes")),
            (
                "current",
                ba.get("cgroup_peak_bytes").cloned().unwrap_or(PValue::Null),
            ),
            ("status", PValue::str("baseline_recorded")),
            ("threshold", PValue::str(threshold_le)),
        ]));
    }
    PValue::obj(vec![
        ("schema", PValue::str(GATE_SCHEMA)),
        (
            "summary",
            PValue::obj(vec![
                ("gate_count", PValue::Int(gates.len() as i64)),
                ("adjudicated_runs", PValue::Int(0)),
                (
                    "note",
                    PValue::str("Default gates are baseline records; run `python3 tools/memory_ledger.py gate` on two matched measurements for an adjudicated regression verdict."),
                ),
            ]),
        ),
        ("gates", PValue::Arr(gates)),
    ])
}

fn build_ledger(
    measurements: &[PathBuf],
    root: &Path,
    lifecycle_receipt: Option<&Path>,
) -> Result<PValue, LedgerError> {
    let mut inputs: Vec<PValue> = Vec::new();
    let mut workloads: Vec<PValue> = Vec::new();
    let mut sorted_paths: Vec<(String, PathBuf)> = measurements
        .iter()
        .map(|p| (abs_norm(p).to_string_lossy().into_owned(), p.clone()))
        .collect();
    sorted_paths.sort_by(|a, b| a.0.cmp(&b.0));
    for (_key, path) in sorted_paths {
        let (document, rel) = load_measurement(&path, root)?;
        let raw =
            fs::read(&path).map_err(|e| LedgerError::Other(format!("{}: {e}", path.display())))?;
        let sha = sha256_bytes(&raw);
        let bytes = raw.len() as i64;
        inputs.push(PValue::obj(vec![
            ("path", PValue::Str(rel.clone())),
            ("sha256", PValue::Str(sha)),
            ("bytes", PValue::Int(bytes)),
            ("role", PValue::str("raw_measurement")),
        ]));
        workloads.push(analyze_measurement(&document, Some(&rel))?);
    }
    workloads.sort_by(|a, b| {
        let ka = (
            py_str(a.get("task").unwrap_or(&PValue::Null)),
            py_str(a.get("workload").unwrap_or(&PValue::Null)),
            py_str(a.get("source").unwrap_or(&PValue::Null)),
        );
        let kb = (
            py_str(b.get("task").unwrap_or(&PValue::Null)),
            py_str(b.get("workload").unwrap_or(&PValue::Null)),
            py_str(b.get("source").unwrap_or(&PValue::Null)),
        );
        ka.cmp(&kb)
    });

    let mut scaling_groups: BTreeMap<String, PValue> = BTreeMap::new();
    for w in &workloads {
        let sh = w
            .get("scaling_hooks")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let meta_key = PValue::Arr(vec![
            w.get("task").cloned().unwrap_or(PValue::Null),
            w.get("arch").cloned().unwrap_or(PValue::Null),
            w.get("op").cloned().unwrap_or(PValue::Null),
            sh.get("limb_width").cloned().unwrap_or(PValue::Null),
            sh.get("instruction_count").cloned().unwrap_or(PValue::Null),
        ]);
        let key = meta_key.dumps_compact(true, true);
        if !scaling_groups.contains_key(&key) {
            scaling_groups.insert(
                key.clone(),
                PValue::obj(vec![
                    (
                        "group_key",
                        PValue::obj(vec![
                            ("task", w.get("task").cloned().unwrap_or(PValue::Null)),
                            ("arch", w.get("arch").cloned().unwrap_or(PValue::Null)),
                            ("op", w.get("op").cloned().unwrap_or(PValue::Null)),
                            (
                                "limb_width",
                                sh.get("limb_width").cloned().unwrap_or(PValue::Null),
                            ),
                            (
                                "instruction_count",
                                sh.get("instruction_count").cloned().unwrap_or(PValue::Null),
                            ),
                        ]),
                    ),
                    ("runs", PValue::Arr(Vec::new())),
                    ("matched_instrumentation", PValue::Bool(true)),
                ]),
            );
        }
        let sig = match w.get("instrumentation_signature") {
            Some(v) if truthy(v) => v.clone(),
            _ => instrumentation_signature(&PValue::obj(vec![(
                "options",
                w.get("options")
                    .cloned()
                    .unwrap_or_else(|| PValue::obj(vec![])),
            )])),
        };
        let ba = w
            .get("bytes_accounting")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let run = PValue::obj(vec![
            (
                "workload",
                w.get("workload").cloned().unwrap_or(PValue::Null),
            ),
            ("source", w.get("source").cloned().unwrap_or(PValue::Null)),
            ("instrumentation_signature", sig),
            (
                "peak_live_bytes",
                sh.get("peak_live_bytes").cloned().unwrap_or(PValue::Null),
            ),
            (
                "peak_rss_kb",
                sh.get("peak_rss_kb").cloned().unwrap_or(PValue::Null),
            ),
            (
                "peak_cgroup_bytes",
                sh.get("peak_cgroup_bytes").cloned().unwrap_or(PValue::Null),
            ),
            (
                "peak_unique_nodes",
                sh.get("peak_unique_nodes").cloned().unwrap_or(PValue::Null),
            ),
            (
                "peak_total_nodes",
                sh.get("peak_total_nodes").cloned().unwrap_or(PValue::Null),
            ),
            (
                "peak_sharing_ratio",
                sh.get("peak_sharing_ratio")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "allocated_in_run_bytes",
                ba.get("allocated_in_run_bytes")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
        ]);
        let group = scaling_groups.get_mut(&key).unwrap();
        if let Some(PValue::Arr(runs)) = group.get_mut("runs") {
            runs.push(run);
        }
    }
    let mut scaling_groups_list: Vec<PValue> = scaling_groups.into_values().collect();
    scaling_groups_list.sort_by(|a, b| {
        let ka = a
            .get("group_key")
            .map(|g| g.dumps_compact(true, true))
            .unwrap_or_default();
        let kb = b
            .get("group_key")
            .map(|g| g.dumps_compact(true, true))
            .unwrap_or_default();
        ka.cmp(&kb)
    });
    for grp in scaling_groups_list.iter_mut() {
        let sigs: BTreeSet<String> = grp
            .get("runs")
            .and_then(PValue::as_arr)
            .map(|runs| {
                runs.iter()
                    .map(|r| {
                        r.get("instrumentation_signature")
                            .map(|s| s.dumps_compact(true, true))
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        let matched_instr = sigs.len() == 1;
        let run_count = grp
            .get("runs")
            .and_then(PValue::as_arr)
            .map(|r| r.len())
            .unwrap_or(0);
        grp.set("matched_instrumentation", PValue::Bool(matched_instr));
        grp.set("comparable", PValue::Bool(run_count > 1 && matched_instr));
    }

    let lifecycle = lifecycle_reference(root, lifecycle_receipt)?;
    let gates = build_default_gates(&workloads);
    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("generated_by", PValue::str(GENERATED_BY)),
        ("task", PValue::str(TASK)),
        (
            "phase_order",
            PValue::Arr(PHASE_ORDER.iter().map(|p| PValue::str(*p)).collect()),
        ),
        (
            "phase_definitions",
            PValue::obj(vec![
                (
                    "setup_rewrite",
                    PValue::str("Emitter pre-simulation rewrite/finalisation blocks (phase:answer_start, 00..04, init_finalisation)."),
                ),
                (
                    "symbolic_simulation",
                    PValue::str("Per-instruction symbolic simulation (sim_step:* and phase:05_play)."),
                ),
                (
                    "post_simulation_finalisation",
                    PValue::str("Post-simulation state/finalisation rewrites (phase:06..09)."),
                ),
                (
                    "bridge_arithmetic_normalisation",
                    PValue::str("Forward-Montgomery decoded-goal normalisation (phase:10_bridge and bridge:decoded:*)."),
                ),
                (
                    "bridge_final_justification",
                    PValue::str("Forward-Montgomery final justification / linear certificate close (other bridge:*)."),
                ),
                (
                    "answer_end",
                    PValue::str("Tactic-completion probe (phase:answer_end)."),
                ),
                (
                    "other_phase",
                    PValue::str("Any marker outside the defined classes."),
                ),
            ]),
        ),
        (
            "definitions",
            PValue::obj(vec![
                (
                    "unique_nodes",
                    PValue::str("Unique term nodes reachable from the measured roots (physical DAG nodes)."),
                ),
                (
                    "total_nodes",
                    PValue::str("Tree expansion node count without sharing (each occurrence counted)."),
                ),
                (
                    "shared_bytes",
                    PValue::str("Sum of block words * word size over unique term nodes."),
                ),
                (
                    "tree_bytes",
                    PValue::str("Tree expansion bytes without sharing (unique node block words counted per occurrence)."),
                ),
                ("sharing_ratio", PValue::str("total_nodes / unique_nodes.")),
                ("byte_sharing_ratio", PValue::str("tree_bytes / shared_bytes.")),
                (
                    "representation_amplification",
                    PValue::str("memory_after / memory_before at a boundary (GC live bytes)."),
                ),
                (
                    "live_state_amplification",
                    PValue::str("phase end live bytes / phase start live bytes."),
                ),
                (
                    "allocation_amplification",
                    PValue::str("allocated bytes / peak live or peak unique term bytes (see ratios)."),
                ),
                (
                    "non_root_retained_live_bytes_peak",
                    PValue::str("max(gc_live_bytes - unique_node_bytes) over markers; includes HOL kernel/loaded library state, proof/validation state and retained terms not in the measured roots. It is an upper-bound retention hook, not a claim that all of it is unnecessary."),
                ),
                (
                    "object_retention",
                    PValue::str("Inferred for tracked top-N object probe records: retained_at_end means the same (role, idx, structural hash) object was emitted at the final marker; reclaimed_before_end means its last emission preceded the final marker. This is not a kernel reference-count or heap-liveness proof."),
                ),
            ]),
        ),
        (
            "provenance",
            PValue::obj(vec![
                ("inputs", PValue::Arr(inputs)),
                ("lifecycle_perf_receipt", lifecycle),
                (
                    "tools",
                    PValue::obj(vec![
                        ("memory_ledger", PValue::str("tools/memory_ledger.py")),
                        (
                            "diagnosis_harness",
                            PValue::str("tools/tomont_memory_diagnosis.py"),
                        ),
                        (
                            "ocaml_probe",
                            PValue::str("tools/tomont_memory_probe.ml"),
                        ),
                        ("rss_sampler", PValue::str("tools/rss_sampler.py")),
                        ("cap_rss", PValue::str("tools/cap_rss.sh")),
                        ("mem_policy", PValue::str("tools/mem_policy.py")),
                    ]),
                ),
                ("protected_paths_read", PValue::Bool(false)),
                ("answer_text_read", PValue::Bool(false)),
                (
                    "proof_consultations_log",
                    PValue::str("research/axis-a/proof-consultations.jsonl"),
                ),
            ]),
        ),
        ("workloads", PValue::Arr(workloads)),
        ("matched_workloads", PValue::Arr(scaling_groups_list.clone())),
        (
            "scaling_hooks",
            PValue::obj(vec![
                (
                    "dimensions",
                    PValue::Arr(vec![
                        PValue::str("limb_width"),
                        PValue::str("instruction_count"),
                        PValue::str("max_relationships"),
                        PValue::str("marker_count"),
                    ]),
                ),
                (
                    "metrics",
                    PValue::Arr(
                        [
                            "peak_live_bytes",
                            "peak_rss_kb",
                            "peak_cgroup_bytes",
                            "allocated_in_run_bytes",
                            "peak_unique_nodes",
                            "peak_total_nodes",
                            "peak_sharing_ratio",
                            "peak_live_bytes_per_instruction",
                            "peak_live_bytes_per_limb",
                            "peak_live_bytes_per_relationship",
                        ]
                        .iter()
                        .map(|s| PValue::str(*s))
                        .collect(),
                    ),
                ),
                ("groups", PValue::Arr(scaling_groups_list)),
            ]),
        ),
        ("gates", gates),
        (
            "limits",
            PValue::Arr(vec![
                PValue::str("Term statistics cover roots presented to the probe (goal, assumption conclusions, hypotheses); loaded HOL Light kernel/library state is represented only through GC/RSS/cgroup metrics."),
                PValue::str("Term block size is estimated as 1 + Obj.size(Obj.repr term) words and excludes type nodes, theorem/validation closures and OCaml runtime headers beyond the term block."),
                PValue::str("Cumulative allocated bytes are GC counters since process start; deltas after the first marker isolate the run."),
                PValue::str("Cgroup memory.current includes page cache charged to the cgroup and is not identical to process RSS."),
                PValue::str("Cumulative GC time is not exposed by the OCaml Gc API; GC counts/word counters, process CPU time and explicit full-GC timing are reported instead."),
                PValue::str("Rust allocation profiling (e.g. DHAT/heaptrack) is not installed; emitter peak RSS via wait4 and emitted/phase-answer byte ratios are reported, with the exact profiler blocker recorded."),
                PValue::str("No matched equivalent baseline exists among the Stage-0 runs; scaling hooks and gate machinery are provided for future matched workloads, and cross-workload comparisons are labelled not comparable."),
            ]),
        ),
    ]))
}

fn value_num_opt(v: &PValue) -> Option<f64> {
    match v {
        PValue::Null => None,
        PValue::Int(i) => Some(*i as f64),
        PValue::UInt(u) => Some(*u as f64),
        PValue::Float(f) => Some(*f),
        PValue::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        PValue::Str(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn value_is_zero(v: &PValue) -> bool {
    match v {
        PValue::Int(i) => *i == 0,
        PValue::UInt(u) => *u == 0,
        PValue::Float(f) => *f == 0.0,
        PValue::Bool(b) => !*b,
        _ => false,
    }
}

struct GateOptions {
    peak_rss_factor: f64,
    peak_live_factor: f64,
    alloc_factor: f64,
    min_sharing_factor: f64,
    peak_cgroup_factor: f64,
    allow_cross_workload: bool,
    comparison_mode: String,
    gate_scope: String,
}

fn gate_measurements(
    baseline_path: &Path,
    candidate_path: &Path,
    root: &Path,
    opts: &GateOptions,
) -> Result<PValue, LedgerError> {
    if !matches!(
        opts.comparison_mode.as_str(),
        "permanent_pin" | "matched_policy_pair"
    ) {
        return Err(LedgerError::ComparisonRefusal(format!(
            "unknown comparison_mode {}",
            py_repr_string(&opts.comparison_mode)
        )));
    }
    if !matches!(opts.gate_scope.as_str(), "overall" | "runtime_stage") {
        return Err(LedgerError::ComparisonRefusal(format!(
            "unknown gate_scope {}",
            py_repr_string(&opts.gate_scope)
        )));
    }
    let (baseline_doc, baseline_rel) = load_measurement(baseline_path, root)?;
    let baseline = analyze_measurement(&baseline_doc, Some(&baseline_rel))?;
    let (candidate_doc, candidate_rel) = load_measurement(candidate_path, root)?;
    let candidate = analyze_measurement(&candidate_doc, Some(&candidate_rel))?;
    let baseline_meta = measurement_meta(&baseline_doc);
    let candidate_meta = measurement_meta(&candidate_doc);
    let policy_b_sig = compile_memory_policy_signature(&baseline_meta);
    let policy_c_sig = compile_memory_policy_signature(&candidate_meta);
    let policy_b = compile_memory_policy_info(&baseline_meta);
    let policy_c = compile_memory_policy_info(&candidate_meta);

    let candidate_workload = candidate.get_str("workload");
    let mut pin_entry = pinned_baseline(candidate_workload);
    if opts.comparison_mode == "permanent_pin" {
        pin_entry = verify_pinned_baseline(
            candidate_workload,
            baseline_path,
            root,
            Some(&baseline_doc),
            Some(&baseline),
        )?;
    } else {
        if let Some(entry) = &pin_entry {
            let pin_path = pinned_baseline_path(entry, root);
            verify_pinned_baseline(candidate_workload, &pin_path, root, None, None)?;
        }
        if policy_b_sig.is_none() || policy_c_sig.is_none() {
            return Err(LedgerError::ComparisonRefusal(format!(
                "matched_policy_pair requires both measurements to record an identical compile_memory_policy; baseline={} candidate={}",
                py_str(policy_b.get("interpretation").unwrap_or(&PValue::Null)),
                py_str(policy_c.get("interpretation").unwrap_or(&PValue::Null))
            )));
        }
        if policy_b_sig != policy_c_sig {
            return Err(LedgerError::ComparisonRefusal(format!(
                "matched_policy_pair requires identical compile_memory_policy: baseline={} candidate={}",
                py_str(policy_b_sig.as_ref().unwrap()),
                py_str(policy_c_sig.as_ref().unwrap())
            )));
        }
    }

    let compare_key = |w: &PValue| -> Vec<PValue> {
        let sh = w
            .get("scaling_hooks")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        vec![
            w.get("task").cloned().unwrap_or(PValue::Null),
            w.get("arch").cloned().unwrap_or(PValue::Null),
            w.get("op").cloned().unwrap_or(PValue::Null),
            sh.get("limb_width").cloned().unwrap_or(PValue::Null),
            sh.get("instruction_count").cloned().unwrap_or(PValue::Null),
        ]
    };
    let matched = compare_key(&baseline) == compare_key(&candidate);
    let sig_b = match baseline.get("instrumentation_signature") {
        Some(v) if truthy(v) => v.clone(),
        _ => instrumentation_signature(&PValue::obj(vec![(
            "options",
            baseline
                .get("options")
                .cloned()
                .unwrap_or_else(|| PValue::obj(vec![])),
        )])),
    };
    let sig_c = match candidate.get("instrumentation_signature") {
        Some(v) if truthy(v) => v.clone(),
        _ => instrumentation_signature(&PValue::obj(vec![(
            "options",
            candidate
                .get("options")
                .cloned()
                .unwrap_or_else(|| PValue::obj(vec![])),
        )])),
    };
    let matched_instrumentation = sig_b == sig_c;
    let compile_policy_matched =
        sig_b.get("compile_memory_policy") == sig_c.get("compile_memory_policy");
    let b_recorded = policy_b.get_bool("recorded").unwrap_or(false);
    let c_recorded = policy_c.get_bool("recorded").unwrap_or(false);
    let compile_policy_classification = if b_recorded && c_recorded {
        if compile_policy_matched {
            "matched"
        } else {
            "mismatch"
        }
    } else if !b_recorded && !c_recorded {
        "both_unrecorded_legacy_default_assumed"
    } else {
        "mismatch_recorded_vs_unrecorded"
    };

    let tax_b = extract_measurement_taxonomy(&baseline_doc, Some(&baseline), Some(&baseline_rel))?;
    let tax_c =
        extract_measurement_taxonomy(&candidate_doc, Some(&candidate), Some(&candidate_rel))?;
    let methodology = taxonomy_comparability(&tax_b, &tax_c);
    let taxonomy_ok = methodology.get_bool("schema_ok").unwrap_or(false);
    let stage_b = runtime_stage_attribution_info(&baseline_doc, Some(&baseline));
    let stage_c = runtime_stage_attribution_info(&candidate_doc, Some(&candidate));
    let stage_b_avail = stage_b.get_bool("available").unwrap_or(false);
    let stage_c_avail = stage_c.get_bool("available").unwrap_or(false);
    let stage_ok = stage_b_avail && stage_c_avail;

    let mut comparability_reasons: Vec<String> = Vec::new();
    if !matched {
        comparability_reasons.push("workload_or_scaling_key_mismatch".to_string());
    }
    if !matched_instrumentation {
        if !compile_policy_matched {
            comparability_reasons.push(format!(
                "compile_memory_policy_mismatch: baseline={} candidate={}",
                py_str(policy_b.get("interpretation").unwrap_or(&PValue::Null)),
                py_str(policy_c.get("interpretation").unwrap_or(&PValue::Null))
            ));
        }
        if sig_b.get("probe_source_sha256") != sig_c.get("probe_source_sha256") {
            comparability_reasons.push("probe_source_mismatch".to_string());
        }
        if sig_b.get("patch_profile") != sig_c.get("patch_profile") {
            comparability_reasons.push("patch_profile_mismatch".to_string());
        }
        if sig_b.get("options") != sig_c.get("options") {
            comparability_reasons.push("instrumentation_options_mismatch".to_string());
        }
    }
    if !taxonomy_ok {
        comparability_reasons.push("taxonomy_schema_invalid".to_string());
    }
    if opts.gate_scope == "runtime_stage" {
        let reasons_text = |info: &PValue| -> String {
            let joined = info
                .get("reasons")
                .and_then(PValue::as_arr)
                .map(|a| {
                    a.iter()
                        .filter_map(PValue::as_str)
                        .collect::<Vec<_>>()
                        .join("; ")
                })
                .unwrap_or_default();
            if joined.is_empty() {
                "unavailable".to_string()
            } else {
                joined
            }
        };
        if !stage_b_avail {
            comparability_reasons.push(format!(
                "runtime_stage_attribution_unavailable: baseline: {}",
                reasons_text(&stage_b)
            ));
        }
        if !stage_c_avail {
            comparability_reasons.push(format!(
                "runtime_stage_attribution_unavailable: candidate: {}",
                reasons_text(&stage_c)
            ));
        }
    }
    let base_comparable = matched && matched_instrumentation && taxonomy_ok;
    let comparable = (base_comparable || (opts.allow_cross_workload && taxonomy_ok))
        && (if opts.gate_scope == "runtime_stage" {
            stage_ok
        } else {
            true
        });
    if opts.comparison_mode == "matched_policy_pair" && !base_comparable {
        let detail = if comparability_reasons.is_empty() {
            "not matched".to_string()
        } else {
            comparability_reasons.join("; ")
        };
        return Err(LedgerError::ComparisonRefusal(format!(
            "matched_policy_pair requires matched workload, instrumentation and taxonomy; {detail}"
        )));
    }

    let metric_pair =
        |name: &str, bval: PValue, cval: PValue, direction: &str, threshold: String| -> PValue {
            let mut ok: Option<bool> = None;
            let status;
            if bval.is_null() || cval.is_null() || value_is_zero(&bval) {
                status = "not_applicable_missing_metric";
            } else {
                let bv = value_num_opt(&bval).unwrap_or(0.0);
                let cv = value_num_opt(&cval).unwrap_or(0.0);
                if direction == "le" {
                    let factor = if name == "peak_rss_kb" {
                        opts.peak_rss_factor
                    } else if name == "peak_live_bytes" {
                        opts.peak_live_factor
                    } else if name == "allocated_in_run_bytes" {
                        opts.alloc_factor
                    } else {
                        opts.peak_cgroup_factor
                    };
                    ok = Some(cv <= bv * factor);
                } else {
                    ok = Some(cv >= bv * opts.min_sharing_factor);
                }
                status = if ok.unwrap_or(false) { "pass" } else { "fail" };
            }
            PValue::obj(vec![
                ("metric", PValue::str(name)),
                ("baseline", bval),
                ("candidate", cval),
                ("direction", PValue::str(direction)),
                ("threshold", PValue::Str(threshold)),
                ("status", PValue::str(status)),
                (
                    "pass",
                    match ok {
                        Some(b) => PValue::Bool(b),
                        None => PValue::Null,
                    },
                ),
            ])
        };
    let ba_b = baseline
        .get("bytes_accounting")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let ba_c = candidate
        .get("bytes_accounting")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let sh_b = baseline
        .get("scaling_hooks")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let sh_c = candidate
        .get("scaling_hooks")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let get_ba = |obj: &PValue, key: &str| obj.get(key).cloned().unwrap_or(PValue::Null);
    let get_sh = |obj: &PValue, key: &str| obj.get(key).cloned().unwrap_or(PValue::Null);

    let mut cgroup_metric: PValue;
    if opts.gate_scope == "runtime_stage" {
        let stage_b_val = if stage_b_avail {
            stage_b.get("value").cloned().unwrap_or(PValue::Null)
        } else {
            PValue::Null
        };
        let stage_c_val = if stage_c_avail {
            stage_c.get("value").cloned().unwrap_or(PValue::Null)
        } else {
            PValue::Null
        };
        let threshold = format!(
            "candidate <= {:.4} * baseline (supplemental runtime-stage sampled cgroup; excludes harness compile stage)",
            opts.peak_cgroup_factor
        );
        cgroup_metric = metric_pair(
            RUNTIME_STAGE_METRIC,
            stage_b_val.clone(),
            stage_c_val.clone(),
            "le",
            threshold,
        );
        cgroup_metric.set("source_field", PValue::str(RUNTIME_STAGE_SOURCE_FIELD));
        cgroup_metric.set(
            "scope",
            PValue::str("runtime_stage_sampled_max_current_after_build_boundary"),
        );
        cgroup_metric.set("baseline_available", PValue::Bool(stage_b_avail));
        cgroup_metric.set("candidate_available", PValue::Bool(stage_c_avail));
        cgroup_metric.set(
            "baseline_status",
            stage_b.get("status").cloned().unwrap_or(PValue::Null),
        );
        cgroup_metric.set(
            "candidate_status",
            stage_c.get("status").cloned().unwrap_or(PValue::Null),
        );
        if stage_b_avail && stage_c_avail {
            cgroup_metric.set("ratio", ratio_pv(Some(&stage_c_val), Some(&stage_b_val)));
        } else {
            cgroup_metric.set("status", PValue::str("not_comparable"));
            cgroup_metric.set("pass", PValue::Null);
            let mut reasons_all: Vec<String> = Vec::new();
            if let Some(a) = stage_b.get("reasons").and_then(PValue::as_arr) {
                for r in a {
                    if let Some(s) = r.as_str() {
                        reasons_all.push(format!("baseline: {s}"));
                    }
                }
            }
            if let Some(a) = stage_c.get("reasons").and_then(PValue::as_arr) {
                for r in a {
                    if let Some(s) = r.as_str() {
                        reasons_all.push(format!("candidate: {s}"));
                    }
                }
            }
            let reason = if reasons_all.is_empty() {
                "runtime-stage cgroup attribution unavailable".to_string()
            } else {
                reasons_all.join("; ")
            };
            cgroup_metric.set("reason", PValue::Str(reason));
        }
    } else {
        let threshold = format!("candidate <= {:.4} * baseline", opts.peak_cgroup_factor);
        cgroup_metric = metric_pair(
            "peak_cgroup_bytes",
            get_ba(&ba_b, "cgroup_peak_bytes"),
            get_ba(&ba_c, "cgroup_peak_bytes"),
            "le",
            threshold,
        );
        cgroup_metric.set(
            "scope",
            PValue::str("whole_capture_including_compile_stage"),
        );
        let b = get_ba(&ba_b, "cgroup_peak_bytes");
        let c = get_ba(&ba_c, "cgroup_peak_bytes");
        cgroup_metric.set("ratio", ratio_pv(Some(&c), Some(&b)));
    }
    let mut metrics: Vec<PValue> = vec![
        metric_pair(
            "peak_live_bytes",
            get_ba(&ba_b, "peak_live_bytes"),
            get_ba(&ba_c, "peak_live_bytes"),
            "le",
            format!("candidate <= {:.4} * baseline", opts.peak_live_factor),
        ),
        metric_pair(
            "peak_rss_kb",
            get_ba(&ba_b, "peak_rss_kb"),
            get_ba(&ba_c, "peak_rss_kb"),
            "le",
            format!("candidate <= {:.4} * baseline", opts.peak_rss_factor),
        ),
        metric_pair(
            "allocated_in_run_bytes",
            get_ba(&ba_b, "allocated_in_run_bytes"),
            get_ba(&ba_c, "allocated_in_run_bytes"),
            "le",
            format!("candidate <= {:.4} * baseline", opts.alloc_factor),
        ),
        cgroup_metric,
        metric_pair(
            "peak_sharing_ratio",
            get_sh(&sh_b, "peak_sharing_ratio"),
            get_sh(&sh_c, "peak_sharing_ratio"),
            "ge",
            format!("candidate >= {:.4} * baseline", opts.min_sharing_factor),
        ),
    ];
    if !comparable {
        for m in metrics.iter_mut() {
            m.set("status", PValue::str("not_comparable"));
            m.set("pass", PValue::Null);
        }
    }
    let overall = if !comparable {
        "not_comparable"
    } else if metrics.iter().all(|m| m.get_bool("pass").unwrap_or(false)) {
        "pass"
    } else {
        "fail"
    };
    let mut reference_metrics: Vec<PValue> = Vec::new();
    if opts.gate_scope == "runtime_stage" {
        let ob = get_ba(&ba_b, "cgroup_peak_bytes");
        let oc = get_ba(&ba_c, "cgroup_peak_bytes");
        reference_metrics.push(PValue::obj(vec![
            ("metric", PValue::str("peak_cgroup_bytes")),
            ("baseline", ob.clone()),
            ("candidate", oc.clone()),
            ("ratio", ratio_pv(Some(&oc), Some(&ob))),
            (
                "scope",
                PValue::str("whole_capture_including_compile_stage"),
            ),
            (
                "status",
                PValue::str("informational_excluded_from_runtime_stage_scope"),
            ),
            ("pass", PValue::Null),
            ("gating", PValue::Bool(false)),
            (
                "threshold",
                PValue::str(
                    "not applied in runtime_stage scope; overall gate scope remains authoritative",
                ),
            ),
        ]));
    }
    let gate_scope_info = PValue::obj(vec![
        ("gate_scope", PValue::Str(opts.gate_scope.clone())),
        (
            "supplemental",
            PValue::Bool(opts.gate_scope == "runtime_stage"),
        ),
        (
            "cgroup_metric",
            PValue::str(if opts.gate_scope == "runtime_stage" {
                RUNTIME_STAGE_METRIC
            } else {
                "peak_cgroup_bytes"
            }),
        ),
        (
            "cgroup_scope",
            PValue::str(if opts.gate_scope == "runtime_stage" {
                "runtime_stage_sampled_max_current_after_build_boundary_excluding_compile_stage"
            } else {
                "whole_capture_including_compile_stage"
            }),
        ),
        ("permanent_pin_scope", PValue::str("overall")),
        ("decision_record", PValue::str(GATE_SCOPE_DECISION)),
        (
            "fail_closed_policy",
            PValue::str("runtime-stage metric is not_comparable when stage attribution is missing, malformed, stale or inconsistent; never inferred"),
        ),
    ]);
    let pin_summary: PValue = match &pin_entry {
        Some(entry) => PValue::obj(vec![
            (
                "workload",
                entry.get("workload").cloned().unwrap_or(PValue::Null),
            ),
            ("path", entry.get("path").cloned().unwrap_or(PValue::Null)),
            (
                "sha256",
                entry.get("sha256").cloned().unwrap_or(PValue::Null),
            ),
            (
                "source",
                entry.get("source").cloned().unwrap_or(PValue::Null),
            ),
            (
                "expected_metrics",
                entry
                    .get("expected_metrics")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
        ]),
        None => PValue::Null,
    };
    let baseline_sha = sha256_file(baseline_path)
        .map_err(|e| LedgerError::Other(format!("{}: {e}", baseline_path.display())))?;
    let candidate_sha = sha256_file(candidate_path)
        .map_err(|e| LedgerError::Other(format!("{}: {e}", candidate_path.display())))?;
    Ok(PValue::obj(vec![
        ("schema", PValue::str(GATE_SCHEMA)),
        ("generated_by", PValue::str(GENERATED_BY)),
        ("task", PValue::str(TASK)),
        ("comparison_mode", PValue::Str(opts.comparison_mode.clone())),
        ("gate_scope", PValue::Str(opts.gate_scope.clone())),
        ("gate_scope_info", gate_scope_info),
        (
            "inputs",
            PValue::obj(vec![
                (
                    "baseline",
                    PValue::obj(vec![
                        ("path", PValue::Str(rel_or_str(baseline_path, root))),
                        ("sha256", PValue::Str(baseline_sha)),
                        (
                            "workload",
                            baseline.get("workload").cloned().unwrap_or(PValue::Null),
                        ),
                        ("task", baseline.get("task").cloned().unwrap_or(PValue::Null)),
                    ]),
                ),
                (
                    "candidate",
                    PValue::obj(vec![
                        ("path", PValue::Str(rel_or_str(candidate_path, root))),
                        ("sha256", PValue::Str(candidate_sha)),
                        (
                            "workload",
                            candidate.get("workload").cloned().unwrap_or(PValue::Null),
                        ),
                        ("task", candidate.get("task").cloned().unwrap_or(PValue::Null)),
                    ]),
                ),
            ]),
        ),
        ("matched_workload", PValue::Bool(matched)),
        (
            "matched_instrumentation",
            PValue::Bool(matched_instrumentation),
        ),
        ("comparable", PValue::Bool(comparable)),
        (
            "comparability_reasons",
            PValue::Arr(comparability_reasons.into_iter().map(PValue::Str).collect()),
        ),
        (
            "allow_cross_workload",
            PValue::Bool(opts.allow_cross_workload),
        ),
        (
            "baseline_pin",
            if opts.comparison_mode == "permanent_pin" {
                pin_summary.clone()
            } else {
                PValue::Null
            },
        ),
        ("permanent_pin", pin_summary),
        (
            "permanent_pin_verified",
            PValue::Bool(pin_entry.is_some()),
        ),
        (
            "baseline_is_permanent_pin",
            PValue::Bool(opts.comparison_mode == "permanent_pin" && pin_entry.is_some()),
        ),
        (
            "instrumentation",
            PValue::obj(vec![
                ("baseline", sig_b),
                ("candidate", sig_c),
                (
                    "compile_memory_policy",
                    PValue::obj(vec![
                        ("baseline", policy_b),
                        ("candidate", policy_c),
                        ("matched", PValue::Bool(compile_policy_matched)),
                        (
                            "classification",
                            PValue::str(compile_policy_classification),
                        ),
                    ]),
                ),
            ]),
        ),
        ("taxonomy", methodology),
        (
            "cgroup_stage_attribution",
            PValue::obj(vec![
                ("baseline", stage_b),
                ("candidate", stage_c),
                ("metric", PValue::str(RUNTIME_STAGE_METRIC)),
                ("source_field", PValue::str(RUNTIME_STAGE_SOURCE_FIELD)),
                ("fail_closed", PValue::Bool(true)),
            ]),
        ),
        (
            "thresholds",
            PValue::obj(vec![
                ("peak_rss_factor", PValue::Float(opts.peak_rss_factor)),
                ("peak_live_factor", PValue::Float(opts.peak_live_factor)),
                ("alloc_factor", PValue::Float(opts.alloc_factor)),
                (
                    "min_sharing_factor",
                    PValue::Float(opts.min_sharing_factor),
                ),
                (
                    "peak_cgroup_factor",
                    PValue::Float(opts.peak_cgroup_factor),
                ),
            ]),
        ),
        ("metrics", PValue::Arr(metrics)),
        ("reference_metrics", PValue::Arr(reference_metrics)),
        ("overall", PValue::str(overall)),
        (
            "adjudication",
            PValue::obj(vec![
                (
                    "method",
                    PValue::str(
                        "recomputed from raw measurement files by tools/memory_ledger.py gate; no stored ledger trusted",
                    ),
                ),
                ("independent_of_ledger", PValue::Bool(true)),
            ]),
        ),
    ]))
}

pub fn validate_ledger(doc: &PValue) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    if doc.as_obj().is_none() {
        return vec!["ledger is not an object".to_string()];
    }
    for key in [
        "schema",
        "generated_by",
        "task",
        "phase_order",
        "phase_definitions",
        "definitions",
        "provenance",
        "workloads",
        "matched_workloads",
        "scaling_hooks",
        "gates",
        "limits",
    ] {
        if !has_key(doc, key) {
            problems.push(format!("missing key: {key}"));
        }
    }
    if doc.get_str("schema") != Some(SCHEMA) {
        problems.push("wrong schema".to_string());
    }
    if doc.get_str("generated_by") != Some(GENERATED_BY) {
        problems.push("wrong generated_by".to_string());
    }
    if doc.get_str("task") != Some(TASK) {
        problems.push("wrong task".to_string());
    }
    let wls = doc.get("workloads").and_then(PValue::as_arr);
    let Some(wls) = wls else {
        problems.push("workloads must be a non-empty list".to_string());
        return problems;
    };
    if wls.is_empty() {
        problems.push("workloads must be a non-empty list".to_string());
        return problems;
    }
    for (idx, w) in wls.iter().enumerate() {
        if w.as_obj().is_none() {
            problems.push(format!("workload {idx} is not an object"));
            continue;
        }
        if let Some(tax) = w.get("measurement_taxonomy") {
            for p in validate_taxonomy_workload(tax) {
                problems.push(format!("workload {idx} taxonomy: {p}"));
            }
        }
        for key in [
            "workload",
            "task",
            "bytes_accounting",
            "phase_accounting",
            "hotspot",
            "amplification",
            "memory_per_relationship",
            "object_ledger",
            "accounting",
            "scaling_hooks",
        ] {
            if !has_key(w, key) {
                problems.push(format!("workload {idx} missing {key}"));
            }
        }
        let acct = w
            .get("accounting")
            .and_then(PValue::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        if !acct.is_empty() {
            let seqs: Vec<i64> = acct
                .iter()
                .map(|a| num_with_default(a.get("seq"), 0).as_i64())
                .collect();
            let mut sorted_seqs = seqs.clone();
            sorted_seqs.sort();
            if seqs != sorted_seqs {
                problems.push(format!("workload {idx} markers not sorted by seq"));
            }
            let peak = acct
                .iter()
                .map(|a| {
                    let v = a.get("gc_live_bytes").cloned().unwrap_or(PValue::Null);
                    if truthy(&v) {
                        num(Some(&v)).as_i64()
                    } else {
                        0
                    }
                })
                .max()
                .unwrap_or(0);
            if let Some(recorded) = w
                .get("bytes_accounting")
                .and_then(|b| b.get("peak_live_bytes_quick"))
                .filter(|v| !v.is_null())
            {
                if num(Some(recorded)).as_i64() != peak {
                    problems.push(format!("workload {idx} peak_live_bytes_quick mismatch"));
                }
            }
            let full_vals: Vec<i64> = acct
                .iter()
                .map(|a| {
                    let v = a.get("gc_full_live_bytes").cloned().unwrap_or(PValue::Null);
                    let raw = if truthy(&v) {
                        num(Some(&v)).as_i64()
                    } else {
                        -1
                    };
                    raw
                })
                .filter(|v| *v >= 0)
                .collect();
            if !full_vals.is_empty() {
                if let Some(rec_full) = w
                    .get("bytes_accounting")
                    .and_then(|b| b.get("peak_live_bytes_full_gc"))
                    .filter(|v| !v.is_null())
                {
                    if num(Some(rec_full)).as_i64() != *full_vals.iter().max().unwrap() {
                        problems.push(format!("workload {idx} peak_live_bytes_full_gc mismatch"));
                    }
                }
            }
        }
        let empty = PValue::obj(vec![]);
        let obj_ledger = w
            .get("object_ledger")
            .filter(|v| v.as_obj().is_some())
            .unwrap_or(&empty);
        let objects = obj_ledger
            .get("objects")
            .and_then(PValue::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let tracked = obj_ledger
            .get("tracked_object_count")
            .cloned()
            .unwrap_or(PValue::Null);
        if tracked != PValue::Int(objects.len() as i64) {
            problems.push(format!("workload {idx} object count mismatch"));
        }
        for o in &objects {
            for key in [
                "object_id",
                "role",
                "creation_seq",
                "last_seen_seq",
                "retention",
            ] {
                if !has_key(o, key) {
                    problems.push(format!("workload {idx} object missing {key}"));
                    break;
                }
            }
        }
    }
    problems
}

fn py_str_md(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => py_float_repr(*f),
        PValue::Str(s) => s.clone(),
        other => py_repr(other),
    }
}

fn fmt3(value: f64) -> String {
    format!("{value:.3}")
}

fn mib_value(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "-".to_string(),
        Some(v) => fmt3(num(Some(v)).as_f64() / (1024.0 * 1024.0)),
    }
}

pub fn render_markdown(doc: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Mathematical memory ledger (T11.123.2)".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- schema: `{}`",
        doc.get_str("schema").unwrap_or("")
    ));
    lines.push(format!(
        "- generated_by: `{}`",
        doc.get_str("generated_by").unwrap_or("")
    ));
    lines.push(format!("- task: `{}`", doc.get_str("task").unwrap_or("")));
    lines.push("- calibration: aggregate probe measurements only; no answer text, no protected proof paths".to_string());
    lines.push(String::new());
    lines.push("## Inputs".to_string());
    lines.push(String::new());
    lines.push("| path | sha256 | bytes | role |".to_string());
    lines.push("|---|---|---:|---|".to_string());
    let prov = doc
        .get("provenance")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    if let Some(inputs) = prov.get("inputs").and_then(PValue::as_arr) {
        for inp in inputs {
            lines.push(format!(
                "| `{}` | `{}` | {} | {} |",
                inp.get_str("path").unwrap_or(""),
                inp.get_str("sha256").unwrap_or(""),
                num(inp.get("bytes")).as_i64(),
                py_str_md(inp.get("role").unwrap_or(&PValue::Null))
            ));
        }
    }
    let lpr = prov
        .get("lifecycle_perf_receipt")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(String::new());
    if lpr.get_bool("present").unwrap_or(false) {
        lines.push(format!(
            "Lifecycle performance infrastructure: `{}` schema={} sha256=`{}` (read-only reference)",
            py_str_md(lpr.get("path").unwrap_or(&PValue::Null)),
            py_str_md(lpr.get("schema").unwrap_or(&PValue::Null)),
            py_str_md(lpr.get("sha256").unwrap_or(&PValue::Null))
        ));
    } else {
        lines.push("Lifecycle performance infrastructure: not present".to_string());
    }
    lines.push(String::new());
    lines.push("## Workload peaks".to_string());
    lines.push(String::new());
    lines.push("| workload | task | markers | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | peak sharing | alloc (GiB) | hotspot |".to_string());
    lines.push("|---|---|---:|---:|---:|---:|---:|---:|---:|---|".to_string());
    let workloads = doc.get("workloads").and_then(PValue::as_arr).unwrap_or(&[]);
    for w in workloads {
        let empty = PValue::obj(vec![]);
        let ba = w
            .get("bytes_accounting")
            .filter(|v| v.as_obj().is_some())
            .unwrap_or(&empty);
        let sh = w
            .get("scaling_hooks")
            .filter(|v| v.as_obj().is_some())
            .unwrap_or(&empty);
        let peak_rss = match ba.get("peak_rss_kb") {
            None | Some(PValue::Null) => "-".to_string(),
            Some(v) => {
                let val = if truthy(v) {
                    num(Some(v)).as_f64() * 1024.0
                } else {
                    0.0
                };
                fmt3(val / (1024.0 * 1024.0))
            }
        };
        let alloc = if truthy(ba.get("allocated_in_run_bytes").unwrap_or(&PValue::Null)) {
            num(ba.get("allocated_in_run_bytes")).as_f64()
        } else {
            0.0
        };
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {} |",
            py_str_md(w.get("workload").unwrap_or(&PValue::Null)),
            py_str_md(w.get("task").unwrap_or(&PValue::Null)),
            py_str_md(w.get("marker_count").unwrap_or(&PValue::Null)),
            mib_value(ba.get("peak_live_bytes_quick")),
            mib_value(ba.get("peak_live_bytes_full_gc")),
            peak_rss,
            mib_value(ba.get("cgroup_peak_bytes")),
            py_str_md(sh.get("peak_sharing_ratio").unwrap_or(&PValue::Null)),
            fmt3(alloc / 1073741824.0),
            py_str_md(
                w.get("hotspot")
                    .and_then(|h| h.get("mechanism"))
                    .unwrap_or(&PValue::Null)
            )
        ));
    }
    lines.push(String::new());
    lines.push("## Phase accounting".to_string());
    for w in workloads {
        lines.push(String::new());
        lines.push(format!(
            "### {} (`{}`)",
            py_str_md(w.get("workload").unwrap_or(&PValue::Null)),
            py_str_md(w.get("task").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
        lines.push("| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |".to_string());
        lines.push("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|".to_string());
        for p in w
            .get("phase_accounting")
            .and_then(PValue::as_arr)
            .unwrap_or(&[])
        {
            let peak_rss = if truthy(p.get("peak_rss_kb").unwrap_or(&PValue::Null)) {
                num(p.get("peak_rss_kb")).as_f64() * 1024.0
            } else {
                0.0
            };
            lines.push(format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {}/{} | {} | {} |",
                py_str_md(p.get("phase").unwrap_or(&PValue::Null)),
                py_str_md(p.get("marker_count").unwrap_or(&PValue::Null)),
                py_str_md(p.get("wall_delta_s").unwrap_or(&PValue::Null)),
                fmt3(num(p.get("alloc_delta_bytes")).as_f64() / (1024.0 * 1024.0)),
                mib_value(p.get("start_live_bytes")),
                mib_value(p.get("end_live_bytes")),
                mib_value(p.get("peak_live_bytes")),
                mib_value(p.get("peak_full_live_bytes")),
                mib_value(Some(&PValue::Float(peak_rss))),
                mib_value(p.get("peak_cgroup_current_bytes")),
                py_str_md(p.get("max_unique_nodes").unwrap_or(&PValue::Null)),
                py_str_md(p.get("max_total_nodes").unwrap_or(&PValue::Null)),
                py_str_md(p.get("max_sharing_ratio").unwrap_or(&PValue::Null)),
                py_str_md(p.get("live_state_amplification").unwrap_or(&PValue::Null)),
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Hotspot and mechanism".to_string());
    lines.push(String::new());
    for w in workloads {
        let h = w
            .get("hotspot")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        lines.push(format!(
            "### {}",
            py_str_md(w.get("workload").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
        lines.push(format!(
            "- mechanism: **{}**",
            py_str_md(h.get("mechanism").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- detail: {}",
            py_str_md(h.get("detail").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- last marker: `{}`",
            py_str_md(h.get("last_marker").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- max live jump: `{}`",
            py_str_md(h.get("max_live_jump_marker").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- max full-GC live jump: `{}`",
            py_str_md(h.get("max_full_live_jump_marker").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- max allocation jump: `{}`",
            py_str_md(h.get("max_alloc_jump_marker").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- max sharing-ratio jump: `{}`",
            py_str_md(h.get("max_sharing_jump_marker").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- has force-atom prove marker: `{}`",
            py_str_md(
                h.get("has_force_atom_prove_marker")
                    .unwrap_or(&PValue::Null)
            )
        ));
        lines.push(format!(
            "- RSS max bytes: `{}`; cgroup peak bytes: `{}`; oom_kill: `{}`",
            py_str_md(h.get("rss_max_bytes").unwrap_or(&PValue::Null)),
            py_str_md(h.get("cgroup_peak_bytes").unwrap_or(&PValue::Null)),
            py_str_md(h.get("cgroup_events_oom_kill").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- post-last-marker growth bytes: `{}`; tail slope MiB/s: `{}`",
            py_str_md(
                h.get("post_last_marker_unmeasured_growth_bytes")
                    .unwrap_or(&PValue::Null)
            ),
            py_str_md(h.get("rss_tail_slope_mib_per_s").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- trace tail labels: `{}`",
            py_str_md(h.get("trace_tail_labels").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
    }
    lines.push("## Object lifecycle summary".to_string());
    lines.push(String::new());
    for w in workloads {
        let ol = w
            .get("object_ledger")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        lines.push(format!(
            "### {}",
            py_str_md(w.get("workload").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
        lines.push(format!(
            "- tracked objects: {}; retained at end: {}; reclaimed before end: {}",
            py_str_md(ol.get("tracked_object_count").unwrap_or(&PValue::Null)),
            py_str_md(ol.get("retained_at_end_count").unwrap_or(&PValue::Null)),
            py_str_md(
                ol.get("reclaimed_before_end_count")
                    .unwrap_or(&PValue::Null)
            )
        ));
        lines.push(format!(
            "- note: {}",
            py_str_md(ol.get("note").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
        lines.push("| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |".to_string());
        lines.push("|---|---|---:|---:|---:|---|---:|---:|---:|---:|".to_string());
        for o in ol
            .get("top_by_peak_unique_bytes")
            .and_then(PValue::as_arr)
            .unwrap_or(&[])
        {
            let retained = o
                .get("retention")
                .and_then(|r| r.get("retained_at_end"))
                .map(py_str_md)
                .unwrap_or_else(|| "None".to_string());
            lines.push(format!(
                "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                py_str_md(o.get("object_id").unwrap_or(&PValue::Null)),
                py_str_md(o.get("role").unwrap_or(&PValue::Null)),
                py_str_md(o.get("idx").unwrap_or(&PValue::Null)),
                py_str_md(o.get("creation_seq").unwrap_or(&PValue::Null)),
                py_str_md(o.get("last_seen_seq").unwrap_or(&PValue::Null)),
                retained,
                py_str_md(o.get("peak_unique_bytes").unwrap_or(&PValue::Null)),
                py_str_md(o.get("peak_tree_bytes").unwrap_or(&PValue::Null)),
                py_str_md(o.get("peak_depth").unwrap_or(&PValue::Null)),
                py_str_md(o.get("peak_dep_edges").unwrap_or(&PValue::Null))
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Amplification and memory per relationship".to_string());
    lines.push(String::new());
    for w in workloads {
        let amp = w
            .get("amplification")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let mpr = w
            .get("memory_per_relationship")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        lines.push(format!(
            "### {}",
            py_str_md(w.get("workload").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
        lines.push(format!(
            "- allocation to peak live ratio: `{}`",
            py_str_md(
                amp.get("allocation_to_peak_unique_ratio")
                    .unwrap_or(&PValue::Null)
            )
        ));
        lines.push(format!(
            "- peak live to startup live ratio: `{}`",
            py_str_md(
                amp.get("peak_live_to_startup_live_ratio")
                    .unwrap_or(&PValue::Null)
            )
        ));
        lines.push(format!(
            "- peak unique term bytes: `{}`; peak tree bytes: `{}`",
            py_str_md(amp.get("peak_unique_bytes").unwrap_or(&PValue::Null)),
            py_str_md(amp.get("peak_tree_bytes").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- least sharing item: `{}`",
            py_str_md(
                amp.get("least_sharing_ratio_at_high_depth")
                    .unwrap_or(&PValue::Null)
            )
        ));
        lines.push(format!(
            "- peak relationship marker: `{}`",
            py_str_md(mpr.get("peak_relationship_marker").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- max assumption-term unique bytes: `{}`; max theorem unique bytes: `{}`",
            py_str_md(
                mpr.get("max_largest_asl_term_unique_bytes")
                    .unwrap_or(&PValue::Null)
            ),
            py_str_md(mpr.get("max_thm_max_unique_bytes").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- top live amplification boundaries: `{}`",
            py_str_md(
                amp.get("top_live_amplification_boundaries")
                    .unwrap_or(&PValue::Null)
            )
        ));
        lines.push(String::new());
    }
    lines.push("## Matched workloads and scaling hooks".to_string());
    lines.push(String::new());
    for grp in doc
        .get("matched_workloads")
        .and_then(PValue::as_arr)
        .unwrap_or(&[])
    {
        let runs_len = grp
            .get("runs")
            .and_then(PValue::as_arr)
            .map(|r| r.len())
            .unwrap_or(0);
        lines.push(format!(
            "- key `{}` comparable={} matched_instrumentation={} runs={}",
            py_str_md(grp.get("group_key").unwrap_or(&PValue::Null)),
            py_str_md(grp.get("comparable").unwrap_or(&PValue::Null)),
            py_str_md(grp.get("matched_instrumentation").unwrap_or(&PValue::Null)),
            runs_len
        ));
    }
    lines.push(String::new());
    lines.push("## Lifetimes / limits".to_string());
    lines.push(String::new());
    for limit in doc.get("limits").and_then(PValue::as_arr).unwrap_or(&[]) {
        lines.push(format!("- {}", py_str_md(limit)));
    }
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_taxonomy_markdown(doc: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Measurement taxonomy and matched methodology (T11.126.5)".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- schema: `{}`",
        doc.get_str("schema").unwrap_or("")
    ));
    lines.push(format!(
        "- generated_by: `{}`",
        doc.get_str("generated_by").unwrap_or("")
    ));
    lines.push(format!("- task: `{}`", doc.get_str("task").unwrap_or("")));
    lines.push("- calibration: aggregate probe/cgroup/failure-probe evidence only; no answer text, no protected proof paths".to_string());
    lines.push(String::new());
    lines.push("## Principles".to_string());
    lines.push(String::new());
    for p in doc
        .get("principles")
        .and_then(PValue::as_arr)
        .unwrap_or(&[])
    {
        lines.push(format!("- {}", py_str_md(p)));
    }
    lines.push(String::new());
    lines.push("## Field definitions".to_string());
    lines.push(String::new());
    lines.push(
        "| field | unit | source kind | definition | semantics | comparable across runs |"
            .to_string(),
    );
    lines.push("|---|---|---|---|---|---|".to_string());
    let defs = doc
        .get("definitions")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    for name in TAXONOMY_FIELD_ORDER {
        let spec = defs
            .get(name)
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        lines.push(format!(
            "| `{name}` | {} | {} | {} | {} | {} |",
            py_str_md(spec.get("unit").unwrap_or(&PValue::Null)),
            py_str_md(spec.get("source_kind").unwrap_or(&PValue::Null)),
            py_str_md(spec.get("definition").unwrap_or(&PValue::Null)),
            py_str_md(spec.get("semantics").unwrap_or(&PValue::Null)),
            py_str_md(spec.get("comparable_across_runs").unwrap_or(&PValue::Null))
        ));
    }
    lines.push(String::new());
    lines.push("## Measured values".to_string());
    for w in doc.get("workloads").and_then(PValue::as_arr).unwrap_or(&[]) {
        lines.push(String::new());
        lines.push(format!(
            "### {} (`{}`)",
            py_str_md(w.get("workload").unwrap_or(&PValue::Null)),
            py_str_md(w.get("task").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
        if let Some(meas) = w.get("measurement").filter(|v| v.as_obj().is_some()) {
            if !meas.as_obj().unwrap().is_empty() {
                lines.push(format!(
                    "- measurement: `{}` sha256=`{}` bytes={}",
                    py_str_md(meas.get("path").unwrap_or(&PValue::Null)),
                    py_str_md(meas.get("sha256").unwrap_or(&PValue::Null)),
                    py_str_md(meas.get("bytes").unwrap_or(&PValue::Null))
                ));
            }
        }
        let pol = w
            .get("compile_memory_policy")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        lines.push(format!(
            "- compile_memory_policy: recorded={} ocamlparam=`{}` interpretation=`{}`",
            py_str_md(pol.get("recorded").unwrap_or(&PValue::Null)),
            py_str_md(pol.get("ocamlparam").unwrap_or(&PValue::Null)),
            py_str_md(pol.get("interpretation").unwrap_or(&PValue::Null))
        ));
        let val = w
            .get("validation")
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        lines.push(format!(
            "- taxonomy validation: ok={} problems={}",
            py_str_md(val.get("ok").unwrap_or(&PValue::Null)),
            py_str_md(val.get("problems").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
        lines.push("| field | value | unit | status | source kind | phase | source | provenance / details |".to_string());
        lines.push("|---|---|---|---|---|---|---|---|".to_string());
        for name in TAXONOMY_FIELD_ORDER {
            let f = w
                .get("fields")
                .and_then(|f| f.get(name))
                .cloned()
                .unwrap_or_else(|| PValue::obj(vec![]));
            let value = f.get("value").cloned().unwrap_or(PValue::Null);
            let mut value_text = match &value {
                PValue::Obj(_) | PValue::Arr(_) => value.dumps_compact(true, true),
                PValue::Null => "-".to_string(),
                other => py_str_md(other),
            };
            if !f.get_bool("available").unwrap_or(false) {
                value_text = format!(
                    "unavailable: {}",
                    py_str_md(f.get("reason").unwrap_or(&PValue::Null))
                );
            }
            let prov = f.get("provenance").cloned().unwrap_or(PValue::Null);
            let details = f.get("details").cloned().unwrap_or(PValue::Null);
            let note = PValue::obj(vec![("provenance", prov), ("details", details)])
                .dumps_compact(true, true);
            lines.push(format!(
                "| `{name}` | {} | {} | {} | {} | {} | {} | `{}` |",
                value_text,
                py_str_md(f.get("unit").unwrap_or(&PValue::Null)),
                py_str_md(f.get("status").unwrap_or(&PValue::Null)),
                py_str_md(f.get("source_kind").unwrap_or(&PValue::Null)),
                py_str_md(f.get("phase").unwrap_or(&PValue::Null)),
                py_str_md(f.get("source").unwrap_or(&PValue::Null)),
                note
            ));
        }
    }
    if let Some(aux) = doc
        .get("auxiliary_failure_probe")
        .filter(|v| v.as_obj().is_some())
    {
        lines.push(String::new());
        lines.push("## Auxiliary failure-probe evidence".to_string());
        lines.push(String::new());
        lines.push(format!(
            "- path: `{}` sha256=`{}` bytes={}",
            py_str_md(aux.get("path").unwrap_or(&PValue::Null)),
            py_str_md(aux.get("sha256").unwrap_or(&PValue::Null)),
            py_str_md(aux.get("bytes").unwrap_or(&PValue::Null))
        ));
        lines.push(format!(
            "- note: {}",
            py_str_md(aux.get("parser_note").unwrap_or(&PValue::Null))
        ));
        lines.push(String::new());
        lines.push("| case | raw fields | derived bytes (approx) |".to_string());
        lines.push("|---|---|---|".to_string());
        for case in aux.get("cases").and_then(PValue::as_arr).unwrap_or(&[]) {
            let raw = case
                .get("raw")
                .cloned()
                .unwrap_or_else(|| PValue::obj(vec![]));
            let tag = match raw.get("tag").filter(|v| !v.is_null()) {
                Some(t) => py_str_md(t),
                None => format!(
                    "nvars={},nassms={}",
                    py_str_md(raw.get("nvars").unwrap_or(&PValue::Null)),
                    py_str_md(raw.get("nassms").unwrap_or(&PValue::Null))
                ),
            };
            let derived = case
                .get("derived_bytes_approx")
                .cloned()
                .unwrap_or_else(|| PValue::obj(vec![]));
            lines.push(format!(
                "| `{tag}` | `{}` | `{}` |",
                raw.dumps_compact(true, true),
                derived.dumps_compact(true, true)
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Limits".to_string());
    lines.push(String::new());
    for limit in doc.get("limits").and_then(PValue::as_arr).unwrap_or(&[]) {
        lines.push(format!("- {}", py_str_md(limit)));
    }
    lines.push(String::new());
    lines.join("\n")
}

fn canonical_bytes(doc: &PValue) -> Vec<u8> {
    let mut text = doc.dumps_canonical(true);
    text.push('\n');
    text.into_bytes()
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn print_refused(message: &str) -> i32 {
    eprintln!("memory_ledger: REFUSED {message}");
    2
}

fn require_measurements(paths: &[PathBuf]) -> Result<(), i32> {
    if paths.is_empty() {
        eprintln!("memory_ledger.py: error: at least one --measurement is required");
        return Err(2);
    }
    Ok(())
}

fn write_bytes_parent(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_text_parent(path: &Path, text: &str) -> Result<(), String> {
    write_bytes_parent(path, text.as_bytes())
}

fn parse_value_arg(argv: &[String], i: &mut usize, name: &str) -> Result<String, i32> {
    if *i + 1 >= argv.len() {
        eprintln!("memory_ledger.py: error: argument {name}: expected one argument");
        return Err(2);
    }
    let v = argv[*i + 1].clone();
    *i += 2;
    Ok(v)
}

pub fn run(argv: &[String]) -> i32 {
    if argv.is_empty() {
        eprintln!("memory_ledger.py: error: the following arguments are required: cmd");
        return 2;
    }
    if argv[0] == "-h" || argv[0] == "--help" {
        println!("usage: memory_ledger {{build,validate,check,adjudicate,gate,taxonomy}} ...");
        return 0;
    }
    let cmd = argv[0].as_str();
    let args = &argv[1..];
    let mut root: PathBuf = default_root();
    let mut measurements: Vec<PathBuf> = Vec::new();
    let mut out_json: Option<PathBuf> = None;
    let mut out_md: Option<PathBuf> = None;
    let mut ledger: Option<PathBuf> = None;
    let mut gate_path: Option<PathBuf> = None;
    let mut lifecycle_receipt: Option<PathBuf> = None;
    let mut failure_probe: Option<PathBuf> = None;
    let mut baseline_measurement: Option<PathBuf> = None;
    let mut candidate_measurement: Option<PathBuf> = None;
    let mut peak_rss_factor = 1.10f64;
    let mut peak_live_factor = 1.10f64;
    let mut alloc_factor = 1.10f64;
    let mut min_sharing_factor = 0.90f64;
    let mut peak_cgroup_factor = 1.10f64;
    let mut allow_cross_workload = false;
    let mut matched_policy_comparison = false;
    let mut gate_scope = "overall".to_string();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "-h" || arg == "--help" {
            println!("usage: memory_ledger {cmd} [options]");
            return 0;
        }
        let (name, inline): (&str, Option<String>) = match arg.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (arg, None),
        };
        let mut take_value = |i: &mut usize| -> Result<String, i32> {
            if let Some(v) = inline.clone() {
                *i += 1;
                Ok(v)
            } else {
                parse_value_arg(args, i, name)
            }
        };
        match name {
            "--root" => match take_value(&mut i) {
                Ok(v) => root = PathBuf::from(v),
                Err(rc) => return rc,
            },
            "--measurement" => match take_value(&mut i) {
                Ok(v) => measurements.push(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--out-json" => match take_value(&mut i) {
                Ok(v) => out_json = Some(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--out-md" => match take_value(&mut i) {
                Ok(v) => out_md = Some(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--ledger" => match take_value(&mut i) {
                Ok(v) => ledger = Some(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--gate" => match take_value(&mut i) {
                Ok(v) => gate_path = Some(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--lifecycle-receipt" => match take_value(&mut i) {
                Ok(v) => lifecycle_receipt = Some(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--failure-probe" => match take_value(&mut i) {
                Ok(v) => failure_probe = Some(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--baseline-measurement" => match take_value(&mut i) {
                Ok(v) => baseline_measurement = Some(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--candidate-measurement" => match take_value(&mut i) {
                Ok(v) => candidate_measurement = Some(PathBuf::from(v)),
                Err(rc) => return rc,
            },
            "--peak-rss-factor" => match take_value(&mut i) {
                Ok(v) => match v.parse::<f64>() {
                    Ok(f) => peak_rss_factor = f,
                    Err(_) => {
                        eprintln!("memory_ledger.py: error: argument --peak-rss-factor: invalid float value: '{v}'");
                        return 2;
                    }
                },
                Err(rc) => return rc,
            },
            "--peak-live-factor" => match take_value(&mut i) {
                Ok(v) => match v.parse::<f64>() {
                    Ok(f) => peak_live_factor = f,
                    Err(_) => {
                        eprintln!("memory_ledger.py: error: argument --peak-live-factor: invalid float value: '{v}'");
                        return 2;
                    }
                },
                Err(rc) => return rc,
            },
            "--alloc-factor" => match take_value(&mut i) {
                Ok(v) => match v.parse::<f64>() {
                    Ok(f) => alloc_factor = f,
                    Err(_) => {
                        eprintln!("memory_ledger.py: error: argument --alloc-factor: invalid float value: '{v}'");
                        return 2;
                    }
                },
                Err(rc) => return rc,
            },
            "--min-sharing-factor" => match take_value(&mut i) {
                Ok(v) => match v.parse::<f64>() {
                    Ok(f) => min_sharing_factor = f,
                    Err(_) => {
                        eprintln!("memory_ledger.py: error: argument --min-sharing-factor: invalid float value: '{v}'");
                        return 2;
                    }
                },
                Err(rc) => return rc,
            },
            "--peak-cgroup-factor" => match take_value(&mut i) {
                Ok(v) => match v.parse::<f64>() {
                    Ok(f) => peak_cgroup_factor = f,
                    Err(_) => {
                        eprintln!("memory_ledger.py: error: argument --peak-cgroup-factor: invalid float value: '{v}'");
                        return 2;
                    }
                },
                Err(rc) => return rc,
            },
            "--gate-scope" => {
                match take_value(&mut i) {
                    Ok(v) => {
                        if !matches!(v.as_str(), "overall" | "runtime_stage") {
                            eprintln!("memory_ledger.py: error: argument --gate-scope: invalid choice: '{v}'");
                            return 2;
                        }
                        gate_scope = v;
                    }
                    Err(rc) => return rc,
                }
            }
            "--allow-cross-workload" => {
                allow_cross_workload = true;
                i += 1;
            }
            "--matched-policy-comparison" => {
                matched_policy_comparison = true;
                i += 1;
            }
            other => {
                eprintln!("memory_ledger.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let root = abs_norm(&root);
    let dir_name = std::path::Path::new(".");
    let _ = dir_name;

    match cmd {
        "build" => {
            if let Err(rc) = require_measurements(&measurements) {
                return rc;
            }
            let Some(out_json) = out_json else {
                eprintln!(
                    "memory_ledger.py: error: the following arguments are required: --out-json"
                );
                return 2;
            };
            let doc = match build_ledger(&measurements, &root, lifecycle_receipt.as_deref()) {
                Ok(d) => d,
                Err(e) => return print_refused(e.message()),
            };
            let problems = validate_ledger(&doc);
            if !problems.is_empty() {
                eprintln!("memory_ledger: REFUSED {}", problems.join("; "));
                return 2;
            }
            let data = canonical_bytes(&doc);
            if let Err(e) = write_bytes_parent(&out_json, &data) {
                return print_refused(&e);
            }
            if let Some(md) = &out_md {
                if let Err(e) = write_text_parent(md, &render_markdown(&doc)) {
                    return print_refused(&e);
                }
            }
            let wls = doc
                .get("workloads")
                .and_then(PValue::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            let inputs = doc
                .get("provenance")
                .and_then(|p| p.get("inputs"))
                .and_then(PValue::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            println!(
                "memory_ledger: build=ok workloads={} inputs={} bytes={} sha256={}",
                wls,
                inputs,
                data.len(),
                sha256_bytes(&data)
            );
            0
        }
        "taxonomy" => {
            if let Err(rc) = require_measurements(&measurements) {
                return rc;
            }
            let Some(out_json) = out_json else {
                eprintln!(
                    "memory_ledger.py: error: the following arguments are required: --out-json"
                );
                return 2;
            };
            let doc = match build_taxonomy_report(&measurements, &root, failure_probe.as_deref()) {
                Ok(d) => d,
                Err(e) => return print_refused(e.message()),
            };
            let problems = validate_taxonomy_report(&doc);
            if !problems.is_empty() {
                eprintln!("memory_ledger: taxonomy=FAIL {}", problems.join("; "));
                return 1;
            }
            let data = canonical_bytes(&doc);
            if let Err(e) = write_bytes_parent(&out_json, &data) {
                return print_refused(&e);
            }
            if let Some(md) = &out_md {
                if let Err(e) = write_text_parent(md, &render_taxonomy_markdown(&doc)) {
                    return print_refused(&e);
                }
            }
            let wls = doc
                .get("workloads")
                .and_then(PValue::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            println!(
                "memory_ledger: taxonomy=ok workloads={} fields={} bytes={} sha256={}",
                wls,
                TAXONOMY_FIELD_ORDER.len(),
                data.len(),
                sha256_bytes(&data)
            );
            0
        }
        "validate" => {
            let Some(ledger) = ledger else {
                eprintln!(
                    "memory_ledger.py: error: the following arguments are required: --ledger"
                );
                return 2;
            };
            let text = match fs::read_to_string(&ledger) {
                Ok(t) => t,
                Err(e) => return print_refused(&format!("{}: {e}", ledger.display())),
            };
            let doc = match read_json_str_py_loose(&text) {
                Ok(d) => d,
                Err(e) => return print_refused(&e),
            };
            let problems = validate_ledger(&doc);
            if !problems.is_empty() {
                eprintln!("memory_ledger: validate=FAIL {}", problems.join("; "));
                return 1;
            }
            let wls = doc
                .get("workloads")
                .and_then(PValue::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            println!(
                "memory_ledger: validate=ok schema={} workloads={}",
                doc.get_str("schema").unwrap_or(""),
                wls
            );
            0
        }
        "check" => {
            if let Err(rc) = require_measurements(&measurements) {
                return rc;
            }
            let Some(ledger) = ledger else {
                eprintln!(
                    "memory_ledger.py: error: the following arguments are required: --ledger"
                );
                return 2;
            };
            let fresh = match build_ledger(&measurements, &root, lifecycle_receipt.as_deref()) {
                Ok(d) => d,
                Err(e) => return print_refused(e.message()),
            };
            let fresh_bytes = canonical_bytes(&fresh);
            let stored = match fs::read(&ledger) {
                Ok(b) => b,
                Err(e) => return print_refused(&format!("{}: {e}", ledger.display())),
            };
            let problems = if stored.is_empty() {
                vec!["empty ledger".to_string()]
            } else {
                match std::str::from_utf8(&stored)
                    .ok()
                    .and_then(|t| read_json_str_py_loose(t).ok())
                {
                    Some(doc) => validate_ledger(&doc),
                    None => vec!["invalid ledger JSON".to_string()],
                }
            };
            if !problems.is_empty() {
                eprintln!("memory_ledger: check=FAIL {}", problems.join("; "));
                return 1;
            }
            if stored != fresh_bytes {
                eprintln!(
                    "memory_ledger: check=FAIL stale-or-tampered ledger stored_sha256={} fresh_sha256={}",
                    sha256_bytes(&stored),
                    sha256_bytes(&fresh_bytes)
                );
                return 1;
            }
            println!(
                "memory_ledger: check=ok sha256={} bytes={}",
                sha256_bytes(&fresh_bytes),
                fresh_bytes.len()
            );
            0
        }
        "adjudicate" => {
            let mut ok_any = false;
            if let Some(ledger) = &ledger {
                let paths: Vec<PathBuf>;
                if !measurements.is_empty() {
                    paths = measurements.clone();
                } else {
                    let text = match fs::read_to_string(ledger) {
                        Ok(t) => t,
                        Err(e) => return print_refused(&format!("{}: {e}", ledger.display())),
                    };
                    let stored = match read_json_str_py_loose(&text) {
                        Ok(d) => d,
                        Err(e) => return print_refused(&e),
                    };
                    let mut collected: Vec<PathBuf> = Vec::new();
                    for inp in stored
                        .get("provenance")
                        .and_then(|p| p.get("inputs"))
                        .and_then(PValue::as_arr)
                        .unwrap_or(&[])
                    {
                        let raw = inp.get_str("path").unwrap_or("");
                        let p = PathBuf::from(raw);
                        let resolved = if p.is_absolute() { p } else { root.join(&p) };
                        if !resolved.is_file() {
                            return print_refused(&format!(
                                "missing ledger input {}",
                                resolved.display()
                            ));
                        }
                        collected.push(resolved);
                    }
                    paths = collected;
                }
                let fresh = match build_ledger(&paths, &root, lifecycle_receipt.as_deref()) {
                    Ok(d) => d,
                    Err(e) => return print_refused(e.message()),
                };
                let fresh_bytes = canonical_bytes(&fresh);
                let stored_bytes = match fs::read(ledger) {
                    Ok(b) => b,
                    Err(e) => return print_refused(&format!("{}: {e}", ledger.display())),
                };
                if stored_bytes != fresh_bytes {
                    eprintln!(
                        "memory_ledger: adjudicate=FAIL ledger mismatch stored_sha256={} recomputed_sha256={}",
                        sha256_bytes(&stored_bytes),
                        sha256_bytes(&fresh_bytes)
                    );
                    return 1;
                }
                let problems = validate_ledger(&fresh);
                if !problems.is_empty() {
                    eprintln!("memory_ledger: adjudicate=FAIL {}", problems.join("; "));
                    return 1;
                }
                let wls = fresh
                    .get("workloads")
                    .and_then(PValue::as_arr)
                    .map(|a| a.len())
                    .unwrap_or(0);
                println!(
                    "memory_ledger: adjudicate=ok ledger_sha256={} workloads={}",
                    sha256_bytes(&stored_bytes),
                    wls
                );
                ok_any = true;
            }
            if let Some(gate_path) = &gate_path {
                let text = match fs::read_to_string(gate_path) {
                    Ok(t) => t,
                    Err(e) => return print_refused(&format!("{}: {e}", gate_path.display())),
                };
                let gate_doc = match read_json_str_py_loose(&text) {
                    Ok(d) => d,
                    Err(e) => return print_refused(&e),
                };
                if gate_doc.get_str("schema") != Some(GATE_SCHEMA) {
                    eprintln!("memory_ledger: adjudicate=FAIL wrong gate schema");
                    return 1;
                }
                let inputs = gate_doc
                    .get("inputs")
                    .cloned()
                    .unwrap_or_else(|| PValue::obj(vec![]));
                let braw = inputs
                    .get("baseline")
                    .and_then(|b| b.get("path"))
                    .and_then(PValue::as_str)
                    .unwrap_or("");
                let craw = inputs
                    .get("candidate")
                    .and_then(|b| b.get("path"))
                    .and_then(PValue::as_str)
                    .unwrap_or("");
                let bpath_raw = PathBuf::from(braw);
                let cpath_raw = PathBuf::from(craw);
                let bpath = if bpath_raw.is_absolute() {
                    bpath_raw
                } else {
                    root.join(&bpath_raw)
                };
                let cpath = if cpath_raw.is_absolute() {
                    cpath_raw
                } else {
                    root.join(&cpath_raw)
                };
                if !bpath.is_file() || !cpath.is_file() {
                    eprintln!("memory_ledger: adjudicate=FAIL missing gate input measurement");
                    return 1;
                }
                let thresholds = gate_doc
                    .get("thresholds")
                    .cloned()
                    .unwrap_or_else(|| PValue::obj(vec![]));
                let fth = |key: &str, default: f64| -> f64 {
                    thresholds
                        .get(key)
                        .filter(|v| !v.is_null())
                        .map(|v| num(Some(v)).as_f64())
                        .unwrap_or(default)
                };
                let opts = GateOptions {
                    peak_rss_factor: fth("peak_rss_factor", 1.10),
                    peak_live_factor: fth("peak_live_factor", 1.10),
                    alloc_factor: fth("alloc_factor", 1.10),
                    min_sharing_factor: fth("min_sharing_factor", 0.90),
                    peak_cgroup_factor: fth("peak_cgroup_factor", 1.10),
                    allow_cross_workload: gate_doc
                        .get_bool("allow_cross_workload")
                        .unwrap_or(false),
                    comparison_mode: gate_doc
                        .get_str("comparison_mode")
                        .unwrap_or("permanent_pin")
                        .to_string(),
                    gate_scope: gate_doc
                        .get_str("gate_scope")
                        .unwrap_or("overall")
                        .to_string(),
                };
                let fresh_gate = match gate_measurements(&bpath, &cpath, &root, &opts) {
                    Ok(g) => g,
                    Err(e) => {
                        let label = match e {
                            LedgerError::Pinned(_) => "pinned baseline",
                            LedgerError::ComparisonRefusal(_) => "comparison refusal",
                            LedgerError::Other(_) => "comparison refusal",
                        };
                        eprintln!("memory_ledger: adjudicate=FAIL {label}: {}", e.message());
                        return 1;
                    }
                };
                if fresh_gate.dumps_canonical(true) != gate_doc.dumps_canonical(true) {
                    eprintln!("memory_ledger: adjudicate=FAIL gate mismatch after recomputation");
                    return 1;
                }
                println!(
                    "memory_ledger: adjudicate=ok gate_overall={} matched={} inspector={}",
                    fresh_gate.get_str("overall").unwrap_or(""),
                    fresh_gate
                        .get("matched_workload")
                        .map(py_str)
                        .unwrap_or_else(|| "None".into()),
                    fresh_gate
                        .get("adjudication")
                        .and_then(|a| a.get("independent_of_ledger"))
                        .map(py_str)
                        .unwrap_or_else(|| "None".into())
                );
                ok_any = true;
            }
            if !ok_any {
                return print_refused("nothing to adjudicate");
            }
            0
        }
        "gate" => {
            let Some(candidate) = candidate_measurement.as_ref() else {
                eprintln!("memory_ledger.py: error: the following arguments are required: --candidate-measurement");
                return 2;
            };
            let Some(out_json) = out_json.as_ref() else {
                eprintln!(
                    "memory_ledger.py: error: the following arguments are required: --out-json"
                );
                return 2;
            };
            let comparison_mode = if matched_policy_comparison {
                "matched_policy_pair"
            } else {
                "permanent_pin"
            };
            let mut baseline_path: Option<PathBuf> = baseline_measurement.clone();
            if baseline_path.is_none() {
                if comparison_mode == "matched_policy_pair" {
                    return print_refused(
                        "--matched-policy-comparison requires an explicit --baseline-measurement (it never replaces the permanent pin)",
                    );
                }
                let doc = match load_measurement(candidate, &root) {
                    Ok((d, _)) => d,
                    Err(e) => return print_refused(e.message()),
                };
                let workload = doc
                    .get("meta")
                    .and_then(|m| m.get("workload"))
                    .cloned()
                    .unwrap_or(PValue::Null);
                let wl_str = workload.as_str();
                let entry = pinned_baseline(wl_str);
                let Some(entry) = entry else {
                    return print_refused(&format!(
                        "--baseline-measurement is required for unpinned workload {}",
                        match &workload {
                            PValue::Null => "None".to_string(),
                            PValue::Str(s) => py_repr_string(s),
                            other => py_repr(other),
                        }
                    ));
                };
                baseline_path = Some(pinned_baseline_path(&entry, &root));
            }
            let baseline_path = baseline_path.unwrap();
            let opts = GateOptions {
                peak_rss_factor,
                peak_live_factor,
                alloc_factor,
                min_sharing_factor,
                peak_cgroup_factor,
                allow_cross_workload,
                comparison_mode: comparison_mode.to_string(),
                gate_scope: gate_scope.clone(),
            };
            let gate_doc = match gate_measurements(&baseline_path, candidate, &root, &opts) {
                Ok(g) => g,
                Err(e) => {
                    return match e {
                        LedgerError::Pinned(m) => {
                            eprintln!("memory_ledger: REFUSED pinned baseline: {m}");
                            2
                        }
                        LedgerError::ComparisonRefusal(m) => {
                            eprintln!("memory_ledger: REFUSED matched policy comparison: {m}");
                            2
                        }
                        LedgerError::Other(m) => {
                            eprintln!("memory_ledger: REFUSED {m}");
                            2
                        }
                    }
                }
            };
            let data = canonical_bytes(&gate_doc);
            if let Err(e) = write_bytes_parent(out_json, &data) {
                return print_refused(&e);
            }
            let compile_class = gate_doc
                .get("instrumentation")
                .and_then(|i| i.get("compile_memory_policy"))
                .and_then(|c| c.get("classification"))
                .and_then(PValue::as_str)
                .unwrap_or("");
            println!(
                "memory_ledger: gate={} comparable={} matched_workload={} matched_instrumentation={} comparison_mode={} gate_scope={} compile_policy={} sha256={}",
                gate_doc.get_str("overall").unwrap_or(""),
                gate_doc.get("comparable").map(py_str).unwrap_or_else(|| "None".into()),
                gate_doc.get("matched_workload").map(py_str).unwrap_or_else(|| "None".into()),
                gate_doc
                    .get("matched_instrumentation")
                    .map(py_str)
                    .unwrap_or_else(|| "None".into()),
                gate_doc.get_str("comparison_mode").unwrap_or(""),
                gate_doc.get_str("gate_scope").unwrap_or(""),
                compile_class,
                sha256_bytes(&data)
            );
            match gate_doc.get_str("overall").unwrap_or("") {
                "pass" => 0,
                "fail" => 1,
                _ => 3,
            }
        }
        other => {
            eprintln!("memory_ledger.py: error: invalid choice: '{other}'");
            2
        }
    }
}
