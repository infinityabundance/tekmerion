//! Certified canonicalisation and proof-preserving equivalence recognition
//! (T11.118.11).
//!
//! This module extends the existing canonical relational form
//! ([`crate::tools::arith_derive::relational_canonical`]) and the canonical DAG
//! ([`crate::tools::memory_efficiency::dag`]) with typed, certificate-carrying
//! canonical forms for the requested classes:
//!
//! * machine semantics / register names / commuting instructions: deterministic
//!   alpha-renaming of decoded general registers plus schedule normalisation;
//!   the certificate replays the renaming bijection, `normalise_schedule` and
//!   `validate_reordering`, and (for x86) the certified state-transition
//!   fingerprint;
//! * algebraic expressions: an S-expression algebraic AST normalised to sorted
//!   flattened sums/products with identity and double-negation removal; every
//!   step is a declared rewrite rule whose structural side condition is
//!   replayed by the verifier (never hash equality);
//! * weighted sums / products / carries / relational systems and bases: the
//!   existing `CanonicalRelationSet` plus exact canonical linear-equation
//!   renderings and the modular residue identity lowering;
//! * bounds: canonical closed intervals with exact `ExactInt` endpoints;
//! * DSFB obstruction spaces / obligations / certificates / construction
//!   graphs: exact obstruction witnesses replayed with `satisfies` and
//!   `classify_obstruction`, and label-preserving construction-graph
//!   canonicalisation with a replayable node mapping.
//!
//! The sanctioned canonicalisation entries (`fenced_canonicalize_*`, the
//! report and the emit preflight) first pass a sealed knowledge-policy fence
//! built from the repository's `math-state-snapshot-policy.json` and
//! `acceleration-policy.json`.  The fence reuses the existing
//! [`crate::tools::math_state_snapshot::Prohibited`] scanner, refuses a missing
//! or unknown policy, refuses a prohibited target-knowledge token/name in the
//! input, and refuses a knowledge-policy object whose mode/digest is invalid or
//! whose prohibited-knowledge flags are set.  Canonicalisation can therefore
//! never become a retrieval channel for prohibited target knowledge.  The bare
//! `canonicalize_*` functions are pure structural helpers and must be called
//! through a fenced entry in any target-facing path.
//!
//! Scope is honest: the algebraic normal form handles associativity,
//! commutativity, zero/one identities and double negation (not arbitrary
//! distributivity/equality saturation); the construction-graph canonicaliser
//! is label-preserving and deterministic, with isomorphic-input tests and
//! explicit limitations documented on [`canonicalize_graph`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_derive::{
    classify_obstruction, compose_transitions, decode_general_register_operand, find_obstruction,
    normalise_schedule, validate_reordering, Base, BasePoly, CanonicalRelationSet, ExactInt,
    Fraction, LinearForm, ModularCongruence, ObstructionClass, ObstructionContext,
    ObstructionWitness, ProductAccumulator, Quantity, RangeBound, RangeFact, RelationalRelation,
    SymbolTable,
};
use crate::tools::derive::Step;
use crate::tools::math_state_snapshot::{self, Prohibited};
use crate::tools::memory_efficiency::{CanonicalDag, NodeId, NodeKind};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.canonical-equivalence/v1";
pub const TASK: &str = "T11.118.11";
pub const POLICY_REL: &str = "research/sealed/math-state-snapshot-policy.json";
pub const ACCEL_POLICY_REL: &str = "research/sealed/acceleration-policy.json";
pub const ALLOWED_KNOWLEDGE_MODES: [&str; 3] = ["development", "production", "sealed"];

// ---------------------------------------------------------------------------
// Knowledge-policy fence
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyFenceRefusal {
    MissingPolicy(String),
    InvalidPolicy(String),
    UnknownMode(String),
    ModeMismatch { mode: String, expected: String },
    InvalidDigest(String),
    Prohibited { reason: String, detail: String },
}

impl fmt::Display for PolicyFenceRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PolicyFenceRefusal::MissingPolicy(detail) => {
                write!(f, "knowledge policy missing: {detail}")
            }
            PolicyFenceRefusal::InvalidPolicy(detail) => {
                write!(f, "knowledge policy invalid: {detail}")
            }
            PolicyFenceRefusal::UnknownMode(mode) => {
                write!(f, "knowledge policy mode `{mode}` is unknown")
            }
            PolicyFenceRefusal::ModeMismatch { mode, expected } => write!(
                f,
                "knowledge policy mode `{mode}` does not match tier mode `{expected}`"
            ),
            PolicyFenceRefusal::InvalidDigest(detail) => {
                write!(f, "knowledge policy digest invalid: {detail}")
            }
            PolicyFenceRefusal::Prohibited { reason, detail } => {
                write!(f, "prohibited knowledge refused ({reason}): {detail}")
            }
        }
    }
}

impl std::error::Error for PolicyFenceRefusal {}

fn exact_keys(value: &J, keys: &[&str]) -> bool {
    match value {
        J::Obj(members) => {
            members.len() == keys.len()
                && keys
                    .iter()
                    .all(|key| members.iter().any(|(name, _)| name == key))
        }
        _ => false,
    }
}

fn string_list(value: Option<&J>) -> Vec<String> {
    value
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(J::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Sealed knowledge-policy fence reused by every canonicalisation entry.
pub struct KnowledgePolicyFence {
    pub policy_protocol: String,
    pub policy_schema: String,
    pub policy_file_sha256: String,
    pub accel_policy_sha256: String,
    pub tiers: BTreeSet<String>,
    prohibited: Prohibited,
}

impl KnowledgePolicyFence {
    pub fn load(root: &Path) -> Result<Self, PolicyFenceRefusal> {
        let policy_path = root.join(POLICY_REL);
        let policy = math_state_snapshot::load_json_file(&policy_path, "policy-missing")
            .map_err(|error| PolicyFenceRefusal::MissingPolicy(format!("{error:?}")))?;
        let accel_path = root.join(ACCEL_POLICY_REL);
        let accel = math_state_snapshot::load_json_file(&accel_path, "acceleration-policy-missing")
            .map_err(|error| PolicyFenceRefusal::MissingPolicy(format!("{error:?}")))?;
        let policy_raw = fs::read(&policy_path).map_err(|error| {
            PolicyFenceRefusal::MissingPolicy(format!("{}: {error}", policy_path.display()))
        })?;
        let accel_raw = fs::read(&accel_path).map_err(|error| {
            PolicyFenceRefusal::MissingPolicy(format!("{}: {error}", accel_path.display()))
        })?;
        Self::from_documents(
            &policy,
            &accel,
            sha256::hex(&policy_raw),
            sha256::hex(&accel_raw),
        )
    }

    pub fn from_documents(
        policy: &J,
        accel_policy: &J,
        policy_file_sha256: String,
        accel_policy_sha256: String,
    ) -> Result<Self, PolicyFenceRefusal> {
        let protocol = policy
            .get("protocol")
            .and_then(J::as_str)
            .ok_or_else(|| PolicyFenceRefusal::InvalidPolicy("policy protocol missing".into()))?;
        if protocol != "tekmerion-math-state-snapshot-policy" {
            return Err(PolicyFenceRefusal::InvalidPolicy(format!(
                "unexpected policy protocol {protocol:?}"
            )));
        }
        let schema = policy
            .get("schema")
            .and_then(J::as_str)
            .ok_or_else(|| PolicyFenceRefusal::InvalidPolicy("policy schema missing".into()))?;
        if schema != "tekmerion.math-state-snapshot-policy/v1" {
            return Err(PolicyFenceRefusal::InvalidPolicy(format!(
                "unexpected policy schema {schema:?}"
            )));
        }
        let tiers_value = policy
            .get("tier_policy")
            .ok_or_else(|| PolicyFenceRefusal::InvalidPolicy("tier_policy missing".into()))?;
        if !matches!(tiers_value, J::Obj(_)) {
            return Err(PolicyFenceRefusal::InvalidPolicy(
                "tier_policy is not an object".into(),
            ));
        }
        let tiers: BTreeSet<String> =
            ["development", "production", "admitted", "reserve", "sealed"]
                .iter()
                .filter(|name| tiers_value.get(name).is_some())
                .map(|name| (*name).to_string())
                .collect();
        for required in ALLOWED_KNOWLEDGE_MODES {
            if !tiers.contains(required) {
                return Err(PolicyFenceRefusal::InvalidPolicy(format!(
                    "tier_policy lacks required mode `{required}`"
                )));
            }
        }
        let extra = string_list(
            policy
                .get("isolation")
                .and_then(|isolation| isolation.get("extra_prohibited_value_tokens")),
        );
        let prohibited = Prohibited::new(accel_policy, &extra).map_err(|error| {
            PolicyFenceRefusal::InvalidPolicy(format!(
                "prohibited scanner refused: {} {}",
                error.reason, error.detail
            ))
        })?;
        Ok(KnowledgePolicyFence {
            policy_protocol: protocol.to_string(),
            policy_schema: schema.to_string(),
            policy_file_sha256,
            accel_policy_sha256,
            tiers,
            prohibited,
        })
    }

    pub fn policy_file_digest(&self) -> String {
        self.policy_file_sha256.clone()
    }

    /// Validate a knowledge-policy object exactly as the snapshot trust fence
    /// does: exact `{mode, policy_digest}` keys, a known mode, a 64-hex digest,
    /// and no prohibited target-knowledge text.
    pub fn validate_knowledge_policy(&self, value: &J) -> Result<(), PolicyFenceRefusal> {
        if !exact_keys(value, &["mode", "policy_digest"]) {
            return Err(PolicyFenceRefusal::InvalidPolicy(
                "knowledge policy must have exactly mode and policy_digest".into(),
            ));
        }
        let mode = value
            .get("mode")
            .and_then(J::as_str)
            .ok_or_else(|| PolicyFenceRefusal::InvalidPolicy("mode missing".into()))?;
        if !ALLOWED_KNOWLEDGE_MODES.contains(&mode) || !self.tiers.contains(mode) {
            return Err(PolicyFenceRefusal::UnknownMode(mode.to_string()));
        }
        let digest = value
            .get("policy_digest")
            .and_then(J::as_str)
            .ok_or_else(|| PolicyFenceRefusal::InvalidDigest("policy_digest missing".into()))?;
        if !is_hex64(digest) {
            return Err(PolicyFenceRefusal::InvalidDigest(
                "policy_digest must be 64 lowercase hex characters".into(),
            ));
        }
        self.prohibited
            .check_object(value, "knowledge-policy", true)
            .map_err(|error| PolicyFenceRefusal::Prohibited {
                reason: error.reason,
                detail: error.detail,
            })
    }

    /// Construct a valid knowledge-policy object for a requested mode using the
    /// policy-file digest, then validate it through the same fence.
    pub fn policy_object_for_mode(&self, mode: &str) -> Result<J, PolicyFenceRefusal> {
        if !ALLOWED_KNOWLEDGE_MODES.contains(&mode) {
            return Err(PolicyFenceRefusal::UnknownMode(mode.to_string()));
        }
        let policy = J::obj([
            ("mode", J::str(mode)),
            ("policy_digest", J::str(self.policy_file_digest())),
        ]);
        self.validate_knowledge_policy(&policy)?;
        Ok(policy)
    }

    /// Fence a canonicalisation input object: forbidden flags and prohibited
    /// development/target knowledge are refused before any canonical rewrite.
    pub fn check_input(&self, value: &J, context: &str) -> Result<(), PolicyFenceRefusal> {
        if let Some(members) = value.as_obj() {
            for (key, flag) in members {
                if matches!(
                    key.as_str(),
                    "target_specific_knowledge"
                        | "prohibited_knowledge_included"
                        | "development_session_deletion"
                ) && flag.as_bool() == Some(true)
                {
                    return Err(PolicyFenceRefusal::Prohibited {
                        reason: "prohibited-creation-flag".to_string(),
                        detail: format!("{key} in {context}"),
                    });
                }
            }
        }
        self.prohibited
            .check_object(value, context, false)
            .map_err(|error| PolicyFenceRefusal::Prohibited {
                reason: error.reason,
                detail: error.detail,
            })
    }

    pub fn check_text(
        &self,
        text: &str,
        context: &str,
        provenance: bool,
    ) -> Result<(), PolicyFenceRefusal> {
        self.prohibited
            .check_text(text, context, provenance)
            .map_err(|error| PolicyFenceRefusal::Prohibited {
                reason: error.reason,
                detail: error.detail,
            })
    }
}

// ---------------------------------------------------------------------------
// Canonicalisation refusal
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanonicalisationRefusal {
    Policy(PolicyFenceRefusal),
    InvalidInput(String),
    UnsupportedSemantics(String),
    Schedule(String),
    Reordering(String),
    Transition(String),
    Relation(String),
    CertificateMismatch(String),
    SemanticMismatch { detail: String },
}

impl fmt::Display for CanonicalisationRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CanonicalisationRefusal::Policy(error) => write!(f, "policy fence refused: {error}"),
            CanonicalisationRefusal::InvalidInput(detail) => {
                write!(f, "invalid canonicalisation input: {detail}")
            }
            CanonicalisationRefusal::UnsupportedSemantics(detail) => {
                write!(f, "unsupported semantics: {detail}")
            }
            CanonicalisationRefusal::Schedule(detail) => {
                write!(f, "schedule canonicalisation refused: {detail}")
            }
            CanonicalisationRefusal::Reordering(detail) => {
                write!(f, "reordering certificate refused: {detail}")
            }
            CanonicalisationRefusal::Transition(detail) => {
                write!(f, "transition certificate refused: {detail}")
            }
            CanonicalisationRefusal::Relation(detail) => {
                write!(f, "relational canonicalisation refused: {detail}")
            }
            CanonicalisationRefusal::CertificateMismatch(detail) => {
                write!(f, "rewrite certificate mismatch: {detail}")
            }
            CanonicalisationRefusal::SemanticMismatch { detail } => {
                write!(f, "semantic equivalence check failed: {detail}")
            }
        }
    }
}

impl std::error::Error for CanonicalisationRefusal {}

impl From<PolicyFenceRefusal> for CanonicalisationRefusal {
    fn from(value: PolicyFenceRefusal) -> Self {
        CanonicalisationRefusal::Policy(value)
    }
}

// ---------------------------------------------------------------------------
// Machine semantics / register names / commuting instructions
// ---------------------------------------------------------------------------

/// The register spelling width tag preserved by alpha-renaming.  Renaming a
/// register never conflates different machine widths.
fn register_width_tag(raw: &str, canonical: &str, arch: &str) -> String {
    let token = raw.trim().trim_start_matches('%').to_ascii_lowercase();
    let is_arm = arch.starts_with("arm");
    if is_arm {
        if token.starts_with('w') {
            "w32".to_string()
        } else {
            "x64".to_string()
        }
    } else {
        match token.as_str() {
            "rax" | "rbx" | "rcx" | "rdx" | "rsi" | "rdi" | "rbp" | "rsp" => "64".to_string(),
            "eax" | "ebx" | "ecx" | "edx" | "esi" | "edi" | "ebp" | "esp" => "32".to_string(),
            "ax" | "bx" | "cx" | "dx" | "si" | "di" | "bp" | "sp" => "16".to_string(),
            "al" | "bl" | "cl" | "dl" | "sil" | "dil" | "bpl" | "spl" => "8l".to_string(),
            "ah" | "bh" | "ch" | "dh" => "8h".to_string(),
            _ => {
                if token.starts_with(&canonical) {
                    match token[canonical.len()..].to_string().as_str() {
                        "" => "64".to_string(),
                        "d" => "32".to_string(),
                        "w" => "16".to_string(),
                        "b" => "8l".to_string(),
                        _ => "raw".to_string(),
                    }
                } else {
                    "raw".to_string()
                }
            }
        }
    }
}

fn rewrite_register_tokens(
    text: &str,
    arch: &str,
    aliases: &mut BTreeMap<String, String>,
    rev: &mut BTreeMap<String, String>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    let flush = |token: &mut String,
                 out: &mut String,
                 aliases: &mut BTreeMap<String, String>,
                 rev: &mut BTreeMap<String, String>| {
        if token.is_empty() {
            return;
        }
        let lower = token.to_ascii_lowercase();
        let decoded = decode_general_register_operand(&lower)
            .filter(|_| !matches!(lower.as_str(), "x86" | "arm"));
        if let Some(canonical) = decoded {
            let tag = register_width_tag(&lower, &canonical, arch);
            let key = format!("{canonical}:{tag}");
            let next_alias = format!("reg{}", aliases.len());
            let alias = aliases.entry(key).or_insert(next_alias).clone();
            rev.entry(alias.clone()).or_insert_with(|| lower.clone());
            out.push_str(&alias);
            out.push_str(&format!("_{tag}"));
        } else {
            out.push_str(token);
        }
        token.clear();
    };
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            token.push(ch);
        } else {
            flush(&mut token, &mut out, aliases, rev);
            out.push(ch);
        }
    }
    flush(&mut token, &mut out, aliases, rev);
    out
}

fn alpha_rename_steps(steps: &[Step], arch: &str) -> (Vec<Step>, BTreeMap<String, String>) {
    let mut aliases: BTreeMap<String, String> = BTreeMap::new();
    let mut rev: BTreeMap<String, String> = BTreeMap::new();
    let mut out = Vec::with_capacity(steps.len());
    for step in steps {
        let operands: Vec<String> = step
            .operands
            .iter()
            .map(|operand| rewrite_register_tokens(operand, arch, &mut aliases, &mut rev))
            .collect();
        let raw_canonical = format!(
            "{} {}",
            step.mnemonic.trim().to_ascii_lowercase(),
            operands.join(",")
        );
        let mut renamed = step.clone();
        renamed.index = out.len();
        renamed.operands = operands;
        renamed.mnemonic = step.mnemonic.trim().to_ascii_lowercase();
        renamed.raw = raw_canonical;
        // Input-specific instruction addresses are not part of the canonical
        // machine form; keeping them would break equivalence across identical
        // instruction sequences placed at different addresses.
        renamed.address = 0;
        out.push(renamed);
    }
    (out, rev)
}

/// The declared machine/register/schedule rewrite certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionRewriteCertificate {
    pub arch: String,
    pub original_steps: Vec<Step>,
    pub renamed_steps: Vec<Step>,
    pub canonical_steps: Vec<Step>,
    /// canonical alias -> original register spelling (lower-case); the
    /// renaming is a bijection on distinct architectural registers.
    pub register_bijection: BTreeMap<String, String>,
    pub register_aliases_used: BTreeMap<String, String>,
    pub schedule_reordered: bool,
    pub schedule_obligations: Vec<String>,
    pub transition_sha256: Option<String>,
    pub transition_render: Option<String>,
}

impl InstructionRewriteCertificate {
    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        // Replay the schedule normalisation on the original decoded steps
        // (which carry real architectural registers), validate the reordering,
        // then replay the alpha-renaming on the normalised sequence.  The
        // normalisation must precede alpha-renaming so that equivalent inputs
        // with differently named registers reach the same canonical order.
        let normalised = normalise_schedule(&self.arch, &self.original_steps)
            .map_err(|error| CanonicalisationRefusal::Schedule(error.to_string()))?;
        validate_reordering(&self.arch, &self.original_steps, &normalised.steps)
            .map_err(|error| CanonicalisationRefusal::Reordering(error.to_string()))?;
        if normalised.reordered != self.schedule_reordered {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "schedule reordered flag disagrees with the certificate".into(),
            ));
        }
        let mut obligations: Vec<String> = normalised
            .obligations
            .iter()
            .map(ToString::to_string)
            .collect();
        obligations.sort();
        obligations.dedup();
        if obligations != self.schedule_obligations {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "schedule obligations disagree with the certificate".into(),
            ));
        }
        let (renamed, rev) = alpha_rename_steps(&normalised.steps, &self.arch);
        if renamed != self.renamed_steps {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "alpha-renaming replay disagrees with the certificate".into(),
            ));
        }
        if renamed != self.canonical_steps {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "canonical steps disagree with alpha-renaming replay".into(),
            ));
        }
        if rev != self.register_bijection {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "register bijection replay disagrees with the certificate".into(),
            ));
        }
        if self.arch.starts_with("x86") {
            let certificate = compose_transitions(&self.arch, &normalised.steps)
                .map_err(|error| CanonicalisationRefusal::Transition(error.to_string()))?;
            let render = certificate.render();
            let digest = sha256::hex(render.as_bytes());
            if self.transition_render.as_deref() != Some(render.as_str())
                || self.transition_sha256.as_deref() != Some(digest.as_str())
            {
                return Err(CanonicalisationRefusal::CertificateMismatch(
                    "transition certificate replay disagrees with the certificate".into(),
                ));
            }
        } else if self.transition_sha256.is_some() {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "non-x86 instruction form must not claim a state-transition certificate".into(),
            ));
        }
        Ok(())
    }
}

/// Canonical machine-instruction form with its replayable rewrite certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalInstructionForm {
    pub arch: String,
    pub canonical_steps: Vec<Step>,
    pub certificate: InstructionRewriteCertificate,
    pub render: String,
    pub fingerprint: String,
}

impl CanonicalInstructionForm {
    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        self.certificate.validate()?;
        if self.certificate.canonical_steps != self.canonical_steps {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "canonical steps differ from the certificate".into(),
            ));
        }
        let recomputed_render = render_steps(&self.canonical_steps);
        if recomputed_render != self.render {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "canonical instruction render differs from the certificate".into(),
            ));
        }
        Ok(())
    }

    /// Validate this form against a fresh decoded slice.
    pub fn validate_against(
        &self,
        arch: &str,
        steps: &[Step],
    ) -> Result<(), CanonicalisationRefusal> {
        let other = canonicalize_instructions(arch, steps)?;
        if other.fingerprint != self.fingerprint || other.render != self.render {
            return Err(CanonicalisationRefusal::SemanticMismatch {
                detail: "canonical instruction forms differ".into(),
            });
        }
        if other.canonical_steps != self.canonical_steps {
            return Err(CanonicalisationRefusal::SemanticMismatch {
                detail: "canonical instruction sequences differ".into(),
            });
        }
        Ok(())
    }
}

fn render_steps(steps: &[Step]) -> String {
    let mut out = String::new();
    for step in steps {
        out.push_str(&format!(
            "{} {}\n",
            step.mnemonic.trim().to_ascii_lowercase(),
            step.operands
                .iter()
                .map(|operand| operand.trim().to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    out
}

fn normalise_arch(arch: &str) -> String {
    match arch.trim().to_ascii_lowercase().as_str() {
        "x86_64" | "x86-64" | "x86" => "x86".to_string(),
        "arm64" | "aarch64" | "arm" => "arm".to_string(),
        other => other.to_string(),
    }
}

pub fn canonicalize_instructions(
    arch: &str,
    steps: &[Step],
) -> Result<CanonicalInstructionForm, CanonicalisationRefusal> {
    if steps.is_empty() {
        return Err(CanonicalisationRefusal::InvalidInput(
            "instruction slice is empty".into(),
        ));
    }
    let arch = normalise_arch(arch);
    if arch != "x86" && arch != "arm" {
        return Err(CanonicalisationRefusal::UnsupportedSemantics(format!(
            "unsupported instruction architecture `{arch}`"
        )));
    }
    // Normalise the schedule on the original decoded steps (real register
    // names) before alpha-renaming, so register-renamed equivalents sort into
    // the same order and receive the same canonical aliases.
    let normalised = normalise_schedule(&arch, steps).map_err(|error| {
        let obligations: Vec<String> = error.obligations.iter().map(ToString::to_string).collect();
        CanonicalisationRefusal::Schedule(obligations.join("; "))
    })?;
    let mut obligations: Vec<String> = normalised
        .obligations
        .iter()
        .map(ToString::to_string)
        .collect();
    obligations.sort();
    obligations.dedup();
    validate_reordering(&arch, steps, &normalised.steps)
        .map_err(|error| CanonicalisationRefusal::Reordering(error.to_string()))?;
    let (transition_sha256, transition_render) = if arch == "x86" {
        let certificate = compose_transitions(&arch, &normalised.steps)
            .map_err(|error| CanonicalisationRefusal::Transition(error.to_string()))?;
        let render = certificate.render();
        let digest = sha256::hex(render.as_bytes());
        (Some(digest), Some(render))
    } else {
        (None, None)
    };
    let (canonical_steps, rev) = alpha_rename_steps(&normalised.steps, &arch);
    let aliases: BTreeMap<String, String> = rev
        .iter()
        .map(|(alias, original)| (alias.clone(), original.clone()))
        .collect();
    let render = render_steps(&canonical_steps);
    let fingerprint = sha256::hex(render.as_bytes());
    let certificate = InstructionRewriteCertificate {
        arch: arch.clone(),
        original_steps: steps.to_vec(),
        renamed_steps: canonical_steps.clone(),
        canonical_steps: canonical_steps.clone(),
        register_bijection: rev,
        register_aliases_used: aliases,
        schedule_reordered: normalised.reordered,
        schedule_obligations: obligations,
        transition_sha256,
        transition_render,
    };
    let form = CanonicalInstructionForm {
        arch,
        canonical_steps,
        certificate,
        render,
        fingerprint,
    };
    form.validate()?;
    Ok(form)
}

// ---------------------------------------------------------------------------
// Algebraic expressions (certified rewrite steps)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlgebraicTerm {
    Const(String),
    Var(String),
    Add(Vec<AlgebraicTerm>),
    Mul(Vec<AlgebraicTerm>),
    Neg(Box<AlgebraicTerm>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlgebraicRule {
    FlattenAdd,
    FlattenMul,
    SortAdd,
    SortMul,
    AddZero,
    MulOne,
    NegNeg,
}

impl AlgebraicRule {
    pub fn token(self) -> &'static str {
        match self {
            AlgebraicRule::FlattenAdd => "flatten-add",
            AlgebraicRule::FlattenMul => "flatten-mul",
            AlgebraicRule::SortAdd => "sort-add",
            AlgebraicRule::SortMul => "sort-mul",
            AlgebraicRule::AddZero => "add-zero",
            AlgebraicRule::MulOne => "mul-one",
            AlgebraicRule::NegNeg => "neg-neg",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlgebraicRewriteStep {
    pub path: Vec<usize>,
    pub rule: AlgebraicRule,
    pub before: AlgebraicTerm,
    pub after: AlgebraicTerm,
    pub permutation: Option<Vec<usize>>,
}

impl AlgebraicTerm {
    pub fn render(&self) -> String {
        match self {
            AlgebraicTerm::Const(text) => text.clone(),
            AlgebraicTerm::Var(name) => name.clone(),
            AlgebraicTerm::Add(terms) => {
                format!(
                    "(+ {})",
                    terms
                        .iter()
                        .map(AlgebraicTerm::render)
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            }
            AlgebraicTerm::Mul(terms) => {
                format!(
                    "(* {})",
                    terms
                        .iter()
                        .map(AlgebraicTerm::render)
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            }
            AlgebraicTerm::Neg(term) => format!("(- {})", term.render()),
        }
    }

    fn flatten(&self, is_add: bool) -> AlgebraicTerm {
        match self {
            AlgebraicTerm::Add(children) if is_add => {
                let mut flat = Vec::new();
                for child in children {
                    match child.flatten(true) {
                        AlgebraicTerm::Add(inner) => flat.extend(inner),
                        other => flat.push(other),
                    }
                }
                AlgebraicTerm::Add(flat)
            }
            AlgebraicTerm::Mul(children) if !is_add => {
                let mut flat = Vec::new();
                for child in children {
                    match child.flatten(false) {
                        AlgebraicTerm::Mul(inner) => flat.extend(inner),
                        other => flat.push(other),
                    }
                }
                AlgebraicTerm::Mul(flat)
            }
            other => other.clone(),
        }
    }

    fn sorted(&self, is_add: bool) -> (AlgebraicTerm, Option<Vec<usize>>) {
        match self {
            AlgebraicTerm::Add(children) if is_add => {
                let mut indexed: Vec<(usize, AlgebraicTerm)> =
                    children.iter().cloned().enumerate().collect();
                indexed.sort_by(|(_, a), (_, b)| a.render().cmp(&b.render()));
                let perm: Vec<usize> = indexed.iter().map(|(idx, _)| *idx).collect();
                let sorted: Vec<AlgebraicTerm> = indexed.into_iter().map(|(_, t)| t).collect();
                let changed = perm.iter().enumerate().any(|(i, p)| i != *p);
                (AlgebraicTerm::Add(sorted), changed.then_some(perm))
            }
            AlgebraicTerm::Mul(children) if !is_add => {
                let mut indexed: Vec<(usize, AlgebraicTerm)> =
                    children.iter().cloned().enumerate().collect();
                indexed.sort_by(|(_, a), (_, b)| a.render().cmp(&b.render()));
                let perm: Vec<usize> = indexed.iter().map(|(idx, _)| *idx).collect();
                let sorted: Vec<AlgebraicTerm> = indexed.into_iter().map(|(_, t)| t).collect();
                let changed = perm.iter().enumerate().any(|(i, p)| i != *p);
                (AlgebraicTerm::Mul(sorted), changed.then_some(perm))
            }
            other => (other.clone(), None),
        }
    }

    fn parse_atom(text: &str) -> Result<AlgebraicTerm, CanonicalisationRefusal> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(CanonicalisationRefusal::InvalidInput(
                "empty algebraic atom".into(),
            ));
        }
        if trimmed
            .trim_start_matches('-')
            .chars()
            .all(|ch| ch.is_ascii_digit())
            && !trimmed.trim_start_matches('-').is_empty()
        {
            let value = ExactInt::from_decimal(trimmed).ok_or_else(|| {
                CanonicalisationRefusal::InvalidInput(format!(
                    "invalid integer literal `{trimmed}`"
                ))
            })?;
            return Ok(AlgebraicTerm::Const(value.to_string()));
        }
        if trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
            && !trimmed.chars().next().unwrap().is_ascii_digit()
        {
            return Ok(AlgebraicTerm::Var(trimmed.to_string()));
        }
        Err(CanonicalisationRefusal::InvalidInput(format!(
            "unsupported algebraic atom `{trimmed}`"
        )))
    }
}

fn parse_sexpr(text: &str) -> Result<AlgebraicTerm, CanonicalisationRefusal> {
    fn parse_one(bytes: &[u8], pos: &mut usize) -> Result<AlgebraicTerm, CanonicalisationRefusal> {
        while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
        if *pos >= bytes.len() {
            return Err(CanonicalisationRefusal::InvalidInput(
                "unexpected end of algebraic expression".into(),
            ));
        }
        if bytes[*pos] == b'(' {
            *pos += 1;
            let start = *pos;
            while *pos < bytes.len() && !bytes[*pos].is_ascii_whitespace() && bytes[*pos] != b')' {
                *pos += 1;
            }
            let op = std::str::from_utf8(&bytes[start..*pos])
                .map_err(|_| CanonicalisationRefusal::InvalidInput("non-utf8 operator".into()))?;
            let mut args = Vec::new();
            loop {
                while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
                    *pos += 1;
                }
                if *pos >= bytes.len() {
                    return Err(CanonicalisationRefusal::InvalidInput(
                        "unclosed algebraic expression".into(),
                    ));
                }
                if bytes[*pos] == b')' {
                    *pos += 1;
                    break;
                }
                args.push(parse_one(bytes, pos)?);
            }
            let term = match op {
                "+" | "add" => {
                    if args.is_empty() {
                        return Err(CanonicalisationRefusal::InvalidInput(
                            "add requires at least one argument".into(),
                        ));
                    }
                    AlgebraicTerm::Add(args)
                }
                "*" | "mul" => {
                    if args.is_empty() {
                        return Err(CanonicalisationRefusal::InvalidInput(
                            "mul requires at least one argument".into(),
                        ));
                    }
                    AlgebraicTerm::Mul(args)
                }
                "-" | "neg" => {
                    if args.len() != 1 {
                        return Err(CanonicalisationRefusal::InvalidInput(
                            "neg requires exactly one argument".into(),
                        ));
                    }
                    AlgebraicTerm::Neg(Box::new(args.pop().unwrap()))
                }
                other => {
                    return Err(CanonicalisationRefusal::InvalidInput(format!(
                        "unknown algebraic operator `{other}`"
                    )))
                }
            };
            Ok(term)
        } else {
            let start = *pos;
            while *pos < bytes.len()
                && !bytes[*pos].is_ascii_whitespace()
                && bytes[*pos] != b')'
                && bytes[*pos] != b'('
            {
                *pos += 1;
            }
            let atom = std::str::from_utf8(&bytes[start..*pos])
                .map_err(|_| CanonicalisationRefusal::InvalidInput("non-utf8 atom".into()))?;
            AlgebraicTerm::parse_atom(atom)
        }
    }
    let mut pos = 0usize;
    let term = parse_one(text.as_bytes(), &mut pos)?;
    while pos < text.len() && text.as_bytes()[pos].is_ascii_whitespace() {
        pos += 1;
    }
    if pos != text.len() {
        return Err(CanonicalisationRefusal::InvalidInput(
            "trailing data after algebraic expression".into(),
        ));
    }
    Ok(term)
}

fn subterm_mut<'a>(term: &'a mut AlgebraicTerm, path: &[usize]) -> Option<&'a mut AlgebraicTerm> {
    let mut current = term;
    for &index in path {
        match current {
            AlgebraicTerm::Add(children) | AlgebraicTerm::Mul(children) => {
                current = children.get_mut(index)?
            }
            AlgebraicTerm::Neg(child) if index == 0 => current = child,
            _ => return None,
        }
    }
    Some(current)
}

fn flatten_add_children(children: &[AlgebraicTerm]) -> Vec<AlgebraicTerm> {
    let mut flat = Vec::new();
    for child in children {
        match child.flatten(true) {
            AlgebraicTerm::Add(inner) => flat.extend(inner),
            other => flat.push(other),
        }
    }
    flat
}

fn flatten_mul_children(children: &[AlgebraicTerm]) -> Vec<AlgebraicTerm> {
    let mut flat = Vec::new();
    for child in children {
        match child.flatten(false) {
            AlgebraicTerm::Mul(inner) => flat.extend(inner),
            other => flat.push(other),
        }
    }
    flat
}

fn check_algebraic_rule(step: &AlgebraicRewriteStep) -> Result<(), CanonicalisationRefusal> {
    let fail = |detail: &str| {
        Err(CanonicalisationRefusal::CertificateMismatch(
            detail.to_string(),
        ))
    };
    match step.rule {
        AlgebraicRule::FlattenAdd => match (&step.before, &step.after) {
            (AlgebraicTerm::Add(children), AlgebraicTerm::Add(flat))
                if flatten_add_children(children) == *flat =>
            {
                Ok(())
            }
            _ => fail("flatten-add certificate does not match flattened sum"),
        },
        AlgebraicRule::FlattenMul => match (&step.before, &step.after) {
            (AlgebraicTerm::Mul(children), AlgebraicTerm::Mul(flat))
                if flatten_mul_children(children) == *flat =>
            {
                Ok(())
            }
            _ => fail("flatten-mul certificate does not match flattened product"),
        },
        AlgebraicRule::SortAdd | AlgebraicRule::SortMul => {
            let is_add = step.rule == AlgebraicRule::SortAdd;
            let (before_children, after_children) = match (&step.before, &step.after) {
                (AlgebraicTerm::Add(a), AlgebraicTerm::Add(b)) if is_add => (a, b),
                (AlgebraicTerm::Mul(a), AlgebraicTerm::Mul(b)) if !is_add => (a, b),
                _ => return fail("sort certificate has the wrong operator"),
            };
            if before_children.len() != after_children.len() {
                return fail("sort certificate arity mismatch");
            }
            let Some(perm) = &step.permutation else {
                return fail("sort certificate is missing its permutation witness");
            };
            let mut seen = vec![false; before_children.len()];
            if perm.len() != before_children.len() {
                return fail("sort permutation length mismatch");
            }
            for (index, &source) in perm.iter().enumerate() {
                if source >= before_children.len() || seen[source] {
                    return fail("sort permutation is not a permutation");
                }
                seen[source] = true;
                if after_children[index] != before_children[source] {
                    return fail("sort permutation does not reproduce the output");
                }
            }
            // The destination must be in the canonical render order.
            let (expected, _) = step.before.sorted(is_add);
            if expected != step.after {
                return fail("sort output is not in canonical order");
            }
            Ok(())
        }
        AlgebraicRule::AddZero => match (&step.before, &step.after) {
            (AlgebraicTerm::Add(children), after) => {
                let mut remaining: Vec<AlgebraicTerm> = children
                    .iter()
                    .filter(|child| !matches!(child, AlgebraicTerm::Const(c) if c == "0"))
                    .cloned()
                    .collect();
                let expected = match remaining.len() {
                    0 => AlgebraicTerm::Const("0".to_string()),
                    1 => remaining.remove(0),
                    _ => AlgebraicTerm::Add(remaining),
                };
                if &expected == after {
                    Ok(())
                } else {
                    fail("add-zero certificate does not remove exactly zero terms")
                }
            }
            _ => fail("add-zero certificate requires an Add node"),
        },
        AlgebraicRule::MulOne => match (&step.before, &step.after) {
            (AlgebraicTerm::Mul(children), after) => {
                let mut remaining: Vec<AlgebraicTerm> = children
                    .iter()
                    .filter(|child| !matches!(child, AlgebraicTerm::Const(c) if c == "1"))
                    .cloned()
                    .collect();
                let expected = match remaining.len() {
                    0 => AlgebraicTerm::Const("1".to_string()),
                    1 => remaining.remove(0),
                    _ => AlgebraicTerm::Mul(remaining),
                };
                if &expected == after {
                    Ok(())
                } else {
                    fail("mul-one certificate does not remove exactly one terms")
                }
            }
            _ => fail("mul-one certificate requires a Mul node"),
        },
        AlgebraicRule::NegNeg => match (&step.before, &step.after) {
            (AlgebraicTerm::Neg(outer), after) => match outer.as_ref() {
                AlgebraicTerm::Neg(inner) if inner.as_ref() == after => Ok(()),
                _ => fail("neg-neg certificate does not match double negation"),
            },
            _ => fail("neg-neg certificate requires a Neg node"),
        },
    }
}

fn canonicalize_term_in_place(
    term: &mut AlgebraicTerm,
    path: &mut Vec<usize>,
    steps: &mut Vec<AlgebraicRewriteStep>,
) {
    // First canonicalise children in place.
    let child_count = match term {
        AlgebraicTerm::Add(children) | AlgebraicTerm::Mul(children) => children.len(),
        AlgebraicTerm::Neg(_) => 1,
        _ => 0,
    };
    for index in 0..child_count {
        path.push(index);
        match term {
            AlgebraicTerm::Add(children) | AlgebraicTerm::Mul(children) => {
                canonicalize_term_in_place(&mut children[index], path, steps);
            }
            AlgebraicTerm::Neg(child) => {
                canonicalize_term_in_place(child, path, steps);
            }
            _ => {}
        }
        path.pop();
    }
    loop {
        let is_add = matches!(term, AlgebraicTerm::Add(_));
        let is_mul = matches!(term, AlgebraicTerm::Mul(_));
        if is_add {
            let before = term.clone();
            let flattened = before.flatten(true);
            if flattened != before {
                *term = flattened.clone();
                steps.push(AlgebraicRewriteStep {
                    path: path.clone(),
                    rule: AlgebraicRule::FlattenAdd,
                    before,
                    after: flattened,
                    permutation: None,
                });
                continue;
            }
            let before = term.clone();
            if let AlgebraicTerm::Add(children) = &before {
                let has_zero = children
                    .iter()
                    .any(|child| matches!(child, AlgebraicTerm::Const(c) if c == "0"));
                if has_zero {
                    let mut remaining: Vec<AlgebraicTerm> = children
                        .iter()
                        .filter(|child| !matches!(child, AlgebraicTerm::Const(c) if c == "0"))
                        .cloned()
                        .collect();
                    let after = match remaining.len() {
                        0 => AlgebraicTerm::Const("0".to_string()),
                        1 => remaining.remove(0),
                        _ => AlgebraicTerm::Add(remaining),
                    };
                    *term = after.clone();
                    steps.push(AlgebraicRewriteStep {
                        path: path.clone(),
                        rule: AlgebraicRule::AddZero,
                        before,
                        after,
                        permutation: None,
                    });
                    continue;
                }
            }
            let before = term.clone();
            let (sorted, perm) = before.sorted(true);
            if let Some(perm) = perm {
                *term = sorted.clone();
                steps.push(AlgebraicRewriteStep {
                    path: path.clone(),
                    rule: AlgebraicRule::SortAdd,
                    before,
                    after: sorted,
                    permutation: Some(perm),
                });
                continue;
            }
            break;
        } else if is_mul {
            let before = term.clone();
            let flattened = before.flatten(false);
            if flattened != before {
                *term = flattened.clone();
                steps.push(AlgebraicRewriteStep {
                    path: path.clone(),
                    rule: AlgebraicRule::FlattenMul,
                    before,
                    after: flattened,
                    permutation: None,
                });
                continue;
            }
            let before = term.clone();
            if let AlgebraicTerm::Mul(children) = &before {
                let has_one = children
                    .iter()
                    .any(|child| matches!(child, AlgebraicTerm::Const(c) if c == "1"));
                if has_one {
                    let mut remaining: Vec<AlgebraicTerm> = children
                        .iter()
                        .filter(|child| !matches!(child, AlgebraicTerm::Const(c) if c == "1"))
                        .cloned()
                        .collect();
                    let after = match remaining.len() {
                        0 => AlgebraicTerm::Const("1".to_string()),
                        1 => remaining.remove(0),
                        _ => AlgebraicTerm::Mul(remaining),
                    };
                    *term = after.clone();
                    steps.push(AlgebraicRewriteStep {
                        path: path.clone(),
                        rule: AlgebraicRule::MulOne,
                        before,
                        after,
                        permutation: None,
                    });
                    continue;
                }
            }
            let before = term.clone();
            let (sorted, perm) = before.sorted(false);
            if let Some(perm) = perm {
                *term = sorted.clone();
                steps.push(AlgebraicRewriteStep {
                    path: path.clone(),
                    rule: AlgebraicRule::SortMul,
                    before,
                    after: sorted,
                    permutation: Some(perm),
                });
                continue;
            }
            break;
        } else if matches!(term, AlgebraicTerm::Neg(child) if matches!(child.as_ref(), AlgebraicTerm::Neg(_)))
        {
            let before = term.clone();
            let after = match term {
                AlgebraicTerm::Neg(child) => match child.as_ref() {
                    AlgebraicTerm::Neg(inner) => (**inner).clone(),
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            };
            *term = after.clone();
            steps.push(AlgebraicRewriteStep {
                path: path.clone(),
                rule: AlgebraicRule::NegNeg,
                before,
                after,
                permutation: None,
            });
            continue;
        } else {
            break;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlgebraicCertificate {
    pub input: AlgebraicTerm,
    pub output: AlgebraicTerm,
    pub steps: Vec<AlgebraicRewriteStep>,
}

impl AlgebraicCertificate {
    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        let mut current = self.input.clone();
        for (index, step) in self.steps.iter().enumerate() {
            let Some(subterm) = subterm_mut(&mut current, &step.path) else {
                return Err(CanonicalisationRefusal::CertificateMismatch(format!(
                    "rewrite step {index} path does not exist"
                )));
            };
            if subterm != &step.before {
                return Err(CanonicalisationRefusal::CertificateMismatch(format!(
                    "rewrite step {index} input subterm does not match"
                )));
            }
            check_algebraic_rule(step)?;
            *subterm = step.after.clone();
        }
        if current != self.output {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "rewrite certificate output does not match replayed term".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedAlgebraicForm {
    pub canonical: AlgebraicTerm,
    pub certificate: AlgebraicCertificate,
    pub render: String,
    pub fingerprint: String,
}

impl CertifiedAlgebraicForm {
    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        self.certificate.validate()?;
        // Replay from the original input using the same deterministic pass.
        let mut output = self.certificate.input.clone();
        let mut path = Vec::new();
        let mut replay_steps = Vec::new();
        canonicalize_term_in_place(&mut output, &mut path, &mut replay_steps);
        if output != self.certificate.output || output != self.canonical {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "deterministic algebraic normalisation disagrees with the certificate".into(),
            ));
        }
        if self.render != output.render()
            || self.fingerprint != sha256::hex(output.render().as_bytes())
        {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "algebraic render/fingerprint differs from the canonical term".into(),
            ));
        }
        Ok(())
    }

    pub fn validate_against(&self, input: &str) -> Result<(), CanonicalisationRefusal> {
        let other = canonicalize_algebraic(input)?;
        if other.fingerprint != self.fingerprint || other.render != self.render {
            return Err(CanonicalisationRefusal::SemanticMismatch {
                detail: "algebraic canonical forms differ".into(),
            });
        }
        Ok(())
    }
}

/// Policy-fenced entry for machine canonicalisation: validates the supplied
/// knowledge-policy object and refuses prohibited target-knowledge tokens
/// before any rewrite.
pub fn fenced_canonicalize_instructions(
    fence: &KnowledgePolicyFence,
    policy: &J,
    arch: &str,
    steps: &[Step],
) -> Result<CanonicalInstructionForm, CanonicalisationRefusal> {
    fence.validate_knowledge_policy(policy)?;
    let mut text = render_steps(steps);
    for step in steps {
        text.push_str(&format!(" {} {}\n", step.mnemonic, step.raw));
    }
    fence.check_text(&text, "machine canonicalisation input", false)?;
    canonicalize_instructions(arch, steps)
}

/// Policy-fenced entry for algebraic canonicalisation.
pub fn fenced_canonicalize_algebraic(
    fence: &KnowledgePolicyFence,
    policy: &J,
    input: &str,
) -> Result<CertifiedAlgebraicForm, CanonicalisationRefusal> {
    fence.validate_knowledge_policy(policy)?;
    fence.check_text(input, "algebraic canonicalisation input", false)?;
    canonicalize_algebraic(input)
}

pub fn canonicalize_algebraic(
    input: &str,
) -> Result<CertifiedAlgebraicForm, CanonicalisationRefusal> {
    let term = parse_sexpr(input)?;
    let mut canonical = term.clone();
    let mut path = Vec::new();
    let mut steps = Vec::new();
    canonicalize_term_in_place(&mut canonical, &mut path, &mut steps);
    let render = canonical.render();
    let fingerprint = sha256::hex(render.as_bytes());
    let certificate = AlgebraicCertificate {
        input: term,
        output: canonical.clone(),
        steps,
    };
    let form = CertifiedAlgebraicForm {
        canonical,
        certificate,
        render,
        fingerprint,
    };
    form.validate()?;
    Ok(form)
}

// ---------------------------------------------------------------------------
// Weighted sums / products / carries / relational systems and residues
// ---------------------------------------------------------------------------

fn render_fraction(value: &Fraction) -> String {
    if value.denominator() == &ExactInt::one() {
        value.numerator().to_string()
    } else {
        format!("{}/{}", value.numerator(), value.denominator())
    }
}

pub fn render_canonical_linear_form(form: &LinearForm) -> String {
    let mut parts = Vec::new();
    for atom in form.atoms() {
        let coeff = form.coefficient(atom);
        parts.push(format!("{}*{atom}", render_fraction(&coeff)));
    }
    let constant = form.constant();
    if !constant.is_zero() {
        parts.push(format!("const={}", render_fraction(constant)));
    }
    if parts.is_empty() {
        "0".to_string()
    } else {
        parts.join(" + ")
    }
}

pub fn render_canonical_linear_equation(
    equation: &crate::tools::arith_derive::LinearEquation,
) -> String {
    let canonical = equation.canonical_monomials();
    let mut parts = Vec::new();
    for (monomial, coefficient) in canonical {
        if coefficient.is_zero() {
            continue;
        }
        parts.push(format!(
            "{}*{}",
            coefficient.render(Base::Symbol),
            monomial.render()
        ));
    }
    if parts.is_empty() {
        "0 = 0".to_string()
    } else {
        format!("{} = 0", parts.join(" + "))
    }
}

/// A replayable relational canonicalisation certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationalCertificate {
    pub original: Vec<RelationalRelation>,
    pub canonical_relations: Vec<RelationalRelation>,
    pub canonical_render: String,
    pub canonical_fingerprint: String,
    pub lowered_equations: Vec<String>,
}

impl RelationalCertificate {
    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        let set = CanonicalRelationSet::canonical(self.original.clone())
            .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
        if set.relations != self.canonical_relations {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "canonical relation replay disagrees with the certificate".into(),
            ));
        }
        CanonicalRelationSet::validate_canonical(&self.canonical_relations)
            .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
        if set.render() != self.canonical_render || set.fingerprint() != self.canonical_fingerprint
        {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "relation render/fingerprint disagrees with the certificate".into(),
            ));
        }
        let mut lowered = Vec::new();
        for relation in &self.canonical_relations {
            let equation = relation
                .to_linear_equation()
                .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
            lowered.push(render_canonical_linear_equation(&equation));
        }
        if lowered != self.lowered_equations {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "lowered linear equations disagree with the certificate".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalRelationalForm {
    pub certificate: RelationalCertificate,
}

impl CanonicalRelationalForm {
    pub fn render(&self) -> &str {
        &self.certificate.canonical_render
    }

    pub fn fingerprint(&self) -> &str {
        &self.certificate.canonical_fingerprint
    }

    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        self.certificate.validate()
    }
}

/// Policy-fenced entry for relational-system canonicalisation.
pub fn fenced_canonicalize_relations(
    fence: &KnowledgePolicyFence,
    policy: &J,
    relations: Vec<RelationalRelation>,
) -> Result<CanonicalRelationalForm, CanonicalisationRefusal> {
    fence.validate_knowledge_policy(policy)?;
    for relation in &relations {
        fence.check_text(
            &relation.render(),
            "relational canonicalisation input",
            false,
        )?;
    }
    canonicalize_relations(relations)
}

pub fn canonicalize_relations(
    relations: Vec<RelationalRelation>,
) -> Result<CanonicalRelationalForm, CanonicalisationRefusal> {
    if relations.is_empty() {
        return Err(CanonicalisationRefusal::Relation(
            "relation set is empty".into(),
        ));
    }
    for relation in &relations {
        relation
            .validate()
            .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
    }
    let set = CanonicalRelationSet::canonical(relations.clone())
        .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
    let mut lowered = Vec::new();
    for relation in &set.relations {
        let equation = relation
            .to_linear_equation()
            .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
        lowered.push(render_canonical_linear_equation(&equation));
    }
    let certificate = RelationalCertificate {
        original: relations,
        canonical_relations: set.relations.clone(),
        canonical_render: set.render(),
        canonical_fingerprint: set.fingerprint(),
        lowered_equations: lowered,
    };
    let form = CanonicalRelationalForm { certificate };
    form.validate()?;
    Ok(form)
}

/// A modular residue identity `lhs = rhs + modulus * quotient (+ remainder)`
/// canonicalised through the existing `ModularCongruence` lowering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidueIdentityInput {
    pub lhs: Quantity,
    pub rhs: Quantity,
    pub modulus: BasePoly,
    pub quotient: Quantity,
    pub remainder: Option<Quantity>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalResidueForm {
    pub input: ResidueIdentityInput,
    pub congruence_render: String,
    pub canonical_equation: String,
    pub fingerprint: String,
}

impl CanonicalResidueForm {
    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        let congruence = ModularCongruence::new(
            self.input.lhs.clone(),
            self.input.rhs.clone(),
            self.input.modulus.clone(),
            self.input.quotient.clone(),
            self.input.remainder.clone(),
        )
        .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
        let equation = congruence
            .to_linear_equation()
            .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
        let canonical = render_canonical_linear_equation(&equation);
        if canonical != self.canonical_equation
            || congruence.render() != self.congruence_render
            || sha256::hex(canonical.as_bytes()) != self.fingerprint
        {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "residue identity replay disagrees with the certificate".into(),
            ));
        }
        Ok(())
    }
}

/// Policy-fenced entry for residue-identity canonicalisation.
pub fn fenced_canonicalize_residue(
    fence: &KnowledgePolicyFence,
    policy: &J,
    input: ResidueIdentityInput,
) -> Result<CanonicalResidueForm, CanonicalisationRefusal> {
    fence.validate_knowledge_policy(policy)?;
    let mut text = format!(
        "{} = {} + {} * {} ; {}",
        input.lhs.render(),
        input.rhs.render(),
        input.modulus.render(Base::Symbol),
        input.quotient.render(),
        input
            .remainder
            .as_ref()
            .map(Quantity::render)
            .unwrap_or_default()
    );
    if input.remainder.is_none() {
        text = format!(
            "{} = {} + {} * {}",
            input.lhs.render(),
            input.rhs.render(),
            input.modulus.render(Base::Symbol),
            input.quotient.render()
        );
    }
    fence.check_text(&text, "residue canonicalisation input", false)?;
    canonicalize_residue(input)
}

pub fn canonicalize_residue(
    input: ResidueIdentityInput,
) -> Result<CanonicalResidueForm, CanonicalisationRefusal> {
    let congruence = ModularCongruence::new(
        input.lhs.clone(),
        input.rhs.clone(),
        input.modulus.clone(),
        input.quotient.clone(),
        input.remainder.clone(),
    )
    .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
    let equation = congruence
        .to_linear_equation()
        .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))?;
    let canonical_equation = render_canonical_linear_equation(&equation);
    let form = CanonicalResidueForm {
        congruence_render: congruence.render(),
        fingerprint: sha256::hex(canonical_equation.as_bytes()),
        canonical_equation,
        input,
    };
    form.validate()?;
    Ok(form)
}

// ---------------------------------------------------------------------------
// Bounds
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalBound {
    pub lower: Option<String>,
    pub upper: Option<String>,
    pub symbolic: Option<u64>,
    pub exact_interval: bool,
}

impl CanonicalBound {
    pub fn render(&self) -> String {
        if let Some(symbol) = self.symbolic {
            return format!("symbol#{symbol}");
        }
        match (&self.lower, &self.upper) {
            (Some(lo), Some(hi)) if lo == hi => format!("[{lo}]"),
            (Some(lo), Some(hi)) => format!("[{lo}, {hi}]"),
            (None, Some(hi)) => format!("(, {hi}]"),
            (Some(lo), None) => format!("[{lo}, )"),
            (None, None) => "unknown".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalBoundCertificate {
    pub original: RangeBound,
    pub canonical: CanonicalBound,
    pub render: String,
    pub fingerprint: String,
}

impl CanonicalBoundCertificate {
    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        let expected = canonical_bound(&self.original);
        if expected != self.canonical
            || expected.render() != self.render
            || sha256::hex(self.render.as_bytes()) != self.fingerprint
        {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "bound canonicalisation replay disagrees with the certificate".into(),
            ));
        }
        Ok(())
    }

    pub fn equivalent_to(
        &self,
        other: &CanonicalBoundCertificate,
    ) -> Result<bool, CanonicalisationRefusal> {
        self.validate()?;
        other.validate()?;
        Ok(self.render == other.render)
    }
}

pub fn canonical_bound(bound: &RangeBound) -> CanonicalBound {
    match bound {
        RangeBound::Const(value) => CanonicalBound {
            lower: Some(value.to_string()),
            upper: Some(value.to_string()),
            symbolic: None,
            exact_interval: true,
        },
        RangeBound::Between(low, high) => CanonicalBound {
            lower: Some(low.to_string()),
            upper: Some(high.to_string()),
            symbolic: None,
            exact_interval: true,
        },
        RangeBound::Symbolic(id) => CanonicalBound {
            lower: None,
            upper: None,
            symbolic: Some(*id),
            exact_interval: false,
        },
    }
}

pub fn canonicalize_bound(
    bound: &RangeBound,
) -> Result<CanonicalBoundCertificate, CanonicalisationRefusal> {
    if let RangeBound::Between(low, high) = bound {
        if low > high {
            return Err(CanonicalisationRefusal::InvalidInput(
                "bound interval has lower > upper".into(),
            ));
        }
    }
    let canonical = canonical_bound(bound);
    let render = canonical.render();
    let certificate = CanonicalBoundCertificate {
        original: bound.clone(),
        canonical,
        fingerprint: sha256::hex(render.as_bytes()),
        render,
    };
    certificate.validate()?;
    Ok(certificate)
}

/// Canonicalise a range fact (upper/lower bounds for one quantity).
/// Policy-fenced entry for bounds and range-fact canonicalisation.
pub fn fenced_canonicalize_bound(
    fence: &KnowledgePolicyFence,
    policy: &J,
    bound: &RangeBound,
) -> Result<CanonicalBoundCertificate, CanonicalisationRefusal> {
    fence.validate_knowledge_policy(policy)?;
    fence.check_text(
        &canonical_bound(bound).render(),
        "bound canonicalisation input",
        false,
    )?;
    canonicalize_bound(bound)
}

pub fn fenced_canonicalize_range_fact(
    fence: &KnowledgePolicyFence,
    policy: &J,
    fact: &RangeFact,
    symbols: &SymbolTable,
) -> Result<J, CanonicalisationRefusal> {
    fence.validate_knowledge_policy(policy)?;
    fence.check_text(
        &fact.quantity.render(),
        "range-fact canonicalisation input",
        false,
    )?;
    canonicalize_range_fact(fact, symbols)
}

pub fn canonicalize_range_fact(
    fact: &RangeFact,
    _symbols: &SymbolTable,
) -> Result<J, CanonicalisationRefusal> {
    let upper = fact.upper.as_ref().map(canonicalize_bound).transpose()?;
    let lower = fact.lower.as_ref().map(canonicalize_bound).transpose()?;
    let render = format!(
        "{} in {}..{}",
        fact.quantity.render(),
        lower
            .as_ref()
            .map(|b| b.render.clone())
            .unwrap_or_else(|| "(-inf".into()),
        upper
            .as_ref()
            .map(|b| b.render.clone())
            .unwrap_or_else(|| "+inf)".into())
    );
    Ok(J::obj([
        ("quantity", J::str(fact.quantity.render())),
        ("render", J::str(render.clone())),
        ("fingerprint", J::str(sha256::hex(render.as_bytes()))),
        ("lower", lower.map(|b| J::str(b.render)).unwrap_or(J::Null)),
        ("upper", upper.map(|b| J::str(b.render)).unwrap_or(J::Null)),
    ]))
}

// ---------------------------------------------------------------------------
// DSFB obstruction spaces / certificates
// ---------------------------------------------------------------------------

fn obstruction_class_token(class: ObstructionClass) -> &'static str {
    match class {
        ObstructionClass::MissingMachineStateRelation => "missing-machine-state-relation",
        ObstructionClass::InsufficientCarryRepresentation => "insufficient-carry-representation",
        ObstructionClass::MissingAccumulatorBound => "missing-accumulator-bound",
        ObstructionClass::DependencyLostAtComposition => "dependency-lost-at-composition",
        ObstructionClass::NonlinearOrOutsideFragment => "nonlinear-or-outside-fragment",
        ObstructionClass::Unclassified => "unclassified",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalObstructionCertificate {
    pub facts: Vec<LinearForm>,
    pub target: LinearForm,
    pub witness: ObstructionWitness,
    pub class: ObstructionClass,
    pub rule: String,
    pub canonical_render: String,
    pub fingerprint: String,
}

impl CanonicalObstructionCertificate {
    pub fn validate(&self) -> Result<(), CanonicalisationRefusal> {
        if !self.witness.satisfies(&self.facts, &self.target) {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "obstruction witness does not satisfy A v = 0 and e^T v != 0".into(),
            ));
        }
        let context = ObstructionContext::default();
        let (class, rule) =
            classify_obstruction(&self.witness, &self.facts, &self.target, &context);
        if class != self.class || rule != self.rule {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "obstruction classification replay disagrees with the certificate".into(),
            ));
        }
        let render = canonical_obstruction_render(
            &self.facts,
            &self.target,
            &self.witness,
            self.class,
            &self.rule,
        );
        if render != self.canonical_render || sha256::hex(render.as_bytes()) != self.fingerprint {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "obstruction canonical render disagrees with the certificate".into(),
            ));
        }
        Ok(())
    }
}

fn canonical_obstruction_render(
    facts: &[LinearForm],
    target: &LinearForm,
    witness: &ObstructionWitness,
    class: ObstructionClass,
    rule: &str,
) -> String {
    let mut fact_render: Vec<String> = facts.iter().map(render_canonical_linear_form).collect();
    fact_render.sort();
    let mut atoms: BTreeSet<String> = BTreeSet::new();
    atoms.extend(witness.vector.iter().map(|(atom, _)| atom.clone()));
    let witness_parts: Vec<String> = atoms
        .iter()
        .map(|atom| format!("{}*{atom}", render_fraction(&witness.coordinate(atom))))
        .collect();
    format!(
        "class={} rule={} target=[{}] facts=[{}] witness=[{}] dot={}",
        obstruction_class_token(class),
        rule,
        render_canonical_linear_form(target),
        fact_render.join("; "),
        witness_parts.join(" + "),
        render_fraction(&witness.target_dot)
    )
}

pub fn canonicalize_obstruction(
    facts: Vec<LinearForm>,
    target: LinearForm,
    witness: ObstructionWitness,
) -> Result<CanonicalObstructionCertificate, CanonicalisationRefusal> {
    if !witness.satisfies(&facts, &target) {
        return Err(CanonicalisationRefusal::InvalidInput(
            "obstruction witness does not satisfy the obstruction conditions".into(),
        ));
    }
    let context = ObstructionContext::default();
    let (class, rule) = classify_obstruction(&witness, &facts, &target, &context);
    let canonical_render = canonical_obstruction_render(&facts, &target, &witness, class, &rule);
    let certificate = CanonicalObstructionCertificate {
        facts,
        target,
        witness,
        class,
        rule,
        fingerprint: sha256::hex(canonical_render.as_bytes()),
        canonical_render,
    };
    certificate.validate()?;
    Ok(certificate)
}

/// Build and canonicalise the exact obstruction for a fact/target system using
/// the existing `find_obstruction` search (returns `None` when in span).
/// Policy-fenced entry for DSFB obstruction-space canonicalisation.
pub fn fenced_canonicalize_obstruction_space(
    fence: &KnowledgePolicyFence,
    policy: &J,
    facts: Vec<LinearForm>,
    target: LinearForm,
) -> Result<Option<CanonicalObstructionCertificate>, CanonicalisationRefusal> {
    fence.validate_knowledge_policy(policy)?;
    let mut text = render_canonical_linear_form(&target);
    for fact in &facts {
        text.push_str("; ");
        text.push_str(&render_canonical_linear_form(fact));
    }
    fence.check_text(&text, "obstruction-space canonicalisation input", false)?;
    canonicalize_obstruction_space(facts, target)
}

pub fn canonicalize_obstruction_space(
    facts: Vec<LinearForm>,
    target: LinearForm,
) -> Result<Option<CanonicalObstructionCertificate>, CanonicalisationRefusal> {
    match find_obstruction(&facts, &target) {
        Ok(Some(obstruction)) => {
            canonicalize_obstruction(facts, target, obstruction.witness).map(Some)
        }
        Ok(None) => Ok(None),
        Err(error) => Err(CanonicalisationRefusal::Relation(format!(
            "obstruction search failed: {error}"
        ))),
    }
}

// ---------------------------------------------------------------------------
// Construction graphs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructionNode {
    pub id: String,
    pub kind: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructionEdge {
    pub from: String,
    pub to: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructionGraph {
    pub nodes: Vec<ConstructionNode>,
    pub edges: Vec<ConstructionEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalConstructionGraph {
    pub nodes: Vec<ConstructionNode>,
    pub edges: Vec<ConstructionEdge>,
    pub mapping: BTreeMap<String, String>,
    pub render: String,
    pub fingerprint: String,
}

impl CanonicalConstructionGraph {
    pub fn validate(&self, original: &ConstructionGraph) -> Result<(), CanonicalisationRefusal> {
        let recomputed = canonicalize_graph_raw(original)?;
        if recomputed.render != self.render
            || recomputed.fingerprint != self.fingerprint
            || recomputed.mapping != self.mapping
            || recomputed.edges != self.edges
        {
            return Err(CanonicalisationRefusal::CertificateMismatch(
                "construction graph replay disagrees with the certificate".into(),
            ));
        }
        Ok(())
    }
}

fn normalise_label(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn graph_render(nodes: &[ConstructionNode], edges: &[ConstructionEdge]) -> String {
    let mut out = String::new();
    for node in nodes {
        out.push_str(&format!("node {} {} {}\n", node.id, node.kind, node.label));
    }
    let mut edge_lines: Vec<String> = edges
        .iter()
        .map(|edge| format!("edge {} {} {}", edge.from, edge.label, edge.to))
        .collect();
    edge_lines.sort();
    for line in edge_lines {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Canonicalise a labelled construction graph.
///
/// Nodes are ordered by `(kind, normalised label, sorted outgoing edge labels
/// and target labels, sorted incoming edge labels and source labels, original
/// id)`, then renamed to `n0..n{k}` and edges are sorted.  The certificate
/// mapping is replayed by applying it to the original graph and comparing the
/// result with the canonical nodes/edges.  Isomorphic graphs with distinct node
/// ids and reordered edge lists canonicalise equal.  The last tie-breaker uses
/// the original id, so graphs with two fully symmetric identically labelled
/// nodes are canonicalised deterministically but not up to graph automorphism;
/// this limitation is recorded in the receipt.
fn canonicalize_graph_raw(
    original: &ConstructionGraph,
) -> Result<CanonicalConstructionGraph, CanonicalisationRefusal> {
    if original.nodes.is_empty() {
        return Err(CanonicalisationRefusal::InvalidInput(
            "construction graph has no nodes".into(),
        ));
    }
    let mut node_ids = BTreeSet::new();
    let label_by_id: BTreeMap<String, String> = original
        .nodes
        .iter()
        .map(|node| {
            (
                node.id.clone(),
                format!("{}|{}", node.kind, normalise_label(&node.label)),
            )
        })
        .collect();
    for node in &original.nodes {
        if node.id.is_empty() || !node_ids.insert(node.id.clone()) {
            return Err(CanonicalisationRefusal::InvalidInput(format!(
                "construction graph has empty or duplicate node id `{}`",
                node.id
            )));
        }
    }
    for edge in &original.edges {
        if !node_ids.contains(&edge.from) || !node_ids.contains(&edge.to) {
            return Err(CanonicalisationRefusal::InvalidInput(format!(
                "construction graph edge references an unknown node: {} -> {}",
                edge.from, edge.to
            )));
        }
    }
    let signature =
        |node: &ConstructionNode| -> (String, String, Vec<String>, Vec<String>, String) {
            let mut out_edges: Vec<String> = original
                .edges
                .iter()
                .filter(|edge| edge.from == node.id)
                .map(|edge| {
                    format!(
                        "{}->{}",
                        normalise_label(&edge.label),
                        label_by_id.get(&edge.to).cloned().unwrap_or_default()
                    )
                })
                .collect();
            out_edges.sort();
            let mut in_edges: Vec<String> = original
                .edges
                .iter()
                .filter(|edge| edge.to == node.id)
                .map(|edge| {
                    format!(
                        "{}<-{}",
                        normalise_label(&edge.label),
                        label_by_id.get(&edge.from).cloned().unwrap_or_default()
                    )
                })
                .collect();
            in_edges.sort();
            (
                node.kind.clone(),
                normalise_label(&node.label),
                out_edges,
                in_edges,
                node.id.clone(),
            )
        };
    let mut ordered: Vec<ConstructionNode> = original.nodes.clone();
    ordered.sort_by_key(signature);
    let mapping: BTreeMap<String, String> = ordered
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.clone(), format!("n{index}")))
        .collect();
    let canonical_nodes: Vec<ConstructionNode> = ordered
        .into_iter()
        .map(|node| ConstructionNode {
            id: mapping[&node.id].clone(),
            kind: node.kind,
            label: normalise_label(&node.label),
        })
        .collect();
    let mut canonical_edges: Vec<ConstructionEdge> = original
        .edges
        .iter()
        .map(|edge| ConstructionEdge {
            from: mapping[&edge.from].clone(),
            to: mapping[&edge.to].clone(),
            label: normalise_label(&edge.label),
        })
        .collect();
    canonical_edges.sort_by(|a, b| {
        (a.from.clone(), a.to.clone(), a.label.clone()).cmp(&(
            b.from.clone(),
            b.to.clone(),
            b.label.clone(),
        ))
    });
    let render = graph_render(&canonical_nodes, &canonical_edges);
    let fingerprint = sha256::hex(render.as_bytes());
    Ok(CanonicalConstructionGraph {
        nodes: canonical_nodes,
        edges: canonical_edges,
        mapping,
        render,
        fingerprint,
    })
}

/// Canonicalise a construction graph and validate the replayable certificate.
pub fn canonicalize_graph(
    original: &ConstructionGraph,
) -> Result<CanonicalConstructionGraph, CanonicalisationRefusal> {
    let form = canonicalize_graph_raw(original)?;
    form.validate(original)?;
    Ok(form)
}

/// Policy-fenced entry for construction-graph canonicalisation.
pub fn fenced_canonicalize_graph(
    fence: &KnowledgePolicyFence,
    policy: &J,
    original: &ConstructionGraph,
) -> Result<CanonicalConstructionGraph, CanonicalisationRefusal> {
    fence.validate_knowledge_policy(policy)?;
    let mut text = String::new();
    for node in &original.nodes {
        text.push_str(&format!("{} {} {}; ", node.id, node.kind, node.label));
    }
    for edge in &original.edges {
        text.push_str(&format!("{} {} {}; ", edge.from, edge.to, edge.label));
    }
    fence.check_text(&text, "construction-graph canonicalisation input", false)?;
    canonicalize_graph(original)
}

// ---------------------------------------------------------------------------
// Structural reuse metrics via the existing canonical DAG
// ---------------------------------------------------------------------------

fn intern_algebraic(
    dag: &mut CanonicalDag,
    term: &AlgebraicTerm,
) -> crate::tools::memory_efficiency::MemResult<NodeId> {
    match term {
        AlgebraicTerm::Const(text) => {
            let (id, _) = dag.intern(NodeKind::Atom, "const", text, &[])?;
            Ok(id)
        }
        AlgebraicTerm::Var(name) => {
            let (id, _) = dag.intern(NodeKind::Atom, "var", name, &[])?;
            Ok(id)
        }
        AlgebraicTerm::Add(children) => {
            let mut ids = Vec::with_capacity(children.len());
            for child in children {
                ids.push(intern_algebraic(dag, child)?);
            }
            let (id, _) = dag.intern(NodeKind::Add, "add", "sum", &ids)?;
            Ok(id)
        }
        AlgebraicTerm::Mul(children) => {
            let mut ids = Vec::with_capacity(children.len());
            for child in children {
                ids.push(intern_algebraic(dag, child)?);
            }
            let (id, _) = dag.intern(NodeKind::Mul, "mul", "product", &ids)?;
            Ok(id)
        }
        AlgebraicTerm::Neg(child) => {
            let inner = intern_algebraic(dag, child)?;
            let (id, _) = dag.intern(NodeKind::Neg, "neg", "neg", &[inner])?;
            Ok(id)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlgebraicReuseMetrics {
    pub unique_nodes: u64,
    pub expanded_nodes: u64,
    pub stored_bytes: u64,
    pub expanded_bytes: u64,
    pub sharing_ratio_ppm: u64,
    pub intern_hits: u64,
    pub intern_misses: u64,
    pub rewrite_steps: u64,
}

pub fn algebraic_reuse_metrics(
    form: &CertifiedAlgebraicForm,
) -> Result<AlgebraicReuseMetrics, CanonicalisationRefusal> {
    form.validate()?;
    let mut dag = CanonicalDag::new(4096)
        .map_err(|error| CanonicalisationRefusal::InvalidInput(error.to_string()))?;
    // Intern the canonical term plus a deliberately repeated shared subterm
    // twice so hash-consing reuse is observable.
    let root = intern_algebraic(&mut dag, &form.canonical)
        .map_err(|error| CanonicalisationRefusal::InvalidInput(error.to_string()))?;
    let repeat = intern_algebraic(&mut dag, &form.canonical)
        .map_err(|error| CanonicalisationRefusal::InvalidInput(error.to_string()))?;
    if root != repeat {
        return Err(CanonicalisationRefusal::SemanticMismatch {
            detail: "hash-consing did not return the same canonical root".into(),
        });
    }
    let accounting = dag
        .accounting(&[root, repeat])
        .map_err(|error| CanonicalisationRefusal::InvalidInput(error.to_string()))?;
    Ok(AlgebraicReuseMetrics {
        unique_nodes: accounting.unique_nodes,
        expanded_nodes: accounting.expanded_nodes,
        stored_bytes: accounting.stored_bytes,
        expanded_bytes: accounting.expanded_bytes,
        sharing_ratio_ppm: accounting.sharing_ratio_ppm,
        intern_hits: accounting.intern_hits,
        intern_misses: accounting.intern_misses,
        rewrite_steps: form.certificate.steps.len() as u64,
    })
}

// ---------------------------------------------------------------------------
// Correspondence-check cost measurement
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrespondenceCheckMeasurement {
    pub checks: u64,
    pub elapsed_micros: u64,
    pub checks_per_second_milli: u64,
}

pub fn measure_correspondence_checks(
    input: &str,
    other: &str,
    iterations: u64,
) -> Result<CorrespondenceCheckMeasurement, CanonicalisationRefusal> {
    let form = canonicalize_algebraic(input)?;
    let start = std::time::Instant::now();
    let mut checks = 0u64;
    for _ in 0..iterations.max(1) {
        form.validate()?;
        form.validate_against(other)?;
        checks += 2;
    }
    let elapsed = start.elapsed();
    let micros = elapsed.as_micros().max(1) as u64;
    Ok(CorrespondenceCheckMeasurement {
        checks,
        elapsed_micros: micros,
        checks_per_second_milli: (checks.saturating_mul(1_000_000_000)) / micros,
    })
}

// ---------------------------------------------------------------------------
// Emit preflight (additive; never changes emitted bytes)
// ---------------------------------------------------------------------------

fn algebraic_from_conclusion(conclusion: &crate::tools::emit::Conclusion) -> Option<AlgebraicTerm> {
    use crate::tools::emit::Conclusion;
    let var = |name: &str| AlgebraicTerm::Var(name.to_string());
    match conclusion {
        Conclusion::NatProduct { left, right }
        | Conclusion::NatProductMod { left, right, .. }
        | Conclusion::NatMontMul { left, right, .. }
        | Conclusion::NatAMontMul { left, right, .. } => {
            Some(AlgebraicTerm::Mul(vec![var(left), var(right)]))
        }
        Conclusion::NatSquare { operand }
        | Conclusion::NatSquareMod { operand, .. }
        | Conclusion::NatMontSqr { operand, .. }
        | Conclusion::NatAMontSqr { operand, .. } => {
            Some(AlgebraicTerm::Mul(vec![var(operand), var(operand)]))
        }
        _ => None,
    }
}

/// Additive canonical preflight for the production emit path.  It validates
/// the knowledge-policy mode, fences the query and tactic against prohibited
/// knowledge, and canonicalises an algebraic postcondition when one is present.
/// It writes nothing and never modifies any emitted answer byte.
pub fn emit_canonical_preflight(
    arch: &str,
    query: &str,
    tactic: &str,
    knowledge_mode: &str,
    root: &Path,
) -> Result<J, CanonicalisationRefusal> {
    let fence = KnowledgePolicyFence::load(root)?;
    let policy = fence.policy_object_for_mode(knowledge_mode)?;
    fence.check_text(query, "emit query", false)?;
    fence.check_text(tactic, "emit tactic", false)?;
    let query_sha = sha256::hex(query.as_bytes());
    let tactic_sha = sha256::hex(tactic.as_bytes());
    let mut members: Vec<(String, J)> = vec![
        ("arch".to_string(), J::str(normalise_arch(arch))),
        ("knowledge_mode".to_string(), J::str(knowledge_mode)),
        ("knowledge_policy".to_string(), policy),
        (
            "policy_file_sha256".to_string(),
            J::str(fence.policy_file_sha256.clone()),
        ),
        ("query_sha256".to_string(), J::str(query_sha)),
        ("tactic_sha256".to_string(), J::str(tactic_sha)),
    ];
    match crate::tools::emit::parse_spec(query) {
        Ok(spec) => {
            if let Some(term) = algebraic_from_conclusion(&spec.conclusion) {
                let mut canonical = term;
                let mut path = Vec::new();
                let mut steps = Vec::new();
                canonicalize_term_in_place(&mut canonical, &mut path, &mut steps);
                let render = canonical.render();
                members.push((
                    "algebraic_postcondition".to_string(),
                    J::obj([
                        ("status", J::str("canonicalised")),
                        ("render", J::str(render.clone())),
                        ("fingerprint", J::str(sha256::hex(render.as_bytes()))),
                        ("rewrite_steps", J::int(steps.len() as i64)),
                    ]),
                ));
            } else {
                members.push((
                    "algebraic_postcondition".to_string(),
                    J::obj([
                        ("status", J::str("not_algebraic")),
                        ("render", J::Null),
                        ("fingerprint", J::Null),
                        ("rewrite_steps", J::int(0)),
                    ]),
                ));
            }
        }
        Err(error) => {
            members.push((
                "algebraic_postcondition".to_string(),
                J::obj([
                    ("status", J::str("not_parsed")),
                    ("reason", J::str(error)),
                    ("rewrite_steps", J::int(0)),
                ]),
            ));
        }
    }
    Ok(J::obj(members))
}

// ---------------------------------------------------------------------------
// Deterministic report
// ---------------------------------------------------------------------------

fn x86_step(index: usize, mnemonic: &str, operands: &[&str], address: i64) -> Step {
    let mut step = Step::new(
        index,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    );
    step.raw = format!("{} {}", mnemonic, operands.join(","));
    step.address = address;
    step
}

fn relation_product(
    left: &str,
    right: &str,
    low: &str,
    high: &str,
) -> Result<RelationalRelation, CanonicalisationRefusal> {
    let q = |name: &str| Quantity::value(name);
    ProductAccumulator::of_product(64, q(high), q(low), q(left), q(right))
        .map(RelationalRelation::ProductAccumulator)
        .map_err(|error| CanonicalisationRefusal::Relation(error.to_string()))
}

/// Build the deterministic canonicalisation report and measurements.
pub fn build_report(root: &Path) -> Result<J, CanonicalisationRefusal> {
    let fence = KnowledgePolicyFence::load(root)?;
    let development_policy = fence.policy_object_for_mode("development")?;
    fence.validate_knowledge_policy(&development_policy)?;
    let sealed_policy = fence.policy_object_for_mode("sealed")?;
    fence.validate_knowledge_policy(&sealed_policy)?;

    // Machine canonicalisation: two register-renamed + commuting inputs.
    let steps_a = vec![
        x86_step(0, "mov", &["rax", "0"], 0x100),
        x86_step(1, "mov", &["rbx", "0"], 0x103),
    ];
    let steps_b = vec![
        x86_step(0, "mov", &["rcx", "0"], 0x200),
        x86_step(1, "mov", &["rdx", "0"], 0x203),
    ];
    let steps_c = vec![
        x86_step(0, "mov", &["rdx", "0"], 0x203),
        x86_step(1, "mov", &["rcx", "0"], 0x200),
    ];
    let machine_a = fenced_canonicalize_instructions(&fence, &development_policy, "x86", &steps_a)?;
    let machine_b = fenced_canonicalize_instructions(&fence, &development_policy, "x86", &steps_b)?;
    let machine_c = fenced_canonicalize_instructions(&fence, &development_policy, "x86", &steps_c)?;
    let machine_equivalent = machine_a.fingerprint == machine_b.fingerprint
        && machine_b.fingerprint == machine_c.fingerprint;

    // Algebraic canonicalisation.
    let algebra_a =
        fenced_canonicalize_algebraic(&fence, &development_policy, "(+ 0 (* x (+ y z)))")?;
    let algebra_b = fenced_canonicalize_algebraic(&fence, &development_policy, "(* (+ z y) x)")?;
    let algebra_equivalent = algebra_a.fingerprint == algebra_b.fingerprint;
    let reuse = algebraic_reuse_metrics(&algebra_a)?;
    let correspondence =
        measure_correspondence_checks("(+ 0 (* x (+ y z)))", "(* (+ z y) x)", 1000)?;

    // Relational system (weighted/product/carry-adjacent) canonicalisation.
    let relation_a = fenced_canonicalize_relations(
        &fence,
        &development_policy,
        vec![
            relation_product("a", "b", "lo", "hi")?,
            relation_product("c", "d", "lo2", "hi2")?,
        ],
    )?;
    let relation_b = fenced_canonicalize_relations(
        &fence,
        &development_policy,
        vec![
            relation_product("c", "d", "lo2", "hi2")?,
            relation_product("b", "a", "lo", "hi")?,
        ],
    )?;
    let relational_equivalent = relation_a.fingerprint() == relation_b.fingerprint();

    // Modular residue identity.
    let residue_a = fenced_canonicalize_residue(
        &fence,
        &development_policy,
        ResidueIdentityInput {
            lhs: Quantity::value("z"),
            rhs: Quantity::value("r"),
            modulus: BasePoly::modulus(),
            quotient: Quantity::value("q"),
            remainder: None,
        },
    )?;
    let residue_b = fenced_canonicalize_residue(
        &fence,
        &development_policy,
        ResidueIdentityInput {
            lhs: Quantity::value("r"),
            rhs: Quantity::value("z"),
            modulus: BasePoly::modulus(),
            quotient: Quantity::value("q"),
            remainder: None,
        },
    )?;
    let residue_different = residue_a.fingerprint != residue_b.fingerprint;

    // Bounds.
    let bound_const = fenced_canonicalize_bound(
        &fence,
        &development_policy,
        &RangeBound::Const(ExactInt::from_i64(5)),
    )?;
    let bound_interval = fenced_canonicalize_bound(
        &fence,
        &development_policy,
        &RangeBound::between(ExactInt::from_i64(5), ExactInt::from_i64(5)),
    )?;
    let bound_equivalent = bound_const.equivalent_to(&bound_interval)?;
    let symbols = SymbolTable::new();
    let fact_bound = fenced_canonicalize_range_fact(
        &fence,
        &development_policy,
        &RangeFact::limb(Quantity::value("limb"), 64),
        &symbols,
    )?;

    // DSFB obstruction space.
    let facts = vec![LinearForm::zero().with_atom("x", Fraction::from_i64(1))];
    let target = LinearForm::zero().with_atom("y", Fraction::from_i64(1));
    let obstruction =
        fenced_canonicalize_obstruction_space(&fence, &development_policy, facts, target)?;

    // Construction graph isomorphism with renamed ids and reordered edges.
    let graph_a = ConstructionGraph {
        nodes: vec![
            ConstructionNode {
                id: "root".into(),
                kind: "obligation".into(),
                label: "bignum   product".into(),
            },
            ConstructionNode {
                id: "left".into(),
                kind: "relation".into(),
                label: "carry recurrence".into(),
            },
            ConstructionNode {
                id: "right".into(),
                kind: "certificate".into(),
                label: "limb bound".into(),
            },
        ],
        edges: vec![
            ConstructionEdge {
                from: "root".into(),
                to: "left".into(),
                label: "requires".into(),
            },
            ConstructionEdge {
                from: "root".into(),
                to: "right".into(),
                label: "proves".into(),
            },
        ],
    };
    let graph_b = ConstructionGraph {
        nodes: vec![
            ConstructionNode {
                id: "n-right".into(),
                kind: "certificate".into(),
                label: "limb bound".into(),
            },
            ConstructionNode {
                id: "n-root".into(),
                kind: "obligation".into(),
                label: "bignum product".into(),
            },
            ConstructionNode {
                id: "n-left".into(),
                kind: "relation".into(),
                label: "carry recurrence".into(),
            },
        ],
        edges: vec![
            ConstructionEdge {
                from: "n-root".into(),
                to: "n-right".into(),
                label: "proves".into(),
            },
            ConstructionEdge {
                from: "n-root".into(),
                to: "n-left".into(),
                label: "requires".into(),
            },
        ],
    };
    let graph_form_a = fenced_canonicalize_graph(&fence, &development_policy, &graph_a)?;
    let graph_form_b = fenced_canonicalize_graph(&fence, &development_policy, &graph_b)?;
    let graph_equivalent = graph_form_a.fingerprint == graph_form_b.fingerprint;

    // Policy fence probes: a prohibited theorem token from the committed
    // acceleration policy must be refused before canonicalisation.
    let prohibited_probe = fence.check_text(
        "Mont_help preloaded lemma PROHIBITED_THEOREM_PROBE",
        "report-policy-probe",
        false,
    );

    Ok(J::obj([
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        (
            "policy_fence",
            J::obj([
                ("policy_protocol", J::str(fence.policy_protocol.clone())),
                ("policy_schema", J::str(fence.policy_schema.clone())),
                ("policy_file_sha256", J::str(fence.policy_file_sha256.clone())),
                ("accel_policy_sha256", J::str(fence.accel_policy_sha256.clone())),
                ("development_policy_valid", J::Bool(true)),
                ("sealed_policy_valid", J::Bool(true)),
                (
                    "prohibited_probe_refused",
                    J::Bool(prohibited_probe.is_err()),
                ),
            ]),
        ),
        (
            "machine",
            J::obj([
                (
                    "equivalent_under_register_rename_and_commutation",
                    J::Bool(machine_equivalent),
                ),
                ("a_fingerprint", J::str(machine_a.fingerprint.clone())),
                ("b_fingerprint", J::str(machine_b.fingerprint.clone())),
                ("c_fingerprint", J::str(machine_c.fingerprint.clone())),
                (
                    "a_schedule_reordered",
                    J::Bool(machine_a.certificate.schedule_reordered),
                ),
                (
                    "a_schedule_obligations",
                    J::int(machine_a.certificate.schedule_obligations.len() as i64),
                ),
                (
                    "a_transition_sha256",
                    machine_a
                        .certificate
                        .transition_sha256
                        .clone()
                        .map(J::str)
                        .unwrap_or(J::Null),
                ),
                (
                    "correspondence_checks",
                    J::int(machine_a.certificate.register_bijection.len() as i64),
                ),
            ]),
        ),
        (
            "algebraic",
            J::obj([
                ("equivalent", J::Bool(algebra_equivalent)),
                ("a_fingerprint", J::str(algebra_a.fingerprint.clone())),
                ("b_fingerprint", J::str(algebra_b.fingerprint.clone())),
                ("a_render", J::str(algebra_a.render.clone())),
                (
                    "rewrite_steps",
                    J::int(algebra_a.certificate.steps.len() as i64),
                ),
                (
                    "structural_reuse",
                    J::obj([
                        ("unique_nodes", J::int(reuse.unique_nodes as i64)),
                        ("expanded_nodes", J::int(reuse.expanded_nodes as i64)),
                        ("stored_bytes", J::int(reuse.stored_bytes as i64)),
                        ("expanded_bytes", J::int(reuse.expanded_bytes as i64)),
                        (
                            "sharing_ratio_ppm",
                            J::int(reuse.sharing_ratio_ppm as i64),
                        ),
                        ("intern_hits", J::int(reuse.intern_hits as i64)),
                        ("intern_misses", J::int(reuse.intern_misses as i64)),
                    ]),
                ),
                (
                    "correspondence_cost",
                    J::obj([
                        ("checks", J::int(correspondence.checks as i64)),
                        (
                            "elapsed_micros",
                            J::int(correspondence.elapsed_micros as i64),
                        ),
                        (
                            "checks_per_second_milli",
                            J::int(correspondence.checks_per_second_milli as i64),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "relational",
            J::obj([
                ("equivalent", J::Bool(relational_equivalent)),
                ("fingerprint", J::str(relation_a.fingerprint().to_string())),
                (
                    "lowered_equations",
                    J::Arr(
                        relation_a
                            .certificate
                            .lowered_equations
                            .iter()
                            .map(|eq| J::str(eq.clone()))
                            .collect(),
                    ),
                ),
                ("residue_direction_distinct", J::Bool(residue_different)),
                (
                    "residue_fingerprint",
                    J::str(residue_a.fingerprint.clone()),
                ),
            ]),
        ),
        (
            "bounds",
            J::obj([
                ("const_interval_equivalent", J::Bool(bound_equivalent)),
                ("const_render", J::str(bound_const.render.clone())),
                ("fact", fact_bound),
            ]),
        ),
        (
            "obstruction",
            J::obj([
                (
                    "present",
                    J::Bool(obstruction.is_some()),
                ),
                (
                    "credit",
                    obstruction
                        .as_ref()
                        .map(|o| J::str(o.canonical_render.clone()))
                        .unwrap_or(J::Null),
                ),
                (
                    "fingerprint",
                    obstruction
                        .as_ref()
                        .map(|o| J::str(o.fingerprint.clone()))
                        .unwrap_or(J::Null),
                ),
            ]),
        ),
        (
            "construction_graph",
            J::obj([
                ("isomorphic_canonical_equal", J::Bool(graph_equivalent)),
                ("fingerprint", J::str(graph_form_a.fingerprint.clone())),
                (
                    "mapping",
                    J::Obj(
                        graph_form_a
                            .mapping
                            .iter()
                            .map(|(k, v)| (k.clone(), J::str(v.clone())))
                            .collect(),
                    ),
                ),
                ("nodes", J::int(graph_form_a.nodes.len() as i64)),
                ("edges", J::int(graph_form_a.edges.len() as i64)),
            ]),
        ),
        (
            "limitations",
            J::Arr(vec![
                J::str("algebraic normal form covers associativity, commutativity, zero/one identities and double negation, not distribution or full equality saturation"),
                J::str("construction graph canonicalisation is label-preserving with an original-id tie-break for fully symmetric nodes, not automorphism-invariant"),
                J::str("canonicalisation is a pure preflight and recognition layer; it does not replace kernel adjudication"),
            ]),
        ),
    ]))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut command = "report".to_string();
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                let Some(v) = argv.get(i) else {
                    eprintln!("canonical_equivalence: --root needs a value");
                    return 2;
                };
                root = PathBuf::from(v);
            }
            "report" => command = "report".to_string(),
            "-h" | "--help" => {
                println!("usage: canonical_equivalence [report] [--root DIR]");
                return 0;
            }
            other => {
                eprintln!("canonical_equivalence: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let _ = command;
    match build_report(&root) {
        Ok(report) => {
            println!("{}", report.dumps_pretty(2, true, true));
            0
        }
        Err(error) => {
            eprintln!("canonical_equivalence: {error}");
            1
        }
    }
}

#[allow(dead_code)]
fn _keep_imports() {
    let _ = py_json::parse("null", ParseOptions::relaxed());
    let _ = parse_sexpr("");
}
