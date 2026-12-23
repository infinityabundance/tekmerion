//! Native port of `tools/reserve_scope.py` (T11.131.6b).
//! Mechanical shape-tested reserve scope gate with v1/v4 witness rules.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::bigint_util::BigNat;
use crate::tools::measurement_regex::{Regex, RegexOptions};
use crate::tools::measurement_util::PValue;
use crate::tools::reuse_guard;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.reserve-shape-witnesses/v1";
pub const WITNESS_METADATA_SCHEMA_V4: &str = "tekmerion.reserve-witness-metadata/v4";
pub const WITNESS_RULE_VERSION_V4: &str = "v4";
pub const TARGET_CONTRACTS_SCHEMA_V4: &str = "tekmerion.reserve-target-contracts/v4";
pub const PUBLIC_MODULUS_SCHEMA: &str = "tekmerion.public-modulus-definitions/v1";
pub const PUBLIC_MODULUS_REL: &str = "research/axis-a/public-modulus-definitions.json";
pub const DEFAULT_TARGET_CONTRACTS_V4_REL: &str =
    "research/axis-a/reserve-target-contracts-v4.json";
pub const V4_RESIDUE_CLASSES: [&str; 3] = ["single_small_limb", "multi_limb", "power_of_two_shift"];
pub const V4_SUPPORTED_CLASSES: [&str; 3] = [
    "forward_montgomery_conversion",
    "constant_multiply_mod",
    "fixed_width_x86_demont_inverse_mod",
];
pub const ALLOWED_SOURCE_CLASSES: [&str; 2] = ["exposed", "private_dev_corpus"];
pub const REQUIRED_VERDICT: &str = "checked";
pub const VERDICT_HEADER: &str = "===VERDICT=== status=checked theorem=";
pub const REQUIRED_WITNESS_FIELDS: [&str; 8] = [
    "task",
    "theorem",
    "source_class",
    "arch",
    "verdict",
    "verdict_line",
    "verdict_receipt",
    "verdict_receipt_sha256",
];

fn py_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| py_repr(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(obj @ PValue::Obj(_)) => py_repr(Some(obj)),
    }
}

fn py_repr(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Str(s)) => crate::tools::gov_util::py_repr(s),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| py_repr(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(PValue::Obj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!(
                    "{}: {}",
                    crate::tools::gov_util::py_repr(k),
                    py_repr(Some(v))
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn load_witnesses(root: &Path, path: Option<&Path>) -> Result<PValue, String> {
    let witness_path = path
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("research/axis-a/reserve-shape-witnesses.json"));
    if !witness_path.is_file() {
        return Err(format!(
            "witness document missing: {}",
            witness_path.display()
        ));
    }
    let document = read_json_pv(&witness_path).map_err(|error| {
        format!(
            "witness document unreadable: {}: {error}",
            witness_path.display()
        )
    })?;
    reuse_guard::refuse_pvalue(
        &format!("reserve_scope witnesses {}", witness_path.display()),
        &document,
    )?;
    if document.get_str("schema") != Some(SCHEMA) {
        return Err(format!(
            "witness document schema mismatch: {} != {}",
            py_repr(document.get("schema")),
            crate::tools::gov_util::py_repr(SCHEMA)
        ));
    }
    if document.get("classes").and_then(PValue::as_obj).is_none() {
        return Err("witness document has no classes mapping".to_string());
    }
    Ok(document)
}

fn resolve_receipt(receipt: &str, root: &Path) -> PathBuf {
    let path = Path::new(receipt);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

pub fn validate_witness(witness: &PValue, root: &Path) -> (bool, String) {
    if let Err(message) = reuse_guard::refuse_pvalue("reserve_scope witness", witness) {
        return (false, message);
    }
    if !matches!(witness, PValue::Obj(_)) {
        return (false, "witness is not an object".to_string());
    }
    let missing: Vec<&str> = REQUIRED_WITNESS_FIELDS
        .iter()
        .copied()
        .filter(|field| witness.get(field).is_none())
        .collect();
    if !missing.is_empty() {
        return (
            false,
            format!("witness missing required field(s): {}", missing.join(", ")),
        );
    }
    let source_class = witness.get("source_class");
    let source_ok = source_class
        .and_then(PValue::as_str)
        .map(|s| ALLOWED_SOURCE_CLASSES.contains(&s))
        .unwrap_or(false);
    if !source_ok {
        return (
            false,
            format!("source_class not allowed: {}", py_repr(source_class)),
        );
    }
    let verdict = witness.get("verdict");
    let verdict_ok = verdict
        .and_then(PValue::as_str)
        .map(|s| s.trim().to_lowercase() == REQUIRED_VERDICT)
        .unwrap_or(false);
    if !verdict_ok {
        return (
            false,
            format!("verdict is not kernel-checked: {}", py_repr(verdict)),
        );
    }
    let theorem = match witness.get("theorem").and_then(PValue::as_str) {
        Some(text) if !text.trim().is_empty() => text.trim().to_string(),
        _ => return (false, "witness theorem is empty".to_string()),
    };
    let verdict_line = match witness.get("verdict_line").and_then(PValue::as_str) {
        Some(text) if !text.trim().is_empty() => text.trim().to_string(),
        _ => return (false, "witness verdict_line is empty".to_string()),
    };
    if !verdict_line.starts_with(VERDICT_HEADER) {
        let lowered = verdict_line.to_lowercase();
        for bad in ["emitted", "residual", "missing", "not-run", "refused"] {
            if lowered.contains(bad) && !lowered.contains("status=checked") {
                return (
                    false,
                    format!("verdict line is {bad}-only, not kernel-checked"),
                );
            }
        }
        return (
            false,
            "verdict_line lacks ===VERDICT=== status=checked header".to_string(),
        );
    }
    let theorem_re = match Regex::new(r"\btheorem=(\S+)") {
        Ok(re) => re,
        Err(error) => return (false, error),
    };
    let theorem_match = theorem_re
        .find(&verdict_line)
        .and_then(|m| m.group(&verdict_line, 1))
        .unwrap_or("");
    if theorem_match != theorem {
        return (
            false,
            "verdict_line theorem does not match witness theorem".to_string(),
        );
    }
    if !verdict_line.contains("hyp=0") {
        return (false, "verdict_line lacks hyp=0".to_string());
    }
    if !verdict_line.contains("frees=0") {
        return (false, "verdict_line lacks frees=0".to_string());
    }
    if !verdict_line.contains("axiom_mask=") {
        return (false, "verdict_line lacks axiom_mask".to_string());
    }
    if !verdict_line.contains("object_sha256=") {
        return (false, "verdict_line lacks object_sha256".to_string());
    }
    let receipt_rel = match witness.get("verdict_receipt").and_then(PValue::as_str) {
        Some(text) if !text.trim().is_empty() => text.trim().to_string(),
        _ => return (false, "verdict_receipt is empty".to_string()),
    };
    let lowered_receipt = receipt_rel.replace('\\', "/");
    if lowered_receipt.contains("/proofs/") || lowered_receipt.ends_with(".ml") {
        return (
            false,
            "verdict_receipt points into a proof tree (refused)".to_string(),
        );
    }
    let receipt_path = resolve_receipt(&receipt_rel, root);
    if !receipt_path.is_file() {
        return (
            false,
            format!("verdict_receipt does not exist: {receipt_rel}"),
        );
    }
    let actual_sha = match sha256_file(&receipt_path) {
        Ok(value) => value,
        Err(error) => {
            return (
                false,
                format!("verdict_receipt unreadable: {receipt_rel}: {error}"),
            )
        }
    };
    let expected_ok = witness
        .get("verdict_receipt_sha256")
        .and_then(PValue::as_str)
        .map(|s| s.trim() == actual_sha)
        .unwrap_or(false);
    if !expected_ok {
        return (
            false,
            "verdict_receipt sha256 mismatch or missing".to_string(),
        );
    }
    let receipt_text = match fs::read(&receipt_path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) => {
            return (
                false,
                format!("verdict_receipt could not be read: {receipt_rel}: {error}"),
            )
        }
    };
    if !receipt_text.contains(&verdict_line) {
        return (
            false,
            "cited kernel verdict line not found verbatim in verdict_receipt".to_string(),
        );
    }
    if !receipt_text.contains(&format!("theorem={theorem}")) {
        return (
            false,
            "cited theorem target not found in verdict_receipt".to_string(),
        );
    }
    let line_match = crate::tools::gov_util::splitlines_py(&receipt_text)
        .iter()
        .any(|line| *line == verdict_line);
    if !line_match {
        return (
            false,
            "cited kernel verdict line is not a receipt line".to_string(),
        );
    }
    if let Some(admission_value) = witness.get("admission_receipt") {
        if !value_is_null(admission_value) {
            let admission_receipt = match admission_value.as_str() {
                Some(text) if !text.trim().is_empty() => text.trim().to_string(),
                _ => return (false, "admission_receipt is not a path".to_string()),
            };
            let admission_path = resolve_receipt(&admission_receipt, root);
            if !admission_path.is_file() {
                return (
                    false,
                    format!("admission_receipt does not exist: {admission_receipt}"),
                );
            }
            let expected = witness
                .get("admission_receipt_sha256")
                .and_then(PValue::as_str)
                .map(|s| s.trim().to_string());
            let actual = sha256_file(&admission_path).unwrap_or_default();
            if expected.as_deref() != Some(actual.as_str()) {
                return (
                    false,
                    "admission_receipt sha256 mismatch or missing".to_string(),
                );
            }
        }
    }
    (true, "valid kernel-checked witness".to_string())
}

fn value_is_null(value: &PValue) -> bool {
    matches!(value, PValue::Null)
}

pub fn evaluate_class(shape_class: &str, document: &PValue, root: &Path) -> PValue {
    let empty = |reason: String, witness_present: bool| {
        PValue::obj(vec![
            ("shape_class", PValue::str(shape_class)),
            ("witness_present", PValue::Bool(witness_present)),
            ("valid_witness_count", PValue::int(0)),
            ("valid_witnesses", PValue::Arr(Vec::new())),
            ("invalid_witnesses", PValue::Arr(Vec::new())),
            ("arches", PValue::Arr(Vec::new())),
            ("reason", PValue::str(reason)),
        ])
    };
    let Some(entry) = document.get("classes").and_then(|c| c.get(shape_class)) else {
        return empty(
            format!("shape class absent from witness document: {shape_class}"),
            false,
        );
    };
    if !matches!(entry, PValue::Obj(_)) {
        return empty(
            format!("shape class absent from witness document: {shape_class}"),
            false,
        );
    }
    let witnesses = match entry.get("witnesses").and_then(PValue::as_arr) {
        Some(items) => items,
        None => return empty("witnesses is not a list (fail closed)".to_string(), false),
    };
    let mut valid: Vec<PValue> = Vec::new();
    let mut invalid: Vec<PValue> = Vec::new();
    for (index, witness) in witnesses.iter().enumerate() {
        let (ok, reason) = validate_witness(witness, root);
        if ok {
            valid.push(witness.clone());
        } else {
            invalid.push(PValue::obj(vec![
                ("index", PValue::int(index as i64)),
                ("reason", PValue::str(reason)),
            ]));
        }
    }
    let mut arches_set: BTreeSet<String> = BTreeSet::new();
    for witness in &valid {
        if let Some(arch) = witness.get("arch") {
            let is_empty = match arch {
                PValue::Null => true,
                PValue::Str(s) => s.is_empty() || s == "any",
                _ => false,
            };
            if !is_empty {
                arches_set.insert(py_str(Some(arch)));
            }
        }
    }
    let arches: Vec<String> = arches_set.into_iter().collect();
    let reason = if !valid.is_empty() {
        format!(
            "{} valid kernel-checked witness(es) for {shape_class}",
            valid.len()
        )
    } else if !witnesses.is_empty() {
        let parts: Vec<String> = invalid
            .iter()
            .map(|item| {
                format!(
                    "[{}] {}",
                    item.get_i64("index").unwrap_or(0),
                    item.get_str("reason").unwrap_or("")
                )
            })
            .collect();
        format!("no valid kernel-checked witness: {}", parts.join("; "))
    } else {
        entry
            .get("reason")
            .and_then(PValue::as_str)
            .unwrap_or("no witness recorded for shape class")
            .to_string()
    };
    PValue::obj(vec![
        ("shape_class", PValue::str(shape_class)),
        ("witness_present", PValue::Bool(!valid.is_empty())),
        ("valid_witness_count", PValue::int(valid.len() as i64)),
        ("valid_witnesses", PValue::Arr(valid)),
        ("invalid_witnesses", PValue::Arr(invalid)),
        (
            "arches",
            PValue::Arr(arches.iter().map(|a| PValue::str(a.clone())).collect()),
        ),
        ("reason", PValue::str(reason)),
    ])
}

fn row_shape_class(row: &PValue) -> Option<String> {
    let first = row.get("query_shape_class");
    let chosen = match first {
        Some(v) if value_truthy(v) => v,
        _ => row.get("shape_class").filter(|v| value_truthy(v))?,
    };
    chosen.as_str().map(|s| s.to_string())
}

fn value_truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(n) => *n != 0,
        PValue::UInt(n) => *n != 0,
        PValue::Float(n) => *n != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}

pub fn evaluate_candidate(row: &PValue, document: &PValue, root: &Path) -> PValue {
    let task = row.get("task").cloned().unwrap_or(PValue::Null);
    if let Err(message) = reuse_guard::refuse_pvalue("reserve_scope candidate", row)
        .and_then(|_| reuse_guard::refuse_pvalue("reserve_scope witness document", document))
    {
        return PValue::obj(vec![
            ("task", task),
            (
                "shape_class",
                row_shape_class(row)
                    .map(PValue::str)
                    .unwrap_or(PValue::Null),
            ),
            ("witness_present", PValue::Bool(false)),
            ("in_scope", PValue::Bool(false)),
            ("reason", PValue::str(message)),
        ]);
    }
    let shape_class = match row_shape_class(row) {
        Some(s) if !s.is_empty() => s,
        other => {
            return PValue::obj(vec![
                ("task", task),
                (
                    "shape_class",
                    other.map(PValue::str).unwrap_or(PValue::Null),
                ),
                ("witness_present", PValue::Bool(false)),
                ("in_scope", PValue::Bool(false)),
                (
                    "reason",
                    PValue::str("candidate has no query_shape_class (fail closed)"),
                ),
            ])
        }
    };
    let class_info = evaluate_class(&shape_class, document, root);
    let arch = row.get("arch");
    let witness_present = class_info.get_bool("witness_present").unwrap_or(false);
    if !witness_present {
        return PValue::obj(vec![
            ("task", task),
            ("shape_class", PValue::str(shape_class)),
            ("witness_present", PValue::Bool(false)),
            ("in_scope", PValue::Bool(false)),
            (
                "reason",
                class_info.get("reason").cloned().unwrap_or(PValue::Null),
            ),
        ]);
    }
    let arches = class_info
        .get("arches")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let arch_matches = arches.is_empty()
        || arch
            .and_then(PValue::as_str)
            .map(|a| arches.iter().any(|v| v.as_str() == Some(a)))
            .unwrap_or(false);
    if !arch_matches {
        return PValue::obj(vec![
            ("task", task),
            ("shape_class", PValue::str(shape_class)),
            ("witness_present", PValue::Bool(true)),
            ("in_scope", PValue::Bool(false)),
            (
                "reason",
                PValue::str(format!(
                    "valid witnesses exist for arches {}, candidate arch is {}",
                    py_repr(class_info.get("arches")),
                    py_repr(arch)
                )),
            ),
        ]);
    }
    PValue::obj(vec![
        ("task", task),
        ("shape_class", PValue::str(shape_class)),
        ("witness_present", PValue::Bool(true)),
        ("in_scope", PValue::Bool(true)),
        (
            "reason",
            PValue::str(format!(
                "in scope via {} kernel-checked witness(es)",
                class_info.get_i64("valid_witness_count").unwrap_or(0)
            )),
        ),
    ])
}

fn sort_by_task(mut items: Vec<PValue>) -> Vec<PValue> {
    items.sort_by(|a, b| py_str(a.get("task")).cmp(&py_str(b.get("task"))));
    items
}

pub fn filter_in_scope(
    rows: &[PValue],
    document: &PValue,
    root: &Path,
) -> (Vec<String>, Vec<PValue>) {
    let evaluated = sort_by_task(
        rows.iter()
            .map(|row| evaluate_candidate(row, document, root))
            .collect(),
    );
    let mut in_scope: Vec<String> = evaluated
        .iter()
        .filter(|item| item.get_bool("in_scope") == Some(true))
        .map(|item| py_str(item.get("task")))
        .collect();
    in_scope.sort();
    (in_scope, evaluated)
}

pub fn select_reserve(
    rows: &[PValue],
    document: &PValue,
    cap: usize,
    root: &Path,
) -> Result<Vec<String>, String> {
    let (in_scope, evaluated) = filter_in_scope(rows, document, root);
    let scope: BTreeSet<String> = evaluated
        .iter()
        .filter(|item| item.get_bool("in_scope") == Some(true))
        .map(|item| py_str(item.get("task")))
        .collect();
    let selected: Vec<String> = in_scope.into_iter().take(cap).collect();
    for task in &selected {
        if !scope.contains(task) {
            return Err(format!(
                "internal refusal: selected task lacks witness: {task}"
            ));
        }
    }
    Ok(selected)
}

pub fn require_witnesses(
    task_ids: &[String],
    rows_by_task: &BTreeMap<String, PValue>,
    document: &PValue,
    root: &Path,
) -> Result<(), String> {
    for task in task_ids {
        let Some(row) = rows_by_task.get(task) else {
            return Err(format!(
                "refusing to select/spend {task}: no classification row"
            ));
        };
        let evaluation = evaluate_candidate(row, document, root);
        if evaluation.get_bool("in_scope") != Some(true) {
            return Err(format!(
                "refusing to select/spend {task}: {}",
                evaluation.get_str("reason").unwrap_or("")
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// v4 witness rule
// ---------------------------------------------------------------------------

pub fn load_public_modulus_definitions(
    root: &Path,
    path: Option<&Path>,
) -> Result<BTreeMap<String, BigNat>, String> {
    let modulus_path = path
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(PUBLIC_MODULUS_REL));
    if !modulus_path.is_file() {
        return Err(format!(
            "public modulus definitions missing: {}",
            modulus_path.display()
        ));
    }
    let document = read_json_pv(&modulus_path).map_err(|error| {
        format!(
            "public modulus definitions unreadable: {}: {error}",
            modulus_path.display()
        )
    })?;
    if document.get_str("schema") != Some(PUBLIC_MODULUS_SCHEMA) {
        return Err(format!(
            "public modulus definitions schema mismatch: {} != {}",
            py_repr(document.get("schema")),
            crate::tools::gov_util::py_repr(PUBLIC_MODULUS_SCHEMA)
        ));
    }
    let moduli = match document.get("moduli").and_then(PValue::as_obj) {
        Some(members) if !members.is_empty() => members,
        _ => return Err("public modulus definitions has no moduli mapping".to_string()),
    };
    let mut result: BTreeMap<String, BigNat> = BTreeMap::new();
    for (symbol, entry) in moduli {
        if symbol.is_empty() {
            return Err("public modulus symbol is empty".to_string());
        }
        if !matches!(entry, PValue::Obj(_)) {
            return Err(format!("public modulus entry is not an object: {symbol}"));
        }
        let decimal = match entry.get("decimal").and_then(PValue::as_str) {
            Some(text) if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) => {
                text.to_string()
            }
            _ => return Err(format!("public modulus decimal is invalid: {symbol}")),
        };
        let value = BigNat::from_decimal(&decimal)?;
        if value.cmp_val(&BigNat::one()) != std::cmp::Ordering::Greater || !value.is_odd() {
            return Err(format!(
                "public modulus is not an odd integer > 1: {symbol}"
            ));
        }
        result.insert(symbol.clone(), value);
    }
    Ok(result)
}

fn classify_residue(residue: &BigNat) -> Result<String, String> {
    if residue.is_zero() {
        return Err("residue must be positive".to_string());
    }
    if residue.cmp_val(&BigNat::one()) == std::cmp::Ordering::Equal {
        return Ok("single_small_limb".to_string());
    }
    if residue.is_power_of_two() {
        return Ok("power_of_two_shift".to_string());
    }
    if residue.bit_length() <= 64 {
        return Ok("single_small_limb".to_string());
    }
    Ok("multi_limb".to_string())
}

/// Validate the public-query v4 contract fields against the shared
/// `MontOutputContract` derivation in [`crate::tools::arith_derive`].  This is
/// the single source of truth for v4 emission ([`derive_target_contract_from_query`])
/// and eligibility ([`load_target_contracts_v4`], [`evaluate_candidate_v4`]):
/// the public-query fields and the shared Montgomery calculus cannot diverge.
///
/// `constant_multiply_mod` is a deliberate typed refusal in the shared
/// calculus (no named constant-multiply Montgomery operation); it remains a
/// valid v4 public-query contract and returns `Ok(None)`.
pub fn validate_v4_contract_fields(
    operation_class: &str,
    guard_shape: &str,
    limb_count: u64,
    reduction_requirement: &str,
) -> Result<Option<crate::tools::arith_derive::V4MontDerivation>, String> {
    match crate::tools::arith_derive::derive_v4_mont_contract(
        operation_class,
        guard_shape,
        limb_count,
        reduction_requirement,
    ) {
        Ok(derivation) => {
            crate::tools::arith_derive::validate_v4_mont_derivation(&derivation)
                .map_err(|error| format!("shared MontOutputContract refused: {error}"))?;
            Ok(Some(derivation))
        }
        Err(crate::tools::arith_derive::V4MontRefusal::NoMontgomeryOperation {
            operation_class,
        }) if operation_class == "constant_multiply_mod" => Ok(None),
        Err(error) => Err(format!("shared MontOutputContract refused: {error}")),
    }
}

pub fn derive_target_contract_from_query(
    query_shape_class: &str,
    query: &str,
    modulus_definitions: Option<&BTreeMap<String, BigNat>>,
    modulus_override: Option<&BTreeMap<String, BigNat>>,
) -> Result<PValue, String> {
    if query.trim().is_empty() {
        return Err("v4 derivation: query is empty".to_string());
    }
    if !V4_SUPPORTED_CLASSES.contains(&query_shape_class) {
        return Err(format!(
            "v4 derivation: unsupported query_shape_class {}",
            crate::tools::gov_util::py_repr(query_shape_class)
        ));
    }
    let limbs_re = Regex::new(r"bignum_from_memory\s*\(\s*z\s*,\s*(\d+)\s*\)")?;
    let limbs_match = limbs_re
        .find(query)
        .ok_or_else(|| "v4 derivation: cannot find result limb count in query".to_string())?;
    let limb_count: u64 = limbs_match
        .group(query, 1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "v4 derivation: cannot find result limb count in query".to_string())?;
    if limb_count == 0 {
        return Err("v4 derivation: result limb count is not positive".to_string());
    }
    let guard_re = Regex::new_with(
        r"\(\s*([A-Za-z_]\w*)\s*<\s*([^)]+?)\s*==>",
        RegexOptions {
            dotall: true,
            ..RegexOptions::default()
        },
    )?;
    let mut guard_expression: Option<String> = None;
    let mut guard_bound_bits: Option<u64> = None;
    let mut guard_shape = "unguarded".to_string();
    if let Some(m) = guard_re.find(query) {
        let raw = m.group(query, 2).unwrap_or("");
        guard_expression = Some(raw.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    let exponent: u64;
    let modulus_symbol: String;
    if query_shape_class == "forward_montgomery_conversion" {
        let re = Regex::new(r"\(\s*2\s+EXP\s+(\d+)\s*\*\s*[A-Za-z_]\w*\s*\)\s*MOD\s+(p_\w+)")?;
        let m = re.find(query).ok_or_else(|| {
            "v4 derivation: forward-Montgomery conclusion not recognised".to_string()
        })?;
        exponent = m.group(query, 1).and_then(|s| s.parse().ok()).unwrap_or(0);
        modulus_symbol = m.group(query, 2).unwrap_or("").to_string();
        if exponent != 64 * limb_count {
            return Err(
                "v4 derivation: forward exponent does not equal 64 * result limbs".to_string(),
            );
        }
    } else if query_shape_class == "constant_multiply_mod" {
        let re = Regex::new(r"\(\s*val\s+[A-Za-z_]\w*\s*\*\s*[A-Za-z_]\w*\s*\)\s*MOD\s+(p_\w+)")?;
        let m = re.find(query).ok_or_else(|| {
            "v4 derivation: constant-multiply conclusion not recognised".to_string()
        })?;
        exponent = 64 * limb_count;
        modulus_symbol = m.group(query, 1).unwrap_or("").to_string();
    } else {
        let re = Regex::new(
            r"inverse_mod\s+(p_\w+)\s*\(\s*2\s+EXP\s+(\d+)\s*\)\s*\*\s*[A-Za-z_]\w*\s*\)\s*MOD\s+(p_\w+)",
        )?;
        let m = re
            .find(query)
            .ok_or_else(|| "v4 derivation: de-Montgomery conclusion not recognised".to_string())?;
        let p1 = m.group(query, 1).unwrap_or("");
        let p3 = m.group(query, 3).unwrap_or("");
        if p1 != p3 {
            return Err("v4 derivation: de-Montgomery moduli disagree".to_string());
        }
        modulus_symbol = p1.to_string();
        exponent = m.group(query, 2).and_then(|s| s.parse().ok()).unwrap_or(0);
        if exponent != 64 * limb_count {
            return Err(
                "v4 derivation: de-Montgomery exponent does not equal 64 * result limbs"
                    .to_string(),
            );
        }
    }
    if let Some(expr) = &guard_expression {
        if expr == &modulus_symbol {
            guard_shape = "a_lt_p".to_string();
        } else {
            let power_re = Regex::new(r"2\s+EXP\s+(\d+)")?;
            if let Some(m) = power_re.full_match(expr) {
                guard_shape = "a_lt_2exp_k".to_string();
                guard_bound_bits = m.group(expr, 1).and_then(|s| s.parse().ok());
            } else {
                guard_shape = "other_a_lt".to_string();
            }
        }
    }
    let mut definitions: BTreeMap<String, BigNat> = BTreeMap::new();
    if let Some(defs) = modulus_definitions {
        for (k, v) in defs {
            definitions.insert(k.clone(), v.clone());
        }
    }
    if let Some(defs) = modulus_override {
        for (k, v) in defs {
            definitions.insert(k.clone(), v.clone());
        }
    }
    let modulus = definitions.get(&modulus_symbol).ok_or_else(|| {
        format!(
            "v4 derivation: no public modulus definition for {}",
            crate::tools::gov_util::py_repr(&modulus_symbol)
        )
    })?;
    if modulus.cmp_val(&BigNat::one()) != std::cmp::Ordering::Greater || !modulus.is_odd() {
        return Err("v4 derivation: modulus is not an odd integer > 1".to_string());
    }
    let residue = BigNat::pow_mod_pow2(&BigNat::from_u64(2), exponent, modulus)?;
    let residue_class = classify_residue(&residue)?;
    let word_boundary_mersenne =
        modulus.cmp_val(&BigNat::from_pow2_minus_one(64 * limb_count)) == std::cmp::Ordering::Equal;
    let reduction_requirement = if query_shape_class == "constant_multiply_mod" {
        if guard_shape == "a_lt_p" {
            "full_modular_reduction"
        } else if guard_shape == "a_lt_2exp_k" && guard_bound_bits.is_some() {
            let bits = guard_bound_bits.unwrap();
            let max_product = BigNat::from_u64(u64::MAX).mul(&BigNat::from_pow2_minus_one(bits));
            if max_product.cmp_val(modulus) == std::cmp::Ordering::Less {
                "product_below_modulus"
            } else {
                "full_modular_reduction"
            }
        } else {
            "full_modular_reduction"
        }
    } else if query_shape_class == "forward_montgomery_conversion" {
        "forward_multiply_mod_reduction"
    } else {
        "montgomery_reduction"
    };
    validate_v4_contract_fields(
        query_shape_class,
        &guard_shape,
        limb_count,
        &reduction_requirement,
    )
    .map_err(|error| format!("v4 derivation: {error}"))?;
    Ok(PValue::obj(vec![
        ("operation_class", PValue::str(query_shape_class)),
        (
            "preconditions",
            PValue::obj(vec![
                ("limb_count", PValue::int(limb_count as i64)),
                ("guard_shape", PValue::str(guard_shape)),
                (
                    "guard_bound_bits",
                    guard_bound_bits
                        .map(|b| PValue::int(b as i64))
                        .unwrap_or(PValue::Null),
                ),
                (
                    "guard_expression",
                    guard_expression.map(PValue::str).unwrap_or(PValue::Null),
                ),
                ("reduction_requirement", PValue::str(reduction_requirement)),
            ]),
        ),
        (
            "modulus_class",
            PValue::obj(vec![
                ("modulus_symbol", PValue::str(modulus_symbol)),
                ("modulus_bits", PValue::int(modulus.bit_length() as i64)),
                ("residue_2exp_exp_mod_p", PValue::str(residue.to_decimal())),
                (
                    "residue_bit_length",
                    PValue::int(residue.bit_length() as i64),
                ),
                ("residue_class", PValue::str(residue_class)),
                (
                    "word_boundary_mersenne",
                    PValue::Bool(word_boundary_mersenne),
                ),
            ]),
        ),
    ]))
}

pub fn build_v4_witness_metadata(
    query_shape_class: &str,
    query: &str,
    modulus_definitions: Option<&BTreeMap<String, BigNat>>,
    modulus_override: Option<&BTreeMap<String, BigNat>>,
    source: Option<&PValue>,
) -> Result<PValue, String> {
    let contract = derive_target_contract_from_query(
        query_shape_class,
        query,
        modulus_definitions,
        modulus_override,
    )?;
    Ok(PValue::obj(vec![
        ("schema", PValue::str(WITNESS_METADATA_SCHEMA_V4)),
        ("rule_version", PValue::str(WITNESS_RULE_VERSION_V4)),
        (
            "operation_class",
            contract
                .get("operation_class")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "preconditions",
            contract
                .get("preconditions")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "modulus_class",
            contract
                .get("modulus_class")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "source",
            source
                .filter(|v| value_truthy(v))
                .cloned()
                .unwrap_or_else(|| PValue::obj(Vec::new())),
        ),
    ]))
}

pub fn load_target_contracts_v4(root: &Path, path: Option<&Path>) -> Result<PValue, String> {
    let contracts_path = path
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(DEFAULT_TARGET_CONTRACTS_V4_REL));
    if !contracts_path.is_file() {
        return Err(format!(
            "v4 target contracts missing: {}",
            contracts_path.display()
        ));
    }
    let document = read_json_pv(&contracts_path).map_err(|error| {
        format!(
            "v4 target contracts unreadable: {}: {error}",
            contracts_path.display()
        )
    })?;
    if document.get_str("schema") != Some(TARGET_CONTRACTS_SCHEMA_V4) {
        return Err(format!(
            "v4 target contracts schema mismatch: {} != {}",
            py_repr(document.get("schema")),
            crate::tools::gov_util::py_repr(TARGET_CONTRACTS_SCHEMA_V4)
        ));
    }
    if document.get_str("rule_version") != Some(WITNESS_RULE_VERSION_V4) {
        return Err(format!(
            "v4 target contracts rule_version mismatch: {} != {}",
            py_repr(document.get("rule_version")),
            crate::tools::gov_util::py_repr(WITNESS_RULE_VERSION_V4)
        ));
    }
    let rows = match document.get("rows").and_then(PValue::as_arr) {
        Some(rows) if !rows.is_empty() => rows,
        _ => return Err("v4 target contracts has no rows list".to_string()),
    };
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for row in rows {
        if !matches!(row, PValue::Obj(_)) {
            return Err("v4 target contract row is not an object".to_string());
        }
        let task = match row.get("task").and_then(PValue::as_str) {
            Some(task) if !task.is_empty() => task.to_string(),
            _ => return Err("v4 target contract row lacks task".to_string()),
        };
        if !seen.insert(task.clone()) {
            return Err(format!("duplicate v4 target contract task: {task}"));
        }
        let supported = match row.get("v4_supported").and_then(PValue::as_bool) {
            Some(v) => v,
            None => {
                return Err(format!(
                    "v4 target contract lacks v4_supported bool: {task}"
                ))
            }
        };
        if supported {
            let op_class = row.get("operation_class").and_then(PValue::as_str);
            if !op_class
                .map(|s| V4_SUPPORTED_CLASSES.contains(&s))
                .unwrap_or(false)
            {
                return Err(format!(
                    "v4 target contract operation_class invalid: {task}"
                ));
            }
            let pre = row.get("preconditions");
            let modulus = row.get("modulus_class");
            if !matches!(pre, Some(PValue::Obj(_))) || !matches!(modulus, Some(PValue::Obj(_))) {
                return Err(format!(
                    "v4 target contract lacks preconditions/modulus_class: {task}"
                ));
            }
            let pre = pre.unwrap();
            for field in [
                "limb_count",
                "guard_shape",
                "guard_bound_bits",
                "reduction_requirement",
            ] {
                if pre.get(field).is_none() {
                    return Err(format!(
                        "v4 target contract preconditions missing {field}: {task}"
                    ));
                }
            }
            let modulus = modulus.unwrap();
            let residue_class = modulus.get("residue_class").and_then(PValue::as_str);
            if !residue_class
                .map(|s| V4_RESIDUE_CLASSES.contains(&s))
                .unwrap_or(false)
            {
                return Err(format!("v4 target contract residue_class invalid: {task}"));
            }
            if modulus
                .get("word_boundary_mersenne")
                .and_then(PValue::as_bool)
                .is_none()
            {
                return Err(format!(
                    "v4 target contract lacks word_boundary_mersenne: {task}"
                ));
            }
            let guard_shape = pre.get_str("guard_shape").unwrap_or("");
            let limb_count = pre.get_i64("limb_count").unwrap_or(0).max(0) as u64;
            let reduction_requirement = pre.get_str("reduction_requirement").unwrap_or("");
            validate_v4_contract_fields(
                op_class.unwrap_or(""),
                guard_shape,
                limb_count,
                reduction_requirement,
            )
            .map_err(|error| {
                format!(
                    "v4 target contract {task} diverges from shared MontOutputContract: {error}"
                )
            })?;
        }
    }
    Ok(document)
}

pub fn validate_witness_metadata_v4(witness: &PValue, target_contract: &PValue) -> (bool, String) {
    if !matches!(witness, PValue::Obj(_)) {
        return (false, "witness is not an object".to_string());
    }
    if !matches!(target_contract, PValue::Obj(_))
        || target_contract
            .get("v4_supported")
            .and_then(PValue::as_bool)
            != Some(true)
    {
        return (
            false,
            "v4 target contract is missing or not v4-supported (fail closed)".to_string(),
        );
    }
    let metadata = match witness.get("v4_metadata") {
        Some(v) if matches!(v, PValue::Obj(_)) => v,
        _ => {
            return (
                false,
                "v4 metadata missing: witness lacks v4_metadata".to_string(),
            )
        }
    };
    if metadata.get_str("schema") != Some(WITNESS_METADATA_SCHEMA_V4) {
        return (
            false,
            format!(
                "v4 metadata schema mismatch: {} != {}",
                py_repr(metadata.get("schema")),
                crate::tools::gov_util::py_repr(WITNESS_METADATA_SCHEMA_V4)
            ),
        );
    }
    if metadata.get_str("rule_version") != Some(WITNESS_RULE_VERSION_V4) {
        return (
            false,
            format!(
                "v4 metadata rule_version mismatch: {} != {}",
                py_repr(metadata.get("rule_version")),
                crate::tools::gov_util::py_repr(WITNESS_RULE_VERSION_V4)
            ),
        );
    }
    if metadata.get("operation_class") != target_contract.get("operation_class") {
        return (
            false,
            format!(
                "v4 metadata operation_class mismatch: target={} witness={}",
                py_repr(target_contract.get("operation_class")),
                py_repr(metadata.get("operation_class"))
            ),
        );
    }
    let meta_pre = match metadata.get("preconditions") {
        Some(v) if matches!(v, PValue::Obj(_)) => v,
        _ => {
            return (
                false,
                "v4 metadata preconditions missing or not an object".to_string(),
            )
        }
    };
    let target_pre = target_contract.get("preconditions");
    let mut mismatches: Vec<String> = Vec::new();
    for field in [
        "limb_count",
        "guard_shape",
        "guard_bound_bits",
        "reduction_requirement",
    ] {
        if meta_pre.get(field).is_none() {
            return (
                false,
                format!("v4 metadata preconditions missing field: {field}"),
            );
        }
        let target_value = target_pre.and_then(|p| p.get(field));
        if meta_pre.get(field) != target_value {
            mismatches.push(format!(
                "preconditions.{field} target={} witness={}",
                py_repr(target_value),
                py_repr(meta_pre.get(field))
            ));
        }
    }
    let meta_mod = match metadata.get("modulus_class") {
        Some(v) if matches!(v, PValue::Obj(_)) => v,
        _ => {
            return (
                false,
                "v4 metadata modulus_class missing or not an object".to_string(),
            )
        }
    };
    let residue_class = meta_mod.get("residue_class").and_then(PValue::as_str);
    if !residue_class
        .map(|s| V4_RESIDUE_CLASSES.contains(&s))
        .unwrap_or(false)
    {
        return (
            false,
            format!(
                "v4 metadata modulus_class.residue_class invalid: {}",
                py_repr(meta_mod.get("residue_class"))
            ),
        );
    }
    let target_mod = target_contract.get("modulus_class");
    for field in ["residue_class", "word_boundary_mersenne"] {
        if meta_mod.get(field).is_none() {
            return (
                false,
                format!("v4 metadata modulus_class missing field: {field}"),
            );
        }
        let target_value = target_mod.and_then(|m| m.get(field));
        if meta_mod.get(field) != target_value {
            mismatches.push(format!(
                "modulus_class.{field} target={} witness={}",
                py_repr(target_value),
                py_repr(meta_mod.get(field))
            ));
        }
    }
    if !mismatches.is_empty() {
        return (
            false,
            format!(
                "v4 witness/target contract mismatch: {}",
                mismatches.join("; ")
            ),
        );
    }
    (
        true,
        "valid v4 kernel-checked witness matching preconditions and modulus class".to_string(),
    )
}

pub fn validate_witness_v4(
    witness: &PValue,
    target_contract: &PValue,
    root: &Path,
) -> (bool, String) {
    let (ok, reason) = validate_witness(witness, root);
    if !ok {
        return (false, reason);
    }
    validate_witness_metadata_v4(witness, target_contract)
}

fn witness_arch_matches(witness: &PValue, arch: &str) -> bool {
    match witness.get("arch") {
        None | Some(PValue::Null) => true,
        Some(PValue::Str(s)) => s.is_empty() || s == "any" || s == arch,
        Some(_) => false,
    }
}

pub fn evaluate_candidate_v4(
    row: &PValue,
    document: &PValue,
    contracts_document: &PValue,
    root: &Path,
) -> PValue {
    let task = row.get("task").cloned().unwrap_or(PValue::Null);
    if let Err(message) = reuse_guard::refuse_pvalue("reserve_scope candidate v4", row)
        .and_then(|_| reuse_guard::refuse_pvalue("reserve_scope witness document", document))
        .and_then(|_| {
            reuse_guard::refuse_pvalue("reserve_scope target contracts", contracts_document)
        })
    {
        return PValue::obj(vec![
            ("task", task),
            (
                "shape_class",
                row_shape_class(row)
                    .map(PValue::str)
                    .unwrap_or(PValue::Null),
            ),
            ("witness_present", PValue::Bool(false)),
            ("in_scope", PValue::Bool(false)),
            ("valid_witness_count", PValue::int(0)),
            ("valid_witnesses", PValue::Arr(Vec::new())),
            ("invalid_witnesses", PValue::Arr(Vec::new())),
            ("reason", PValue::str(message)),
        ]);
    }
    let shape_class_value = row_shape_class(row)
        .map(PValue::str)
        .unwrap_or(PValue::Null);
    let shape_class_opt = row_shape_class(row);
    let mut contract_rows: BTreeMap<String, PValue> = BTreeMap::new();
    if let Some(rows) = contracts_document.get("rows").and_then(PValue::as_arr) {
        for item in rows {
            if matches!(item, PValue::Obj(_)) {
                if let Some(task_key) = item.get("task").and_then(PValue::as_str) {
                    contract_rows.insert(task_key.to_string(), item.clone());
                }
            }
        }
    }
    let make_base = |contract: Option<&PValue>, reason: String| -> PValue {
        let _ = contract;
        PValue::obj(vec![
            ("task", task.clone()),
            ("shape_class", shape_class_value.clone()),
            ("witness_present", PValue::Bool(false)),
            ("in_scope", PValue::Bool(false)),
            ("valid_witness_count", PValue::int(0)),
            ("valid_witnesses", PValue::Arr(Vec::new())),
            ("invalid_witnesses", PValue::Arr(Vec::new())),
            ("reason", PValue::str(reason)),
        ])
    };
    let task_key = py_str(Some(&task));
    let Some(contract) = contract_rows.get(&task_key) else {
        return make_base(
            None,
            format!(
                "no v4 target contract for task: {} (fail closed)",
                py_repr(Some(&task))
            ),
        );
    };
    if contract.get("v4_supported").and_then(PValue::as_bool) != Some(true) {
        let derivation = match contract.get("derivation_reason") {
            Some(v) => py_str(Some(v)),
            None => "no v4 rule for this shape class".to_string(),
        };
        return make_base(
            Some(contract),
            format!("v4 target contract unsupported: {derivation}"),
        );
    }
    let shape_class = shape_class_opt.clone().unwrap_or_default();
    if contract.get("query_shape_class").and_then(PValue::as_str) != Some(shape_class.as_str()) {
        return make_base(
            Some(contract),
            format!(
                "v4 target contract shape mismatch: row={} contract={}",
                py_repr(Some(&shape_class_value)),
                py_repr(contract.get("query_shape_class"))
            ),
        );
    }
    {
        let op_class = contract.get_str("operation_class").unwrap_or("");
        let pre = contract.get("preconditions");
        let guard_shape = pre.and_then(|p| p.get_str("guard_shape")).unwrap_or("");
        let limb_count = pre
            .and_then(|p| p.get_i64("limb_count"))
            .unwrap_or(0)
            .max(0) as u64;
        let reduction_requirement = pre
            .and_then(|p| p.get_str("reduction_requirement"))
            .unwrap_or("");
        if let Err(error) =
            validate_v4_contract_fields(op_class, guard_shape, limb_count, reduction_requirement)
        {
            return make_base(
                Some(contract),
                format!("v4 target contract diverges from shared MontOutputContract: {error}"),
            );
        }
    }
    let arch = row.get("arch");
    if arch.and_then(PValue::as_str) != contract.get("arch").and_then(PValue::as_str) {
        return make_base(
            Some(contract),
            format!(
                "v4 target contract arch mismatch: row={} contract={}",
                py_repr(arch),
                py_repr(contract.get("arch"))
            ),
        );
    }
    let Some(entry) = document.get("classes").and_then(|c| c.get(&shape_class)) else {
        return make_base(
            Some(contract),
            format!("shape class absent from witness document: {shape_class}"),
        );
    };
    if !matches!(entry, PValue::Obj(_)) {
        return make_base(
            Some(contract),
            format!("shape class absent from witness document: {shape_class}"),
        );
    }
    let witnesses = match entry.get("witnesses").and_then(PValue::as_arr) {
        Some(items) => items,
        None => {
            return make_base(
                Some(contract),
                "witnesses is not a list (fail closed)".to_string(),
            )
        }
    };
    if witnesses.is_empty() {
        let reason = entry
            .get("reason")
            .and_then(PValue::as_str)
            .unwrap_or("no witness recorded for shape class")
            .to_string();
        return make_base(Some(contract), reason);
    }
    let mut valid: Vec<PValue> = Vec::new();
    let mut invalid: Vec<PValue> = Vec::new();
    for (index, witness) in witnesses.iter().enumerate() {
        let (mut ok, mut reason) = validate_witness_v4(witness, contract, root);
        if ok && arch.and_then(PValue::as_str).is_none() {
            ok = false;
            reason = "candidate arch missing (fail closed)".to_string();
        }
        if ok {
            let arch_str = arch.and_then(PValue::as_str).unwrap_or("");
            if !witness_arch_matches(witness, arch_str) {
                ok = false;
                reason = format!(
                    "witness arch mismatch: witness={} target={}",
                    py_repr(witness.get("arch")),
                    py_repr(arch)
                );
            }
        }
        if ok {
            valid.push(witness.clone());
        } else {
            invalid.push(PValue::obj(vec![
                ("index", PValue::int(index as i64)),
                (
                    "task",
                    if matches!(witness, PValue::Obj(_)) {
                        witness.get("task").cloned().unwrap_or(PValue::Null)
                    } else {
                        PValue::Null
                    },
                ),
                ("reason", PValue::str(reason)),
            ]));
        }
    }
    let reason = if !valid.is_empty() {
        format!(
            "{} valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for {shape_class}",
            valid.len()
        )
    } else {
        let parts: Vec<String> = invalid
            .iter()
            .map(|item| {
                format!(
                    "[{}] {}",
                    item.get_i64("index").unwrap_or(0),
                    item.get_str("reason").unwrap_or("")
                )
            })
            .collect();
        format!("no valid v4 witness: {}", parts.join("; "))
    };
    PValue::obj(vec![
        ("task", task),
        ("shape_class", shape_class_value),
        ("witness_present", PValue::Bool(!valid.is_empty())),
        ("in_scope", PValue::Bool(!valid.is_empty())),
        ("valid_witness_count", PValue::int(valid.len() as i64)),
        ("valid_witnesses", PValue::Arr(valid)),
        ("invalid_witnesses", PValue::Arr(invalid)),
        ("reason", PValue::str(reason)),
    ])
}

pub fn filter_in_scope_v4(
    rows: &[PValue],
    document: &PValue,
    contracts_document: &PValue,
    root: &Path,
) -> (Vec<String>, Vec<PValue>) {
    let evaluated = sort_by_task(
        rows.iter()
            .map(|row| evaluate_candidate_v4(row, document, contracts_document, root))
            .collect(),
    );
    let mut in_scope: Vec<String> = evaluated
        .iter()
        .filter(|item| item.get_bool("in_scope") == Some(true))
        .map(|item| py_str(item.get("task")))
        .collect();
    in_scope.sort();
    (in_scope, evaluated)
}

pub fn evaluate_class_v4(
    shape_class: &str,
    document: &PValue,
    contracts_document: &PValue,
    root: &Path,
) -> PValue {
    let mut targets: Vec<PValue> = Vec::new();
    if let Some(rows) = contracts_document.get("rows").and_then(PValue::as_arr) {
        for contract in rows {
            if contract.get("query_shape_class").and_then(PValue::as_str) != Some(shape_class) {
                continue;
            }
            let row = PValue::obj(vec![
                (
                    "task",
                    contract.get("task").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "arch",
                    contract.get("arch").cloned().unwrap_or(PValue::Null),
                ),
                ("query_shape_class", PValue::str(shape_class)),
            ]);
            targets.push(evaluate_candidate_v4(
                &row,
                document,
                contracts_document,
                root,
            ));
        }
    }
    targets = sort_by_task(targets);
    let eligible: Vec<String> = {
        let mut ids: Vec<String> = targets
            .iter()
            .filter(|item| item.get_bool("in_scope") == Some(true))
            .map(|item| py_str(item.get("task")))
            .collect();
        ids.sort();
        ids
    };
    let valid_count = eligible.len();
    let reason = if !targets.is_empty() {
        format!(
            "{} of {} target(s) have a v4-matching witness",
            valid_count,
            targets.len()
        )
    } else {
        format!("no v4 target contracts for shape class: {shape_class}")
    };
    PValue::obj(vec![
        ("schema_version", PValue::str(WITNESS_RULE_VERSION_V4)),
        ("shape_class", PValue::str(shape_class)),
        ("targets", PValue::Arr(targets)),
        (
            "eligible_targets",
            PValue::Arr(eligible.iter().map(|s| PValue::str(s.clone())).collect()),
        ),
        ("eligible_target_count", PValue::int(valid_count as i64)),
        ("witness_present", PValue::Bool(valid_count > 0)),
        ("reason", PValue::str(reason)),
    ])
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut witnesses: Option<PathBuf> = None;
    let mut shape_class: Option<String> = None;
    let mut rows_path: Option<PathBuf> = None;
    let mut schema_version = "v1".to_string();
    let mut contracts: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--witnesses" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("reserve_scope: error: --witnesses requires a value");
                    return 2;
                }
                witnesses = Some(PathBuf::from(&argv[i]));
            }
            "--class" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("reserve_scope: error: --class requires a value");
                    return 2;
                }
                shape_class = Some(argv[i].clone());
            }
            "--rows" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("reserve_scope: error: --rows requires a value");
                    return 2;
                }
                rows_path = Some(PathBuf::from(&argv[i]));
            }
            "--schema-version" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("reserve_scope: error: --schema-version requires a value");
                    return 2;
                }
                schema_version = argv[i].clone();
                if schema_version != "v1" && schema_version != "v4" {
                    eprintln!("reserve_scope: error: argument --schema-version: invalid choice: '{schema_version}' (choose from 'v1', 'v4')");
                    return 2;
                }
            }
            "--contracts" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("reserve_scope: error: --contracts requires a value");
                    return 2;
                }
                contracts = Some(PathBuf::from(&argv[i]));
            }
            "-h" | "--help" => {
                println!("usage: reserve_scope [-h] [--witnesses PATH] [--class CLASS] [--rows PATH] [--schema-version {{v1,v4}}] [--contracts PATH]");
                return 0;
            }
            other => {
                eprintln!("reserve_scope: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let document = match load_witnesses(&root, witnesses.as_deref()) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("reserve_scope: {error}");
            return 1;
        }
    };
    if schema_version == "v4" {
        let contracts_doc = match load_target_contracts_v4(&root, contracts.as_deref()) {
            Ok(doc) => doc,
            Err(error) => {
                eprintln!("reserve_scope: {error}");
                return 1;
            }
        };
        if let Some(shape_class) = shape_class {
            let info = evaluate_class_v4(&shape_class, &document, &contracts_doc, &root);
            println!("{}", info.dumps_pretty(2, true, true));
            return if info.get_bool("witness_present") == Some(true) {
                0
            } else {
                1
            };
        }
        if let Some(rows_path) = rows_path {
            let rows_doc = match read_json_pv(&rows_path) {
                Ok(doc) => doc,
                Err(error) => {
                    eprintln!("reserve_scope: {error}");
                    return 1;
                }
            };
            let rows = match rows_doc {
                PValue::Arr(items) => items,
                _ => {
                    eprintln!("reserve_scope: rows must be a JSON list");
                    return 1;
                }
            };
            let (in_scope, evaluated) = filter_in_scope_v4(&rows, &document, &contracts_doc, &root);
            let out = PValue::obj(vec![
                ("schema_version", PValue::str("v4")),
                (
                    "in_scope_ids_sorted",
                    PValue::Arr(in_scope.iter().map(|s| PValue::str(s.clone())).collect()),
                ),
                (
                    "counts",
                    PValue::obj(vec![
                        ("total", PValue::int(evaluated.len() as i64)),
                        ("in_scope", PValue::int(in_scope.len() as i64)),
                    ]),
                ),
                ("rows", PValue::Arr(evaluated)),
            ]);
            println!("{}", out.dumps_pretty(2, true, true));
            return 0;
        }
        let mut evaluated: Vec<PValue> = Vec::new();
        if let Some(rows) = contracts_doc.get("rows").and_then(PValue::as_arr) {
            for contract in rows {
                let row = PValue::obj(vec![
                    (
                        "task",
                        contract.get("task").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "arch",
                        contract.get("arch").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "query_shape_class",
                        contract
                            .get("query_shape_class")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                ]);
                evaluated.push(evaluate_candidate_v4(
                    &row,
                    &document,
                    &contracts_doc,
                    &root,
                ));
            }
        }
        evaluated = sort_by_task(evaluated);
        let mut eligible_ids: Vec<String> = evaluated
            .iter()
            .filter(|item| item.get_bool("in_scope") == Some(true))
            .map(|item| py_str(item.get("task")))
            .collect();
        eligible_ids.sort();
        let summary = PValue::obj(vec![
            ("schema_version", PValue::str("v4")),
            (
                "eligible_ids_sorted",
                PValue::Arr(
                    eligible_ids
                        .iter()
                        .map(|s| PValue::str(s.clone()))
                        .collect(),
                ),
            ),
            (
                "counts",
                PValue::obj(vec![
                    ("total", PValue::int(evaluated.len() as i64)),
                    ("eligible", PValue::int(eligible_ids.len() as i64)),
                ]),
            ),
            ("rows", PValue::Arr(evaluated)),
        ]);
        println!("{}", summary.dumps_pretty(2, true, true));
        return 0;
    }
    if let Some(shape_class) = shape_class {
        let info = evaluate_class(&shape_class, &document, &root);
        println!("{}", info.dumps_pretty(2, true, true));
        return if info.get_bool("witness_present") == Some(true) {
            0
        } else {
            1
        };
    }
    if let Some(rows_path) = rows_path {
        let rows_doc = match read_json_pv(&rows_path) {
            Ok(doc) => doc,
            Err(error) => {
                eprintln!("reserve_scope: {error}");
                return 1;
            }
        };
        let rows = match rows_doc {
            PValue::Arr(items) => items,
            _ => {
                eprintln!("reserve_scope: rows must be a JSON list");
                return 1;
            }
        };
        let (in_scope, evaluated) = filter_in_scope(&rows, &document, &root);
        let out = PValue::obj(vec![
            (
                "in_scope_ids_sorted",
                PValue::Arr(in_scope.iter().map(|s| PValue::str(s.clone())).collect()),
            ),
            (
                "counts",
                PValue::obj(vec![
                    ("total", PValue::int(evaluated.len() as i64)),
                    ("in_scope", PValue::int(in_scope.len() as i64)),
                ]),
            ),
            ("rows", PValue::Arr(evaluated)),
        ]);
        println!("{}", out.dumps_pretty(2, true, true));
        return 0;
    }
    let mut summary_members: Vec<(String, PValue)> = Vec::new();
    if let Some(classes) = document.get("classes").and_then(PValue::as_obj) {
        let mut names: Vec<String> = classes.iter().map(|(k, _)| k.clone()).collect();
        names.sort();
        for name in names {
            let info = evaluate_class(&name, &document, &root);
            summary_members.push((
                name,
                PValue::obj(vec![
                    (
                        "witness_present",
                        info.get("witness_present").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "valid_witness_count",
                        info.get("valid_witness_count")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "arches",
                        info.get("arches").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "reason",
                        info.get("reason").cloned().unwrap_or(PValue::Null),
                    ),
                ]),
            ));
        }
    }
    let summary = PValue::Obj(summary_members);
    println!("{}", summary.dumps_pretty(2, true, true));
    0
}
