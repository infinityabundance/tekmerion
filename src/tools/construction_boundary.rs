//! Declared construction-boundary checker (T11.127.3).
//!
//! **Not on the verdict path.** The boundary separates written-once knowledge
//! (kernel, instruction semantics, primitive inference rules and general
//! algorithms with no domain content) from disallowed human-supplied knowledge
//! (family-specific strategies/templates and particular-operation lemmas shaped
//! by a known proof).
//!
//! The frozen primitive set is compiled into this module. A declaration
//! document must declare exactly that set with the matching written-once
//! category and `domain_content: false`. Any capability beyond the frozen set
//! must be at the `discovered` construction level and carry a discovery log
//! whose construction steps reference only frozen primitives or earlier
//! discovered capabilities. Unknown/undeclared/domain-specific primitives,
//! removed frozen primitives, missing discovery steps, cycles and recorded
//! boundary violations without a removal plan are refused fail-closed.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::tools::json::{self, Json};

pub const SCHEMA: &str = "tekmerion.construction-boundary/1";
pub const TASK: &str = "T11.127.3";
pub const BRIDGE_PATH: &str = "tools/bridge_fwd_mont.ml";
pub const BRIDGE_CHAIN_TOKENS: [&str; 2] = ["FWD_WC_TEL_2", "FWD_WC_TEL_3"];

/// A primitive that is written once and carries no domain content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrozenPrimitive {
    pub id: &'static str,
    pub category: &'static str,
    pub description: &'static str,
}

pub const ALLOWED_WRITTEN_ONCE_CATEGORIES: &[&str] = &[
    "kernel",
    "instruction_semantics",
    "primitive_inference_rule",
    "general_algorithm",
];

pub const DISALLOWED_HUMAN_SUPPLIED_CATEGORIES: &[&str] = &[
    "family_specific_strategy",
    "operation_specific_lemma",
    "proof_shaped_template",
    "hand_written_telescoping_advice",
    "chain_specific_code",
];

pub const FROZEN_PRIMITIVES: &[FrozenPrimitive] = &[
    FrozenPrimitive {
        id: "kernel",
        category: "kernel",
        description: "the trusted proof kernel and its primitive rules of inference",
    },
    FrozenPrimitive {
        id: "instruction_semantics",
        category: "instruction_semantics",
        description:
            "written-once operational semantics of the instruction set, including exact simulation",
    },
    FrozenPrimitive {
        id: "primitive_inference_rules",
        category: "primitive_inference_rule",
        description: "primitive logical and arithmetic inference rules with no family content",
    },
    FrozenPrimitive {
        id: "exact_arithmetic",
        category: "general_algorithm",
        description: "arbitrary-precision exact integer and rational arithmetic",
    },
    FrozenPrimitive {
        id: "exact_linear_algebra",
        category: "general_algorithm",
        description:
            "exact rational elimination, rank, nullspace and linear-combination certificates",
    },
    FrozenPrimitive {
        id: "linear_programming",
        category: "general_algorithm",
        description: "general linear-programming feasibility and bounds with no domain content",
    },
    FrozenPrimitive {
        id: "integer_rounding",
        category: "general_algorithm",
        description: "general floor/ceiling/quotient/remainder integer rounding",
    },
    FrozenPrimitive {
        id: "unification",
        category: "general_algorithm",
        description: "general first-order unification",
    },
    FrozenPrimitive {
        id: "anti_unification",
        category: "general_algorithm",
        description: "general anti-unification / least general generalisation",
    },
    FrozenPrimitive {
        id: "induction_schema",
        category: "general_algorithm",
        description: "generic base-case/step-case induction schema",
    },
    FrozenPrimitive {
        id: "search",
        category: "general_algorithm",
        description:
            "general search with explicit primitive steps, budgets and obstruction handling",
    },
];

/// Tokens that identify a human-supplied domain-specific primitive, not a
/// general algorithm. Checked case-insensitively against primitive ids and
/// rationales.
pub const DISALLOWED_PRIMITIVE_TOKENS: &[&str] = &[
    "montgomery",
    "mont_",
    "p384",
    "p256",
    "p25519",
    "curve25519",
    "fwd_wc_tel",
    "family_strategy",
    "chain_specific",
    "telescoping_advice",
    "operation_lemma",
    "template",
];

/// Explicit ids known to be on the wrong side of the line; they can never be
/// declared as primitives.
pub const DISALLOWED_PRIMITIVE_IDS: &[&str] = &[
    "fwd_wc_tel_2",
    "fwd_wc_tel_3",
    "forward_montgomery_bridge",
    "chain_compression_template",
    "limb_select_lemma_handwritten",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundaryError {
    MissingField {
        pointer: String,
        field: &'static str,
    },
    WrongType {
        pointer: String,
        expected: &'static str,
    },
    WrongValue {
        pointer: String,
        detail: String,
    },
    UnknownPrimitive {
        id: String,
    },
    UndeclaredFrozenPrimitive {
        id: String,
    },
    DuplicatePrimitive {
        id: String,
    },
    DomainSpecificPrimitive {
        id: String,
        token: String,
    },
    DisallowedCategory {
        category: String,
    },
    MissingDiscoveryLog {
        id: String,
    },
    DiscoveryLogInvalid {
        id: String,
        detail: String,
    },
    UnknownDiscoveryStepPrimitive {
        capability: String,
        referenced: String,
    },
    DiscoveryCycle {
        capability: String,
        referenced: String,
    },
    MissingConstructionLevel {
        level: String,
    },
    RecordedViolationInvalid {
        id: String,
        detail: String,
    },
    MissingRequiredViolation {
        path: String,
    },
    StaleResolvedViolation {
        id: String,
        token: String,
        path: String,
    },
    StalePendingViolation {
        id: String,
        path: String,
    },
    Schema {
        detail: String,
    },
}

impl fmt::Display for BoundaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BoundaryError::MissingField { pointer, field } => {
                write!(f, "{pointer}: missing required field {field:?}")
            }
            BoundaryError::WrongType { pointer, expected } => {
                write!(f, "{pointer}: expected {expected}")
            }
            BoundaryError::WrongValue { pointer, detail } => {
                write!(f, "{pointer}: {detail}")
            }
            BoundaryError::UnknownPrimitive { id } => {
                write!(
                    f,
                    "undeclared/unknown primitive {id:?} is not in the frozen primitive set"
                )
            }
            BoundaryError::UndeclaredFrozenPrimitive { id } => {
                write!(f, "frozen primitive {id:?} is missing from the declaration")
            }
            BoundaryError::DuplicatePrimitive { id } => {
                write!(f, "duplicate primitive declaration {id:?}")
            }
            BoundaryError::DomainSpecificPrimitive { id, token } => {
                write!(
                    f,
                    "domain-specific primitive {id:?} refused (matched {token:?})"
                )
            }
            BoundaryError::DisallowedCategory { category } => {
                write!(f, "disallowed knowledge category {category:?}")
            }
            BoundaryError::MissingDiscoveryLog { id } => {
                write!(
                    f,
                    "capability {id:?} is beyond the primitive set and requires a discovery log"
                )
            }
            BoundaryError::DiscoveryLogInvalid { id, detail } => {
                write!(f, "discovery log for {id:?} is invalid: {detail}")
            }
            BoundaryError::UnknownDiscoveryStepPrimitive {
                capability,
                referenced,
            } => {
                write!(
                    f,
                    "capability {capability:?} construction step references unknown primitive/capability {referenced:?}"
                )
            }
            BoundaryError::DiscoveryCycle {
                capability,
                referenced,
            } => {
                write!(
                    f,
                    "capability {capability:?} has a cyclic or out-of-order discovery reference to {referenced:?}"
                )
            }
            BoundaryError::MissingConstructionLevel { level } => {
                write!(f, "construction level {level:?} is not defined")
            }
            BoundaryError::RecordedViolationInvalid { id, detail } => {
                write!(f, "recorded boundary violation {id:?} invalid: {detail}")
            }
            BoundaryError::MissingRequiredViolation { path } => {
                write!(
                    f,
                    "required recorded boundary violation for {path:?} is missing"
                )
            }
            BoundaryError::StaleResolvedViolation { id, token, path } => {
                write!(
                    f,
                    "resolved boundary violation {id:?} is stale: token {token:?} is still present in {path}"
                )
            }
            BoundaryError::StalePendingViolation { id, path } => {
                write!(
                    f,
                    "pending boundary violation {id:?} is stale: its tracked tokens are already absent from {path}"
                )
            }
            BoundaryError::Schema { detail } => write!(f, "schema validation failed: {detail}"),
        }
    }
}

impl std::error::Error for BoundaryError {}

fn err<T>(error: BoundaryError) -> Result<T, BoundaryError> {
    Err(error)
}

fn frozen_map() -> BTreeMap<&'static str, &'static FrozenPrimitive> {
    FROZEN_PRIMITIVES
        .iter()
        .map(|primitive| (primitive.id, primitive))
        .collect()
}

fn require_object<'a>(
    value: &'a Json,
    pointer: &str,
) -> Result<&'a BTreeMap<String, Json>, BoundaryError> {
    value.as_obj().ok_or_else(|| BoundaryError::WrongType {
        pointer: pointer.to_string(),
        expected: "object",
    })
}

fn require_array<'a>(value: &'a Json, pointer: &str) -> Result<&'a [Json], BoundaryError> {
    value.as_array().ok_or_else(|| BoundaryError::WrongType {
        pointer: pointer.to_string(),
        expected: "array",
    })
}

fn require_string<'a>(
    object: &'a BTreeMap<String, Json>,
    pointer: &str,
    field: &'static str,
) -> Result<&'a str, BoundaryError> {
    let value = object
        .get(field)
        .ok_or_else(|| BoundaryError::MissingField {
            pointer: pointer.to_string(),
            field,
        })?;
    value.as_str().ok_or_else(|| BoundaryError::WrongType {
        pointer: format!("{pointer}.{field}"),
        expected: "string",
    })
}

fn require_nonempty_string<'a>(
    object: &'a BTreeMap<String, Json>,
    pointer: &str,
    field: &'static str,
) -> Result<&'a str, BoundaryError> {
    let text = require_string(object, pointer, field)?;
    if text.trim().is_empty() {
        return err(BoundaryError::WrongValue {
            pointer: format!("{pointer}.{field}"),
            detail: "must be non-empty".to_string(),
        });
    }
    Ok(text)
}

fn require_bool(
    object: &BTreeMap<String, Json>,
    pointer: &str,
    field: &'static str,
) -> Result<bool, BoundaryError> {
    let value = object
        .get(field)
        .ok_or_else(|| BoundaryError::MissingField {
            pointer: pointer.to_string(),
            field,
        })?;
    value.as_bool().ok_or_else(|| BoundaryError::WrongType {
        pointer: format!("{pointer}.{field}"),
        expected: "boolean",
    })
}

fn contains_disallowed_token(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    DISALLOWED_PRIMITIVE_TOKENS
        .iter()
        .find(|token| lower.contains(**token))
        .copied()
}

/// Validate a construction-boundary declaration document. This checks the
/// semantic invariants in addition to (when called from tests) JSON-Schema
/// structure.
pub fn validate_declaration(doc: &Json) -> Result<BoundarySummary, BoundaryError> {
    let root = require_object(doc, "$")?;
    let schema = require_string(root, "$", "schema")?;
    if schema != SCHEMA {
        return err(BoundaryError::WrongValue {
            pointer: "$.schema".to_string(),
            detail: format!("expected {SCHEMA:?}, got {schema:?}"),
        });
    }
    let task = require_string(root, "$", "task")?;
    if task != TASK {
        return err(BoundaryError::WrongValue {
            pointer: "$.task".to_string(),
            detail: format!("expected {TASK:?}, got {task:?}"),
        });
    }
    let allowed_categories = require_array(
        root.get("allowed_written_once_categories")
            .ok_or_else(|| BoundaryError::MissingField {
                pointer: "$".to_string(),
                field: "allowed_written_once_categories",
            })?,
        "$.allowed_written_once_categories",
    )?;
    let allowed_set: BTreeSet<&str> = allowed_categories.iter().filter_map(Json::as_str).collect();
    for required in ALLOWED_WRITTEN_ONCE_CATEGORIES {
        if !allowed_set.contains(required) {
            return err(BoundaryError::WrongValue {
                pointer: "$.allowed_written_once_categories".to_string(),
                detail: format!("missing required category {required:?}"),
            });
        }
    }
    let disallowed_categories = require_array(
        root.get("disallowed_human_supplied_categories")
            .ok_or_else(|| BoundaryError::MissingField {
                pointer: "$".to_string(),
                field: "disallowed_human_supplied_categories",
            })?,
        "$.disallowed_human_supplied_categories",
    )?;
    let disallowed_set: BTreeSet<&str> = disallowed_categories
        .iter()
        .filter_map(Json::as_str)
        .collect();
    for required in DISALLOWED_HUMAN_SUPPLIED_CATEGORIES {
        if !disallowed_set.contains(required) {
            return err(BoundaryError::WrongValue {
                pointer: "$.disallowed_human_supplied_categories".to_string(),
                detail: format!("missing required disallowed category {required:?}"),
            });
        }
    }

    let frozen = frozen_map();
    let primitives = require_array(
        root.get("primitives")
            .ok_or_else(|| BoundaryError::MissingField {
                pointer: "$".to_string(),
                field: "primitives",
            })?,
        "$.primitives",
    )?;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut declared_ids: BTreeSet<String> = BTreeSet::new();
    for (index, item) in primitives.iter().enumerate() {
        let pointer = format!("$.primitives[{index}]");
        let object = require_object(item, &pointer)?;
        let id = require_nonempty_string(object, &pointer, "id")?;
        if !seen.insert(id.to_string()) {
            return err(BoundaryError::DuplicatePrimitive { id: id.to_string() });
        }
        if DISALLOWED_PRIMITIVE_IDS.contains(&id) {
            return err(BoundaryError::DomainSpecificPrimitive {
                id: id.to_string(),
                token: "explicit-disallowed-id".to_string(),
            });
        }
        if let Some(token) = contains_disallowed_token(id) {
            return err(BoundaryError::DomainSpecificPrimitive {
                id: id.to_string(),
                token: token.to_string(),
            });
        }
        let Some(expected) = frozen.get(id) else {
            return err(BoundaryError::UnknownPrimitive { id: id.to_string() });
        };
        let category = require_nonempty_string(object, &pointer, "category")?;
        if !ALLOWED_WRITTEN_ONCE_CATEGORIES.contains(&category) {
            return err(BoundaryError::DisallowedCategory {
                category: category.to_string(),
            });
        }
        if category != expected.category {
            return err(BoundaryError::WrongValue {
                pointer: format!("{pointer}.category"),
                detail: format!(
                    "primitive {id:?} must have category {:?}, got {category:?}",
                    expected.category
                ),
            });
        }
        if !require_bool(object, &pointer, "written_once")? {
            return err(BoundaryError::WrongValue {
                pointer: format!("{pointer}.written_once"),
                detail: "written-once knowledge must be marked written_once=true".to_string(),
            });
        }
        if require_bool(object, &pointer, "domain_content")? {
            return err(BoundaryError::WrongValue {
                pointer: format!("{pointer}.domain_content"),
                detail: "primitives must have domain_content=false".to_string(),
            });
        }
        let rationale = require_nonempty_string(object, &pointer, "rationale")?;
        if let Some(token) = contains_disallowed_token(rationale) {
            return err(BoundaryError::DomainSpecificPrimitive {
                id: id.to_string(),
                token: token.to_string(),
            });
        }
        declared_ids.insert(id.to_string());
    }
    for primitive in FROZEN_PRIMITIVES {
        if !declared_ids.contains(primitive.id) {
            return err(BoundaryError::UndeclaredFrozenPrimitive {
                id: primitive.id.to_string(),
            });
        }
    }

    let levels = require_array(
        root.get("construction_levels")
            .ok_or_else(|| BoundaryError::MissingField {
                pointer: "$".to_string(),
                field: "construction_levels",
            })?,
        "$.construction_levels",
    )?;
    let mut level_names: BTreeSet<String> = BTreeSet::new();
    for (index, item) in levels.iter().enumerate() {
        let pointer = format!("$.construction_levels[{index}]");
        let object = require_object(item, &pointer)?;
        let level = require_nonempty_string(object, &pointer, "level")?;
        let _definition = require_nonempty_string(object, &pointer, "definition")?;
        if !matches!(level, "declared_primitive" | "discovered") {
            return err(BoundaryError::WrongValue {
                pointer: format!("{pointer}.level"),
                detail: format!("unknown construction level {level:?}"),
            });
        }
        if !level_names.insert(level.to_string()) {
            return err(BoundaryError::WrongValue {
                pointer: format!("{pointer}.level"),
                detail: format!("duplicate construction level {level:?}"),
            });
        }
    }
    for required in ["declared_primitive", "discovered"] {
        if !level_names.contains(required) {
            return err(BoundaryError::MissingConstructionLevel {
                level: required.to_string(),
            });
        }
    }

    let capabilities = require_array(
        root.get("capabilities")
            .ok_or_else(|| BoundaryError::MissingField {
                pointer: "$".to_string(),
                field: "capabilities",
            })?,
        "$.capabilities",
    )?;
    let mut known: BTreeSet<String> = declared_ids.clone();
    let mut capability_ids: BTreeSet<String> = BTreeSet::new();
    let mut discovered_count = 0usize;
    for (index, item) in capabilities.iter().enumerate() {
        let pointer = format!("$.capabilities[{index}]");
        let object = require_object(item, &pointer)?;
        let id = require_nonempty_string(object, &pointer, "id")?;
        if declared_ids.contains(id) {
            return err(BoundaryError::WrongValue {
                pointer: format!("{pointer}.id"),
                detail: format!(
                    "{id:?} is a declared primitive and must not also be listed as a capability"
                ),
            });
        }
        if !capability_ids.insert(id.to_string()) {
            return err(BoundaryError::WrongValue {
                pointer: format!("{pointer}.id"),
                detail: format!("duplicate capability {id:?}"),
            });
        }
        let level = require_nonempty_string(object, &pointer, "construction_level")?;
        if level != "discovered" {
            return err(BoundaryError::WrongValue {
                pointer: format!("{pointer}.construction_level"),
                detail: format!(
                    "capability {id:?} is beyond the primitive set; its construction_level must be \"discovered\", got {level:?}"
                ),
            });
        }
        let log_value = object
            .get("discovery_log")
            .ok_or_else(|| BoundaryError::MissingDiscoveryLog { id: id.to_string() })?;
        if log_value.is_null() {
            return err(BoundaryError::MissingDiscoveryLog { id: id.to_string() });
        }
        let log_pointer = format!("{pointer}.discovery_log");
        let log = require_object(log_value, &log_pointer)?;
        let log_id = require_nonempty_string(log, &log_pointer, "log_id")?;
        let origin = require_nonempty_string(log, &log_pointer, "origin")?;
        let origin_kind = require_nonempty_string(log, &log_pointer, "origin_kind")?;
        let conjecture = require_nonempty_string(log, &log_pointer, "conjecture")?;
        let induction_base = require_nonempty_string(log, &log_pointer, "induction_base")?;
        let induction_step = require_nonempty_string(log, &log_pointer, "induction_step")?;
        let checker = require_nonempty_string(log, &log_pointer, "checker")?;
        let evidence = require_nonempty_string(log, &log_pointer, "evidence_receipt")?;
        let anti = require_nonempty_string(log, &log_pointer, "anti_unification_pattern")?;
        let _ = (
            log_id,
            origin,
            origin_kind,
            induction_base,
            induction_step,
            conjecture,
            checker,
            anti,
        );
        if !evidence.starts_with("research/receipts/") {
            return err(BoundaryError::DiscoveryLogInvalid {
                id: id.to_string(),
                detail: "evidence_receipt must be a committed research/receipts/ path".to_string(),
            });
        }
        if require_bool(log, &log_pointer, "human_proof_leakage")? {
            return err(BoundaryError::DiscoveryLogInvalid {
                id: id.to_string(),
                detail: "human_proof_leakage must be false".to_string(),
            });
        }
        let certificates = require_array(
            log.get("source_certificates")
                .ok_or_else(|| BoundaryError::DiscoveryLogInvalid {
                    id: id.to_string(),
                    detail: "missing source_certificates".to_string(),
                })?,
            &format!("{log_pointer}.source_certificates"),
        )?;
        if certificates.is_empty() {
            return err(BoundaryError::DiscoveryLogInvalid {
                id: id.to_string(),
                detail: "source_certificates must be non-empty".to_string(),
            });
        }
        for (cert_index, cert) in certificates.iter().enumerate() {
            let text = cert
                .as_str()
                .ok_or_else(|| BoundaryError::DiscoveryLogInvalid {
                    id: id.to_string(),
                    detail: format!("source_certificates[{cert_index}] is not a string"),
                })?;
            if text.trim().is_empty() {
                return err(BoundaryError::DiscoveryLogInvalid {
                    id: id.to_string(),
                    detail: format!("source_certificates[{cert_index}] is empty"),
                });
            }
        }
        let steps = require_array(
            log.get("construction_steps")
                .ok_or_else(|| BoundaryError::DiscoveryLogInvalid {
                    id: id.to_string(),
                    detail: "missing construction_steps".to_string(),
                })?,
            &format!("{log_pointer}.construction_steps"),
        )?;
        if steps.is_empty() {
            return err(BoundaryError::DiscoveryLogInvalid {
                id: id.to_string(),
                detail: "construction_steps must be non-empty".to_string(),
            });
        }
        for (step_index, step) in steps.iter().enumerate() {
            let step_pointer = format!("{log_pointer}.construction_steps[{step_index}]");
            let step_obj = require_object(step, &step_pointer)?;
            let _description = require_nonempty_string(step_obj, &step_pointer, "step")?;
            let primitive = require_nonempty_string(step_obj, &step_pointer, "primitive")?;
            if !known.contains(primitive) {
                if capability_ids.contains(primitive) {
                    return err(BoundaryError::DiscoveryCycle {
                        capability: id.to_string(),
                        referenced: primitive.to_string(),
                    });
                }
                return err(BoundaryError::UnknownDiscoveryStepPrimitive {
                    capability: id.to_string(),
                    referenced: primitive.to_string(),
                });
            }
        }
        known.insert(id.to_string());
        discovered_count += 1;
    }

    let violations = require_array(
        root.get("recorded_boundary_violations")
            .ok_or_else(|| BoundaryError::MissingField {
                pointer: "$".to_string(),
                field: "recorded_boundary_violations",
            })?,
        "$.recorded_boundary_violations",
    )?;
    let mut violation_ids: BTreeSet<String> = BTreeSet::new();
    let mut recorded_bridge_path = false;
    for (index, item) in violations.iter().enumerate() {
        let pointer = format!("$.recorded_boundary_violations[{index}]");
        let object = require_object(item, &pointer)?;
        let id = require_nonempty_string(object, &pointer, "id")?;
        if !violation_ids.insert(id.to_string()) {
            return err(BoundaryError::RecordedViolationInvalid {
                id: id.to_string(),
                detail: "duplicate violation id".to_string(),
            });
        }
        let path = require_nonempty_string(object, &pointer, "path")?;
        let kind = require_nonempty_string(object, &pointer, "kind")?;
        if !DISALLOWED_HUMAN_SUPPLIED_CATEGORIES.contains(&kind)
            && !matches!(kind, "hand_written_chain_specific_lines")
        {
            return err(BoundaryError::RecordedViolationInvalid {
                id: id.to_string(),
                detail: format!("kind {kind:?} is not a disallowed human-supplied category"),
            });
        }
        let status = require_nonempty_string(object, &pointer, "status")?;
        if !matches!(status, "recorded_wrong_side_of_boundary" | "resolved") {
            return err(BoundaryError::RecordedViolationInvalid {
                id: id.to_string(),
                detail: format!(
                    "status must be \"recorded_wrong_side_of_boundary\" or \"resolved\", got {status:?}"
                ),
            });
        }
        let _detail = require_nonempty_string(object, &pointer, "detail")?;
        let removal_plan = require_string(object, &pointer, "removal_plan")?;
        if removal_plan.trim().is_empty() {
            return err(BoundaryError::RecordedViolationInvalid {
                id: id.to_string(),
                detail: "removal_plan must state the planned removal".to_string(),
            });
        }
        if path == BRIDGE_PATH {
            recorded_bridge_path = true;
            let tokens = require_array(
                object.get("bridge_tokens").ok_or_else(|| {
                    BoundaryError::RecordedViolationInvalid {
                        id: id.to_string(),
                        detail: "bridge violation requires bridge_tokens".to_string(),
                    }
                })?,
                &format!("{pointer}.bridge_tokens"),
            )?;
            if tokens.is_empty() {
                return err(BoundaryError::RecordedViolationInvalid {
                    id: id.to_string(),
                    detail: "bridge_tokens must be non-empty".to_string(),
                });
            }
            for (token_index, token) in tokens.iter().enumerate() {
                let text = token
                    .as_str()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| BoundaryError::RecordedViolationInvalid {
                        id: id.to_string(),
                        detail: format!("bridge_tokens[{token_index}] must be a non-empty string"),
                    })?;
                let _ = text;
            }
        }
        if status == "resolved" {
            let resolution_pointer = format!("{pointer}.resolution");
            let resolution_value = object.get("resolution").ok_or_else(|| {
                BoundaryError::RecordedViolationInvalid {
                    id: id.to_string(),
                    detail: "resolved violation requires resolution evidence".to_string(),
                }
            })?;
            let resolution = require_object(resolution_value, &resolution_pointer)?;
            let _summary = require_nonempty_string(resolution, &resolution_pointer, "summary")?;
            let evidence = require_array(
                resolution.get("evidence").ok_or_else(|| {
                    BoundaryError::RecordedViolationInvalid {
                        id: id.to_string(),
                        detail: "resolution requires evidence".to_string(),
                    }
                })?,
                &format!("{resolution_pointer}.evidence"),
            )?;
            if evidence.is_empty() {
                return err(BoundaryError::RecordedViolationInvalid {
                    id: id.to_string(),
                    detail: "resolution evidence must be non-empty".to_string(),
                });
            }
            for (evidence_index, item) in evidence.iter().enumerate() {
                let text = item
                    .as_str()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| BoundaryError::RecordedViolationInvalid {
                        id: id.to_string(),
                        detail: format!(
                            "resolution.evidence[{evidence_index}] must be a non-empty string"
                        ),
                    })?;
                let _ = text;
            }
            let resolved_tokens = require_array(
                resolution.get("resolved_tokens").ok_or_else(|| {
                    BoundaryError::RecordedViolationInvalid {
                        id: id.to_string(),
                        detail: "resolution requires resolved_tokens".to_string(),
                    }
                })?,
                &format!("{resolution_pointer}.resolved_tokens"),
            )?;
            if resolved_tokens.is_empty() {
                return err(BoundaryError::RecordedViolationInvalid {
                    id: id.to_string(),
                    detail: "resolution.resolved_tokens must be non-empty".to_string(),
                });
            }
            let declared: BTreeSet<&str> = object
                .get("bridge_tokens")
                .and_then(Json::as_array)
                .map(|items| items.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            for (token_index, token) in resolved_tokens.iter().enumerate() {
                let text = token
                    .as_str()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| BoundaryError::RecordedViolationInvalid {
                        id: id.to_string(),
                        detail: format!(
                            "resolution.resolved_tokens[{token_index}] must be a non-empty string"
                        ),
                    })?;
                if path == BRIDGE_PATH && !declared.contains(text) {
                    return err(BoundaryError::RecordedViolationInvalid {
                        id: id.to_string(),
                        detail: format!(
                            "resolution.resolved_tokens token {text:?} is not declared in bridge_tokens"
                        ),
                    });
                }
            }
        }
    }
    if !recorded_bridge_path {
        return err(BoundaryError::MissingRequiredViolation {
            path: "tools/bridge_fwd_mont.ml".to_string(),
        });
    }

    Ok(BoundarySummary {
        primitive_count: declared_ids.len(),
        frozen_primitive_count: FROZEN_PRIMITIVES.len(),
        discovered_capability_count: discovered_count,
        recorded_violation_count: violation_ids.len(),
    })
}

/// Check the declared bridge violations against the current bridge source.
/// A `resolved` entry fails if any tracked token is still present; a pending
/// `recorded_wrong_side_of_boundary` entry fails as stale if all tracked
/// tokens are already absent. This is what makes an obsolete pending violation
/// fail closed instead of surviving as a stale claim.
pub fn validate_bridge_resolution(root: &std::path::Path, doc: &Json) -> Result<(), BoundaryError> {
    let root_obj = require_object(doc, "$")?;
    let violations = require_array(
        root_obj
            .get("recorded_boundary_violations")
            .ok_or_else(|| BoundaryError::MissingField {
                pointer: "$".to_string(),
                field: "recorded_boundary_violations",
            })?,
        "$.recorded_boundary_violations",
    )?;
    let bridge_path = root.join(BRIDGE_PATH);
    let mut bridge_text: Option<String> = None;
    for (index, item) in violations.iter().enumerate() {
        let pointer = format!("$.recorded_boundary_violations[{index}]");
        let object = require_object(item, &pointer)?;
        let path = require_nonempty_string(object, &pointer, "path")?;
        if path != BRIDGE_PATH {
            continue;
        }
        let id = require_nonempty_string(object, &pointer, "id")?;
        let status = require_nonempty_string(object, &pointer, "status")?;
        let tokens = require_array(
            object
                .get("bridge_tokens")
                .ok_or_else(|| BoundaryError::RecordedViolationInvalid {
                    id: id.to_string(),
                    detail: "bridge violation requires bridge_tokens".to_string(),
                })?,
            &format!("{pointer}.bridge_tokens"),
        )?;
        let mut token_list: Vec<String> = Vec::new();
        for (token_index, token) in tokens.iter().enumerate() {
            let text = token
                .as_str()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| BoundaryError::RecordedViolationInvalid {
                    id: id.to_string(),
                    detail: format!("bridge_tokens[{token_index}] must be a non-empty string"),
                })?;
            token_list.push(text.to_string());
        }
        if bridge_text.is_none() {
            let text = std::fs::read_to_string(&bridge_path).map_err(|error| {
                BoundaryError::WrongValue {
                    pointer: bridge_path.display().to_string(),
                    detail: format!("cannot read bridge source: {error}"),
                }
            })?;
            bridge_text = Some(text);
        }
        let source = bridge_text.as_deref().unwrap_or("");
        let present: Vec<&String> = token_list
            .iter()
            .filter(|token| source.contains(token.as_str()))
            .collect();
        match status {
            "resolved" => {
                if let Some(token) = present.first() {
                    return err(BoundaryError::StaleResolvedViolation {
                        id: id.to_string(),
                        token: (*token).clone(),
                        path: path.to_string(),
                    });
                }
            }
            "recorded_wrong_side_of_boundary" => {
                if present.is_empty() {
                    return err(BoundaryError::StalePendingViolation {
                        id: id.to_string(),
                        path: path.to_string(),
                    });
                }
            }
            other => {
                return err(BoundaryError::RecordedViolationInvalid {
                    id: id.to_string(),
                    detail: format!("unknown status {other:?}"),
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundarySummary {
    pub primitive_count: usize,
    pub frozen_primitive_count: usize,
    pub discovered_capability_count: usize,
    pub recorded_violation_count: usize,
}

impl BoundarySummary {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("valid", Json::Bool(true)),
            ("primitive_count", Json::UInt(self.primitive_count as u64)),
            (
                "frozen_primitive_count",
                Json::UInt(self.frozen_primitive_count as u64),
            ),
            (
                "discovered_capability_count",
                Json::UInt(self.discovered_capability_count as u64),
            ),
            (
                "recorded_violation_count",
                Json::UInt(self.recorded_violation_count as u64),
            ),
        ])
    }
}

fn str_json(text: &str) -> Json {
    Json::Str(text.to_string())
}

/// The committed construction-boundary declaration for this repository.
/// Deterministic; validated by [`validate_declaration`] and the public schema.
pub fn default_declaration() -> Json {
    let primitives: Vec<Json> = FROZEN_PRIMITIVES
        .iter()
        .map(|primitive| {
            Json::object([
                ("id", str_json(primitive.id)),
                ("category", str_json(primitive.category)),
                ("written_once", Json::Bool(true)),
                ("domain_content", Json::Bool(false)),
                ("rationale", str_json(primitive.description)),
            ])
        })
        .collect();
    let construction_levels = vec![
        Json::object([
            ("level", str_json("declared_primitive")),
            (
                "definition",
                str_json(
                    "written once from the frozen kernel, instruction semantics, primitive inference rules or general algorithm with no domain content",
                ),
            ),
        ]),
        Json::object([
            ("level", str_json("discovered")),
            (
                "definition",
                str_json(
                    "constructed by a discovery log whose steps use only frozen primitives or earlier discovered capabilities; no human-supplied family strategy or proof-shaped operation lemma",
                ),
            ),
        ]),
    ];
    let capability = Json::object([
        ("id", str_json("weighted_carry_telescope")),
        ("construction_level", str_json("discovered")),
        (
            "discovery_log",
            Json::object([
                ("log_id", str_json("discovery-0001-weighted-carry-telescope")),
                (
                    "origin",
                    str_json("generalised from constructed width-2..9 weighted-carry fixture certificates (base 10, coefficients 1 and 3) followed by generic induction; constructed examples, not discovered real branch rows"),
                ),
                (
                    "origin_kind",
                    str_json("generalised_from_constructed_examples"),
                ),
                (
                    "source_certificates",
                    Json::array((2..=9).map(|width| {
                        str_json(&format!(
                            "certificate:weighted_carry_telescope:width={width}:base=10:coefficient=3"
                        ))
                    })),
                ),
                (
                    "anti_unification_pattern",
                    str_json(
                        "App(telescope,[App(weighted_sum,[c,A]),D,R,k0,App(pow,[B,n]),kn]) and App(row,[c*a_i,b_i,k_i,r_i,B*k_{i+1}])",
                    ),
                ),
                (
                    "conjecture",
                    str_json(
                        "For every width n>=1, base B>=2 and coefficient c, weighting local rows by B^i cancels intermediate carries k_1..k_{n-1} and yields c*A + D + k0 = R + B^n*kn",
                    ),
                ),
                (
                    "induction_base",
                    str_json(
                        "width n=1: the single local row c*a0+b0+k0-r0-B*k1 equals the aggregate target with A=a0,D=b0,R=r0",
                    ),
                ),
                (
                    "induction_step",
                    str_json(
                        "target(n+1) = target(n) + B^n * row(n) in the symbolic (B,c,n) linear algebra; the intermediate terminal carry k_n cancels exactly",
                    ),
                ),
                (
                    "checker",
                    str_json("src/tools/theory_exploration.rs::check_generic_induction_conjecture"),
                ),
                (
                    "evidence_receipt",
                    str_json(
                        "research/receipts/t11_136_12_theory_exploration_real_rows.md",
                    ),
                ),
                ("human_proof_leakage", Json::Bool(false)),
                (
                    "kernel_theorem_status",
                    str_json("not a HOL Light kernel theorem; HOL replay of the induction schema is the open blocker for kernel-theorem status"),
                ),
                (
                    "construction_steps",
                    Json::array([
                        Json::object([
                            ("step", str_json("anti-unify the 16 constructed fixture certificate shapes into a shared row and target shape")),
                            ("primitive", str_json("anti_unification")),
                        ]),
                        Json::object([
                            ("step", str_json("derive the exact linear-combination certificate for the general shape")),
                            ("primitive", str_json("exact_linear_algebra")),
                        ]),
                        Json::object([
                            ("step", str_json("close the width-generic statement by base case and step case")),
                            ("primitive", str_json("induction_schema")),
                        ]),
                        Json::object([
                            ("step", str_json("re-check every concrete width-2..9 constructed instantiation with exact arithmetic")),
                            ("primitive", str_json("exact_arithmetic")),
                        ]),
                    ]),
                ),
            ]),
        ),
    ]);
    let bridge_tokens = Json::array(BRIDGE_CHAIN_TOKENS.iter().map(|token| str_json(token)));
    let resolution_evidence = Json::array([
        str_json("commit:40a334d0 (T11.135.1: root and per-split elimination with refined low-half/32-bit rows)"),
        str_json("receipt:research/receipts/t11_136_1_2_offset_rewrite_quotient_elimination_runs.md"),
        str_json("checker:src/tools/construction_boundary.rs::validate_bridge_resolution"),
    ]);
    let violation = |id: &str, kind: &str, detail: &str, removal_plan: &str, summary: &str| {
        Json::object([
            ("id", str_json(id)),
            ("path", str_json(BRIDGE_PATH)),
            ("kind", str_json(kind)),
            ("status", str_json("resolved")),
            ("detail", str_json(detail)),
            ("removal_plan", str_json(removal_plan)),
            ("bridge_tokens", bridge_tokens.clone()),
            (
                "resolution",
                Json::object([
                    ("summary", str_json(summary)),
                    ("resolved_tokens", bridge_tokens.clone()),
                    ("evidence", resolution_evidence.clone()),
                ]),
            ),
        ])
    };
    let violations = vec![
        violation(
            "forward_montgomery_bridge_hand_written_lines",
            "hand_written_chain_specific_lines",
            "hand-written chain-specific lines and telescoping advice in the forward-Montgomery bridge were human-supplied family/operation knowledge on the wrong side of this boundary; they were removed from the current bridge",
            "completed by generic root/per-split elimination in commit 40a334d0 (T11.135.1); this boundary task neither edited nor reads tools/bridge_fwd_mont.ml for modification, and the checker verifies the current bridge text no longer contains FWD_WC_TEL_2 or FWD_WC_TEL_3",
            "resolved: the current tools/bridge_fwd_mont.ml source contains neither FWD_WC_TEL_2 nor FWD_WC_TEL_3 after generic root/per-split elimination",
        ),
        violation(
            "forward_montgomery_telescoping_advice",
            "hand_written_telescoping_advice",
            "telescoping advice that encoded a particular carry-chain proof was disallowed human-supplied knowledge, not a written-once general algorithm; the chain-specific advice is no longer present in the bridge",
            "completed by generic root/per-split elimination in commit 40a334d0 (T11.135.1) and the general weighted-carry telescope construction log discovery-0001-weighted-carry-telescope (generalised from constructed examples); this boundary task did not edit the bridge",
            "resolved: the current tools/bridge_fwd_mont.ml source no longer contains the chain-specific telescoping tokens",
        ),
    ];
    Json::object([
        ("schema", str_json(SCHEMA)),
        ("task", str_json(TASK)),
        (
            "title",
            str_json("Declared construction boundary and discovered construction level"),
        ),
        (
            "scope",
            str_json(
                "distinguishes written-once domain-free knowledge from disallowed human-supplied family strategies and proof-shaped operation lemmas; not on the verdict path",
            ),
        ),
        (
            "boundary_statement",
            str_json(
                "Allowed written-once knowledge: kernel, instruction semantics, primitive inference rules, and general algorithms with no domain content (exact linear algebra, LP, integer rounding, unification/anti-unification, induction schema, search). Disallowed human-supplied knowledge: family-specific strategies/templates and particular-operation lemmas shaped by a known proof.",
            ),
        ),
        (
            "allowed_written_once_categories",
            Json::array(ALLOWED_WRITTEN_ONCE_CATEGORIES.iter().map(|c| str_json(c))),
        ),
        (
            "disallowed_human_supplied_categories",
            Json::array(
                DISALLOWED_HUMAN_SUPPLIED_CATEGORIES
                    .iter()
                    .map(|c| str_json(c)),
            ),
        ),
        (
            "frozen_primitives",
            Json::array(FROZEN_PRIMITIVES.iter().map(|p| str_json(p.id))),
        ),
        ("primitives", Json::array(primitives)),
        ("construction_levels", Json::array(construction_levels)),
        ("capabilities", Json::array([capability])),
        ("recorded_boundary_violations", Json::array(violations)),
        (
            "limitations",
            Json::array([
                str_json(
                    "this checker validates declarations and discovery-log structure; it does not prove that a discovered capability is mathematically sound beyond its referenced certificate checker",
                ),
                str_json(
                    "the boundary checker validates resolved bridge tokens against the current tools/bridge_fwd_mont.ml source; the historical removal was completed by T11.135.1 (commit 40a334d0) and this boundary task only updates the checked declaration, checker and tests",
                ),
            ]),
        ),
    ])
}

pub fn validate_document_schema(
    doc: &Json,
    schema_path: &std::path::Path,
) -> Result<(), BoundaryError> {
    crate::tools::schema_validate::validate_file(schema_path, doc).map_err(|errors| {
        BoundaryError::Schema {
            detail: errors.join("; "),
        }
    })
}

pub fn validate_declaration_file(path: &std::path::Path) -> Result<BoundarySummary, BoundaryError> {
    let bytes = std::fs::read(path).map_err(|error| BoundaryError::WrongValue {
        pointer: path.display().to_string(),
        detail: format!("cannot read: {error}"),
    })?;
    let doc = json::parse(&bytes).map_err(|error| BoundaryError::Schema {
        detail: format!("invalid JSON: {error}"),
    })?;
    validate_declaration(&doc)
}

pub fn summary_line(summary: &BoundarySummary) -> String {
    format!(
        "construction_boundary: OK primitives={} frozen={} discovered_capabilities={} recorded_violations={}",
        summary.primitive_count,
        summary.frozen_primitive_count,
        summary.discovered_capability_count,
        summary.recorded_violation_count
    )
}
