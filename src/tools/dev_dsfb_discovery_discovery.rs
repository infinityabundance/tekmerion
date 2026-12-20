//! Native Rust port of `dev/dsfb_discovery/discovery.py` (T11.131.7e).
//!
//! Specification-level failure-driven discovery prototype over a known variant
//! population. Reads the content-addressed failure store and the committed
//! XCII.464 manifest; receipt paths are existence-checked only. No proof text,
//! kernel log, object file, network or kernel verdict is touched.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::failure_store::FailureStore;
use crate::tools::json::{self, Json};
use crate::tools::py_json::J;

pub const SUBSTITUTION_OPERATOR: &str = "instruction_substitution";
pub const SCHEDULE_OPERATOR: &str = "schedule_reordering";
pub const REGISTER_OPERATOR: &str = "register_permutation";

pub const R_ORDER: &[&str] = &["R0", "R1", "R2", "R3", "R4"];
pub const RESIDUAL_PRIORITY: &[&str] = &["R4", "R1", "R3", "R2"];

pub const XOR_ONLY_SUBSTITUTION_INDICES: &[i64] = &[6, 7, 8, 13, 15, 21, 29, 30, 31, 34, 36, 43];
pub const BOTH_LEA_SUBSTITUTED_INDICES: &[i64] = &[0, 1, 2, 9, 10, 11, 24, 27, 40, 42, 49];
pub const SCHEDULE_REFUSED_INDICES: &[i64] = &[0, 16, 35, 36, 37, 38, 39, 40, 41];

pub const IDENTITY_CERTIFICATES: &[(&str, &str)] = &[
    (
        "ADD_ASSOC",
        "((a + b) + c) = (a + (b + c))  [associativity of addition]",
    ),
    ("ADD_COMM", "(a + b) = (b + a)  [commutativity of addition]"),
    (
        "WORD_ADD_ASSOC",
        "((a + b) + c) = (a + (b + c))  [64-bit word modular addition]",
    ),
    (
        "WORD_ADD_COMM",
        "(a + b) = (b + a)  [64-bit word modular addition]",
    ),
];

pub fn r_level_info(level: &str) -> Option<(&'static str, i64)> {
    Some(match level {
        "R0" => ("obligation", 0),
        "R1" => ("structural", 1),
        "R2" => ("derivation", 2),
        "R3" => ("representation", 3),
        "R4" => ("capability", 4),
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsfbError(pub String);

impl std::fmt::Display for DsfbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub key: String,
    pub source: String,
    pub r_level: String,
    pub reason: String,
    pub markers: Vec<String>,
    pub operator: Option<String>,
    pub index: Option<i64>,
    pub split: String,
    pub detail: String,
}

impl Failure {
    pub fn level_name(&self) -> &'static str {
        r_level_info(&self.r_level)
            .map(|(name, _)| name)
            .unwrap_or("")
    }

    pub fn level_rank(&self) -> i64 {
        r_level_info(&self.r_level)
            .map(|(_, rank)| rank)
            .unwrap_or(0)
    }

    pub fn to_j(&self) -> J {
        J::obj(vec![
            ("key", J::str(self.key.clone())),
            ("source", J::str(self.source.clone())),
            ("r_level", J::str(self.r_level.clone())),
            ("reason", J::str(self.reason.clone())),
            (
                "markers",
                J::arr(self.markers.iter().map(|m| J::str(m.clone())).collect()),
            ),
            (
                "operator",
                self.operator
                    .as_ref()
                    .map(|o| J::str(o.clone()))
                    .unwrap_or(J::Null),
            ),
            ("index", self.index.map(|i| J::int(i)).unwrap_or(J::Null)),
            ("split", J::str(self.split.clone())),
            ("detail", J::str(self.detail.clone())),
        ])
    }
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let hay: Vec<char> = haystack.chars().collect();
    let needle_chars: Vec<char> = needle.chars().collect();
    let lower_char = |ch: char| -> Vec<char> { ch.to_lowercase().collect() };
    let mut hay_lower: Vec<char> = Vec::new();
    let mut map: Vec<usize> = Vec::new();
    for (idx, ch) in hay.iter().enumerate() {
        let lowered = lower_char(*ch);
        for lc in lowered {
            hay_lower.push(lc);
            map.push(idx);
        }
    }
    let mut needle_lower: Vec<char> = Vec::new();
    for ch in &needle_chars {
        needle_lower.extend(lower_char(*ch));
    }
    if needle_lower.len() > hay_lower.len() {
        return None;
    }
    for start in 0..=hay_lower.len() - needle_lower.len() {
        if hay_lower[start..start + needle_lower.len()] == needle_lower[..] {
            return Some(map[start]);
        }
    }
    None
}

const R1_PATTERNS: &[&str] = &[
    "InnerNotNested",
    "NoOuterLoop",
    "NoInnerLoop",
    "not contained",
    "CFG region",
    "nested phase",
    "phase pair",
    "loop identity",
    "loop/test selection",
    "adjacency",
];
const R2_PATTERNS: &[&str] = &[
    "NoIndexedStore",
    "IndexSumNotConstant",
    "indexed store",
    "index relation",
    "two inner operand loads",
    "carry recurrence",
    "stored-limb",
    "modular-reduction",
    "REDUCE_STEP_ARITH",
    "NatMulAddMod",
];
const R3_PATTERNS: &[&str] = &[
    "UncertifiedBound",
    "representation",
    "significance",
    "register-token",
    "ObjectMismatch",
    "audited answer identity",
    "no-audited-answer-identity",
];
const R4_PATTERNS: &[&str] = &[
    "X_GEN_TAC",
    "dest_eq",
    "Failure(\"hd\")",
    "Failure(\"tryfind\")",
    "typechecking",
    "tactic exception",
    "tactic-exception",
    "MISSING_VERDICT",
    "proof script",
    "kernel instantiation",
    "EXIT_CONSERVATION_UNCLOSED",
];

fn patterns_for(level: &str) -> &'static [&'static str] {
    match level {
        "R1" => R1_PATTERNS,
        "R2" => R2_PATTERNS,
        "R3" => R3_PATTERNS,
        "R4" => R4_PATTERNS,
        _ => &[],
    }
}

fn regex_search(text: &str, patterns: &[&str]) -> Option<String> {
    let mut best: Option<(usize, usize, String)> = None;
    for pattern in patterns {
        if let Some(start) = find_ci(text, pattern) {
            let end = start + pattern.chars().count();
            let matched: String = text.chars().skip(start).take(end - start).collect();
            match &best {
                Some((best_start, _, _)) if *best_start <= start => {}
                _ => best = Some((start, end, matched)),
            }
        }
    }
    best.map(|(_, _, matched)| matched)
}

fn current_diagnoses<'a>(diagnoses: &'a [&'a Json]) -> Vec<&'a Json> {
    let mut superseded: BTreeSet<String> = BTreeSet::new();
    for diagnosis in diagnoses {
        if let Some(value) = diagnosis.get("supersedes") {
            if !value.is_null() {
                if let Some(id) = value.as_str() {
                    superseded.insert(id.to_string());
                } else if let Some(id) = value.get_str("id") {
                    superseded.insert(id.to_string());
                }
            }
        }
    }
    diagnoses
        .iter()
        .copied()
        .filter(|diagnosis| {
            let id = diagnosis.get_str("id").unwrap_or("");
            !superseded.contains(id)
        })
        .collect()
}

fn py_str_value(value: Option<&Json>) -> String {
    match value {
        None => String::new(),
        Some(Json::Null) => "None".into(),
        Some(Json::Bool(true)) => "True".into(),
        Some(Json::Bool(false)) => "False".into(),
        Some(Json::Str(text)) => text.clone(),
        Some(Json::Int(value)) => value.to_string(),
        Some(Json::UInt(value)) => value.to_string(),
        Some(Json::Num(value)) => crate::tools::measurement_util::py_float_repr(*value),
        Some(other) => json::encode(other),
    }
}

fn field_str(value: &Json, key: &str) -> String {
    py_str_value(value.get(key))
}

pub fn event_text(event: &Json, diagnoses: &[&Json], negative: &[&Json]) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.push(field_str(event, "attempt"));
    parts.push(field_str(event, "obligation"));
    let category = event
        .get("epistemic")
        .map(|value| field_str(value, "category"))
        .unwrap_or_default();
    parts.push(category);
    if let Some(outcome) = event.get("outcome") {
        if matches!(outcome, Json::Obj(_)) {
            for key in [
                "type",
                "detail",
                "residual",
                "diagnostic",
                "statement",
                "violation",
                "operation",
            ] {
                if outcome.get(key).is_some() {
                    parts.push(field_str(outcome, key));
                }
            }
        }
    }
    if let Some(observation) = event.get("observation") {
        if matches!(observation, Json::Obj(_)) {
            for key in [
                "refusal",
                "exception",
                "status",
                "named_gap",
                "named_residual",
                "tactic_exception",
                "reason",
            ] {
                if observation.get(key).is_some() {
                    parts.push(field_str(observation, key));
                }
            }
        }
    }
    if let Some(Json::Arr(dependencies)) = event.get("dependencies") {
        for dependency in dependencies {
            parts.push(field_str(dependency, "obligation"));
            parts.push(field_str(dependency, "description"));
        }
    }
    for diagnosis in diagnoses {
        parts.push(field_str(diagnosis, "kind"));
        parts.push(field_str(diagnosis, "rationale"));
        if let Some(Json::Arr(evidence_items)) = diagnosis.get("evidence") {
            for evidence in evidence_items {
                parts.push(field_str(evidence, "detail"));
            }
        }
    }
    for entry in negative {
        parts.push(field_str(entry, "statement"));
        parts.push(field_str(entry, "domain"));
    }
    parts.join("\n")
}

pub fn classify_text(text: &str) -> (String, Vec<String>) {
    let mut markers: Vec<String> = Vec::new();
    let mut level = "R0".to_string();
    for candidate in RESIDUAL_PRIORITY {
        if let Some(matched) = regex_search(text, patterns_for(candidate)) {
            if level == "R0" {
                level = (*candidate).to_string();
            }
            markers.push(matched);
        }
    }
    if markers.is_empty() {
        markers.push("unclassified-obligation".to_string());
    }
    (level, markers)
}

fn diagnosis_level(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "abstraction_gap" => "R1",
        "tactic_failure" => "R4",
        "representation_mismatch" => "R3",
        "assurance_refusal" => "R3",
        "resource_exhaustion" => "R0",
        _ => return None,
    })
}

pub fn classify_event(
    event: &Json,
    diagnoses: &[&Json],
    negative: &[&Json],
) -> (String, String, Vec<String>) {
    let outcome_type = event
        .get("outcome")
        .map(|value| field_str(value, "type"))
        .unwrap_or_default();
    if outcome_type == "resource_exhausted" {
        return (
            "R0".into(),
            "resource-exhausted".into(),
            vec!["RESOURCE_EXHAUSTED".into()],
        );
    }
    let current = current_diagnoses(diagnoses);
    for diagnosis in current {
        let kind = field_str(diagnosis, "kind");
        if let Some(level) = diagnosis_level(&kind) {
            return (level.to_string(), format!("diagnosis:{kind}"), vec![kind]);
        }
    }
    let (level, markers) = classify_text(&event_text(event, diagnoses, negative));
    let reason = markers
        .first()
        .cloned()
        .unwrap_or_else(|| "unclassified-obligation".into());
    (level, reason, markers)
}

pub fn family_of_attempt(attempt: &str) -> String {
    let head = attempt.splitn(2, '/').next().unwrap_or("");
    let parts: Vec<&str> = head.split('.').collect();
    if parts.len() >= 2 {
        parts[1].to_string()
    } else if !head.is_empty() {
        head.to_string()
    } else {
        "unknown".to_string()
    }
}

fn default_repo_root() -> PathBuf {
    if let Ok(value) = std::env::var("TEKMERION_REPO_ROOT") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if manifest.is_dir() {
        manifest
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

pub fn load_failure_store(repo_root: &Path) -> Result<Vec<Failure>, DsfbError> {
    let store = FailureStore::new(
        repo_root.join("research/failures"),
        Some(repo_root.to_path_buf()),
    );
    let events = store.events().map_err(|e| DsfbError(e.0))?;
    let diagnoses_map = store.diagnoses().map_err(|e| DsfbError(e.0))?;
    let negative_map = store.negative().map_err(|e| DsfbError(e.0))?;
    let diagnoses: Vec<&Json> = diagnoses_map.values().collect();
    let negative: Vec<&Json> = negative_map.values().collect();

    let mut diagnoses_by_event: BTreeMap<String, Vec<&Json>> = BTreeMap::new();
    for diagnosis in &diagnoses {
        let of = field_str(diagnosis, "of");
        diagnoses_by_event.entry(of).or_default().push(*diagnosis);
    }
    let mut negative_by_event: BTreeMap<String, Vec<&Json>> = BTreeMap::new();
    for entry in &negative {
        if let Some(Json::Arr(event_ids)) = entry.get("events") {
            for event_id in event_ids {
                if let Some(id) = event_id.as_str() {
                    negative_by_event
                        .entry(id.to_string())
                        .or_default()
                        .push(*entry);
                }
            }
        }
    }
    let mut failures = Vec::new();
    for (event_id, event) in &events {
        let empty_diags: Vec<&Json> = Vec::new();
        let empty_neg: Vec<&Json> = Vec::new();
        let diags = diagnoses_by_event.get(event_id).unwrap_or(&empty_diags);
        let neg = negative_by_event.get(event_id).unwrap_or(&empty_neg);
        let (level, reason, markers) = classify_event(event, diags, neg);
        let attempt = field_str(event, "attempt");
        let short_id: String = event_id.chars().take(12).collect();
        failures.push(Failure {
            key: format!("store:{short_id}"),
            source: format!("store:{event_id}"),
            r_level: level,
            reason,
            markers,
            operator: Some(family_of_attempt(&attempt)),
            index: None,
            split: "not_split".into(),
            detail: field_str(event, "obligation"),
        });
    }
    Ok(failures)
}

#[derive(Debug, Clone)]
pub struct Split {
    pub operator: String,
}

impl Default for Split {
    fn default() -> Self {
        Split {
            operator: SUBSTITUTION_OPERATOR.to_string(),
        }
    }
}

impl Split {
    pub fn label(&self, index: i64) -> String {
        if index % 2 == 0 {
            "development".into()
        } else {
            "held_out".into()
        }
    }

    pub fn development_indices(&self, count: i64) -> Vec<i64> {
        (0..count).filter(|i| i % 2 == 0).collect()
    }

    pub fn heldout_indices(&self, count: i64) -> Vec<i64> {
        (0..count).filter(|i| i % 2 == 1).collect()
    }
}

pub fn load_variant_manifest(path: &Path) -> Result<Json, DsfbError> {
    let text = fs::read_to_string(path)
        .map_err(|error| DsfbError(format!("cannot read {}: {error}", path.display())))?;
    json::parse_exact(&text.as_bytes()).map_err(|error| DsfbError(format!("invalid JSON: {error}")))
}

pub fn substitution_variant_failures(manifest: &Json, split: &Split) -> Vec<Failure> {
    let mut failures = Vec::new();
    let variants = manifest
        .get("variants")
        .and_then(Json::as_array)
        .unwrap_or(&[]);
    for variant in variants {
        if variant.get_str("operator") != Some(SUBSTITUTION_OPERATOR) {
            continue;
        }
        let Some(index) = variant.get_i64("index") else {
            continue;
        };
        if XOR_ONLY_SUBSTITUTION_INDICES.contains(&index) {
            continue;
        }
        let mut markers = vec![
            "IndexSumNotConstant".to_string(),
            "lea_substituted".to_string(),
        ];
        if !BOTH_LEA_SUBSTITUTED_INDICES.contains(&index) {
            markers.push("direct_lea".into());
        }
        failures.push(Failure {
            key: format!("subst:{index:03}"),
            source: "receipt:xcii489/xcii490".into(),
            r_level: "R2".into(),
            reason: "outer-composition-refused: the two inner operand loads are not derived from the two-operand address build".into(),
            markers,
            operator: Some(SUBSTITUTION_OPERATOR.into()),
            index: Some(index),
            split: split.label(index),
            detail: "the substituted mov/add address build is not recognised as the lea pointer".into(),
        });
    }
    failures.sort_by_key(|failure| failure.index);
    failures
}

pub fn schedule_variant_failures() -> Vec<Failure> {
    let mut indices: Vec<i64> = SCHEDULE_REFUSED_INDICES.to_vec();
    indices.sort();
    indices
        .into_iter()
        .map(|index| Failure {
            key: format!("sched:{index:03}"),
            source: "store:50206946/receipt:xcii482".into(),
            r_level: "R1".into(),
            reason: "outer-composition-refused: the reordered loop is not contained in its CFG region".into(),
            markers: vec!["InnerNotNested".into(), "flag-preserving-gap".into()],
            operator: Some(SCHEDULE_OPERATOR.into()),
            index: Some(index),
            split: "development".into(),
            detail: "a flag-preserving move between the compare and its branch hides the test and the bound".into(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub id: String,
    pub kind: String,
    pub r#ref: String,
    pub statement: String,
}

fn receipt_cert(id_suffix: &str, statement: &str) -> Certificate {
    Certificate {
        id: format!("receipt:{id_suffix}"),
        kind: "receipt".into(),
        r#ref: format!("research/receipts/{id_suffix}.md"),
        statement: statement.to_string(),
    }
}

pub fn build_certificate_registry() -> BTreeMap<String, Certificate> {
    let mut registry = BTreeMap::new();
    for (name, statement) in IDENTITY_CERTIFICATES {
        registry.insert(
            (*name).to_string(),
            Certificate {
                id: (*name).to_string(),
                kind: "identity".into(),
                r#ref: (*name).to_string(),
                statement: (*statement).to_string(),
            },
        );
    }
    let receipts = vec![
        receipt_cert(
            "xcii482-loop-identity-transfer",
            "CFG-nesting loop identity and flag-preserving test/bound scan (R1)",
        ),
        receipt_cert(
            "xcii483-schedule-independent-close",
            "schedule-independent exit split; the nine reorders' exact residual",
        ),
        receipt_cert(
            "xcii489-lea-normalisation",
            "lea lowered as a flag-preserving 64-bit address addition (R2)",
        ),
        receipt_cert(
            "xcii490-two-operand-address",
            "two-operand Intel address build recognised as the lea counterpart (R2)",
        ),
        receipt_cert(
            "xcii491-substitution-close",
            "the substituted pointer maps the product operands (R2/R3)",
        ),
        receipt_cert(
            "xcii492-schedule-kernel-census",
            "kernel census of the schedule-reordering answer digests (R4 evidence)",
        ),
        receipt_cert(
            "xcii495-substitution-script",
            "shape-selected conjuncts; entry ghosts by decoded identity (R4)",
        ),
        receipt_cert(
            "xcii460-sibling-transfer",
            "significance-ordered invariant window for a renamed accumulator (R3)",
        ),
        receipt_cert(
            "xcii481-errata",
            "errata for the register-permutation representation residual (R3)",
        ),
    ];
    for cert in receipts {
        registry.insert(cert.id.clone(), cert);
    }
    registry
}

pub fn validate_certificate(
    certificate_id: &str,
    repo_root: &Path,
) -> Result<Certificate, DsfbError> {
    let registry = build_certificate_registry();
    let Some(certificate) = registry.get(certificate_id) else {
        return Err(DsfbError(format!(
            "no certificate registered under {}",
            crate::tools::gov_util::py_repr(certificate_id)
        )));
    };
    if certificate.kind == "identity" {
        if !IDENTITY_CERTIFICATES
            .iter()
            .any(|(name, _)| *name == certificate.r#ref)
        {
            return Err(DsfbError(format!(
                "unknown trivial identity: {}",
                crate::tools::gov_util::py_repr(&certificate.r#ref)
            )));
        }
        return Ok(certificate.clone());
    }
    if certificate.kind == "receipt" {
        let path = repo_root.join(&certificate.r#ref);
        if !path.is_file() {
            return Err(DsfbError(format!(
                "certificate receipt not found: {}",
                certificate.r#ref
            )));
        }
        return Ok(certificate.clone());
    }
    Err(DsfbError(format!(
        "unknown certificate kind for {}: {}",
        crate::tools::gov_util::py_repr(certificate_id),
        crate::tools::gov_util::py_repr(&certificate.kind)
    )))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub r_level: String,
    pub predicate: String,
    pub predicate_doc: String,
    pub certificate: String,
    pub obligations: Vec<String>,
    pub evidence: Vec<String>,
    pub requires: Vec<String>,
}

impl Rule {
    pub fn matches(&self, failure: &Failure) -> bool {
        if failure.r_level != self.r_level {
            return false;
        }
        match self.predicate.as_str() {
            "loop_identity" => failure.markers.iter().any(|marker| {
                marker == "InnerNotNested"
                    || marker == "abstraction_gap"
                    || marker == "loop-identity"
            }),
            "flag_preserving_test" => failure.markers.iter().any(|m| m == "flag-preserving-gap"),
            "direct_lea_address" => {
                failure.operator.as_deref() == Some(SUBSTITUTION_OPERATOR)
                    && failure.markers.iter().any(|m| m == "direct_lea")
            }
            "lea_substituted_address" => {
                failure.operator.as_deref() == Some(SUBSTITUTION_OPERATOR)
                    && failure.markers.iter().any(|m| m == "lea_substituted")
            }
            "script_capability" => failure.markers.iter().any(|marker| {
                marker == "X_GEN_TAC"
                    || marker == "dest_eq"
                    || marker == "MISSING_VERDICT"
                    || marker == "tactic_failure"
            }),
            "representation_order" => failure
                .markers
                .iter()
                .any(|marker| marker == "representation_mismatch"),
            _ => false,
        }
    }
}

pub fn rule_library() -> Vec<Rule> {
    let mut rules = vec![
        Rule {
            name: "cfg_nested_loop".into(),
            r_level: "R1".into(),
            predicate: "loop_identity".into(),
            predicate_doc: "select the outer/inner loop pair by strict CFG nesting (inner body contained in outer, distinct headers), not by first-update/adjacency lookup".into(),
            certificate: "receipt:xcii482-loop-identity-transfer".into(),
            obligations: vec![
                "inner.body is strictly contained in outer.body".into(),
                "inner.header != outer.header".into(),
                "the outer induction is the unique unit-stride update in the outer-only region".into(),
            ],
            evidence: vec![
                "research/receipts/xcii483-schedule-independent-close.md".into(),
                "research/receipts/xcii492-schedule-kernel-census.md".into(),
            ],
            requires: vec!["flag_preserving_scan".into()],
        },
        Rule {
            name: "flag_preserving_scan".into(),
            r_level: "R1".into(),
            predicate: "flag_preserving_test".into(),
            predicate_doc: "select the loop-back test and the bound by scanning back over instructions that provably do not write the flags, stopping at the first unknown or flag-writing instruction".into(),
            certificate: "receipt:xcii482-loop-identity-transfer".into(),
            obligations: vec![
                "every skipped instruction has no flag write".into(),
                "the scan stops at the first unknown or flag-writing instruction".into(),
                "the selected test is the last flag writer before the branch".into(),
            ],
            evidence: vec!["research/receipts/xcii483-schedule-independent-close.md".into()],
            requires: vec![],
        },
        Rule {
            name: "lea_as_address_add".into(),
            r_level: "R2".into(),
            predicate: "direct_lea_address".into(),
            predicate_doc: "a direct `lea dst,[base + index*scale + disp]` is a 64-bit modular address addition with no carry, flag or memory effect".into(),
            certificate: "WORD_ADD_ASSOC".into(),
            obligations: vec![
                "dst = base + index*scale + disp (mod 2^64)".into(),
                "no carry enters or leaves the effect".into(),
                "no flag and no memory access".into(),
            ],
            evidence: vec!["research/receipts/xcii489-lea-normalisation.md".into()],
            requires: vec![],
        },
        Rule {
            name: "two_operand_address_build".into(),
            r_level: "R2".into(),
            predicate: "lea_substituted_address".into(),
            predicate_doc: "the in-place Intel sequence `mov d,index; add d,d (x3); add d,base; add d,disp` is the affine address `base + 8*index + disp` (mod 2^64), the lea branch's counterpart".into(),
            certificate: "ADD_ASSOC".into(),
            obligations: vec![
                "(base + 8*index) + disp = base + (8*index + disp) (mod 2^64)".into(),
                "three doublings give the scale 8 (k = 3)".into(),
                "a whole-limb displacement gives the limb offset disp/8".into(),
            ],
            evidence: vec![
                "research/receipts/xcii490-two-operand-address.md".into(),
                "research/receipts/xcii491-substitution-close.md".into(),
            ],
            requires: vec!["lea_as_address_add".into()],
        },
        Rule {
            name: "shape_selected_conjuncts".into(),
            r_level: "R4".into(),
            predicate: "script_capability".into(),
            predicate_doc: "select the postcondition conjuncts by shape (an ORELSE chain), not by position, and select the entry words by decoded identity".into(),
            certificate: "receipt:xcii495-substitution-script".into(),
            obligations: vec![
                "each closer is applied only to a conjunct of its shape".into(),
                "a non-matching conjunct is left as an observable residual (ALL_TAC), never bound to the wrong closer".into(),
                "the terminal close fails closed instead of raising hd/dest_eq".into(),
            ],
            evidence: vec!["research/receipts/xcii491-substitution-close.md".into()],
            requires: vec![],
        },
        Rule {
            name: "significance_ordered_window".into(),
            r_level: "R3".into(),
            predicate: "representation_order".into(),
            predicate_doc: "order a renamed accumulator window by base-power significance, not by register-token iteration order".into(),
            certificate: "receipt:xcii460-sibling-transfer".into(),
            obligations: vec![
                "the invariant window is sorted by base-power degree".into(),
                "register-token order is not treated as significance order".into(),
            ],
            evidence: vec!["research/receipts/xcii481-errata.md".into()],
            requires: vec![],
        },
    ];
    rules.sort_by(|a, b| a.name.cmp(&b.name));
    rules
}

pub fn uncertified_control_rule() -> Rule {
    Rule {
        name: "heuristic_guess".into(),
        r_level: "R2".into(),
        predicate: "lea_substituted_address".into(),
        predicate_doc: "an unbacked heuristic that rewrites the address sequence without an algebraic certificate".into(),
        certificate: "ADD_MAGIC".into(),
        obligations: vec!["unspecified".into()],
        evidence: vec![],
        requires: vec![],
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub addressing: Vec<String>,
    pub prerequisites: Vec<String>,
    pub selected: Vec<String>,
    pub refused: Vec<(String, String)>,
    pub coverage: Vec<(String, i64)>,
    pub uncovered: Vec<String>,
    pub dev_failures: i64,
    pub dev_covered: i64,
}

impl Selection {
    pub fn coverage_of(&self, name: &str) -> i64 {
        self.coverage
            .iter()
            .find(|(rule_name, _)| rule_name == name)
            .map(|(_, count)| *count)
            .unwrap_or(0)
    }

    pub fn refused_names(&self) -> Vec<String> {
        self.refused.iter().map(|(name, _)| name.clone()).collect()
    }

    pub fn to_j(&self) -> J {
        J::obj(vec![
            (
                "addressing",
                J::arr(self.addressing.iter().map(|x| J::str(x.clone())).collect()),
            ),
            (
                "prerequisites",
                J::arr(
                    self.prerequisites
                        .iter()
                        .map(|x| J::str(x.clone()))
                        .collect(),
                ),
            ),
            (
                "selected",
                J::arr(self.selected.iter().map(|x| J::str(x.clone())).collect()),
            ),
            (
                "refused",
                J::arr(
                    self.refused
                        .iter()
                        .map(|(a, b)| J::arr(vec![J::str(a.clone()), J::str(b.clone())]))
                        .collect(),
                ),
            ),
            (
                "coverage",
                J::arr(
                    self.coverage
                        .iter()
                        .map(|(a, b)| J::arr(vec![J::str(a.clone()), J::int(*b)]))
                        .collect(),
                ),
            ),
            (
                "uncovered",
                J::arr(self.uncovered.iter().map(|x| J::str(x.clone())).collect()),
            ),
            ("dev_failures", J::int(self.dev_failures)),
            ("dev_covered", J::int(self.dev_covered)),
        ])
    }
}

fn certify_rules(rules: &[Rule], repo_root: &Path) -> (Vec<Rule>, Vec<(String, String)>) {
    let mut sorted: Vec<Rule> = rules.to_vec();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let mut certified: Vec<Rule> = Vec::new();
    let mut refused: Vec<(String, String)> = Vec::new();
    for rule in sorted {
        let mut failure: Option<String> = None;
        if let Err(error) = validate_certificate(&rule.certificate, repo_root) {
            failure = Some(error.0);
        } else {
            for evidence in &rule.evidence {
                if !repo_root.join(evidence).is_file() {
                    failure = Some(format!("evidence receipt not found: {evidence}"));
                    break;
                }
            }
        }
        match failure {
            Some(message) => refused.push((rule.name, message)),
            None => certified.push(rule),
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        let names: BTreeSet<String> = certified.iter().map(|rule| rule.name.clone()).collect();
        let snapshot = certified.clone();
        for rule in snapshot {
            let missing: Vec<String> = rule
                .requires
                .iter()
                .filter(|req| !names.contains(*req))
                .cloned()
                .collect();
            if !missing.is_empty() {
                certified.retain(|item| item != &rule);
                refused.push((
                    rule.name.clone(),
                    format!("prerequisite not certified: {}", missing.join(", ")),
                ));
                changed = true;
            }
        }
    }
    refused.sort();
    (certified, refused)
}

fn expand_prerequisites(addressing: &[Rule], certified: &[Rule]) -> Result<Vec<String>, DsfbError> {
    let by_name: BTreeMap<&str, &Rule> = certified
        .iter()
        .map(|rule| (rule.name.as_str(), rule))
        .collect();
    let mut ordered: Vec<String> = Vec::new();
    let mut visiting: BTreeSet<String> = BTreeSet::new();
    let mut done: BTreeSet<String> = BTreeSet::new();
    fn visit(
        name: &str,
        by_name: &BTreeMap<&str, &Rule>,
        ordered: &mut Vec<String>,
        visiting: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
    ) -> Result<(), DsfbError> {
        if done.contains(name) {
            return Ok(());
        }
        if visiting.contains(name) {
            return Err(DsfbError(format!(
                "prerequisite cycle at {}",
                crate::tools::gov_util::py_repr(name)
            )));
        }
        visiting.insert(name.to_string());
        let Some(rule) = by_name.get(name) else {
            return Err(DsfbError(format!("unknown prerequisite rule {name}")));
        };
        for requirement in &rule.requires {
            visit(requirement, by_name, ordered, visiting, done)?;
        }
        visiting.remove(name);
        done.insert(name.to_string());
        ordered.push(name.to_string());
        Ok(())
    }
    for rule in addressing {
        visit(&rule.name, &by_name, &mut ordered, &mut visiting, &mut done)?;
    }
    Ok(ordered)
}

pub fn select_rules(
    failures: &[Failure],
    rules: Option<&[Rule]>,
    repo_root: &Path,
) -> Result<Selection, DsfbError> {
    let mut failures: Vec<Failure> = failures.to_vec();
    failures.sort_by(|a, b| a.key.cmp(&b.key));
    for failure in &failures {
        if failure.split != "development" {
            return Err(DsfbError(format!(
                "select_rules received a non-development failure: {} (split={})",
                failure.key, failure.split
            )));
        }
    }
    let owned_rules;
    let rules: &[Rule] = match rules {
        Some(rules) => rules,
        None => {
            owned_rules = rule_library();
            &owned_rules
        }
    };
    let (certified, refused) = certify_rules(rules, repo_root);
    let mut coverage_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rule in &certified {
        let keys = failures
            .iter()
            .filter(|failure| rule.matches(failure))
            .map(|failure| failure.key.clone())
            .collect();
        coverage_map.insert(rule.name.clone(), keys);
    }
    let mut uncovered: BTreeSet<String> =
        failures.iter().map(|failure| failure.key.clone()).collect();
    let mut addressing: Vec<Rule> = Vec::new();
    loop {
        let mut best: Option<&Rule> = None;
        let mut best_key: Option<(i64, i64, String)> = None;
        for rule in &certified {
            if addressing.contains(rule) {
                continue;
            }
            let rule_coverage = coverage_map.get(&rule.name).cloned().unwrap_or_default();
            let gain = rule_coverage
                .iter()
                .filter(|key| uncovered.contains(*key))
                .collect::<BTreeSet<_>>()
                .len() as i64;
            if gain == 0 {
                continue;
            }
            let key = (-gain, -(rule_coverage.len() as i64), rule.name.clone());
            if best_key.as_ref().map(|b| key < *b).unwrap_or(true) {
                best = Some(rule);
                best_key = Some(key);
            }
        }
        let Some(best) = best else { break };
        let best_coverage = coverage_map.get(&best.name).cloned().unwrap_or_default();
        addressing.push(best.clone());
        for key in best_coverage {
            uncovered.remove(&key);
        }
    }
    let ordered = expand_prerequisites(&addressing, &certified)?;
    let addressing_names: BTreeSet<String> =
        addressing.iter().map(|rule| rule.name.clone()).collect();
    let prerequisite_names: Vec<String> = ordered
        .iter()
        .filter(|name| !addressing_names.contains(*name))
        .cloned()
        .collect();
    let all_keys: BTreeSet<String> = failures.iter().map(|f| f.key.clone()).collect();
    let dev_covered = all_keys.difference(&uncovered).count() as i64;
    let coverage: Vec<(String, i64)> = certified
        .iter()
        .map(|rule| {
            (
                rule.name.clone(),
                coverage_map
                    .get(&rule.name)
                    .map(|keys| keys.len() as i64)
                    .unwrap_or(0),
            )
        })
        .collect();
    Ok(Selection {
        addressing: addressing.iter().map(|rule| rule.name.clone()).collect(),
        prerequisites: prerequisite_names,
        selected: ordered,
        refused,
        coverage,
        uncovered: uncovered.into_iter().collect(),
        dev_failures: failures.len() as i64,
        dev_covered,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Coverage {
    pub split: String,
    pub failures: usize,
    pub covered: usize,
    pub indices: Vec<i64>,
    pub covered_indices: Vec<i64>,
}

impl Coverage {
    pub fn ratio(&self) -> f64 {
        if self.failures == 0 {
            1.0
        } else {
            self.covered as f64 / self.failures as f64
        }
    }

    pub fn to_j(&self) -> J {
        J::obj(vec![
            ("split", J::str(self.split.clone())),
            ("failures", J::int(self.failures as i64)),
            ("covered", J::int(self.covered as i64)),
            (
                "indices",
                J::arr(self.indices.iter().map(|i| J::int(*i)).collect()),
            ),
            (
                "covered_indices",
                J::arr(self.covered_indices.iter().map(|i| J::int(*i)).collect()),
            ),
        ])
    }
}

pub fn evaluate(
    selected: &[String],
    failures: &[Failure],
    split: &str,
    rules: Option<&[Rule]>,
) -> Coverage {
    let owned_rules;
    let rules: &[Rule] = match rules {
        Some(rules) => rules,
        None => {
            owned_rules = rule_library();
            &owned_rules
        }
    };
    let by_name: BTreeMap<&str, &Rule> = rules
        .iter()
        .map(|rule| (rule.name.as_str(), rule))
        .collect();
    let selected_rules: Vec<&Rule> = selected
        .iter()
        .filter_map(|name| by_name.get(name.as_str()).copied())
        .collect();
    let mut relevant: Vec<&Failure> = failures
        .iter()
        .filter(|failure| failure.split == split)
        .collect();
    relevant.sort_by_key(|failure| failure.index.unwrap_or(-1));
    let covered: Vec<&Failure> = relevant
        .iter()
        .copied()
        .filter(|failure| selected_rules.iter().any(|rule| rule.matches(failure)))
        .collect();
    Coverage {
        split: split.to_string(),
        failures: relevant.len(),
        covered: covered.len(),
        indices: relevant
            .iter()
            .filter_map(|failure| failure.index)
            .collect(),
        covered_indices: covered.iter().filter_map(|failure| failure.index).collect(),
    }
}

#[derive(Debug, Clone)]
pub struct DiscoveryTrace {
    pub trace_id: String,
    pub store_failures: Vec<Failure>,
    pub level_counts: Vec<(String, i64)>,
    pub recorded_failure: Failure,
    pub higher_order_residual: String,
    pub selection: Selection,
    pub certificates: Vec<Certificate>,
    pub development: Coverage,
    pub heldout: Coverage,
    pub split_counts: Vec<(String, i64)>,
    pub uncertified_control: (String, String),
    pub leakage_control: String,
}

fn content_id_payload(payload: &J) -> String {
    let text = payload.dumps_canonical(false);
    crate::tools::sha256::hex(text.as_bytes())
}

pub fn content_id(value: &J) -> String {
    content_id_payload(value)
}

pub fn canonical_bytes(value: &J) -> Vec<u8> {
    value.dumps_canonical(false).into_bytes()
}

pub fn discover(repo_root: &Path) -> Result<DiscoveryTrace, DsfbError> {
    let store_failures = load_failure_store(repo_root)?;
    let manifest = load_variant_manifest(
        &repo_root.join("research/experiments/xcii464/variant-manifest.json"),
    )?;
    let split = Split::default();
    let all_failures = substitution_variant_failures(&manifest, &split);
    let development: Vec<Failure> = all_failures
        .iter()
        .filter(|failure| failure.split == "development")
        .cloned()
        .collect();
    let heldout: Vec<Failure> = all_failures
        .iter()
        .filter(|failure| failure.split == "held_out")
        .cloned()
        .collect();
    let mut rules = rule_library();
    rules.push(uncertified_control_rule());
    let selection = select_rules(&development, Some(&rules), repo_root)?;
    let by_name: BTreeMap<&str, &Rule> = rules
        .iter()
        .map(|rule| (rule.name.as_str(), rule))
        .collect();
    let mut certificates = Vec::new();
    for name in &selection.selected {
        let rule = by_name
            .get(name.as_str())
            .ok_or_else(|| DsfbError(format!("selected unknown rule {name}")))?;
        certificates.push(validate_certificate(&rule.certificate, repo_root)?);
    }
    let development_coverage = evaluate(
        &selection.selected,
        &all_failures,
        "development",
        Some(&rules),
    );
    let heldout_coverage = evaluate(&selection.selected, &all_failures, "held_out", Some(&rules));
    let uncertified_name = uncertified_control_rule().name;
    let uncertified_reason = selection
        .refused
        .iter()
        .find(|(name, _)| *name == uncertified_name)
        .map(|(_, reason)| reason.clone())
        .unwrap_or_else(|| "not refused".into());
    if selection.selected.contains(&uncertified_name) {
        return Err(DsfbError("an uncertified rule was selected".into()));
    }
    let mut leakage_input = development.clone();
    if let Some(first_heldout) = heldout.first() {
        leakage_input.push(first_heldout.clone());
    }
    let leakage_message = match select_rules(&leakage_input, Some(&rules), repo_root) {
        Err(error)
            if error
                .0
                .starts_with("select_rules received a non-development failure:") =>
        {
            error.0
        }
        _ => return Err(DsfbError("select_rules accepted a held-out failure".into())),
    };
    let mut level_counts: BTreeMap<String, i64> = BTreeMap::new();
    for level in R_ORDER {
        level_counts.insert((*level).to_string(), 0);
    }
    for failure in &store_failures {
        *level_counts.entry(failure.r_level.clone()).or_insert(0) += 1;
    }
    let recorded_failure = development
        .first()
        .cloned()
        .or_else(|| all_failures.first().cloned())
        .ok_or_else(|| DsfbError("no variant failures".into()))?;
    let higher_order_residual = "R2 derivation: the address-form derivation recognises `lea` and the three-operand `add` but not the in-place two-operand build, so the substituted address does not reconstruct the `(base, index, disp)` pointer; this is a class residual, not a single-variant defect.".to_string();
    let split_counts = vec![
        (
            "development_variants".to_string(),
            split.development_indices(50).len() as i64,
        ),
        (
            "heldout_variants".to_string(),
            split.heldout_indices(50).len() as i64,
        ),
        ("development_failures".to_string(), development.len() as i64),
        ("heldout_failures".to_string(), heldout.len() as i64),
        (
            "xor_only_non_failures".to_string(),
            XOR_ONLY_SUBSTITUTION_INDICES.len() as i64,
        ),
    ];
    let payload = J::obj(vec![
        (
            "store_failures",
            J::arr(store_failures.iter().map(Failure::to_j).collect()),
        ),
        ("recorded_failure", recorded_failure.to_j()),
        ("selection", selection.to_j()),
        ("development", development_coverage.to_j()),
        ("heldout", heldout_coverage.to_j()),
        (
            "split_counts",
            J::arr(
                split_counts
                    .iter()
                    .map(|(name, count)| J::arr(vec![J::str(name.clone()), J::int(*count)]))
                    .collect(),
            ),
        ),
    ]);
    let trace_id = content_id_payload(&payload);
    Ok(DiscoveryTrace {
        trace_id,
        store_failures,
        level_counts: R_ORDER
            .iter()
            .map(|level| {
                (
                    (*level).to_string(),
                    *level_counts.get(*level).unwrap_or(&0),
                )
            })
            .collect(),
        recorded_failure,
        higher_order_residual,
        selection,
        certificates,
        development: development_coverage,
        heldout: heldout_coverage,
        split_counts,
        uncertified_control: (uncertified_name, uncertified_reason),
        leakage_control: leakage_message,
    })
}

pub fn default_repo_root_pub() -> PathBuf {
    default_repo_root()
}
