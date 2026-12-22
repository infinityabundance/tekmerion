//! T11.129.4 — mathematical context compression for external AI.
//!
//! Produces compact checkpoints lossless with respect to the declared
//! mathematical state (verified theorem refs, dependency frontier, open
//! obligations, assumptions), retrievable by another conversation/model/agent
//! subject to explicit permissions and a knowledge policy aligned with the
//! repository's math-state snapshot policy modes (`development`, `production`,
//! `sealed`). Decompression verifies canonical digest equality; retrieval is
//! refused fail-closed when the policy or permission gate denies it.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::tools::math_state_snapshot::POLICY_REL;

pub const FACT_RETRIEVAL_SCHEMA: &str = "tekmerion.ai-consumer-fact-retrieval/1";

#[derive(Clone, Debug)]
struct KnowledgePolicy {
    mode: String,
    allowed_models: Vec<String>,
    allowed_agents: Vec<String>,
    allow_cross_conversation: bool,
    allow_cross_model: bool,
    allow_cross_agent: bool,
    prohibited_knowledge_included: bool,
}

impl KnowledgePolicy {
    fn to_json(&self) -> Json {
        jobj([
            ("mode", jstr(self.mode.clone())),
            (
                "allowed_models",
                jarr(self.allowed_models.iter().cloned().map(Json::Str)),
            ),
            (
                "allowed_agents",
                jarr(self.allowed_agents.iter().cloned().map(Json::Str)),
            ),
            (
                "allow_cross_conversation",
                jbool(self.allow_cross_conversation),
            ),
            ("allow_cross_model", jbool(self.allow_cross_model)),
            ("allow_cross_agent", jbool(self.allow_cross_agent)),
            (
                "prohibited_knowledge_included",
                jbool(self.prohibited_knowledge_included),
            ),
        ])
    }
}

#[derive(Clone, Debug)]
struct ConsumerIdentity {
    model: String,
    agent: String,
    conversation_id: String,
}

impl ConsumerIdentity {
    fn parse(value: &Json, what: &str) -> CResult<Self> {
        let object = obj(value, what)?;
        let _ = object;
        Ok(ConsumerIdentity {
            model: opt_str(value, "model")?.unwrap_or("unknown").to_string(),
            agent: opt_str(value, "agent")?.unwrap_or("unknown").to_string(),
            conversation_id: opt_str(value, "conversation_id")?
                .unwrap_or("unknown")
                .to_string(),
        })
    }

    fn to_json(&self) -> Json {
        jobj([
            ("model", jstr(self.model.clone())),
            ("agent", jstr(self.agent.clone())),
            ("conversation_id", jstr(self.conversation_id.clone())),
        ])
    }
}

fn parse_policy(value: Option<&Json>) -> CResult<KnowledgePolicy> {
    let default_sealed = KnowledgePolicy {
        mode: "sealed".to_string(),
        allowed_models: Vec::new(),
        allowed_agents: Vec::new(),
        allow_cross_conversation: false,
        allow_cross_model: false,
        allow_cross_agent: false,
        prohibited_knowledge_included: false,
    };
    let Some(value) = value else {
        return Ok(default_sealed);
    };
    if value.is_null() {
        return Ok(default_sealed);
    }
    obj(value, "knowledge_policy")?;
    let mode = opt_str(value, "mode")?.unwrap_or("sealed").to_string();
    if !matches!(mode.as_str(), "development" | "production" | "sealed") {
        return err(
            "invalid-policy",
            format!("unknown knowledge policy mode {mode:?}; expected development, production or sealed"),
        );
    }
    let cross_default = mode != "sealed";
    Ok(KnowledgePolicy {
        allowed_models: opt_string_array(value, "allowed_models")?,
        allowed_agents: opt_string_array(value, "allowed_agents")?,
        allow_cross_conversation: opt_bool(value, "allow_cross_conversation", cross_default)?,
        allow_cross_model: opt_bool(value, "allow_cross_model", cross_default)?,
        allow_cross_agent: opt_bool(value, "allow_cross_agent", cross_default)?,
        prohibited_knowledge_included: opt_bool(value, "prohibited_knowledge_included", false)?,
        mode,
    })
}

fn validate_declared_state(state: &Json) -> CResult<()> {
    let object = obj(state, "declared_state")?;
    for key in [
        "verified_theorem_refs",
        "dependency_frontier",
        "open_obligations",
        "assumptions",
    ] {
        let items = object.get(key).and_then(Json::as_array).ok_or_else(|| {
            ConsumerError::new(
                "invalid-declared-state",
                format!("declared_state.{key} must be an array"),
            )
        })?;
        if key == "verified_theorem_refs" {
            for (index, item) in items.iter().enumerate() {
                obj(item, "verified theorem ref")?;
                for field in [
                    "id",
                    "proposition",
                    "theorem_digest",
                    "evidence_ref",
                    "status",
                ] {
                    if item.get(field).and_then(Json::as_str).is_none() {
                        return err(
                            "invalid-declared-state",
                            format!("verified_theorem_refs[{index}].{field} must be a string"),
                        );
                    }
                }
            }
        }
        if key == "open_obligations" {
            for (index, item) in items.iter().enumerate() {
                obj(item, "open obligation")?;
                for field in ["id", "goal"] {
                    if item.get(field).and_then(Json::as_str).is_none() {
                        return err(
                            "invalid-declared-state",
                            format!("open_obligations[{index}].{field} must be a string"),
                        );
                    }
                }
                if let Some(prereq) = item.get("prerequisites") {
                    if prereq.as_array().is_none() {
                        return err(
                            "invalid-declared-state",
                            format!("open_obligations[{index}].prerequisites must be an array"),
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn refusal_policy(reason: &str, detail: impl Into<String>, decision: Json) -> Json {
    jobj([
        ("schema", jstr(CONTEXT_RETRIEVAL_SCHEMA)),
        ("operation", jstr("retrieve")),
        ("task", jstr("context_retrieve")),
        ("ok", jbool(false)),
        ("refused", jbool(true)),
        ("refusal_reason", jstr(reason)),
        ("refusal_detail", jstr(detail.into())),
        ("policy_decision", decision),
        ("declared_state", Json::Null),
        ("declared_state_sha256", Json::Null),
        ("checkpoint_digest", Json::Null),
        ("digest_matches", jbool(false)),
        ("lossless", jbool(false)),
        (
            "limitations",
            jarr([
                jstr("Refusal is fail-closed: no declared state is returned when permission or knowledge policy denies retrieval."),
            ]),
        ),
    ])
}

fn count_array(state: &Json, key: &str) -> u64 {
    state
        .get(key)
        .and_then(Json::as_array)
        .map(|items| items.len() as u64)
        .unwrap_or(0)
}

/// Decompress a context checkpoint and verify canonical digest equality with
/// the declared mathematical state.
pub fn decompress_context(checkpoint: &Json) -> CResult<Json> {
    obj(checkpoint, "context checkpoint")?;
    let schema = checkpoint
        .get("schema")
        .and_then(Json::as_str)
        .unwrap_or("");
    if schema != CONTEXT_CHECKPOINT_SCHEMA {
        return err(
            "invalid-checkpoint",
            format!("unexpected context checkpoint schema {schema:?}"),
        );
    }
    let state = req_field(checkpoint, "state")?.clone();
    validate_declared_state(&state)?;
    let expected = str_field(checkpoint, "declared_state_sha256")?;
    let observed = json_sha256(&state);
    if !expected.eq_ignore_ascii_case(&observed) {
        return err(
            "digest-mismatch",
            format!("declared state digest mismatch: expected {expected}, observed {observed}"),
        );
    }
    Ok(state)
}

/// Compress declared mathematical state into a compact checkpoint document.
pub fn compress_context(request: &Json) -> CResult<Json> {
    obj(request, "context compress request")?;
    let declared_state = req_field(request, "declared_state")?.clone();
    validate_declared_state(&declared_state)?;
    let policy = parse_policy(request.get("knowledge_policy"))?;
    let origin = match request.get("origin") {
        Some(value) if !value.is_null() => ConsumerIdentity::parse(value, "origin")?,
        _ => ConsumerIdentity {
            model: "unknown".to_string(),
            agent: "unknown".to_string(),
            conversation_id: "unknown".to_string(),
        },
    };
    let policy_json = policy.to_json();
    let policy_digest = json_sha256(&policy_json);

    if policy.prohibited_knowledge_included {
        return Ok(jobj([
            ("schema", jstr(CONTEXT_CHECKPOINT_SCHEMA)),
            ("operation", jstr("generalize")),
            ("task", jstr("context_compress")),
            ("ok", jbool(false)),
            ("refused", jbool(true)),
            (
                "refusal_reason",
                jstr("prohibited-knowledge-included"),
            ),
            (
                "refusal_detail",
                jstr("knowledge_policy.prohibited_knowledge_included is true; checkpoint was not packaged"),
            ),
            ("checkpoint", Json::Null),
            ("checkpoint_digest", Json::Null),
            ("declared_state_sha256", Json::Null),
            ("lossless", jbool(false)),
            ("compression_metrics", Json::Null),
            ("knowledge_policy", policy_json),
            ("knowledge_policy_sha256", jstr(policy_digest)),
            (
                "limitations",
                jarr([jstr("A checkpoint containing prohibited knowledge is refused fail-closed.")]),
            ),
        ]));
    }

    let state_sha = json_sha256(&declared_state);
    let mut core = jobj([
        ("schema", jstr(CONTEXT_CHECKPOINT_SCHEMA)),
        ("declared_state_sha256", jstr(state_sha.clone())),
        ("state", declared_state.clone()),
        ("knowledge_policy", policy_json.clone()),
        ("knowledge_policy_sha256", jstr(policy_digest.clone())),
        ("origin", origin.to_json()),
        (
            "snapshot_policy_alignment",
            jobj([
                ("policy_rel", jstr(POLICY_REL)),
                ("mode", jstr(policy.mode.clone())),
                ("layers_declared_elsewhere", jbool(true)),
            ]),
        ),
        (
            "roundtrip",
            jobj([
                ("canonical_digest_equal", jbool(true)),
                ("lossless_with_respect_to_declared_state", jbool(true)),
            ]),
        ),
    ]);
    let decompressed = decompress_context(&core)?;
    let roundtrip_ok = json_sha256(&decompressed) == state_sha;
    if let Some(map) = core.as_obj_mut() {
        map.insert(
            "roundtrip".to_string(),
            jobj([
                ("canonical_digest_equal", jbool(roundtrip_ok)),
                (
                    "lossless_with_respect_to_declared_state",
                    jbool(roundtrip_ok),
                ),
            ]),
        );
    }
    let core_json = canonical_json(&core);
    let checkpoint_core_bytes = core_json.len();
    let baseline_kind;
    let baseline_bytes = match opt_str(request, "full_context")? {
        Some(text) => {
            baseline_kind = "provided_full_context";
            text.as_bytes().len()
        }
        None => {
            baseline_kind = "canonical_declared_state";
            canonical_json(&declared_state).len()
        }
    };
    let baseline_tokens = (baseline_bytes + 3) / 4;
    let checkpoint_tokens = (checkpoint_core_bytes + 3) / 4;
    let bytes_saved = baseline_bytes as i64 - checkpoint_core_bytes as i64;
    let tokens_saved = baseline_tokens as i64 - checkpoint_tokens as i64;
    let checkpoint_digest = json_sha256(&core);

    Ok(jobj([
        ("schema", jstr(CONTEXT_CHECKPOINT_SCHEMA)),
        ("operation", jstr("generalize")),
        ("task", jstr("context_compress")),
        ("ok", jbool(roundtrip_ok)),
        ("refused", jbool(false)),
        ("checkpoint", core),
        ("checkpoint_digest", jstr(checkpoint_digest)),
        ("declared_state_sha256", jstr(state_sha)),
        ("lossless", jbool(roundtrip_ok)),
        (
            "compression_metrics",
            jobj([
                ("baseline_kind", jstr(baseline_kind)),
                ("baseline_bytes", juint(baseline_bytes as u64)),
                ("checkpoint_core_bytes", juint(checkpoint_core_bytes as u64)),
                ("bytes_saved", jint(bytes_saved)),
                ("baseline_tokens_estimate", juint(baseline_tokens as u64)),
                ("checkpoint_tokens_estimate", juint(checkpoint_tokens as u64)),
                ("tokens_saved_estimate", jint(tokens_saved)),
                (
                    "token_estimator",
                    jstr("ceil(utf8_bytes/4) deterministic heuristic, not a tokenizer"),
                ),
            ]),
        ),
        (
            "avoided_recomputation",
            jobj([
                (
                    "verified_theorem_refs",
                    juint(count_array(&declared_state, "verified_theorem_refs")),
                ),
                (
                    "dependency_frontier",
                    juint(count_array(&declared_state, "dependency_frontier")),
                ),
                (
                    "open_obligations",
                    juint(count_array(&declared_state, "open_obligations")),
                ),
                (
                    "assumptions",
                    juint(count_array(&declared_state, "assumptions")),
                ),
                ("reconstruction_required", jbool(false)),
            ]),
        ),
        (
            "limitations",
            jarr([
                jstr("The checkpoint is lossless with respect to the declared mathematical state; it does not independently re-prove declared theorem refs."),
                jstr("Full context text is not stored; only declared mathematical state, policy and origin are retained."),
                jstr("Token savings use ceil(utf8_bytes/4), an explicitly heuristic estimate."),
            ]),
        ),
    ]))
}

/// Retrieve and decompress a checkpoint subject to permissions and knowledge
/// policy. Fail-closed: denied or tampered checkpoints return `ok: false` and
/// no declared state.
pub fn retrieve_context(request: &Json) -> CResult<Json> {
    obj(request, "context retrieval request")?;
    let checkpoint = match request.get("checkpoint") {
        Some(value) if !value.is_null() => value.clone(),
        _ => {
            if request.get("schema").and_then(Json::as_str) == Some(CONTEXT_CHECKPOINT_SCHEMA) {
                request.clone()
            } else {
                return err(
                    "invalid-request",
                    "context retrieval request requires a checkpoint object",
                );
            }
        }
    };
    obj(&checkpoint, "checkpoint")?;
    let origin = match checkpoint.get("origin") {
        Some(value) if !value.is_null() => ConsumerIdentity::parse(value, "checkpoint.origin")?,
        _ => ConsumerIdentity {
            model: "unknown".to_string(),
            agent: "unknown".to_string(),
            conversation_id: "unknown".to_string(),
        },
    };
    let policy_value = match checkpoint.get("knowledge_policy") {
        Some(value) if !value.is_null() => Some(value),
        _ => None,
    };
    let policy = parse_policy(policy_value)?;
    let consumer = match request.get("consumer") {
        Some(value) if !value.is_null() => ConsumerIdentity::parse(value, "consumer")?,
        _ => {
            let decision = jobj([
                ("allowed", jbool(false)),
                ("mode", jstr(policy.mode.clone())),
                ("origin", origin.to_json()),
                ("consumer", Json::Null),
                ("reason", jstr("consumer-identity-missing")),
            ]);
            return Ok(refusal_policy(
                "consumer-identity-missing",
                "retrieval requires an explicit consumer identity",
                decision,
            ));
        }
    };
    let permissions: BTreeSet<String> = opt_string_array(request, "permissions")?
        .into_iter()
        .collect();
    let has_read = permissions.contains("read");

    let mut checks: BTreeMap<String, Json> = BTreeMap::new();
    checks.insert("has_read_permission".to_string(), Json::Bool(has_read));
    checks.insert(
        "cross_conversation".to_string(),
        Json::Bool(consumer.conversation_id != origin.conversation_id),
    );
    checks.insert(
        "cross_model".to_string(),
        Json::Bool(consumer.model != origin.model),
    );
    checks.insert(
        "cross_agent".to_string(),
        Json::Bool(consumer.agent != origin.agent),
    );

    let policy_decision = |allowed: bool, reason: &str| {
        jobj([
            ("allowed", jbool(allowed)),
            ("reason", jstr(reason)),
            ("mode", jstr(policy.mode.clone())),
            ("origin", origin.to_json()),
            ("consumer", consumer.to_json()),
            (
                "permissions",
                jarr(permissions.iter().cloned().map(Json::Str)),
            ),
            ("checks", Json::Obj(checks.clone())),
            ("policy_digest", jstr(json_sha256(&policy.to_json()))),
        ])
    };

    if policy.prohibited_knowledge_included {
        return Ok(refusal_policy(
            "prohibited-knowledge-included",
            "checkpoint knowledge policy declares prohibited knowledge included",
            policy_decision(false, "prohibited-knowledge-included"),
        ));
    }
    if !has_read {
        return Ok(refusal_policy(
            "missing-permission",
            "consumer permissions must include read",
            policy_decision(false, "missing-permission"),
        ));
    }
    if consumer.conversation_id != origin.conversation_id && !policy.allow_cross_conversation {
        return Ok(refusal_policy(
            "cross-conversation-denied",
            "knowledge policy does not allow cross-conversation retrieval",
            policy_decision(false, "cross-conversation-denied"),
        ));
    }
    if consumer.model != origin.model && !policy.allow_cross_model {
        return Ok(refusal_policy(
            "cross-model-denied",
            "knowledge policy does not allow cross-model retrieval",
            policy_decision(false, "cross-model-denied"),
        ));
    }
    if consumer.agent != origin.agent && !policy.allow_cross_agent {
        return Ok(refusal_policy(
            "cross-agent-denied",
            "knowledge policy does not allow cross-agent retrieval",
            policy_decision(false, "cross-agent-denied"),
        ));
    }
    if !policy.allowed_models.is_empty() && !policy.allowed_models.contains(&consumer.model) {
        return Ok(refusal_policy(
            "model-not-allowed",
            format!(
                "consumer model {:?} is not in allowed_models",
                consumer.model
            ),
            policy_decision(false, "model-not-allowed"),
        ));
    }
    if !policy.allowed_agents.is_empty() && !policy.allowed_agents.contains(&consumer.agent) {
        return Ok(refusal_policy(
            "agent-not-allowed",
            format!(
                "consumer agent {:?} is not in allowed_agents",
                consumer.agent
            ),
            policy_decision(false, "agent-not-allowed"),
        ));
    }

    let state = match decompress_context(&checkpoint) {
        Ok(state) => state,
        Err(error) => {
            return Ok(refusal_policy(
                "checkpoint-integrity-failed",
                error.to_string(),
                policy_decision(false, "checkpoint-integrity-failed"),
            ))
        }
    };
    let state_sha = json_sha256(&state);
    let digest_matches = checkpoint
        .get("declared_state_sha256")
        .and_then(Json::as_str)
        .map(|expected| expected.eq_ignore_ascii_case(&state_sha))
        .unwrap_or(false);
    let checkpoint_digest = json_sha256(&checkpoint);

    Ok(jobj([
        ("schema", jstr(CONTEXT_RETRIEVAL_SCHEMA)),
        ("operation", jstr("retrieve")),
        ("task", jstr("context_retrieve")),
        ("ok", jbool(digest_matches)),
        ("refused", jbool(false)),
        ("refusal_reason", Json::Null),
        ("refusal_detail", Json::Null),
        (
            "policy_decision",
            policy_decision(true, "allowed"),
        ),
        (
            "checkpoint_digest",
            jstr(checkpoint_digest),
        ),
        ("declared_state_sha256", jstr(state_sha.clone())),
        ("digest_matches", jbool(digest_matches)),
        ("lossless", jbool(digest_matches)),
        ("declared_state", state.clone()),
        (
            "avoided_recomputation",
            jobj([
                (
                    "verified_theorem_refs",
                    juint(count_array(&state, "verified_theorem_refs")),
                ),
                (
                    "dependency_frontier",
                    juint(count_array(&state, "dependency_frontier")),
                ),
                (
                    "open_obligations",
                    juint(count_array(&state, "open_obligations")),
                ),
                (
                    "assumptions",
                    juint(count_array(&state, "assumptions")),
                ),
                ("established_mathematics_not_reconstructed", jbool(true)),
                ("reconstruction_required", jbool(false)),
            ]),
        ),
        (
            "retrieval_accuracy",
            jobj([
                ("canonical_digest_equality", jbool(digest_matches)),
                ("exact_declared_state_recovered", jbool(digest_matches)),
                (
                    "metric",
                    jstr("1.0 iff recovered canonical declared-state digest equals checkpoint digest"),
                ),
            ]),
        ),
        (
            "limitations",
            jarr([
                jstr("Retrieval verifies checkpoint integrity and policy permission; it does not re-prove the declared theorem references."),
                jstr("Knowledge policy modes align with the repository snapshot policy modes; this prototype enforces the declared policy fields, not an external authentication service."),
            ]),
        ),
    ]))
}

/// Small declared-catalog lookup used for the "retrieve known fact" latency
/// target. It never verifies or upgrades a fact; it returns the declared
/// record verbatim.
pub fn retrieve_fact(request: &Json) -> CResult<Json> {
    obj(request, "fact retrieval request")?;
    let id = str_field(request, "id")?;
    let catalog = array_field(request, "catalog")?;
    let mut found = None;
    for (index, item) in catalog.iter().enumerate() {
        obj(item, "catalog item")?;
        let item_id = item.get("id").and_then(Json::as_str).ok_or_else(|| {
            ConsumerError::new(
                "invalid-request",
                format!("catalog[{index}].id must be a string"),
            )
        })?;
        if item_id == id {
            found = Some(item.clone());
            break;
        }
    }
    Ok(jobj([
        ("schema", jstr(FACT_RETRIEVAL_SCHEMA)),
        ("operation", jstr("retrieve")),
        ("task", jstr("fact")),
        ("ok", jbool(true)),
        ("found", jbool(found.is_some())),
        ("query_id", jstr(id)),
        ("fact", found.unwrap_or(Json::Null)),
        (
            "method",
            jstr("declared-catalog-lookup; returns declared record verbatim"),
        ),
        (
            "limitations",
            jarr([jstr(
                "Fact lookup does not verify or upgrade the evidence status of the catalog record.",
            )]),
        ),
    ]))
}
