//! Typed relational / constant-time proof-obligation layer (T11.108.6).
//!
//! The arithmetic-relation IR in [`super::relational_ir`] is **not** a
//! relational program logic and functional correctness alone does not imply a
//! two-run or constant-time property.  This module names the additional
//! obligations explicitly, requires them to be supplied by the caller, and
//! fails closed with typed refusals when an obligation is absent or a decoded
//! step violates the claimed relational/constant-time discipline.
//!
//! The layer contains:
//!
//! * [`RelationalStatePair`] — a symbolic pair of runs with a shared public
//!   input/length invariant, public state atoms, and an explicit relation on
//!   secret/private atoms;
//! * [`RelationalCtObligation`] — the explicit obligations (public-input
//!   agreement, secret relation, control-flow independence, address
//!   independence, memory-access independence, flag-path independence,
//!   instruction-schedule invariance, and fixed-latency instruction class);
//! * [`RelationalCtDischarge`] and [`RelationalCtCertificate`] — typed records
//!   of the obligations checked against decoded instruction steps;
//! * [`RelationalCtRefusal`] — typed refusals including missing relational
//!   semantics/classifications, missing explicit obligations, secret-dependent
//!   addresses, secret-dependent branches/flags, and variable-latency
//!   instructions.
//!
//! A certificate records obligations and explicit caller-supplied facts; it is
//! not itself a kernel proof.  The development-corpus instance checked by
//! `research/receipts/xcii697-relational-constant-time.md` lives in the
//! existing HOL Light prelude (`uarch_event`, `memaccess_inbounds`, `ensures`)
//! and is recorded there, not claimed from this IR alone.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::state_transition::StateAtom;
use crate::tools::derive::{instruction_effects, Step, UnsupportedSemantics};

/// Whether an atom or value is public (equal across the two runs and allowed to
/// affect control flow/addresses) or secret (may differ between runs and must
/// not affect control flow/addresses).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DataClass {
    Public,
    Secret,
}

impl DataClass {
    pub fn token(self) -> &'static str {
        match self {
            DataClass::Public => "public",
            DataClass::Secret => "secret",
        }
    }
}

/// A named public input/length/pointer/code fact shared by both runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PublicInput {
    pub name: String,
    pub kind: PublicInputKind,
    pub bound: Option<String>,
}

/// The role of a public input in the shared invariant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PublicInputKind {
    Pointer,
    Length,
    Immediate,
    Code,
}

impl PublicInputKind {
    pub fn token(self) -> &'static str {
        match self {
            PublicInputKind::Pointer => "pointer",
            PublicInputKind::Length => "length",
            PublicInputKind::Immediate => "immediate",
            PublicInputKind::Code => "code",
        }
    }
}

impl PublicInput {
    pub fn new(
        name: impl Into<String>,
        kind: PublicInputKind,
        bound: Option<String>,
    ) -> Result<PublicInput, RelationalCtRefusal> {
        let input = PublicInput {
            name: name.into(),
            kind,
            bound,
        };
        input.validate()?;
        Ok(input)
    }

    pub fn validate(&self) -> Result<(), RelationalCtRefusal> {
        require_nonempty("public_input", "name", &self.name)?;
        if let Some(bound) = &self.bound {
            require_nonempty("public_input", "bound", bound)?;
        }
        Ok(())
    }

    pub fn render(&self) -> String {
        match &self.bound {
            Some(bound) => format!("{}:{}({})", self.name, self.kind.token(), bound),
            None => format!("{}:{}", self.name, self.kind.token()),
        }
    }
}

/// An explicit relation on secret/private atoms across the two runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretRelation {
    /// The secret atoms may take unrelated/independent values in the two runs.
    Independent { atoms: Vec<StateAtom> },
    /// The secret atoms have equal values in the two runs.
    Equal { atoms: Vec<StateAtom> },
    /// The secret atoms are related by a named relation.
    Related {
        atoms: Vec<StateAtom>,
        relation: String,
    },
}

impl SecretRelation {
    pub fn kind(&self) -> &'static str {
        match self {
            SecretRelation::Independent { .. } => "independent",
            SecretRelation::Equal { .. } => "equal",
            SecretRelation::Related { .. } => "related",
        }
    }

    pub fn atoms(&self) -> &[StateAtom] {
        match self {
            SecretRelation::Independent { atoms }
            | SecretRelation::Equal { atoms }
            | SecretRelation::Related { atoms, .. } => atoms,
        }
    }

    pub fn validate(&self) -> Result<(), RelationalCtRefusal> {
        if self.atoms().is_empty() {
            return Err(RelationalCtRefusal::EmptyField {
                field: "secret_relation.atoms".to_string(),
            });
        }
        validate_atoms(self.atoms())?;
        match self {
            SecretRelation::Related { relation, .. } => {
                require_nonempty("secret_relation", "relation", relation)
            }
            _ => Ok(()),
        }
    }

    pub fn render(&self) -> String {
        let atoms = self
            .atoms()
            .iter()
            .map(StateAtom::render)
            .collect::<Vec<_>>()
            .join(", ");
        match self {
            SecretRelation::Independent { .. } => format!("secret(independent)[{atoms}]"),
            SecretRelation::Equal { .. } => format!("secret(equal)[{atoms}]"),
            SecretRelation::Related { relation, .. } => {
                format!("secret(related:{relation})[{atoms}]")
            }
        }
    }
}

/// A symbolic pair of runs sharing a public input/length invariant and an
/// explicit relation on secret/private atoms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationalStatePair {
    pub left_run: String,
    pub right_run: String,
    pub public_inputs: Vec<PublicInput>,
    pub public_atoms: Vec<StateAtom>,
    pub secret_relation: SecretRelation,
}

impl RelationalStatePair {
    pub fn new(
        left_run: impl Into<String>,
        right_run: impl Into<String>,
        public_inputs: Vec<PublicInput>,
        public_atoms: Vec<StateAtom>,
        secret_relation: SecretRelation,
    ) -> Result<RelationalStatePair, RelationalCtRefusal> {
        let state = RelationalStatePair {
            left_run: left_run.into(),
            right_run: right_run.into(),
            public_inputs,
            public_atoms,
            secret_relation,
        };
        state.validate()?;
        Ok(state)
    }

    pub fn validate(&self) -> Result<(), RelationalCtRefusal> {
        require_nonempty("relational_state", "left_run", &self.left_run)?;
        require_nonempty("relational_state", "right_run", &self.right_run)?;
        if self.public_inputs.is_empty() {
            return Err(RelationalCtRefusal::EmptyField {
                field: "public_inputs".to_string(),
            });
        }
        for input in &self.public_inputs {
            input.validate()?;
        }
        if self.public_atoms.is_empty() {
            return Err(RelationalCtRefusal::EmptyField {
                field: "public_atoms".to_string(),
            });
        }
        validate_atoms(&self.public_atoms)?;
        self.secret_relation.validate()?;
        for public in &self.public_atoms {
            if self.secret_relation.atoms().contains(public) {
                return Err(RelationalCtRefusal::ConflictingClassification {
                    atom: public.render(),
                });
            }
        }
        Ok(())
    }

    pub fn render(&self) -> String {
        format!(
            "runs({},{}) public-inputs[{}] public-atoms[{}] {}",
            self.left_run,
            self.right_run,
            self.public_inputs
                .iter()
                .map(PublicInput::render)
                .collect::<Vec<_>>()
                .join(", "),
            self.public_atoms
                .iter()
                .map(StateAtom::render)
                .collect::<Vec<_>>()
                .join(", "),
            self.secret_relation.render()
        )
    }
}

/// An explicit public/secret classification of one state atom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtomClassification {
    pub atom: StateAtom,
    pub class: DataClass,
}

impl AtomClassification {
    pub fn new(atom: StateAtom, class: DataClass) -> Result<Self, RelationalCtRefusal> {
        let classification = AtomClassification { atom, class };
        classification.validate()?;
        Ok(classification)
    }

    pub fn validate(&self) -> Result<(), RelationalCtRefusal> {
        validate_atoms(std::slice::from_ref(&self.atom))
    }

    pub fn render(&self) -> String {
        format!("{}={}", self.atom.render(), self.class.token())
    }
}

/// The explicit latency classification of one mnemonic under a named model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyClass {
    Fixed,
    Variable,
}

/// A named caller-supplied microarchitectural assumption (defeater) for the
/// latency of one mnemonic or instruction class.
///
/// This is a model assumption, **not** a proved hardware fact: it records that
/// the caller asserts fixed latency for the named instruction class on the
/// target microarchitecture (for example `mul`/`umulh` under an explicit
/// data-independent-timing policy).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LatencyAssumption {
    pub mnemonic: String,
    pub assumption: String,
}

impl LatencyAssumption {
    pub fn new(
        mnemonic: impl Into<String>,
        assumption: impl Into<String>,
    ) -> Result<LatencyAssumption, RelationalCtRefusal> {
        let mnemonic = normalise_mnemonic(&mnemonic.into());
        let assumption = assumption.into();
        let item = LatencyAssumption {
            mnemonic,
            assumption,
        };
        item.validate()?;
        Ok(item)
    }

    pub fn validate(&self) -> Result<(), RelationalCtRefusal> {
        require_nonempty("latency_assumption", "mnemonic", &self.mnemonic)?;
        require_nonempty("latency_assumption", "assumption", &self.assumption)
    }

    pub fn render(&self) -> String {
        format!(
            "latency-assumption({}): {} (caller-supplied model assumption, not proved from hardware)",
            self.mnemonic, self.assumption
        )
    }
}

/// An explicit instruction-latency policy: a mnemonic is either named fixed,
/// named variable, or missing (which is refused rather than inferred).
///
/// `assumptions` names caller-supplied microarchitectural assumptions
/// (defeaters) for instruction classes whose fixed latency is asserted rather
/// than proved.  `required_assumptions` names mnemonics that must carry an
/// explicit assumption entry whenever they are decoded; a missing assumption is
/// refused rather than inferred.  Both default empty so existing callers keep
/// their exact behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyPolicy {
    pub policy: String,
    pub fixed: BTreeSet<String>,
    pub variable: BTreeSet<String>,
    pub assumptions: BTreeMap<String, String>,
    pub required_assumptions: BTreeSet<String>,
}

impl LatencyPolicy {
    pub fn new<I, J, S, T>(
        policy: impl Into<String>,
        fixed: I,
        variable: J,
    ) -> Result<LatencyPolicy, RelationalCtRefusal>
    where
        I: IntoIterator<Item = S>,
        J: IntoIterator<Item = T>,
        S: Into<String>,
        T: Into<String>,
    {
        let mut fixed_set = BTreeSet::new();
        for mnemonic in fixed {
            let mnemonic = normalise_mnemonic(&mnemonic.into());
            require_nonempty("latency_policy", "fixed", &mnemonic)?;
            fixed_set.insert(mnemonic);
        }
        let mut variable_set = BTreeSet::new();
        for mnemonic in variable {
            let mnemonic = normalise_mnemonic(&mnemonic.into());
            require_nonempty("latency_policy", "variable", &mnemonic)?;
            variable_set.insert(mnemonic);
        }
        if let Some(mnemonic) = fixed_set.intersection(&variable_set).next() {
            return Err(RelationalCtRefusal::ConflictingLatencyClassification {
                mnemonic: mnemonic.clone(),
            });
        }
        let policy = LatencyPolicy {
            policy: policy.into(),
            fixed: fixed_set,
            variable: variable_set,
            assumptions: BTreeMap::new(),
            required_assumptions: BTreeSet::new(),
        };
        policy.validate()?;
        Ok(policy)
    }

    /// Attach a named caller-supplied latency/hardware assumption (defeater)
    /// for one mnemonic.  This does not prove the assumption.
    pub fn with_assumption(
        mut self,
        mnemonic: impl Into<String>,
        assumption: impl Into<String>,
    ) -> Result<LatencyPolicy, RelationalCtRefusal> {
        let item = LatencyAssumption::new(mnemonic, assumption)?;
        if let Some(previous) = self.assumptions.get(&item.mnemonic) {
            if previous != &item.assumption {
                return Err(RelationalCtRefusal::ConflictingLatencyAssumption {
                    mnemonic: item.mnemonic,
                });
            }
        }
        self.assumptions.insert(item.mnemonic, item.assumption);
        self.validate()?;
        Ok(self)
    }

    /// Require an explicit named assumption for `mnemonic` whenever it is
    /// decoded; certification refuses when it is absent.
    pub fn require_assumption(
        mut self,
        mnemonic: impl Into<String>,
    ) -> Result<LatencyPolicy, RelationalCtRefusal> {
        let mnemonic = normalise_mnemonic(&mnemonic.into());
        require_nonempty("latency_policy", "required_assumption", &mnemonic)?;
        self.required_assumptions.insert(mnemonic);
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), RelationalCtRefusal> {
        require_nonempty("latency_policy", "policy", &self.policy)?;
        if self.fixed.is_empty() && self.variable.is_empty() {
            return Err(RelationalCtRefusal::EmptyField {
                field: "latency_policy.classification".to_string(),
            });
        }
        for mnemonic in self.fixed.iter().chain(self.variable.iter()) {
            require_nonempty("latency_policy", "mnemonic", mnemonic)?;
        }
        if let Some(mnemonic) = self.fixed.intersection(&self.variable).next() {
            return Err(RelationalCtRefusal::ConflictingLatencyClassification {
                mnemonic: mnemonic.clone(),
            });
        }
        for (mnemonic, assumption) in &self.assumptions {
            require_nonempty("latency_policy", "assumption.mnemonic", mnemonic)?;
            require_nonempty("latency_policy", "assumption.text", assumption)?;
        }
        for mnemonic in &self.required_assumptions {
            require_nonempty("latency_policy", "required_assumption", mnemonic)?;
        }
        Ok(())
    }

    pub fn explicit_class(&self, mnemonic: &str) -> Option<LatencyClass> {
        let mnemonic = normalise_mnemonic(mnemonic);
        if self.variable.contains(&mnemonic) {
            Some(LatencyClass::Variable)
        } else if self.fixed.contains(&mnemonic) {
            Some(LatencyClass::Fixed)
        } else {
            None
        }
    }

    pub fn assumption_for(&self, mnemonic: &str) -> Option<&str> {
        let mnemonic = normalise_mnemonic(mnemonic);
        self.assumptions.get(&mnemonic).map(String::as_str)
    }

    pub fn assumption_records(&self) -> Vec<LatencyAssumption> {
        self.assumptions
            .iter()
            .map(|(mnemonic, assumption)| LatencyAssumption {
                mnemonic: mnemonic.clone(),
                assumption: assumption.clone(),
            })
            .collect()
    }

    pub fn render(&self) -> String {
        let assumptions = self
            .assumptions
            .iter()
            .map(|(mnemonic, assumption)| format!("{mnemonic}: {assumption}"))
            .collect::<Vec<_>>()
            .join("; ");
        let required = self
            .required_assumptions
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "policy `{}` fixed=[{}] variable=[{}] defeaters=[{}] required-defeaters=[{}]",
            self.policy,
            self.fixed.iter().cloned().collect::<Vec<_>>().join(", "),
            self.variable.iter().cloned().collect::<Vec<_>>().join(", "),
            assumptions,
            required
        )
    }
}

/// The classes of explicit relational/constant-time proof obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelationalCtObligationClass {
    PublicInputInvariant,
    SecretDataRelation,
    ControlFlowIndependence,
    AddressIndependence,
    MemoryAccessIndependence,
    FlagPathIndependence,
    InstructionScheduleInvariance,
    FixedLatencyClass,
    ConditionalSelectionIndependence,
    LoopControlIndependence,
}

impl RelationalCtObligationClass {
    pub fn token(self) -> &'static str {
        match self {
            RelationalCtObligationClass::PublicInputInvariant => "public-input-invariant",
            RelationalCtObligationClass::SecretDataRelation => "secret-data-relation",
            RelationalCtObligationClass::ControlFlowIndependence => "control-flow-independence",
            RelationalCtObligationClass::AddressIndependence => "address-independence",
            RelationalCtObligationClass::MemoryAccessIndependence => "memory-access-independence",
            RelationalCtObligationClass::FlagPathIndependence => "flag-path-independence",
            RelationalCtObligationClass::InstructionScheduleInvariance => {
                "instruction-schedule-invariance"
            }
            RelationalCtObligationClass::FixedLatencyClass => "fixed-latency-class",
            RelationalCtObligationClass::ConditionalSelectionIndependence => {
                "conditional-selection-independence"
            }
            RelationalCtObligationClass::LoopControlIndependence => "loop-control-independence",
        }
    }

    pub fn all() -> Vec<RelationalCtObligationClass> {
        vec![
            RelationalCtObligationClass::PublicInputInvariant,
            RelationalCtObligationClass::SecretDataRelation,
            RelationalCtObligationClass::ControlFlowIndependence,
            RelationalCtObligationClass::AddressIndependence,
            RelationalCtObligationClass::MemoryAccessIndependence,
            RelationalCtObligationClass::FlagPathIndependence,
            RelationalCtObligationClass::InstructionScheduleInvariance,
            RelationalCtObligationClass::FixedLatencyClass,
            RelationalCtObligationClass::ConditionalSelectionIndependence,
            RelationalCtObligationClass::LoopControlIndependence,
        ]
    }
}

impl fmt::Display for RelationalCtObligationClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.token())
    }
}

/// An explicit relational/constant-time obligation.  Every obligation names its
/// component subject and the statement the caller/development must discharge;
/// none is inferred from functional correctness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationalCtObligation {
    PublicInputInvariant { subject: String, statement: String },
    SecretDataRelation { subject: String, statement: String },
    ControlFlowIndependence { subject: String, statement: String },
    AddressIndependence { subject: String, statement: String },
    MemoryAccessIndependence { subject: String, statement: String },
    FlagPathIndependence { subject: String, statement: String },
    InstructionScheduleInvariance { subject: String, statement: String },
    FixedLatencyClass { subject: String, statement: String },
    ConditionalSelectionIndependence { subject: String, statement: String },
    LoopControlIndependence { subject: String, statement: String },
}

impl RelationalCtObligation {
    pub fn new(
        class: RelationalCtObligationClass,
        subject: impl Into<String>,
        statement: impl Into<String>,
    ) -> Result<RelationalCtObligation, RelationalCtRefusal> {
        let subject = subject.into();
        let statement = statement.into();
        require_nonempty("obligation", "subject", &subject)?;
        require_nonempty("obligation", "statement", &statement)?;
        Ok(match class {
            RelationalCtObligationClass::PublicInputInvariant => {
                RelationalCtObligation::PublicInputInvariant { subject, statement }
            }
            RelationalCtObligationClass::SecretDataRelation => {
                RelationalCtObligation::SecretDataRelation { subject, statement }
            }
            RelationalCtObligationClass::ControlFlowIndependence => {
                RelationalCtObligation::ControlFlowIndependence { subject, statement }
            }
            RelationalCtObligationClass::AddressIndependence => {
                RelationalCtObligation::AddressIndependence { subject, statement }
            }
            RelationalCtObligationClass::MemoryAccessIndependence => {
                RelationalCtObligation::MemoryAccessIndependence { subject, statement }
            }
            RelationalCtObligationClass::FlagPathIndependence => {
                RelationalCtObligation::FlagPathIndependence { subject, statement }
            }
            RelationalCtObligationClass::InstructionScheduleInvariance => {
                RelationalCtObligation::InstructionScheduleInvariance { subject, statement }
            }
            RelationalCtObligationClass::FixedLatencyClass => {
                RelationalCtObligation::FixedLatencyClass { subject, statement }
            }
            RelationalCtObligationClass::ConditionalSelectionIndependence => {
                RelationalCtObligation::ConditionalSelectionIndependence { subject, statement }
            }
            RelationalCtObligationClass::LoopControlIndependence => {
                RelationalCtObligation::LoopControlIndependence { subject, statement }
            }
        })
    }

    pub fn class(&self) -> RelationalCtObligationClass {
        match self {
            RelationalCtObligation::PublicInputInvariant { .. } => {
                RelationalCtObligationClass::PublicInputInvariant
            }
            RelationalCtObligation::SecretDataRelation { .. } => {
                RelationalCtObligationClass::SecretDataRelation
            }
            RelationalCtObligation::ControlFlowIndependence { .. } => {
                RelationalCtObligationClass::ControlFlowIndependence
            }
            RelationalCtObligation::AddressIndependence { .. } => {
                RelationalCtObligationClass::AddressIndependence
            }
            RelationalCtObligation::MemoryAccessIndependence { .. } => {
                RelationalCtObligationClass::MemoryAccessIndependence
            }
            RelationalCtObligation::FlagPathIndependence { .. } => {
                RelationalCtObligationClass::FlagPathIndependence
            }
            RelationalCtObligation::InstructionScheduleInvariance { .. } => {
                RelationalCtObligationClass::InstructionScheduleInvariance
            }
            RelationalCtObligation::FixedLatencyClass { .. } => {
                RelationalCtObligationClass::FixedLatencyClass
            }
            RelationalCtObligation::ConditionalSelectionIndependence { .. } => {
                RelationalCtObligationClass::ConditionalSelectionIndependence
            }
            RelationalCtObligation::LoopControlIndependence { .. } => {
                RelationalCtObligationClass::LoopControlIndependence
            }
        }
    }

    pub fn subject(&self) -> &str {
        match self {
            RelationalCtObligation::PublicInputInvariant { subject, .. }
            | RelationalCtObligation::SecretDataRelation { subject, .. }
            | RelationalCtObligation::ControlFlowIndependence { subject, .. }
            | RelationalCtObligation::AddressIndependence { subject, .. }
            | RelationalCtObligation::MemoryAccessIndependence { subject, .. }
            | RelationalCtObligation::FlagPathIndependence { subject, .. }
            | RelationalCtObligation::InstructionScheduleInvariance { subject, .. }
            | RelationalCtObligation::FixedLatencyClass { subject, .. }
            | RelationalCtObligation::ConditionalSelectionIndependence { subject, .. }
            | RelationalCtObligation::LoopControlIndependence { subject, .. } => subject,
        }
    }

    pub fn statement(&self) -> &str {
        match self {
            RelationalCtObligation::PublicInputInvariant { statement, .. }
            | RelationalCtObligation::SecretDataRelation { statement, .. }
            | RelationalCtObligation::ControlFlowIndependence { statement, .. }
            | RelationalCtObligation::AddressIndependence { statement, .. }
            | RelationalCtObligation::MemoryAccessIndependence { statement, .. }
            | RelationalCtObligation::FlagPathIndependence { statement, .. }
            | RelationalCtObligation::InstructionScheduleInvariance { statement, .. }
            | RelationalCtObligation::FixedLatencyClass { statement, .. }
            | RelationalCtObligation::ConditionalSelectionIndependence { statement, .. }
            | RelationalCtObligation::LoopControlIndependence { statement, .. } => statement,
        }
    }

    pub fn validate(&self) -> Result<(), RelationalCtRefusal> {
        require_nonempty("obligation", "subject", self.subject())?;
        require_nonempty("obligation", "statement", self.statement())
    }

    pub fn render(&self) -> String {
        format!(
            "obligation {} subject={} : {}",
            self.class().token(),
            self.subject(),
            self.statement()
        )
    }
}

/// How a discharge record was justified.  These bases are explicit caller/model
/// facts; none is a kernel proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DischargeBasis {
    ExplicitStateInvariant {
        detail: String,
    },
    ExplicitLatencyPolicy {
        policy: String,
    },
    OperandClassification {
        operand: String,
        class: DataClass,
    },
    DecodedStep {
        step_index: usize,
        mnemonic: String,
    },
    ScheduleInvariance {
        step_count: usize,
    },
    ExplicitConditionalSelection {
        obligation: String,
    },
    ExplicitLoopControl {
        condition: String,
    },
    LatencyAssumption {
        mnemonic: String,
        assumption: String,
    },
}

impl DischargeBasis {
    pub fn render(&self) -> String {
        match self {
            DischargeBasis::ExplicitStateInvariant { detail } => {
                format!("explicit-state-invariant({detail})")
            }
            DischargeBasis::ExplicitLatencyPolicy { policy } => {
                format!("explicit-latency-policy({policy})")
            }
            DischargeBasis::OperandClassification { operand, class } => {
                format!("operand-classification({operand}={})", class.token())
            }
            DischargeBasis::DecodedStep {
                step_index,
                mnemonic,
            } => format!("decoded-step(t{step_index}:{mnemonic})"),
            DischargeBasis::ScheduleInvariance { step_count } => {
                format!("schedule-invariance(steps={step_count})")
            }
            DischargeBasis::ExplicitConditionalSelection { obligation } => {
                format!("conditional-selection-obligation({obligation})")
            }
            DischargeBasis::ExplicitLoopControl { condition } => {
                format!("loop-control-obligation({condition})")
            }
            DischargeBasis::LatencyAssumption {
                mnemonic,
                assumption,
            } => format!("latency-assumption({mnemonic}: {assumption})"),
        }
    }
}

/// One discharged obligation in a [`RelationalCtCertificate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationalCtDischarge {
    pub class: RelationalCtObligationClass,
    pub subject: String,
    pub basis: DischargeBasis,
    pub statement: String,
}

impl RelationalCtDischarge {
    pub fn render(&self) -> String {
        format!(
            "discharge {} subject={} basis={} : {}",
            self.class.token(),
            self.subject,
            self.basis.render(),
            self.statement
        )
    }
}

/// Why a relational/constant-time certification was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationalCtRefusal {
    EmptyField {
        field: String,
    },
    UnsupportedArchitecture {
        arch: String,
    },
    EmptySteps,
    EmptyObligations,
    MissingExplicitObligation {
        class: RelationalCtObligationClass,
        detail: String,
    },
    MissingRelationalSemantics {
        detail: String,
    },
    UnsupportedSemantics {
        mnemonic: String,
    },
    ConflictingClassification {
        atom: String,
    },
    ConflictingLatencyClassification {
        mnemonic: String,
    },
    ConflictingLatencyAssumption {
        mnemonic: String,
    },
    MissingLatencyAssumption {
        step_index: usize,
        mnemonic: String,
        detail: String,
    },
    SecretDependentLoopBound {
        step_index: usize,
        mnemonic: String,
        detail: String,
    },
    SecretDependentAddress {
        step_index: usize,
        mnemonic: String,
        operand: String,
        register: String,
    },
    SecretDependentBranch {
        step_index: usize,
        mnemonic: String,
        detail: String,
    },
    BranchOnSecretFlag {
        step_index: usize,
        mnemonic: String,
    },
    SecretDependentFlagPath {
        step_index: usize,
        mnemonic: String,
    },
    SecretDependentControlFlow {
        step_index: usize,
        mnemonic: String,
        detail: String,
    },
    VariableLatencyInstruction {
        step_index: usize,
        mnemonic: String,
    },
}

impl fmt::Display for RelationalCtRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelationalCtRefusal::EmptyField { field } => {
                write!(f, "relational-ct: the `{field}` field is empty")
            }
            RelationalCtRefusal::UnsupportedArchitecture { arch } => {
                write!(f, "relational-ct: unsupported architecture `{arch}`")
            }
            RelationalCtRefusal::EmptySteps => {
                write!(f, "relational-ct: there is no decoded step to certify")
            }
            RelationalCtRefusal::EmptyObligations => write!(
                f,
                "relational-ct: no explicit relational/constant-time obligations were supplied; functional correctness alone does not imply a relational or constant-time property"
            ),
            RelationalCtRefusal::MissingExplicitObligation { class, detail } => write!(
                f,
                "relational-ct: missing explicit `{}` obligation: {detail}",
                class.token()
            ),
            RelationalCtRefusal::MissingRelationalSemantics { detail } => {
                write!(f, "relational-ct: missing relational semantics: {detail}")
            }
            RelationalCtRefusal::UnsupportedSemantics { mnemonic } => write!(
                f,
                "relational-ct: unmodelled mnemonic `{mnemonic}` has no decoded semantics"
            ),
            RelationalCtRefusal::ConflictingClassification { atom } => {
                write!(f, "relational-ct: conflicting classification for `{atom}`")
            }
            RelationalCtRefusal::ConflictingLatencyClassification { mnemonic } => write!(
                f,
                "relational-ct: mnemonic `{mnemonic}` is classified both fixed and variable latency"
            ),
            RelationalCtRefusal::ConflictingLatencyAssumption { mnemonic } => write!(
                f,
                "relational-ct: mnemonic `{mnemonic}` has conflicting named latency assumptions"
            ),
            RelationalCtRefusal::MissingLatencyAssumption {
                step_index,
                mnemonic,
                detail,
            } => write!(
                f,
                "relational-ct: step {step_index} `{mnemonic}` is missing a named latency/hardware assumption: {detail}"
            ),
            RelationalCtRefusal::SecretDependentLoopBound {
                step_index,
                mnemonic,
                detail,
            } => write!(
                f,
                "relational-ct: step {step_index} `{mnemonic}` has a secret-dependent loop bound: {detail}"
            ),
            RelationalCtRefusal::SecretDependentAddress {
                step_index,
                mnemonic,
                operand,
                register,
            } => write!(
                f,
                "relational-ct: step {step_index} `{mnemonic}` has a secret-dependent memory address: operand `{operand}` uses secret register `{register}`"
            ),
            RelationalCtRefusal::SecretDependentBranch {
                step_index,
                mnemonic,
                detail,
            } => write!(
                f,
                "relational-ct: step {step_index} `{mnemonic}` branches on secret data: {detail}"
            ),
            RelationalCtRefusal::BranchOnSecretFlag { step_index, mnemonic } => write!(
                f,
                "relational-ct: step {step_index} `{mnemonic}` branches on secret flags"
            ),
            RelationalCtRefusal::SecretDependentFlagPath { step_index, mnemonic } => write!(
                f,
                "relational-ct: step {step_index} `{mnemonic}` has a flag-dependent conditional path on secret flags"
            ),
            RelationalCtRefusal::SecretDependentControlFlow {
                step_index,
                mnemonic,
                detail,
            } => write!(
                f,
                "relational-ct: step {step_index} `{mnemonic}` has secret-dependent control flow: {detail}"
            ),
            RelationalCtRefusal::VariableLatencyInstruction {
                step_index,
                mnemonic,
            } => write!(
                f,
                "relational-ct: step {step_index} `{mnemonic}` is a variable-latency instruction under the explicit latency policy"
            ),
        }
    }
}

impl std::error::Error for RelationalCtRefusal {}

/// The typed input to [`certify_relational_ct`]: a component, an explicit
/// two-run state invariant, explicit atom classifications, explicit
/// obligations, and an explicit instruction-latency policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationalCtSpec {
    pub component: String,
    pub state: RelationalStatePair,
    pub classifications: Vec<AtomClassification>,
    pub obligations: Vec<RelationalCtObligation>,
    pub latency: LatencyPolicy,
}

impl RelationalCtSpec {
    pub fn new(
        component: impl Into<String>,
        state: RelationalStatePair,
        classifications: Vec<AtomClassification>,
        obligations: Vec<RelationalCtObligation>,
        latency: LatencyPolicy,
    ) -> Result<RelationalCtSpec, RelationalCtRefusal> {
        let spec = RelationalCtSpec {
            component: component.into(),
            state,
            classifications,
            obligations,
            latency,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), RelationalCtRefusal> {
        require_nonempty("relational_ct", "component", &self.component)?;
        self.state.validate()?;
        if self.classifications.is_empty() {
            return Err(RelationalCtRefusal::EmptyField {
                field: "classifications".to_string(),
            });
        }
        for classification in &self.classifications {
            classification.validate()?;
        }
        if self.obligations.is_empty() {
            return Err(RelationalCtRefusal::EmptyObligations);
        }
        for obligation in &self.obligations {
            obligation.validate()?;
        }
        self.latency.validate()?;
        Ok(())
    }

    pub fn render(&self) -> String {
        format!(
            "component={} state=[{}] classifications=[{}] obligations=[{}] latency=[{}]",
            self.component,
            self.state.render(),
            self.classifications
                .iter()
                .map(AtomClassification::render)
                .collect::<Vec<_>>()
                .join(", "),
            self.obligations
                .iter()
                .map(RelationalCtObligation::render)
                .collect::<Vec<_>>()
                .join("; "),
            self.latency.render()
        )
    }
}

/// A typed certificate of the obligations checked against a decoded step
/// sequence.  It records what was checked and how; it is not a kernel proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationalCtCertificate {
    pub arch: String,
    pub component: String,
    pub state: RelationalStatePair,
    pub steps_checked: usize,
    pub required: Vec<RelationalCtObligationClass>,
    pub obligations: Vec<RelationalCtObligation>,
    pub discharged: Vec<RelationalCtDischarge>,
    pub latency_policy: String,
    pub latency_assumptions: Vec<LatencyAssumption>,
    pub latency_required_assumptions: Vec<String>,
}

impl RelationalCtCertificate {
    pub fn render(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "arch={} component={} steps={}",
            self.arch, self.component, self.steps_checked
        ));
        lines.push(format!("state {}", self.state.render()));
        lines.push(format!(
            "required=[{}]",
            self.required
                .iter()
                .map(|class| class.token())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        lines.push(format!("latency-policy={}", self.latency_policy));
        for assumption in &self.latency_assumptions {
            lines.push(assumption.render());
        }
        if !self.latency_required_assumptions.is_empty() {
            lines.push(format!(
                "required-latency-assumptions=[{}]",
                self.latency_required_assumptions.join(", ")
            ));
        }
        for obligation in &self.obligations {
            lines.push(obligation.render());
        }
        for discharge in &self.discharged {
            lines.push(discharge.render());
        }
        lines.join("\n")
    }

    /// A deterministic 64-bit FNV-1a fingerprint of [`Self::render`].
    pub fn fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in self.render().bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{hash:016x}")
    }
}

/// Certify explicit relational/constant-time obligations for a decoded step
/// sequence.  The function fails closed: it refuses when an obligation is
/// absent, an atom/flag/latency class is unclassified, or a decoded step has a
/// secret-dependent address, branch, or variable-latency instruction.
///
/// It never accepts a functional-correctness certificate by itself; the caller
/// must supply [`RelationalCtSpec`] with explicit obligations and
/// classifications.
pub fn certify_relational_ct(
    arch: &str,
    steps: &[Step],
    spec: &RelationalCtSpec,
) -> Result<RelationalCtCertificate, RelationalCtRefusal> {
    let arch = normalise_arch(arch)?;
    spec.validate()?;
    if steps.is_empty() {
        return Err(RelationalCtRefusal::EmptySteps);
    }

    let mut classes = BTreeMap::new();
    for classification in &spec.classifications {
        classification.validate()?;
        if let Some(previous) = classes.insert(classification.atom.clone(), classification.class) {
            if previous != classification.class {
                return Err(RelationalCtRefusal::ConflictingClassification {
                    atom: classification.atom.render(),
                });
            }
        }
    }
    check_state_classifications(spec, &classes)?;

    let supplied: BTreeSet<RelationalCtObligationClass> = spec
        .obligations
        .iter()
        .map(RelationalCtObligation::class)
        .collect();

    struct StepAnalysis<'a> {
        index: usize,
        step: &'a Step,
        mnemonic: String,
        memory_operands: Vec<String>,
        address_use: bool,
        memory_access: bool,
        control_flow: bool,
        conditional: bool,
        selection: bool,
        loop_branch: bool,
        flag_reading: bool,
        condition_register: Option<String>,
        implicit_control_registers: Vec<String>,
    }

    let mut required = BTreeSet::new();
    required.insert(RelationalCtObligationClass::PublicInputInvariant);
    required.insert(RelationalCtObligationClass::SecretDataRelation);
    required.insert(RelationalCtObligationClass::InstructionScheduleInvariance);
    required.insert(RelationalCtObligationClass::FixedLatencyClass);

    let mut analyses = Vec::new();
    for (position, step) in steps.iter().enumerate() {
        let index = position + 1;
        let mnemonic = normalise_mnemonic(&step.mnemonic);
        if mnemonic.is_empty() {
            return Err(RelationalCtRefusal::EmptyField {
                field: format!("step {index} mnemonic"),
            });
        }
        let effects = instruction_effects(step, arch).map_err(|error| match error {
            UnsupportedSemantics::Mnemonic(mnemonic) => {
                RelationalCtRefusal::UnsupportedSemantics { mnemonic }
            }
        })?;
        match spec.latency.explicit_class(&mnemonic) {
            Some(LatencyClass::Fixed) => {}
            Some(LatencyClass::Variable) => {
                return Err(RelationalCtRefusal::VariableLatencyInstruction {
                    step_index: index,
                    mnemonic,
                })
            }
            None => {
                return Err(RelationalCtRefusal::MissingRelationalSemantics {
                    detail: format!(
                        "step {index} `{mnemonic}` has no explicit latency class under policy `{}`",
                        spec.latency.policy
                    ),
                })
            }
        }
        if spec.latency.required_assumptions.contains(&mnemonic)
            && spec.latency.assumption_for(&mnemonic).is_none()
        {
            return Err(RelationalCtRefusal::MissingLatencyAssumption {
                step_index: index,
                detail: format!(
                    "policy `{}` requires a named caller-supplied latency/hardware assumption (defeater) for `{mnemonic}`; none was supplied",
                    spec.latency.policy
                ),
                mnemonic,
            });
        }

        let memory_operands: Vec<String> = step
            .operands
            .iter()
            .filter(|operand| operand_is_memory(operand, arch))
            .cloned()
            .collect();
        let is_lea = mnemonic == "lea";
        let address_use = effects.writes_memory || !memory_operands.is_empty() || is_lea;
        let memory_access = effects.writes_memory || (!is_lea && !memory_operands.is_empty());
        if address_use {
            required.insert(RelationalCtObligationClass::AddressIndependence);
        }
        if memory_access {
            required.insert(RelationalCtObligationClass::MemoryAccessIndependence);
        }

        let conditional = is_conditional_control_flow(&mnemonic, arch);
        let selection = is_fixed_latency_selection(&mnemonic, arch);
        let loop_branch = is_loop_branch(&mnemonic, arch, step);
        let flag_reading = reads_flags_for_condition(&mnemonic, arch);
        let condition_register = condition_register(&mnemonic, arch, step, &classes)?;
        if effects.control_flow || conditional {
            required.insert(RelationalCtObligationClass::ControlFlowIndependence);
        }
        if conditional || flag_reading {
            required.insert(RelationalCtObligationClass::FlagPathIndependence);
        }
        if loop_branch {
            required.insert(RelationalCtObligationClass::LoopControlIndependence);
            if let Some(register) = &condition_register {
                if classes.get(&StateAtom::register(register)) == Some(&DataClass::Secret) {
                    return Err(RelationalCtRefusal::SecretDependentLoopBound {
                        step_index: index,
                        mnemonic,
                        detail: format!("loop counter/condition register `{register}` is secret"),
                    });
                }
            }
            if flag_reading && classes.get(&StateAtom::carry()) == Some(&DataClass::Secret) {
                return Err(RelationalCtRefusal::SecretDependentLoopBound {
                    step_index: index,
                    mnemonic,
                    detail: "loop branch reads secret flags".to_string(),
                });
            }
        }
        if selection && flag_reading && classes.get(&StateAtom::carry()) == Some(&DataClass::Secret)
        {
            if !supplied.contains(&RelationalCtObligationClass::ConditionalSelectionIndependence) {
                return Err(RelationalCtRefusal::SecretDependentFlagPath {
                    step_index: index,
                    mnemonic,
                });
            }
            required.insert(RelationalCtObligationClass::ConditionalSelectionIndependence);
        }

        let implicit_control_registers = implicit_control_registers(&mnemonic, arch);

        let mut registers = BTreeSet::new();
        for operand in &step.operands {
            registers.extend(register_tokens(operand, arch));
        }
        registers.extend(implicit_control_registers.iter().cloned());
        for register in &registers {
            let atom = StateAtom::register(register);
            if !classes.contains_key(&atom) {
                return Err(RelationalCtRefusal::MissingRelationalSemantics {
                    detail: format!(
                        "step {index} `{mnemonic}` uses register `{register}` with no explicit Public/Secret classification"
                    ),
                });
            }
        }

        analyses.push(StepAnalysis {
            index,
            step,
            mnemonic,
            memory_operands,
            address_use,
            memory_access,
            control_flow: effects.control_flow,
            conditional,
            selection,
            loop_branch,
            flag_reading,
            condition_register,
            implicit_control_registers,
        });
    }

    for class in &required {
        if !supplied.contains(class) {
            return Err(RelationalCtRefusal::MissingExplicitObligation {
                class: *class,
                detail: format!(
                    "component `{}` requires an explicit `{}` obligation; functional correctness alone does not supply it",
                    spec.component,
                    class.token()
                ),
            });
        }
    }

    let obligation_for = |class: RelationalCtObligationClass| -> &str {
        spec.obligations
            .iter()
            .find(|obligation| obligation.class() == class)
            .map(RelationalCtObligation::statement)
            .unwrap_or("explicit obligation supplied")
    };

    let mut discharged = Vec::new();
    discharged.push(RelationalCtDischarge {
        class: RelationalCtObligationClass::PublicInputInvariant,
        subject: spec.component.clone(),
        basis: DischargeBasis::ExplicitStateInvariant {
            detail: spec.state.render(),
        },
        statement: obligation_for(RelationalCtObligationClass::PublicInputInvariant).to_string(),
    });
    discharged.push(RelationalCtDischarge {
        class: RelationalCtObligationClass::SecretDataRelation,
        subject: spec.component.clone(),
        basis: DischargeBasis::ExplicitStateInvariant {
            detail: spec.state.render(),
        },
        statement: obligation_for(RelationalCtObligationClass::SecretDataRelation).to_string(),
    });
    discharged.push(RelationalCtDischarge {
        class: RelationalCtObligationClass::InstructionScheduleInvariance,
        subject: spec.component.clone(),
        basis: DischargeBasis::ScheduleInvariance {
            step_count: steps.len(),
        },
        statement: obligation_for(RelationalCtObligationClass::InstructionScheduleInvariance)
            .to_string(),
    });

    for analysis in &analyses {
        let subject = format!(
            "t{} {} {}",
            analysis.index,
            analysis.mnemonic,
            analysis.step.operands.join(", ")
        );
        let (latency_basis, latency_statement) =
            match spec.latency.assumption_for(&analysis.mnemonic) {
                Some(assumption) => (
                    DischargeBasis::LatencyAssumption {
                        mnemonic: analysis.mnemonic.clone(),
                        assumption: assumption.to_string(),
                    },
                    format!(
                        "`{}` is fixed-latency under policy `{}` and named caller-supplied assumption `{}` (not proved from hardware)",
                        analysis.mnemonic, spec.latency.policy, assumption
                    ),
                ),
                None => (
                    DischargeBasis::ExplicitLatencyPolicy {
                        policy: spec.latency.policy.clone(),
                    },
                    format!(
                        "`{}` is explicitly fixed-latency under policy `{}`",
                        analysis.mnemonic, spec.latency.policy
                    ),
                ),
            };
        discharged.push(RelationalCtDischarge {
            class: RelationalCtObligationClass::FixedLatencyClass,
            subject: subject.clone(),
            basis: latency_basis,
            statement: latency_statement,
        });

        if analysis.address_use {
            for operand in &analysis.memory_operands {
                let mut address_registers = BTreeSet::new();
                for register in register_tokens(operand, arch) {
                    let atom = StateAtom::register(&register);
                    match classes.get(&atom) {
                        Some(DataClass::Public) => {
                            address_registers.insert(register);
                        }
                        Some(DataClass::Secret) => {
                            return Err(RelationalCtRefusal::SecretDependentAddress {
                                step_index: analysis.index,
                                mnemonic: analysis.mnemonic.clone(),
                                operand: operand.clone(),
                                register,
                            })
                        }
                        None => {
                            return Err(RelationalCtRefusal::MissingRelationalSemantics {
                                detail: format!(
                                    "step {} `{}` address operand `{operand}` uses unclassified register `{register}`",
                                    analysis.index, analysis.mnemonic
                                ),
                            })
                        }
                    }
                }
                let registers = address_registers.into_iter().collect::<Vec<_>>().join(", ");
                discharged.push(RelationalCtDischarge {
                    class: RelationalCtObligationClass::AddressIndependence,
                    subject: subject.clone(),
                    basis: DischargeBasis::OperandClassification {
                        operand: operand.clone(),
                        class: DataClass::Public,
                    },
                    statement: format!(
                        "effective address in `{operand}` uses only explicit public registers [{registers}]"
                    ),
                });
            }
            if analysis.memory_operands.is_empty() && analysis.memory_access {
                discharged.push(RelationalCtDischarge {
                    class: RelationalCtObligationClass::AddressIndependence,
                    subject: subject.clone(),
                    basis: DischargeBasis::DecodedStep {
                        step_index: analysis.index,
                        mnemonic: analysis.mnemonic.clone(),
                    },
                    statement: "implicit memory access has a fixed public address".to_string(),
                });
            }
        }
        if analysis.memory_access {
            discharged.push(RelationalCtDischarge {
                class: RelationalCtObligationClass::MemoryAccessIndependence,
                subject: subject.clone(),
                basis: DischargeBasis::DecodedStep {
                    step_index: analysis.index,
                    mnemonic: analysis.mnemonic.clone(),
                },
                statement: "load/store address and size are fixed by explicit public state"
                    .to_string(),
            });
        }

        if analysis.conditional {
            if let Some(register) = &analysis.condition_register {
                let atom = StateAtom::register(register);
                match classes.get(&atom) {
                    Some(DataClass::Secret) => {
                        return Err(RelationalCtRefusal::SecretDependentBranch {
                            step_index: analysis.index,
                            mnemonic: analysis.mnemonic.clone(),
                            detail: format!("condition register `{register}` is secret"),
                        })
                    }
                    Some(DataClass::Public) => {}
                    None => {
                        return Err(RelationalCtRefusal::MissingRelationalSemantics {
                            detail: format!(
                                "step {} `{}` condition register `{register}` is unclassified",
                                analysis.index, analysis.mnemonic
                            ),
                        })
                    }
                }
                discharged.push(RelationalCtDischarge {
                    class: RelationalCtObligationClass::FlagPathIndependence,
                    subject: subject.clone(),
                    basis: DischargeBasis::OperandClassification {
                        operand: register.clone(),
                        class: DataClass::Public,
                    },
                    statement: format!("branch condition register `{register}` is explicit public"),
                });
            }
            if analysis.flag_reading {
                let flag_atom = StateAtom::carry();
                match classes.get(&flag_atom) {
                    Some(DataClass::Secret) => {
                        return Err(RelationalCtRefusal::BranchOnSecretFlag {
                            step_index: analysis.index,
                            mnemonic: analysis.mnemonic.clone(),
                        })
                    }
                    Some(DataClass::Public) => {}
                    None => {
                        return Err(RelationalCtRefusal::MissingRelationalSemantics {
                            detail: format!(
                                "step {} `{}` reads flags with no explicit classification of the flag atom",
                                analysis.index, analysis.mnemonic
                            ),
                        })
                    }
                }
                discharged.push(RelationalCtDischarge {
                    class: RelationalCtObligationClass::FlagPathIndependence,
                    subject: subject.clone(),
                    basis: DischargeBasis::DecodedStep {
                        step_index: analysis.index,
                        mnemonic: analysis.mnemonic.clone(),
                    },
                    statement: "branch condition reads explicit public flags".to_string(),
                });
            }
        } else if analysis.flag_reading {
            let flag_atom = StateAtom::carry();
            match classes.get(&flag_atom) {
                Some(DataClass::Secret) => {
                    if !analysis.selection
                        || !supplied.contains(
                            &RelationalCtObligationClass::ConditionalSelectionIndependence,
                        )
                    {
                        return Err(RelationalCtRefusal::SecretDependentFlagPath {
                            step_index: analysis.index,
                            mnemonic: analysis.mnemonic.clone(),
                        });
                    }
                    let obligation =
                        obligation_for(RelationalCtObligationClass::ConditionalSelectionIndependence)
                            .to_string();
                    discharged.push(RelationalCtDischarge {
                        class: RelationalCtObligationClass::FlagPathIndependence,
                        subject: subject.clone(),
                        basis: DischargeBasis::ExplicitConditionalSelection {
                            obligation: obligation.clone(),
                        },
                        statement: format!(
                            "`{}` is a fixed-latency data selection (no control-flow transfer) reading secret flags under explicit obligation",
                            analysis.mnemonic
                        ),
                    });
                    discharged.push(RelationalCtDischarge {
                        class: RelationalCtObligationClass::ConditionalSelectionIndependence,
                        subject: subject.clone(),
                        basis: DischargeBasis::ExplicitConditionalSelection { obligation },
                        statement: format!(
                            "`{}` selects data in a fixed instruction/event sequence; its condition is secret but its control flow and event trace are unchanged",
                            analysis.mnemonic
                        ),
                    });
                }
                Some(DataClass::Public) => {
                    discharged.push(RelationalCtDischarge {
                        class: RelationalCtObligationClass::FlagPathIndependence,
                        subject: subject.clone(),
                        basis: DischargeBasis::DecodedStep {
                            step_index: analysis.index,
                            mnemonic: analysis.mnemonic.clone(),
                        },
                        statement:
                            "flag-dependent conditional operation uses explicit public flags"
                                .to_string(),
                    });
                }
                None => {
                    return Err(RelationalCtRefusal::MissingRelationalSemantics {
                        detail: format!(
                            "step {} `{}` has a flag-dependent select with no explicit classification of the flag atom",
                            analysis.index, analysis.mnemonic
                        ),
                    })
                }
            }
        }

        if analysis.control_flow {
            if analysis.conditional {
                let flag_atom = StateAtom::carry();
                if analysis.flag_reading && classes.get(&flag_atom) == Some(&DataClass::Secret) {
                    return Err(RelationalCtRefusal::BranchOnSecretFlag {
                        step_index: analysis.index,
                        mnemonic: analysis.mnemonic.clone(),
                    });
                }
            }
            for register in &analysis.implicit_control_registers {
                match classes.get(&StateAtom::register(register)) {
                    Some(DataClass::Secret) => {
                        return Err(RelationalCtRefusal::SecretDependentControlFlow {
                            step_index: analysis.index,
                            mnemonic: analysis.mnemonic.clone(),
                            detail: format!("implicit control register `{register}` is secret"),
                        })
                    }
                    Some(DataClass::Public) | None => {}
                }
            }
            for operand in &analysis.step.operands {
                for register in register_tokens(operand, arch) {
                    if matches!(
                        classes.get(&StateAtom::register(&register)),
                        Some(DataClass::Secret)
                    ) && !operand_is_memory(operand, arch)
                        && is_indirect_control_operand(&analysis.mnemonic, operand, arch)
                    {
                        return Err(RelationalCtRefusal::SecretDependentControlFlow {
                            step_index: analysis.index,
                            mnemonic: analysis.mnemonic.clone(),
                            detail: format!("control-flow target register `{register}` is secret"),
                        });
                    }
                }
            }
            discharged.push(RelationalCtDischarge {
                class: RelationalCtObligationClass::ControlFlowIndependence,
                subject: subject.clone(),
                basis: DischargeBasis::DecodedStep {
                    step_index: analysis.index,
                    mnemonic: analysis.mnemonic.clone(),
                },
                statement: "control-flow decision/target is explicit public".to_string(),
            });
            if analysis.loop_branch {
                let condition = if let Some(register) = &analysis.condition_register {
                    format!("public counter register {register}")
                } else if analysis.flag_reading {
                    "public branch flags".to_string()
                } else {
                    "public branch target".to_string()
                };
                discharged.push(RelationalCtDischarge {
                    class: RelationalCtObligationClass::LoopControlIndependence,
                    subject: subject.clone(),
                    basis: DischargeBasis::ExplicitLoopControl {
                        condition: condition.clone(),
                    },
                    statement: format!(
                        "loop branch condition and bound are explicit public loop-control state ({condition})"
                    ),
                });
            }
        }
    }

    Ok(RelationalCtCertificate {
        arch: arch.to_string(),
        component: spec.component.clone(),
        state: spec.state.clone(),
        steps_checked: steps.len(),
        required: required.into_iter().collect(),
        obligations: spec.obligations.clone(),
        discharged,
        latency_policy: spec.latency.policy.clone(),
        latency_assumptions: spec.latency.assumption_records(),
        latency_required_assumptions: spec.latency.required_assumptions.iter().cloned().collect(),
    })
}

fn check_state_classifications(
    spec: &RelationalCtSpec,
    classes: &BTreeMap<StateAtom, DataClass>,
) -> Result<(), RelationalCtRefusal> {
    for atom in &spec.state.public_atoms {
        match classes.get(atom) {
            Some(DataClass::Public) => {}
            Some(DataClass::Secret) => {
                return Err(RelationalCtRefusal::ConflictingClassification {
                    atom: atom.render(),
                })
            }
            None => {
                return Err(RelationalCtRefusal::MissingRelationalSemantics {
                    detail: format!(
                        "public state atom `{}` has no explicit classification",
                        atom.render()
                    ),
                })
            }
        }
    }
    for atom in spec.state.secret_relation.atoms() {
        match classes.get(atom) {
            Some(DataClass::Secret) => {}
            Some(DataClass::Public) => {
                return Err(RelationalCtRefusal::ConflictingClassification {
                    atom: atom.render(),
                })
            }
            None => {
                return Err(RelationalCtRefusal::MissingRelationalSemantics {
                    detail: format!(
                        "secret state atom `{}` has no explicit classification",
                        atom.render()
                    ),
                })
            }
        }
    }
    Ok(())
}

fn require_nonempty(
    relation: &'static str,
    field: &str,
    value: &str,
) -> Result<(), RelationalCtRefusal> {
    if value.trim().is_empty() {
        Err(RelationalCtRefusal::EmptyField {
            field: format!("{relation}.{field}"),
        })
    } else {
        Ok(())
    }
}

fn validate_atoms(atoms: &[StateAtom]) -> Result<(), RelationalCtRefusal> {
    for atom in atoms {
        match atom {
            StateAtom::Register(name) => {
                require_nonempty("atom", "register", name)?;
            }
            StateAtom::Memory(location) => {
                require_nonempty("atom", "memory", location)?;
            }
            StateAtom::CarryFlag => {}
        }
    }
    Ok(())
}

fn normalise_mnemonic(mnemonic: &str) -> String {
    mnemonic.trim().to_ascii_lowercase()
}

fn normalise_arch(arch: &str) -> Result<&'static str, RelationalCtRefusal> {
    match arch.trim().to_ascii_lowercase().as_str() {
        "arm" | "aarch64" => Ok("arm"),
        "x86" | "x86_64" | "x86-64" => Ok("x86"),
        other => Err(RelationalCtRefusal::UnsupportedArchitecture {
            arch: other.to_string(),
        }),
    }
}

fn operand_is_memory(operand: &str, arch: &str) -> bool {
    let operand = operand.trim();
    if arch == "x86" {
        operand.contains('[') || operand.contains('(')
    } else {
        operand.contains('[')
    }
}

fn canonical_arm_register(token: &str) -> Option<String> {
    if matches!(token, "sp" | "wsp") {
        return Some("sp".to_string());
    }
    if matches!(token, "xzr" | "wzr") {
        return None;
    }
    let digits = token
        .strip_prefix('x')
        .or_else(|| token.strip_prefix('w'))?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number: u32 = digits.parse().ok()?;
    (number <= 30).then(|| format!("x{number}"))
}

fn canonical_x86_register(token: &str) -> Option<String> {
    let canonical = match token {
        "rax" | "eax" | "ax" | "al" | "ah" => "rax",
        "rbx" | "ebx" | "bx" | "bl" | "bh" => "rbx",
        "rcx" | "ecx" | "cx" | "cl" | "ch" => "rcx",
        "rdx" | "edx" | "dx" | "dl" | "dh" => "rdx",
        "rsi" | "esi" | "si" | "sil" => "rsi",
        "rdi" | "edi" | "di" | "dil" => "rdi",
        "rbp" | "ebp" | "bp" | "bpl" => "rbp",
        "rsp" | "esp" | "sp" | "spl" => "rsp",
        _ => {
            let rest = token.strip_prefix('r')?;
            let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
            if digits.is_empty() {
                return None;
            }
            let suffix = rest.get(digits.len()..)?;
            let number: u32 = digits.parse().ok()?;
            if !(8..=15).contains(&number) || !matches!(suffix, "" | "d" | "w" | "b") {
                return None;
            }
            return Some(format!("r{number}"));
        }
    };
    Some(canonical.to_string())
}

fn canonical_register(token: &str, arch: &str) -> Option<String> {
    let token = token.trim().trim_start_matches('%').to_ascii_lowercase();
    if arch == "x86" {
        canonical_x86_register(&token)
    } else {
        canonical_arm_register(&token)
    }
}

fn register_tokens(operand: &str, arch: &str) -> BTreeSet<String> {
    let mut registers = BTreeSet::new();
    let mut token = String::new();
    for character in operand.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            token.push(character);
        } else if !token.is_empty() {
            if let Some(register) = canonical_register(&token, arch) {
                registers.insert(register);
            }
            token.clear();
        }
    }
    if !token.is_empty() {
        if let Some(register) = canonical_register(&token, arch) {
            registers.insert(register);
        }
    }
    registers
}

fn is_conditional_control_flow(mnemonic: &str, arch: &str) -> bool {
    if arch == "arm" {
        mnemonic.starts_with("b.") || matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz")
    } else {
        (mnemonic.starts_with('j') && mnemonic != "jmp")
            || matches!(mnemonic, "loop" | "loope" | "loopne")
    }
}

/// Fixed-latency data selection: the instruction conditionally chooses between
/// values but always executes the same instruction and event sequence.  It is
/// *not* a control-flow branch, so secret-dependent selection is admissible
/// when the caller supplies the explicit conditional-selection obligation and
/// fixed-latency policy.
fn is_fixed_latency_selection(mnemonic: &str, arch: &str) -> bool {
    if arch == "arm" {
        matches!(
            mnemonic,
            "csel" | "csinc" | "csinv" | "csneg" | "cinc" | "cinv" | "cneg" | "cset" | "csetm"
        )
    } else {
        mnemonic.starts_with("cmov") || (mnemonic.starts_with("set") && mnemonic.len() > 3)
    }
}

/// A direct branch whose decoded target is at or before the branch's own
/// address is a loop-control branch.  Decoded `Step.address` values come from
/// the object file; a `Step::new` with address 0 and a forward target is not a
/// loop branch.
fn is_loop_branch(mnemonic: &str, arch: &str, step: &Step) -> bool {
    let branch = if arch == "arm" {
        mnemonic == "b"
            || mnemonic.starts_with("b.")
            || matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz")
    } else {
        (mnemonic.starts_with('j') || mnemonic == "jmp")
            || matches!(mnemonic, "loop" | "loope" | "loopne")
    };
    if !branch {
        return false;
    }
    match branch_target_address(step) {
        Some(target) => target <= step.address,
        None => false,
    }
}

fn branch_target_address(step: &Step) -> Option<i64> {
    for operand in &step.operands {
        for raw in operand.split(|character: char| {
            character.is_whitespace() || character == ',' || character == '<' || character == '>'
        }) {
            let token = raw.trim().trim_start_matches('#');
            let Some(hex) = token
                .strip_prefix("0x")
                .or_else(|| token.strip_prefix("0X"))
            else {
                continue;
            };
            let digits: String = hex
                .chars()
                .take_while(|character| character.is_ascii_hexdigit())
                .collect();
            if !digits.is_empty() {
                if let Ok(value) = i64::from_str_radix(&digits, 16) {
                    return Some(value);
                }
            }
        }
    }
    None
}

fn reads_flags_for_condition(mnemonic: &str, arch: &str) -> bool {
    if arch == "arm" {
        mnemonic.starts_with("b.")
            || matches!(
                mnemonic,
                "csel" | "csinc" | "csinv" | "csneg" | "cinc" | "cinv" | "cneg" | "cset" | "csetm"
            )
    } else {
        (mnemonic.starts_with('j') && mnemonic != "jmp")
            || mnemonic.starts_with("cmov")
            || (mnemonic.starts_with("set") && mnemonic.len() > 3)
    }
}

fn condition_register(
    mnemonic: &str,
    arch: &str,
    step: &Step,
    classes: &BTreeMap<StateAtom, DataClass>,
) -> Result<Option<String>, RelationalCtRefusal> {
    if arch == "arm" && matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz") {
        let register = step
            .operands
            .first()
            .and_then(|operand| register_tokens(operand, arch).into_iter().next());
        if register.is_none() {
            return Err(RelationalCtRefusal::MissingRelationalSemantics {
                detail: format!(
                    "conditional branch `{mnemonic}` has no decoded condition register"
                ),
            });
        }
        return Ok(register);
    }
    if arch == "x86" && matches!(mnemonic, "loop" | "loope" | "loopne") {
        if !classes.contains_key(&StateAtom::register("rcx")) {
            return Err(RelationalCtRefusal::MissingRelationalSemantics {
                detail: format!(
                    "conditional branch `{mnemonic}` uses implicit condition register `rcx` with no explicit classification"
                ),
            });
        }
        return Ok(Some("rcx".to_string()));
    }
    Ok(None)
}

fn implicit_control_registers(mnemonic: &str, arch: &str) -> Vec<String> {
    if arch == "arm" {
        match mnemonic {
            "ret" | "blr" | "bl" => vec!["x30".to_string()],
            _ => Vec::new(),
        }
    } else {
        match mnemonic {
            "ret" | "call" | "push" | "pop" => vec!["rsp".to_string()],
            _ => Vec::new(),
        }
    }
}

fn is_indirect_control_operand(mnemonic: &str, operand: &str, arch: &str) -> bool {
    if arch == "arm" {
        matches!(mnemonic, "br" | "blr") && !register_tokens(operand, arch).is_empty()
    } else {
        matches!(mnemonic, "jmp" | "call") && !register_tokens(operand, arch).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> RelationalStatePair {
        RelationalStatePair::new(
            "run-a",
            "run-b",
            vec![
                PublicInput::new("pc", PublicInputKind::Code, Some("0x68".to_string()))
                    .expect("public input"),
                PublicInput::new("x", PublicInputKind::Pointer, None).expect("public input"),
                PublicInput::new("n", PublicInputKind::Length, Some("4".to_string()))
                    .expect("public input"),
            ],
            vec![StateAtom::register("x1")],
            SecretRelation::Independent {
                atoms: vec![StateAtom::register("x2")],
            },
        )
        .expect("valid state pair")
    }

    fn obligations() -> Vec<RelationalCtObligation> {
        vec![
            RelationalCtObligation::new(
                RelationalCtObligationClass::PublicInputInvariant,
                "test",
                "public inputs and length are equal across the two runs",
            )
            .expect("obligation"),
            RelationalCtObligation::new(
                RelationalCtObligationClass::SecretDataRelation,
                "test",
                "secret atoms are independent across the two runs",
            )
            .expect("obligation"),
            RelationalCtObligation::new(
                RelationalCtObligationClass::InstructionScheduleInvariance,
                "test",
                "the decoded schedule has a fixed step count and order",
            )
            .expect("obligation"),
            RelationalCtObligation::new(
                RelationalCtObligationClass::FixedLatencyClass,
                "test",
                "each instruction is in the explicit fixed-latency class",
            )
            .expect("obligation"),
        ]
    }

    fn with_memory_obligations(mut spec: RelationalCtSpec) -> RelationalCtSpec {
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::AddressIndependence,
                "test",
                "effective addresses depend only on public registers",
            )
            .expect("obligation"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::MemoryAccessIndependence,
                "test",
                "memory access sequence is independent of secret data",
            )
            .expect("obligation"),
        );
        spec
    }

    fn spec() -> RelationalCtSpec {
        RelationalCtSpec::new(
            "test-component",
            state(),
            vec![
                AtomClassification::new(StateAtom::register("x1"), DataClass::Public)
                    .expect("classification"),
                AtomClassification::new(StateAtom::register("x2"), DataClass::Secret)
                    .expect("classification"),
            ],
            obligations(),
            LatencyPolicy::new("test-policy", ["ldp", "mov", "mul"], Vec::<String>::new())
                .expect("latency policy"),
        )
        .expect("valid spec")
    }

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            1,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    #[test]
    fn state_pair_validation_refuses_empty_and_conflicting_fields() {
        assert!(matches!(
            RelationalStatePair::new(
                "",
                "run-b",
                vec![PublicInput::new("x", PublicInputKind::Pointer, None).expect("input")],
                vec![StateAtom::register("x1")],
                SecretRelation::Independent {
                    atoms: vec![StateAtom::register("x2")],
                },
            ),
            Err(RelationalCtRefusal::EmptyField { .. })
        ));
        assert!(matches!(
            RelationalStatePair::new(
                "run-a",
                "run-b",
                Vec::new(),
                vec![StateAtom::register("x1")],
                SecretRelation::Independent {
                    atoms: vec![StateAtom::register("x2")],
                },
            ),
            Err(RelationalCtRefusal::EmptyField { .. })
        ));
        assert!(matches!(
            RelationalStatePair::new(
                "run-a",
                "run-b",
                vec![PublicInput::new("x", PublicInputKind::Pointer, None).expect("input")],
                vec![StateAtom::register("x1")],
                SecretRelation::Independent {
                    atoms: vec![StateAtom::register("x1")],
                },
            ),
            Err(RelationalCtRefusal::ConflictingClassification { .. })
        ));
        assert!(matches!(
            SecretRelation::Related {
                atoms: vec![StateAtom::register("x2")],
                relation: " ".to_string(),
            }
            .validate(),
            Err(RelationalCtRefusal::EmptyField { .. })
        ));
    }

    #[test]
    fn empty_obligations_are_refused_and_never_inferred() {
        assert!(matches!(
            RelationalCtSpec::new(
                "test-component",
                state(),
                vec![
                    AtomClassification::new(StateAtom::register("x1"), DataClass::Public)
                        .expect("classification"),
                    AtomClassification::new(StateAtom::register("x2"), DataClass::Secret)
                        .expect("classification"),
                ],
                Vec::new(),
                LatencyPolicy::new("test-policy", ["mov"], Vec::<String>::new())
                    .expect("latency policy"),
            ),
            Err(RelationalCtRefusal::EmptyObligations)
        ));
        // Direct struct construction does not bypass the obligation check.
        let mut direct = spec();
        direct.obligations.clear();
        assert!(matches!(
            certify_relational_ct("arm", &[step("mov", &["x2", "x1"])], &direct),
            Err(RelationalCtRefusal::EmptyObligations)
        ));
    }

    #[test]
    fn explicit_missing_obligation_is_refused() {
        let mut spec = spec();
        spec.classifications.push(
            AtomClassification::new(StateAtom::register("x3"), DataClass::Public)
                .expect("classification"),
        );
        spec = with_memory_obligations(spec);
        spec.obligations.retain(|obligation| {
            obligation.class() != RelationalCtObligationClass::AddressIndependence
        });
        let steps = vec![step("ldp", &["x2", "x3", "[x1]"])];
        let refusal =
            certify_relational_ct("arm", &steps, &spec).expect_err("missing address obligation");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::MissingExplicitObligation {
                class: RelationalCtObligationClass::AddressIndependence,
                ..
            }
        ));
        assert!(refusal.to_string().contains("functional correctness alone"));
    }

    #[test]
    fn secret_dependent_address_is_refused() {
        let mut spec = with_memory_obligations(spec());
        spec.classifications.push(
            AtomClassification::new(StateAtom::register("x3"), DataClass::Public)
                .expect("classification"),
        );
        spec.classifications.push(
            AtomClassification::new(StateAtom::register("x4"), DataClass::Public)
                .expect("classification"),
        );
        let steps = vec![step("ldp", &["x3", "x4", "[x2]"])];
        let refusal = certify_relational_ct("arm", &steps, &spec).expect_err("secret address");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::SecretDependentAddress {
                register,
                operand,
                ..
            } if register == "x2" && operand.contains("x2")
        ));
    }

    #[test]
    fn variable_latency_and_unclassified_latency_are_refused() {
        let mut variable_spec = spec();
        variable_spec.latency =
            LatencyPolicy::new("test-policy", ["ldp"], ["mul"]).expect("latency policy");
        let steps = vec![step("mul", &["x2", "x2", "x1"])];
        let refusal =
            certify_relational_ct("arm", &steps, &variable_spec).expect_err("variable latency");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::VariableLatencyInstruction { mnemonic, .. } if mnemonic == "mul"
        ));

        let mut unclassified_spec = spec();
        unclassified_spec.latency =
            LatencyPolicy::new("test-policy", ["ldp"], Vec::<String>::new()).expect("latency");
        let refusal = certify_relational_ct("arm", &steps, &unclassified_spec)
            .expect_err("unclassified latency");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::MissingRelationalSemantics { detail } if detail.contains("latency")
        ));
    }

    #[test]
    fn branch_on_secret_flag_is_refused_and_public_flag_discharges() {
        let mut spec = spec();
        spec.classifications.push(
            AtomClassification::new(StateAtom::carry(), DataClass::Secret).expect("classification"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::ControlFlowIndependence,
                "test",
                "branch targets depend only on public state",
            )
            .expect("obligation"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::FlagPathIndependence,
                "test",
                "flag paths depend only on public state",
            )
            .expect("obligation"),
        );
        spec.latency = LatencyPolicy::new(
            "test-policy",
            ["ldp", "mov", "mul", "b.eq"],
            Vec::<String>::new(),
        )
        .expect("latency");
        let steps = vec![step("b.eq", &["0x8"])];
        let refusal = certify_relational_ct("arm", &steps, &spec).expect_err("secret flag branch");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::BranchOnSecretFlag { mnemonic, .. } if mnemonic == "b.eq"
        ));

        spec.classifications[2] =
            AtomClassification::new(StateAtom::carry(), DataClass::Public).expect("classification");
        let fresh_spec = spec;
        let cert = certify_relational_ct("arm", &steps, &fresh_spec).expect("public flag branch");
        assert!(cert
            .discharged
            .iter()
            .any(|discharge| discharge.class == RelationalCtObligationClass::FlagPathIndependence));
        assert!(cert.discharged.iter().any(
            |discharge| discharge.class == RelationalCtObligationClass::ControlFlowIndependence
        ));
    }

    #[test]
    fn secret_branch_register_and_secret_flag_select_are_refused() {
        let mut spec = spec();
        spec.classifications.push(
            AtomClassification::new(StateAtom::register("x3"), DataClass::Public)
                .expect("classification"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::ControlFlowIndependence,
                "test",
                "branch targets depend only on public state",
            )
            .expect("obligation"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::FlagPathIndependence,
                "test",
                "flag paths depend only on public state",
            )
            .expect("obligation"),
        );
        spec.latency = LatencyPolicy::new("test-policy", ["cbz", "csel"], Vec::<String>::new())
            .expect("latency");
        let steps = vec![step("cbz", &["x2", "0x8"])];
        assert!(matches!(
            certify_relational_ct("arm", &steps, &spec),
            Err(RelationalCtRefusal::SecretDependentBranch { detail, .. }) if detail.contains("x2")
        ));

        spec.classifications.push(
            AtomClassification::new(StateAtom::carry(), DataClass::Secret).expect("classification"),
        );
        let steps = vec![step("csel", &["x3", "x2", "x1", "eq"])];
        assert!(matches!(
            certify_relational_ct("arm", &steps, &spec),
            Err(RelationalCtRefusal::SecretDependentFlagPath { mnemonic, .. }) if mnemonic == "csel"
        ));
    }

    #[test]
    fn unclassified_operand_is_missing_relational_semantics() {
        let mut spec = spec();
        spec.classifications
            .retain(|classification| classification.atom != StateAtom::register("x2"));
        // Keep the state consistent by clearing the secret relation atom.
        spec.state.secret_relation = SecretRelation::Independent {
            atoms: vec![StateAtom::register("x9")],
        };
        spec.classifications.push(
            AtomClassification::new(StateAtom::register("x9"), DataClass::Secret)
                .expect("classification"),
        );
        let steps = vec![step("mov", &["x2", "x1"])];
        assert!(matches!(
            certify_relational_ct("arm", &steps, &spec),
            Err(RelationalCtRefusal::MissingRelationalSemantics { detail }) if detail.contains("x2")
        ));
    }

    fn selection_spec(secret_flags: bool) -> RelationalCtSpec {
        let mut spec = spec();
        spec.classifications.push(
            AtomClassification::new(StateAtom::register("x3"), DataClass::Public)
                .expect("classification"),
        );
        spec.classifications.push(
            AtomClassification::new(
                StateAtom::carry(),
                if secret_flags {
                    DataClass::Secret
                } else {
                    DataClass::Public
                },
            )
            .expect("classification"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::FlagPathIndependence,
                "test",
                "flag paths are either public or explicit fixed-latency data selection",
            )
            .expect("obligation"),
        );
        spec.latency = LatencyPolicy::new(
            "test-policy",
            ["ldp", "mov", "mul", "csel"],
            Vec::<String>::new(),
        )
        .expect("latency");
        spec
    }

    #[test]
    fn secret_csel_selection_is_admitted_only_with_explicit_obligation() {
        let steps = vec![step("csel", &["x3", "x2", "x1", "eq"])];
        let spec = selection_spec(true);
        let refusal = certify_relational_ct("arm", &steps, &spec)
            .expect_err("secret selection without explicit obligation");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::SecretDependentFlagPath { mnemonic, .. } if mnemonic == "csel"
        ));

        let mut admitted = spec;
        admitted.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::ConditionalSelectionIndependence,
                "test",
                "csel is a fixed-latency data selection whose instruction/event trace is unchanged",
            )
            .expect("obligation"),
        );
        let certificate = certify_relational_ct("arm", &steps, &admitted).expect("certificate");
        assert!(certificate
            .required
            .contains(&RelationalCtObligationClass::ConditionalSelectionIndependence));
        assert!(certificate.discharged.iter().any(|discharge| {
            discharge.class == RelationalCtObligationClass::ConditionalSelectionIndependence
        }));
        assert!(certificate
            .render()
            .contains("conditional-selection-independence"));
        assert_eq!(
            certificate.fingerprint(),
            certify_relational_ct("arm", &steps, &admitted)
                .expect("certificate")
                .fingerprint()
        );
    }

    #[test]
    fn secret_x86_cmov_selection_is_admitted_only_with_explicit_obligation() {
        let mut spec = spec();
        for (register, class) in [("rax", DataClass::Public), ("rbx", DataClass::Secret)] {
            spec.classifications.push(
                AtomClassification::new(StateAtom::register(register), class)
                    .expect("classification"),
            );
        }
        spec.classifications.push(
            AtomClassification::new(StateAtom::carry(), DataClass::Secret).expect("classification"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::FlagPathIndependence,
                "test",
                "flag paths are either public or explicit fixed-latency data selection",
            )
            .expect("obligation"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::ConditionalSelectionIndependence,
                "test",
                "cmov is a fixed-latency data selection whose instruction/event trace is unchanged",
            )
            .expect("obligation"),
        );
        spec.latency =
            LatencyPolicy::new("test-policy", ["cmovne"], Vec::<String>::new()).expect("latency");
        let steps = vec![step("cmovne", &["rax", "rbx"])];
        let certificate = certify_relational_ct("x86", &steps, &spec).expect("certificate");
        assert!(certificate
            .required
            .contains(&RelationalCtObligationClass::ConditionalSelectionIndependence));

        let mut refused = spec;
        refused.obligations.retain(|obligation| {
            obligation.class() != RelationalCtObligationClass::ConditionalSelectionIndependence
        });
        assert!(matches!(
            certify_relational_ct("x86", &steps, &refused),
            Err(RelationalCtRefusal::SecretDependentFlagPath { mnemonic, .. }) if mnemonic == "cmovne"
        ));
    }

    #[test]
    fn public_loop_branch_is_admitted_and_secret_loop_bound_is_refused() {
        let mut spec = spec();
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::ControlFlowIndependence,
                "test",
                "control flow depends only on public loop state",
            )
            .expect("obligation"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::FlagPathIndependence,
                "test",
                "branch condition paths depend only on public state",
            )
            .expect("obligation"),
        );
        spec.obligations.push(
            RelationalCtObligation::new(
                RelationalCtObligationClass::LoopControlIndependence,
                "test",
                "the loop bound is a public counter/fixed public trip count",
            )
            .expect("obligation"),
        );
        spec.latency = LatencyPolicy::new(
            "test-policy",
            ["ldp", "mov", "mul", "cbnz", "b.eq"],
            Vec::<String>::new(),
        )
        .expect("latency");
        let mut loop_step = step("cbnz", &["x1", "0x10"]);
        loop_step.address = 0x20;
        let certificate = certify_relational_ct("arm", std::slice::from_ref(&loop_step), &spec)
            .expect("public loop branch");
        assert!(certificate
            .required
            .contains(&RelationalCtObligationClass::LoopControlIndependence));
        assert!(certificate.discharged.iter().any(|discharge| {
            discharge.class == RelationalCtObligationClass::LoopControlIndependence
        }));

        let mut missing_loop = spec.clone();
        missing_loop.obligations.retain(|obligation| {
            obligation.class() != RelationalCtObligationClass::LoopControlIndependence
        });
        let refusal = certify_relational_ct("arm", &[loop_step.clone()], &missing_loop)
            .expect_err("missing loop obligation");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::MissingExplicitObligation {
                class: RelationalCtObligationClass::LoopControlIndependence,
                ..
            }
        ));

        let mut secret_counter = spec;
        let mut secret_loop_step = step("cbnz", &["x2", "0x10"]);
        secret_loop_step.address = 0x20;
        let refusal = certify_relational_ct("arm", &[secret_loop_step], &secret_counter)
            .expect_err("secret loop counter");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::SecretDependentLoopBound { mnemonic, detail, .. }
                if mnemonic == "cbnz" && detail.contains("x2")
        ));

        secret_counter.classifications.push(
            AtomClassification::new(StateAtom::carry(), DataClass::Secret).expect("classification"),
        );
        let mut secret_flag_loop = step("b.eq", &["0x10"]);
        secret_flag_loop.address = 0x20;
        let refusal = certify_relational_ct("arm", &[secret_flag_loop], &secret_counter)
            .expect_err("secret loop flag");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::SecretDependentLoopBound { mnemonic, detail, .. }
                if mnemonic == "b.eq" && detail.contains("secret flags")
        ));
    }

    #[test]
    fn missing_named_latency_assumption_is_refused_and_present_one_renders() {
        let mut spec = spec();
        spec.latency =
            LatencyPolicy::new("test-policy", ["ldp", "mov", "mul"], Vec::<String>::new())
                .expect("latency")
                .require_assumption("mul")
                .expect("require assumption");
        let steps = vec![step("mul", &["x2", "x2", "x1"])];
        let refusal =
            certify_relational_ct("arm", &steps, &spec).expect_err("missing named assumption");
        assert!(matches!(
            refusal,
            RelationalCtRefusal::MissingLatencyAssumption { mnemonic, .. } if mnemonic == "mul"
        ));

        spec.latency = spec
            .latency
            .with_assumption(
                "mul",
                "caller asserts data-independent fixed latency on the target microarchitecture (DIT/DOITM-class policy); not proved from hardware",
            )
            .expect("named assumption");
        let certificate = certify_relational_ct("arm", &steps, &spec).expect("certificate");
        assert_eq!(certificate.latency_assumptions.len(), 1);
        assert_eq!(certificate.latency_assumptions[0].mnemonic, "mul");
        let rendered = certificate.render();
        assert!(rendered.contains("latency-assumption(mul)"));
        assert!(rendered.contains("not proved from hardware"));
        assert!(
            certificate
                .obligations
                .iter()
                .any(|obligation| obligation.class()
                    == RelationalCtObligationClass::FixedLatencyClass)
        );
        assert_eq!(
            certificate.fingerprint(),
            certify_relational_ct("arm", &steps, &spec)
                .expect("certificate")
                .fingerprint()
        );
    }

    #[test]
    fn certificate_is_deterministic_and_renders_discharges() {
        let mut spec = with_memory_obligations(spec());
        spec.classifications.push(
            AtomClassification::new(StateAtom::register("x3"), DataClass::Public)
                .expect("classification"),
        );
        let steps = vec![
            step("ldp", &["x2", "x3", "[x1]"]),
            step("mov", &["x2", "x1"]),
        ];
        // The ldp writes x2 (secret) and x3 (public); x1 is the public address.
        let first = certify_relational_ct("arm", &steps, &spec).expect("certificate");
        let second = certify_relational_ct("arm", &steps, &spec).expect("certificate");
        assert_eq!(first, second);
        assert_eq!(first.fingerprint(), second.fingerprint());
        assert_eq!(first.steps_checked, 2);
        assert!(first.render().contains("address-independence"));
        assert!(first
            .discharged
            .iter()
            .any(|discharge| discharge.class == RelationalCtObligationClass::AddressIndependence));
        assert!(first
            .discharged
            .iter()
            .any(|discharge| discharge.class
                == RelationalCtObligationClass::MemoryAccessIndependence));
    }
}
