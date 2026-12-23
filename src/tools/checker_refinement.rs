//! Executable checker refinement boundary harness (T11.128.8).
//!
//! **Not on the verdict path.** Exercises the executable correspondence
//! statement
//!
//! ```text
//! RustAccept(b) => exists c, Decode(b) = c and Valid(c)
//! ```
//!
//! where `Decode` is `native::Certificate::parse` and `Valid` is the
//! authoritative `native::check`. The harness never decides acceptance itself:
//! an accepted verdict is produced only after `native::check` returns a theorem
//! on the decoded certificate, and is cross-checked against a direct call to
//! `native::check`. Every other outcome sets `accepted=false` and carries no
//! theorem. Verdicts serialize to canonical deterministic JSON and are parsed
//! back fail-closed with invariant checks.
//!
//! The obligation matrix covers malformed input, integer promotion/bounds,
//! dependency validation, resource exhaustion and verdict serialization.
//! This is an executable obligation harness, **not** a mechanised Lean/HOL
//! refinement proof; the formal proof blocker is recorded explicitly in the
//! report.

use std::collections::BTreeMap;
use std::fmt;

use crate::native::bounded::{classify_error, evaluate_certificate, Budget, Outcome};
use crate::native::{check, Blob, BlobKind, Certificate, Step, Term};
use crate::tools::assurance_stack::simple_refl_certificate_text;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.checker-refinement/1";
pub const VERDICT_SCHEMA: &str = "tekmerion.checker-refinement-verdict/1";
pub const TASK: &str = "T11.128.8";
pub const REFINEMENT_STATEMENT: &str = "RustAccept(b) => exists c, Decode(b)=c and Valid(c)";
pub const VERDICT_OUTCOMES: &[&str] = &[
    "accepted",
    "invalid",
    "unsupported",
    "budget_exhausted",
    "integrity_failure",
    "internal_failure",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefinementError {
    pub code: &'static str,
    pub message: String,
}

impl RefinementError {
    pub fn new(code: &'static str, message: impl Into<String>) -> RefinementError {
        RefinementError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for RefinementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for RefinementError {}

fn err<T>(code: &'static str, message: impl Into<String>) -> Result<T, RefinementError> {
    Err(RefinementError::new(code, message))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedStats {
    pub certificate_sha256: String,
    pub theorem_step: u64,
    pub step_count: u64,
    pub blob_count: u64,
    pub blob_bytes: u64,
    pub lrat_lines: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TheoremEvidence {
    pub theorem_digest: String,
    pub proposition: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetExhaustion {
    pub resource: String,
    pub spent: u64,
    pub limit: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefinementVerdict {
    pub accepted: bool,
    pub outcome: String,
    pub reason: Option<String>,
    pub input_sha256: String,
    pub input_bytes: u64,
    pub decoded: Option<DecodedStats>,
    pub theorem: Option<TheoremEvidence>,
    pub budget: Budget,
    pub exhaustion: Option<BudgetExhaustion>,
}

fn outcome_name(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Accepted { .. } => "accepted",
        Outcome::Invalid { .. } => "invalid",
        Outcome::Unsupported { .. } => "unsupported",
        Outcome::BudgetExhausted { .. } => "budget_exhausted",
        Outcome::IntegrityFailure { .. } => "integrity_failure",
        Outcome::InternalFailure { .. } => "internal_failure",
    }
}

fn outcome_reason(outcome: &Outcome) -> Option<String> {
    match outcome {
        Outcome::Accepted { .. } => None,
        Outcome::Invalid { reason }
        | Outcome::Unsupported { reason }
        | Outcome::IntegrityFailure { reason }
        | Outcome::InternalFailure { reason } => Some(reason.clone()),
        Outcome::BudgetExhausted {
            spent,
            limit,
            resource,
        } => Some(format!(
            "budget exhausted resource={resource} spent={spent} limit={limit}"
        )),
    }
}

fn exhaustion_from(outcome: &Outcome) -> Option<BudgetExhaustion> {
    match outcome {
        Outcome::BudgetExhausted {
            spent,
            limit,
            resource,
        } => Some(BudgetExhaustion {
            resource: (*resource).to_string(),
            spent: *spent as u64,
            limit: *limit as u64,
        }),
        _ => None,
    }
}

fn decoded_stats(cert: &Certificate) -> DecodedStats {
    let mut blob_bytes = 0usize;
    let mut lrat_lines = 0usize;
    for blob in cert.blobs() {
        blob_bytes = blob_bytes.saturating_add(blob.bytes().len());
        if blob.kind() == BlobKind::Lrat {
            lrat_lines =
                lrat_lines.saturating_add(blob.bytes().iter().filter(|&&b| b == b'\n').count());
        }
    }
    DecodedStats {
        certificate_sha256: sha256::hex(cert.render().as_bytes()),
        theorem_step: cert.theorem_id() as u64,
        step_count: cert.steps().len() as u64,
        blob_count: cert.blobs().len() as u64,
        blob_bytes: blob_bytes as u64,
        lrat_lines: lrat_lines as u64,
    }
}

/// Evaluate untrusted bytes under `budget`.
///
/// `RustAccept` is true only when `native::check` returns a theorem for the
/// decoded certificate; the verdict is cross-checked against a direct
/// `native::check` call. All other outcomes have `accepted=false`.
pub fn accept(bytes: &[u8], budget: &Budget) -> RefinementVerdict {
    let input_sha256 = sha256::hex(bytes);
    let input_bytes = bytes.len() as u64;
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            return RefinementVerdict {
                accepted: false,
                outcome: "invalid".to_string(),
                reason: Some("R-N22: input bytes are not UTF-8 certificate text".to_string()),
                input_sha256,
                input_bytes,
                decoded: None,
                theorem: None,
                budget: *budget,
                exhaustion: None,
            }
        }
    };
    let parsed = Certificate::parse(text);
    let cert = match parsed {
        Ok(cert) => cert,
        Err(error) => {
            let outcome = classify_error(&error);
            let name = outcome_name(&outcome).to_string();
            let reason = outcome_reason(&outcome).unwrap_or_else(|| error.to_string());
            return RefinementVerdict {
                accepted: false,
                outcome: name,
                reason: Some(reason),
                input_sha256,
                input_bytes,
                decoded: None,
                theorem: None,
                budget: *budget,
                exhaustion: exhaustion_from(&outcome),
            };
        }
    };
    let decoded = Some(decoded_stats(&cert));
    let result = evaluate_certificate(&cert, budget);
    match result {
        Outcome::Accepted {
            theorem_digest,
            proposition,
        } => {
            // Cross-check against the authoritative checker directly.
            match check(&cert) {
                Ok(theorem) => {
                    let direct_digest = theorem.digest().hex();
                    let direct_prop = theorem.render();
                    if direct_digest != theorem_digest.hex() || direct_prop != proposition {
                        return RefinementVerdict {
                            accepted: false,
                            outcome: "internal_failure".to_string(),
                            reason: Some(
                                "authoritative checker disagreement on an accepted certificate"
                                    .to_string(),
                            ),
                            input_sha256,
                            input_bytes,
                            decoded,
                            theorem: None,
                            budget: *budget,
                            exhaustion: None,
                        };
                    }
                    RefinementVerdict {
                        accepted: true,
                        outcome: "accepted".to_string(),
                        reason: None,
                        input_sha256,
                        input_bytes,
                        decoded,
                        theorem: Some(TheoremEvidence {
                            theorem_digest: direct_digest,
                            proposition: direct_prop,
                        }),
                        budget: *budget,
                        exhaustion: None,
                    }
                }
                Err(error) => RefinementVerdict {
                    accepted: false,
                    outcome: "invalid".to_string(),
                    reason: Some(format!(
                        "authoritative checker refused an evaluated acceptance: {error}"
                    )),
                    input_sha256,
                    input_bytes,
                    decoded,
                    theorem: None,
                    budget: *budget,
                    exhaustion: None,
                },
            }
        }
        other => {
            let name = outcome_name(&other).to_string();
            let reason = outcome_reason(&other).unwrap_or_default();
            let exhaustion = exhaustion_from(&other);
            RefinementVerdict {
                accepted: false,
                outcome: name,
                reason: Some(reason),
                input_sha256,
                input_bytes,
                decoded,
                theorem: None,
                budget: *budget,
                exhaustion,
            }
        }
    }
}

fn budget_to_json(budget: &Budget) -> Json {
    Json::object([
        ("max_steps", Json::UInt(budget.max_steps as u64)),
        ("max_blob_bytes", Json::UInt(budget.max_blob_bytes as u64)),
        ("max_lrat_lines", Json::UInt(budget.max_lrat_lines as u64)),
    ])
}

impl RefinementVerdict {
    pub fn to_json(&self) -> Json {
        let decoded = self
            .decoded
            .as_ref()
            .map(|stats| {
                Json::object([
                    (
                        "certificate_sha256",
                        Json::Str(stats.certificate_sha256.clone()),
                    ),
                    ("theorem_step", Json::UInt(stats.theorem_step)),
                    ("step_count", Json::UInt(stats.step_count)),
                    ("blob_count", Json::UInt(stats.blob_count)),
                    ("blob_bytes", Json::UInt(stats.blob_bytes)),
                    ("lrat_lines", Json::UInt(stats.lrat_lines)),
                ])
            })
            .unwrap_or(Json::Null);
        let theorem = self
            .theorem
            .as_ref()
            .map(|theorem| {
                Json::object([
                    ("theorem_digest", Json::Str(theorem.theorem_digest.clone())),
                    ("proposition", Json::Str(theorem.proposition.clone())),
                ])
            })
            .unwrap_or(Json::Null);
        let exhaustion = self
            .exhaustion
            .as_ref()
            .map(|ex| {
                Json::object([
                    ("resource", Json::Str(ex.resource.clone())),
                    ("spent", Json::UInt(ex.spent)),
                    ("limit", Json::UInt(ex.limit)),
                ])
            })
            .unwrap_or(Json::Null);
        Json::object([
            ("schema", Json::Str(VERDICT_SCHEMA.to_string())),
            ("accepted", Json::Bool(self.accepted)),
            ("outcome", Json::Str(self.outcome.clone())),
            (
                "reason",
                self.reason.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
            ("input_sha256", Json::Str(self.input_sha256.clone())),
            ("input_bytes", Json::UInt(self.input_bytes)),
            ("decoded", decoded),
            ("theorem", theorem),
            ("budget", budget_to_json(&self.budget)),
            ("exhaustion", exhaustion),
        ])
    }

    pub fn serialize(&self) -> String {
        json::encode(&self.to_json())
    }
}

fn is_lower_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn exact_keys<'a>(
    value: &'a Json,
    expected: &[&str],
    context: &str,
) -> Result<&'a BTreeMap<String, Json>, RefinementError> {
    let map = value.as_obj().ok_or_else(|| {
        RefinementError::new("VerdictMalformed", format!("{context} must be an object"))
    })?;
    for key in expected {
        if !map.contains_key(*key) {
            return err(
                "VerdictMissingField",
                format!("{context} missing field {key:?}"),
            );
        }
    }
    for key in map.keys() {
        if !expected.contains(&key.as_str()) {
            return err(
                "VerdictUnknownField",
                format!("{context} has unknown field {key:?}"),
            );
        }
    }
    Ok(map)
}

fn v_str<'a>(
    map: &'a BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<&'a str, RefinementError> {
    map.get(key).and_then(Json::as_str).ok_or_else(|| {
        RefinementError::new(
            "VerdictMalformed",
            format!("{context}.{key} must be a string"),
        )
    })
}

fn v_u64(map: &BTreeMap<String, Json>, key: &str, context: &str) -> Result<u64, RefinementError> {
    map.get(key).and_then(Json::as_u64).ok_or_else(|| {
        RefinementError::new(
            "VerdictMalformed",
            format!("{context}.{key} must be an unsigned integer"),
        )
    })
}

fn v_bool(map: &BTreeMap<String, Json>, key: &str, context: &str) -> Result<bool, RefinementError> {
    map.get(key).and_then(Json::as_bool).ok_or_else(|| {
        RefinementError::new(
            "VerdictMalformed",
            format!("{context}.{key} must be a boolean"),
        )
    })
}

fn parse_decoded(value: &Json) -> Result<Option<DecodedStats>, RefinementError> {
    if value.is_null() {
        return Ok(None);
    }
    let map = exact_keys(
        value,
        &[
            "certificate_sha256",
            "theorem_step",
            "step_count",
            "blob_count",
            "blob_bytes",
            "lrat_lines",
        ],
        "verdict.decoded",
    )?;
    let digest = v_str(map, "certificate_sha256", "verdict.decoded")?;
    if !is_lower_hex64(digest) {
        return err(
            "VerdictInvariant",
            "decoded.certificate_sha256 is not a lowercase digest",
        );
    }
    Ok(Some(DecodedStats {
        certificate_sha256: digest.to_string(),
        theorem_step: v_u64(map, "theorem_step", "verdict.decoded")?,
        step_count: v_u64(map, "step_count", "verdict.decoded")?,
        blob_count: v_u64(map, "blob_count", "verdict.decoded")?,
        blob_bytes: v_u64(map, "blob_bytes", "verdict.decoded")?,
        lrat_lines: v_u64(map, "lrat_lines", "verdict.decoded")?,
    }))
}

fn parse_theorem(value: &Json) -> Result<Option<TheoremEvidence>, RefinementError> {
    if value.is_null() {
        return Ok(None);
    }
    let map = exact_keys(value, &["theorem_digest", "proposition"], "verdict.theorem")?;
    let digest = v_str(map, "theorem_digest", "verdict.theorem")?;
    if !is_lower_hex64(digest) {
        return err(
            "VerdictInvariant",
            "theorem.theorem_digest is not a lowercase digest",
        );
    }
    let proposition = v_str(map, "proposition", "verdict.theorem")?;
    if proposition.trim().is_empty() {
        return err("VerdictInvariant", "theorem.proposition must not be empty");
    }
    Ok(Some(TheoremEvidence {
        theorem_digest: digest.to_string(),
        proposition: proposition.to_string(),
    }))
}

fn parse_exhaustion(value: &Json) -> Result<Option<BudgetExhaustion>, RefinementError> {
    if value.is_null() {
        return Ok(None);
    }
    let map = exact_keys(value, &["resource", "spent", "limit"], "verdict.exhaustion")?;
    let resource = v_str(map, "resource", "verdict.exhaustion")?;
    if !matches!(resource, "steps" | "blob_bytes" | "lrat_lines") {
        return err(
            "VerdictInvariant",
            "exhaustion.resource is not a known budget dimension",
        );
    }
    let spent = v_u64(map, "spent", "verdict.exhaustion")?;
    let limit = v_u64(map, "limit", "verdict.exhaustion")?;
    if spent <= limit {
        return err(
            "VerdictInvariant",
            "budget exhaustion must record spent > limit",
        );
    }
    Ok(Some(BudgetExhaustion {
        resource: resource.to_string(),
        spent,
        limit,
    }))
}

/// Parse and validate a serialized verdict fail-closed.
pub fn parse_verdict(bytes: &[u8]) -> Result<RefinementVerdict, RefinementError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| RefinementError::new("VerdictMalformed", "verdict is not UTF-8"))?;
    let value = json::parse_exact(bytes)
        .map_err(|error| RefinementError::new("VerdictMalformed", error))?;
    let map = exact_keys(
        &value,
        &[
            "schema",
            "accepted",
            "outcome",
            "reason",
            "input_sha256",
            "input_bytes",
            "decoded",
            "theorem",
            "budget",
            "exhaustion",
        ],
        "verdict",
    )?;
    if v_str(map, "schema", "verdict")? != VERDICT_SCHEMA {
        return err("VerdictSchema", "verdict schema mismatch");
    }
    let accepted = v_bool(map, "accepted", "verdict")?;
    let outcome = v_str(map, "outcome", "verdict")?.to_string();
    if !VERDICT_OUTCOMES.contains(&outcome.as_str()) {
        return err(
            "VerdictInvariant",
            format!("unknown verdict outcome {outcome:?}"),
        );
    }
    let reason = match map.get("reason") {
        Some(Json::Null) => None,
        Some(Json::Str(text)) if !text.trim().is_empty() => Some(text.clone()),
        _ => {
            return err(
                "VerdictMalformed",
                "verdict.reason must be a non-empty string or null",
            )
        }
    };
    let input_sha256 = v_str(map, "input_sha256", "verdict")?.to_string();
    if !is_lower_hex64(&input_sha256) {
        return err(
            "VerdictInvariant",
            "verdict.input_sha256 is not a lowercase digest",
        );
    }
    let input_bytes = v_u64(map, "input_bytes", "verdict")?;
    let decoded = parse_decoded(
        map.get("decoded")
            .ok_or_else(|| RefinementError::new("VerdictMissingField", "missing decoded"))?,
    )?;
    let theorem = parse_theorem(
        map.get("theorem")
            .ok_or_else(|| RefinementError::new("VerdictMissingField", "missing theorem"))?,
    )?;
    let budget_map = exact_keys(
        map.get("budget")
            .ok_or_else(|| RefinementError::new("VerdictMissingField", "missing budget"))?,
        &["max_steps", "max_blob_bytes", "max_lrat_lines"],
        "verdict.budget",
    )?;
    let budget = Budget {
        max_steps: v_u64(budget_map, "max_steps", "verdict.budget")? as usize,
        max_blob_bytes: v_u64(budget_map, "max_blob_bytes", "verdict.budget")? as usize,
        max_lrat_lines: v_u64(budget_map, "max_lrat_lines", "verdict.budget")? as usize,
    };
    let exhaustion = parse_exhaustion(
        map.get("exhaustion")
            .ok_or_else(|| RefinementError::new("VerdictMissingField", "missing exhaustion"))?,
    )?;
    if accepted != (outcome == "accepted") {
        return err(
            "VerdictInvariant",
            "accepted must be true exactly when outcome is accepted",
        );
    }
    if accepted {
        if decoded.is_none() || theorem.is_none() {
            return err(
                "VerdictInvariant",
                "an accepted verdict requires decoded certificate and theorem evidence",
            );
        }
        if reason.is_some() || exhaustion.is_some() {
            return err(
                "VerdictInvariant",
                "an accepted verdict cannot carry a reason or budget exhaustion",
            );
        }
    } else {
        if theorem.is_some() {
            return err(
                "VerdictInvariant",
                "a non-accepted verdict must not carry theorem evidence",
            );
        }
        if reason.is_none() {
            return err(
                "VerdictInvariant",
                "a non-accepted verdict requires a reason",
            );
        }
    }
    if (outcome == "budget_exhausted") != exhaustion.is_some() {
        return err(
            "VerdictInvariant",
            "exhaustion must be present exactly for budget_exhausted",
        );
    }
    let verdict = RefinementVerdict {
        accepted,
        outcome,
        reason,
        input_sha256,
        input_bytes,
        decoded,
        theorem,
        budget,
        exhaustion,
    };
    if json::encode(&verdict.to_json()) != text {
        return err(
            "VerdictNonCanonical",
            "serialized verdict is not the canonical encoding",
        );
    }
    Ok(verdict)
}

// ---------------------------------------------------------------------------
// Obligation matrix
// ---------------------------------------------------------------------------

pub fn generous_budget() -> Budget {
    Budget {
        max_steps: 1 << 20,
        max_blob_bytes: 1 << 24,
        max_lrat_lines: 1 << 20,
    }
}

fn blob_certificate_text() -> String {
    let cnf = Blob::new(BlobKind::Cnf, b"p cnf 1 1\n-1 0\n".to_vec());
    let lrat = Blob::new(BlobKind::Lrat, b"1 -1 0\n".to_vec());
    let step = Step::bitblast(0, cnf.digest(), lrat.digest(), Term::Bool(true));
    Certificate::new(0, vec![step], vec![cnf, lrat])
        .expect("structurally valid blob-bearing certificate")
        .render()
}

fn forward_ref_certificate_text() -> &'static str {
    "tekmerion-native-cert v1\ntheorem 1\nstep 1 sym 2 (eq bv8 (var bv8 x) (var bv8 x))\nstep 2 refl - (eq bv8 (var bv8 x) (var bv8 x))\nend\n"
}

fn refl_cert(id: &str, conclusion: &str) -> String {
    format!("tekmerion-native-cert v1\ntheorem {id}\nstep {id} refl - {conclusion}\nend\n")
}

struct ObligationCase {
    id: &'static str,
    category: &'static str,
    description: &'static str,
    input: Vec<u8>,
    budget: Budget,
    expected_accepted: bool,
    expected_outcome: &'static str,
}

fn obligation_cases() -> Vec<ObligationCase> {
    let generous = generous_budget();
    let mut cases = Vec::new();
    let mut push = |id: &'static str,
                    category: &'static str,
                    description: &'static str,
                    input: Vec<u8>,
                    budget: Budget,
                    expected_accepted: bool,
                    expected_outcome: &'static str| {
        cases.push(ObligationCase {
            id,
            category,
            description,
            input,
            budget,
            expected_accepted,
            expected_outcome,
        });
    };
    let simple = simple_refl_certificate_text();

    // Malformed input.
    push(
        "malformed.non_utf8",
        "malformed_input",
        "non-UTF-8 input bytes cannot decode",
        vec![0xff, 0xfe, 0x00],
        generous,
        false,
        "invalid",
    );
    push(
        "malformed.bad_magic",
        "malformed_input",
        "wrong certificate magic",
        b"not a certificate\n".to_vec(),
        generous,
        false,
        "invalid",
    );
    push(
        "malformed.truncated",
        "malformed_input",
        "missing end record",
        b"tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv8 (var bv8 x) (var bv8 x))\n"
            .to_vec(),
        generous,
        false,
        "invalid",
    );
    push(
        "malformed.trailing_garbage",
        "malformed_input",
        "trailing bytes after canonical end",
        format!("{simple}extra\n").into_bytes(),
        generous,
        false,
        "invalid",
    );
    push(
        "malformed.unknown_record",
        "malformed_input",
        "unknown record line",
        b"tekmerion-native-cert v1\ntheorem 0\nbogus record\nend\n".to_vec(),
        generous,
        false,
        "invalid",
    );
    push(
        "malformed.unknown_term_tag",
        "malformed_input",
        "unknown term tag is outside the restricted trusted fragment",
        refl_cert("0", "(eq bv8 (bogus bv8 x) (var bv8 x))").into_bytes(),
        generous,
        false,
        "unsupported",
    );

    // Integer promotion / numeric bounds.
    push(
        "integer.width_zero",
        "integer_promotion",
        "bit width 0 is outside 1..=64",
        refl_cert("0", "(eq bv0 (var bv0 x) (var bv0 x))").into_bytes(),
        generous,
        false,
        "invalid",
    );
    push(
        "integer.width_65",
        "integer_promotion",
        "bit width 65 is outside 1..=64",
        refl_cert("0", "(eq bv65 (var bv65 x) (var bv65 x))").into_bytes(),
        generous,
        false,
        "invalid",
    );
    push(
        "integer.const_overflow_bv8",
        "integer_promotion",
        "literal 256 does not fit bv8",
        refl_cert("0", "(eq bv8 (const bv8 256) (const bv8 256))").into_bytes(),
        generous,
        false,
        "invalid",
    );
    push(
        "integer.const_u64_overflow",
        "integer_promotion",
        "literal exceeds u64 parsing",
        refl_cert(
            "0",
            "(eq bv64 (const bv64 18446744073709551616) (const bv64 18446744073709551616))",
        )
        .into_bytes(),
        generous,
        false,
        "invalid",
    );
    push(
        "integer.leading_zero_literal",
        "integer_promotion",
        "non-canonical literal with leading zero",
        refl_cert("0", "(eq bv8 (const bv8 01) (const bv8 01))").into_bytes(),
        generous,
        false,
        "invalid",
    );
    push(
        "integer.step_id_u32_overflow",
        "integer_promotion",
        "step id exceeding u32 is refused",
        refl_cert("4294967296", "(eq bv8 (var bv8 x) (var bv8 x))").into_bytes(),
        generous,
        false,
        "invalid",
    );
    push(
        "integer.boundary_bv8_max_accepted",
        "integer_promotion",
        "bv8 maximum literal 255 is accepted as a refl equality",
        refl_cert("0", "(eq bv8 (const bv8 255) (const bv8 255))").into_bytes(),
        generous,
        true,
        "accepted",
    );
    push(
        "integer.boundary_bv64_max_accepted",
        "integer_promotion",
        "bv64 maximum u64 literal is accepted as a refl equality",
        refl_cert(
            "0",
            "(eq bv64 (const bv64 18446744073709551615) (const bv64 18446744073709551615))",
        )
        .into_bytes(),
        generous,
        true,
        "accepted",
    );
    push(
        "integer.boundary_step_id_u32_max_accepted",
        "integer_promotion",
        "step id u32::MAX is accepted",
        refl_cert("4294967295", "(eq bv8 (var bv8 x) (var bv8 x))").into_bytes(),
        generous,
        true,
        "accepted",
    );

    // Dependency validation.
    push(
        "dependency.forward_reference",
        "dependency_validation",
        "forward premise reference parses structurally but check rejects",
        forward_ref_certificate_text().as_bytes().to_vec(),
        generous,
        false,
        "invalid",
    );
    push(
        "dependency.cycle",
        "dependency_validation",
        "premise cycle is refused",
        b"tekmerion-native-cert v1\ntheorem 1\nstep 1 sym 2 (eq bv8 (var bv8 x) (var bv8 x))\nstep 2 sym 1 (eq bv8 (var bv8 x) (var bv8 x))\nend\n"
            .to_vec(),
        generous,
        false,
        "invalid",
    );
    push(
        "dependency.dangling_reference",
        "dependency_validation",
        "premise names a missing step",
        b"tekmerion-native-cert v1\ntheorem 1\nstep 1 sym 9 (eq bv8 (var bv8 x) (var bv8 x))\nend\n"
            .to_vec(),
        generous,
        false,
        "invalid",
    );
    push(
        "dependency.duplicate_step",
        "dependency_validation",
        "duplicate step id",
        b"tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv8 (var bv8 x) (var bv8 x))\nstep 0 refl - (eq bv8 (var bv8 x) (var bv8 x))\nend\n"
            .to_vec(),
        generous,
        false,
        "invalid",
    );
    push(
        "dependency.missing_theorem",
        "dependency_validation",
        "declared theorem step is absent",
        b"tekmerion-native-cert v1\ntheorem 5\nstep 0 refl - (eq bv8 (var bv8 x) (var bv8 x))\nend\n"
            .to_vec(),
        generous,
        false,
        "invalid",
    );
    let missing_blob_cert = {
        let cnf = Blob::new(BlobKind::Cnf, b"p cnf 1 1\n-1 0\n".to_vec());
        let lrat = Blob::new(BlobKind::Lrat, b"1 -1 0\n".to_vec());
        let step = Step::bitblast(0, cnf.digest(), lrat.digest(), Term::Bool(true));
        // Render with no blobs by constructing raw text.
        format!(
            "tekmerion-native-cert v1\ntheorem 0\nstep 0 bitblast {} {} true\nend\n",
            cnf.digest().hex(),
            lrat.digest().hex()
        )
    };
    push(
        "dependency.missing_blob",
        "dependency_validation",
        "bitblast names blobs that are absent",
        missing_blob_cert.into_bytes(),
        generous,
        false,
        "invalid",
    );
    let unknown_blob_cert = {
        let cnf = Blob::new(BlobKind::Cnf, b"p cnf 1 1\n-1 0\n".to_vec());
        format!(
            "tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv8 (var bv8 x) (var bv8 x))\nblob cnf {} {} {}\nend\n",
            cnf.digest().hex(),
            cnf.bytes().len(),
            {
                let mut s = String::new();
                for b in cnf.bytes() {
                    s.push(char::from_digit((b >> 4) as u32, 16).unwrap());
                    s.push(char::from_digit((b & 15) as u32, 16).unwrap());
                }
                s
            }
        )
    };
    push(
        "dependency.unknown_blob",
        "dependency_validation",
        "unreferenced blob is refused",
        unknown_blob_cert.into_bytes(),
        generous,
        false,
        "invalid",
    );
    let blob_kind_mismatch_cert = {
        let cnf_bytes = b"p cnf 1 1\n-1 0\n".to_vec();
        let lrat_bytes = b"1 -1 0\n".to_vec();
        let cnf = Blob::new(BlobKind::Cnf, cnf_bytes.clone());
        let lrat = Blob::new(BlobKind::Lrat, lrat_bytes.clone());
        // Step references swapped digests.
        let step = Step::bitblast(0, lrat.digest(), cnf.digest(), Term::Bool(true));
        match Certificate::new(0, vec![step], vec![cnf.clone(), lrat.clone()]) {
            Ok(cert) => cert.render(),
            Err(_) => {
                // If construction refuses, emulate the raw text with swapped kinds.
                let encode = |bytes: &[u8]| {
                    let mut s = String::new();
                    for b in bytes {
                        s.push(char::from_digit((b >> 4) as u32, 16).unwrap());
                        s.push(char::from_digit((b & 15) as u32, 16).unwrap());
                    }
                    s
                };
                format!(
                    "tekmerion-native-cert v1\ntheorem 0\nstep 0 bitblast {} {} true\nblob cnf {} {} {}\nblob lrat {} {} {}\nend\n",
                    lrat.digest().hex(),
                    cnf.digest().hex(),
                    cnf.digest().hex(),
                    cnf_bytes.len(),
                    encode(&cnf_bytes),
                    lrat.digest().hex(),
                    lrat_bytes.len(),
                    encode(&lrat_bytes)
                )
            }
        }
    };
    push(
        "dependency.blob_kind_mismatch",
        "dependency_validation",
        "blob referenced under the wrong kind",
        blob_kind_mismatch_cert.into_bytes(),
        generous,
        false,
        "invalid",
    );
    let blob_digest_mismatch_cert = format!(
        "tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv8 (var bv8 x) (var bv8 x))\nblob cnf {} 3 000000\nend\n",
        "0".repeat(64)
    );
    push(
        "dependency.blob_digest_mismatch",
        "dependency_validation",
        "declared blob digest does not match payload",
        blob_digest_mismatch_cert.into_bytes(),
        generous,
        false,
        "integrity_failure",
    );
    let cnf = Blob::new(BlobKind::Cnf, b"p cnf 1 1\n-1 0\n".to_vec());
    let blob_length_mismatch_cert = format!(
        "tekmerion-native-cert v1\ntheorem 0\nstep 0 refl - (eq bv8 (var bv8 x) (var bv8 x))\nblob cnf {} {} 00\nend\n",
        cnf.digest().hex(),
        2
    );
    push(
        "dependency.blob_length_mismatch",
        "dependency_validation",
        "declared blob length does not match payload",
        blob_length_mismatch_cert.into_bytes(),
        generous,
        false,
        "integrity_failure",
    );

    // Resource exhaustion.
    push(
        "resource.steps_budget_zero",
        "resource_exhaustion",
        "step budget 0 refuses a one-step certificate without checking",
        simple.as_bytes().to_vec(),
        Budget {
            max_steps: 0,
            ..generous
        },
        false,
        "budget_exhausted",
    );
    let blob_text = blob_certificate_text();
    push(
        "resource.blob_bytes_budget_zero",
        "resource_exhaustion",
        "blob byte budget 0 refuses a blob-bearing certificate",
        blob_text.as_bytes().to_vec(),
        Budget {
            max_blob_bytes: 0,
            ..generous
        },
        false,
        "budget_exhausted",
    );
    push(
        "resource.lrat_lines_budget_zero",
        "resource_exhaustion",
        "LRAT line budget 0 refuses a blob-bearing certificate",
        blob_text.as_bytes().to_vec(),
        Budget {
            max_lrat_lines: 0,
            ..generous
        },
        false,
        "budget_exhausted",
    );
    push(
        "resource.exact_step_budget_accepted",
        "resource_exhaustion",
        "budget equal to the one step is admitted",
        simple.as_bytes().to_vec(),
        Budget {
            max_steps: 1,
            ..generous
        },
        true,
        "accepted",
    );
    cases
}

fn direct_native_check(input: &[u8]) -> Option<(String, String)> {
    let text = std::str::from_utf8(input).ok()?;
    let cert = Certificate::parse(text).ok()?;
    let theorem = check(&cert).ok()?;
    Some((theorem.digest().hex(), theorem.render()))
}

fn accept_path_valid(input: &[u8], verdict: &RefinementVerdict) -> bool {
    if !verdict.accepted || verdict.outcome != "accepted" {
        return false;
    }
    let Some(theorem) = &verdict.theorem else {
        return false;
    };
    let Some(decoded) = &verdict.decoded else {
        return false;
    };
    if verdict.input_sha256 != sha256::hex(input) {
        return false;
    }
    let Some((digest, proposition)) = direct_native_check(input) else {
        return false;
    };
    if theorem.theorem_digest != digest || theorem.proposition != proposition {
        return false;
    }
    let Ok(text) = std::str::from_utf8(input) else {
        return false;
    };
    let Ok(cert) = Certificate::parse(text) else {
        return false;
    };
    decoded.certificate_sha256 == sha256::hex(cert.render().as_bytes())
}

fn serialization_checks(
    accepted_verdict: &RefinementVerdict,
    refused_verdict: &RefinementVerdict,
) -> Vec<Json> {
    let mut checks = Vec::new();
    let accepted_json = accepted_verdict.serialize();
    let refused_json = refused_verdict.serialize();
    let accepted_again = accepted_verdict.serialize();
    let refused_again = refused_verdict.serialize();

    let push = |checks: &mut Vec<Json>, name: &str, passed: bool, detail: &str| {
        checks.push(Json::object([
            ("case", Json::Str(name.to_string())),
            ("passed", Json::Bool(passed)),
            ("detail", Json::Str(detail.to_string())),
        ]));
    };

    push(
        &mut checks,
        "serialize_deterministic_accepted",
        accepted_json == accepted_again,
        "repeated serialization byte-identical",
    );
    push(
        &mut checks,
        "serialize_deterministic_refused",
        refused_json == refused_again,
        "repeated serialization byte-identical",
    );
    let accepted_roundtrip = match parse_verdict(accepted_json.as_bytes()) {
        Ok(parsed) => parsed.serialize() == accepted_json,
        Err(_) => false,
    };
    push(
        &mut checks,
        "parse_roundtrip_accepted",
        accepted_roundtrip,
        "accepted verdict round-trips exact canonical bytes",
    );
    let refused_roundtrip = match parse_verdict(refused_json.as_bytes()) {
        Ok(parsed) => parsed.serialize() == refused_json,
        Err(_) => false,
    };
    push(
        &mut checks,
        "parse_roundtrip_refused",
        refused_roundtrip,
        "refused verdict round-trips exact canonical bytes",
    );

    // Tamper: flip accepted true on a refused verdict.
    let mut tampered = json::parse_exact(refused_json.as_bytes()).expect("verdict json");
    if let Some(map) = tampered.as_obj_mut() {
        map.insert("accepted".to_string(), Json::Bool(true));
    }
    let tamper_refused = parse_verdict(json::encode(&tampered).as_bytes()).is_err();
    push(
        &mut checks,
        "tamper_accepted_true_on_refused",
        tamper_refused,
        "flipping accepted=true without theorem/decoded evidence is refused",
    );

    // Tamper: set theorem null on an accepted verdict.
    let mut tampered = json::parse_exact(accepted_json.as_bytes()).expect("verdict json");
    if let Some(map) = tampered.as_obj_mut() {
        map.insert("theorem".to_string(), Json::Null);
    }
    let tamper_refused = parse_verdict(json::encode(&tampered).as_bytes()).is_err();
    push(
        &mut checks,
        "tamper_theorem_null_on_accepted",
        tamper_refused,
        "accepted verdict without theorem evidence is refused",
    );

    // Tamper: unknown field.
    let mut tampered = json::parse_exact(refused_json.as_bytes()).expect("verdict json");
    if let Some(map) = tampered.as_obj_mut() {
        map.insert("extra".to_string(), Json::Bool(true));
    }
    let tamper_refused = parse_verdict(json::encode(&tampered).as_bytes()).is_err();
    push(
        &mut checks,
        "tamper_unknown_field",
        tamper_refused,
        "unknown verdict field is refused",
    );

    // Truncation and trailing bytes.
    let mut truncated = accepted_json.as_bytes().to_vec();
    truncated.pop();
    let truncation_refused = parse_verdict(&truncated).is_err();
    push(
        &mut checks,
        "truncated_verdict",
        truncation_refused,
        "truncated verdict JSON is refused",
    );
    let mut trailing = accepted_json.as_bytes().to_vec();
    trailing.push(b'\n');
    let trailing_refused = parse_verdict(&trailing).is_err();
    push(
        &mut checks,
        "trailing_bytes_verdict",
        trailing_refused,
        "trailing bytes after verdict JSON are refused",
    );
    let noncanonical = format!(" {accepted_json}");
    let noncanonical_refused = parse_verdict(noncanonical.as_bytes()).is_err();
    push(
        &mut checks,
        "noncanonical_whitespace",
        noncanonical_refused,
        "non-canonical whitespace is refused",
    );

    // Budget exhaustion invariant: changing the outcome without an exhaustion
    // record must fail closed.
    let mut tampered = json::parse_exact(refused_json.as_bytes()).expect("verdict json");
    if let Some(map) = tampered.as_obj_mut() {
        map.insert(
            "outcome".to_string(),
            Json::Str("budget_exhausted".to_string()),
        );
    }
    let exhaustion_refused = parse_verdict(json::encode(&tampered).as_bytes()).is_err();
    push(
        &mut checks,
        "outcome_exhaustion_invariant",
        exhaustion_refused,
        "non-accepted outcome cannot carry theorem evidence",
    );

    checks
}

/// Executable soundness obligations (G3 executable-refinement coverage) for
/// the new arithmetic and acceptance paths integrated by T11.118.19.
///
/// Each obligation exercises the *authoritative replay boundary* of one path:
/// an accepted input must pass its exact independent checker, and a tampered or
/// unguarded input must be refused.  These are executable obligations only;
/// they do not replace the open Lean/HOL formal refinement blocker recorded in
/// `formal_proof_blocker`.
fn g3_acceptance_obligations() -> Vec<Json> {
    use crate::tools::arith_derive::{
        accumulator_solve_report, build_synthetic_certificate, check_certificate, find_certificate,
        AccumulatorCertificate, AccumulatorComponent, BasePoly, Budgets, LinearEquation,
        SolveStatus,
    };
    // The helper is local so the obligation matrix stays self-contained.
    let mut obligations: Vec<Json> = Vec::new();
    let push = |obligations: &mut Vec<Json>,
                id: &str,
                path: &str,
                expected_accepted: bool,
                actual_accepted: bool,
                detail: String| {
        let passed = expected_accepted == actual_accepted;
        obligations.push(Json::object([
            ("obligation_id", Json::Str(id.to_string())),
            ("path", Json::Str(path.to_string())),
            ("expected_accepted", Json::Bool(expected_accepted)),
            ("actual_accepted", Json::Bool(actual_accepted)),
            ("passed", Json::Bool(passed)),
            ("detail", Json::Str(detail)),
        ]));
    };

    // 1. Accumulator certificate production acceptance: a solved combination
    // must replay exactly; a tampered coefficient vector must be refused.
    {
        let mut c1 = LinearEquation::zero();
        c1.add_term(
            crate::tools::arith_derive::Quantity::value("A"),
            BasePoly::constant(1),
        );
        c1.add_term(
            crate::tools::arith_derive::Quantity::value("B"),
            BasePoly::constant(-1),
        );
        let mut c2 = LinearEquation::zero();
        c2.add_term(
            crate::tools::arith_derive::Quantity::value("B"),
            BasePoly::constant(1),
        );
        c2.add_term(
            crate::tools::arith_derive::Quantity::value("C"),
            BasePoly::constant(-1),
        );
        let mut target = LinearEquation::zero();
        target.add_term(
            crate::tools::arith_derive::Quantity::value("A"),
            BasePoly::constant(1),
        );
        target.add_term(
            crate::tools::arith_derive::Quantity::value("C"),
            BasePoly::constant(-1),
        );
        let components = vec![
            AccumulatorComponent {
                label: "c1".to_string(),
                equation: c1,
            },
            AccumulatorComponent {
                label: "c2".to_string(),
                equation: c2,
            },
        ];
        let report = accumulator_solve_report(&components, &target);
        let positive = match &report {
            Ok(report) if report.status == SolveStatus::Solved => {
                let cert = AccumulatorCertificate {
                    components: components.clone(),
                    coefficients: report.coefficients.clone(),
                    target: target.clone(),
                    report: report.clone(),
                };
                cert.check().is_ok()
            }
            _ => false,
        };
        push(
            &mut obligations,
            "G3.ACC.01",
            "accumulator_certificate.replay",
            true,
            positive,
            "synthetic in-span accumulator system must solve and replay".to_string(),
        );
        let mut tampered = report.ok().map(|report| AccumulatorCertificate {
            components: components.clone(),
            coefficients: report.coefficients.clone(),
            target: target.clone(),
            report,
        });
        if let Some(cert) = tampered.as_mut() {
            if let Some(first) = cert.coefficients.first_mut() {
                *first = BasePoly::constant(7);
            }
        }
        let rejected = tampered
            .as_ref()
            .map(|cert| cert.check().is_err())
            .unwrap_or(false);
        push(
            &mut obligations,
            "G3.ACC.02",
            "accumulator_certificate.tamper_refusal",
            false,
            !rejected,
            "a tampered accumulator coefficient vector must never replay".to_string(),
        );
    }

    // 2. Exact linear-certificate finder acceptance: an in-span target is
    // certified; an out-of-span target is refused.
    {
        use crate::tools::arith_derive::{Fraction, LinearForm};
        let fact = LinearForm::zero()
            .with_atom("x", Fraction::one())
            .with_atom("y", Fraction::from_i64(-1));
        let in_span = LinearForm::zero()
            .with_atom("x", Fraction::one())
            .with_atom("y", Fraction::from_i64(-1));
        let out = LinearForm::zero().with_atom("x", Fraction::one());
        let positive = find_certificate(&[fact.clone()], &in_span).is_certified();
        let negative = !find_certificate(&[fact], &out).in_span();
        push(
            &mut obligations,
            "G3.LIN.01",
            "linear_certificate.find_certificate.in_span",
            true,
            positive,
            "an in-span target must produce a certified rational combination".to_string(),
        );
        push(
            &mut obligations,
            "G3.LIN.02",
            "linear_certificate.find_certificate.out_of_span",
            false,
            !negative,
            "an out-of-span target must never be certified".to_string(),
        );
    }

    // 3. Certified DSFB candidate verification: an entailed equality is
    // certified; a false unit relation is refused.
    {
        use crate::tools::arith_derive::{Fraction, LinearForm};
        use crate::tools::arith_derive::{
            MachineSemantics, RelationshipCandidate, VerificationOutcome,
        };
        let fact = LinearForm::zero()
            .with_atom("x", Fraction::one())
            .with_atom("y", Fraction::from_i64(-1));
        let semantics = MachineSemantics::new(vec![fact]);
        let good = RelationshipCandidate::Equality {
            left: "x".to_string(),
            right: "y".to_string(),
        };
        let bad = RelationshipCandidate::Unit {
            atom: Some("x".to_string()),
        };
        let good_accepted = matches!(
            semantics.verify_candidate(&good, &Budgets::default()),
            Ok(VerificationOutcome::Certified { .. })
        );
        let bad_refused = matches!(
            semantics.verify_candidate(&bad, &Budgets::default()),
            Ok(VerificationOutcome::Refused(_)) | Err(_)
        );
        push(
            &mut obligations,
            "G3.DSFB.01",
            "relationship_discovery.verified_equality",
            true,
            good_accepted,
            "a relation entailed by the admissible semantics must be certified".to_string(),
        );
        push(
            &mut obligations,
            "G3.DSFB.02",
            "relationship_discovery.refused_unsound_candidate",
            false,
            !bad_refused,
            "a candidate not entailed by the admissible semantics must be refused".to_string(),
        );
    }

    // 4. Compact arithmetic certificate acceptance: a certificate that checks
    // is accepted; a tampered boundary word must be refused.
    {
        let positive = build_synthetic_certificate(8)
            .ok()
            .map(|cert| check_certificate(&cert).is_ok())
            .unwrap_or(false);
        let rejected = build_synthetic_certificate(8)
            .ok()
            .map(|mut cert| {
                if let Some(step) = cert.local_steps.first_mut() {
                    step.before.word = step.before.word.wrapping_add(1);
                }
                check_certificate(&cert).is_err()
            })
            .unwrap_or(false);
        push(
            &mut obligations,
            "G3.COMPACT.01",
            "compact_certificate.check_certificate.valid",
            true,
            positive,
            "a synthetic width-8 compact arithmetic certificate must pass its exact checker"
                .to_string(),
        );
        push(
            &mut obligations,
            "G3.COMPACT.02",
            "compact_certificate.check_certificate.tamper_refusal",
            false,
            !rejected,
            "a tampered compact certificate boundary must be refused".to_string(),
        );
    }

    // 5. Constant-multiply-mod production acceptance: a full-reduction query
    // parses; a product-bound guard is refused by the same parser.
    {
        let query = include_str!("../../research/dev-corpus/cmul/query_cmul_dev_n6.txt");
        let positive = crate::tools::emit::parse_spec(query).is_ok();
        let bad_query = query.replace("a < p_cmul_dev_n6", "a < 2 EXP 384");
        let negative_refused =
            bad_query != query && crate::tools::emit::parse_spec(&bad_query).is_err();
        push(
            &mut obligations,
            "G3.CMUL.01",
            "emit.parse_spec.full_reduction_cmul",
            true,
            positive,
            "the committed full-reduction cmul query must parse".to_string(),
        );
        push(
            &mut obligations,
            "G3.CMUL.02",
            "emit.parse_spec.product_bound_guard_refusal",
            false,
            !negative_refused,
            "a product-bound `a < 2^w` guard must not be accepted as full modular reduction"
                .to_string(),
        );
    }

    obligations
}

fn g3_acceptance_section() -> Json {
    let obligations = g3_acceptance_obligations();
    let passed = obligations
        .iter()
        .filter(|entry| entry.get_bool("passed") == Some(true))
        .count() as u64;
    let count = obligations.len() as u64;
    Json::object([
        ("schema", Json::Str("tekmerion.g3-acceptance-coverage/v1".to_string())),
        ("scope", Json::Str("Executable soundness obligations for the arithmetic acceptance paths added by T11.118.19; authoritative replay boundaries only, not a formal refinement proof.".to_string())),
        ("obligations", Json::Arr(obligations)),
        ("count", Json::UInt(count)),
        ("passed", Json::UInt(passed)),
        ("all_passed", Json::Bool(passed == count && count > 0)),
        ("formal_refinement_status", Json::Str("open".to_string())),
    ])
}

pub fn build_report() -> Result<Json, RefinementError> {
    let cases = obligation_cases();
    let mut matrix = Vec::new();
    let mut category_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut all_passed = true;
    let mut accept_count = 0u64;
    let mut accept_validated = 0u64;
    let mut reject_count = 0u64;
    let mut reject_never_accepts = 0u64;
    let mut accepted_example: Option<RefinementVerdict> = None;
    let mut refused_example: Option<RefinementVerdict> = None;
    let mut budget_exhausted_example: Option<RefinementVerdict> = None;

    for case in &cases {
        let verdict = accept(&case.input, &case.budget);
        let outcome_ok = verdict.outcome == case.expected_outcome;
        let acceptance_ok = verdict.accepted == case.expected_accepted;
        let mut passed = outcome_ok && acceptance_ok;
        if case.expected_accepted {
            accept_count += 1;
            let validated = accept_path_valid(&case.input, &verdict);
            if validated {
                accept_validated += 1;
            }
            passed = passed && validated;
        } else {
            reject_count += 1;
            let locked = !verdict.accepted && verdict.theorem.is_none();
            if locked {
                reject_never_accepts += 1;
            }
            passed = passed && locked;
        }
        if !passed {
            all_passed = false;
        }
        if verdict.accepted && accepted_example.is_none() {
            accepted_example = Some(verdict.clone());
        }
        if !verdict.accepted && refused_example.is_none() {
            refused_example = Some(verdict.clone());
        }
        if verdict.outcome == "budget_exhausted" && budget_exhausted_example.is_none() {
            budget_exhausted_example = Some(verdict.clone());
        }
        *category_counts
            .entry(case.category.to_string())
            .or_insert(0) += 1;
        matrix.push(Json::object([
            ("obligation_id", Json::Str(case.id.to_string())),
            ("category", Json::Str(case.category.to_string())),
            ("description", Json::Str(case.description.to_string())),
            ("expected_accepted", Json::Bool(case.expected_accepted)),
            (
                "expected_outcome",
                Json::Str(case.expected_outcome.to_string()),
            ),
            ("actual_outcome", Json::Str(verdict.outcome.clone())),
            ("accepted", Json::Bool(verdict.accepted)),
            ("passed", Json::Bool(passed)),
            ("input_sha256", Json::Str(verdict.input_sha256.clone())),
            ("input_bytes", Json::UInt(verdict.input_bytes)),
            (
                "theorem_digest",
                verdict
                    .theorem
                    .as_ref()
                    .map(|t| Json::Str(t.theorem_digest.clone()))
                    .unwrap_or(Json::Null),
            ),
        ]));
    }

    let accepted_example = accepted_example
        .ok_or_else(|| RefinementError::new("Report", "no accepted obligation example"))?;
    let refused_example = refused_example
        .ok_or_else(|| RefinementError::new("Report", "no refused obligation example"))?;
    let serialization = serialization_checks(&accepted_example, &refused_example);
    let serialization_all_passed = serialization
        .iter()
        .all(|entry| entry.get_bool("passed") == Some(true));
    let serialization_count = serialization.len() as u64;
    let serialization_passed = serialization
        .iter()
        .filter(|entry| entry.get_bool("passed") == Some(true))
        .count() as u64;

    // Repeat the whole matrix once to check deterministic verdicts.
    let determinism = cases.iter().all(|case| {
        let a = accept(&case.input, &case.budget);
        let b = accept(&case.input, &case.budget);
        a.serialize() == b.serialize()
    });

    let categories: Vec<Json> = category_counts
        .iter()
        .map(|(category, count)| {
            Json::object([
                ("category", Json::Str(category.clone())),
                ("cases", Json::UInt(*count)),
            ])
        })
        .collect();

    let case_count = matrix.len() as u64;
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "Executable refinement obligation harness around native::Certificate::parse and native::check; not a mechanised Lean/HOL refinement proof and not a TCB expansion."
                    .to_string(),
            ),
        ),
        (
            "refinement_statement",
            Json::Str(REFINEMENT_STATEMENT.to_string()),
        ),
        (
            "obligation_matrix",
            Json::Arr(matrix),
        ),
        ("obligation_count", Json::UInt(case_count)),
        ("categories", Json::Arr(categories)),
        (
            "summary",
            Json::object([
                ("all_passed", Json::Bool(all_passed)),
                ("accept_cases", Json::UInt(accept_count)),
                (
                    "accept_paths_validated_by_native_checker",
                    Json::UInt(accept_validated),
                ),
                ("reject_cases", Json::UInt(reject_count)),
                ("reject_paths_never_accepted", Json::UInt(reject_never_accepts)),
                ("deterministic_verdicts", Json::Bool(determinism)),
            ]),
        ),
        (
            "verdict_serialization",
            Json::object([
                ("checks", Json::Arr(serialization)),
                ("case_count", Json::UInt(serialization_count)),
                ("passed_count", Json::UInt(serialization_passed)),
                ("all_passed", Json::Bool(serialization_all_passed)),
                (
                    "budget_exhausted_example",
                    budget_exhausted_example
                        .map(|verdict| verdict.to_json())
                        .unwrap_or(Json::Null),
                ),
            ]),
        ),
        (
            "g3_acceptance_coverage",
            g3_acceptance_section(),
        ),
        (
            "refinement_boundary",
            Json::object([
                ("decode", Json::Str("native::Certificate::parse (strict canonical certificate parser)".to_string())),
                ("valid", Json::Str("native::check (authoritative pure verdict path)".to_string())),
                ("unverified_native_computation_replaces_kernel", Json::Bool(false)),
                ("tcb_expanded", Json::Bool(false)),
                ("resource_envelope", Json::Str("native::bounded::Budget enforced before native::check".to_string())),
            ]),
        ),
        (
            "formal_proof_blocker",
            Json::object([
                ("status", Json::Str("open".to_string())),
                ("formal_proof_produced", Json::Bool(false)),
                (
                    "lean_model_path",
                    Json::Str("verification/tnps/Ale04.lean".to_string()),
                ),
                (
                    "blocker",
                    Json::Str(
                        "No mechanised theorem connects the Rust implementation (native::Certificate::parse + native::check) to the Lean model in verification/tnps/Ale04.lean. A Lean or HOL refinement proof of the Rust parser/checker (including integer/number parsing and allocation bounds) requires a formal semantics/extraction of the Rust code and a checked correspondence theorem; verification/tnps/README.md records G2/G3 as open. This harness gives executable obligations only and does not replace kernel acceptance."
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "Executable obligation matrix and deterministic verdict harness only; not a formal refinement proof of the Rust checker."
                        .to_string(),
                ),
                Json::Str(
                    "Acceptance is always decided by native::check; the harness adds no rule, no cache and no TCB member."
                        .to_string(),
                ),
                Json::Str(
                    "Resource exhaustion is a declared structural envelope checked before checking, not a real-time memory/CPU cap."
                        .to_string(),
                ),
                Json::Str(
                    "The Lean/HOL formal refinement proof remains an explicit open blocker; no Lean toolchain proof was produced here."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}
