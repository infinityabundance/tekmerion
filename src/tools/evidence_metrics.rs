//! Dimension computations, typed evidence keys and authenticity helpers ported
//! from `tools/evidence_dimensions.py` (T11.131.2b).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::current_evidence;
use crate::tools::evidence_construction as construction;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const EMISSION_PATHS: &[&str] = &["standard", "inlined_answer"];
pub const FOUNDATIONAL_MASK: [i64; 3] = [1, 2, 3];
pub const INVENTORY_POLICY: &str = "relative-to-recorded-inventory";
pub const INVENTORY_POLICY_REASON: &str = "validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.";

pub const STATEMENT_ABSENT_REASON: &str = "no-per-task-expected-statement-digest-recorded: T11.1.4 binds each task to an expected conclusion digest derived from its specification, independent of any capture. No committed `task -> expected_statement_sha256` table exists yet. Establish it with `research/axis-a/expected-statements.csv` {task,statement_source,expected_statement_sha256,derivation}.";
pub const WITHHOLDING_ABSENT_REASON: &str = "no-verified-target-proof-withholding-record: independent construction requires a preregistered protocol in `research/protocols/withholding.json` naming the withheld artefacts (the human target proof and any pre-proved equivalent theorem) and a receipt verifying the withholding was in force while the answer was derived. `construction = generated` records who ran the emitter, not withholding; an identical answer digest is deterministic reproducibility, not independence.";
pub const TRANSPLANTED_REASON: &str = "disclosed-transplant: the coverage row records `construction = transplanted:<receipt>`, so the answer was derived from the human target proof body; the target proof was not withheld and the row is non-independent by definition.";

pub const EVIDENCE_KEY_COMPONENTS: &[&str] = &[
    "artifact",
    "statement",
    "certificate",
    "semantics",
    "dependencies",
    "target_manifest",
    "kernel",
];
pub const PROOF_KEY_COMPONENTS: &[&str] = EVIDENCE_KEY_COMPONENTS;
pub const CONSTRUCTION_COMPONENTS: &[&str] = &["engine", "configuration"];
pub const OBSERVATION_INPUTS: &[&str] = &[
    "proof_key",
    "construction_key",
    "observation_sha256",
    "transcript_sha256",
    "verdict",
];
pub const COLLECTION_COMPONENTS: &[&str] = &["ledger", "observation_sha256", "transcript_sha256"];
pub const CENSUS_COMPONENTS: &[&str] = &[
    "artifact",
    "statement",
    "certificate",
    "semantics",
    "dependencies",
    "target_manifest",
    "kernel",
    "engine",
    "configuration",
    "ledger",
    "observation_sha256",
    "transcript_sha256",
    "verdict",
];
pub const STRICT_COMPONENTS: &[&str] = &[
    "artifact",
    "statement",
    "certificate",
    "semantics",
    "dependencies",
    "target_manifest",
    "kernel",
    "engine",
    "configuration",
    "observation_sha256",
    "transcript_sha256",
    "verdict",
];
pub const CONFIGURATION_ROW_FIELDS: &[&str] = &[
    "configuration_sha256",
    "construction_configuration_sha256",
    "provenance_sha256",
];
pub const KEY_MATERIAL_PREFIX: &str = "evidence-proof-key/v2\n";
pub const CONSTRUCTION_KEY_PREFIX: &str = "evidence-construction-key/v1\n";
pub const OBSERVATION_KEY_PREFIX: &str = "evidence-observation-key/v2\n";
pub const COLLECTION_KEY_PREFIX: &str = "evidence-collection-key/v1\n";
pub const MERKLE_LEAF_PREFIX: &str = "merkle-leaf/v1\n";
pub const MERKLE_NODE_PREFIX: &str = "merkle-node/v1\n";
pub const EMITTER_SOURCE_PREFIX: &str = "emitter-source-identity/v1\n";
pub const EMITTER_SOURCE_FILES: &[&str] = &["Cargo.toml", "Cargo.lock"];
pub const SEMANTICS_FILE: &[(&str, &str)] =
    &[("arm", "arm/proofs/base.ml"), ("x86", "x86/proofs/base.ml")];

pub const DIMENSIONS: &[&str] = &[
    "historically_accepted",
    "valid_proof",
    "currently_reproducible",
    "dependency_closed",
    "artifact_bound",
    "independently_constructed",
    "statement_bound",
    "revoked",
    "currently_admissible",
];

pub fn dimension_policy(name: &str) -> &'static str {
    match name {
        "historically_accepted" => "frozen-official-eval-v1",
        "valid_proof" => "official-accepted-and-dependency-closed-v1",
        "currently_reproducible" => "emission-census-v1",
        "dependency_closed" => "dependency-closed-mask-1-2-3-v1",
        "artifact_bound" => "artifact-binding-sha256-v1",
        "independently_constructed" => "withholding-protocol-v1",
        "statement_bound" => "specification-derived-statement-v1",
        "revoked" => "ordered-evidence-lifecycle-v1",
        "currently_admissible" => "reviewer-conjunction-v1",
        _ => "",
    }
}

pub fn policy_note(policy: &str) -> &'static str {
    match policy {
        "frozen-official-eval-v1" => "historically_accepted is yes only when a frozen official-eval receipt carries an OK verdict for the task.",
        "official-accepted-and-dependency-closed-v1" => "valid_proof is yes only when the row is official_accepted and the dependency-closed replay row for it is PASS.",
        "emission-census-v1" => "currently_reproducible is yes only when the recorded emission row matches the audited answer AND its recorded emitter source identity equals the source tree measured right now; a missing row is unknown, not a known negative, and a recorded mismatch is no.  The source identity is what code was built, not a claim that a compiler rebuild is byte-reproducible.  A legacy row with no source identity keeps the historical binary-digest binding (stale-emitter-digest); a row with a source identity never consults the debug binary digest for this decision.  A validated construction record that records emitter_reproduces=false against receipted evidence is a recorded mismatch: no, not unknown.",
        "dependency-closed-mask-1-2-3-v1" => "dependency_closed is yes only for a replay row that is PASS with axiom mask [1,2,3], nhyps 0 and nfrees 0.",
        "artifact-binding-sha256-v1" => "artifact_bound is yes only when the bound object's live SHA-256 equals the recorded binding; a missing row or object is unknown.",
        "withholding-protocol-v1" => "independently_constructed is yes only for a verified target-proof withholding record; a disclosed `transplanted:` construction is no, and a `generated` label with no withholding record is unknown.  A validated construction record records HOW the answer was built: method=hand-guided (or templated/emitter/transplanted) is no, and a record that claims independence still needs the verified withholding record.  The policy does not infer hand-guidance from a coverage row alone.",
        "specification-derived-statement-v1" => "statement_bound is yes only for an expected conclusion digest derived from the specification with a recorded source and derivation command.",
        "reviewer-conjunction-v1" => "currently_admissible is the three-valued AND of valid_proof, artifact_bound, statement_bound, dependencies_valid and not_revoked; it does not require a strict bound observation, so a row can be admissible without a recomputed K_observation.  For a row carrying a construction record, the conjunction additionally requires a recomputed bound observation binding that record (construction_record_bound): the record is additive and must be bound by the observation path, never asserted.",
        "ordered-evidence-lifecycle-v1" => "revoked is derived by replaying the ordered lifecycle event stream S_{k+1}=Apply(S_k,E_k), not by set subtraction; a task is revoked only while its replayed state is superseded.",
        _ => "",
    }
}

pub fn policy_registry() -> Vec<String> {
    let mut set: BTreeSet<String> = BTreeSet::new();
    for name in DIMENSIONS {
        set.insert(dimension_policy(name).to_string());
    }
    set.insert("supersession-on-reemission-failure-v1".to_string());
    set.insert("sealed-checked-verdict-reinstatement-v1".to_string());
    set.into_iter().collect()
}

pub fn arch_of(task: &str) -> &str {
    task.split('.').next().unwrap_or("")
}

fn json_hex(value: Option<&Json>) -> bool {
    match value {
        Some(Json::Str(text)) => eu::is_hex64(Some(text)),
        _ => false,
    }
}

fn json_hex_lower(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(text)) if eu::is_hex64(Some(text)) => Some(text.trim().to_ascii_lowercase()),
        _ => None,
    }
}

fn component_reason(reasons: Option<&Json>, name: &str) -> String {
    reasons
        .and_then(|r| r.get(name))
        .map(eu::json_or_empty_str)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unavailable".to_string())
}

pub fn compute_evidence_key(components: &Json, reasons: Option<&Json>) -> (String, String) {
    let missing: Vec<&str> = PROOF_KEY_COMPONENTS
        .iter()
        .copied()
        .filter(|name| !json_hex(components.get(name)))
        .collect();
    if !missing.is_empty() {
        let detail: Vec<String> = missing
            .iter()
            .map(|name| format!("{name}={}", component_reason(reasons, name)))
            .collect();
        return (
            "unknown".to_string(),
            format!("unavailable-components:{}", detail.join(",")),
        );
    }
    let mut material = String::from(KEY_MATERIAL_PREFIX);
    for name in PROOF_KEY_COMPONENTS {
        let value = components.get(name).and_then(Json::as_str).unwrap_or("");
        material.push_str(&format!("{name}={value}\n"));
    }
    (eu::text_sha256(&material), String::new())
}

pub fn compute_construction_key(components: &Json, reasons: Option<&Json>) -> (String, String) {
    let mut missing = Vec::new();
    for name in CONSTRUCTION_COMPONENTS {
        if !json_hex(components.get(name)) {
            missing.push(*name);
        }
    }
    if !missing.is_empty() {
        let detail: Vec<String> = missing
            .iter()
            .map(|name| format!("{name}={}", component_reason(reasons, name)))
            .collect();
        return (
            "unknown".to_string(),
            format!("unavailable-components:{}", detail.join(",")),
        );
    }
    let mut material = String::from(CONSTRUCTION_KEY_PREFIX);
    for name in CONSTRUCTION_COMPONENTS {
        let value = components.get(name).and_then(Json::as_str).unwrap_or("");
        material.push_str(&format!("{name}={value}\n"));
    }
    (eu::text_sha256(&material), String::new())
}

pub fn compute_observation_key(components: &Json, reasons: Option<&Json>) -> (String, String) {
    let mut construction_key = json_hex_lower(components.get("construction_key"));
    let mut construction_reason = "unavailable".to_string();
    if construction_key.is_none() {
        let (derived, reason) = compute_construction_key(components, reasons);
        if eu::is_hex64(Some(&derived)) {
            construction_key = Some(derived);
        }
        construction_reason = reason;
    }
    let proof_key = json_hex_lower(components.get("proof_key"));
    let observation = json_hex_lower(components.get("observation_sha256"));
    let transcript = json_hex_lower(components.get("transcript_sha256"));
    let verdict = json_hex_lower(components.get("verdict"));
    let inputs: Vec<(&str, Option<String>)> = vec![
        ("proof_key", proof_key),
        ("construction_key", construction_key),
        ("observation_sha256", observation),
        ("transcript_sha256", transcript),
        ("verdict", verdict),
    ];
    let missing: Vec<&str> = inputs
        .iter()
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| *name)
        .collect();
    if !missing.is_empty() {
        let detail: Vec<String> = missing
            .iter()
            .map(|name| {
                if *name == "construction_key" {
                    format!("{name}={construction_reason}")
                } else {
                    format!("{name}={}", component_reason(reasons, name))
                }
            })
            .collect();
        return (
            "unknown".to_string(),
            format!("unavailable-inputs:{}", detail.join(",")),
        );
    }
    let mut material = String::from(OBSERVATION_KEY_PREFIX);
    for (name, value) in &inputs {
        material.push_str(&format!("{name}={}\n", value.as_deref().unwrap_or("")));
    }
    (eu::text_sha256(&material), String::new())
}

pub fn merkle_root(observation_keys: &[String]) -> (String, String) {
    if observation_keys.is_empty() {
        return ("unknown".to_string(), "empty-collection".to_string());
    }
    if observation_keys.iter().any(|key| !eu::is_hex64(Some(key))) {
        return (
            "unknown".to_string(),
            "unavailable-observation-key".to_string(),
        );
    }
    let mut level: Vec<String> = observation_keys
        .iter()
        .map(|key| eu::text_sha256(&format!("{MERKLE_LEAF_PREFIX}{key}")))
        .collect();
    while level.len() > 1 {
        if level.len() % 2 == 1 {
            let last = level.last().cloned().unwrap_or_default();
            level.push(last);
        }
        let mut next = Vec::new();
        let mut index = 0;
        while index < level.len() {
            let left = &level[index];
            let right = &level[index + 1];
            next.push(eu::text_sha256(&format!(
                "{MERKLE_NODE_PREFIX}{left}{right}"
            )));
            index += 2;
        }
        level = next;
    }
    (level[0].clone(), String::new())
}

pub fn collection_identity(observation_keys: &[String]) -> (String, String) {
    let (root, reason) = merkle_root(observation_keys);
    if !eu::is_hex64(Some(&root)) {
        return ("unknown".to_string(), reason);
    }
    let material = format!(
        "{COLLECTION_KEY_PREFIX}domain=ordered-log\nn={}\nroot={root}\n",
        observation_keys.len()
    );
    (eu::text_sha256(&material), String::new())
}

fn csv_field<'a>(row: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    row.get(key).map(String::as_str).unwrap_or("")
}

pub fn artifact_binding(
    ctx: &eu::EvidenceContext,
    task: &str,
    bindings: &BTreeMap<String, BTreeMap<String, String>>,
) -> (String, String) {
    let Some(row) = bindings.get(task) else {
        return ("unknown".to_string(), "no-binding-row".to_string());
    };
    let rel = csv_field(row, "object_path");
    let recorded = csv_field(row, "object_sha256").trim().to_ascii_lowercase();
    let full = ctx.root.join(rel);
    if !full.exists() {
        return ("unknown".to_string(), format!("object-missing:{rel}"));
    }
    let current = match eu::file_sha256(&full) {
        Ok(value) => value,
        Err(error) => {
            return (
                "no".to_string(),
                format!("sha256-mismatch:recorded={recorded}:current={error}"),
            )
        }
    };
    if current != recorded {
        return (
            "no".to_string(),
            format!("sha256-mismatch:recorded={recorded}:current={current}"),
        );
    }
    ("yes".to_string(), String::new())
}

pub fn emitter_digest(ctx: &eu::EvidenceContext, task: &str) -> Option<String> {
    let arch = arch_of(task);
    let path = match arch {
        "arm" => ctx.root.join("target/debug/emit"),
        "x86" => ctx.root.join("target/debug/emit_x86"),
        _ => return None,
    };
    if !path.exists() {
        return None;
    }
    eu::file_sha256(&path).ok()
}

fn walk_rs_files(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<_> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk_rs_files(&path, root, out);
        } else if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("rs") {
            let rel = gov_util::relpath(&path, root)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
}

pub fn emitter_source_files(ctx: &eu::EvidenceContext) -> Vec<String> {
    let mut paths = Vec::new();
    for name in EMITTER_SOURCE_FILES {
        if ctx.root.join(name).is_file() {
            paths.push((*name).to_string());
        }
    }
    let source_root = ctx.root.join("src");
    if source_root.is_dir() {
        walk_rs_files(&source_root, &ctx.root, &mut paths);
    }
    paths.sort();
    paths.dedup();
    paths
}

pub fn emitter_source_identity(ctx: &eu::EvidenceContext) -> String {
    let entries: Vec<Json> = emitter_source_files(ctx)
        .into_iter()
        .map(|rel| {
            let digest = eu::file_sha256(&ctx.root.join(&rel)).unwrap_or_default();
            Json::array([Json::Str(rel), Json::Str(digest)])
        })
        .collect();
    let material = format!(
        "{EMITTER_SOURCE_PREFIX}{}",
        json::encode_canonical(&Json::Arr(entries))
    );
    eu::text_sha256(&material)
}

pub fn current_emission_dimension(
    ctx: &eu::EvidenceContext,
    task: &str,
    audit_row: Option<&Json>,
    emission: &BTreeMap<String, BTreeMap<String, String>>,
    emitter_cache: &BTreeMap<String, Option<String>>,
    construction_entry: Option<&construction::ConstructionEntry>,
    source_identity: Option<&str>,
) -> (String, String) {
    let row = emission.get(task);
    if row.is_none() {
        if let Some(entry) = construction_entry {
            let record = &entry.record;
            let emitter_reproduces = record.get("emitter_reproduces");
            let where_path = format!("construction-record:{}", entry.path);
            if emitter_reproduces.and_then(Json::as_bool) == Some(false) {
                let attempts = construction::construction_evidence_paths(entry, "emitter-attempt");
                return (
                    "no".to_string(),
                    format!(
                        "{where_path}:emitter_reproduces=false;evidence={}",
                        attempts.join(",")
                    ),
                );
            }
            if emitter_reproduces.and_then(Json::as_bool) == Some(true) {
                let emitter_answer = record
                    .get("certificate")
                    .and_then(|c| c.get("answer_sha256"))
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                let audited = audit_row
                    .and_then(|r| r.get("answer_sha256"))
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                if eu::is_hex64(Some(&emitter_answer))
                    && eu::is_hex64(Some(&audited))
                    && emitter_answer != audited
                {
                    return (
                        "no".to_string(),
                        format!(
                            "{where_path}:emitter_reproduces=true:emitted={emitter_answer}:audited={audited}:exact-audited-answer-not-re-emitted"
                        ),
                    );
                }
                if eu::is_hex64(Some(&emitter_answer)) {
                    return (
                        "unknown".to_string(),
                        format!("{where_path}:emitter_reproduces=true;no-current-emission-row"),
                    );
                }
                return (
                    "unknown".to_string(),
                    format!("{where_path}:emitter_reproduces=true;answer-unrecorded"),
                );
            }
        }
        return ("unknown".to_string(), "no-current-emission-row".to_string());
    }
    let row = row.unwrap();
    let path = csv_field(row, "emission_path").trim().to_string();
    if !EMISSION_PATHS.contains(&path.as_str()) {
        return (
            "unknown".to_string(),
            format!("emission-path-unrecorded:{}", gov_util::py_repr(&path)),
        );
    }
    let got = csv_field(row, "emitted_sha256").trim().to_ascii_lowercase();
    let want = csv_field(row, "audit_sha256").trim().to_ascii_lowercase();
    let marks = csv_field(row, "matches").trim();
    let audit_sha = audit_row
        .and_then(|r| r.get("answer_sha256"))
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if marks != "yes" {
        let audit_display = if want.is_empty() { &audit_sha } else { &want };
        return (
            "no".to_string(),
            format!("current-emission-sha256-mismatch:emitted={got}:audit={audit_display}"),
        );
    }
    if !eu::is_hex64(Some(&got)) {
        return (
            "no".to_string(),
            format!(
                "current-emission-sha256-malformed:{}",
                gov_util::py_repr(&got)
            ),
        );
    }
    if !eu::is_hex64(Some(&want)) {
        return (
            "no".to_string(),
            format!(
                "current-emission-audit-sha256-malformed:{}",
                gov_util::py_repr(&want)
            ),
        );
    }
    if got != want {
        return (
            "no".to_string(),
            format!("current-emission-row-disagrees:emitted={got}:audit={want}"),
        );
    }
    if !audit_sha.is_empty() && got != audit_sha {
        return (
            "no".to_string(),
            format!("current-emission-row-disagrees-with-audit:row={got}:audit={audit_sha}"),
        );
    }
    let recorded_source = csv_field(row, "emitter_source_sha256")
        .trim()
        .to_ascii_lowercase();
    if !recorded_source.is_empty() {
        if !eu::is_hex64(Some(&recorded_source)) {
            return (
                "unknown".to_string(),
                format!(
                    "emitter-source-digest-malformed:{}",
                    gov_util::py_repr(&recorded_source)
                ),
            );
        }
        let current_source = source_identity
            .map(|s| s.to_string())
            .unwrap_or_else(|| emitter_source_identity(ctx));
        if recorded_source != current_source {
            return (
                "unknown".to_string(),
                format!("stale-emitter-source:recorded={recorded_source}:current={current_source}"),
            );
        }
        return ("yes".to_string(), String::new());
    }
    let recorded_emitter = csv_field(row, "emitter_sha256").trim().to_ascii_lowercase();
    if !eu::is_hex64(Some(&recorded_emitter)) {
        return (
            "unknown".to_string(),
            format!(
                "emitter-digest-unrecorded:{}",
                gov_util::py_repr(&recorded_emitter)
            ),
        );
    }
    let current_emitter = emitter_cache.get(arch_of(task));
    let Some(Some(current_emitter)) = current_emitter else {
        return ("unknown".to_string(), "emitter-binary-missing".to_string());
    };
    if recorded_emitter != *current_emitter {
        return (
            "unknown".to_string(),
            format!("stale-emitter-digest:recorded={recorded_emitter}:current={current_emitter}"),
        );
    }
    let recorded_bytes = csv_field(row, "emitter_bytes_sha256")
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&recorded_bytes)) {
        return (
            "unknown".to_string(),
            format!(
                "emitter-bytes-digest-unrecorded:{}",
                gov_util::py_repr(&recorded_bytes)
            ),
        );
    }
    ("yes".to_string(), String::new())
}

pub fn certificate_evidence(
    audit_row: Option<&Json>,
    emission_row: Option<&BTreeMap<String, String>>,
) -> (Option<String>, String) {
    let Some(row) = emission_row else {
        return (None, "certificate-no-recorded-emission-row".to_string());
    };
    if row.is_empty() {
        return (None, "certificate-no-recorded-emission-row".to_string());
    }
    let marks = csv_field(row, "matches").trim();
    let got = csv_field(row, "emitted_sha256").trim().to_ascii_lowercase();
    let want = csv_field(row, "audit_sha256").trim().to_ascii_lowercase();
    let audit_sha = audit_row
        .and_then(|r| r.get("answer_sha256"))
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if marks != "yes" {
        return (
            None,
            format!("certificate-recorded-emission-mismatch:{marks}"),
        );
    }
    if !eu::is_hex64(Some(&got)) || !eu::is_hex64(Some(&want)) || got != want {
        return (
            None,
            "certificate-recorded-emission-digest-disagrees".to_string(),
        );
    }
    if eu::is_hex64(Some(&audit_sha)) && got != audit_sha {
        return (
            None,
            "certificate-recorded-emission-disagrees-with-audit".to_string(),
        );
    }
    Some(if audit_sha.is_empty() { got } else { audit_sha })
        .map(|value| (Some(value), String::new()))
        .unwrap()
}

fn py_eq_zero(value: Option<&Json>) -> bool {
    match value {
        Some(Json::Int(n)) => *n == 0,
        Some(Json::UInt(n)) => *n == 0,
        Some(Json::Num(n)) => *n == 0.0,
        Some(Json::Bool(b)) => !*b,
        _ => false,
    }
}

fn mask_is_foundational(value: Option<&Json>) -> bool {
    let Some(Json::Arr(items)) = value else {
        return false;
    };
    if items.len() != 3 {
        return false;
    }
    items
        .iter()
        .zip(FOUNDATIONAL_MASK.iter())
        .all(|(item, want)| match item {
            Json::Int(n) => n == want,
            Json::UInt(n) => *n == *want as u64,
            Json::Bool(b) => (*b as i64) == *want,
            Json::Num(n) => *n == *want as f64,
            _ => false,
        })
}

pub fn dependency_dimension(task: &str, replay: &BTreeMap<String, Json>) -> (String, String) {
    let Some(row) = replay.get(task) else {
        return ("unknown".to_string(), "no-replay-row".to_string());
    };
    let mut problems: Vec<String> = Vec::new();
    let status_ok = row.get("status").and_then(Json::as_str) == Some("PASS");
    if !status_ok {
        let value = row.get("status").cloned().unwrap_or(Json::Null);
        problems.push(format!("status={}", eu::py_repr_value(&value)));
    }
    if !mask_is_foundational(row.get("axiom_mask_ids")) {
        let value = row.get("axiom_mask_ids").cloned().unwrap_or(Json::Null);
        problems.push(format!("axiom_mask_ids={}", eu::py_repr_value(&value)));
    }
    if !py_eq_zero(row.get("nhyps")) {
        let value = row.get("nhyps").cloned().unwrap_or(Json::Null);
        problems.push(format!("nhyps={}", eu::py_repr_value(&value)));
    }
    if !py_eq_zero(row.get("nfrees")) {
        let value = row.get("nfrees").cloned().unwrap_or(Json::Null);
        problems.push(format!("nfrees={}", eu::py_repr_value(&value)));
    }
    if !problems.is_empty() {
        return (
            "no".to_string(),
            format!("replay-not-dependency-closed:{}", problems.join(",")),
        );
    }
    ("yes".to_string(), String::new())
}

pub fn statement_dimension(
    task: &str,
    expected: &BTreeMap<String, BTreeMap<String, String>>,
) -> (String, String) {
    if expected.is_empty() {
        return ("unknown".to_string(), STATEMENT_ABSENT_REASON.to_string());
    }
    let Some(row) = expected.get(task) else {
        return (
            "unknown".to_string(),
            "no-expected-statement-row".to_string(),
        );
    };
    let want = csv_field(row, "expected_statement_sha256")
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&want)) {
        return (
            "unknown".to_string(),
            format!(
                "expected-statement-sha256-malformed:{}",
                gov_util::py_repr(&want)
            ),
        );
    }
    let source = csv_field(row, "statement_source").trim();
    let derivation = csv_field(row, "derivation").trim();
    if source.is_empty() || derivation.is_empty() {
        return (
            "unknown".to_string(),
            "expected-statement-derivation-unrecorded".to_string(),
        );
    }
    let got = csv_field(row, "adjudicated_conclusion_sha256")
        .trim()
        .to_ascii_lowercase();
    if !got.is_empty() {
        if !eu::is_hex64(Some(&got)) {
            return (
                "unknown".to_string(),
                format!(
                    "adjudicated-conclusion-sha256-malformed:{}",
                    gov_util::py_repr(&got)
                ),
            );
        }
        if got != want {
            return (
                "no".to_string(),
                format!("conclusion-mismatch:adjudicated={got}:expected={want}"),
            );
        }
    }
    ("yes".to_string(), String::new())
}

fn semantics_rel(arch: &str) -> Option<&'static str> {
    SEMANTICS_FILE
        .iter()
        .find(|(name, _)| *name == arch)
        .map(|(_, rel)| *rel)
}

pub fn evidence_components(
    ctx: &eu::EvidenceContext,
    task: &str,
    bindings: &BTreeMap<String, BTreeMap<String, String>>,
    artifact: &str,
    expected: &BTreeMap<String, BTreeMap<String, String>>,
    statement: &str,
    audit_row: Option<&Json>,
    reproducible: &str,
    certificate_sha: Option<&str>,
    certificate_reason: &str,
    replay: &BTreeMap<String, Json>,
    dependency: &str,
    ledger: &str,
    target_manifest: &str,
    root: &Path,
) -> (Json, Json) {
    let _ = audit_row;
    let mut components: BTreeMap<String, Json> = BTreeMap::new();
    let mut reasons: BTreeMap<String, Json> = BTreeMap::new();
    let empty = Json::object(Vec::<(String, Json)>::new());
    let row = replay.get(task).unwrap_or(&empty);
    let ledger_component = if eu::is_hex64(Some(ledger)) {
        Json::Str(ledger.trim().to_ascii_lowercase())
    } else {
        Json::Null
    };
    let mut set_component = |name: &str, value: Option<String>, reason: String| {
        components.insert(name.to_string(), value.map(Json::Str).unwrap_or(Json::Null));
        reasons.insert(name.to_string(), Json::Str(reason));
    };
    if artifact == "yes" {
        let sha = bindings
            .get(task)
            .map(|r| csv_field(r, "object_sha256").trim().to_ascii_lowercase())
            .unwrap_or_default();
        if eu::is_hex64(Some(&sha)) {
            set_component("artifact", Some(sha), String::new());
        } else {
            set_component("artifact", None, "artifact-sha256-malformed".to_string());
        }
    } else {
        set_component("artifact", None, format!("artifact-unavailable:{artifact}"));
    }
    if statement == "yes" {
        let sha = expected
            .get(task)
            .map(|r| {
                csv_field(r, "expected_statement_sha256")
                    .trim()
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();
        if eu::is_hex64(Some(&sha)) {
            set_component("statement", Some(sha), String::new());
        } else {
            set_component("statement", None, "statement-sha256-malformed".to_string());
        }
    } else {
        set_component(
            "statement",
            None,
            format!("statement-unavailable:{statement}"),
        );
    }
    if let Some(cert) = certificate_sha {
        if eu::is_hex64(Some(cert)) {
            set_component(
                "certificate",
                Some(cert.trim().to_ascii_lowercase()),
                String::new(),
            );
        } else {
            let reason = if certificate_reason.is_empty() {
                format!("certificate-unavailable:{reproducible}")
            } else {
                certificate_reason.to_string()
            };
            set_component("certificate", None, reason);
        }
    } else {
        let reason = if certificate_reason.is_empty() {
            format!("certificate-unavailable:{reproducible}")
        } else {
            certificate_reason.to_string()
        };
        set_component("certificate", None, reason);
    }
    let rel = semantics_rel(arch_of(task));
    let semantics_path = rel.map(|r| ctx.semantics_root.join(r));
    if let Some(path) = &semantics_path {
        if path.exists() {
            match eu::file_sha256(path) {
                Ok(digest) => set_component("semantics", Some(digest), String::new()),
                Err(error) => set_component(
                    "semantics",
                    None,
                    format!("semantics-model-missing:{rel:?}:{error}"),
                ),
            }
        } else {
            set_component(
                "semantics",
                None,
                format!("semantics-model-missing:{}", rel.unwrap_or("None")),
            );
        }
    } else {
        set_component(
            "semantics",
            None,
            "semantics-model-missing:None".to_string(),
        );
    }
    if dependency == "yes" {
        let body = Json::object([
            (
                "axiom_mask_ids",
                row.get("axiom_mask_ids").cloned().unwrap_or(Json::Null),
            ),
            ("nhyps", row.get("nhyps").cloned().unwrap_or(Json::Null)),
            ("nfrees", row.get("nfrees").cloned().unwrap_or(Json::Null)),
        ]);
        let material = format!("dependency-closure/v1\n{}\n", json::encode_canonical(&body));
        set_component(
            "dependencies",
            Some(eu::text_sha256(&material)),
            String::new(),
        );
    } else {
        set_component(
            "dependencies",
            None,
            format!("dependencies-unavailable:{dependency}"),
        );
    }
    if eu::is_hex64(Some(target_manifest)) {
        set_component(
            "target_manifest",
            Some(target_manifest.trim().to_ascii_lowercase()),
            String::new(),
        );
    } else {
        set_component(
            "target_manifest",
            None,
            "target-manifest-digest-malformed".to_string(),
        );
    }
    let engine = current_evidence::row_recorded_identity(row, current_evidence::ENGINE_ROW_FIELDS);
    if let Some(engine) = engine {
        if eu::is_hex64(Some(&engine)) {
            set_component("engine", Some(engine), String::new());
        } else {
            set_component("engine", None, "not-recorded-at-adjudication".to_string());
        }
    } else {
        set_component("engine", None, "not-recorded-at-adjudication".to_string());
    }
    let kernel = current_evidence::row_recorded_identity(row, current_evidence::KERNEL_ROW_FIELDS);
    if let Some(kernel) = kernel {
        if eu::is_hex64(Some(&kernel)) {
            set_component("kernel", Some(kernel), String::new());
        } else {
            set_component("kernel", None, "not-recorded-at-adjudication".to_string());
        }
    } else {
        set_component("kernel", None, "not-recorded-at-adjudication".to_string());
    }
    let configuration = current_evidence::row_recorded_identity(row, CONFIGURATION_ROW_FIELDS);
    if let Some(configuration) = configuration {
        if eu::is_hex64(Some(&configuration)) {
            set_component("configuration", Some(configuration), String::new());
        } else {
            set_component(
                "configuration",
                None,
                "not-recorded-at-adjudication".to_string(),
            );
        }
    } else {
        set_component(
            "configuration",
            None,
            "not-recorded-at-adjudication".to_string(),
        );
    }
    if eu::is_hex64(Some(ledger)) {
        set_component(
            "ledger",
            Some(ledger.trim().to_ascii_lowercase()),
            String::new(),
        );
    } else {
        set_component("ledger", None, "ledger-digest-malformed".to_string());
    }
    let observation = current_evidence::observation_identity(row);
    if let Some(observation) = observation {
        if eu::is_hex64(Some(&observation)) && Json::Str(observation.clone()) != ledger_component {
            set_component("observation_sha256", Some(observation), String::new());
        } else {
            let reason = if !eu::is_hex64(Some(&observation)) {
                "observation-unavailable:not-recorded-at-adjudication"
            } else {
                "observation-borrows-ledger-digest"
            };
            set_component("observation_sha256", None, reason.to_string());
        }
    } else {
        set_component(
            "observation_sha256",
            None,
            "observation-unavailable:not-recorded-at-adjudication".to_string(),
        );
    }
    let transcript = current_evidence::transcript_identity(row, Some(root));
    if let Some(transcript) = transcript {
        if eu::is_hex64(Some(&transcript)) && Json::Str(transcript.clone()) != ledger_component {
            set_component("transcript_sha256", Some(transcript), String::new());
        } else {
            let reason = if !eu::is_hex64(Some(&transcript)) {
                "transcript-unavailable:not-recorded-at-adjudication"
            } else {
                "transcript-borrows-ledger-digest"
            };
            set_component("transcript_sha256", None, reason.to_string());
        }
    } else {
        set_component(
            "transcript_sha256",
            None,
            "transcript-unavailable:not-recorded-at-adjudication".to_string(),
        );
    }
    let verdict = current_evidence::verdict_identity(row);
    if let Some(verdict) = verdict {
        if eu::is_hex64(Some(&verdict)) {
            set_component("verdict", Some(verdict), String::new());
        } else {
            set_component(
                "verdict",
                None,
                "verdict-unavailable:not-recorded-at-adjudication".to_string(),
            );
        }
    } else {
        set_component(
            "verdict",
            None,
            "verdict-unavailable:not-recorded-at-adjudication".to_string(),
        );
    }
    (Json::Obj(components), Json::Obj(reasons))
}

pub fn check_consistency(rows: &[Json]) -> (Vec<String>, Vec<(String, String)>) {
    if rows.is_empty() {
        return (
            Vec::new(),
            vec![("(table)".to_string(), "empty-table".to_string())],
        );
    }
    let mut by_task: BTreeMap<String, Vec<(Option<String>, String)>> = BTreeMap::new();
    for row in rows {
        let task = row.get("task").map(eu::py_str).unwrap_or_default();
        let supplied = row
            .get("evidence_key")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let names: Vec<&str> = PROOF_KEY_COMPONENTS
            .iter()
            .copied()
            .filter(|name| row.get(name).is_some())
            .collect();
        let mut recomputed: Option<String> = None;
        if !names.is_empty() {
            let values: Vec<Option<&str>> = names
                .iter()
                .map(|name| row.get(name).and_then(Json::as_str))
                .collect();
            if values.iter().all(|v| eu::is_hex64(*v)) {
                let mut material = String::from(KEY_MATERIAL_PREFIX);
                for (index, name) in names.iter().enumerate() {
                    let value = values[index].unwrap_or("").trim().to_ascii_lowercase();
                    material.push_str(&format!("{name}={value}\n"));
                }
                recomputed = Some(eu::text_sha256(&material));
            }
        }
        let entry = by_task.entry(task).or_default();
        if !names.is_empty() {
            match &recomputed {
                None => entry.push((None, "name-only-match:evidence-key-unavailable".to_string())),
                Some(value) => {
                    if eu::is_hex64(Some(&supplied)) && supplied != *value {
                        entry.push((
                            None,
                            format!(
                                "key-components-mismatch:supplied={supplied}:recomputed={value}"
                            ),
                        ));
                    } else {
                        entry.push((Some(value.clone()), String::new()));
                    }
                }
            }
        } else if eu::is_hex64(Some(&supplied)) {
            entry.push((None, "key-without-components".to_string()));
        } else {
            entry.push((None, "name-only-match:evidence-key-unavailable".to_string()));
        }
    }
    let mut admitted = Vec::new();
    let mut refusals = Vec::new();
    for (task, entries) in by_task {
        if let Some((_, reason)) = entries.iter().find(|(_, reason)| !reason.is_empty()) {
            refusals.push((task, reason.clone()));
            continue;
        }
        let mut unique: BTreeSet<String> = BTreeSet::new();
        for (key, _) in &entries {
            if let Some(key) = key {
                unique.insert(key.clone());
            }
        }
        if unique.len() != 1 {
            let joined: Vec<String> = unique.into_iter().collect();
            refusals.push((
                task,
                format!("conflicting-evidence-keys:{}", joined.join(",")),
            ));
            continue;
        }
        admitted.push(task);
    }
    (admitted, refusals)
}

pub fn bytes_digest(
    ctx: &eu::EvidenceContext,
    path: Option<&str>,
    encoding: Option<&str>,
) -> Option<String> {
    let raw = path?;
    let full = eu::resolve_root_path(&ctx.root, raw)?;
    if !full.is_file() {
        return None;
    }
    let mut data = fs::read(&full).ok()?;
    if encoding.unwrap_or("").trim().to_ascii_lowercase() == "gzip" {
        data = eu::gzip_decompress(&data).ok()?;
    }
    Some(crate::tools::sha256::hex(&data))
}

pub fn self_containment_problems(
    ctx: &eu::EvidenceContext,
    task: Option<&str>,
    certificate_path: Option<&Json>,
    statement_path: Option<&Json>,
) -> Vec<String> {
    let Some(task) = task.filter(|t| !t.is_empty()) else {
        return vec!["self_containment:task-missing".to_string()];
    };
    let answer_path = crate::tools::evidence_adjudication::record_path(&ctx.root, certificate_path);
    let query_path = crate::tools::evidence_adjudication::record_path(&ctx.root, statement_path);
    let Some(answer_path) = answer_path else {
        return vec!["self_containment:certificate-path-missing".to_string()];
    };
    let Some(query_path) = query_path else {
        return vec!["self_containment:statement-path-missing".to_string()];
    };
    let mut problems = match crate::tools::answer_self_containment::check_answer_files(
        &ctx.root,
        task,
        &answer_path,
        &query_path,
    ) {
        Ok((problems, _scanned)) => problems,
        Err(problems) => problems,
    };
    let status_problem =
        crate::tools::self_containment_status::strict_gate_problem(task, &ctx.root);
    if !status_problem.is_empty() {
        problems.push(status_problem);
    }
    problems
}

pub fn self_containment_refusal(
    ctx: &eu::EvidenceContext,
    task: &str,
    certificate_path: Option<&Json>,
    statement_path: Option<&Json>,
) -> String {
    self_containment_problems(ctx, Some(task), certificate_path, statement_path).join("; ")
}

pub fn admit_strict(
    ctx: &eu::EvidenceContext,
    rows: &[Json],
) -> (Vec<String>, Vec<(String, String)>) {
    if rows.is_empty() {
        return (
            Vec::new(),
            vec![("(table)".to_string(), "empty-table".to_string())],
        );
    }
    let mut admitted = Vec::new();
    let mut refusals = Vec::new();
    for row in rows {
        let task = row.get("task").map(eu::py_str).unwrap_or_default();
        let missing: Vec<&str> = STRICT_COMPONENTS
            .iter()
            .copied()
            .filter(|name| !json_hex(row.get(name)))
            .collect();
        if !missing.is_empty() {
            refusals.push((
                task,
                format!("partial-identity:missing:{}", missing.join(",")),
            ));
            continue;
        }
        let (proof_key, proof_reason) = compute_evidence_key(row, None);
        let supplied_proof = {
            let from_proof = row
                .get("proof_key")
                .map(eu::json_or_empty_str)
                .unwrap_or_default();
            let from_evidence = row
                .get("evidence_key")
                .map(eu::json_or_empty_str)
                .unwrap_or_default();
            if !from_proof.is_empty() {
                from_proof
            } else {
                from_evidence
            }
        }
        .trim()
        .to_ascii_lowercase();
        if !eu::is_hex64(Some(&proof_key)) {
            refusals.push((task, format!("K_proof-unavailable:{proof_reason}")));
            continue;
        }
        if eu::is_hex64(Some(&supplied_proof)) && supplied_proof != proof_key {
            refusals.push((
                task,
                format!(
                    "K_proof-components-mismatch:supplied={supplied_proof}:recomputed={proof_key}"
                ),
            ));
            continue;
        }
        let (construction_key, construction_reason) = compute_construction_key(row, None);
        let supplied_construction = row
            .get("construction_key")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !eu::is_hex64(Some(&construction_key)) {
            refusals.push((
                task,
                format!("K_construction-unavailable:{construction_reason}"),
            ));
            continue;
        }
        if eu::is_hex64(Some(&supplied_construction)) && supplied_construction != construction_key {
            refusals.push((
                task,
                format!("K_construction-components-mismatch:supplied={supplied_construction}:recomputed={construction_key}"),
            ));
            continue;
        }
        let mut observation_components = row.clone();
        eu::json_obj_mut_set(
            &mut observation_components,
            "proof_key",
            Json::Str(proof_key.clone()),
        );
        eu::json_obj_mut_set(
            &mut observation_components,
            "construction_key",
            Json::Str(construction_key.clone()),
        );
        let (observation_key, observation_reason) =
            compute_observation_key(&observation_components, None);
        let supplied_observation = row
            .get("observation_key")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !eu::is_hex64(Some(&observation_key)) {
            refusals.push((
                task,
                format!("K_observation-unavailable:{observation_reason}"),
            ));
            continue;
        }
        if eu::is_hex64(Some(&supplied_observation)) && supplied_observation != observation_key {
            refusals.push((
                task,
                format!("K_observation-components-mismatch:supplied={supplied_observation}:recomputed={observation_key}"),
            ));
            continue;
        }
        let byte_checks: Vec<(&str, Option<&str>, Option<&str>, Option<&str>)> = vec![
            (
                "artifact",
                row.get("artifact_path").and_then(Json::as_str),
                None,
                row.get("artifact").and_then(Json::as_str),
            ),
            (
                "certificate",
                row.get("certificate_path").and_then(Json::as_str),
                None,
                row.get("certificate").and_then(Json::as_str),
            ),
            (
                "statement",
                row.get("statement_path").and_then(Json::as_str),
                None,
                row.get("statement_file_sha256").and_then(Json::as_str),
            ),
            (
                "transcript",
                row.get("transcript_path").and_then(Json::as_str),
                row.get("transcript_encoding").and_then(Json::as_str),
                row.get("transcript_sha256").and_then(Json::as_str),
            ),
        ];
        let mut refusal = String::new();
        for (label, path, encoding, recorded) in byte_checks {
            let path_ok = path.map(|p| !p.is_empty()).unwrap_or(false);
            if !path_ok {
                refusal = format!("authenticity-unavailable:{label}:no-byte-path");
                break;
            }
            let recorded = recorded.unwrap_or("").trim().to_ascii_lowercase();
            if !eu::is_hex64(Some(&recorded)) {
                refusal = format!("authenticity-unavailable:{label}:digest-unrecorded");
                break;
            }
            match bytes_digest(ctx, path, encoding) {
                None => {
                    refusal = format!(
                        "authenticity-unavailable:{label}:bytes-unreadable:{}",
                        path.unwrap_or("")
                    );
                    break;
                }
                Some(actual) => {
                    if actual != recorded {
                        refusal = format!(
                            "authenticity-mismatch:{label}:recorded={recorded}:actual={actual}"
                        );
                        break;
                    }
                }
            }
        }
        if !refusal.is_empty() {
            refusals.push((task, refusal));
            continue;
        }
        let containment = self_containment_refusal(
            ctx,
            &task,
            row.get("certificate_path"),
            row.get("statement_path"),
        );
        if !containment.is_empty() {
            refusals.push((task, containment));
            continue;
        }
        admitted.push(task);
    }
    (admitted, refusals)
}

fn resolve_path_opt(ctx: &eu::EvidenceContext, path: Option<&str>) -> Option<std::path::PathBuf> {
    let path = path?;
    if path.is_empty() {
        return None;
    }
    eu::resolve_root_path(&ctx.root, path)
}

pub fn authenticate_path(
    ctx: &eu::EvidenceContext,
    path: Option<&str>,
    recorded: Option<&str>,
) -> (String, String) {
    let Some(path) = path.filter(|p| !p.is_empty()) else {
        return ("unknown".to_string(), "path-unrecorded".to_string());
    };
    let recorded = recorded.unwrap_or("");
    if !eu::is_hex64(Some(recorded)) {
        return (
            "unknown".to_string(),
            format!(
                "recorded-digest-unavailable:{}",
                gov_util::py_repr(recorded)
            ),
        );
    }
    let Some(full) = resolve_path_opt(ctx, Some(path)) else {
        return ("unknown".to_string(), format!("bytes-unavailable:{path}"));
    };
    if !full.is_file() {
        return ("unknown".to_string(), format!("bytes-unavailable:{path}"));
    }
    let actual = match eu::file_sha256(&full) {
        Ok(value) => value,
        Err(_) => {
            return ("unknown".to_string(), format!("bytes-unavailable:{path}"));
        }
    };
    let recorded = recorded.trim().to_ascii_lowercase();
    if actual != recorded {
        return (
            "no".to_string(),
            format!("digest-mismatch:recorded={recorded}:actual={actual}"),
        );
    }
    ("yes".to_string(), String::new())
}

fn shlex_split(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut chars = command.chars().peekable();
    let mut quote: Option<char> = None;
    let mut started = false;
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if ch == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                started = true;
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    current.push(next);
                    started = true;
                }
            }
            ch if ch.is_whitespace() => {
                if started || !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            other => {
                current.push(other);
                started = true;
            }
        }
    }
    if started || !current.is_empty() {
        words.push(current);
    }
    words
}

pub fn certificate_path(
    ctx: &eu::EvidenceContext,
    task: &str,
    emission_row: Option<&BTreeMap<String, String>>,
) -> String {
    let Some(row) = emission_row else {
        return String::new();
    };
    let command = csv_field(row, "command");
    let words = shlex_split(command);
    for (index, word) in words.iter().enumerate() {
        if word == "--out" && index + 1 < words.len() {
            return words[index + 1].clone();
        }
    }
    let fallback = format!(".bench/xcii349/{task}.answer.txt");
    if ctx.root.join(&fallback).exists() {
        fallback
    } else {
        String::new()
    }
}

fn recorded_value(value: Option<&Json>) -> String {
    let text = value.map(eu::json_or_empty_str).unwrap_or_default();
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("unknown") {
        String::new()
    } else {
        trimmed.to_string()
    }
}

fn row_str(row: &Json, key: &str) -> String {
    row.get(key).map(eu::py_str).unwrap_or_default()
}

pub fn authenticity_result(
    ctx: &eu::EvidenceContext,
    task: &str,
    row: &Json,
    bindings: &BTreeMap<String, BTreeMap<String, String>>,
    expected: &BTreeMap<String, BTreeMap<String, String>>,
    emission: &BTreeMap<String, BTreeMap<String, String>>,
) -> Json {
    let binding = bindings.get(task);
    let statement_row = expected.get(task);
    let emission_row = emission.get(task);
    let artifact_path = {
        let from_row = row_str(row, "artifact_path");
        if !from_row.is_empty() {
            from_row
        } else {
            binding
                .map(|b| csv_field(b, "object_path").to_string())
                .unwrap_or_default()
        }
    };
    let artifact_sha = {
        let from_row = recorded_value(row.get("artifact_sha256"));
        if !from_row.is_empty() {
            from_row
        } else {
            let from_alt = recorded_value(row.get("artifact"));
            if !from_alt.is_empty() {
                from_alt
            } else {
                binding
                    .map(|b| csv_field(b, "object_sha256").to_string())
                    .unwrap_or_default()
            }
        }
    };
    let certificate_path_entry = {
        let from_row = row_str(row, "certificate_path");
        if !from_row.is_empty() {
            from_row
        } else {
            certificate_path(ctx, task, emission_row)
        }
    };
    let certificate_sha = {
        let from_row = recorded_value(row.get("certificate_sha256"));
        if !from_row.is_empty() {
            from_row
        } else {
            let from_alt = recorded_value(row.get("certificate"));
            if !from_alt.is_empty() {
                from_alt
            } else {
                emission_row
                    .map(|e| csv_field(e, "emitted_sha256").to_string())
                    .unwrap_or_default()
            }
        }
    };
    let statement_path = row_str(row, "statement_path");
    let statement_sha = {
        let from_row = recorded_value(row.get("statement_sha256"));
        if !from_row.is_empty() {
            from_row
        } else {
            let from_alt = recorded_value(row.get("statement"));
            if !from_alt.is_empty() {
                from_alt
            } else {
                statement_row
                    .map(|r| csv_field(r, "expected_statement_sha256").to_string())
                    .unwrap_or_default()
            }
        }
    };
    let artifact = authenticate_path(ctx, Some(&artifact_path), Some(&artifact_sha));
    let statement = authenticate_path(ctx, Some(&statement_path), Some(&statement_sha));
    let certificate = authenticate_path(ctx, Some(&certificate_path_entry), Some(&certificate_sha));
    let overall = if [&artifact, &statement, &certificate]
        .iter()
        .any(|(value, _)| value == "no")
    {
        "no"
    } else if [&artifact, &statement, &certificate]
        .iter()
        .any(|(value, _)| value == "unknown")
    {
        "unknown"
    } else {
        "yes"
    };
    Json::object([
        ("task", Json::Str(task.to_string())),
        ("overall", Json::Str(overall.to_string())),
        (
            "components",
            Json::object([
                (
                    "artifact",
                    Json::array([Json::Str(artifact.0), Json::Str(artifact.1)]),
                ),
                (
                    "statement",
                    Json::array([Json::Str(statement.0), Json::Str(statement.1)]),
                ),
                (
                    "certificate",
                    Json::array([Json::Str(certificate.0), Json::Str(certificate.1)]),
                ),
            ]),
        ),
    ])
}

pub fn and3(conjuncts: &[(&str, &str)]) -> String {
    if conjuncts.iter().any(|(_, value)| *value == "no") {
        return "no".to_string();
    }
    if conjuncts.iter().any(|(_, value)| *value == "unknown") {
        return "unknown".to_string();
    }
    "yes".to_string()
}

pub fn observation_denominator(
    directory: &str,
    benchmark_tasks: Option<&BTreeSet<String>>,
) -> Option<Json> {
    if directory.is_empty() {
        return None;
    }
    let dir = Path::new(directory);
    if !dir.is_dir() {
        return None;
    }
    let split = benchmark_tasks.is_some();
    let benchmark = benchmark_tasks.cloned().unwrap_or_default();
    let mut admitted = 0i64;
    let mut refused = 0i64;
    let mut total = 0i64;
    let mut benchmark_admitted = 0i64;
    let mut benchmark_refused = 0i64;
    let mut benchmark_total = 0i64;
    let mut extra_admitted = 0i64;
    let mut extra_refused = 0i64;
    let mut extra_total = 0i64;
    let mut names: Vec<String> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
        .collect();
    names.sort();
    for name in names {
        let task_dir = dir.join(&name);
        if !task_dir.is_dir() {
            continue;
        }
        let observation_path = task_dir.join("observation.json");
        let refusal_path = task_dir.join("refusal.json");
        let has_observation = observation_path.is_file();
        let has_refusal = refusal_path.is_file();
        if !has_observation && !has_refusal {
            continue;
        }
        total += 1;
        let mut task = name.clone();
        if has_observation {
            admitted += 1;
            if let Ok(doc) = eu::read_json(&observation_path) {
                if let Some(value) = doc.get("task") {
                    if !value.is_null() {
                        let text = eu::py_str(value);
                        if !text.is_empty() {
                            task = text;
                        }
                    }
                }
            }
        } else {
            refused += 1;
            if let Ok(doc) = eu::read_json(&refusal_path) {
                if let Some(value) = doc.get("task") {
                    if !value.is_null() {
                        let text = eu::py_str(value);
                        if !text.is_empty() {
                            task = text;
                        }
                    }
                }
            }
        }
        if split {
            let in_benchmark = benchmark.contains(&task);
            if in_benchmark {
                benchmark_total += 1;
                if has_observation {
                    benchmark_admitted += 1;
                } else {
                    benchmark_refused += 1;
                }
            } else {
                extra_total += 1;
                if has_observation {
                    extra_admitted += 1;
                } else {
                    extra_refused += 1;
                }
            }
        }
    }
    if total == 0 {
        return None;
    }
    Some(Json::object([
        ("admitted", Json::Int(admitted)),
        ("refused", Json::Int(refused)),
        ("total", Json::Int(total)),
        ("split", Json::Bool(split)),
        ("benchmark_admitted", Json::Int(benchmark_admitted)),
        ("benchmark_refused", Json::Int(benchmark_refused)),
        ("benchmark_total", Json::Int(benchmark_total)),
        ("extra_admitted", Json::Int(extra_admitted)),
        ("extra_refused", Json::Int(extra_refused)),
        ("extra_total", Json::Int(extra_total)),
        (
            "historical_admitted",
            Json::Int(if split { benchmark_admitted } else { admitted }),
        ),
        (
            "historical_total",
            Json::Int(if split { benchmark_total } else { total }),
        ),
    ]))
}

pub fn denominator_line(counts: Option<&Json>) -> String {
    let Some(counts) = counts else {
        return "observation_denominator unavailable".to_string();
    };
    let get_int = |name: &str| counts.get_i64(name).unwrap_or(0);
    let line = format!(
        "{} admitted, {} refused, of {}",
        get_int("admitted"),
        get_int("refused"),
        get_int("total")
    );
    if counts.get_bool("split") == Some(true) {
        return format!(
            "{line} (benchmark {}/{}, extra {}/{})",
            get_int("benchmark_admitted"),
            get_int("benchmark_total"),
            get_int("extra_admitted"),
            get_int("extra_total")
        );
    }
    format!(
        "{line} (historical {}/{})",
        get_int("historical_admitted"),
        get_int("historical_total")
    )
}
