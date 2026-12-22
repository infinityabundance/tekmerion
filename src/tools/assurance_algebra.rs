//! Formal algebra of mathematical assurance beyond Γ ⊢ P (T11.128.1).
//!
//! **Not on the verdict path.** This module supplies an executable reference
//! algebra over small mathematical evidence objects together with a written
//! semantics (see the decision/specification record and the report emitted by
//! [`build_report`]). It is an executable model and finite-model property
//! checker for a declared propositional fragment, **not** a HOL Light kernel
//! proof and not a claim of universal soundness.
//!
//! # Evidence object
//!
//! An [`Evidence`] object is content-addressed and contains:
//!
//! * a [`Statement`] — theorem identity, canonical assumption set and
//!   conclusion — with SHA-256 `statement_digest`;
//! * a [`Foundation`] identifier (`natural_deduction` or `finite_valuation`);
//! * a foundation-specific [`ProofPayload`] with SHA-256 `proof_digest`; and
//! * dependency [`EvidenceBindings`] (semantic / subject / attestation digests)
//!   plus an explicit parent-digest `lineage`.
//!
//! Validity is never stored as a caller-supplied boolean. [`check_evidence`]
//! replays the proof under the named foundation and, for statements with at
//! most [`MAX_ATOMS`] atoms, independently checks semantic entailment over all
//! finite valuations. A syntactically plausible but semantically false
//! statement is refused with `counterexample`.
//!
//! # Operations and invariant contract
//!
//! | operation | semantics | invariant contract |
//! |---|---|---|
//! | [`reuse`] | identity on checked evidence | theorem, statement, proof and evidence digests unchanged |
//! | [`compose_mp`] | modus-ponens composition of two checked results | parent evidence digests recorded in lineage; new theorem identity deterministic; conflicting bindings refused |
//! | [`compress`] / [`decompress`] | lossless LZSS storage compression | statement/meaning, proof and evidence digests identical after round trip; corruption refused |
//! | [`applicability_after_change`] | typed dependency change on semantic / subject / attestation edges | evidence digest unchanged; never returns applicable for a mismatched edge; base-digest mismatch refused |
//! | [`migrate`] | replay under another foundation with declared translation | theorem identity and statement digest preserved; target proof independently replayed; unsupported/missing/failing translation refused |
//! | [`recover_evidence`] | recover from replicated canonical copies after corruption | recovered bytes must match the expected digest, parse canonically and pass `check_evidence`; all-corrupt refused |
//! | [`weaken_assumptions`] | remove assumptions only when discharged/unused | theorem id and conclusion preserved; used assumption refused; finite-valuation counterexample refused |
//! | [`independently_reconstruct`] | rebuild evidence from statement + independent witness | expected statement digest must match; reconstructed proof is replayed; mismatch refused |
//!
//! Every operation validates its inputs first. No operation returns `Ok`
//! evidence whose [`check_evidence`] rejects, so an invalid input can never be
//! promoted to valid evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.assurance-algebra/1";
pub const TASK: &str = "T11.128.1";
pub const EVIDENCE_SCHEMA: &str = "tekmerion.assurance-algebra.evidence/1";
pub const MAX_ATOMS: usize = 12;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlgebraError {
    pub code: &'static str,
    pub message: String,
}

impl AlgebraError {
    pub fn new(code: &'static str, message: impl Into<String>) -> AlgebraError {
        AlgebraError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for AlgebraError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AlgebraError {}

fn err<T>(code: &'static str, message: impl Into<String>) -> Result<T, AlgebraError> {
    Err(AlgebraError::new(code, message))
}

// ---------------------------------------------------------------------------
// Formulas and finite semantics
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Formula {
    Atom(String),
    Not(Box<Formula>),
    Imp(Box<Formula>, Box<Formula>),
    And(Box<Formula>, Box<Formula>),
    Or(Box<Formula>, Box<Formula>),
}

impl Formula {
    pub fn atom(name: impl Into<String>) -> Formula {
        Formula::Atom(name.into())
    }

    pub fn not(child: Formula) -> Formula {
        Formula::Not(Box::new(child))
    }

    pub fn imp(left: Formula, right: Formula) -> Formula {
        Formula::Imp(Box::new(left), Box::new(right))
    }

    pub fn and(left: Formula, right: Formula) -> Formula {
        Formula::And(Box::new(left), Box::new(right))
    }

    pub fn or(left: Formula, right: Formula) -> Formula {
        Formula::Or(Box::new(left), Box::new(right))
    }

    pub fn atoms(&self, out: &mut BTreeSet<String>) {
        match self {
            Formula::Atom(name) => {
                out.insert(name.clone());
            }
            Formula::Not(child) => child.atoms(out),
            Formula::Imp(left, right) | Formula::And(left, right) | Formula::Or(left, right) => {
                left.atoms(out);
                right.atoms(out);
            }
        }
    }

    pub fn atom_set(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        self.atoms(&mut out);
        out
    }

    pub fn validate(&self) -> Result<(), AlgebraError> {
        match self {
            Formula::Atom(name) => {
                if name.is_empty()
                    || !name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
                {
                    return err("invalid-statement", format!("invalid atom name {name:?}"));
                }
            }
            Formula::Not(child) => child.validate()?,
            Formula::Imp(left, right) | Formula::And(left, right) | Formula::Or(left, right) => {
                left.validate()?;
                right.validate()?;
            }
        }
        Ok(())
    }

    pub fn eval(&self, assignment: &BTreeMap<String, bool>) -> bool {
        match self {
            Formula::Atom(name) => assignment.get(name).copied().unwrap_or(false),
            Formula::Not(child) => !child.eval(assignment),
            Formula::Imp(left, right) => !left.eval(assignment) || right.eval(assignment),
            Formula::And(left, right) => left.eval(assignment) && right.eval(assignment),
            Formula::Or(left, right) => left.eval(assignment) || right.eval(assignment),
        }
    }

    pub fn to_json(&self) -> Json {
        match self {
            Formula::Atom(name) => Json::object([
                ("kind", Json::Str("atom".to_string())),
                ("name", Json::Str(name.clone())),
            ]),
            Formula::Not(child) => Json::object([
                ("kind", Json::Str("not".to_string())),
                ("child", child.to_json()),
            ]),
            Formula::Imp(left, right) => Json::object([
                ("kind", Json::Str("imp".to_string())),
                ("left", left.to_json()),
                ("right", right.to_json()),
            ]),
            Formula::And(left, right) => Json::object([
                ("kind", Json::Str("and".to_string())),
                ("left", left.to_json()),
                ("right", right.to_json()),
            ]),
            Formula::Or(left, right) => Json::object([
                ("kind", Json::Str("or".to_string())),
                ("left", left.to_json()),
                ("right", right.to_json()),
            ]),
        }
    }

    pub fn from_json(value: &Json) -> Result<Formula, AlgebraError> {
        let kind = value
            .get_str("kind")
            .ok_or_else(|| AlgebraError::new("invalid-json", "formula missing kind"))?;
        let child = |key: &str| -> Result<Formula, AlgebraError> {
            Formula::from_json(
                value
                    .get(key)
                    .ok_or_else(|| AlgebraError::new("invalid-json", format!("missing {key}")))?,
            )
        };
        match kind {
            "atom" => {
                let name = value.get_str("name").ok_or_else(|| {
                    AlgebraError::new("invalid-json", "atom formula missing name")
                })?;
                Ok(Formula::Atom(name.to_string()))
            }
            "not" => Ok(Formula::Not(Box::new(child("child")?))),
            "imp" => Ok(Formula::Imp(
                Box::new(child("left")?),
                Box::new(child("right")?),
            )),
            "and" => Ok(Formula::And(
                Box::new(child("left")?),
                Box::new(child("right")?),
            )),
            "or" => Ok(Formula::Or(
                Box::new(child("left")?),
                Box::new(child("right")?),
            )),
            other => err("invalid-json", format!("unknown formula kind {other:?}")),
        }
    }
}

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub theorem_id: String,
    pub assumptions: Vec<Formula>,
    pub conclusion: Formula,
}

fn normalize_assumptions(mut assumptions: Vec<Formula>) -> Vec<Formula> {
    assumptions.sort();
    assumptions.dedup();
    assumptions
}

impl Statement {
    pub fn new(
        theorem_id: impl Into<String>,
        assumptions: Vec<Formula>,
        conclusion: Formula,
    ) -> Result<Statement, AlgebraError> {
        Statement::canonical(
            theorem_id.into(),
            normalize_assumptions(assumptions),
            conclusion,
        )
    }

    fn canonical(
        theorem_id: String,
        assumptions: Vec<Formula>,
        conclusion: Formula,
    ) -> Result<Statement, AlgebraError> {
        if theorem_id.trim().is_empty() {
            return err("invalid-statement", "theorem_id must be non-empty");
        }
        conclusion.validate()?;
        for assumption in &assumptions {
            assumption.validate()?;
        }
        Ok(Statement {
            theorem_id,
            assumptions,
            conclusion,
        })
    }

    pub fn all_atoms(&self) -> BTreeSet<String> {
        let mut atoms = self.conclusion.atom_set();
        for assumption in &self.assumptions {
            atoms.extend(assumption.atom_set());
        }
        atoms
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("theorem_id", Json::Str(self.theorem_id.clone())),
            (
                "assumptions",
                Json::Arr(self.assumptions.iter().map(Formula::to_json).collect()),
            ),
            ("conclusion", self.conclusion.to_json()),
        ])
    }

    pub fn canonical_json(&self) -> String {
        json::encode(&self.to_json())
    }

    pub fn digest(&self) -> String {
        sha256::hex(self.canonical_json().as_bytes())
    }

    pub fn from_json(value: &Json) -> Result<Statement, AlgebraError> {
        let theorem_id = value
            .get_str("theorem_id")
            .ok_or_else(|| AlgebraError::new("invalid-json", "statement missing theorem_id"))?
            .to_string();
        let assumptions_json = value
            .get("assumptions")
            .and_then(Json::as_array)
            .ok_or_else(|| AlgebraError::new("invalid-json", "statement missing assumptions"))?;
        let mut assumptions = Vec::with_capacity(assumptions_json.len());
        for item in assumptions_json {
            assumptions.push(Formula::from_json(item)?);
        }
        let conclusion =
            Formula::from_json(value.get("conclusion").ok_or_else(|| {
                AlgebraError::new("invalid-json", "statement missing conclusion")
            })?)?;
        let normalized = normalize_assumptions(assumptions.clone());
        if normalized != assumptions {
            return err(
                "invalid-statement",
                "statement assumptions are not in canonical sorted unique order",
            );
        }
        Statement::canonical(theorem_id, assumptions, conclusion)
    }
}

// ---------------------------------------------------------------------------
// Foundations and proof payloads
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Foundation {
    NaturalDeduction,
    FiniteValuation,
}

impl Foundation {
    pub fn as_str(self) -> &'static str {
        match self {
            Foundation::NaturalDeduction => "natural_deduction",
            Foundation::FiniteValuation => "finite_valuation",
        }
    }

    pub fn parse(text: &str) -> Result<Foundation, AlgebraError> {
        match text {
            "natural_deduction" => Ok(Foundation::NaturalDeduction),
            "finite_valuation" => Ok(Foundation::FiniteValuation),
            other => err("invalid-json", format!("unknown foundation {other:?}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProofStep {
    Assume(Formula),
    Mp {
        implication: usize,
        antecedent: usize,
    },
    AndIntro {
        left: usize,
        right: usize,
    },
    AndElimLeft {
        source: usize,
    },
    AndElimRight {
        source: usize,
    },
    OrIntroLeft {
        source: usize,
        right: Formula,
    },
    OrIntroRight {
        left: Formula,
        source: usize,
    },
}

impl ProofStep {
    pub fn to_json(&self) -> Json {
        match self {
            ProofStep::Assume(formula) => Json::object([
                ("op", Json::Str("assume".to_string())),
                ("formula", formula.to_json()),
            ]),
            ProofStep::Mp {
                implication,
                antecedent,
            } => Json::object([
                ("op", Json::Str("mp".to_string())),
                ("implication", Json::UInt(*implication as u64)),
                ("antecedent", Json::UInt(*antecedent as u64)),
            ]),
            ProofStep::AndIntro { left, right } => Json::object([
                ("op", Json::Str("and_intro".to_string())),
                ("left", Json::UInt(*left as u64)),
                ("right", Json::UInt(*right as u64)),
            ]),
            ProofStep::AndElimLeft { source } => Json::object([
                ("op", Json::Str("and_elim_left".to_string())),
                ("source", Json::UInt(*source as u64)),
            ]),
            ProofStep::AndElimRight { source } => Json::object([
                ("op", Json::Str("and_elim_right".to_string())),
                ("source", Json::UInt(*source as u64)),
            ]),
            ProofStep::OrIntroLeft { source, right } => Json::object([
                ("op", Json::Str("or_intro_left".to_string())),
                ("source", Json::UInt(*source as u64)),
                ("right", right.to_json()),
            ]),
            ProofStep::OrIntroRight { left, source } => Json::object([
                ("op", Json::Str("or_intro_right".to_string())),
                ("left", left.to_json()),
                ("source", Json::UInt(*source as u64)),
            ]),
        }
    }

    pub fn from_json(value: &Json) -> Result<ProofStep, AlgebraError> {
        let op = value
            .get_str("op")
            .ok_or_else(|| AlgebraError::new("invalid-json", "proof step missing op"))?;
        let index = |key: &str| -> Result<usize, AlgebraError> {
            let raw = value.get_u64(key).ok_or_else(|| {
                AlgebraError::new("invalid-json", format!("proof step missing index {key}"))
            })?;
            Ok(raw as usize)
        };
        match op {
            "assume" => Ok(ProofStep::Assume(Formula::from_json(
                value
                    .get("formula")
                    .ok_or_else(|| AlgebraError::new("invalid-json", "assume missing formula"))?,
            )?)),
            "mp" => Ok(ProofStep::Mp {
                implication: index("implication")?,
                antecedent: index("antecedent")?,
            }),
            "and_intro" => Ok(ProofStep::AndIntro {
                left: index("left")?,
                right: index("right")?,
            }),
            "and_elim_left" => Ok(ProofStep::AndElimLeft {
                source: index("source")?,
            }),
            "and_elim_right" => Ok(ProofStep::AndElimRight {
                source: index("source")?,
            }),
            "or_intro_left" => Ok(ProofStep::OrIntroLeft {
                source: index("source")?,
                right: Formula::from_json(value.get("right").ok_or_else(|| {
                    AlgebraError::new("invalid-json", "or_intro_left missing right")
                })?)?,
            }),
            "or_intro_right" => Ok(ProofStep::OrIntroRight {
                left: Formula::from_json(value.get("left").ok_or_else(|| {
                    AlgebraError::new("invalid-json", "or_intro_right missing left")
                })?)?,
                source: index("source")?,
            }),
            other => err("invalid-json", format!("unknown proof step op {other:?}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruthTableRow {
    pub assignment: BTreeMap<String, bool>,
    pub holds: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruthTableCertificate {
    pub atoms: Vec<String>,
    pub rows: Vec<TruthTableRow>,
}

impl TruthTableCertificate {
    pub fn to_json(&self) -> Json {
        let rows = self
            .rows
            .iter()
            .map(|row| {
                let assignment = row
                    .assignment
                    .iter()
                    .map(|(name, value)| (name.clone(), Json::Bool(*value)))
                    .collect();
                Json::object([
                    ("assignment", Json::Obj(assignment)),
                    ("holds", Json::Bool(row.holds)),
                ])
            })
            .collect();
        Json::object([
            (
                "atoms",
                Json::Arr(self.atoms.iter().cloned().map(Json::Str).collect()),
            ),
            ("rows", Json::Arr(rows)),
        ])
    }

    pub fn from_json(value: &Json) -> Result<TruthTableCertificate, AlgebraError> {
        let atoms_json = value
            .get("atoms")
            .and_then(Json::as_array)
            .ok_or_else(|| AlgebraError::new("invalid-json", "certificate missing atoms"))?;
        let mut atoms = Vec::with_capacity(atoms_json.len());
        for item in atoms_json {
            atoms.push(
                item.as_str()
                    .ok_or_else(|| AlgebraError::new("invalid-json", "atom name is not a string"))?
                    .to_string(),
            );
        }
        let rows_json = value
            .get("rows")
            .and_then(Json::as_array)
            .ok_or_else(|| AlgebraError::new("invalid-json", "certificate missing rows"))?;
        let mut rows = Vec::with_capacity(rows_json.len());
        for item in rows_json {
            let assignment_json = item
                .get("assignment")
                .and_then(Json::as_obj)
                .ok_or_else(|| AlgebraError::new("invalid-json", "row missing assignment"))?;
            let mut assignment = BTreeMap::new();
            for (name, flag) in assignment_json {
                assignment.insert(
                    name.clone(),
                    flag.as_bool().ok_or_else(|| {
                        AlgebraError::new("invalid-json", "assignment value is not a boolean")
                    })?,
                );
            }
            let holds = item
                .get_bool("holds")
                .ok_or_else(|| AlgebraError::new("invalid-json", "row missing holds"))?;
            rows.push(TruthTableRow { assignment, holds });
        }
        Ok(TruthTableCertificate { atoms, rows })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProofPayload {
    NaturalDeduction(Vec<ProofStep>),
    FiniteValuation(TruthTableCertificate),
}

impl ProofPayload {
    pub fn to_json(&self) -> Json {
        match self {
            ProofPayload::NaturalDeduction(steps) => Json::object([
                ("kind", Json::Str("natural_deduction".to_string())),
                (
                    "steps",
                    Json::Arr(steps.iter().map(ProofStep::to_json).collect()),
                ),
            ]),
            ProofPayload::FiniteValuation(certificate) => Json::object([
                ("kind", Json::Str("finite_valuation".to_string())),
                ("certificate", certificate.to_json()),
            ]),
        }
    }

    pub fn from_json(value: &Json) -> Result<ProofPayload, AlgebraError> {
        let kind = value
            .get_str("kind")
            .ok_or_else(|| AlgebraError::new("invalid-json", "proof payload missing kind"))?;
        match kind {
            "natural_deduction" => {
                let steps_json = value
                    .get("steps")
                    .and_then(Json::as_array)
                    .ok_or_else(|| AlgebraError::new("invalid-json", "missing proof steps"))?;
                let mut steps = Vec::with_capacity(steps_json.len());
                for item in steps_json {
                    steps.push(ProofStep::from_json(item)?);
                }
                Ok(ProofPayload::NaturalDeduction(steps))
            }
            "finite_valuation" => Ok(ProofPayload::FiniteValuation(
                TruthTableCertificate::from_json(value.get("certificate").ok_or_else(|| {
                    AlgebraError::new("invalid-json", "missing truth-table certificate")
                })?)?,
            )),
            other => err("invalid-json", format!("unknown proof kind {other:?}")),
        }
    }
}

// ---------------------------------------------------------------------------
// Bindings and evidence objects
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EvidenceBindings {
    pub semantic: BTreeMap<String, String>,
    pub subject: BTreeMap<String, String>,
    pub attestation: BTreeMap<String, String>,
}

impl EvidenceBindings {
    fn validate(&self) -> Result<(), AlgebraError> {
        for map in [&self.semantic, &self.subject, &self.attestation] {
            for (id, digest) in map {
                if id.trim().is_empty() {
                    return err("invalid-binding", "binding dependency id is empty");
                }
                if !sha256::is_hex_digest(digest) {
                    return err(
                        "invalid-binding",
                        format!("binding digest for {id:?} is not 64 hex characters"),
                    );
                }
            }
        }
        Ok(())
    }

    fn to_json(&self) -> Json {
        let map = |values: &BTreeMap<String, String>| {
            Json::Obj(
                values
                    .iter()
                    .map(|(key, value)| (key.clone(), Json::Str(value.clone())))
                    .collect(),
            )
        };
        Json::object([
            ("semantic", map(&self.semantic)),
            ("subject", map(&self.subject)),
            ("attestation", map(&self.attestation)),
        ])
    }

    fn from_json(value: &Json) -> Result<EvidenceBindings, AlgebraError> {
        let read_map = |key: &str| -> Result<BTreeMap<String, String>, AlgebraError> {
            let obj = value.get(key).and_then(Json::as_obj).ok_or_else(|| {
                AlgebraError::new("invalid-json", format!("bindings missing {key}"))
            })?;
            let mut out = BTreeMap::new();
            for (id, digest) in obj {
                let digest = digest.as_str().ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-json",
                        format!("binding {key}.{id} is not a string"),
                    )
                })?;
                out.insert(id.clone(), digest.to_string());
            }
            Ok(out)
        };
        Ok(EvidenceBindings {
            semantic: read_map("semantic")?,
            subject: read_map("subject")?,
            attestation: read_map("attestation")?,
        })
    }

    fn merge(&self, other: &EvidenceBindings) -> Result<EvidenceBindings, AlgebraError> {
        fn merge_map(
            left: &BTreeMap<String, String>,
            right: &BTreeMap<String, String>,
            kind: &'static str,
        ) -> Result<BTreeMap<String, String>, AlgebraError> {
            let mut out = left.clone();
            for (id, digest) in right {
                if let Some(existing) = out.get(id) {
                    if existing != digest {
                        return err(
                            "binding-conflict",
                            format!("{kind} binding {id:?} conflicts: {existing} versus {digest}"),
                        );
                    }
                } else {
                    out.insert(id.clone(), digest.clone());
                }
            }
            Ok(out)
        }
        Ok(EvidenceBindings {
            semantic: merge_map(&self.semantic, &other.semantic, "semantic")?,
            subject: merge_map(&self.subject, &other.subject, "subject")?,
            attestation: merge_map(&self.attestation, &other.attestation, "attestation")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub statement: Statement,
    pub foundation: Foundation,
    pub proof: ProofPayload,
    pub bindings: EvidenceBindings,
    pub lineage: Vec<String>,
}

impl Evidence {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("schema", Json::Str(EVIDENCE_SCHEMA.to_string())),
            ("statement", self.statement.to_json()),
            (
                "foundation",
                Json::Str(self.foundation.as_str().to_string()),
            ),
            ("proof", self.proof.to_json()),
            ("bindings", self.bindings.to_json()),
            (
                "lineage",
                Json::Arr(self.lineage.iter().cloned().map(Json::Str).collect()),
            ),
        ])
    }

    pub fn canonical_json(&self) -> String {
        json::encode(&self.to_json())
    }

    pub fn digest(&self) -> String {
        sha256::hex(self.canonical_json().as_bytes())
    }

    pub fn proof_digest(&self) -> String {
        sha256::hex(json::encode(&self.proof.to_json()).as_bytes())
    }

    pub fn from_json(value: &Json) -> Result<Evidence, AlgebraError> {
        let schema = value
            .get_str("schema")
            .ok_or_else(|| AlgebraError::new("invalid-json", "evidence missing schema"))?;
        if schema != EVIDENCE_SCHEMA {
            return err(
                "invalid-json",
                format!("unexpected evidence schema {schema:?}"),
            );
        }
        let statement = Statement::from_json(
            value
                .get("statement")
                .ok_or_else(|| AlgebraError::new("invalid-json", "evidence missing statement"))?,
        )?;
        let foundation =
            Foundation::parse(value.get_str("foundation").ok_or_else(|| {
                AlgebraError::new("invalid-json", "evidence missing foundation")
            })?)?;
        let proof = ProofPayload::from_json(
            value
                .get("proof")
                .ok_or_else(|| AlgebraError::new("invalid-json", "evidence missing proof"))?,
        )?;
        let bindings = EvidenceBindings::from_json(
            value
                .get("bindings")
                .ok_or_else(|| AlgebraError::new("invalid-json", "evidence missing bindings"))?,
        )?;
        let lineage_json = value
            .get("lineage")
            .and_then(Json::as_array)
            .ok_or_else(|| AlgebraError::new("invalid-json", "evidence missing lineage"))?;
        let mut lineage = Vec::with_capacity(lineage_json.len());
        for item in lineage_json {
            lineage.push(
                item.as_str()
                    .ok_or_else(|| {
                        AlgebraError::new("invalid-json", "lineage item is not a string")
                    })?
                    .to_string(),
            );
        }
        Ok(Evidence {
            statement,
            foundation,
            proof,
            bindings,
            lineage,
        })
    }
}

// ---------------------------------------------------------------------------
// Independent replay and finite semantics
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceCheck {
    pub foundation: Foundation,
    pub theorem_id: String,
    pub statement_digest: String,
    pub proof_digest: String,
    pub evidence_digest: String,
    pub proof_steps: usize,
    pub used_assumptions: Vec<Formula>,
    pub atoms: usize,
    pub semantic_model_checked: bool,
    pub valuation_rows: usize,
}

fn assignment_for(atoms: &[String], mask: usize) -> BTreeMap<String, bool> {
    let mut assignment = BTreeMap::new();
    for (index, atom) in atoms.iter().enumerate() {
        assignment.insert(atom.clone(), ((mask >> index) & 1) == 1);
    }
    assignment
}

pub fn semantic_entails(statement: &Statement) -> Result<bool, AlgebraError> {
    let atoms: Vec<String> = statement.all_atoms().into_iter().collect();
    if atoms.len() > MAX_ATOMS {
        return err(
            "too-many-atoms",
            format!(
                "formula has {} atoms, above the finite-valuation bound {MAX_ATOMS}",
                atoms.len()
            ),
        );
    }
    let total = 1usize << atoms.len();
    for mask in 0..total {
        let assignment = assignment_for(&atoms, mask);
        let assumptions_hold = statement
            .assumptions
            .iter()
            .all(|assumption| assumption.eval(&assignment));
        if assumptions_hold && !statement.conclusion.eval(&assignment) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn generate_truth_table(statement: &Statement) -> Result<TruthTableCertificate, AlgebraError> {
    let atoms: Vec<String> = statement.all_atoms().into_iter().collect();
    if atoms.len() > MAX_ATOMS {
        return err(
            "too-many-atoms",
            format!(
                "formula has {} atoms, above the finite-valuation bound {MAX_ATOMS}",
                atoms.len()
            ),
        );
    }
    let total = 1usize << atoms.len();
    let mut rows = Vec::with_capacity(total);
    for mask in 0..total {
        let assignment = assignment_for(&atoms, mask);
        let assumptions_hold = statement
            .assumptions
            .iter()
            .all(|assumption| assumption.eval(&assignment));
        let conclusion_holds = statement.conclusion.eval(&assignment);
        let holds = !assumptions_hold || conclusion_holds;
        if !holds {
            return err(
                "counterexample",
                format!(
                    "statement {:?} has a falsifying valuation",
                    statement.theorem_id
                ),
            );
        }
        rows.push(TruthTableRow { assignment, holds });
    }
    Ok(TruthTableCertificate { atoms, rows })
}

fn replay_natural_deduction(
    statement: &Statement,
    steps: &[ProofStep],
) -> Result<(Formula, Vec<Formula>), AlgebraError> {
    if steps.is_empty() {
        return err("invalid-proof", "proof has no steps");
    }
    let mut proven: Vec<Formula> = Vec::with_capacity(steps.len());
    let mut used: BTreeSet<Formula> = BTreeSet::new();
    let mut used_order: Vec<Formula> = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        let formula = match step {
            ProofStep::Assume(formula) => {
                if !statement.assumptions.contains(formula) {
                    return err(
                        "invalid-proof",
                        format!("step {index}: assumption {formula:?} is not declared"),
                    );
                }
                if used.insert(formula.clone()) {
                    used_order.push(formula.clone());
                }
                formula.clone()
            }
            ProofStep::Mp {
                implication,
                antecedent,
            } => {
                let imp = proven.get(*implication).ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-proof",
                        format!("step {index}: implication index {implication} out of range"),
                    )
                })?;
                let ant = proven.get(*antecedent).ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-proof",
                        format!("step {index}: antecedent index {antecedent} out of range"),
                    )
                })?;
                match imp {
                    Formula::Imp(left, right) if left.as_ref() == ant => right.as_ref().clone(),
                    _ => {
                        return err(
                            "invalid-proof",
                            format!("step {index}: modus ponens does not match"),
                        )
                    }
                }
            }
            ProofStep::AndIntro { left, right } => {
                let a = proven.get(*left).ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-proof",
                        format!("step {index}: left index {left} out of range"),
                    )
                })?;
                let b = proven.get(*right).ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-proof",
                        format!("step {index}: right index {right} out of range"),
                    )
                })?;
                Formula::And(Box::new(a.clone()), Box::new(b.clone()))
            }
            ProofStep::AndElimLeft { source } => {
                let src = proven.get(*source).ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-proof",
                        format!("step {index}: source index {source} out of range"),
                    )
                })?;
                match src {
                    Formula::And(left, _) => left.as_ref().clone(),
                    _ => {
                        return err(
                            "invalid-proof",
                            format!("step {index}: and_elim_left on non-conjunction"),
                        )
                    }
                }
            }
            ProofStep::AndElimRight { source } => {
                let src = proven.get(*source).ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-proof",
                        format!("step {index}: source index {source} out of range"),
                    )
                })?;
                match src {
                    Formula::And(_, right) => right.as_ref().clone(),
                    _ => {
                        return err(
                            "invalid-proof",
                            format!("step {index}: and_elim_right on non-conjunction"),
                        )
                    }
                }
            }
            ProofStep::OrIntroLeft { source, right } => {
                let src = proven.get(*source).ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-proof",
                        format!("step {index}: source index {source} out of range"),
                    )
                })?;
                Formula::Or(Box::new(src.clone()), Box::new(right.clone()))
            }
            ProofStep::OrIntroRight { left, source } => {
                let src = proven.get(*source).ok_or_else(|| {
                    AlgebraError::new(
                        "invalid-proof",
                        format!("step {index}: source index {source} out of range"),
                    )
                })?;
                Formula::Or(Box::new(left.clone()), Box::new(src.clone()))
            }
        };
        proven.push(formula);
    }
    let last = proven
        .last()
        .cloned()
        .unwrap_or_else(|| statement.conclusion.clone());
    Ok((last, used_order))
}

fn check_finite_valuation(
    statement: &Statement,
    certificate: &TruthTableCertificate,
) -> Result<usize, AlgebraError> {
    let atoms: Vec<String> = statement.all_atoms().into_iter().collect();
    if atoms.len() > MAX_ATOMS {
        return err(
            "too-many-atoms",
            format!(
                "formula has {} atoms, above the finite-valuation bound {MAX_ATOMS}",
                atoms.len()
            ),
        );
    }
    if certificate.atoms != atoms {
        return err(
            "invalid-proof",
            "truth-table certificate atom list does not match statement",
        );
    }
    let total = 1usize << atoms.len();
    if certificate.rows.len() != total {
        return err(
            "invalid-proof",
            format!(
                "truth-table certificate has {} rows, expected {total}",
                certificate.rows.len()
            ),
        );
    }
    for mask in 0..total {
        let expected = assignment_for(&atoms, mask);
        let row = &certificate.rows[mask];
        if row.assignment != expected {
            return err(
                "invalid-proof",
                format!("truth-table row {mask} assignment mismatch"),
            );
        }
        let assumptions_hold = statement
            .assumptions
            .iter()
            .all(|assumption| assumption.eval(&expected));
        let expected_holds = !assumptions_hold || statement.conclusion.eval(&expected);
        if row.holds != expected_holds {
            return err(
                "invalid-proof",
                format!("truth-table row {mask} holds flag mismatch"),
            );
        }
        if !expected_holds {
            return err(
                "counterexample",
                format!("truth-table row {mask} falsifies the statement"),
            );
        }
    }
    Ok(total)
}

pub fn check_evidence(evidence: &Evidence) -> Result<EvidenceCheck, AlgebraError> {
    let normalized = normalize_assumptions(evidence.statement.assumptions.clone());
    if normalized != evidence.statement.assumptions {
        return err(
            "invalid-statement",
            "statement assumptions are not in canonical sorted unique order",
        );
    }
    evidence.statement.conclusion.validate()?;
    for assumption in &evidence.statement.assumptions {
        assumption.validate()?;
    }
    evidence.bindings.validate()?;
    let (proof_steps, used_assumptions, valuation_rows) =
        match (&evidence.foundation, &evidence.proof) {
            (Foundation::NaturalDeduction, ProofPayload::NaturalDeduction(steps)) => {
                let (last, used) = replay_natural_deduction(&evidence.statement, steps)?;
                if last != evidence.statement.conclusion {
                    return err(
                        "invalid-proof",
                        "final proof formula does not match the statement conclusion",
                    );
                }
                (steps.len(), used, 0)
            }
            (Foundation::FiniteValuation, ProofPayload::FiniteValuation(certificate)) => {
                let rows = check_finite_valuation(&evidence.statement, certificate)?;
                (certificate.rows.len(), Vec::new(), rows)
            }
            (Foundation::NaturalDeduction, ProofPayload::FiniteValuation(_)) => {
                return err(
                    "foundation-mismatch",
                    "foundation natural_deduction does not accept a finite_valuation payload",
                )
            }
            (Foundation::FiniteValuation, ProofPayload::NaturalDeduction(_)) => {
                return err(
                    "foundation-mismatch",
                    "foundation finite_valuation does not accept a natural_deduction payload",
                )
            }
        };
    let atoms = evidence.statement.all_atoms().len();
    let semantic_model_checked = atoms <= MAX_ATOMS;
    if semantic_model_checked {
        if !semantic_entails(&evidence.statement)? {
            return err(
                "counterexample",
                format!(
                    "statement {:?} is not entailed by its assumptions",
                    evidence.statement.theorem_id
                ),
            );
        }
    }
    Ok(EvidenceCheck {
        foundation: evidence.foundation,
        theorem_id: evidence.statement.theorem_id.clone(),
        statement_digest: evidence.statement.digest(),
        proof_digest: evidence.proof_digest(),
        evidence_digest: evidence.digest(),
        proof_steps,
        used_assumptions,
        atoms,
        semantic_model_checked,
        valuation_rows,
    })
}

// ---------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------

/// Reuse: identity on checked evidence. Every digest is unchanged.
pub fn reuse(evidence: &Evidence) -> Result<Evidence, AlgebraError> {
    check_evidence(evidence)?;
    Ok(evidence.clone())
}

/// Compose two checked implications/results by modus ponens.
pub fn compose_mp(implication: &Evidence, antecedent: &Evidence) -> Result<Evidence, AlgebraError> {
    check_evidence(implication)?;
    check_evidence(antecedent)?;
    if implication.foundation != antecedent.foundation {
        return err(
            "foundation-mismatch",
            format!(
                "cannot compose across foundations {} and {}",
                implication.foundation.as_str(),
                antecedent.foundation.as_str()
            ),
        );
    }
    let (left, right) = match &implication.statement.conclusion {
        Formula::Imp(left, right) => (left.as_ref().clone(), right.as_ref().clone()),
        _ => {
            return err(
                "compose-type-mismatch",
                "implication evidence conclusion is not an implication",
            )
        }
    };
    if left != antecedent.statement.conclusion {
        return err(
            "compose-antecedent-mismatch",
            "antecedent conclusion does not match the implication's left side",
        );
    }
    let mut assumptions = implication.statement.assumptions.clone();
    assumptions.extend(antecedent.statement.assumptions.iter().cloned());
    let theorem_id = format!(
        "compose[{}|{}]",
        implication.statement.theorem_id, antecedent.statement.theorem_id
    );
    let statement = Statement::new(theorem_id, assumptions, right)?;
    let proof = match (&implication.proof, &antecedent.proof) {
        (
            ProofPayload::NaturalDeduction(left_steps),
            ProofPayload::NaturalDeduction(right_steps),
        ) => {
            let mut steps = left_steps.clone();
            let offset = steps.len();
            steps.extend(right_steps.iter().cloned());
            let implication_index = offset
                .checked_sub(1)
                .ok_or_else(|| AlgebraError::new("invalid-proof", "empty implication proof"))?;
            let antecedent_index = steps
                .len()
                .checked_sub(1)
                .ok_or_else(|| AlgebraError::new("invalid-proof", "empty antecedent proof"))?;
            steps.push(ProofStep::Mp {
                implication: implication_index,
                antecedent: antecedent_index,
            });
            ProofPayload::NaturalDeduction(steps)
        }
        (ProofPayload::FiniteValuation(_), ProofPayload::FiniteValuation(_)) => {
            ProofPayload::FiniteValuation(generate_truth_table(&statement)?)
        }
        _ => {
            return err(
                "foundation-mismatch",
                "proof payloads do not match the common foundation",
            )
        }
    };
    let bindings = implication.bindings.merge(&antecedent.bindings)?;
    let mut lineage = Vec::new();
    lineage.extend(implication.lineage.iter().cloned());
    lineage.extend(antecedent.lineage.iter().cloned());
    lineage.push(implication.digest());
    lineage.push(antecedent.digest());
    let evidence = Evidence {
        statement,
        foundation: implication.foundation,
        proof,
        bindings,
        lineage,
    };
    check_evidence(&evidence)?;
    Ok(evidence)
}

// ---------------------------------------------------------------------------
// Lossless compression
// ---------------------------------------------------------------------------

fn lzss_encode(input: &[u8]) -> Vec<u8> {
    const MAX_DISTANCE: usize = 4096;
    const MAX_LENGTH: usize = 255;
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < input.len() {
        let max_distance = index.min(MAX_DISTANCE);
        let max_length = (input.len() - index).min(MAX_LENGTH);
        let mut best_length = 0usize;
        let mut best_distance = 0usize;
        if max_length >= 3 && max_distance > 0 {
            for distance in 1..=max_distance {
                let mut length = 0usize;
                while length < max_length
                    && input[index + length] == input[index - distance + length]
                {
                    length += 1;
                }
                if length >= 3 && length > best_length {
                    best_length = length;
                    best_distance = distance;
                    if length == max_length {
                        break;
                    }
                }
            }
        }
        if best_length >= 3 {
            out.push(1);
            out.extend_from_slice(&(best_distance as u16).to_le_bytes());
            out.push(best_length as u8);
            index += best_length;
        } else {
            out.push(0);
            out.push(input[index]);
            index += 1;
        }
    }
    out
}

fn lzss_decode(encoded: &[u8]) -> Result<Vec<u8>, AlgebraError> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < encoded.len() {
        let tag = encoded[index];
        index += 1;
        match tag {
            0 => {
                if index >= encoded.len() {
                    return err("invalid-compression", "truncated literal token");
                }
                out.push(encoded[index]);
                index += 1;
            }
            1 => {
                if index + 3 > encoded.len() {
                    return err("invalid-compression", "truncated match token");
                }
                let distance = u16::from_le_bytes([encoded[index], encoded[index + 1]]) as usize;
                let length = encoded[index + 2] as usize;
                index += 3;
                if distance == 0 || distance > out.len() {
                    return err("invalid-compression", "match distance out of range");
                }
                if length < 3 {
                    return err("invalid-compression", "match length below minimum");
                }
                for _ in 0..length {
                    let byte = out[out.len() - distance];
                    out.push(byte);
                }
            }
            other => {
                return err(
                    "invalid-compression",
                    format!("unknown compression tag {other}"),
                )
            }
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressedEvidence {
    pub compression: String,
    pub theorem_id: String,
    pub statement_digest: String,
    pub proof_digest: String,
    pub evidence_digest: String,
    pub original_len: usize,
    pub compressed_len: usize,
    pub compressed_digest: String,
    pub compressed_bytes: Vec<u8>,
}

impl CompressedEvidence {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("compression", Json::Str(self.compression.clone())),
            ("theorem_id", Json::Str(self.theorem_id.clone())),
            ("statement_digest", Json::Str(self.statement_digest.clone())),
            ("proof_digest", Json::Str(self.proof_digest.clone())),
            ("evidence_digest", Json::Str(self.evidence_digest.clone())),
            ("original_len", Json::UInt(self.original_len as u64)),
            ("compressed_len", Json::UInt(self.compressed_len as u64)),
            (
                "compressed_digest",
                Json::Str(self.compressed_digest.clone()),
            ),
        ])
    }
}

/// Compress checked evidence without changing its mathematical meaning.
pub fn compress(evidence: &Evidence) -> Result<CompressedEvidence, AlgebraError> {
    let check = check_evidence(evidence)?;
    let canonical = evidence.canonical_json().into_bytes();
    let compressed = lzss_encode(&canonical);
    let restored = lzss_decode(&compressed)?;
    if restored != canonical {
        return err(
            "compression-roundtrip",
            "lossless compression did not round-trip exactly",
        );
    }
    Ok(CompressedEvidence {
        compression: "lzss_v1".to_string(),
        theorem_id: evidence.statement.theorem_id.clone(),
        statement_digest: check.statement_digest,
        proof_digest: check.proof_digest,
        evidence_digest: check.evidence_digest,
        original_len: canonical.len(),
        compressed_len: compressed.len(),
        compressed_digest: sha256::hex(&compressed),
        compressed_bytes: compressed,
    })
}

/// Decompress and independently re-check evidence; corruption is refused.
pub fn decompress(compressed: &CompressedEvidence) -> Result<Evidence, AlgebraError> {
    if compressed.compression != "lzss_v1" {
        return err(
            "invalid-compression",
            format!("unsupported compression {:?}", compressed.compression),
        );
    }
    let encoded_digest = sha256::hex(&compressed.compressed_bytes);
    if encoded_digest != compressed.compressed_digest {
        return err(
            "corruption-detect",
            "compressed payload digest does not match compressed_digest",
        );
    }
    let bytes = lzss_decode(&compressed.compressed_bytes)?;
    if bytes.len() != compressed.original_len {
        return err(
            "corruption-detect",
            format!(
                "decompressed length {} does not match declared {}",
                bytes.len(),
                compressed.original_len
            ),
        );
    }
    if sha256::hex(&bytes) != compressed.evidence_digest {
        return err(
            "corruption-detect",
            "decompressed bytes do not match the expected evidence digest",
        );
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| AlgebraError::new("corruption-detect", "decompressed bytes are not UTF-8"))?;
    let parsed = json::parse_exact(text.as_bytes())
        .map_err(|error| AlgebraError::new("corruption-detect", error))?;
    let evidence = Evidence::from_json(&parsed)?;
    if evidence.canonical_json().as_bytes() != bytes.as_slice() {
        return err(
            "corruption-detect",
            "decompressed evidence is not in canonical encoding",
        );
    }
    let check = check_evidence(&evidence)?;
    if check.statement_digest != compressed.statement_digest
        || check.proof_digest != compressed.proof_digest
    {
        return err(
            "corruption-detect",
            "decompressed statement or proof digest differs from the compressed contract",
        );
    }
    Ok(evidence)
}

// ---------------------------------------------------------------------------
// Applicability after change
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Semantic,
    Subject,
    Attestation,
}

impl ChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeKind::Semantic => "semantic",
            ChangeKind::Subject => "subject",
            ChangeKind::Attestation => "attestation",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyChange {
    pub dependency_id: String,
    pub kind: ChangeKind,
    pub old_digest: String,
    pub new_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicabilityOutcome {
    pub dependency_id: String,
    pub kind: ChangeKind,
    pub status: String,
    pub severity: String,
    pub applicable: bool,
    pub statement_digest: String,
    pub evidence_digest: String,
    pub preserved: bool,
}

/// Assess applicability of checked evidence after a typed dependency change.
/// Evidence is never mutated; a mismatched edge is stale, never applicable.
pub fn applicability_after_change(
    evidence: &Evidence,
    change: &DependencyChange,
) -> Result<ApplicabilityOutcome, AlgebraError> {
    let check = check_evidence(evidence)?;
    if change.dependency_id.trim().is_empty() {
        return err("invalid-change", "dependency_id must be non-empty");
    }
    if !sha256::is_hex_digest(&change.old_digest) || !sha256::is_hex_digest(&change.new_digest) {
        return err("invalid-change", "change digests must be 64 hex characters");
    }
    let bindings = match change.kind {
        ChangeKind::Semantic => &evidence.bindings.semantic,
        ChangeKind::Subject => &evidence.bindings.subject,
        ChangeKind::Attestation => &evidence.bindings.attestation,
    };
    let Some(current) = bindings.get(&change.dependency_id) else {
        return Ok(ApplicabilityOutcome {
            dependency_id: change.dependency_id.clone(),
            kind: change.kind,
            status: "unaffected".to_string(),
            severity: "none".to_string(),
            applicable: true,
            statement_digest: check.statement_digest,
            evidence_digest: check.evidence_digest,
            preserved: true,
        });
    };
    if current != &change.old_digest {
        return err(
            "change-base-mismatch",
            format!(
                "declared old digest for {:?} is not the evidence's current binding",
                change.dependency_id
            ),
        );
    }
    if change.old_digest == change.new_digest {
        return Ok(ApplicabilityOutcome {
            dependency_id: change.dependency_id.clone(),
            kind: change.kind,
            status: "unaffected".to_string(),
            severity: "none".to_string(),
            applicable: true,
            statement_digest: check.statement_digest,
            evidence_digest: check.evidence_digest,
            preserved: true,
        });
    }
    let severity = match change.kind {
        ChangeKind::Semantic => "semantics_changed",
        ChangeKind::Subject => "subject_changed",
        ChangeKind::Attestation => "attestation_stale",
    };
    Ok(ApplicabilityOutcome {
        dependency_id: change.dependency_id.clone(),
        kind: change.kind,
        status: "stale".to_string(),
        severity: severity.to_string(),
        applicable: false,
        statement_digest: check.statement_digest,
        evidence_digest: check.evidence_digest,
        preserved: true,
    })
}

// ---------------------------------------------------------------------------
// Migration to another verification foundation
// ---------------------------------------------------------------------------

/// Migrate checked evidence to another foundation. Natural deduction evidence
/// can be migrated to the finite-valuation foundation by independently
/// generating and checking a complete valuation certificate. Migration back to
/// natural deduction requires an explicitly supplied translation proof which is
/// replayed under the target foundation.
pub fn migrate(
    evidence: &Evidence,
    target: Foundation,
    translation: Option<&ProofPayload>,
) -> Result<Evidence, AlgebraError> {
    check_evidence(evidence)?;
    if target == evidence.foundation {
        return err(
            "migration-noop",
            "source and target foundations are identical",
        );
    }
    let new_proof =
        match (evidence.foundation, target) {
            (Foundation::NaturalDeduction, Foundation::FiniteValuation) => {
                ProofPayload::FiniteValuation(generate_truth_table(&evidence.statement)?)
            }
            (Foundation::FiniteValuation, Foundation::NaturalDeduction) => match translation {
                Some(ProofPayload::NaturalDeduction(steps)) => {
                    ProofPayload::NaturalDeduction(steps.clone())
                }
                _ => return err(
                    "migration-translation-required",
                    "finite_valuation to natural_deduction migration requires a translation proof",
                ),
            },
            (Foundation::NaturalDeduction, Foundation::NaturalDeduction)
            | (Foundation::FiniteValuation, Foundation::FiniteValuation) => {
                return err(
                    "migration-noop",
                    "source and target foundations are identical",
                )
            }
        };
    let mut lineage = evidence.lineage.clone();
    lineage.push(format!(
        "migrated_from:{}:{}",
        evidence.foundation.as_str(),
        evidence.digest()
    ));
    let migrated = Evidence {
        statement: evidence.statement.clone(),
        foundation: target,
        proof: new_proof,
        bindings: evidence.bindings.clone(),
        lineage,
    };
    check_evidence(&migrated).map_err(|error| {
        AlgebraError::new(
            "target-foundation-rejected",
            format!("translated evidence was rejected by the target foundation: {error}"),
        )
    })?;
    if migrated.statement.digest() != evidence.statement.digest() {
        return err(
            "statement-digest-mismatch",
            "migration changed the statement digest",
        );
    }
    Ok(migrated)
}

// ---------------------------------------------------------------------------
// Recovery after corruption
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCopy {
    pub label: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryBundle {
    pub expected_evidence_digest: String,
    pub copies: Vec<RecoveryCopy>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryResult {
    pub evidence: Evidence,
    pub recovered_digest: String,
    pub valid_copies: usize,
    pub corrupted_copies: usize,
    pub corruption_detected: bool,
}

pub fn make_recovery_bundle(
    evidence: &Evidence,
    labels: &[&str],
) -> Result<RecoveryBundle, AlgebraError> {
    let check = check_evidence(evidence)?;
    if labels.len() < 2 {
        return err(
            "invalid-recovery-bundle",
            "a recovery bundle needs at least two replicated copies",
        );
    }
    let bytes = evidence.canonical_json().into_bytes();
    Ok(RecoveryBundle {
        expected_evidence_digest: check.evidence_digest,
        copies: labels
            .iter()
            .map(|label| RecoveryCopy {
                label: (*label).to_string(),
                bytes: bytes.clone(),
            })
            .collect(),
    })
}

pub fn recover_evidence(bundle: &RecoveryBundle) -> Result<RecoveryResult, AlgebraError> {
    if !sha256::is_hex_digest(&bundle.expected_evidence_digest) {
        return err(
            "invalid-recovery-bundle",
            "expected_evidence_digest is not 64 hex characters",
        );
    }
    if bundle.copies.is_empty() {
        return err("recovery-failed", "recovery bundle has no copies");
    }
    let mut valid: Option<Evidence> = None;
    let mut valid_copies = 0usize;
    let mut corrupted_copies = 0usize;
    for copy in &bundle.copies {
        if sha256::hex(&copy.bytes) != bundle.expected_evidence_digest {
            corrupted_copies += 1;
            continue;
        }
        let text = match std::str::from_utf8(&copy.bytes) {
            Ok(text) => text,
            Err(_) => {
                corrupted_copies += 1;
                continue;
            }
        };
        let parsed = match json::parse_exact(text.as_bytes()) {
            Ok(json) => json,
            Err(_) => {
                corrupted_copies += 1;
                continue;
            }
        };
        let evidence = match Evidence::from_json(&parsed) {
            Ok(evidence) => evidence,
            Err(_) => {
                corrupted_copies += 1;
                continue;
            }
        };
        if evidence.canonical_json().as_bytes() != copy.bytes.as_slice()
            || check_evidence(&evidence).is_err()
        {
            corrupted_copies += 1;
            continue;
        }
        valid_copies += 1;
        if valid.is_none() {
            valid = Some(evidence);
        }
    }
    match valid {
        Some(evidence) if valid_copies > 0 => Ok(RecoveryResult {
            recovered_digest: evidence.digest(),
            evidence,
            valid_copies,
            corrupted_copies,
            corruption_detected: corrupted_copies > 0,
        }),
        _ => err(
            "recovery-failed",
            format!(
                "no valid copy matched the expected evidence digest ({corrupted_copies} corrupt copy/copies)"
            ),
        ),
    }
}

// ---------------------------------------------------------------------------
// Weakening assumptions
// ---------------------------------------------------------------------------

/// Remove assumptions only when the proof does not use them (natural
/// deduction) or the strengthened conditional has a complete, valid finite
/// valuation certificate. The theorem identity and conclusion are preserved.
pub fn weaken_assumptions(
    evidence: &Evidence,
    remove: &[Formula],
) -> Result<Evidence, AlgebraError> {
    check_evidence(evidence)?;
    if remove.is_empty() {
        return err(
            "no-assumptions-removed",
            "weaken requires at least one assumption",
        );
    }
    let mut new_assumptions = evidence.statement.assumptions.clone();
    for formula in remove {
        if !new_assumptions.contains(formula) {
            return err(
                "unknown-assumption",
                format!("assumption {formula:?} is not present in the statement"),
            );
        }
        new_assumptions.retain(|existing| existing != formula);
    }
    let statement = Statement::new(
        evidence.statement.theorem_id.clone(),
        new_assumptions,
        evidence.statement.conclusion.clone(),
    )?;
    let new_proof = match (&evidence.foundation, &evidence.proof) {
        (Foundation::NaturalDeduction, ProofPayload::NaturalDeduction(steps)) => {
            let mut used = BTreeSet::new();
            for step in steps {
                if let ProofStep::Assume(formula) = step {
                    used.insert(formula.clone());
                }
            }
            for formula in remove {
                if used.contains(formula) {
                    return err(
                        "assumption-used",
                        format!("cannot remove assumption {formula:?}: the proof uses it"),
                    );
                }
            }
            ProofPayload::NaturalDeduction(steps.clone())
        }
        (Foundation::FiniteValuation, ProofPayload::FiniteValuation(_)) => {
            ProofPayload::FiniteValuation(generate_truth_table(&statement)?)
        }
        _ => {
            return err(
                "foundation-mismatch",
                "proof payload does not match the declared foundation",
            )
        }
    };
    let mut lineage = evidence.lineage.clone();
    lineage.push(format!(
        "weakened_from:{}:{}",
        evidence.statement.digest(),
        evidence.digest()
    ));
    let weakened = Evidence {
        statement,
        foundation: evidence.foundation,
        proof: new_proof,
        bindings: evidence.bindings.clone(),
        lineage,
    };
    check_evidence(&weakened)?;
    if weakened.statement.theorem_id != evidence.statement.theorem_id
        || weakened.statement.conclusion != evidence.statement.conclusion
    {
        return err(
            "statement-digest-mismatch",
            "weakening changed the theorem identity or conclusion",
        );
    }
    Ok(weakened)
}

// ---------------------------------------------------------------------------
// Independent reconstruction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconstructRequest {
    pub statement: Statement,
    pub expected_statement_digest: String,
    pub foundation: Foundation,
    pub witness: Option<ProofPayload>,
}

pub fn independently_reconstruct(request: &ReconstructRequest) -> Result<Evidence, AlgebraError> {
    if !sha256::is_hex_digest(&request.expected_statement_digest) {
        return err(
            "invalid-digest",
            "expected_statement_digest is not 64 hex characters",
        );
    }
    let digest = request.statement.digest();
    if digest != request.expected_statement_digest {
        return err(
            "statement-digest-mismatch",
            format!(
                "statement digest {digest} does not match expected {}",
                request.expected_statement_digest
            ),
        );
    }
    let proof = match request.foundation {
        Foundation::NaturalDeduction => match &request.witness {
            Some(ProofPayload::NaturalDeduction(steps)) => {
                ProofPayload::NaturalDeduction(steps.clone())
            }
            _ => {
                return err(
                    "witness-required",
                    "independent natural-deduction reconstruction requires a proof witness",
                )
            }
        },
        Foundation::FiniteValuation => {
            ProofPayload::FiniteValuation(generate_truth_table(&request.statement)?)
        }
    };
    let evidence = Evidence {
        statement: request.statement.clone(),
        foundation: request.foundation,
        proof,
        bindings: EvidenceBindings::default(),
        lineage: vec!["independent_reconstruction".to_string()],
    };
    check_evidence(&evidence)?;
    Ok(evidence)
}

// ---------------------------------------------------------------------------
// Report and exhaustive finite-model checks
// ---------------------------------------------------------------------------

fn atom(name: &str) -> Formula {
    Formula::Atom(name.to_string())
}

fn jstr(value: impl Into<String>) -> Json {
    Json::Str(value.into())
}

fn h(s: &str) -> String {
    sha256::hex(s.as_bytes())
}

fn outcome_json(result: &Result<ApplicabilityOutcome, AlgebraError>) -> Json {
    match result {
        Ok(outcome) => Json::object([
            ("status", jstr(outcome.status.clone())),
            ("severity", jstr(outcome.severity.clone())),
            ("applicable", Json::Bool(outcome.applicable)),
            ("statement_digest", jstr(outcome.statement_digest.clone())),
            ("evidence_digest", jstr(outcome.evidence_digest.clone())),
            ("preserved", Json::Bool(outcome.preserved)),
        ]),
        Err(error) => Json::object([
            ("status", jstr("refused")),
            ("code", jstr(error.code)),
            ("message", jstr(error.message.clone())),
        ]),
    }
}

fn error_code(result: &Result<Evidence, AlgebraError>) -> String {
    match result {
        Ok(_) => "ok".to_string(),
        Err(error) => error.code.to_string(),
    }
}

fn nd_steps_from_proof(proof: &ProofPayload) -> Option<Vec<ProofStep>> {
    match proof {
        ProofPayload::NaturalDeduction(steps) => Some(steps.clone()),
        ProofPayload::FiniteValuation(_) => None,
    }
}

fn formula_universe() -> Vec<Formula> {
    let atoms = [atom("p"), atom("q")];
    let mut formulas = atoms.to_vec();
    for value in &atoms {
        formulas.push(Formula::not(value.clone()));
    }
    for left in &atoms {
        for right in &atoms {
            formulas.push(Formula::and(left.clone(), right.clone()));
            formulas.push(Formula::or(left.clone(), right.clone()));
            formulas.push(Formula::imp(left.clone(), right.clone()));
        }
    }
    formulas.sort();
    formulas.dedup();
    formulas
}

fn exhaustive_rule_soundness(formulas: &[Formula]) -> Json {
    let atoms = vec!["p".to_string(), "q".to_string()];
    let mut checks = 0usize;
    let mut unsound = 0usize;
    for mask in 0..4usize {
        let assignment = assignment_for(&atoms, mask);
        for a in formulas {
            let av = a.eval(&assignment);
            for b in formulas {
                let bv = b.eval(&assignment);
                let imp = Formula::imp(a.clone(), b.clone());
                let and = Formula::and(a.clone(), b.clone());
                let or = Formula::or(a.clone(), b.clone());
                // modus ponens
                checks += 1;
                if av && imp.eval(&assignment) && !bv {
                    unsound += 1;
                }
                // conjunction introduction/elimination
                checks += 1;
                if av && bv && !and.eval(&assignment) {
                    unsound += 1;
                }
                checks += 1;
                if and.eval(&assignment) && !(av && bv) {
                    unsound += 1;
                }
                // disjunction introduction
                checks += 1;
                if av && !or.eval(&assignment) {
                    unsound += 1;
                }
                checks += 1;
                if bv && !or.eval(&assignment) {
                    unsound += 1;
                }
            }
        }
    }
    Json::object([
        ("assignments", Json::UInt(4)),
        ("formula_count", Json::UInt(formulas.len() as u64)),
        ("rule_checks", Json::UInt(checks as u64)),
        ("unsound_checks", Json::UInt(unsound as u64)),
        ("all_sound", Json::Bool(unsound == 0)),
    ])
}

fn exhaustive_checker_agreement(formulas: &[Formula]) -> Json {
    let mut enumerated = 0usize;
    let mut accepted = 0usize;
    let mut rejected = 0usize;
    let mut unsound_accepted = 0usize;
    let mut accepted_semantically_valid = 0usize;
    for first in formulas {
        // Negative variants: undeclared assumption and wrong conclusion must
        // be rejected rather than accepted.
        let negative_conclusion = if *first == atom("p") {
            atom("q")
        } else {
            atom("p")
        };
        for (assumptions, conclusion) in [
            (Vec::new(), first.clone()),
            (vec![first.clone()], negative_conclusion),
        ] {
            if let Ok(statement) = Statement::new("exhaustive-negative", assumptions, conclusion) {
                let evidence = Evidence {
                    statement,
                    foundation: Foundation::NaturalDeduction,
                    proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(first.clone())]),
                    bindings: EvidenceBindings::default(),
                    lineage: vec!["exhaustive-negative".to_string()],
                };
                enumerated += 1;
                match check_evidence(&evidence) {
                    Ok(_) => {
                        accepted += 1;
                        if semantic_entails(&evidence.statement) == Ok(true) {
                            accepted_semantically_valid += 1;
                        } else {
                            unsound_accepted += 1;
                        }
                    }
                    Err(_) => rejected += 1,
                }
            }
        }
        let base_steps = vec![ProofStep::Assume(first.clone())];
        let mut variants: Vec<(Vec<Formula>, Vec<ProofStep>)> = Vec::new();
        // one-step Assume
        variants.push((vec![first.clone()], base_steps.clone()));
        // two-step rules over the universe
        variants.push((
            vec![first.clone()],
            vec![
                ProofStep::Assume(first.clone()),
                ProofStep::Assume(first.clone()),
            ],
        ));
        variants.push((
            vec![first.clone()],
            vec![
                ProofStep::Assume(first.clone()),
                ProofStep::AndIntro { left: 0, right: 0 },
            ],
        ));
        variants.push((
            vec![first.clone()],
            vec![
                ProofStep::Assume(first.clone()),
                ProofStep::Mp {
                    implication: 0,
                    antecedent: 0,
                },
            ],
        ));
        for other in formulas {
            variants.push((
                vec![first.clone(), other.clone()],
                vec![
                    ProofStep::Assume(first.clone()),
                    ProofStep::Assume(other.clone()),
                ],
            ));
            variants.push((
                vec![first.clone()],
                vec![
                    ProofStep::Assume(first.clone()),
                    ProofStep::OrIntroLeft {
                        source: 0,
                        right: other.clone(),
                    },
                ],
            ));
            variants.push((
                vec![first.clone()],
                vec![
                    ProofStep::Assume(first.clone()),
                    ProofStep::OrIntroRight {
                        left: other.clone(),
                        source: 0,
                    },
                ],
            ));
            variants.push((
                vec![first.clone()],
                vec![
                    ProofStep::Assume(first.clone()),
                    ProofStep::AndIntro { left: 0, right: 0 },
                ],
            ));
            let _ = other;
        }
        for (assumptions, mut steps) in variants {
            if steps.is_empty() {
                continue;
            }
            // Derive the candidate conclusion from the last step by replaying
            // through a synthetic checker call via check_evidence, using a
            // placeholder conclusion is not possible; instead only construct
            // statements whose conclusion is syntactically recoverable from a
            // single-step assumption or a simple rule.
            let conclusion = match steps.last().unwrap() {
                ProofStep::Assume(f) => f.clone(),
                ProofStep::AndIntro { .. } => {
                    // conclusion is conjunction of the referenced formulas
                    let (left, right) = match &steps[steps.len() - 2] {
                        ProofStep::Assume(f) => (f.clone(), f.clone()),
                        _ => continue,
                    };
                    Formula::and(left, right)
                }
                ProofStep::OrIntroLeft { right, .. } => {
                    let left = match &steps[steps.len() - 2] {
                        ProofStep::Assume(f) => f.clone(),
                        _ => continue,
                    };
                    Formula::or(left, right.clone())
                }
                ProofStep::OrIntroRight { left, .. } => {
                    let right = match &steps[steps.len() - 2] {
                        ProofStep::Assume(f) => f.clone(),
                        _ => continue,
                    };
                    Formula::or(left.clone(), right)
                }
                _ => continue,
            };
            steps.truncate(steps.len());
            let Ok(statement) = Statement::new("exhaustive", assumptions, conclusion) else {
                continue;
            };
            let evidence = Evidence {
                statement,
                foundation: Foundation::NaturalDeduction,
                proof: ProofPayload::NaturalDeduction(steps),
                bindings: EvidenceBindings::default(),
                lineage: vec!["exhaustive".to_string()],
            };
            enumerated += 1;
            match check_evidence(&evidence) {
                Ok(_) => {
                    accepted += 1;
                    match semantic_entails(&evidence.statement) {
                        Ok(true) => accepted_semantically_valid += 1,
                        _ => unsound_accepted += 1,
                    }
                }
                Err(_) => rejected += 1,
            }
        }
    }
    Json::object([
        ("proofs_enumerated", Json::UInt(enumerated as u64)),
        ("accepted", Json::UInt(accepted as u64)),
        ("rejected", Json::UInt(rejected as u64)),
        (
            "accepted_semantically_valid",
            Json::UInt(accepted_semantically_valid as u64),
        ),
        ("unsound_accepted", Json::UInt(unsound_accepted as u64)),
        ("all_accepted_sound", Json::Bool(unsound_accepted == 0)),
    ])
}

fn exhaustive_truth_table_agreement(formulas: &[Formula]) -> Json {
    let atoms = vec!["p".to_string(), "q".to_string()];
    let mut statements = 0usize;
    let mut semantic_true = 0usize;
    let mut semantic_false = 0usize;
    let mut disagreement = 0usize;
    let mut certificate_rows_checked = 0usize;
    let mut all_certificates_valid = true;
    for assumption in formulas {
        for conclusion in formulas {
            let Ok(statement) =
                Statement::new("table", vec![assumption.clone()], conclusion.clone())
            else {
                continue;
            };
            statements += 1;
            // brute-force semantics
            let mut holds = true;
            for mask in 0..4usize {
                let assignment = assignment_for(&atoms, mask);
                if assumption.eval(&assignment) && !conclusion.eval(&assignment) {
                    holds = false;
                    break;
                }
            }
            if holds {
                semantic_true += 1;
            } else {
                semantic_false += 1;
            }
            match generate_truth_table(&statement) {
                Ok(certificate) => {
                    if !holds {
                        disagreement += 1;
                    }
                    match check_finite_valuation(&statement, &certificate) {
                        Ok(rows) => certificate_rows_checked += rows,
                        Err(_) => {
                            disagreement += 1;
                            all_certificates_valid = false;
                        }
                    }
                }
                Err(error) => {
                    if holds || error.code != "counterexample" {
                        disagreement += 1;
                    }
                }
            }
        }
    }
    Json::object([
        ("statements_checked", Json::UInt(statements as u64)),
        ("semantically_valid", Json::UInt(semantic_true as u64)),
        ("semantically_invalid", Json::UInt(semantic_false as u64)),
        (
            "certificate_rows_checked",
            Json::UInt(certificate_rows_checked as u64),
        ),
        ("disagreements", Json::UInt(disagreement as u64)),
        (
            "all_certificates_valid",
            Json::Bool(all_certificates_valid && disagreement == 0),
        ),
    ])
}

fn invalid_evidence_fixtures() -> Vec<(&'static str, Evidence)> {
    let ok_statement = Statement::new("invalid.fixture", vec![atom("p")], atom("p")).unwrap();
    let ok_nd = Evidence {
        statement: ok_statement.clone(),
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(atom("p"))]),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let wrong_conclusion = Evidence {
        statement: Statement::new("invalid.conclusion", vec![atom("p")], atom("q")).unwrap(),
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(atom("p"))]),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let undeclared_assumption = Evidence {
        statement: Statement::new("invalid.assumption", vec![], atom("p")).unwrap(),
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(atom("p"))]),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let bad_mp = Evidence {
        statement: Statement::new("invalid.mp", vec![atom("p"), atom("q")], atom("r")).unwrap(),
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![
            ProofStep::Assume(atom("p")),
            ProofStep::Assume(atom("q")),
            ProofStep::Mp {
                implication: 0,
                antecedent: 1,
            },
        ]),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let out_of_range = Evidence {
        statement: ok_statement.clone(),
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![
            ProofStep::Assume(atom("p")),
            ProofStep::AndElimLeft { source: 7 },
        ]),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let foundation_mismatch = Evidence {
        statement: ok_statement,
        foundation: Foundation::FiniteValuation,
        proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(atom("p"))]),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let semantic_counterexample = Evidence {
        statement: Statement::new("invalid.semantic", vec![atom("p")], atom("q")).unwrap(),
        foundation: Foundation::FiniteValuation,
        proof: ProofPayload::FiniteValuation(TruthTableCertificate {
            atoms: vec!["p".to_string(), "q".to_string()],
            rows: vec![
                TruthTableRow {
                    assignment: BTreeMap::from([
                        ("p".to_string(), false),
                        ("q".to_string(), false),
                    ]),
                    holds: true,
                },
                TruthTableRow {
                    assignment: BTreeMap::from([("p".to_string(), true), ("q".to_string(), false)]),
                    holds: true,
                },
                TruthTableRow {
                    assignment: BTreeMap::from([("p".to_string(), false), ("q".to_string(), true)]),
                    holds: true,
                },
                TruthTableRow {
                    assignment: BTreeMap::from([("p".to_string(), true), ("q".to_string(), true)]),
                    holds: true,
                },
            ],
        }),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let _ = ok_nd;
    vec![
        ("wrong-conclusion", wrong_conclusion),
        ("undeclared-assumption", undeclared_assumption),
        ("invalid-modus-ponens", bad_mp),
        ("out-of-range-index", out_of_range),
        ("foundation-mismatch", foundation_mismatch),
        ("semantic-counterexample", semantic_counterexample),
    ]
}

pub fn build_report() -> Result<Json, AlgebraError> {
    // Core fixtures: implication + antecedent, composed by modus ponens.
    let p = atom("p");
    let q = atom("q");
    let implication_formula = Formula::imp(p.clone(), q.clone());
    let imp_statement = Statement::new(
        "algebra.fixture.implication",
        vec![implication_formula.clone()],
        implication_formula.clone(),
    )?;
    let imp_evidence = Evidence {
        statement: imp_statement.clone(),
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(implication_formula)]),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let arg_statement = Statement::new("algebra.fixture.antecedent", vec![p.clone()], p.clone())?;
    let arg_evidence = Evidence {
        statement: arg_statement.clone(),
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(p.clone())]),
        bindings: EvidenceBindings {
            semantic: BTreeMap::from([("dep.statement".to_string(), h("v1"))]),
            subject: BTreeMap::from([("dep.bytes".to_string(), h("bytes-v1"))]),
            attestation: BTreeMap::from([("dep.checker".to_string(), h("checker-v1"))]),
        },
        lineage: Vec::new(),
    };
    check_evidence(&imp_evidence)?;
    let arg_check = check_evidence(&arg_evidence)?;
    check_evidence(&imp_evidence)?;
    let composed = compose_mp(&imp_evidence, &arg_evidence)?;
    let composed_check = check_evidence(&composed)?;

    // Reuse preserves every digest.
    let reused = reuse(&composed)?;
    let reuse_invariant = reused.digest() == composed.digest()
        && reused.statement.digest() == composed.statement.digest()
        && reused.proof_digest() == composed.proof_digest();

    // Compression round trip on a deliberately repetitive valid proof, so the
    // measured fixture demonstrates an actual size reduction while preserving
    // every mathematical digest.
    let compression_statement =
        Statement::new("algebra.fixture.compression", vec![p.clone()], p.clone())?;
    let compression_steps: Vec<ProofStep> =
        (0..128).map(|_| ProofStep::Assume(p.clone())).collect();
    let compression_fixture = Evidence {
        statement: compression_statement,
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(compression_steps),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let compression_check = check_evidence(&compression_fixture)?;
    let compressed = compress(&compression_fixture)?;
    let restored = decompress(&compressed)?;
    let compression_invariant = restored.digest() == compression_fixture.digest()
        && restored.statement.digest() == compression_fixture.statement.digest()
        && restored.proof_digest() == compression_fixture.proof_digest()
        && compressed.compressed_len < compressed.original_len;
    // Corrupted compressed payload is refused (flip one byte).
    let mut tampered_compressed = compressed.clone();
    if let Some(byte) = tampered_compressed.compressed_bytes.first_mut() {
        *byte ^= 0x5a;
    }
    let corrupted_compression_code = match decompress(&tampered_compressed) {
        Ok(_) => "accepted".to_string(),
        Err(error) => error.code.to_string(),
    };

    // Applicability scenarios on the argument evidence bindings.
    let outcome_same = applicability_after_change(
        &arg_evidence,
        &DependencyChange {
            dependency_id: "dep.statement".to_string(),
            kind: ChangeKind::Semantic,
            old_digest: h("v1"),
            new_digest: h("v1"),
        },
    )?;
    let outcome_semantic = applicability_after_change(
        &arg_evidence,
        &DependencyChange {
            dependency_id: "dep.statement".to_string(),
            kind: ChangeKind::Semantic,
            old_digest: h("v1"),
            new_digest: h("v2"),
        },
    )?;
    let outcome_subject = applicability_after_change(
        &arg_evidence,
        &DependencyChange {
            dependency_id: "dep.bytes".to_string(),
            kind: ChangeKind::Subject,
            old_digest: h("bytes-v1"),
            new_digest: h("bytes-v2"),
        },
    )?;
    let outcome_attestation = applicability_after_change(
        &arg_evidence,
        &DependencyChange {
            dependency_id: "dep.checker".to_string(),
            kind: ChangeKind::Attestation,
            old_digest: h("checker-v1"),
            new_digest: h("checker-v2"),
        },
    )?;
    let outcome_unrelated = applicability_after_change(
        &arg_evidence,
        &DependencyChange {
            dependency_id: "dep.other".to_string(),
            kind: ChangeKind::Semantic,
            old_digest: h("other-v1"),
            new_digest: h("other-v2"),
        },
    )?;
    let outcome_bad_base = applicability_after_change(
        &arg_evidence,
        &DependencyChange {
            dependency_id: "dep.statement".to_string(),
            kind: ChangeKind::Semantic,
            old_digest: h("not-current"),
            new_digest: h("v2"),
        },
    );
    let applicability_invariant = outcome_same.preserved
        && outcome_semantic.preserved
        && outcome_semantic.statement_digest == arg_check.statement_digest
        && outcome_semantic.evidence_digest == arg_check.evidence_digest
        && !outcome_semantic.applicable
        && outcome_semantic.severity == "semantics_changed"
        && !outcome_subject.applicable
        && outcome_subject.severity == "subject_changed"
        && !outcome_attestation.applicable
        && outcome_attestation.severity == "attestation_stale"
        && outcome_unrelated.applicable
        && outcome_unrelated.status == "unaffected";

    // Migration to finite valuation and back with an explicit translation.
    let migrated_fv = migrate(&composed, Foundation::FiniteValuation, None)?;
    let migrated_fv_check = check_evidence(&migrated_fv)?;
    let migration_invariant = migrated_fv.statement.digest() == composed.statement.digest()
        && migrated_fv_check.statement_digest == composed_check.statement_digest
        && migrated_fv_check.semantic_model_checked
        && migrated_fv_check.foundation == Foundation::FiniteValuation;
    let reverse_proof = nd_steps_from_proof(&composed.proof);
    let migrated_back = migrate(
        &migrated_fv,
        Foundation::NaturalDeduction,
        reverse_proof
            .as_ref()
            .map(|steps| ProofPayload::NaturalDeduction(steps.clone()))
            .as_ref(),
    );
    let reverse_ok = match &migrated_back {
        Ok(evidence) => {
            check_evidence(evidence).is_ok()
                && evidence.statement.digest() == composed.statement.digest()
        }
        Err(_) => false,
    };
    let missing_translation_code =
        error_code(&migrate(&migrated_fv, Foundation::NaturalDeduction, None));
    let bad_translation = ProofPayload::NaturalDeduction(vec![ProofStep::Assume(atom("r"))]);
    let bad_translation_code = error_code(&migrate(
        &migrated_fv,
        Foundation::NaturalDeduction,
        Some(&bad_translation),
    ));

    // Recovery after corruption.
    let bundle = make_recovery_bundle(&composed, &["a", "b", "c"])?;
    let mut corrupted_bundle = bundle.clone();
    if let Some(byte) = corrupted_bundle.copies[1].bytes.first_mut() {
        *byte ^= 0x33;
    }
    let recovered = recover_evidence(&corrupted_bundle)?;
    let recovery_invariant = recovered.recovered_digest == composed.digest()
        && recovered.valid_copies == 2
        && recovered.corrupted_copies == 1
        && recovered.corruption_detected
        && recovered.evidence.digest() == composed.digest();
    let mut all_corrupt = bundle.clone();
    for copy in &mut all_corrupt.copies {
        if let Some(byte) = copy.bytes.first_mut() {
            *byte ^= 0x44;
        }
    }
    let all_corrupt_code = match recover_evidence(&all_corrupt) {
        Ok(_) => "accepted".to_string(),
        Err(error) => error.code.to_string(),
    };

    // Weakening assumptions.
    let extra_statement = Statement::new(
        "algebra.fixture.weakening",
        vec![q.clone(), p.clone()],
        p.clone(),
    )?;
    let extra_evidence = Evidence {
        statement: extra_statement,
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(p.clone())]),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let weakened = weaken_assumptions(&extra_evidence, &[q.clone()])?;
    let weakened_check = check_evidence(&weakened)?;
    let weaken_invariant = weakened.statement.theorem_id == extra_evidence.statement.theorem_id
        && weakened.statement.conclusion == extra_evidence.statement.conclusion
        && weakened_check.statement_digest != check_evidence(&extra_evidence)?.statement_digest
        && weakened
            .lineage
            .iter()
            .any(|entry| entry.starts_with("weakened_from:"));
    let used_assumption_code = error_code(&weaken_assumptions(&extra_evidence, &[p.clone()]));
    let fv_extra = Evidence {
        statement: Statement::new(
            "algebra.fixture.weakening.fv",
            vec![q.clone(), p.clone()],
            p.clone(),
        )?,
        foundation: Foundation::FiniteValuation,
        proof: ProofPayload::FiniteValuation(generate_truth_table(&Statement::new(
            "algebra.fixture.weakening.fv",
            vec![q.clone(), p.clone()],
            p.clone(),
        )?)?),
        bindings: EvidenceBindings::default(),
        lineage: Vec::new(),
    };
    let counterexample_code = error_code(&weaken_assumptions(&fv_extra, &[p.clone()]));

    // Independent reconstruction.
    let reconstructed = independently_reconstruct(&ReconstructRequest {
        statement: composed.statement.clone(),
        expected_statement_digest: composed.statement.digest(),
        foundation: Foundation::NaturalDeduction,
        witness: Some(composed.proof.clone()),
    })?;
    let reconstruct_invariant = reconstructed.statement.digest() == composed.statement.digest()
        && check_evidence(&reconstructed).is_ok()
        && reconstructed.digest() != composed.digest();
    let mismatch_code = error_code(
        &independently_reconstruct(&ReconstructRequest {
            statement: composed.statement.clone(),
            expected_statement_digest: h("wrong-statement"),
            foundation: Foundation::NaturalDeduction,
            witness: Some(composed.proof.clone()),
        })
        .map(|_| composed.clone()),
    );
    let invalid_witness_code = error_code(&independently_reconstruct(&ReconstructRequest {
        statement: composed.statement.clone(),
        expected_statement_digest: composed.statement.digest(),
        foundation: Foundation::NaturalDeduction,
        witness: Some(ProofPayload::NaturalDeduction(vec![ProofStep::Assume(
            atom("r"),
        )])),
    }));

    // Invalid evidence promotion refusal across operations.
    let mut invalid_refusals = Vec::new();
    let mut invalid_refused_count = 0usize;
    for (name, invalid) in invalid_evidence_fixtures() {
        let mut refusals = Vec::new();
        if reuse(&invalid).is_err() {
            refusals.push("reuse");
        }
        if compress(&invalid).is_err() {
            refusals.push("compress");
        }
        if compose_mp(&invalid, &arg_evidence).is_err() {
            refusals.push("compose");
        }
        if applicability_after_change(
            &invalid,
            &DependencyChange {
                dependency_id: "dep".to_string(),
                kind: ChangeKind::Semantic,
                old_digest: h("a"),
                new_digest: h("b"),
            },
        )
        .is_err()
        {
            refusals.push("applicability_after_change");
        }
        if migrate(&invalid, Foundation::FiniteValuation, None).is_err() {
            refusals.push("migrate");
        }
        if weaken_assumptions(&invalid, &[atom("p")]).is_err() {
            refusals.push("weaken_assumptions");
        }
        if refusals.len() == 6 {
            invalid_refused_count += 1;
        }
        invalid_refusals.push(Json::object([
            ("name", jstr(name)),
            ("refused_operations", Json::UInt(refusals.len() as u64)),
            (
                "refused_by",
                Json::Arr(
                    refusals
                        .into_iter()
                        .map(|item| Json::Str(item.to_string()))
                        .collect(),
                ),
            ),
        ]));
    }

    // Exhaustive finite-model checks over the declared small formula universe.
    let universe = formula_universe();
    let rule_soundness = exhaustive_rule_soundness(&universe);
    let checker_agreement = exhaustive_checker_agreement(&universe);
    let truth_table_agreement = exhaustive_truth_table_agreement(&universe);

    let invariant_names = [
        ("reuse_preserves_all_digests", reuse_invariant),
        ("compose_preserves_parent_lineage", {
            composed.lineage.contains(&imp_evidence.digest())
                && composed.lineage.contains(&arg_evidence.digest())
        }),
        (
            "compression_roundtrip_preserves_digests",
            compression_invariant,
        ),
        (
            "applicability_preserves_evidence_and_never_upgrades",
            applicability_invariant,
        ),
        ("migration_preserves_statement_digest", migration_invariant),
        ("reverse_migration_with_translation", reverse_ok),
        ("recovery_restores_expected_digest", recovery_invariant),
        (
            "weakening_preserves_theorem_and_conclusion",
            weaken_invariant,
        ),
        (
            "reconstruction_preserves_statement_digest",
            reconstruct_invariant,
        ),
    ];
    let invariant_passed = invariant_names.iter().filter(|(_, ok)| *ok).count();
    let all_invariants = invariant_passed == invariant_names.len();

    let operations = vec![
        (
            "reuse",
            "identity on checked evidence",
            "all digests unchanged",
        ),
        (
            "compose",
            "modus-ponens composition of checked results",
            "parent evidence digests recorded; conflicting bindings refused",
        ),
        (
            "compress",
            "lossless LZSS compression of canonical evidence bytes",
            "statement/meaning, proof and evidence digests identical after roundtrip",
        ),
        (
            "applicability_after_change",
            "typed semantic/subject/attestation change evaluation",
            "evidence unchanged; mismatched edge is stale, never applicable",
        ),
        (
            "migrate",
            "replay under another foundation with declared translation",
            "theorem id and statement digest preserved; target replay required",
        ),
        (
            "recover_after_corruption",
            "replicated canonical-copy recovery with digest verification",
            "recovered bytes must match expected digest and re-check",
        ),
        (
            "weaken_assumptions",
            "remove unused/discharged assumptions only",
            "used assumption or semantic counterexample refused",
        ),
        (
            "independently_reconstruct",
            "rebuild evidence from statement and independent witness",
            "expected statement digest must match; proof replayed",
        ),
    ];
    let operations_json: Vec<Json> = operations
        .iter()
        .map(|(name, semantics, invariant)| {
            Json::object([
                ("name", jstr(*name)),
                ("semantics", jstr(*semantics)),
                ("invariant", jstr(*invariant)),
            ])
        })
        .collect();

    Ok(Json::object([
        ("schema", jstr(SCHEMA)),
        ("task", jstr(TASK)),
        (
            "authority",
            jstr(
                "native executable reference algebra and finite-model property checks for a declared propositional fragment; not a HOL Light kernel proof and not on the verdict path",
            ),
        ),
        ("operations", Json::Arr(operations_json)),
        (
            "formal_specification",
            Json::object([
                ("decision_record", jstr("research/decisions/0040-formal-algebra-of-mathematical-assurance.md")),
                ("fragment", jstr("propositional formulas over finitely many atoms with natural-deduction and finite-valuation checkers")),
                ("atomic_bound", Json::UInt(MAX_ATOMS as u64)),
                ("validity", jstr("computed by independent proof replay plus exhaustive finite-valuation entailment when atoms <= atomic_bound; never caller-supplied")),
                ("scope", jstr("executable checks and proof sketches over the declared fragment; not universal HOL/OCaml soundness and not mechanised)")),
            ]),
        ),
        (
            "fixtures",
            Json::object([
                ("implication_theorem_id", jstr(imp_evidence.statement.theorem_id.clone())),
                ("antecedent_theorem_id", jstr(arg_evidence.statement.theorem_id.clone())),
                ("implication_statement_digest", jstr(check_evidence(&imp_evidence)?.statement_digest)),
                ("antecedent_statement_digest", jstr(arg_check.statement_digest)),
                ("composed_theorem_id", jstr(composed.statement.theorem_id.clone())),
                ("composed_statement_digest", jstr(composed_check.statement_digest.clone())),
                ("composed_evidence_digest", jstr(composed_check.evidence_digest.clone())),
                ("composed_proof_steps", Json::UInt(composed_check.proof_steps as u64)),
                ("composed_used_assumptions", Json::UInt(composed_check.used_assumptions.len() as u64)),
                ("semantic_model_checked", Json::Bool(composed_check.semantic_model_checked)),
            ]),
        ),
        (
            "compression",
            Json::object([
                ("compression", jstr(compressed.compression.clone())),
                ("proof_steps", Json::UInt(compression_check.proof_steps as u64)),
                ("original_len", Json::UInt(compressed.original_len as u64)),
                ("compressed_len", Json::UInt(compressed.compressed_len as u64)),
                (
                    "reduction_ppm",
                    Json::UInt(if compressed.original_len == 0 {
                        0
                    } else {
                        ((compressed.original_len.saturating_sub(compressed.compressed_len) as u128)
                            * 1_000_000
                            / (compressed.original_len as u128)) as u64
                    }),
                ),
                ("compressed_digest", jstr(compressed.compressed_digest.clone())),
                ("roundtrip_identical", Json::Bool(compression_invariant)),
                ("corrupted_payload_refusal_code", jstr(corrupted_compression_code)),
            ]),
        ),
        (
            "applicability",
            Json::object([
                ("same_semantic_digest", outcome_json(&Ok(outcome_same))),
                ("semantic_changed", outcome_json(&Ok(outcome_semantic))),
                ("subject_changed", outcome_json(&Ok(outcome_subject))),
                ("attestation_changed", outcome_json(&Ok(outcome_attestation))),
                ("unrelated_dependency", outcome_json(&Ok(outcome_unrelated))),
                ("base_mismatch", outcome_json(&outcome_bad_base)),
            ]),
        ),
        (
            "migration",
            Json::object([
                ("source_foundation", jstr("natural_deduction")),
                ("target_foundation", jstr("finite_valuation")),
                ("statement_digest_preserved", Json::Bool(migration_invariant)),
                ("source_evidence_digest", jstr(composed_check.evidence_digest.clone())),
                ("migrated_evidence_digest", jstr(migrated_fv_check.evidence_digest)),
                ("migrated_proof_rows", Json::UInt(migrated_fv_check.valuation_rows as u64)),
                ("reverse_with_translation_ok", Json::Bool(reverse_ok)),
                ("missing_translation_refusal_code", jstr(missing_translation_code)),
                ("invalid_translation_refusal_code", jstr(bad_translation_code)),
            ]),
        ),
        (
            "recovery",
            Json::object([
                ("valid_copies", Json::UInt(recovered.valid_copies as u64)),
                ("corrupted_copies", Json::UInt(recovered.corrupted_copies as u64)),
                ("corruption_detected", Json::Bool(recovered.corruption_detected)),
                ("recovered_digest_matches", Json::Bool(recovery_invariant)),
                ("all_corrupt_refusal_code", jstr(all_corrupt_code)),
            ]),
        ),
        (
            "weakening",
            Json::object([
                ("removed_unused_assumption_ok", Json::Bool(weaken_invariant)),
                ("weakened_statement_digest", jstr(weakened_check.statement_digest)),
                ("used_assumption_refusal_code", jstr(used_assumption_code)),
                ("finite_valuation_counterexample_refusal_code", jstr(counterexample_code)),
            ]),
        ),
        (
            "reconstruction",
            Json::object([
                ("statement_digest_matches", Json::Bool(reconstruct_invariant)),
                ("reconstructed_evidence_digest", jstr(check_evidence(&reconstructed)?.evidence_digest)),
                ("digest_mismatch_refusal_code", jstr(mismatch_code)),
                ("invalid_witness_refusal_code", jstr(invalid_witness_code)),
            ]),
        ),
        (
            "invariant_checks",
            Json::object([
                (
                    "checks",
                    Json::Arr(
                        invariant_names
                            .iter()
                            .map(|(name, ok)| {
                                Json::object([
                                    ("name", jstr(*name)),
                                    ("passed", Json::Bool(*ok)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                ("passed", Json::UInt(invariant_passed as u64)),
                ("total", Json::UInt(invariant_names.len() as u64)),
                ("all_passed", Json::Bool(all_invariants)),
            ]),
        ),
        (
            "invalid_refusal",
            Json::object([
                ("cases", Json::Arr(invalid_refusals)),
                (
                    "cases_refused_by_all_operations",
                    Json::UInt(invalid_refused_count as u64),
                ),
                (
                    "invalid_promoted_to_valid",
                    Json::UInt((invalid_evidence_fixtures().len() - invalid_refused_count) as u64),
                ),
            ]),
        ),
        (
            "exhaustive_finite_model",
            Json::object([
                ("universe_formula_count", Json::UInt(universe.len() as u64)),
                ("atoms", Json::Arr(vec![jstr("p"), jstr("q")])),
                ("rule_soundness", rule_soundness),
                ("checker_agreement", checker_agreement),
                ("truth_table_agreement", truth_table_agreement),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                jstr("Executable finite-model checks and proof sketches over a declared propositional fragment; not a mechanised universal proof and not HOL Light/OCaml kernel verification."),
                jstr("The recovery operation uses replicated canonical copies with digest verification, not an erasure-coded or adversarial-storage scheme."),
                jstr("Bindings and lineage are content-addressed storage identities, not semantic equivalence proofs across arbitrary foundations."),
                jstr("No production proof search, no protected target access, no network and no new dependency is used."),
            ]),
        ),
    ]))
}
