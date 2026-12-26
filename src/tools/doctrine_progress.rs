//! `doctrine_progress` — tracked progress toward the architectural doctrine.
//!
//! Native Rust port of `tools/doctrine_progress.py`. Read-only deterministic
//! derivation from committed reports and measurement receipts; no Python.
//! **Not on the verdict path.**

use std::fs;
use std::path::Path;

use crate::tools::gov_util;
use crate::tools::measurement_util::{
    abs_norm, default_root, fmt_fixed, py_float_repr, py_round, read_text, sha256_file,
    write_text_atomic, PValue,
};

pub const SCHEMA: &str = "tekmerion.doctrine-progress/v1";
pub const TASK: &str = "T11.126.8";
pub const JSON_REL: &str = "research/doctrine-progress.json";
pub const MD_REL: &str = "research/doctrine-progress.md";

pub const SOURCE_PATHS: &[&str] = &[
    "research/axis-a/coverage-summary.json",
    "research/axis-a/self-containment-admission-status.json",
    "research/axis-a/clean-provenance-status.json",
    "research/axis-a/proof-consultations.jsonl",
    "research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json",
    "research/receipts/t11_126_4-measurements/bench.json",
    "research/receipts/t11_126_4-measurements/ingest.json",
    "research/receipts/t11_126_5-measurements/t11_126_5_summary.json",
    "research/receipts/t11_126_6-measurements/failed_construction_benchmark.json",
    "research/receipts/t11_126_7-measurements/stats_receipts.json",
    "research/receipts/t11_126_7-measurements/stats_huge.json",
    "research/receipts/t11_126_10-measurements/target_900_summary.json",
    "research/receipts/t11_126_10-measurements/target_900_refusal_lines.txt",
    "research/receipts/t11_126_12-measurements/t11_126_12_summary.json",
    "research/receipts/t11_126_13-measurements/t11_126_13_gate_summary.json",
    "research/receipts/t11_126_14-measurements/dev_real_p384_summary.json",
    "research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md",
    "research/decisions/0029-runtime-stage-cgroup-gate.md",
];

const COVERAGE_REL: &str = "research/axis-a/coverage-summary.json";
const STRICT_REL: &str = "research/axis-a/self-containment-admission-status.json";
const CLEAN_REL: &str = "research/axis-a/clean-provenance-status.json";
const PROOF_LOG_REL: &str = "research/axis-a/proof-consultations.jsonl";
const T4_BENCH_REL: &str = "research/receipts/t11_126_4-measurements/bench.json";
const T4_INGEST_REL: &str = "research/receipts/t11_126_4-measurements/ingest.json";
const T5_SUMMARY_REL: &str = "research/receipts/t11_126_5-measurements/t11_126_5_summary.json";
const FCB_REPORT_REL: &str =
    "research/receipts/t11_126_6-measurements/failed_construction_benchmark.json";
const T7_RECEIPTS_REL: &str = "research/receipts/t11_126_7-measurements/stats_receipts.json";
const T7_HUGE_REL: &str = "research/receipts/t11_126_7-measurements/stats_huge.json";
const T10_SUMMARY_REL: &str = "research/receipts/t11_126_10-measurements/target_900_summary.json";
const T10_REFUSAL_REL: &str =
    "research/receipts/t11_126_10-measurements/target_900_refusal_lines.txt";
const T12_SUMMARY_REL: &str = "research/receipts/t11_126_12-measurements/t11_126_12_summary.json";
const T13_SUMMARY_REL: &str =
    "research/receipts/t11_126_13-measurements/t11_126_13_gate_summary.json";
const T14_SUMMARY_REL: &str =
    "research/receipts/t11_126_14-measurements/dev_real_p384_summary.json";
const DECISION_0027_REL: &str =
    "research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md";
const DECISION_0029_REL: &str = "research/decisions/0029-runtime-stage-cgroup-gate.md";

const LADDER_RUNGS: &[i64] = &[5, 10, 25, 50, 100];
const SUB_GIGABYTE_BYTES: i64 = 1024 * 1024 * 1024;

fn invariants() -> Vec<PValue> {
    vec![
        obj(vec![("id", PValue::str("I1")), ("statement", PValue::str("Never compute twice what can be snapshotted.")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/math_state_snapshot.rs"), PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/failed_construction_benchmark.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md"), PValue::str("research/receipts/t11_126_6-failed-construction-scaling.md"), PValue::str("tests/t11_131_8e_batch/math_state_snapshot.rs"), PValue::str("tests/t11_131_8e_batch/mathematical_transaction.rs")])), ("tracked_metric", PValue::str("transactions.snapshot_isolation, transactions.restore, failed_construction.restore")), ("next_action", PValue::str("Wire layered snapshots/restore into the production construction path with the decision-0017 trust fence (no theorem-value marshaling) and matched-policy measurements.")), ("admission_translation", PValue::str("Reuse certified intermediate state only through the trust fence; a snapshot never substitutes for a kernel verdict, provenance check, or official admission."))]),
        obj(vec![("id", PValue::str("I2")), ("statement", PValue::str("Never solve twice what can be canonicalised.")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/linear_bound_cert.rs"), PValue::str("tools/sparse_linear_cert.rs"), PValue::str("tools/incremental_dsfb.rs"), PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/evidence_store.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/xcii756-linear-bound-cert.md"), PValue::str("research/receipts/xcii733-adaptive-sparse-linear-certificate.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md"), PValue::str("research/receipts/t11_126_7-compact-evidence-infrastructure.md")])), ("tracked_metric", PValue::str("compact_evidence.receipts, compact_evidence.huge, transactions.snapshot_isolation")), ("next_action", PValue::str("Complete T11.118.11 certified proof-preserving canonicalisation/equivalence recognition and measure correspondence-checking cost; keep canonical identity distinct from semantic equality.")), ("admission_translation", PValue::str("A canonical form is an indexing/reuse device; admission still requires exact certificate replay, statement binding, and provenance."))]),
        obj(vec![("id", PValue::str("I3")), ("statement", PValue::str("Never prove individually what can be generalised.")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("tools/bridge_fwd_mont.ml"), PValue::str("tools/bridge.ml"), PValue::str("src/tools/coverage_frontier.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/t11_126_10-fwd-integrality-aggregate.md"), PValue::str("research/receipts/xcii729-width-generic-instantiation.md"), PValue::str("research/receipts/xcii756-linear-bound-cert.md"), PValue::str("research/axis-a/coverage-frontier.md")])), ("tracked_metric", PValue::str("open_blockers.fwd_mont_branch_19, coverage.unsupported")), ("next_action", PValue::str("Capture the 19th-branch state and extend the bounded generic binary-force/carry/CG-rounding closure within explicit caps; generalise by certified primitives rather than routine-specific text.")), ("admission_translation", PValue::str("Generalised kernel rules can close multiple obligations only after official evaluator OK, independent admission, provenance, and zero-proof-consultation checks."))]),
        obj(vec![("id", PValue::str("I4")), ("statement", PValue::str("Never reconstruct what can be incrementally extended.")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("tools/incremental_dsfb.rs"), PValue::str("src/tools/incremental_dsfb_bench.rs"), PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/lemma_cache.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/xcii734-incremental-dsfb.md"), PValue::str("research/receipts/xcii734-incremental-dsfb-benchmark.json"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md")])), ("tracked_metric", PValue::str("failed_construction.scaling, transactions.verified_commit")), ("next_action", PValue::str("Port incremental exact RREF/nullspace/residual propagation from the prototype into the production arithmetic-derive path and measure matched sealed captures.")), ("admission_translation", PValue::str("Incremental extension may reuse verified state, but every newly admitted answer still needs full independent replay and binding."))]),
        obj(vec![("id", PValue::str("I5")), ("statement", PValue::str("Never expand what can be represented compactly.")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/evidence_store.rs"), PValue::str("src/tools/linear_bound_cert.rs"), PValue::str("tools/bridge_fwd_mont.ml"), PValue::str("src/tools/mathematical_transaction.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/t11_126_7-compact-evidence-infrastructure.md"), PValue::str("research/receipts/t11_123_9-fwd-linear-certificate.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md")])), ("tracked_metric", PValue::str("compact_evidence.receipts.overall_ratio, compact_evidence.huge.overall_ratio, transactions.failure_rollback.uniform_obstruction")), ("next_action", PValue::str("Move compact bounded certificates/obstruction records and content-addressed evidence into production use; keep every committed blob below the 8 MiB limit.")), ("admission_translation", PValue::str("Compression and compact representation are transport/storage optimizations; they do not weaken exact arithmetic, certificate checking, or evidence integrity."))]),
        obj(vec![("id", PValue::str("I6")), ("statement", PValue::str("Never retain what is mathematically dead.")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/failed_construction_benchmark.rs"), PValue::str("tools/bridge.ml"), PValue::str("tools/bridge_fwd_mont.ml")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/t11_126_4-mathematical-transactions.md"), PValue::str("research/receipts/t11_126_6-failed-construction-scaling.md"), PValue::str("research/receipts/t11_126_14-bridge-cache-retention.md")])), ("tracked_metric", PValue::str("failed_construction.scaling.slope_bytes_per_failure, transactions.failure_rollback, failed_construction.restore")), ("next_action", PValue::str("Extend the implemented attempt-scoped bridge cache clearing and measured abandoned-state drop to emitter liveness/dead-fact elimination (T11.123.4/.9) under matched measurements.")), ("admission_translation", PValue::str("Discarded construction state never counts as knowledge; only bounded obstruction records feed scheduling, and they have no exclusion or verdict authority."))]),
        obj(vec![("id", PValue::str("I7")), ("statement", PValue::str("Never search blindly where an exact obstruction can guide discovery.")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("tools/incremental_dsfb.rs"), PValue::str("src/tools/linear_bound_cert.rs"), PValue::str("src/tools/failure_memory.rs"), PValue::str("src/tools/coverage_frontier.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/xcii734-incremental-dsfb.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md"), PValue::str("research/16-DSFB-FRONTIER-2026-12.md"), PValue::str("src/tools/failure_store.rs")])), ("tracked_metric", PValue::str("open_blockers.fwd_mont_branch_19, strict_admissions.proof_consultation_log_lines")), ("next_action", PValue::str("Use exact obstruction witnesses to reject irrelevant candidate rows and guide the 19th-branch closure; keep fail-closed caps and zero human-proof consultation.")), ("admission_translation", PValue::str("Obstruction-guided discovery proposes; only a kernel-checked verdict with exact provenance and independent admission may add a row."))]),
    ]
}
fn multipliers() -> Vec<PValue> {
    vec![
        obj(vec![("id", PValue::str("M1")), ("name", PValue::str("snapshots")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/math_state_snapshot.rs"), PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/failed_construction_benchmark.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md"), PValue::str("research/receipts/t11_126_6-failed-construction-scaling.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md")])), ("observed_in", PValue::str("transactions.restore, transactions.snapshot_isolation, failed_construction.restore")), ("next_action", PValue::str("Production-wire layered snapshots/restore with trust-fence verification before obligations."))]),
        obj(vec![("id", PValue::str("M2")), ("name", PValue::str("canonicalisation")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/linear_bound_cert.rs"), PValue::str("tools/sparse_linear_cert.rs"), PValue::str("tools/incremental_dsfb.rs"), PValue::str("src/tools/evidence_store.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/xcii756-linear-bound-cert.md"), PValue::str("research/receipts/xcii733-adaptive-sparse-linear-certificate.md"), PValue::str("research/receipts/xcii734-incremental-dsfb.md"), PValue::str("research/receipts/t11_126_7-compact-evidence-infrastructure.md")])), ("observed_in", PValue::str("compact_evidence, transactions.snapshot_isolation")), ("next_action", PValue::str("Complete T11.118.11 certified canonicalisation and proof-preserving equivalence recognition with correspondence-cost metrics."))]),
        obj(vec![("id", PValue::str("M3")), ("name", PValue::str("generalisation")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("tools/bridge_fwd_mont.ml"), PValue::str("tools/bridge.ml"), PValue::str("src/tools/coverage_frontier.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/t11_126_10-fwd-integrality-aggregate.md"), PValue::str("research/receipts/xcii729-width-generic-instantiation.md"), PValue::str("research/axis-a/coverage-frontier.md")])), ("observed_in", PValue::str("open_blockers.fwd_mont_branch_19, coverage")), ("next_action", PValue::str("Generalise the bounded certificate/carry closure to the 19th branch and width-parametric constructors (T11.118.13)."))]),
        obj(vec![("id", PValue::str("M4")), ("name", PValue::str("hash-consing")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/evidence_store.rs"), PValue::str("src/tools/math_state_snapshot.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/t11_126_4-mathematical-transactions.md"), PValue::str("research/receipts/t11_126_7-compact-evidence-infrastructure.md"), PValue::str("research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md")])), ("observed_in", PValue::str("transactions.bounded_cache, compact_evidence.receipts")), ("next_action", PValue::str("Carry weak interning/content addressing into the shared construction representation without assuming hash identity implies semantic equivalence."))]),
        obj(vec![("id", PValue::str("M5")), ("name", PValue::str("liveness")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/failed_construction_benchmark.rs"), PValue::str("tools/bridge.ml"), PValue::str("tools/bridge_fwd_mont.ml"), PValue::str("src/tools/memory_ledger.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/t11_126_6-failed-construction-scaling.md"), PValue::str("research/receipts/t11_126_14-bridge-cache-retention.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md")])), ("observed_in", PValue::str("failed_construction.scaling, transactions.failure_rollback, gates")), ("next_action", PValue::str("Implement emitter last-use dead-fact dropping and pebbling-aware scheduling (T11.123.4/.11); the bridge attempt-scoped cleanup is already source-wired."))]),
        obj(vec![("id", PValue::str("M6")), ("name", PValue::str("incremental computation")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("tools/incremental_dsfb.rs"), PValue::str("src/tools/incremental_dsfb_bench.rs"), PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/lemma_cache.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/xcii734-incremental-dsfb.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md")])), ("observed_in", PValue::str("failed_construction, transactions.verified_commit")), ("next_action", PValue::str("Integrate the incremental exact engine into production construction and measure matched end-to-end runs."))]),
        obj(vec![("id", PValue::str("M7")), ("name", PValue::str("DSFB")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("tools/incremental_dsfb.rs"), PValue::str("src/tools/linear_bound_cert.rs"), PValue::str("src/tools/failure_memory.rs"), PValue::str("src/tools/coverage_frontier.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/xcii734-incremental-dsfb.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md"), PValue::str("research/16-DSFB-FRONTIER-2026-12.md")])), ("observed_in", PValue::str("transactions.failure_rollback.uniform_obstruction, strict_admissions.proof_consultation_log_lines")), ("next_action", PValue::str("Advance obstruction-indexed discovery toward a kernel-checked development close with a measured causal ablation; do not claim autonomy."))]),
        obj(vec![("id", PValue::str("M8")), ("name", PValue::str("dependency-directed invalidation")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("tools/incremental_dsfb.rs"), PValue::str("src/tools/lemma_cache.rs"), PValue::str("src/tools/failure_store.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/receipts/t11_126_4-mathematical-transactions.md"), PValue::str("research/receipts/xcii734-incremental-dsfb.md")])), ("observed_in", PValue::str("transactions.failure_rollback, transactions.snapshot_isolation, failed_construction.scaling")), ("next_action", PValue::str("Wire dependency-directed invalidation into the shared construction context and proof/certificate replay (T11.118.16, T11.124.9)."))]),
        obj(vec![("id", PValue::str("M9")), ("name", PValue::str("memory-aware planning")), ("status", PValue::str("prototype")), ("mechanisms", PValue::Arr(vec![PValue::str("src/tools/memory_ledger.rs"), PValue::str("tools/cap.sh"), PValue::str("tools/cap_rss.sh"), PValue::str("src/tools/mem_policy.rs"), PValue::str("src/tools/mathematical_transaction.rs"), PValue::str("src/tools/tomont_memory_diagnosis.rs")])), ("evidence", PValue::Arr(vec![PValue::str("research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md"), PValue::str("research/decisions/0029-runtime-stage-cgroup-gate.md"), PValue::str("research/receipts/t11_126_5-measurement-taxonomy.md"), PValue::str("research/receipts/t11_126_13-runtime-stage-cgroup-gate.md"), PValue::str("research/receipts/t11_126_4-mathematical-transactions.md")])), ("observed_in", PValue::str("memory_ladder, gates_and_decisions, transactions.admission")), ("next_action", PValue::str("Turn the implemented measurement taxonomy/gates into a predictive planner J(d)=alpha*T+beta*M_peak+gamma*A+delta*S subject to identical assurance."))]),
    ]
}

fn obj(entries: Vec<(&str, PValue)>) -> PValue {
    PValue::obj(entries)
}

fn get<'a>(value: &'a PValue, key: &str) -> Result<&'a PValue, String> {
    value.get(key).ok_or_else(|| format!("missing key {key}"))
}

fn get_int(value: &PValue, key: &str) -> Result<i64, String> {
    get(value, key)?
        .as_i64()
        .ok_or_else(|| format!("{key} is not an integer"))
}

fn get_bool(value: &PValue, key: &str) -> Result<bool, String> {
    Ok(match get(value, key)? {
        PValue::Bool(b) => *b,
        PValue::Null => false,
        PValue::Int(i) => *i != 0,
        PValue::UInt(u) => *u != 0,
        PValue::Float(f) => *f != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    })
}

fn truthy(value: Option<&PValue>) -> bool {
    match value {
        None | Some(PValue::Null) => false,
        Some(PValue::Bool(b)) => *b,
        Some(PValue::Int(i)) => *i != 0,
        Some(PValue::UInt(u)) => *u != 0,
        Some(PValue::Float(f)) => *f != 0.0,
        Some(PValue::Str(s)) => !s.is_empty(),
        Some(PValue::Arr(a)) => !a.is_empty(),
        Some(PValue::Obj(o)) => !o.is_empty(),
    }
}

fn clone_or_null(value: &PValue, key: &str) -> PValue {
    value.get(key).cloned().unwrap_or(PValue::Null)
}

fn read_text_checked(root: &Path, rel: &str) -> Result<String, String> {
    let path = root.join(rel);
    if !path.is_file() {
        return Err(format!("missing required input: {rel}"));
    }
    read_text(&path).map_err(|error| format!("cannot read {rel}: {error}"))
}

fn read_json_checked(root: &Path, rel: &str) -> Result<PValue, String> {
    let text = read_text_checked(root, rel)?;
    let value = crate::tools::measurement_util::read_json_str_py(&text)
        .map_err(|error| format!("invalid JSON in {rel}: {error}"))?;
    if value.as_obj().is_none() {
        return Err(format!("{rel}: expected a JSON object"));
    }
    Ok(value)
}

fn ocaml_param(value: &PValue) -> PValue {
    if let Some(PValue::Str(s)) = value.get("effective_ocamlparam") {
        return PValue::Str(s.clone());
    }
    if let Some(PValue::Obj(policy)) = value.get("compile_memory_policy") {
        for key in ["effective_ocamlparam", "ocamlparam"] {
            if let Some(PValue::Str(s)) =
                policy.iter().find(|(name, _)| name == key).map(|(_, v)| v)
            {
                return PValue::Str(s.clone());
            }
        }
    }
    PValue::Null
}

/// Python `re.search(r"- \*\*Status:\*\*\s*(.*?)(?=\n- \*\*|\n\n)", text, re.S)`
/// followed by whitespace collapse.
pub fn decision_status(text: &str) -> Option<String> {
    let marker = "- **Status:**";
    let pos = text.find(marker)?;
    let mut start = pos + marker.len();
    let bytes = text.as_bytes();
    while start < bytes.len() && (bytes[start] as char).is_whitespace() {
        start += 1;
    }
    let tail = &text[start..];
    let mut end = tail.len();
    if let Some(idx) = tail.find("\n- **") {
        end = end.min(idx);
    }
    if let Some(idx) = tail.find("\n\n") {
        end = end.min(idx);
    }
    let captured = &tail[..end];
    let collapsed = gov_util::collapse_whitespace(captured);
    Some(collapsed.trim().to_string())
}

fn evidence_row(rel: &str, stats: &PValue) -> Result<PValue, String> {
    let input_bytes = get_int(stats, "input_bytes")?;
    let stored_total = get_int(stats, "stored_total_bytes")?;
    Ok(obj(vec![
        ("source", PValue::str(rel)),
        ("entries", PValue::Int(get_int(stats, "entries")?)),
        ("input_bytes", PValue::Int(input_bytes)),
        (
            "stored_object_bytes",
            PValue::Int(get_int(stats, "stored_object_bytes")?),
        ),
        ("stored_total_bytes", PValue::Int(stored_total)),
        (
            "manifest_bytes",
            PValue::Int(get_int(stats, "manifest_bytes")?),
        ),
        ("index_bytes", PValue::Int(get_int(stats, "index_bytes")?)),
        (
            "compression_ratio",
            clone_or_null(stats, "compression_ratio"),
        ),
        ("overall_ratio", clone_or_null(stats, "overall_ratio")),
        ("saved_bytes", PValue::Int(input_bytes - stored_total)),
        (
            "chunk_refs_total",
            PValue::Int(get_int(stats, "chunk_refs_total")?),
        ),
        (
            "unique_chunks",
            PValue::Int(get_int(stats, "unique_chunks")?),
        ),
        (
            "shared_chunks",
            PValue::Int(get_int(stats, "shared_chunks")?),
        ),
        (
            "dedup_saved_raw_bytes",
            PValue::Int(get_int(stats, "dedup_saved_raw_bytes")?),
        ),
        (
            "chunk_dedup_fraction",
            clone_or_null(stats, "chunk_dedup_fraction"),
        ),
        (
            "largest_stored_file_bytes",
            PValue::Int(get_int(stats, "largest_stored_file_bytes")?),
        ),
        (
            "max_store_file_bytes",
            PValue::Int(get_int(stats, "max_store_file_bytes")?),
        ),
        (
            "within_commit_limit",
            PValue::Bool(get_bool(stats, "within_commit_limit")?),
        ),
        (
            "orphan_objects",
            PValue::Int(get_int(stats, "orphan_objects")?),
        ),
        ("orphan_bytes", PValue::Int(get_int(stats, "orphan_bytes")?)),
    ]))
}

fn find_refusal(text: &str) -> Option<(i64, i64)> {
    let needle = "refusing to split ";
    let idx = text.find(needle)?;
    let rest = &text[idx + needle.len()..];
    let digits_end = rest.find(|ch: char| !ch.is_ascii_digit())?;
    if digits_end == 0 {
        return None;
    }
    let first: i64 = rest[..digits_end].parse().ok()?;
    let after = &rest[digits_end..];
    let tail = after.strip_prefix(" residual binary atoms (limit ")?;
    let close = tail.find(')')?;
    let second: i64 = tail[..close].parse().ok()?;
    Some((first, second))
}

fn find_peak_cgroup_in_lines(text: &str) -> Option<i64> {
    let needle = "memory.peak_bytes=";
    let idx = text.find(needle)?;
    let rest = &text[idx + needle.len()..];
    let digits_end = rest
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(rest.len());
    if digits_end == 0 {
        return None;
    }
    rest[..digits_end].parse().ok()
}

fn build_document(root: &Path) -> Result<PValue, String> {
    let mut sources: Vec<PValue> = Vec::new();
    let source_entry = |sources: &mut Vec<PValue>, rel: &str| -> Result<PValue, String> {
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("missing required source: {rel}"));
        }
        let entry = obj(vec![
            ("path", PValue::str(rel)),
            (
                "bytes",
                PValue::Int(fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(0)),
            ),
            ("sha256", PValue::Str(sha256_file(&path)?)),
        ]);
        let exists = sources.iter().any(|item| item.get_str("path") == Some(rel));
        if !exists {
            sources.push(entry.clone());
        }
        Ok(entry)
    };
    for rel in SOURCE_PATHS {
        source_entry(&mut sources, rel)?;
    }

    // --- strict coverage / 898 objective ---
    let cov = read_json_checked(root, COVERAGE_REL)?;
    let total = get_int(&cov, "total")?;
    let accepted = get_int(&cov, "official_accepted")?;
    let unsupported = get_int(&cov, "unsupported")?;
    let official_failure = get_int(&cov, "official_failure")?;
    let superseded = get_int(&cov, "superseded")?;
    let mut by_arch_members: Vec<(String, PValue)> = Vec::new();
    for arch in ["arm", "x86"] {
        let arch_row = cov
            .get("by_arch")
            .and_then(|v| v.get(arch))
            .cloned()
            .unwrap_or(PValue::obj(vec![]));
        by_arch_members.push((
            arch.to_string(),
            obj(vec![
                (
                    "accepted",
                    PValue::Int(get_int(&arch_row, "accepted").unwrap_or(0)),
                ),
                (
                    "unsupported",
                    PValue::Int(get_int(&arch_row, "unsupported").unwrap_or(0)),
                ),
                (
                    "official_failure",
                    PValue::Int(get_int(&arch_row, "official_failure").unwrap_or(0)),
                ),
                (
                    "superseded",
                    PValue::Int(get_int(&arch_row, "superseded").unwrap_or(0)),
                ),
            ]),
        ));
    }
    let by_arch = PValue::Obj(by_arch_members);
    let strict_doc = read_json_checked(root, STRICT_REL)?;
    let strict_summary = get(&strict_doc, "summary")?.clone();
    let clean = read_json_checked(root, CLEAN_REL)?;
    let clean_count = if let Some(value) = clean.get("count") {
        value
            .as_i64()
            .ok_or_else(|| "clean count not int".to_string())?
    } else {
        clean
            .get("third_headline")
            .and_then(|v| v.get("count"))
            .and_then(PValue::as_i64)
            .unwrap_or(0)
    };
    let clean_tasks = clean
        .get("third_headline")
        .and_then(|v| v.get("tasks"))
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let proof_log_lines =
        gov_util::splitlines_py(&read_text_checked(root, PROOF_LOG_REL)?).len() as i64;

    let clean_bool = |key: &str| -> PValue {
        PValue::Bool(clean.get(key).map(|v| truthy(Some(v))).unwrap_or(false))
    };
    let excluded_post_len = clean
        .get("excluded_post_lock_rows")
        .and_then(PValue::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let post_lock_rows_exact_boundary = if strict_summary.get("post_lock_rows").is_some() {
        get_int(&strict_summary, "post_lock_rows").unwrap_or(0)
    } else {
        let included = clean
            .get("included_rows")
            .and_then(PValue::as_arr)
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        let excluded = clean
            .get("excluded_post_lock_rows")
            .and_then(PValue::as_arr)
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        included + excluded
    };
    let coverage = obj(vec![
        ("corpus", clone_or_null(&cov, "corpus")),
        ("total", PValue::Int(total)),
        ("official_accepted", PValue::Int(accepted)),
        ("unsupported", PValue::Int(unsupported)),
        ("official_failure", PValue::Int(official_failure)),
        ("superseded", PValue::Int(superseded)),
        (
            "accepted_fraction_percent",
            if total != 0 {
                PValue::Float(py_round(accepted as f64 * 100.0 / total as f64, 6))
            } else {
                PValue::Null
            },
        ),
        ("by_arch", by_arch),
        ("provenance", clone_or_null(&cov, "provenance")),
        ("construction", clone_or_null(&cov, "construction")),
        (
            "strict_admission",
            obj(vec![
                (
                    "headline",
                    clone_or_null(&strict_summary, "strict_headline"),
                ),
                (
                    "self_contained_accepted",
                    PValue::Int(get_int(&strict_summary, "self_contained_accepted")?),
                ),
                (
                    "strict_admission_eligible_rows",
                    PValue::Int(get_int(&strict_summary, "strict_admission_eligible_rows")?),
                ),
                (
                    "pending_repair_unbound",
                    PValue::Int(get_int(&strict_summary, "pending_repair_unbound")?),
                ),
                (
                    "strict_admission_ineligible_rows",
                    PValue::Int(get_int(
                        &strict_summary,
                        "strict_admission_ineligible_rows",
                    )?),
                ),
                (
                    "distinct_unbound_identifiers",
                    PValue::Int(get_int(&strict_summary, "distinct_unbound_identifiers")?),
                ),
                (
                    "unbound_identifier_occurrences",
                    PValue::Int(get_int(&strict_summary, "unbound_identifier_occurrences")?),
                ),
            ]),
        ),
        (
            "clean_provenance",
            obj(vec![
                ("rule_id", clone_or_null(&clean, "rule_id")),
                ("count", PValue::Int(clean_count)),
                ("headline", clone_or_null(&clean, "headline")),
                ("goal_metric", clean_bool("goal_metric")),
                (
                    "separate_from_official_coverage",
                    clean_bool("separate_from_official_coverage"),
                ),
                (
                    "separate_from_strict_self_containment",
                    clean_bool("separate_from_strict_self_containment"),
                ),
                (
                    "independently_constructed_claim",
                    clean_bool("independently_constructed_claim"),
                ),
                ("excluded_post_lock_rows", PValue::Int(excluded_post_len)),
                (
                    "post_lock_rows_exact_boundary",
                    PValue::Int(post_lock_rows_exact_boundary),
                ),
                ("tasks", PValue::Arr(clean_tasks)),
            ]),
        ),
        ("proof_consultation_log_lines", PValue::Int(proof_log_lines)),
    ]);

    // --- memory ladder ---
    let t5 = read_json_checked(root, T5_SUMMARY_REL)?;
    let pin = get(&t5, "pinned_baseline")?;
    let pin_expected = get(pin, "expected_metrics")?.clone();
    let pin_path = get(pin, "path")?
        .as_str()
        .ok_or_else(|| "pinned path not string".to_string())?
        .to_string();
    let pin_actual_sha = sha256_file(&root.join(&pin_path))?;
    let pinned_sha = clone_or_null(pin, "sha256");
    let pinned = obj(vec![
        ("workload", clone_or_null(pin, "workload")),
        ("path", PValue::str(pin_path.clone())),
        ("pinned_sha256", pinned_sha.clone()),
        ("actual_sha256", PValue::Str(pin_actual_sha.clone())),
        (
            "sha256_verified",
            PValue::Bool(pinned_sha.as_str() == Some(pin_actual_sha.as_str())),
        ),
        ("expected_metrics", pin_expected.clone()),
        (
            "peak_cgroup_bytes",
            PValue::Int(get_int(&pin_expected, "peak_cgroup_bytes")?),
        ),
        ("source", PValue::str(T5_SUMMARY_REL)),
    ]);
    source_entry(&mut sources, &pin_path)?;

    let t12 = read_json_checked(root, T12_SUMMARY_REL)?;
    let t12_pair = get(&t12, "after_fix_matched_pair")?;
    let t12_cur = get(t12_pair, "current_witness")?.clone();
    let t12_old = get(t12_pair, "old")?.clone();
    let t14 = read_json_checked(root, T14_SUMMARY_REL)?;
    let completed_runs = vec![
        obj(vec![
            ("id", PValue::str("t11_126_12_current_witness_fix")),
            (
                "source",
                PValue::str(format!(
                    "{T12_SUMMARY_REL}#after_fix_matched_pair.current_witness"
                )),
            ),
            ("checked", PValue::Bool(truthy(t12_cur.get("checked")))),
            (
                "verdict_present",
                PValue::Bool(truthy(t12_cur.get("verdict_line"))),
            ),
            (
                "whole_capture_cgroup_bytes",
                PValue::Int(get_int(
                    get(&t12_cur, "bytes_accounting")?,
                    "peak_cgroup_bytes",
                )?),
            ),
            (
                "runtime_stage_cgroup_bytes",
                PValue::Int(get_int(
                    get(&t12_cur, "rss_stage_attribution")?,
                    "runtime_stage_max_current_bytes",
                )?),
            ),
            ("compile_memory_policy", ocaml_param(&t12_cur)),
            (
                "answer_bytes",
                clone_or_null(
                    &t12_cur
                        .get("patched_answer")
                        .cloned()
                        .unwrap_or(PValue::Null),
                    "bytes",
                ),
            ),
            (
                "answer_sha256",
                clone_or_null(
                    &t12_cur
                        .get("patched_answer")
                        .cloned()
                        .unwrap_or(PValue::Null),
                    "sha256",
                ),
            ),
        ]),
        obj(vec![
            ("id", PValue::str("t11_126_14_dev_real_p384")),
            ("source", PValue::str(T14_SUMMARY_REL)),
            ("checked", PValue::Bool(truthy(t14.get("checked")))),
            (
                "verdict_present",
                PValue::Bool(truthy(t14.get("verdict_line"))),
            ),
            (
                "whole_capture_cgroup_bytes",
                PValue::Int(get_int(get(&t14, "rss_summary")?, "max_peak_bytes")?),
            ),
            (
                "runtime_stage_cgroup_bytes",
                PValue::Int(get_int(
                    get(&t14, "rss_stage_attribution")?,
                    "runtime_stage_max_current_bytes",
                )?),
            ),
            ("compile_memory_policy", ocaml_param(&t14)),
            (
                "answer_bytes",
                clone_or_null(
                    &t14.get("patched_answer").cloned().unwrap_or(PValue::Null),
                    "bytes",
                ),
            ),
            (
                "answer_sha256",
                clone_or_null(
                    &t14.get("patched_answer").cloned().unwrap_or(PValue::Null),
                    "sha256",
                ),
            ),
        ]),
    ];
    let pin_bytes = get_int(&pinned, "peak_cgroup_bytes")?;
    let mut completed_runs = completed_runs;
    for run in &mut completed_runs {
        let whole = get_int(run, "whole_capture_cgroup_bytes")?;
        run.set(
            "raw_ratio_to_pinned",
            PValue::Float(py_round(pin_bytes as f64 / whole as f64, 6)),
        );
        run.set(
            "raw_reduction_fraction",
            PValue::Float(py_round(1.0 - whole as f64 / pin_bytes as f64, 6)),
        );
    }
    let checked_runs: Vec<PValue> = completed_runs
        .iter()
        .filter(|run| run.get_bool("checked") == Some(true))
        .cloned()
        .collect();
    if checked_runs.is_empty() {
        return Err("no completed checked witness run found".to_string());
    }
    let mut best_run = &checked_runs[0];
    for run in &checked_runs[1..] {
        if get_int(run, "whole_capture_cgroup_bytes")?
            < get_int(best_run, "whole_capture_cgroup_bytes")?
        {
            best_run = run;
        }
    }
    let best_whole = get_int(best_run, "whole_capture_cgroup_bytes")?;
    let best_run_id = best_run.get_str("id").unwrap_or_default().to_string();
    let best_runtime = checked_runs
        .iter()
        .map(|run| get_int(run, "runtime_stage_cgroup_bytes").unwrap_or(0))
        .min()
        .unwrap_or(0);
    let mut ladder: Vec<PValue> = Vec::new();
    for multiple in LADDER_RUNGS {
        let budget = pin_bytes / *multiple;
        ladder.push(obj(vec![
            ("multiple", PValue::Int(*multiple)),
            ("budget_bytes", PValue::Int(budget)),
            (
                "best_completed_whole_capture_bytes",
                PValue::Int(best_whole),
            ),
            ("met", PValue::Bool(best_whole <= budget)),
            (
                "gap_bytes",
                PValue::Int(if best_whole > budget {
                    best_whole - budget
                } else {
                    0
                }),
            ),
        ]));
    }
    let any_rung_met = ladder.iter().any(|rung| rung.get_bool("met") == Some(true));
    let memory_ladder = obj(vec![
        ("anchor", pinned.clone()),
        ("completed_runs", PValue::Arr(completed_runs)),
        ("best_completed_run", PValue::Str(best_run_id)),
        (
            "best_completed_whole_capture_bytes",
            PValue::Int(best_whole),
        ),
        (
            "best_completed_raw_ratio_to_pinned",
            PValue::Float(py_round(pin_bytes as f64 / best_whole as f64, 6)),
        ),
        (
            "best_completed_raw_reduction_fraction",
            PValue::Float(py_round(1.0 - best_whole as f64 / pin_bytes as f64, 6)),
        ),
        (
            "best_completed_runtime_stage_bytes",
            PValue::Int(best_runtime),
        ),
        (
            "best_completed_runtime_stage_raw_ratio_to_pinned",
            PValue::Float(py_round(pin_bytes as f64 / best_runtime as f64, 6)),
        ),
        ("ladder", PValue::Arr(ladder)),
        ("any_rung_met", PValue::Bool(any_rung_met)),
        ("gate_verified_pinned_reduction", PValue::Bool(false)),
        (
            "honest_limits",
            PValue::Arr(vec![
                PValue::str("Raw whole-capture ratios compare completed kernel-checked runs to the pinned baseline, which carries no recorded compile policy; the permanent-pin gate is not_comparable on compile policy, so these are not gate-verified reductions."),
                PValue::str("The runtime-stage value is the supplemental sampled memory.current maximum after the build boundary; it is not a whole-capture or permanent-pin pass."),
                PValue::str("No ladder rung (5x/10x/25x/50x/100x) is met by the completed checked witness runs."),
            ]),
        ),
    ]);

    // --- failed-construction scaling and transactions ---
    let fcb = read_json_checked(root, FCB_REPORT_REL)?;
    let fcb_scaling = get(&fcb, "scaling")?;
    let fc = get(fcb_scaling, "failed_construction")?;
    let restore_case = get(get(&fcb, "cases")?, "restore_100")?;
    let restoration = restore_case
        .get("restoration")
        .cloned()
        .unwrap_or(PValue::obj(vec![]));
    let mixed_retain_last = get(get(fcb_scaling, "mixed_retain")?, "points")?
        .as_arr()
        .and_then(|a| a.last())
        .cloned()
        .ok_or_else(|| "mixed_retain points empty".to_string())?;
    let abandoned_last = get(fcb_scaling, "abandoned_vs_legitimate")?
        .as_arr()
        .and_then(|a| a.last())
        .cloned()
        .ok_or_else(|| "abandoned_vs_legitimate empty".to_string())?;
    let fc_points: Vec<PValue> = get(fc, "points")?
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .map(|p| -> Result<PValue, String> {
            Ok(obj(vec![
                ("case", clone_or_null(p, "case")),
                ("n", PValue::Int(get_int(p, "n")?)),
                (
                    "live_delta_bytes",
                    PValue::Int(get_int(p, "live_delta_bytes")?),
                ),
                (
                    "peak_live_bytes",
                    PValue::Int(get_int(p, "peak_live_bytes")?),
                ),
                ("max_rss_kb", PValue::Int(get_int(p, "max_rss_kb")?)),
                ("elapsed_s", clone_or_null(p, "elapsed_s")),
                (
                    "case_alloc_bytes",
                    PValue::Int(get_int(p, "case_alloc_bytes")?),
                ),
            ]))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mixed_drop = get(fcb_scaling, "mixed_drop_control")?;
    let restore_verified_case = get(get(&fcb, "restore_verified")?, "restore_100")?;
    let failed_construction = obj(vec![
        ("source", PValue::str(FCB_REPORT_REL)),
        (
            "gate_passed",
            PValue::Bool(get_bool(get(&fcb, "gate")?, "passed")?),
        ),
        (
            "gate_failures",
            clone_or_null(get(&fcb, "gate")?, "failures"),
        ),
        (
            "errors",
            PValue::Int(get_int(get(&fcb, "done")?, "errors")?),
        ),
        (
            "kernel_fp_unchanged",
            PValue::Bool(get_bool(get(&fcb, "done")?, "kernel_fp_unchanged")?),
        ),
        ("kernel_fp", clone_or_null(get(&fcb, "done")?, "kernel_fp")),
        (
            "scaling",
            obj(vec![
                ("points", PValue::Arr(fc_points)),
                (
                    "min_live_delta_bytes",
                    PValue::Int(get_int(fc, "min_delta_bytes")?),
                ),
                (
                    "max_live_delta_bytes",
                    PValue::Int(get_int(fc, "max_delta_bytes")?),
                ),
                (
                    "slope_bytes_per_failure",
                    clone_or_null(fc, "slope_bytes_per_failure"),
                ),
                ("peak_live_slope", clone_or_null(fc, "peak_live_slope")),
                ("max_rss_kb_slope", clone_or_null(fc, "max_rss_kb_slope")),
                ("elapsed_slope", clone_or_null(fc, "elapsed_slope")),
            ]),
        ),
        (
            "mixed_drop_control",
            obj(vec![
                (
                    "max_delta_bytes",
                    PValue::Int(get_int(mixed_drop, "max_delta_bytes")?),
                ),
                (
                    "slope_bytes_per_step",
                    clone_or_null(mixed_drop, "slope_bytes_per_step"),
                ),
            ]),
        ),
        (
            "mixed_retain_last",
            obj(vec![
                ("n", PValue::Int(get_int(&mixed_retain_last, "n")?)),
                (
                    "retained_thms",
                    PValue::Int(get_int(&mixed_retain_last, "retained_thms")?),
                ),
                (
                    "retained_tree_nodes",
                    PValue::Int(get_int(&mixed_retain_last, "retained_tree_nodes")?),
                ),
                (
                    "live_delta_bytes",
                    PValue::Int(get_int(&mixed_retain_last, "live_delta_bytes")?),
                ),
                (
                    "legit_bytes_per_retained_theorem",
                    clone_or_null(&mixed_retain_last, "legit_bytes_per_retained_theorem"),
                ),
            ]),
        ),
        (
            "abandoned_vs_legitimate_last",
            obj(vec![
                ("n", PValue::Int(get_int(&abandoned_last, "n")?)),
                (
                    "abandoned_delta_bytes",
                    PValue::Int(get_int(&abandoned_last, "abandoned_delta_bytes")?),
                ),
                (
                    "abandoned_bytes_per_step",
                    clone_or_null(&abandoned_last, "abandoned_bytes_per_step"),
                ),
                (
                    "legit_growth_bytes",
                    PValue::Int(get_int(&abandoned_last, "legit_growth_bytes")?),
                ),
                (
                    "legit_bytes_per_retained_theorem",
                    clone_or_null(&abandoned_last, "legit_bytes_per_retained_theorem"),
                ),
            ]),
        ),
        (
            "restore",
            obj(vec![
                ("case", PValue::str("restore_100")),
                (
                    "restore_count",
                    PValue::Int(get_int(restore_case, "restore_count")?),
                ),
                (
                    "snapshot_verified",
                    PValue::Int(get_int(restore_case, "snapshot_verified")?),
                ),
                (
                    "live_delta_bytes",
                    PValue::Int(get_int(restore_case, "live_delta_bytes")?),
                ),
                (
                    "verified",
                    PValue::Int(get_int(restore_verified_case, "verified")?),
                ),
                (
                    "total",
                    PValue::Int(get_int(restore_verified_case, "total")?),
                ),
                (
                    "max_abs_delta_bytes",
                    clone_or_null(&restoration, "max_abs_delta_bytes"),
                ),
                (
                    "final_delta_bytes",
                    clone_or_null(&restoration, "final_delta_bytes"),
                ),
                (
                    "mean_restore_elapsed_s",
                    clone_or_null(&restoration, "mean_restore_elapsed_s"),
                ),
                (
                    "max_restore_elapsed_s",
                    clone_or_null(&restoration, "max_restore_elapsed_s"),
                ),
            ]),
        ),
    ]);

    let bench = read_json_checked(root, T4_BENCH_REL)?;
    let ingest = read_json_checked(root, T4_INGEST_REL)?;
    let fr = get(&bench, "failure_rollback")?;
    let uni = get(fr, "uniform_obstruction")?;
    let si = get(&bench, "snapshot_isolation")?;
    let rest = get(&bench, "restore")?;
    let cr = get(&bench, "commit_rejection")?;
    let vc = get(&bench, "verified_commit")?;
    let cc = get(&bench, "cache_and_weak_interning")?;
    let adm = get(&bench, "admission")?;
    let gc = get(&bench, "gc")?;
    let transactions = obj(vec![
        (
            "sources",
            PValue::Arr(vec![PValue::str(T4_BENCH_REL), PValue::str(T4_INGEST_REL)]),
        ),
        (
            "failure_rollback",
            obj(vec![
                ("live_byte_slope", clone_or_null(fr, "live_byte_slope")),
                ("live_node_slope", clone_or_null(fr, "live_node_slope")),
                (
                    "uniform_obstruction",
                    obj(vec![
                        ("occurrences", PValue::Int(get_int(uni, "occurrences")?)),
                        (
                            "ledger_records",
                            PValue::Int(get_int(uni, "ledger_records")?),
                        ),
                        ("ledger_bytes", PValue::Int(get_int(uni, "ledger_bytes")?)),
                        (
                            "max_obstruction_bytes",
                            PValue::Int(get_int(uni, "max_obstruction_bytes")?),
                        ),
                        (
                            "ledger_max_bytes_bound",
                            PValue::Int(get_int(uni, "ledger_max_bytes_bound")?),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "snapshot_isolation",
            obj(vec![
                (
                    "committed_digest_unchanged",
                    PValue::Bool(get_bool(si, "committed_digest_unchanged")?),
                ),
                (
                    "shared_base_nodes_snap0_tx1_snapshot",
                    PValue::Int(get_int(si, "shared_base_nodes_snap0_tx1_snapshot")?),
                ),
                (
                    "shared_base_nodes_snap0_tx2",
                    PValue::Int(get_int(si, "shared_base_nodes_snap0_tx2")?),
                ),
                (
                    "snapshot_survived_rollback",
                    PValue::Bool(get_bool(si, "snapshot_survived_rollback")?),
                ),
                ("tx1_sees_tx2", PValue::Bool(get_bool(si, "tx1_sees_tx2")?)),
                ("tx2_sees_tx1", PValue::Bool(get_bool(si, "tx2_sees_tx1")?)),
                (
                    "tx1_snapshot_reachable_nodes",
                    PValue::Int(get_int(si, "tx1_snapshot_reachable_nodes")?),
                ),
                (
                    "tx2_reachable_nodes",
                    PValue::Int(get_int(si, "tx2_reachable_nodes")?),
                ),
            ]),
        ),
        (
            "restore",
            obj(vec![
                ("verified", PValue::Int(get_int(rest, "verified")?)),
                ("iterations", PValue::Int(get_int(rest, "iterations")?)),
                (
                    "snapshot_restore_verified",
                    PValue::Bool(get_bool(rest, "snapshot_restore_verified")?),
                ),
                (
                    "final_delta_nodes",
                    PValue::Int(get_int(rest, "final_delta_nodes")?),
                ),
                (
                    "max_abs_delta_nodes",
                    PValue::Int(get_int(rest, "max_abs_delta_nodes")?),
                ),
                (
                    "delta_nodes_slope",
                    clone_or_null(rest, "delta_nodes_slope"),
                ),
                (
                    "committed_entries_after_restore",
                    PValue::Int(get_int(rest, "committed_entries_after_restore")?),
                ),
            ]),
        ),
        (
            "commit_rejection",
            obj(vec![
                (
                    "rejected_attempts",
                    PValue::Int(get_int(cr, "rejected_attempts")?),
                ),
                (
                    "expected_rejections",
                    PValue::Int(get_int(cr, "expected_rejections")?),
                ),
                (
                    "committed_unchanged",
                    PValue::Bool(get_bool(cr, "committed_unchanged")?),
                ),
            ]),
        ),
        (
            "verified_commit",
            obj(vec![
                ("commits", PValue::Int(get_int(vc, "commits")?)),
                (
                    "committed_entries",
                    PValue::Int(get_int(vc, "committed_entries")?),
                ),
                (
                    "committed_reachable_nodes",
                    PValue::Int(get_int(vc, "committed_reachable_nodes")?),
                ),
                (
                    "interner_live_nodes",
                    PValue::Int(get_int(vc, "interner_live_nodes")?),
                ),
                (
                    "retained_node_growth",
                    PValue::Int(get_int(vc, "retained_node_growth")?),
                ),
            ]),
        ),
        (
            "bounded_cache",
            obj(vec![
                ("cache_entries", PValue::Int(get_int(cc, "cache_entries")?)),
                (
                    "cache_max_entries",
                    PValue::Int(get_int(cc, "cache_max_entries")?),
                ),
                ("cache_bytes", PValue::Int(get_int(cc, "cache_bytes")?)),
                (
                    "cache_max_bytes",
                    PValue::Int(get_int(cc, "cache_max_bytes")?),
                ),
                ("evictions", PValue::Int(get_int(cc, "evictions")?)),
                ("insertions", PValue::Int(get_int(cc, "insertions")?)),
                (
                    "interner_live_with_cache",
                    PValue::Int(get_int(cc, "interner_live_with_cache")?),
                ),
                (
                    "interner_live_after_cache_clear",
                    PValue::Int(get_int(cc, "interner_live_after_cache_clear")?),
                ),
                (
                    "too_large_refused",
                    PValue::Bool(get_bool(cc, "too_large_refused")?),
                ),
            ]),
        ),
        (
            "admission",
            obj(vec![
                ("budget_bytes", PValue::Int(get_int(adm, "budget_bytes")?)),
                (
                    "peak_reserved_bytes",
                    PValue::Int(get_int(adm, "peak_reserved_bytes")?),
                ),
                ("reservations", PValue::Int(get_int(adm, "reservations")?)),
                (
                    "refused_admissions",
                    PValue::Int(get_int(adm, "refused_admissions")?),
                ),
                (
                    "scheduler_refusals",
                    PValue::Int(get_int(adm, "scheduler_refusals")?),
                ),
                (
                    "live_cap_4g_legacy",
                    clone_or_null(adm, "live_cap_4g_legacy"),
                ),
                (
                    "live_cap_4g_reserve",
                    clone_or_null(adm, "live_cap_4g_reserve"),
                ),
            ]),
        ),
        (
            "gc",
            obj(vec![
                (
                    "disabled_during_measurement",
                    PValue::Bool(get_bool(gc, "disabled_during_measurement")?),
                ),
                (
                    "collections_delta",
                    PValue::Int(get_int(gc, "collections_delta")?),
                ),
                (
                    "forced_gc_calls",
                    PValue::Int(get_int(gc, "forced_gc_calls")?),
                ),
            ]),
        ),
        (
            "real_report_ingest",
            obj(vec![
                (
                    "cases_processed",
                    PValue::Int(get_int(&ingest, "cases_processed")?),
                ),
                (
                    "committed_cases",
                    PValue::Int(get_int(&ingest, "committed_cases")?),
                ),
                (
                    "rejected_cases",
                    PValue::Int(get_int(&ingest, "rejected_cases")?),
                ),
                (
                    "obstruction_cases",
                    PValue::Int(get_int(&ingest, "obstruction_cases")?),
                ),
                (
                    "failure_events_represented",
                    PValue::Int(get_int(&ingest, "failure_events_represented")?),
                ),
                (
                    "obstruction_ledger_bytes",
                    PValue::Int(get_int(&ingest, "obstruction_ledger_bytes")?),
                ),
                (
                    "obstruction_max_bytes",
                    PValue::Int(get_int(&ingest, "obstruction_max_bytes")?),
                ),
                (
                    "max_abandoned_live_delta_bytes",
                    PValue::Int(get_int(&ingest, "max_abandoned_live_delta_bytes")?),
                ),
                (
                    "max_legitimate_live_delta_bytes",
                    PValue::Int(get_int(&ingest, "max_legitimate_live_delta_bytes")?),
                ),
                (
                    "max_measured_fail_message_bytes",
                    PValue::Int(get_int(&ingest, "max_measured_fail_message_bytes")?),
                ),
                (
                    "restore_verified",
                    PValue::Int(get_int(&ingest, "restore_verified")?),
                ),
                (
                    "restore_cycles",
                    PValue::Int(get_int(&ingest, "restore_cycles")?),
                ),
                (
                    "report_gate_passed",
                    PValue::Bool(get_bool(&ingest, "report_gate_passed")?),
                ),
                (
                    "committed_entries",
                    PValue::Int(get_int(&ingest, "committed_entries")?),
                ),
                (
                    "committed_reachable_nodes",
                    PValue::Int(get_int(&ingest, "committed_reachable_nodes")?),
                ),
            ]),
        ),
    ]);

    // --- compact evidence storage ---
    let sr = read_json_checked(root, T7_RECEIPTS_REL)?;
    let sh = read_json_checked(root, T7_HUGE_REL)?;
    let compact_evidence = obj(vec![
        ("receipts", evidence_row(T7_RECEIPTS_REL, &sr)?),
        ("huge", evidence_row(T7_HUGE_REL, &sh)?),
    ]);

    // --- gates and decision status ---
    let t13 = read_json_checked(root, T13_SUMMARY_REL)?;
    let mut gate_rows_members: Vec<(String, PValue)> = Vec::new();
    for (name, gate) in t13.as_obj().map(|m| m.to_vec()).unwrap_or_default() {
        if gate.as_obj().is_none() {
            continue;
        }
        let mut metrics_members: Vec<(String, PValue)> = Vec::new();
        for metric in gate.get("metrics").and_then(PValue::as_arr).unwrap_or(&[]) {
            let Some(mname) = metric.get_str("metric") else {
                continue;
            };
            if !matches!(
                mname,
                "peak_cgroup_bytes"
                    | "runtime_stage_cgroup_peak_bytes"
                    | "peak_live_bytes"
                    | "peak_rss_kb"
                    | "peak_sharing_ratio"
            ) {
                continue;
            }
            if metrics_members.iter().any(|(n, _)| n == mname) {
                continue;
            }
            metrics_members.push((
                mname.to_string(),
                obj(vec![
                    ("baseline", clone_or_null(metric, "baseline")),
                    ("candidate", clone_or_null(metric, "candidate")),
                    ("ratio", clone_or_null(metric, "ratio")),
                    ("status", clone_or_null(metric, "status")),
                    ("pass", clone_or_null(metric, "pass")),
                    ("scope", clone_or_null(metric, "scope")),
                ]),
            ));
        }
        gate_rows_members.push((
            name,
            obj(vec![
                ("overall", clone_or_null(&gate, "overall")),
                ("comparable", PValue::Bool(truthy(gate.get("comparable")))),
                ("comparison_mode", clone_or_null(&gate, "comparison_mode")),
                ("gate_scope", clone_or_null(&gate, "gate_scope")),
                (
                    "compile_policy_classification",
                    clone_or_null(&gate, "compile_policy_classification"),
                ),
                (
                    "matched_workload",
                    PValue::Bool(truthy(gate.get("matched_workload"))),
                ),
                (
                    "matched_instrumentation",
                    PValue::Bool(truthy(gate.get("matched_instrumentation"))),
                ),
                (
                    "permanent_pin_verified",
                    PValue::Bool(truthy(gate.get("permanent_pin_verified"))),
                ),
                ("sha256", clone_or_null(&gate, "sha256")),
                ("metrics", PValue::Obj(metrics_members)),
            ]),
        ));
    }
    let decision_0029_text = read_text_checked(root, DECISION_0029_REL)?;
    let decision_0027_text = read_text_checked(root, DECISION_0027_REL)?;
    let gates_and_decisions = obj(vec![
        ("pinned_baseline", pinned.clone()),
        ("gates", PValue::Obj(gate_rows_members)),
        (
            "compile_policy",
            obj(vec![
                ("matched_pair_old", ocaml_param(&t12_old)),
                ("matched_pair_current", ocaml_param(&t12_cur)),
                ("t11_126_14_current", ocaml_param(&t14)),
            ]),
        ),
        (
            "decisions",
            PValue::Arr(vec![
                obj(vec![
                    ("path", PValue::str(DECISION_0027_REL)),
                    (
                        "status",
                        match decision_status(&decision_0027_text) {
                            Some(value) => PValue::Str(value),
                            None => PValue::Null,
                        },
                    ),
                ]),
                obj(vec![
                    ("path", PValue::str(DECISION_0029_REL)),
                    (
                        "status",
                        match decision_status(&decision_0029_text) {
                            Some(value) => PValue::Str(value),
                            None => PValue::Null,
                        },
                    ),
                ]),
            ]),
        ),
        (
            "runtime_stage_gate_scope",
            PValue::str("the runtime-stage scope is supplemental and the overall permanent-pin gate remains authoritative"),
        ),
    ]);

    // --- open blockers ---
    let target = read_json_checked(root, T10_SUMMARY_REL)?;
    let refusal_text = read_text_checked(root, T10_REFUSAL_REL)?;
    let refusal = find_refusal(&refusal_text);
    let residual_binary_atoms = refusal.map(|(a, _)| PValue::Int(a)).unwrap_or(PValue::Null);
    let split_limit = refusal.map(|(_, b)| PValue::Int(b)).unwrap_or(PValue::Null);
    let refusal_line = refusal_text
        .lines()
        .find(|line| line.contains("FWD_SPLIT_LIMIT"))
        .map(|line| line.trim().to_string());
    let mut peak_cgroup_bytes = get_int(get(&target, "rss_summary")?, "max_peak_bytes")?;
    if let Some(cap_lines) = target.get("cap_lines").and_then(PValue::as_arr) {
        for cap_line in cap_lines {
            let line = cap_line.get_str("line").unwrap_or("");
            if let Some(value) = find_peak_cgroup_in_lines(line) {
                peak_cgroup_bytes = value;
                break;
            }
        }
    }
    let open_blockers = vec![
        obj(vec![
            (
                "id",
                PValue::str("fwd_mont_branch_19_residual_binary_atoms"),
            ),
            ("status", PValue::str("open")),
            (
                "bridge_entry",
                PValue::Int(get_int(&target, "bridge_entry")?),
            ),
            ("bridge_done", PValue::Int(get_int(&target, "bridge_done")?)),
            ("checked", PValue::Bool(truthy(target.get("checked")))),
            ("run_rc", PValue::Int(get_int(&target, "run_rc")?)),
            ("residual_binary_atoms", residual_binary_atoms),
            ("split_limit", split_limit),
            (
                "refusal_line",
                match refusal_line {
                    Some(value) => PValue::Str(value),
                    None => PValue::Null,
                },
            ),
            (
                "max_marker_gc_live_bytes",
                PValue::Int(get_int(&target, "max_marker_gc_live_bytes")?),
            ),
            ("peak_cgroup_bytes", PValue::Int(peak_cgroup_bytes)),
            (
                "source",
                PValue::Arr(vec![
                    PValue::str(T10_SUMMARY_REL),
                    PValue::str(T10_REFUSAL_REL),
                ]),
            ),
        ]),
        obj(vec![
            ("id", PValue::str("sub_gigabyte_completed_proof_target")),
            ("status", PValue::str("not_met")),
            ("threshold_bytes", PValue::Int(SUB_GIGABYTE_BYTES)),
            ("observed_peak_cgroup_bytes", PValue::Int(peak_cgroup_bytes)),
            ("met", PValue::Bool(peak_cgroup_bytes < SUB_GIGABYTE_BYTES)),
            (
                "completed_kernel_verdict",
                PValue::Bool(truthy(target.get("checked"))),
            ),
            (
                "source",
                PValue::Arr(vec![
                    PValue::str(T10_SUMMARY_REL),
                    PValue::str(T10_REFUSAL_REL),
                ]),
            ),
        ]),
        obj(vec![
            ("id", PValue::str("unsupported_coverage_rows")),
            ("status", PValue::str("open")),
            ("remaining", PValue::Int(unsupported)),
            ("total", PValue::Int(total)),
            ("source", PValue::Arr(vec![PValue::str(COVERAGE_REL)])),
        ]),
        obj(vec![
            ("id", PValue::str("strict_admission_pending_repair")),
            ("status", PValue::str("open")),
            (
                "pending_repair_unbound",
                PValue::Int(get_int(&strict_summary, "pending_repair_unbound")?),
            ),
            (
                "self_contained_accepted",
                PValue::Int(get_int(&strict_summary, "self_contained_accepted")?),
            ),
            ("source", PValue::Arr(vec![PValue::str(STRICT_REL)])),
        ]),
    ];

    // --- strict admissions mapping ---
    let accepted_fraction_percent = coverage
        .get("accepted_fraction_percent")
        .cloned()
        .unwrap_or(PValue::Null);
    let strict_admissions = obj(vec![
        ("target_total", PValue::Int(total)),
        ("official_accepted", PValue::Int(accepted)),
        ("unsupported", PValue::Int(unsupported)),
        ("accepted_fraction_percent", accepted_fraction_percent),
        (
            "strict_self_contained_accepted",
            PValue::Int(get_int(&strict_summary, "self_contained_accepted")?),
        ),
        (
            "pending_repair_unbound",
            PValue::Int(get_int(&strict_summary, "pending_repair_unbound")?),
        ),
        (
            "clean_provenance_self_contained_accepted",
            PValue::Int(clean_count),
        ),
        (
            "proof_consultation_log_lines",
            PValue::Int(proof_log_lines),
        ),
        (
            "independently_constructed_claim",
            PValue::Bool(truthy(clean.get("independently_constructed_claim"))),
        ),
        (
            "non_negotiable_constraints",
            PValue::Arr(vec![
                PValue::str("Coverage changes only through official-evaluator acceptance and the committed admission path."),
                PValue::str("Every admitted answer remains bound to statement, artifact, dependency closure and provenance."),
                PValue::str("Human proof consultation remains zero (proof-consultations log must stay 0 lines)."),
                PValue::str("Memory efficiency is not a substitute for a kernel-checked verdict and never weakens sealed noninterference."),
                PValue::str("Generated coverage/admission ledgers and historical receipts are not edited by optimisation work."),
            ]),
        ),
        (
            "next_actions",
            PValue::Arr(vec![
                obj(vec![
                    ("id", PValue::str("N1")),
                    ("action", PValue::str("Close the open forward-Montgomery branch with a generic bounded certificate and evaluate only through the official/kernel path; no coverage credit before a checked verdict and admission.")),
                    ("tracks", PValue::Arr(vec![PValue::str("open_blockers.fwd_mont_branch_19_residual_binary_atoms")])),
                    ("admission_effect", PValue::str("Potential constructor capability; strict admission requires official evaluator OK plus provenance/self-containment.")),
                ]),
                obj(vec![
                    ("id", PValue::str("N2")),
                    ("action", PValue::str("Promote incremental, transaction/snapshot, canonical-certificate and compact-evidence prototypes into the production construction path and report matched-policy measurements.")),
                    ("tracks", PValue::Arr(vec![PValue::str("memory_ladder"), PValue::str("transactions"), PValue::str("compact_evidence")])),
                    ("admission_effect", PValue::str("Improves construction cost/memory per obligation; can accelerate future admissions but adds zero accepted rows by itself.")),
                ]),
                obj(vec![
                    ("id", PValue::str("N3")),
                    ("action", PValue::str(format!("Repair the pending strict self-containment gaps through a sanctioned repair path without editing the {accepted}-row historical ledger."))),
                    ("tracks", PValue::Arr(vec![PValue::str("coverage.strict_admission.pending_repair_unbound")])),
                    ("admission_effect", PValue::str("Can increase strict self-contained admission within the existing accepted count; no coverage cell is mutated.")),
                ]),
                obj(vec![
                    ("id", PValue::str("N4")),
                    ("action", PValue::str("Grow the separate post-lock clean-provenance self-contained headline via clean constructions; keep it separate from historical acceptance and make no independent-construction claim.")),
                    ("tracks", PValue::Arr(vec![PValue::str("coverage.clean_provenance")])),
                    ("admission_effect", PValue::str(format!("Strengthens provenance assurance for future rows; never substituted for the {accepted}/{total} historical headline."))),
                ]),
                obj(vec![
                    ("id", PValue::str("N5")),
                    ("action", PValue::str("Meet the sub-gigabyte completed-proof target with a checked development verdict and matched-policy evidence before any sealed/reserve planning.")),
                    ("tracks", PValue::Arr(vec![PValue::str("open_blockers.sub_gigabyte_completed_proof_target"), PValue::str("memory_ladder")])),
                    ("admission_effect", PValue::str("Memory frontier progress only; admission still requires the full assurance path.")),
                ]),
            ]),
        ),
    ]);

    let mut sorted_sources = sources;
    sorted_sources.sort_by(|a, b| {
        a.get_str("path")
            .unwrap_or("")
            .cmp(b.get_str("path").unwrap_or(""))
    });
    Ok(obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(TASK)),
        ("generated_by", PValue::str("src/bin/doctrine_progress.rs")),
        ("scope", PValue::str("Read-only deterministic derivation from committed reports and measurement receipts; no coverage, reserve, admission, kernel, soundness or memory-gate verdict is changed; no generated axis-a file or historical receipt is modified.")),
        ("coverage", coverage),
        ("memory_ladder", memory_ladder),
        ("failed_construction", failed_construction),
        ("transactions", transactions),
        ("compact_evidence", compact_evidence),
        ("gates_and_decisions", gates_and_decisions),
        ("open_blockers", PValue::Arr(open_blockers)),
        ("strict_admissions", strict_admissions),
        ("invariants", PValue::Arr(invariants())),
        ("multipliers", PValue::Arr(multipliers())),
        ("sources", PValue::Arr(sorted_sources)),
    ]))
}

pub fn validate_document(doc: &PValue, root: &Path) -> Result<(), String> {
    let required_top = [
        "schema",
        "task",
        "generated_by",
        "scope",
        "coverage",
        "memory_ladder",
        "failed_construction",
        "transactions",
        "compact_evidence",
        "gates_and_decisions",
        "open_blockers",
        "strict_admissions",
        "invariants",
        "multipliers",
        "sources",
    ];
    let mut missing: Vec<&str> = required_top
        .iter()
        .copied()
        .filter(|key| doc.get(key).is_none())
        .collect();
    missing.sort();
    if !missing.is_empty() {
        return Err(format!("report missing required fields: {:?}", missing));
    }
    if doc.get_str("schema") != Some(SCHEMA) || doc.get_str("task") != Some(TASK) {
        return Err("report schema/task mismatch".to_string());
    }
    let cov = get(doc, "coverage")?;
    let total = get_int(cov, "total")?;
    let accepted = get_int(cov, "official_accepted")?;
    let unsupported = get_int(cov, "unsupported")?;
    if total <= 0 {
        return Err("coverage total must be positive".to_string());
    }
    if accepted + unsupported + get_int(cov, "official_failure")? + get_int(cov, "superseded")?
        != total
    {
        return Err("coverage components do not sum to total".to_string());
    }
    if get_int(cov, "proof_consultation_log_lines")? != 0 {
        return Err("proof-consultations log is not zero lines; zero-proof-consultation constraint violated".to_string());
    }
    let sa = get(doc, "strict_admissions")?;
    if get_int(sa, "official_accepted")? != accepted {
        return Err("strict admissions accepted count disagrees with coverage".to_string());
    }
    if get_int(sa, "unsupported")? != unsupported {
        return Err("strict admissions unsupported count disagrees with coverage".to_string());
    }
    let mem = get(doc, "memory_ladder")?;
    let anchor = get(mem, "anchor")?;
    if !truthy(anchor.get("sha256_verified")) {
        return Err("pinned witness baseline sha256 verification failed".to_string());
    }
    let pin_bytes = get_int(anchor, "peak_cgroup_bytes")?;
    let ladder = get(mem, "ladder")?
        .as_arr()
        .ok_or_else(|| "ladder not list".to_string())?;
    let multiples: Vec<i64> = ladder
        .iter()
        .map(|rung| get_int(rung, "multiple"))
        .collect::<Result<_, _>>()?;
    if multiples != LADDER_RUNGS {
        return Err("memory ladder rungs are incomplete or out of order".to_string());
    }
    let best = get_int(mem, "best_completed_whole_capture_bytes")?;
    for rung in ladder {
        let multiple = get_int(rung, "multiple")?;
        let expected_budget = pin_bytes / multiple;
        if get_int(rung, "budget_bytes")? != expected_budget {
            return Err(format!("ladder budget mismatch at {multiple}x"));
        }
        if truthy(rung.get("met")) != (best <= expected_budget) {
            return Err(format!("ladder met flag mismatch at {multiple}x"));
        }
    }
    if truthy(mem.get("gate_verified_pinned_reduction")) {
        return Err(
            "gate-verified pinned reduction is not supported by the pinned gate".to_string(),
        );
    }
    let invariants_list = get(doc, "invariants")?
        .as_arr()
        .ok_or_else(|| "invariants not list".to_string())?;
    let multipliers_list = get(doc, "multipliers")?
        .as_arr()
        .ok_or_else(|| "multipliers not list".to_string())?;
    if invariants_list.len() != 7 {
        return Err("exactly seven invariants are required".to_string());
    }
    if multipliers_list.len() != 9 {
        return Err("exactly nine multipliers are required".to_string());
    }
    let inv_ids: Vec<String> = invariants_list
        .iter()
        .map(|item| item.get_str("id").unwrap_or("").to_string())
        .collect();
    let expected_inv: Vec<String> = (1..=7).map(|i| format!("I{i}")).collect();
    if inv_ids != expected_inv {
        return Err("invariant ids must be I1..I7".to_string());
    }
    let mult_ids: Vec<String> = multipliers_list
        .iter()
        .map(|item| item.get_str("id").unwrap_or("").to_string())
        .collect();
    let expected_mult: Vec<String> = (1..=9).map(|i| format!("M{i}")).collect();
    if mult_ids != expected_mult {
        return Err("multiplier ids must be M1..M9".to_string());
    }
    for item in invariants_list.iter().chain(multipliers_list.iter()) {
        let status = item.get_str("status").unwrap_or("");
        if !matches!(status, "implemented" | "prototype" | "open") {
            return Err(format!(
                "invalid status for {}: '{}'",
                item.get_str("id").unwrap_or("None"),
                status
            ));
        }
        for key in ["mechanisms", "evidence"] {
            let paths = item
                .get(key)
                .and_then(PValue::as_arr)
                .filter(|paths| !paths.is_empty())
                .ok_or_else(|| {
                    format!("{} missing {key} paths", item.get_str("id").unwrap_or(""))
                })?;
            for rel in paths {
                let rel = rel.as_str().unwrap_or("");
                if !root.join(rel).is_file() {
                    return Err(format!(
                        "{} referenced path is missing: {rel}",
                        item.get_str("id").unwrap_or("")
                    ));
                }
            }
        }
        if !truthy(item.get("next_action"))
            || !truthy(
                item.get("tracked_metric")
                    .or_else(|| item.get("observed_in")),
            )
        {
            return Err(format!(
                "{} missing tracking/next-action field",
                item.get_str("id").unwrap_or("")
            ));
        }
    }
    let blockers = get(doc, "open_blockers")?
        .as_arr()
        .ok_or_else(|| "open_blockers not list".to_string())?;
    let branch = blockers
        .iter()
        .find(|b| b.get_str("id") == Some("fwd_mont_branch_19_residual_binary_atoms"));
    if branch.map(|b| {
        b.get("residual_binary_atoms")
            .map(PValue::is_null)
            .unwrap_or(true)
    }) != Some(false)
    {
        return Err("missing 19th-branch residual blocker".to_string());
    }
    let sub = blockers
        .iter()
        .find(|b| b.get_str("id") == Some("sub_gigabyte_completed_proof_target"));
    match sub {
        Some(sub)
            if truthy(sub.get("met"))
                == (get_int(sub, "observed_peak_cgroup_bytes")?
                    < get_int(sub, "threshold_bytes")?) => {}
        _ => return Err("sub-gigabyte blocker is inconsistent".to_string()),
    }
    for src in get(doc, "sources")?
        .as_arr()
        .ok_or_else(|| "sources not list".to_string())?
    {
        let rel = src.get_str("path").unwrap_or("");
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("source missing: {rel}"));
        }
        if sha256_file(&path)? != src.get_str("sha256").unwrap_or("") {
            return Err(format!("source digest mismatch: {rel}"));
        }
    }
    Ok(())
}

pub fn render_json(doc: &PValue) -> String {
    format!("{}\n", doc.dumps_pretty(2, true, false))
}

fn fmt_int_value(value: &PValue) -> String {
    let number = value.as_i64().unwrap_or(0);
    let negative = number < 0;
    let digits = number.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (digits.len() - idx) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    if negative {
        format!("-{grouped}")
    } else {
        grouped
    }
}

fn get_int_field<'a>(value: &'a PValue, key: &str) -> Result<&'a PValue, String> {
    get(value, key)
}

fn disp(value: &PValue) -> String {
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

fn disp_opt(value: Option<&PValue>) -> String {
    match value {
        None => "None".to_string(),
        Some(v) => disp(v),
    }
}

fn fmt_float(value: &PValue, digits: usize) -> String {
    fmt_fixed(value.as_f64().unwrap_or(0.0), digits)
}

fn join_source_refs(value: &PValue) -> String {
    value
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .map(|p| format!("`{}`", p.as_str().unwrap_or("")))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn render_markdown(doc: &PValue) -> Result<String, String> {
    let cov = get(doc, "coverage")?;
    let strict = get(cov, "strict_admission")?;
    let clean = get(cov, "clean_provenance")?;
    let mem = get(doc, "memory_ladder")?;
    let fc = get(doc, "failed_construction")?;
    let tx = get(doc, "transactions")?;
    let ce = get(doc, "compact_evidence")?;
    let gates = get(doc, "gates_and_decisions")?;
    let sa = get(doc, "strict_admissions")?;
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Doctrine progress toward 898/898 (tracked, generated)".to_string());
    lines.push(String::new());
    lines.push("> Generated deterministically by `src/bin/doctrine_progress.rs` from committed reports and measurement receipts. Do not hand-edit. Run `target/debug/doctrine_progress` to regenerate and `target/debug/doctrine_progress --check` to test freshness.".to_string());
    lines.push(String::new());
    lines.push(format!("**Scope:** {}", disp(get(doc, "scope")?)));
    lines.push(String::new());
    lines.push("## Strict coverage progress toward 898/898".to_string());
    lines.push(String::new());
    lines.push("| metric | value | source |".to_string());
    lines.push("|---|---:|---|".to_string());
    lines.push(format!(
        "| Official accepted coverage | **{} / {}** ({}%) | `{}` |",
        disp(get(cov, "official_accepted")?),
        disp(get(cov, "total")?),
        fmt_float(get(cov, "accepted_fraction_percent")?, 2),
        COVERAGE_REL
    ));
    lines.push(format!(
        "| Unsupported remaining | **{}** | `{}` |",
        disp(get(cov, "unsupported")?),
        COVERAGE_REL
    ));
    lines.push(format!(
        "| Recorded official failures / superseded | {} / {} | `{}` |",
        disp(get(cov, "official_failure")?),
        disp(get(cov, "superseded")?),
        COVERAGE_REL
    ));
    let arm = get(get(cov, "by_arch")?, "arm")?;
    let x86 = get(get(cov, "by_arch")?, "x86")?;
    let arm_acc = arm.get_i64("accepted").unwrap_or(0);
    let arm_uns = arm.get_i64("unsupported").unwrap_or(0);
    let x86_acc = x86.get_i64("accepted").unwrap_or(0);
    let x86_uns = x86.get_i64("unsupported").unwrap_or(0);
    lines.push(format!(
        "| By architecture | arm {}/{}; x86 {}/{} | `{}` |",
        arm_acc,
        arm_acc + arm_uns,
        x86_acc,
        x86_acc + x86_uns,
        COVERAGE_REL
    ));
    lines.push(format!(
        "| Strict self-containment admission | {} (eligible {}, ineligible {}, distinct unbound identifiers {}, occurrences {}) | `{}` |",
        disp(get(strict, "headline")?),
        disp(get(strict, "strict_admission_eligible_rows")?),
        disp(get(strict, "strict_admission_ineligible_rows")?),
        disp(get(strict, "distinct_unbound_identifiers")?),
        disp(get(strict, "unbound_identifier_occurrences")?),
        STRICT_REL
    ));
    let tasks = clean
        .get("tasks")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .map(|item| disp(item))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let tasks_display = if tasks.is_empty() {
        "none".to_string()
    } else {
        tasks
    };
    lines.push(format!(
        "| Third headline: post-lock clean-provenance self-contained | **{}** ({}); separate from historical acceptance and strict self-containment; independent-construction claim: {} | `{}` |",
        disp(get(clean, "count")?),
        tasks_display,
        disp_opt(clean.get("independently_constructed_claim")),
        CLEAN_REL
    ));
    lines.push(format!(
        "| Zero-proof-consultation constraint | proof-consultations log lines: **{}** | `{}` |",
        disp(get(cov, "proof_consultation_log_lines")?),
        PROOF_LOG_REL
    ));
    lines.push(String::new());
    lines.push(format!(
        "Coverage and strict admission are separate dimensions; this report adds no accepted row and changes no coverage cell. The non-negotiable objective is {}/{}; current official acceptance is {}/{}.",
        disp(get(cov, "total")?),
        disp(get(cov, "total")?),
        disp(get(cov, "official_accepted")?),
        disp(get(cov, "total")?)
    ));
    lines.push(String::new());
    lines.push("## Memory-efficiency ladder (anchored to completed runs)".to_string());
    lines.push(String::new());
    let anchor = get(mem, "anchor")?;
    lines.push(format!(
        "Pinned pre-programme completed witness baseline: **{} B** (`{}`, sha256 `{}`, verified={}).",
        fmt_int_value(get(anchor, "peak_cgroup_bytes")?),
        disp(get(anchor, "path")?),
        disp(get(anchor, "pinned_sha256")?),
        disp(get(anchor, "sha256_verified")?)
    ));
    lines.push(String::new());
    lines.push(
        "Completed kernel-checked witness runs recorded in the integration receipts:".to_string(),
    );
    lines.push(String::new());
    lines.push("| run | checked | whole-capture cgroup (B) | ratio to pinned | runtime-stage (B) | compile policy | source |".to_string());
    lines.push("|---|---:|---:|---:|---:|---|---|".to_string());
    for run in get(mem, "completed_runs")?.as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "| `{}` | {} | {} | {}x | {} | `{}` | `{}` |",
            disp(get(run, "id")?),
            disp(get(run, "checked")?),
            fmt_int_value(get(run, "whole_capture_cgroup_bytes")?),
            fmt_float(get(run, "raw_ratio_to_pinned")?, 6),
            fmt_int_value(get(run, "runtime_stage_cgroup_bytes")?),
            disp(get(run, "compile_memory_policy")?),
            disp(get(run, "source")?)
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "Best completed whole-capture value: **{} B** (`{}`), raw ratio **{}x** to the pinned baseline (raw reduction fraction {}).",
        fmt_int_value(get(mem, "best_completed_whole_capture_bytes")?),
        disp(get(mem, "best_completed_run")?),
        fmt_float(get(mem, "best_completed_raw_ratio_to_pinned")?, 6),
        fmt_float(get(mem, "best_completed_raw_reduction_fraction")?, 6)
    ));
    lines.push(String::new());
    lines
        .push("| ladder rung | required <= (B) | best completed (B) | met | gap (B) |".to_string());
    lines.push("|---:|---:|---:|---|---:|".to_string());
    for rung in get(mem, "ladder")?.as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "| {}x | {} | {} | {} | {} |",
            disp(get(rung, "multiple")?),
            fmt_int_value(get(rung, "budget_bytes")?),
            fmt_int_value(get(rung, "best_completed_whole_capture_bytes")?),
            disp(get(rung, "met")?),
            fmt_int_value(get(rung, "gap_bytes")?)
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "Any ladder rung met: **{}**. Gate-verified pinned reduction: **{}**.",
        disp(get(mem, "any_rung_met")?),
        disp(get(mem, "gate_verified_pinned_reduction")?)
    ));
    lines.push(String::new());
    for note in get(mem, "honest_limits")?.as_arr().unwrap_or(&[]) {
        lines.push(format!("- {}", disp(note)));
    }
    lines.push(String::new());
    lines.push("## Failed-construction scaling, restore and transactions".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Failed-construction benchmark (`{}`): gate_passed={}, errors={}, kernel_fp_unchanged={}.",
        FCB_REPORT_REL,
        disp(get(fc, "gate_passed")?),
        disp(get(fc, "errors")?),
        disp(get(fc, "kernel_fp_unchanged")?)
    ));
    lines.push(String::new());
    lines.push("| N | live delta (B) | peak sampled live (B) | max RSS (kB) | elapsed (s) | case alloc (B) |".to_string());
    lines.push("|---:|---:|---:|---:|---:|---:|".to_string());
    let scaling = get(fc, "scaling")?;
    for point in get(scaling, "points")?.as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "| {} | {} | {} | {} | {} | {} |",
            disp(get(point, "n")?),
            fmt_int_value(get(point, "live_delta_bytes")?),
            fmt_int_value(get(point, "peak_live_bytes")?),
            fmt_int_value(get(point, "max_rss_kb")?),
            fmt_float(get(point, "elapsed_s")?, 6),
            fmt_int_value(get(point, "case_alloc_bytes")?)
        ));
    }
    lines.push(String::new());
    let slope = get(scaling, "slope_bytes_per_failure")?;
    lines.push(format!(
        "- Post-full-GC live-delta slope: **{} B/failure** (R² {}); min/max live delta {}/{} B.",
        fmt_float(get(slope, "slope")?, 6),
        fmt_float(get(slope, "r2")?, 6),
        disp(get(scaling, "min_live_delta_bytes")?),
        disp(get(scaling, "max_live_delta_bytes")?)
    ));
    let mixed_drop = get(fc, "mixed_drop_control")?;
    lines.push(format!(
        "- Mixed drop control: max delta {} B, slope {} B/step.",
        disp(get(mixed_drop, "max_delta_bytes")?),
        fmt_float(
            &get(mixed_drop, "slope_bytes_per_step")?
                .get("slope")
                .cloned()
                .unwrap_or(PValue::Null),
            6
        )
    ));
    let mixed_retain = get(fc, "mixed_retain_last")?;
    lines.push(format!(
        "- Mixed retain at N={}: retained {} theorems / {} tree nodes, legitimate growth {} B ({} B/theorem).",
        disp(get(mixed_retain, "n")?),
        disp(get(mixed_retain, "retained_thms")?),
        disp(get(mixed_retain, "retained_tree_nodes")?),
        fmt_int_value(get(mixed_retain, "live_delta_bytes")?),
        fmt_float(get(mixed_retain, "legit_bytes_per_retained_theorem")?, 4)
    ));
    let restore = get(fc, "restore")?;
    lines.push(format!(
        "- Restore: {}/{} verified, max abs delta {} B, mean restore {} s, final snapshot verified {}.",
        disp(get(restore, "verified")?),
        disp(get(restore, "total")?),
        disp(get(restore, "max_abs_delta_bytes")?),
        fmt_float(get(restore, "mean_restore_elapsed_s")?, 6),
        disp(get(restore, "snapshot_verified")?)
    ));
    lines.push(String::new());
    lines.push("Mathematical transaction prototype and real-report ingest:".to_string());
    lines.push(String::new());
    lines.push("| transaction property | measured value |".to_string());
    lines.push("|---|---|".to_string());
    let fr = get(tx, "failure_rollback")?;
    lines.push(format!(
        "| Rollback live slopes | bytes {}, nodes {} |",
        disp(get(fr, "live_byte_slope")?),
        disp(get(fr, "live_node_slope")?)
    ));
    let uni = get(fr, "uniform_obstruction")?;
    lines.push(format!(
        "| Deduplicated obstruction ledger | {} occurrences -> {} record(s), {} B total, max record {} B (bound {} B) |",
        disp(get(uni, "occurrences")?),
        disp(get(uni, "ledger_records")?),
        disp(get(uni, "ledger_bytes")?),
        disp(get(uni, "max_obstruction_bytes")?),
        disp(get(uni, "ledger_max_bytes_bound")?)
    ));
    let si = get(tx, "snapshot_isolation")?;
    lines.push(format!(
        "| Snapshot isolation | committed unchanged={}, survived rollback={}, tx1_sees_tx2={}, tx2_sees_tx1={}, shared base {}/{} |",
        disp(get(si, "committed_digest_unchanged")?),
        disp(get(si, "snapshot_survived_rollback")?),
        disp(get(si, "tx1_sees_tx2")?),
        disp(get(si, "tx2_sees_tx1")?),
        disp(get(si, "shared_base_nodes_snap0_tx1_snapshot")?),
        disp(get(si, "shared_base_nodes_snap0_tx2")?)
    ));
    let tx_restore = get(tx, "restore")?;
    lines.push(format!(
        "| Snapshot restore | {}/{} verified, final_delta_nodes={}, max_abs_delta_nodes={}, slope={} |",
        disp(get(tx_restore, "verified")?),
        disp(get(tx_restore, "iterations")?),
        disp(get(tx_restore, "final_delta_nodes")?),
        disp(get(tx_restore, "max_abs_delta_nodes")?),
        disp(get(tx_restore, "delta_nodes_slope")?)
    ));
    let cr = get(tx, "commit_rejection")?;
    lines.push(format!(
        "| Verified commit rejection | {}/{} rejected, committed unchanged={} |",
        disp(get(cr, "rejected_attempts")?),
        disp(get(cr, "expected_rejections")?),
        disp(get(cr, "committed_unchanged")?)
    ));
    let cache = get(tx, "bounded_cache")?;
    lines.push(format!(
        "| Bounded cache / weak interning | entries {}/{}, bytes {}/{}, evictions {}, interner live {} -> {} after clear |",
        disp(get(cache, "cache_entries")?),
        disp(get(cache, "cache_max_entries")?),
        disp(get(cache, "cache_bytes")?),
        disp(get(cache, "cache_max_bytes")?),
        disp(get(cache, "evictions")?),
        disp(get(cache, "interner_live_with_cache")?),
        disp(get(cache, "interner_live_after_cache_clear")?)
    ));
    let ingest = get(tx, "real_report_ingest")?;
    lines.push(format!(
        "| Real T11.126.6 report ingest | cases {}, committed {}, rejected {}, failure events {}, max abandoned delta {} B, restore {}/{} |",
        disp(get(ingest, "cases_processed")?),
        disp(get(ingest, "committed_cases")?),
        disp(get(ingest, "rejected_cases")?),
        disp(get(ingest, "failure_events_represented")?),
        disp(get(ingest, "max_abandoned_live_delta_bytes")?),
        disp(get(ingest, "restore_verified")?),
        disp(get(ingest, "restore_cycles")?)
    ));
    lines.push(String::new());
    lines.push("## Compact evidence storage savings".to_string());
    lines.push(String::new());
    lines.push("| corpus | entries | input (B) | stored total (B) | overall ratio | object compression | dedup saved raw (B) | within commit limit | source |".to_string());
    lines.push("|---|---:|---:|---:|---:|---:|---:|---|---|".to_string());
    for key in ["receipts", "huge"] {
        let row = get(ce, key)?;
        lines.push(format!(
            "| {} | {} | {} | {} | {}x | {}x | {} | {} | `{}` |",
            key,
            disp(get(row, "entries")?),
            fmt_int_value(get(row, "input_bytes")?),
            fmt_int_value(get(row, "stored_total_bytes")?),
            fmt_float(get(row, "overall_ratio")?, 6),
            fmt_float(get(row, "compression_ratio")?, 6),
            fmt_int_value(get(row, "dedup_saved_raw_bytes")?),
            disp(get(row, "within_commit_limit")?),
            disp(get(row, "source")?)
        ));
    }
    lines.push(String::new());
    lines.push("## Gates and decision status".to_string());
    lines.push(String::new());
    let pb = get(gates, "pinned_baseline")?;
    lines.push(format!(
        "Pinned baseline: **{} B**, sha256 `{}`, verified={}.",
        fmt_int_value(get(pb, "peak_cgroup_bytes")?),
        disp(get(pb, "pinned_sha256")?),
        disp(get(pb, "sha256_verified")?)
    ));
    lines.push(String::new());
    lines.push("| gate | scope | mode | overall | comparable | compile policy | key metric | source sha256 |".to_string());
    lines.push("|---|---|---|---|---|---|---|---|".to_string());
    for (name, gate) in get(gates, "gates")?.as_obj().unwrap_or(&[]).to_vec() {
        let scope = get(&gate, "gate_scope")?.as_str().unwrap_or("");
        let key_metric = if scope == "runtime_stage" {
            "runtime_stage_cgroup_peak_bytes"
        } else {
            "peak_cgroup_bytes"
        };
        let metric = gate
            .get("metrics")
            .and_then(|m| m.get(key_metric))
            .cloned()
            .unwrap_or(PValue::obj(vec![]));
        lines.push(format!(
            "| `{}` | {} | {} | **{}** | {} | {} | {} -> {} (ratio {}, status {}) | `{}` |",
            name,
            disp(get(&gate, "gate_scope")?),
            disp(get(&gate, "comparison_mode")?),
            disp(get(&gate, "overall")?),
            disp(get(&gate, "comparable")?),
            disp(get(&gate, "compile_policy_classification")?),
            disp_opt(metric.get("baseline")),
            disp_opt(metric.get("candidate")),
            disp_opt(metric.get("ratio")),
            disp_opt(metric.get("status")),
            disp(get(&gate, "sha256")?)
        ));
    }
    lines.push(String::new());
    let cp = get(gates, "compile_policy")?;
    lines.push(format!(
        "Matched-pair compile policy: old=`{}`; current=`{}`; T11.126.14 current=`{}`.",
        disp(get(cp, "matched_pair_old")?),
        disp(get(cp, "matched_pair_current")?),
        disp(get(cp, "t11_126_14_current")?)
    ));
    lines.push(String::new());
    for decision in get(gates, "decisions")?.as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "- `{}`: status = {}",
            disp(get(decision, "path")?),
            disp(get(decision, "status")?)
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "Runtime-stage gate: {}.",
        disp(get(gates, "runtime_stage_gate_scope")?)
    ));
    lines.push(String::new());
    lines.push("## Open blockers".to_string());
    lines.push(String::new());
    for blocker in get(doc, "open_blockers")?.as_arr().unwrap_or(&[]) {
        let id = disp(get(blocker, "id")?);
        match id.as_str() {
            "fwd_mont_branch_19_residual_binary_atoms" => {
                lines.push(format!(
                    "- **{}** (`open`): bridge entry {}, done {}, residual binary atoms {} (split limit {}); peak cgroup {} B; checked={}, run_rc={}. Sources: {}",
                    id,
                    disp(get(blocker, "bridge_entry")?),
                    disp(get(blocker, "bridge_done")?),
                    disp(get(blocker, "residual_binary_atoms")?),
                    disp(get(blocker, "split_limit")?),
                    fmt_int_value(get(blocker, "peak_cgroup_bytes")?),
                    disp(get(blocker, "checked")?),
                    disp(get(blocker, "run_rc")?),
                    join_source_refs(get(blocker, "source")?)
                ));
            }
            "sub_gigabyte_completed_proof_target" => {
                lines.push(format!(
                    "- **{}** (`{}`, met={}): observed peak cgroup {} B vs threshold {} B; completed kernel verdict={}. Sources: {}",
                    id,
                    disp(get(blocker, "status")?),
                    disp(get(blocker, "met")?),
                    fmt_int_value(get(blocker, "observed_peak_cgroup_bytes")?),
                    fmt_int_value(get(blocker, "threshold_bytes")?),
                    disp(get(blocker, "completed_kernel_verdict")?),
                    join_source_refs(get(blocker, "source")?)
                ));
            }
            "unsupported_coverage_rows" => {
                lines.push(format!(
                    "- **{}** (`open`): {} of {} tasks remain unsupported. Source: `{}`",
                    id,
                    disp(get(blocker, "remaining")?),
                    disp(get(blocker, "total")?),
                    get(blocker, "source")?
                        .as_arr()
                        .and_then(|a| a.first())
                        .map(disp)
                        .unwrap_or_default()
                ));
            }
            "strict_admission_pending_repair" => {
                lines.push(format!(
                    "- **{}** (`open`): {} accepted rows need unbound-identifier repair; strict self-contained accepted={}. Source: `{}`",
                    id,
                    disp(get(blocker, "pending_repair_unbound")?),
                    disp(get(blocker, "self_contained_accepted")?),
                    get(blocker, "source")?.as_arr().and_then(|a| a.first()).map(disp).unwrap_or_default()
                ));
            }
            _ => lines.push(format!(
                "- **{}** (`{}`)",
                id,
                disp(get(blocker, "status")?)
            )),
        }
    }
    lines.push(String::new());
    lines.push("## Doctrine invariants".to_string());
    lines.push(String::new());
    lines.push("| id | invariant | status | tracked metric | next action |".to_string());
    lines.push("|---|---|---|---|---|".to_string());
    for inv in get(doc, "invariants")?.as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "| {} | {} | **{}** | `{}` | {} |",
            disp(get(inv, "id")?),
            disp(get(inv, "statement")?),
            disp(get(inv, "status")?),
            disp(get(inv, "tracked_metric")?),
            disp(get(inv, "next_action")?)
        ));
    }
    lines.push(String::new());
    lines.push("## Nine architectural multipliers".to_string());
    lines.push(String::new());
    lines.push("| id | multiplier | status | mechanisms | evidence | observed in | open requirement / next action |".to_string());
    lines.push("|---|---|---|---|---|---|---|".to_string());
    for mult in get(doc, "multipliers")?.as_arr().unwrap_or(&[]) {
        let mech = join_source_refs(get(mult, "mechanisms")?);
        let evid = join_source_refs(get(mult, "evidence")?);
        lines.push(format!(
            "| {} | {} | **{}** | {} | {} | `{}` | {} |",
            disp(get(mult, "id")?),
            disp(get(mult, "name")?),
            disp(get(mult, "status")?),
            mech,
            evid,
            disp(get(mult, "observed_in")?),
            disp(get(mult, "next_action")?)
        ));
    }
    lines.push(String::new());
    lines.push("## Strict admissions translation and next actions".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Target total {}; official accepted {} ({}%); unsupported {}; strict self-contained accepted {}; pending repair {}; clean-provenance headline {}; proof-consultations log lines {}; independent-construction claim {}.",
        disp(get(sa, "target_total")?),
        disp(get(sa, "official_accepted")?),
        fmt_float(get(sa, "accepted_fraction_percent")?, 2),
        disp(get(sa, "unsupported")?),
        disp(get(sa, "strict_self_contained_accepted")?),
        disp(get(sa, "pending_repair_unbound")?),
        disp(get(sa, "clean_provenance_self_contained_accepted")?),
        disp(get(sa, "proof_consultation_log_lines")?),
        disp(get(sa, "independently_constructed_claim")?)
    ));
    lines.push(String::new());
    lines.push("Non-negotiable constraints:".to_string());
    lines.push(String::new());
    for constraint in get(sa, "non_negotiable_constraints")?
        .as_arr()
        .unwrap_or(&[])
    {
        lines.push(format!("- {}", disp(constraint)));
    }
    lines.push(String::new());
    lines.push("| id | next action | tracks | admission effect |".to_string());
    lines.push("|---|---|---|---|".to_string());
    for action in get(sa, "next_actions")?.as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "| {} | {} | {} | {} |",
            disp(get(action, "id")?),
            disp(get(action, "action")?),
            join_source_refs(get(action, "tracks")?),
            disp(get(action, "admission_effect")?)
        ));
    }
    lines.push(String::new());
    lines.push("## Sources".to_string());
    lines.push(String::new());
    for src in get(doc, "sources")?.as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "- `{}` ({} B, `{}`)",
            disp(get(src, "path")?),
            fmt_int_value(get(src, "bytes")?),
            disp(get(src, "sha256")?)
        ));
    }
    lines.push(String::new());
    let _ = get_int_field;
    Ok(format!("{}\n", lines.join("\n")))
}

fn summary_line(doc: &PValue) -> Result<String, String> {
    let cov = get(doc, "coverage")?;
    let mem = get(doc, "memory_ladder")?;
    let strict = get(cov, "strict_admission")?;
    let clean = get(cov, "clean_provenance")?;
    Ok(format!(
        "accepted={}/{} unsupported={} strict_self_contained={} pending_repair={} clean_provenance={} best_completed_raw_ratio={}x ladder_any_met={}",
        disp(get(cov, "official_accepted")?),
        disp(get(cov, "total")?),
        disp(get(cov, "unsupported")?),
        disp(get(strict, "self_contained_accepted")?),
        disp(get(strict, "pending_repair_unbound")?),
        disp(get(clean, "count")?),
        fmt_float(get(mem, "best_completed_raw_ratio_to_pinned")?, 6),
        disp(get(mem, "any_rung_met")?)
    ))
}

fn arg_error(message: &str) -> i32 {
    eprintln!("doctrine_progress: error: {message}");
    2
}

pub fn run(argv: &[String]) -> i32 {
    let mut root = default_root();
    let mut check = false;
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                if i + 1 >= argv.len() {
                    return arg_error("argument --root: expected one argument");
                }
                root = PathBuf::from(&argv[i + 1]);
                i += 2;
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: doctrine_progress [--root DIR] [--check]");
                return 0;
            }
            other => {
                if let Some(value) = other.strip_prefix("--root=") {
                    root = PathBuf::from(value);
                    i += 1;
                } else {
                    return arg_error(&format!("unrecognized arguments: {other}"));
                }
            }
        }
    }
    let root = abs_norm(&root);
    let doc = match build_document(&root) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("doctrine_progress: REFUSED: {error}");
            return 2;
        }
    };
    if let Err(error) = validate_document(&doc, &root) {
        eprintln!("doctrine_progress: REFUSED: {error}");
        return 2;
    }
    let json_text = render_json(&doc);
    let md_text = match render_markdown(&doc) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("doctrine_progress: REFUSED: {error}");
            return 2;
        }
    };
    let summary = match summary_line(&doc) {
        Ok(line) => line,
        Err(error) => {
            eprintln!("doctrine_progress: REFUSED: {error}");
            return 2;
        }
    };
    if check {
        let mut ok = true;
        for (rel, expected) in [(JSON_REL, &json_text), (MD_REL, &md_text)] {
            let path = root.join(rel);
            if !path.is_file() {
                eprintln!("doctrine_progress: missing report {rel}");
                ok = false;
                continue;
            }
            let text = match fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("doctrine_progress: invalid report {rel}: {error}");
                    ok = false;
                    continue;
                }
            };
            if rel == JSON_REL {
                match crate::tools::measurement_util::read_json_str_py(&text) {
                    Ok(committed) => {
                        if let Err(error) = validate_document(&committed, &root) {
                            eprintln!("doctrine_progress: invalid report {rel}: {error}");
                            ok = false;
                            continue;
                        }
                    }
                    Err(error) => {
                        eprintln!("doctrine_progress: invalid report {rel}: {error}");
                        ok = false;
                        continue;
                    }
                }
            }
            if &text != expected {
                eprintln!("doctrine_progress: DRIFT: stale report {rel}");
                ok = false;
            }
        }
        if !ok {
            return 1;
        }
        println!("doctrine_progress: OK {summary}");
        return 0;
    }
    if let Err(error) = write_text_atomic(&root.join(JSON_REL), &json_text) {
        eprintln!("doctrine_progress: {error}");
        return 1;
    }
    if let Err(error) = write_text_atomic(&root.join(MD_REL), &md_text) {
        eprintln!("doctrine_progress: {error}");
        return 1;
    }
    println!(
        "doctrine_progress: wrote {} ({} bytes), {} ({} bytes); {}",
        JSON_REL,
        json_text.len(),
        MD_REL,
        md_text.len(),
        summary
    );
    0
}

use std::path::PathBuf;
