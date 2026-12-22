//! Domain-aware DSFB obstruction classification (T11.127.8).
//!
//! **Not on the verdict path.** This module maps a residual obstruction to the
//! mathematical information needed to eliminate it. It is deterministic and
//! fail-closed: an empty, malformed or unknown-class/unknown-feature input is
//! refused rather than guessed. The nine classes are:
//!
//! 1. `linear_underdetermination` (rational linear obstruction),
//! 2. `range_ambiguity`,
//! 3. `binary_ambiguity`,
//! 4. `integer_ambiguity`,
//! 5. `modular_ambiguity`,
//! 6. `quotient_ambiguity`,
//! 7. `nonlinear_ambiguity`,
//! 8. `iterative_ambiguity`,
//! 9. `conditional_ambiguity`.
//!
//! Rational obstructions (`linear_underdetermination`) are reported separately
//! from true domain obstructions (the other eight classes), and every class maps
//! to a candidate resolution strategy. Classification consumes structured
//! evidence features or committed obstruction dumps/fixtures; it does not
//! parse routine names, moduli, literals or atom names. The report can be
//! attached additively to the existing DSFB/defeater ledger representation as
//! `defeater_ledger_addendum` entries (`claim`, `defeater`, `status`,
//! `history`); the committed `research/defeater-ledger.json` is never edited.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.obstruction-domains/1";
pub const TASK: &str = "T11.127.8";

/// The nine requested mathematical obstruction classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DomainClass {
    LinearUnderdetermination,
    RangeAmbiguity,
    BinaryAmbiguity,
    IntegerAmbiguity,
    ModularAmbiguity,
    QuotientAmbiguity,
    NonlinearAmbiguity,
    IterativeAmbiguity,
    ConditionalAmbiguity,
}

pub const ALL_CLASSES: [DomainClass; 9] = [
    DomainClass::LinearUnderdetermination,
    DomainClass::RangeAmbiguity,
    DomainClass::BinaryAmbiguity,
    DomainClass::IntegerAmbiguity,
    DomainClass::ModularAmbiguity,
    DomainClass::QuotientAmbiguity,
    DomainClass::NonlinearAmbiguity,
    DomainClass::IterativeAmbiguity,
    DomainClass::ConditionalAmbiguity,
];

impl DomainClass {
    /// Stable machine token for reports, tests and ledgers.
    pub fn token(self) -> &'static str {
        match self {
            DomainClass::LinearUnderdetermination => "linear_underdetermination",
            DomainClass::RangeAmbiguity => "range_ambiguity",
            DomainClass::BinaryAmbiguity => "binary_ambiguity",
            DomainClass::IntegerAmbiguity => "integer_ambiguity",
            DomainClass::ModularAmbiguity => "modular_ambiguity",
            DomainClass::QuotientAmbiguity => "quotient_ambiguity",
            DomainClass::NonlinearAmbiguity => "nonlinear_ambiguity",
            DomainClass::IterativeAmbiguity => "iterative_ambiguity",
            DomainClass::ConditionalAmbiguity => "conditional_ambiguity",
        }
    }

    pub fn from_token(token: &str) -> Option<DomainClass> {
        ALL_CLASSES
            .iter()
            .copied()
            .find(|class| class.token() == token)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            DomainClass::LinearUnderdetermination => "linear underdetermination",
            DomainClass::RangeAmbiguity => "range ambiguity",
            DomainClass::BinaryAmbiguity => "binary ambiguity",
            DomainClass::IntegerAmbiguity => "integer ambiguity",
            DomainClass::ModularAmbiguity => "modular ambiguity",
            DomainClass::QuotientAmbiguity => "quotient ambiguity",
            DomainClass::NonlinearAmbiguity => "nonlinear ambiguity",
            DomainClass::IterativeAmbiguity => "iterative ambiguity",
            DomainClass::ConditionalAmbiguity => "conditional ambiguity",
        }
    }

    /// Rational obstructions are separated from true domain obstructions.
    pub fn nature(self) -> &'static str {
        match self {
            DomainClass::LinearUnderdetermination => "rational",
            _ => "domain",
        }
    }

    pub fn is_rational(self) -> bool {
        self.nature() == "rational"
    }

    /// Candidate resolution strategy for this class.
    pub fn resolution(self) -> &'static str {
        match self {
            DomainClass::LinearUnderdetermination => {
                "add an exact rational linear relation (or a supplementary span row) that constrains the witness support; re-run exact obstruction search"
            }
            DomainClass::RangeAmbiguity => {
                "supply an explicit upper/lower bound or nonnegativity/range witness for the residual atom (interval or signedness fact)"
            }
            DomainClass::BinaryAmbiguity => {
                "supply the binary domain x in {0,1} (or a binary bitval/flag lemma such as the limb-wise select or carry identity) and split on the flag only within the split cap"
            }
            DomainClass::IntegerAmbiguity => {
                "supply the integrality/divisibility constraint (d | x or integer rounding witness) and re-check the exact integer relation"
            }
            DomainClass::ModularAmbiguity => {
                "supply the exact congruence relation x = y (mod m) with positive modulus and quotient witness atom"
            }
            DomainClass::QuotientAmbiguity => {
                "supply the explicit quotient/remainder witness and floor-division certificate x = q*d + r, 0 <= r < d"
            }
            DomainClass::NonlinearAmbiguity => {
                "supply the nonlinear product/polynomial decomposition or a checked linearisation (e.g. exact binary-product inequalities)"
            }
            DomainClass::IterativeAmbiguity => {
                "supply the recurrence/induction schema or fixed-point invariant with base and step certificates"
            }
            DomainClass::ConditionalAmbiguity => {
                "supply the binary condition and both branch facts, then case-split on the condition (or use the conditional-select lemma)"
            }
        }
    }

    /// Ordered candidate-resolution steps.
    pub fn resolution_steps(self) -> &'static [&'static str] {
        match self {
            DomainClass::LinearUnderdetermination => &[
                "project the exact obstruction witness onto its support",
                "search a rational linear relation with nonzero witness dot",
                "append the relation and recompute the exact span",
            ],
            DomainClass::RangeAmbiguity => &[
                "extract the atom's admissible numeric range",
                "supply lower/upper bound facts with a nonnegativity or residue witness",
                "recheck interval consistency and exactness",
            ],
            DomainClass::BinaryAmbiguity => &[
                "assert x in {0,1} for the residual binary atom",
                "apply binary-domain propagation or the generic limb-wise select lemma",
                "split on the flag only if it remains free and within the explicit 4-split cap",
            ],
            DomainClass::IntegerAmbiguity => &[
                "separate the rational relaxation from the integer lattice constraint",
                "supply integrality/divisibility with an exact witness",
                "recheck the integer relation and divisibility closure",
            ],
            DomainClass::ModularAmbiguity => &[
                "identify the positive modulus and residue difference",
                "supply the congruence fact plus an explicit quotient witness atom",
                "verify exact modular consistency and combine congruences",
            ],
            DomainClass::QuotientAmbiguity => &[
                "identify dividend, positive divisor, quotient and remainder",
                "derive and check the exact floor-division certificate",
                "propagate the quotient/remainder bounds",
            ],
            DomainClass::NonlinearAmbiguity => &[
                "detect the monomial outside the linear fragment",
                "supply a checked product/polynomial relation or exact linearisation",
                "re-enter the exact linear/domain propagation with the new fact",
            ],
            DomainClass::IterativeAmbiguity => &[
                "identify the recurrence or loop fixed point",
                "supply base/step induction or invariant certificates",
                "instantiate the generic induction schema",
            ],
            DomainClass::ConditionalAmbiguity => &[
                "identify the binary condition and both branch facts",
                "case-split on the condition or apply the conditional-select lemma",
                "verify both branches and retain the split within the cap",
            ],
        }
    }
}

/// Typed failure from the classifier / parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassifierError {
    UnknownClassToken { token: String },
    UnknownFeature { feature: String },
    UnknownEvidence { id: String, detail: String },
    Malformed { source: String, detail: String },
    Io { path: String, detail: String },
}

impl fmt::Display for ClassifierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClassifierError::UnknownClassToken { token } => {
                write!(f, "unknown obstruction class token {token:?}")
            }
            ClassifierError::UnknownFeature { feature } => {
                write!(f, "unknown obstruction feature {feature:?}")
            }
            ClassifierError::UnknownEvidence { id, detail } => {
                write!(f, "obstruction {id:?} cannot be classified: {detail}")
            }
            ClassifierError::Malformed { source, detail } => {
                write!(f, "malformed obstruction source {source}: {detail}")
            }
            ClassifierError::Io { path, detail } => write!(f, "cannot read {path}: {detail}"),
        }
    }
}

impl std::error::Error for ClassifierError {}

fn err<T>(error: ClassifierError) -> Result<T, ClassifierError> {
    Err(error)
}

/// Normalized deterministic evidence for one residual obstruction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObstructionEvidence {
    pub id: String,
    pub source: String,
    /// Normalized domain feature tokens from the fixed vocabulary below.
    pub features: BTreeSet<String>,
    /// Whether an exact rational linear witness is recorded for this residual.
    pub rational_linear_witness: bool,
    pub summary: String,
}

/// Closed feature vocabulary accepted by the deterministic classifier.
pub const KNOWN_FEATURES: &[&str] = &[
    "linear",
    "range",
    "binary",
    "integer",
    "modular",
    "quotient",
    "nonlinear",
    "iterative",
    "conditional",
    "select_flag",
    "carry",
    "bounds_missing",
    "congruence",
    "product",
    "recurrence",
    "correction",
];

/// One deterministic classification result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Classification {
    pub class: DomainClass,
    pub nature: &'static str,
    pub rule: String,
    pub matched_features: Vec<String>,
    pub rational_linear_witness: bool,
    pub candidate_resolution: &'static str,
    pub resolution_steps: Vec<&'static str>,
}

/// Numeric precedence: more specific domain information outranks a generic
/// linear/range gap. Ties are impossible because the class is selected by the
/// first matching feature in this fixed order.
fn class_priority(class: DomainClass) -> u8 {
    match class {
        DomainClass::NonlinearAmbiguity => 0,
        DomainClass::IterativeAmbiguity => 1,
        DomainClass::ConditionalAmbiguity => 2,
        DomainClass::QuotientAmbiguity => 3,
        DomainClass::ModularAmbiguity => 4,
        DomainClass::IntegerAmbiguity => 5,
        DomainClass::BinaryAmbiguity => 6,
        DomainClass::RangeAmbiguity => 7,
        DomainClass::LinearUnderdetermination => 8,
    }
}

fn feature_class(feature: &str) -> Option<DomainClass> {
    Some(match feature {
        "nonlinear" | "product" => DomainClass::NonlinearAmbiguity,
        "iterative" | "recurrence" => DomainClass::IterativeAmbiguity,
        "conditional" | "select_flag" | "correction" => DomainClass::ConditionalAmbiguity,
        "quotient" => DomainClass::QuotientAmbiguity,
        "modular" | "congruence" => DomainClass::ModularAmbiguity,
        "integer" => DomainClass::IntegerAmbiguity,
        "binary" | "carry" => DomainClass::BinaryAmbiguity,
        "range" | "bounds_missing" => DomainClass::RangeAmbiguity,
        "linear" => DomainClass::LinearUnderdetermination,
        _ => return None,
    })
}

/// Deterministically classify normalized evidence. Fail-closed on unknown
/// feature tokens or evidence that carries neither features nor a rational
/// linear witness.
pub fn classify_evidence(
    evidence: &ObstructionEvidence,
) -> Result<Classification, ClassifierError> {
    if evidence.id.trim().is_empty() {
        return err(ClassifierError::UnknownEvidence {
            id: evidence.id.clone(),
            detail: "empty obstruction id".to_string(),
        });
    }
    for feature in &evidence.features {
        if !KNOWN_FEATURES.contains(&feature.as_str()) {
            return err(ClassifierError::UnknownFeature {
                feature: feature.clone(),
            });
        }
        if feature_class(feature).is_none() {
            return err(ClassifierError::UnknownFeature {
                feature: feature.clone(),
            });
        }
    }
    let mut candidates: Vec<(u8, DomainClass, Vec<String>)> = Vec::new();
    for class in ALL_CLASSES {
        let matched: Vec<String> = evidence
            .features
            .iter()
            .filter(|feature| feature_class(feature) == Some(class))
            .cloned()
            .collect();
        if !matched.is_empty() {
            candidates.push((class_priority(class), class, matched));
        }
    }
    if candidates.is_empty() {
        if evidence.rational_linear_witness {
            let class = DomainClass::LinearUnderdetermination;
            return Ok(Classification {
                class,
                nature: class.nature(),
                rule: "rational-linear-witness-without-domain-feature".to_string(),
                matched_features: vec![],
                rational_linear_witness: true,
                candidate_resolution: class.resolution(),
                resolution_steps: class.resolution_steps().to_vec(),
            });
        }
        return err(ClassifierError::UnknownEvidence {
            id: evidence.id.clone(),
            detail: "no domain feature and no rational linear witness recorded".to_string(),
        });
    }
    candidates.sort_by_key(|(priority, _, _)| *priority);
    let (_, class, matched) = candidates.into_iter().next().unwrap();
    Ok(Classification {
        class,
        nature: class.nature(),
        rule: format!(
            "deterministic-feature-precedence:{}+({})",
            class.token(),
            matched.join(",")
        ),
        matched_features: matched,
        rational_linear_witness: evidence.rational_linear_witness,
        candidate_resolution: class.resolution(),
        resolution_steps: class.resolution_steps().to_vec(),
    })
}

/// Classify a raw class token; unknown tokens are refused.
pub fn classify_token(token: &str) -> Result<DomainClass, ClassifierError> {
    DomainClass::from_token(token).ok_or_else(|| ClassifierError::UnknownClassToken {
        token: token.to_string(),
    })
}

// ---------------------------------------------------------------------------
// Structured extraction from committed obstruction dumps and fixtures
// ---------------------------------------------------------------------------

fn feature_set(features: &[&str]) -> BTreeSet<String> {
    features.iter().map(|f| (*f).to_string()).collect()
}

fn branch_item_evidence(
    source_name: &str,
    index: usize,
    item: &Json,
    is_binary_array: bool,
) -> Result<ObstructionEvidence, ClassifierError> {
    let atom = item
        .get("atom")
        .and_then(Json::as_i64)
        .map(|a| a.to_string())
        .or_else(|| item.get_str("name").map(str::to_string))
        .unwrap_or_else(|| format!("#{index}"));
    let kind = item.get_str("kind").unwrap_or("");
    let classification = item.get_str("classification").unwrap_or("");
    let mut features = BTreeSet::new();
    if is_binary_array {
        if kind == "bitval" {
            features.insert("binary".to_string());
            if item.get_bool("select_flag_pair") == Some(true) {
                features.insert("conditional".to_string());
            }
        } else {
            return err(ClassifierError::UnknownEvidence {
                id: format!("{source_name}:binary:{atom}"),
                detail: format!("unexpected binary residual kind {kind:?}"),
            });
        }
    } else {
        match kind {
            "input_limb" => {
                let bounds_present = item
                    .get("bounds")
                    .map(|b| !matches!(b, Json::Null))
                    .unwrap_or(false);
                if bounds_present {
                    features.insert("linear".to_string());
                } else {
                    features.insert("range".to_string());
                    features.insert("bounds_missing".to_string());
                }
            }
            "word_or_mask_operation" => {
                features.insert("range".to_string());
            }
            "bitval" => {
                features.insert("binary".to_string());
            }
            _ => {
                return err(ClassifierError::UnknownEvidence {
                    id: format!("{source_name}:nonbinary:{atom}"),
                    detail: format!("unexpected nonbinary residual kind {kind:?}"),
                });
            }
        }
    }
    Ok(ObstructionEvidence {
        id: format!(
            "{source_name}:{}:{atom}",
            if is_binary_array {
                "binary"
            } else {
                "nonbinary"
            }
        ),
        source: source_name.to_string(),
        features,
        rational_linear_witness: true,
        summary: format!("branch residual kind={kind} classification={classification}"),
    })
}

fn parse_branch_explanation(
    source_name: &str,
    bytes: &[u8],
) -> Result<(Vec<ObstructionEvidence>, usize), ClassifierError> {
    let doc = json::parse_exact(bytes).map_err(|error| ClassifierError::Malformed {
        source: source_name.to_string(),
        detail: error,
    })?;
    let branch = doc
        .get("branch_obstruction")
        .ok_or_else(|| ClassifierError::Malformed {
            source: source_name.to_string(),
            detail: "missing branch_obstruction".to_string(),
        })?;
    let residual = branch
        .get("residual")
        .ok_or_else(|| ClassifierError::Malformed {
            source: source_name.to_string(),
            detail: "missing branch_obstruction.residual".to_string(),
        })?;
    let binary =
        residual
            .get_array("binary_bitval_atoms")
            .ok_or_else(|| ClassifierError::Malformed {
                source: source_name.to_string(),
                detail: "missing residual.binary_bitval_atoms".to_string(),
            })?;
    let nonbinary =
        residual
            .get_array("nonbinary_bad_atoms")
            .ok_or_else(|| ClassifierError::Malformed {
                source: source_name.to_string(),
                detail: "missing residual.nonbinary_bad_atoms".to_string(),
            })?;
    let mut out = Vec::new();
    for (index, item) in binary.iter().enumerate() {
        out.push(branch_item_evidence(source_name, index, item, true)?);
    }
    for (index, item) in nonbinary.iter().enumerate() {
        out.push(branch_item_evidence(source_name, index, item, false)?);
    }
    Ok((out, 0))
}

fn text_features(text: &str) -> BTreeSet<String> {
    let lower = text.to_ascii_lowercase();
    let mut features = BTreeSet::new();
    let rules: &[(&str, &[&str])] = &[
        (
            "nonlinear",
            &["nonlinear", "polynomial", "product", "multiply"],
        ),
        (
            "iterative",
            &[
                "recurrence",
                "iterative",
                "iteration",
                "induction",
                "fixed point",
                "fixed-point",
                "loop",
                "phase",
                "assembly",
            ],
        ),
        (
            "conditional",
            &["conditional", "select", "branch", "correction", "if "],
        ),
        ("quotient", &["quotient", "division", "div ", "floor"]),
        (
            "modular",
            &["modular", "modulus", "congruence", "remainder", "mod "],
        ),
        (
            "integer",
            &["integer", "divisib", "parity", "rounding", "round "],
        ),
        (
            "binary",
            &[
                "binary",
                "bitval",
                "bit value",
                "boolean",
                "carry bit",
                "flag bit",
            ],
        ),
        (
            "range",
            &[
                "range", "bound", "overflow", "unsigned", "signed", "mask", "shift", "width",
            ],
        ),
        (
            "linear",
            &[
                "linear", "span", "relation", "subspace", "basis", "witness", "affine",
            ],
        ),
    ];
    for (feature, needles) in rules {
        if needles.iter().any(|needle| lower.contains(needle)) {
            features.insert((*feature).to_string());
        }
    }
    features
}

fn parse_dsfb_evidence(
    source_name: &str,
    bytes: &[u8],
) -> Result<(Vec<ObstructionEvidence>, usize), ClassifierError> {
    let doc = json::parse_exact(bytes).map_err(|error| ClassifierError::Malformed {
        source: source_name.to_string(),
        detail: error,
    })?;
    let candidates = doc
        .get_array("candidates")
        .ok_or_else(|| ClassifierError::Malformed {
            source: source_name.to_string(),
            detail: "missing candidates array".to_string(),
        })?;
    let mut out = Vec::new();
    let mut skipped = 0usize;
    for (index, candidate) in candidates.iter().enumerate() {
        let status = candidate.get_str("status").unwrap_or("");
        if status != "refused" {
            skipped += 1;
            continue;
        }
        let id = candidate
            .get_i64("candidate")
            .map(|c| c.to_string())
            .unwrap_or_else(|| index.to_string());
        let kind = candidate.get_str("kind").unwrap_or("");
        let refusal_kind = candidate
            .get("refusal")
            .and_then(|r| r.get_str("kind"))
            .unwrap_or("");
        let features = match kind {
            "bounds" | "carry_bound" => feature_set(&["range"]),
            "product_decomposition" => feature_set(&["nonlinear"]),
            "congruence" => {
                if refusal_kind == "needs_quotient_witness" {
                    feature_set(&["quotient"])
                } else {
                    feature_set(&["modular"])
                }
            }
            "inductive_recurrence" | "opaque_recurrence" => feature_set(&["iterative"]),
            "conditional_correction" | "correction" => feature_set(&["conditional"]),
            "unit" | "affine_conservation" | "affine" => feature_set(&["linear"]),
            "divide" | "division" | "quotient" => feature_set(&["quotient"]),
            "binary" | "bitval" => feature_set(&["binary"]),
            "integer" | "divisibility" => feature_set(&["integer"]),
            _ => {
                return err(ClassifierError::UnknownEvidence {
                    id: format!("{source_name}:candidate:{id}"),
                    detail: format!("unknown DSFB candidate kind {kind:?}"),
                })
            }
        };
        out.push(ObstructionEvidence {
            id: format!("{source_name}:candidate:{id}"),
            source: source_name.to_string(),
            features,
            rational_linear_witness: kind == "unit"
                || kind == "affine"
                || kind == "affine_conservation",
            summary: format!("DSFB refused candidate kind={kind} refusal={refusal_kind}"),
        });
    }
    Ok((out, skipped))
}

fn collect_strings(value: &Json, keys: &[&str], out: &mut Vec<String>) {
    for key in keys {
        if let Some(text) = value.get_str(key) {
            if !text.trim().is_empty() {
                out.push(text.to_string());
            }
        }
    }
    if let Some(obj) = value.as_obj() {
        let _ = obj;
    }
}

fn parse_failure_record(
    source_name: &str,
    file_stem: &str,
    doc: &Json,
) -> Result<Option<ObstructionEvidence>, ClassifierError> {
    let record_class = doc.get_str("record_class").unwrap_or("");
    match record_class {
        "observation" => {
            let outcome = doc.get("outcome").cloned().unwrap_or(Json::Null);
            let outcome_type = outcome.get_str("type").unwrap_or("");
            if outcome_type != "residual" && outcome_type != "typed_residual" {
                return Ok(None);
            }
            let mut parts = Vec::new();
            collect_strings(&outcome, &["residual", "detail", "statement"], &mut parts);
            if let Some(observation) = doc.get("observation") {
                collect_strings(
                    observation,
                    &["residual", "named_residual", "named_gap", "refusal"],
                    &mut parts,
                );
            }
            let text = parts.join(" ");
            if text.trim().is_empty() {
                return err(ClassifierError::Malformed {
                    source: format!("{source_name}:{file_stem}"),
                    detail: "residual observation has no residual/detail text".to_string(),
                });
            }
            let mut features = text_features(&text);
            if features.is_empty() {
                features.insert("linear".to_string());
            }
            Ok(Some(ObstructionEvidence {
                id: format!("{source_name}:{file_stem}"),
                source: source_name.to_string(),
                features,
                rational_linear_witness: true,
                summary: text,
            }))
        }
        "diagnosis" => {
            let kind = doc.get_str("kind").unwrap_or("");
            if kind != "mathematical_residual" {
                return Ok(None);
            }
            let rationale = doc.get_str("rationale").unwrap_or("");
            if rationale.trim().is_empty() {
                return err(ClassifierError::Malformed {
                    source: format!("{source_name}:{file_stem}"),
                    detail: "mathematical_residual diagnosis has empty rationale".to_string(),
                });
            }
            let mut features = text_features(rationale);
            if features.is_empty() {
                features.insert("linear".to_string());
            }
            Ok(Some(ObstructionEvidence {
                id: format!("{source_name}:{file_stem}"),
                source: source_name.to_string(),
                features,
                rational_linear_witness: true,
                summary: rationale.to_string(),
            }))
        }
        _ => Ok(None),
    }
}

fn parse_failure_store(
    source_name: &str,
    dir: &Path,
) -> Result<(Vec<ObstructionEvidence>, usize), ClassifierError> {
    let mut out = Vec::new();
    let mut skipped = 0usize;
    for sub in ["events", "diagnoses", "negative"] {
        let path = dir.join(sub);
        let entries = match fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        let mut files: Vec<_> = entries
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        files.sort();
        for file in files {
            let bytes = fs::read(&file).map_err(|error| ClassifierError::Io {
                path: file.display().to_string(),
                detail: error.to_string(),
            })?;
            let doc = json::parse_exact(&bytes).map_err(|error| ClassifierError::Malformed {
                source: file.display().to_string(),
                detail: error,
            })?;
            let stem = file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown");
            match parse_failure_record(source_name, stem, &doc)? {
                Some(evidence) => out.push(evidence),
                None => skipped += 1,
            }
        }
    }
    Ok((out, skipped))
}

// ---------------------------------------------------------------------------
// Committed source registry and report
// ---------------------------------------------------------------------------

pub const COMMITTED_BRANCH_DUMPS: &[(&str, &str)] = &[
    (
        "branch19",
        "research/receipts/t11_134_14-measurements/branch19_branch_obstruction_explanation.json",
    ),
    (
        "run11",
        "research/receipts/t11_134_14-measurements/run11_branch_obstruction_explanation.json",
    ),
    (
        "run7",
        "research/receipts/t11_134_14-measurements/run7_branch_obstruction_explanation.json",
    ),
];

pub const COMMITTED_DSFB_EVIDENCE: (&str, &str) = (
    "xcii744_dsfb_evidence",
    "research/receipts/xcii744-dsfb-discovery-evidence.json",
);

pub const COMMITTED_FAILURE_STORE: (&str, &str) = ("failure_store", "research/failures");

struct SourceReport {
    name: String,
    path: String,
    sha256: String,
    items: Vec<ObstructionEvidence>,
    skipped: usize,
}

impl SourceReport {
    fn to_json(&self) -> Result<Json, ClassifierError> {
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        for class in ALL_CLASSES {
            counts.insert(class.token().to_string(), 0);
        }
        let mut rational = 0u64;
        let mut domain = 0u64;
        for item in &self.items {
            let classification = classify_evidence(item)?;
            *counts
                .entry(classification.class.token().to_string())
                .or_insert(0) += 1;
            if classification.class.is_rational() {
                rational += 1;
            } else {
                domain += 1;
            }
        }
        Ok(Json::object([
            ("name", Json::Str(self.name.clone())),
            ("path", Json::Str(self.path.clone())),
            ("sha256", Json::Str(self.sha256.clone())),
            ("items_classified", Json::UInt(self.items.len() as u64)),
            ("skipped_not_obstruction", Json::UInt(self.skipped as u64)),
            (
                "counts_by_class",
                Json::Obj(
                    counts
                        .into_iter()
                        .map(|(k, v)| (k, Json::UInt(v)))
                        .collect(),
                ),
            ),
            ("rational_obstructions", Json::UInt(rational)),
            ("domain_obstructions", Json::UInt(domain)),
        ]))
    }
}

fn hash_bytes_or_path(
    root: &Path,
    relative: &str,
    is_dir: bool,
) -> Result<String, ClassifierError> {
    if is_dir {
        // Deterministic digest over sorted file names and their bytes.
        let dir = root.join(relative);
        let mut files = Vec::new();
        fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, std::path::PathBuf)>) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, base, out);
                } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    let rel = path
                        .strip_prefix(base)
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    out.push((rel, path));
                }
            }
        }
        walk(&dir, &dir, &mut files);
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut payload = Vec::new();
        for (rel, path) in files {
            let bytes = fs::read(&path).map_err(|error| ClassifierError::Io {
                path: path.display().to_string(),
                detail: error.to_string(),
            })?;
            payload.extend_from_slice(rel.as_bytes());
            payload.push(0);
            payload.extend_from_slice(bytes.as_slice());
            payload.push(0);
        }
        Ok(sha256::hex(&payload))
    } else {
        let bytes = fs::read(root.join(relative)).map_err(|error| ClassifierError::Io {
            path: relative.to_string(),
            detail: error.to_string(),
        })?;
        Ok(sha256::hex(&bytes))
    }
}

/// Build the deterministic report over committed obstruction dumps, DSFB
/// evidence and the committed failure store, separated into rational and domain
/// obstructions, with a defeater-ledger-compatible addendum.
pub fn build_report(root: &Path) -> Result<Json, ClassifierError> {
    let mut sources: Vec<SourceReport> = Vec::new();
    for (name, relative) in COMMITTED_BRANCH_DUMPS {
        let path = root.join(relative);
        let bytes = fs::read(&path).map_err(|error| ClassifierError::Io {
            path: relative.to_string(),
            detail: error.to_string(),
        })?;
        let digest = sha256::hex(&bytes);
        let (items, skipped) = parse_branch_explanation(name, &bytes)?;
        sources.push(SourceReport {
            name: (*name).to_string(),
            path: (*relative).to_string(),
            sha256: digest,
            items,
            skipped,
        });
    }
    {
        let (name, relative) = COMMITTED_DSFB_EVIDENCE;
        let path = root.join(relative);
        let bytes = fs::read(&path).map_err(|error| ClassifierError::Io {
            path: relative.to_string(),
            detail: error.to_string(),
        })?;
        let digest = sha256::hex(&bytes);
        let (items, skipped) = parse_dsfb_evidence(name, &bytes)?;
        sources.push(SourceReport {
            name: name.to_string(),
            path: relative.to_string(),
            sha256: digest,
            items,
            skipped,
        });
    }
    {
        let (name, relative) = COMMITTED_FAILURE_STORE;
        let dir = root.join(relative);
        let digest = hash_bytes_or_path(root, relative, true)?;
        let (items, skipped) = parse_failure_store(name, &dir)?;
        sources.push(SourceReport {
            name: name.to_string(),
            path: relative.to_string(),
            sha256: digest,
            items,
            skipped,
        });
    }

    // Aggregate totals.
    let mut total_counts: BTreeMap<DomainClass, u64> = BTreeMap::new();
    for class in ALL_CLASSES {
        total_counts.insert(class, 0);
    }
    let mut total_items = 0u64;
    let mut total_skipped = 0u64;
    let mut rational = 0u64;
    let mut domain = 0u64;
    let mut source_json = Vec::new();
    for source in &sources {
        source_json.push(source.to_json()?);
        total_items += source.items.len() as u64;
        total_skipped += source.skipped as u64;
        for item in &source.items {
            let classification = classify_evidence(item)?;
            *total_counts.entry(classification.class).or_insert(0) += 1;
            if classification.class.is_rational() {
                rational += 1;
            } else {
                domain += 1;
            }
        }
    }
    let observed: Vec<DomainClass> = total_counts
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(class, _)| *class)
        .collect();
    let unobserved: Vec<DomainClass> = ALL_CLASSES
        .iter()
        .copied()
        .filter(|class| total_counts.get(class).copied().unwrap_or(0) == 0)
        .collect();

    let classes_json: Vec<Json> = ALL_CLASSES
        .iter()
        .map(|class| {
            Json::object([
                ("token", Json::Str(class.token().to_string())),
                ("name", Json::Str(class.display_name().to_string())),
                ("nature", Json::Str(class.nature().to_string())),
                (
                    "candidate_resolution",
                    Json::Str(class.resolution().to_string()),
                ),
                (
                    "resolution_steps",
                    Json::Arr(
                        class
                            .resolution_steps()
                            .iter()
                            .map(|s| Json::Str((*s).to_string()))
                            .collect(),
                    ),
                ),
            ])
        })
        .collect();

    let addendum: Vec<Json> = ALL_CLASSES
        .iter()
        .filter_map(|class| {
            let count = total_counts.get(class).copied().unwrap_or(0);
            if count == 0 {
                return None;
            }
            Some(Json::object([
                (
                    "claim",
                    Json::Str(format!(
                        "Residual obstructions classified as {} have the candidate resolution: {}",
                        class.token(),
                        class.resolution()
                    )),
                ),
                (
                    "defeater",
                    Json::Str(
                        "The class is assigned deterministically from recorded features; no causal proof, resolution or optimality is claimed."
                            .to_string(),
                    ),
                ),
                ("status", Json::Str("open".to_string())),
                (
                    "history",
                    Json::Arr(vec![Json::object([
                        ("date", Json::Str("2026-12-22".to_string())),
                        ("status", Json::Str("open".to_string())),
                    ])]),
                ),
                ("class", Json::Str(class.token().to_string())),
                ("nature", Json::Str(class.nature().to_string())),
                ("count", Json::UInt(count)),
            ]))
        })
        .collect();

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native Rust deterministic classifier over committed obstruction dumps and fixtures; diagnostic only, not on the verdict path"
                    .to_string(),
            ),
        ),
        ("classes", Json::Arr(classes_json)),
        ("sources", Json::Arr(source_json)),
        (
            "totals",
            Json::object([
                ("items_classified", Json::UInt(total_items)),
                ("skipped_not_obstruction", Json::UInt(total_skipped)),
                (
                    "counts_by_class",
                    Json::Obj(
                        total_counts
                            .iter()
                            .map(|(class, count)| {
                                (class.token().to_string(), Json::UInt(*count))
                            })
                            .collect(),
                    ),
                ),
                ("rational_obstructions", Json::UInt(rational)),
                ("domain_obstructions", Json::UInt(domain)),
                (
                    "classes_observed",
                    Json::Arr(
                        observed
                            .iter()
                            .map(|class| Json::Str(class.token().to_string()))
                            .collect(),
                    ),
                ),
                (
                    "classes_not_observed",
                    Json::Arr(
                        unobserved
                            .iter()
                            .map(|class| Json::Str(class.token().to_string()))
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "defeater_ledger_addendum",
            Json::Arr(addendum),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "Classification uses deterministic structured features/keywords; it does not prove that the named resolution exists or is cheap."
                        .to_string(),
                ),
                Json::Str(
                    "Committed branch dumps and DSFB evidence contain no integer- or modular-labelled residual; those classes are covered by synthetic tests and are reported as not observed over committed fixtures."
                        .to_string(),
                ),
                Json::Str(
                    "No HOL Light/proof build or protected path was used; the defeater ledger is not edited and the addendum is additive report data."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}
