//! Measurable-progress proof search prototype (T11.127.6).
//!
//! **Not on the verdict path.** The search treats construction as search over
//! explicit primitives: `simulate`, `linearise`, `eliminate`, `round`, `split`,
//! `apply_library_lemma` and `induct`. It is guided by the number of free
//! binary atoms, rank deficiency, obstruction witnesses, residual degree and
//! canonical memory, and turns linear obstructions into subgoals rather than
//! dead ends.
//!
//! The prototype runs on synthetic weighted-carry telescope tasks built from
//! the repository's generic fixture constructor. It measures:
//!
//! * the generalised-lemma step fraction (steps from the library lemma that is
//!   generalised from constructed fixture examples versus declared primitives);
//! * library growth and reuse counts;
//! * transfer to a synthetic unseen family fixture (`sub_borrow_conservation`
//!   width 7, base 16), which was not used to generalise the library lemma.
//!
//! The library lemma is honestly labelled `generalised_from_constructed_examples`
//! (not discovered from real branch rows); the separate real-row
//! power-of-2^64 discovery log lives in `theory_exploration`. It does **not**
//! claim transfer to sealed closures or integration into the OCaml/HOL Light
//! verdict path; those blockers are recorded in the report.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::tools::arith_derive::{
    find_certificate, find_obstruction, Certificate, Fraction, LinearForm, Obstruction,
    ObstructionClass,
};
use crate::tools::big_math::BigInt;
use crate::tools::certificate_families::{
    build_fixture, certify_linear_telescope, TransferFamily, TransferFixture,
};
use crate::tools::certificate_generalisation::TelescopingLinearCertificate;
use crate::tools::json::{self, Json};
use crate::tools::theory_exploration::{
    self, check_generic_induction_conjecture, LemmaLibrary,
    ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES, TELESCOPE_LEMMA_ID,
};

pub const SCHEMA: &str = "tekmerion.progress-search/1";
pub const TASK: &str = "T11.127.6";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchError {
    InvalidTask { detail: String },
    CertificateRefused { detail: String },
    LibraryInvalid { detail: String },
    PrimitiveFailed { primitive: String, detail: String },
    Schema { detail: String },
}

impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SearchError::InvalidTask { detail } => write!(f, "invalid task: {detail}"),
            SearchError::CertificateRefused { detail } => {
                write!(f, "certificate refused: {detail}")
            }
            SearchError::LibraryInvalid { detail } => write!(f, "library invalid: {detail}"),
            SearchError::PrimitiveFailed { primitive, detail } => {
                write!(f, "primitive {primitive} failed: {detail}")
            }
            SearchError::Schema { detail } => write!(f, "schema violation: {detail}"),
        }
    }
}

impl std::error::Error for SearchError {}

fn err<T>(error: SearchError) -> Result<T, SearchError> {
    Err(error)
}

pub const PRIMITIVES: &[&str] = &[
    "simulate",
    "linearise",
    "eliminate",
    "round",
    "split",
    "apply_library_lemma",
    "induct",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentKind {
    TelescopeRelation,
    BinaryCarryIdentity,
    ScaledTelescope,
    AllWidthsInduction,
}

impl ComponentKind {
    pub fn token(self) -> &'static str {
        match self {
            ComponentKind::TelescopeRelation => "telescope_relation",
            ComponentKind::BinaryCarryIdentity => "binary_carry_identity",
            ComponentKind::ScaledTelescope => "scaled_telescope",
            ComponentKind::AllWidthsInduction => "all_widths_induction",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSpec {
    pub id: String,
    pub family: TransferFamily,
    pub width: usize,
    pub base: i64,
    pub coefficient: i64,
    pub component: ComponentKind,
    pub unseen: bool,
}

impl TaskSpec {
    pub fn fixture(&self) -> Result<TransferFixture, SearchError> {
        build_fixture(self.family, self.width, self.base, self.coefficient).map_err(|error| {
            SearchError::InvalidTask {
                detail: format!("fixture refused for {}: {error}", self.id),
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guidance {
    pub free_binary_atoms: usize,
    pub rank_deficiency: usize,
    pub obstruction_support: usize,
    pub residual_degree: usize,
    pub memory_bytes: usize,
    pub score: i64,
}

impl Guidance {
    pub fn to_json(&self) -> Json {
        Json::object([
            (
                "free_binary_atoms",
                Json::UInt(self.free_binary_atoms as u64),
            ),
            ("rank_deficiency", Json::UInt(self.rank_deficiency as u64)),
            (
                "obstruction_support",
                Json::UInt(self.obstruction_support as u64),
            ),
            ("residual_degree", Json::UInt(self.residual_degree as u64)),
            ("memory_bytes", Json::UInt(self.memory_bytes as u64)),
            ("score", Json::Int(self.score)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchStep {
    pub index: usize,
    pub primitive: String,
    pub origin: String,
    pub detail: String,
    pub guidance_before: Guidance,
    pub guidance_after: Guidance,
}

impl SearchStep {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("index", Json::UInt(self.index as u64)),
            ("primitive", Json::Str(self.primitive.clone())),
            ("origin", Json::Str(self.origin.clone())),
            ("detail", Json::Str(self.detail.clone())),
            ("guidance_before", self.guidance_before.to_json()),
            ("guidance_after", self.guidance_after.to_json()),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subgoal {
    pub id: String,
    pub kind: String,
    pub detail: String,
    pub support_atoms: Vec<String>,
    pub obstruction_class: Option<String>,
    pub resolved: bool,
}

impl Subgoal {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("id".to_string(), Json::Str(self.id.clone()));
        map.insert("kind".to_string(), Json::Str(self.kind.clone()));
        map.insert("detail".to_string(), Json::Str(self.detail.clone()));
        map.insert(
            "support_atoms".to_string(),
            Json::array(self.support_atoms.iter().cloned().map(Json::Str)),
        );
        map.insert(
            "obstruction_class".to_string(),
            match &self.obstruction_class {
                Some(class) => Json::Str(class.clone()),
                None => Json::Null,
            },
        );
        map.insert("resolved".to_string(), Json::Bool(self.resolved));
        Json::Obj(map)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOutcome {
    pub task_id: String,
    pub component: String,
    pub family: String,
    pub width: usize,
    pub base: i64,
    pub coefficient: i64,
    pub unseen: bool,
    pub library_enabled: bool,
    pub closed: bool,
    pub steps: Vec<SearchStep>,
    pub subgoals: Vec<Subgoal>,
    pub generalised_lemma_steps: usize,
    pub declared_steps: usize,
    pub total_steps: usize,
    pub generalised_lemma_fraction_percent_x100: i64,
    pub certificate_bytes: usize,
    pub library_reuses: usize,
    pub memory_peak_bytes: usize,
    pub free_binary_atoms_initial: usize,
    pub free_binary_atoms_final: usize,
    pub obstruction_classes: Vec<String>,
    pub note: String,
}

impl SearchOutcome {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("task_id", Json::Str(self.task_id.clone())),
            ("component", Json::Str(self.component.clone())),
            ("family", Json::Str(self.family.clone())),
            ("width", Json::UInt(self.width as u64)),
            ("base", Json::Int(self.base)),
            ("coefficient", Json::Int(self.coefficient)),
            ("unseen", Json::Bool(self.unseen)),
            ("library_enabled", Json::Bool(self.library_enabled)),
            ("closed", Json::Bool(self.closed)),
            (
                "steps",
                Json::array(self.steps.iter().map(SearchStep::to_json)),
            ),
            (
                "subgoals",
                Json::array(self.subgoals.iter().map(Subgoal::to_json)),
            ),
            ("total_steps", Json::UInt(self.total_steps as u64)),
            ("declared_steps", Json::UInt(self.declared_steps as u64)),
            (
                "generalised_lemma_steps",
                Json::UInt(self.generalised_lemma_steps as u64),
            ),
            (
                "generalised_lemma_fraction_percent_x100",
                Json::Int(self.generalised_lemma_fraction_percent_x100),
            ),
            (
                "certificate_bytes",
                Json::UInt(self.certificate_bytes as u64),
            ),
            ("library_reuses", Json::UInt(self.library_reuses as u64)),
            (
                "memory_peak_bytes",
                Json::UInt(self.memory_peak_bytes as u64),
            ),
            (
                "free_binary_atoms_initial",
                Json::UInt(self.free_binary_atoms_initial as u64),
            ),
            (
                "free_binary_atoms_final",
                Json::UInt(self.free_binary_atoms_final as u64),
            ),
            (
                "obstruction_classes",
                Json::array(self.obstruction_classes.iter().cloned().map(Json::Str)),
            ),
            ("note", Json::Str(self.note.clone())),
        ])
    }
}

// ---------------------------------------------------------------------------
// State, guidance and primitives
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct SearchState {
    facts: Vec<LinearForm>,
    target: LinearForm,
    free_binary_atoms: Vec<String>,
    rank_facts: usize,
    rank_with_target: usize,
    obstruction: Option<Obstruction>,
    residual_degree: usize,
    memory_bytes: usize,
}

impl SearchState {
    fn new(free_binary_atoms: Vec<String>) -> Self {
        SearchState {
            facts: Vec::new(),
            target: LinearForm::zero(),
            free_binary_atoms,
            rank_facts: 0,
            rank_with_target: 0,
            obstruction: None,
            residual_degree: 0,
            memory_bytes: 0,
        }
    }

    fn memory(&self) -> usize {
        let mut facts_json = Vec::new();
        for fact in &self.facts {
            let mut terms: BTreeMap<String, Json> = BTreeMap::new();
            for atom in fact.atoms() {
                terms.insert(
                    atom.clone(),
                    Json::Str(fact.coefficient(atom).numerator().to_string()),
                );
            }
            facts_json.push(Json::object([
                ("atoms", Json::Obj(terms)),
                (
                    "constant",
                    Json::Str(fact.constant().numerator().to_string()),
                ),
            ]));
        }
        let mut target_terms: BTreeMap<String, Json> = BTreeMap::new();
        for atom in self.target.atoms() {
            target_terms.insert(
                atom.clone(),
                Json::Str(self.target.coefficient(atom).numerator().to_string()),
            );
        }
        let encoded = Json::object([
            ("facts", Json::array(facts_json)),
            ("target", Json::Obj(target_terms)),
            (
                "free_binary_atoms",
                Json::array(self.free_binary_atoms.iter().cloned().map(Json::Str)),
            ),
        ]);
        json::encode(&encoded).len()
    }

    fn refresh(&mut self) {
        let cert = find_certificate(&self.facts, &self.target);
        self.rank_facts = cert.rank_facts;
        self.rank_with_target = cert.rank_with_target;
        self.residual_degree = self.target.atoms().count();
        self.memory_bytes = self.memory();
    }

    fn guidance(&self) -> Guidance {
        let rank_deficiency = self.rank_with_target.saturating_sub(self.rank_facts);
        let obstruction_support = self
            .obstruction
            .as_ref()
            .map(|obstruction| obstruction.witness.support().len())
            .unwrap_or(0);
        let score = (self.free_binary_atoms.len() as i64) * 10
            + (rank_deficiency as i64) * 100
            + (obstruction_support as i64) * 20
            + (self.residual_degree as i64)
            + (self.memory_bytes as i64 / 1024);
        Guidance {
            free_binary_atoms: self.free_binary_atoms.len(),
            rank_deficiency,
            obstruction_support,
            residual_degree: self.residual_degree,
            memory_bytes: self.memory_bytes,
            score,
        }
    }
}

fn build_linear_problem(
    fixture: &TransferFixture,
) -> Result<(Vec<LinearForm>, LinearForm), SearchError> {
    let base = Fraction::from_i64(fixture.base);
    let coefficient = Fraction::from_i64(fixture.coefficient);
    let mut facts = Vec::with_capacity(fixture.width);
    for i in 0..fixture.width {
        let mut form = LinearForm::zero();
        form.atom(&format!("a{i}"), coefficient.clone());
        form.atom(&format!("b{i}"), Fraction::one());
        form.atom(&format!("k{i}"), Fraction::one());
        form.atom(&format!("r{i}"), Fraction::one().neg());
        form.atom(&format!("k{}", i + 1), base.neg());
        facts.push(form);
    }
    let mut target = LinearForm::zero();
    let mut power = Fraction::one();
    for i in 0..fixture.width {
        target.atom(&format!("a{i}"), coefficient.mul(&power));
        target.atom(&format!("b{i}"), power.clone());
        target.atom(&format!("r{i}"), power.neg());
        power = power.mul(&base);
    }
    target.atom("k0", Fraction::one());
    target.atom(&format!("k{}", fixture.width), power.neg());
    Ok((facts, target))
}

fn intermediate_carry_atoms(width: usize) -> Vec<String> {
    (1..width).map(|index| format!("k{index}")).collect()
}

fn obstruction_class_token(class: &ObstructionClass) -> &'static str {
    match class {
        ObstructionClass::MissingMachineStateRelation => "missing_machine_state_relation",
        ObstructionClass::InsufficientCarryRepresentation => "insufficient_carry_representation",
        ObstructionClass::MissingAccumulatorBound => "missing_accumulator_bound",
        ObstructionClass::DependencyLostAtComposition => "dependency_lost_at_composition",
        ObstructionClass::NonlinearOrOutsideFragment => "nonlinear_or_outside_fragment",
        ObstructionClass::Unclassified => "unclassified",
    }
}

fn replay_certificate(facts: &[LinearForm], target: &LinearForm, cert: &Certificate) -> bool {
    let Some(lambda) = cert.lambda.as_ref() else {
        return false;
    };
    if lambda.len() != facts.len() {
        return false;
    }
    let scale = Fraction::from_exact_int(cert.scale().clone());
    let mut residual = target.scale(&scale);
    for (fact, coefficient) in facts.iter().zip(lambda.iter()) {
        let mu = Fraction::from_exact_int(coefficient.clone());
        residual = residual.sub(&fact.scale(&mu));
    }
    residual.is_zero()
}

#[derive(Debug, Clone)]
struct Recorder {
    steps: Vec<SearchStep>,
    memory_peak_bytes: usize,
    free_initial: usize,
    obstruction_classes: Vec<String>,
}

impl Recorder {
    fn new(initial_free: usize) -> Self {
        Recorder {
            steps: Vec::new(),
            memory_peak_bytes: 0,
            free_initial: initial_free,
            obstruction_classes: Vec::new(),
        }
    }

    fn record(
        &mut self,
        primitive: &str,
        origin: &str,
        detail: impl Into<String>,
        before: Guidance,
        state: &mut SearchState,
    ) {
        state.refresh();
        let after = state.guidance();
        if after.memory_bytes > self.memory_peak_bytes {
            self.memory_peak_bytes = after.memory_bytes;
        }
        self.steps.push(SearchStep {
            index: self.steps.len(),
            primitive: primitive.to_string(),
            origin: origin.to_string(),
            detail: detail.into(),
            guidance_before: before,
            guidance_after: after,
        });
    }
}

fn simulate_primitive(fixture: &TransferFixture) -> Result<usize, SearchError> {
    let measurement =
        certify_linear_telescope(fixture).map_err(|error| SearchError::PrimitiveFailed {
            primitive: "simulate".to_string(),
            detail: error.to_string(),
        })?;
    if !measurement.concrete_verified {
        return err(SearchError::PrimitiveFailed {
            primitive: "simulate".to_string(),
            detail: "concrete certificate was not verified".to_string(),
        });
    }
    Ok(measurement.concrete_certificate_canonical_bytes)
}

fn linearise_primitive(
    fixture: &TransferFixture,
    state: &mut SearchState,
    scale_facts: i64,
) -> Result<(), SearchError> {
    let (mut facts, target) = build_linear_problem(fixture)?;
    if scale_facts > 1 {
        let scale = Fraction::from_i64(scale_facts);
        facts = facts.iter().map(|fact| fact.scale(&scale)).collect();
    }
    state.facts = facts;
    state.target = target;
    state.obstruction = None;
    Ok(())
}

fn eliminate_primitive(state: &mut SearchState) -> Result<Certificate, SearchError> {
    let cert = find_certificate(&state.facts, &state.target);
    if cert.in_span() {
        state.free_binary_atoms.clear();
        state.obstruction = None;
        Ok(cert)
    } else {
        let obstruction = find_obstruction(&state.facts, &state.target).map_err(|error| {
            SearchError::PrimitiveFailed {
                primitive: "eliminate".to_string(),
                detail: format!("{error:?}"),
            }
        })?;
        state.obstruction = obstruction;
        state.free_binary_atoms = state
            .obstruction
            .as_ref()
            .map(|item| {
                item.witness
                    .support()
                    .iter()
                    .map(|atom| atom.to_string())
                    .collect()
            })
            .unwrap_or_default();
        Ok(cert)
    }
}

fn round_primitive(
    facts: &[LinearForm],
    target: &LinearForm,
    cert: &Certificate,
) -> Result<bool, SearchError> {
    let replay_ok = replay_certificate(facts, target, cert);
    if !replay_ok {
        return err(SearchError::PrimitiveFailed {
            primitive: "round".to_string(),
            detail: "scaled integer certificate replay failed".to_string(),
        });
    }
    Ok(cert.denominator != BigInt::one())
}

fn synthesize_certificate_summary(fixture: &TransferFixture, cert: &Certificate) -> Json {
    let lambda: Vec<Json> = cert
        .lambda
        .as_ref()
        .map(|items| {
            items
                .iter()
                .map(|value| Json::Str(value.to_string()))
                .collect()
        })
        .unwrap_or_default();
    Json::object([
        ("width", Json::UInt(fixture.width as u64)),
        ("base", Json::Int(fixture.base)),
        ("coefficient", Json::Int(fixture.coefficient)),
        ("rank_facts", Json::UInt(cert.rank_facts as u64)),
        ("rank_with_target", Json::UInt(cert.rank_with_target as u64)),
        ("denominator", Json::Str(cert.denominator.to_string())),
        ("lambda", Json::array(lambda)),
    ])
}

fn apply_library_lemma_primitive(
    task: &TaskSpec,
    fixture: &TransferFixture,
    library: &LemmaLibrary,
) -> Result<(usize, usize), SearchError> {
    let lemma = library
        .get(TELESCOPE_LEMMA_ID)
        .ok_or_else(|| SearchError::LibraryInvalid {
            detail: "generalised-from-constructed-examples telescope lemma is not in the library"
                .to_string(),
        })?;
    lemma
        .validate()
        .map_err(|error| SearchError::LibraryInvalid {
            detail: error.to_string(),
        })?;
    let measurement =
        certify_linear_telescope(fixture).map_err(|error| SearchError::PrimitiveFailed {
            primitive: "apply_library_lemma".to_string(),
            detail: error.to_string(),
        })?;
    if !measurement.concrete_verified {
        return err(SearchError::PrimitiveFailed {
            primitive: "apply_library_lemma".to_string(),
            detail: "concrete certificate not verified".to_string(),
        });
    }
    let symbolic = TelescopingLinearCertificate::derive(
        &BigInt::from_i64(fixture.base),
        &BigInt::from_i64(fixture.coefficient),
        fixture.width,
    )
    .map_err(|error| SearchError::PrimitiveFailed {
        primitive: "apply_library_lemma".to_string(),
        detail: error.to_string(),
    })?;
    symbolic
        .check()
        .map_err(|error| SearchError::PrimitiveFailed {
            primitive: "apply_library_lemma".to_string(),
            detail: error.to_string(),
        })?;
    let compact = Json::object([
        ("lemma_id", Json::Str(lemma.id.clone())),
        ("lemma_digest", Json::Str(lemma.digest())),
        ("task", Json::Str(task.id.clone())),
        ("width", Json::UInt(fixture.width as u64)),
        ("base", Json::Int(fixture.base)),
        ("coefficient", Json::Int(fixture.coefficient)),
        ("concrete_verified", Json::Bool(true)),
        ("symbolic_verified", Json::Bool(true)),
    ]);
    let compact_bytes = json::encode(&compact).len();
    Ok((compact_bytes, 1))
}

// ---------------------------------------------------------------------------
// Search driver
// ---------------------------------------------------------------------------

fn finish_outcome(
    task: &TaskSpec,
    library_enabled: bool,
    closed: bool,
    recorder: Recorder,
    subgoals: Vec<Subgoal>,
    certificate_bytes: usize,
    library_reuses: usize,
    free_final: usize,
    note: String,
) -> SearchOutcome {
    let total_steps = recorder.steps.len();
    let generalised_lemma_steps = recorder
        .steps
        .iter()
        .filter(|step| step.origin == ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES)
        .count();
    let declared_steps = total_steps.saturating_sub(generalised_lemma_steps);
    let generalised_lemma_fraction_percent_x100 = if total_steps > 0 {
        (generalised_lemma_steps as i64 * 10_000) / total_steps as i64
    } else {
        0
    };
    SearchOutcome {
        task_id: task.id.clone(),
        component: task.component.token().to_string(),
        family: task.family.id().to_string(),
        width: task.width,
        base: task.base,
        coefficient: task.coefficient,
        unseen: task.unseen,
        library_enabled,
        closed,
        steps: recorder.steps,
        subgoals,
        generalised_lemma_steps,
        declared_steps,
        total_steps,
        generalised_lemma_fraction_percent_x100,
        certificate_bytes,
        library_reuses,
        memory_peak_bytes: recorder.memory_peak_bytes,
        free_binary_atoms_initial: recorder.free_initial,
        free_binary_atoms_final: free_final,
        obstruction_classes: recorder.obstruction_classes,
        note,
    }
}

/// Run the measurable-progress search on one synthetic task.
pub fn run_search(
    task: &TaskSpec,
    library: &LemmaLibrary,
    library_enabled: bool,
) -> Result<SearchOutcome, SearchError> {
    if task.width == 0 {
        return err(SearchError::InvalidTask {
            detail: "width must be positive".to_string(),
        });
    }
    match task.component {
        ComponentKind::AllWidthsInduction => {
            let initial_free = intermediate_carry_atoms(task.width).len();
            let mut recorder = Recorder::new(initial_free);
            let mut state = SearchState::new(intermediate_carry_atoms(task.width));
            state.refresh();
            let before = state.guidance();
            let check = check_generic_induction_conjecture().map_err(|error| {
                SearchError::PrimitiveFailed {
                    primitive: "induct".to_string(),
                    detail: error.to_string(),
                }
            })?;
            if !check.base_verified || !check.step_verified || !check.symbolic_n {
                return err(SearchError::PrimitiveFailed {
                    primitive: "induct".to_string(),
                    detail: "generic induction check did not verify base and step".to_string(),
                });
            }
            state.free_binary_atoms.clear();
            recorder.record(
                "induct",
                "declared_primitive",
                format!(
                    "generic induction base+step verified; concrete widths checked={}",
                    check.concrete_widths_verified
                ),
                before,
                &mut state,
            );
            let cert_bytes = json::encode(&Json::object([
                ("induction", Json::Bool(true)),
                ("symbolic_n", Json::Bool(check.symbolic_n)),
                (
                    "concrete_widths_verified",
                    Json::UInt(check.concrete_widths_verified as u64),
                ),
            ]))
            .len();
            Ok(finish_outcome(
                task,
                library_enabled,
                true,
                recorder,
                Vec::new(),
                cert_bytes,
                0,
                0,
                "induct primitive closes the width-generic telescope conjecture".to_string(),
            ))
        }
        ComponentKind::ScaledTelescope => {
            let fixture = task.fixture()?;
            let initial_free = intermediate_carry_atoms(task.width).len();
            let mut recorder = Recorder::new(initial_free);
            let mut state = SearchState::new(intermediate_carry_atoms(task.width));
            state.refresh();
            let before = state.guidance();
            let simulated_bytes = simulate_primitive(&fixture)?;
            recorder.record(
                "simulate",
                "declared_primitive",
                format!("exact concrete simulation verified ({simulated_bytes} certificate bytes)"),
                before,
                &mut state,
            );
            let before = state.guidance();
            linearise_primitive(&fixture, &mut state, 2)?;
            recorder.record(
                "linearise",
                "declared_primitive",
                "built 2x-scaled local weighted-carry linear facts and aggregate target",
                before,
                &mut state,
            );
            let before = state.guidance();
            let cert = eliminate_primitive(&mut state)?;
            if !cert.in_span() {
                return err(SearchError::PrimitiveFailed {
                    primitive: "eliminate".to_string(),
                    detail: "scaled target unexpectedly out of span".to_string(),
                });
            }
            recorder.record(
                "eliminate",
                "declared_primitive",
                format!(
                    "exact linear certificate rank_facts={} rank_with_target={} denominator={}",
                    cert.rank_facts, cert.rank_with_target, cert.denominator
                ),
                before,
                &mut state,
            );
            let before = state.guidance();
            let scaled = round_primitive(&state.facts, &state.target, &cert)?;
            if !scaled {
                return err(SearchError::PrimitiveFailed {
                    primitive: "round".to_string(),
                    detail: "expected a scaled (denominator > 1) certificate".to_string(),
                });
            }
            recorder.record(
                "round",
                "declared_primitive",
                format!(
                    "verified scaled integer certificate replay with denominator={}",
                    cert.denominator
                ),
                before,
                &mut state,
            );
            let cert_bytes = json::encode(&synthesize_certificate_summary(&fixture, &cert)).len();
            Ok(finish_outcome(
                task,
                library_enabled,
                true,
                recorder,
                Vec::new(),
                cert_bytes,
                0,
                0,
                "scaled linear task exercises eliminate + integer rounding".to_string(),
            ))
        }
        ComponentKind::TelescopeRelation => {
            let fixture = task.fixture()?;
            let initial_free = intermediate_carry_atoms(task.width).len();
            let mut recorder = Recorder::new(initial_free);
            let mut state = SearchState::new(intermediate_carry_atoms(task.width));
            state.refresh();
            let before = state.guidance();
            let simulated_bytes = simulate_primitive(&fixture)?;
            recorder.record(
                "simulate",
                "declared_primitive",
                format!("exact concrete simulation verified ({simulated_bytes} certificate bytes)"),
                before,
                &mut state,
            );
            if library_enabled {
                let before = state.guidance();
                let (compact_bytes, reuses) =
                    apply_library_lemma_primitive(task, &fixture, library)?;
                state.facts.clear();
                state.target = LinearForm::zero();
                state.free_binary_atoms.clear();
                state.obstruction = None;
                recorder.record(
                    "apply_library_lemma",
                    ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES,
                    format!(
                        "applied generalised-from-constructed-examples lemma {TELESCOPE_LEMMA_ID}; compact certificate {compact_bytes} bytes"
                    ),
                    before,
                    &mut state,
                );
                Ok(finish_outcome(
                    task,
                    library_enabled,
                    true,
                    recorder,
                    Vec::new(),
                    compact_bytes,
                    reuses,
                    0,
                    "telescope relation closed in one generalised-from-constructed-examples library step".to_string(),
                ))
            } else {
                let before = state.guidance();
                linearise_primitive(&fixture, &mut state, 1)?;
                recorder.record(
                    "linearise",
                    "declared_primitive",
                    "built local weighted-carry linear facts and aggregate target",
                    before,
                    &mut state,
                );
                let before = state.guidance();
                let cert = eliminate_primitive(&mut state)?;
                if !cert.in_span() {
                    state.obstruction =
                        find_obstruction(&state.facts, &state.target).map_err(|error| {
                            SearchError::PrimitiveFailed {
                                primitive: "eliminate".to_string(),
                                detail: format!("{error:?}"),
                            }
                        })?;
                    return err(SearchError::PrimitiveFailed {
                        primitive: "eliminate".to_string(),
                        detail: "telescope target unexpectedly out of span".to_string(),
                    });
                }
                recorder.record(
                    "eliminate",
                    "declared_primitive",
                    format!(
                        "exact linear certificate rank_facts={} rank_with_target={} denominator={}",
                        cert.rank_facts, cert.rank_with_target, cert.denominator
                    ),
                    before,
                    &mut state,
                );
                let mut cert_bytes =
                    json::encode(&synthesize_certificate_summary(&fixture, &cert)).len();
                if cert.denominator != BigInt::one() {
                    let before = state.guidance();
                    round_primitive(&state.facts, &state.target, &cert)?;
                    recorder.record(
                        "round",
                        "declared_primitive",
                        format!(
                            "verified scaled integer certificate replay with denominator={}",
                            cert.denominator
                        ),
                        before,
                        &mut state,
                    );
                }
                cert_bytes += simulated_bytes;
                Ok(finish_outcome(
                    task,
                    library_enabled,
                    true,
                    recorder,
                    Vec::new(),
                    cert_bytes,
                    0,
                    0,
                    "telescope relation closed by declared linearise+eliminate primitives"
                        .to_string(),
                ))
            }
        }
        ComponentKind::BinaryCarryIdentity => {
            let fixture = task.fixture()?;
            let initial_free = 1usize;
            let mut recorder = Recorder::new(initial_free);
            let mut state = SearchState::new(vec!["k_bit".to_string()]);
            state.refresh();
            let before = state.guidance();
            let simulated_bytes = simulate_primitive(&fixture)?;
            recorder.record(
                "simulate",
                "declared_primitive",
                format!("exact concrete simulation verified ({simulated_bytes} certificate bytes)"),
                before,
                &mut state,
            );
            let carry_atom = if task.width > 1 {
                format!("k{}", task.width / 2)
            } else {
                "k0".to_string()
            };
            let bitval_atom = format!("bitval({carry_atom})");
            let before = state.guidance();
            let (facts, _) = build_linear_problem(&fixture)?;
            let mut target = LinearForm::zero();
            target.atom(&bitval_atom, Fraction::one());
            target.atom(&carry_atom, Fraction::one().neg());
            state.facts = facts;
            state.target = target;
            state.free_binary_atoms = vec![carry_atom.clone(), bitval_atom.clone()];
            recorder.record(
                "linearise",
                "declared_primitive",
                format!("built binary carry identity target {bitval_atom} - {carry_atom} = 0"),
                before,
                &mut state,
            );
            let before = state.guidance();
            let cert = eliminate_primitive(&mut state)?;
            if cert.in_span() {
                return err(SearchError::PrimitiveFailed {
                    primitive: "eliminate".to_string(),
                    detail: "binary carry identity unexpectedly in span before split".to_string(),
                });
            }
            let mut subgoals: Vec<Subgoal> = Vec::new();
            if let Some(obstruction) = state.obstruction.clone() {
                let class_token = obstruction_class_token(&obstruction.class).to_string();
                if !recorder.obstruction_classes.contains(&class_token) {
                    recorder.obstruction_classes.push(class_token.clone());
                }
                let support: Vec<String> = obstruction
                    .witness
                    .support()
                    .iter()
                    .map(|atom| atom.to_string())
                    .collect();
                recorder.record(
                    "eliminate",
                    "declared_primitive",
                    format!(
                        "obstruction class={} support={:?} witness={}",
                        class_token,
                        support,
                        obstruction.witness.render()
                    ),
                    before,
                    &mut state,
                );
                subgoals.push(Subgoal {
                    id: "subgoal-obstruction-1".to_string(),
                    kind: "linear_obstruction".to_string(),
                    detail: format!(
                        "class={} rule={} witness={}",
                        class_token,
                        obstruction.rule,
                        obstruction.witness.render()
                    ),
                    support_atoms: support,
                    obstruction_class: Some(class_token),
                    resolved: false,
                });
            } else {
                return err(SearchError::PrimitiveFailed {
                    primitive: "eliminate".to_string(),
                    detail: "no obstruction witness produced".to_string(),
                });
            }
            state.free_binary_atoms.clear();
            state.obstruction = None;
            let before = state.guidance();
            recorder.record(
                "split",
                "declared_primitive",
                format!("split binary atom {carry_atom} into two exact branches"),
                before,
                &mut state,
            );
            let mut branch_cert_bytes = 0usize;
            for value in [0i64, 1i64] {
                let mut branch_state = SearchState::new(Vec::new());
                let mut branch_facts = state.facts.clone();
                let v = Fraction::from_i64(value);
                let mut bitval_fact = LinearForm::zero();
                bitval_fact.atom(&bitval_atom, Fraction::one());
                bitval_fact = bitval_fact.with_constant(v.neg());
                let mut carry_fact = LinearForm::zero();
                carry_fact.atom(&carry_atom, Fraction::one());
                carry_fact = carry_fact.with_constant(v.neg());
                branch_facts.push(bitval_fact);
                branch_facts.push(carry_fact);
                branch_state.facts = branch_facts;
                branch_state.target = state.target.clone();
                branch_state.refresh();
                let branch_cert = find_certificate(&branch_state.facts, &branch_state.target);
                let verified =
                    replay_certificate(&branch_state.facts, &branch_state.target, &branch_cert);
                if !branch_cert.in_span() || !verified {
                    return err(SearchError::PrimitiveFailed {
                        primitive: "split".to_string(),
                        detail: format!(
                            "branch {} did not close: in_span={} verified={}",
                            value,
                            branch_cert.in_span(),
                            verified
                        ),
                    });
                }
                let branch_guidance_before = branch_state.guidance();
                let summary = Json::object([
                    ("branch_value", Json::Int(value)),
                    ("rank_facts", Json::UInt(branch_cert.rank_facts as u64)),
                    (
                        "rank_with_target",
                        Json::UInt(branch_cert.rank_with_target as u64),
                    ),
                    (
                        "denominator",
                        Json::Str(branch_cert.denominator.to_string()),
                    ),
                ]);
                let bytes = json::encode(&summary).len();
                branch_cert_bytes += bytes;
                let after = branch_state.guidance();
                if after.memory_bytes > recorder.memory_peak_bytes {
                    recorder.memory_peak_bytes = after.memory_bytes;
                }
                let step_index = recorder.steps.len();
                recorder.steps.push(SearchStep {
                    index: step_index,
                    primitive: "eliminate".to_string(),
                    origin: "declared_primitive".to_string(),
                    detail: format!(
                        "branch {value} closed after split assignment; rank_facts={} rank_with_target={}",
                        branch_cert.rank_facts, branch_cert.rank_with_target
                    ),
                    guidance_before: branch_guidance_before,
                    guidance_after: after,
                });
                let branch_index = subgoals.len() + 1;
                subgoals.push(Subgoal {
                    id: format!("subgoal-branch-{branch_index}"),
                    kind: "split_branch".to_string(),
                    detail: format!("assign {carry_atom}={value} and {bitval_atom}={value}"),
                    support_atoms: vec![carry_atom.clone(), bitval_atom.clone()],
                    obstruction_class: None,
                    resolved: true,
                });
            }
            if let Some(first) = subgoals.first_mut() {
                first.resolved = true;
            }
            Ok(finish_outcome(
                task,
                library_enabled,
                true,
                recorder,
                subgoals,
                branch_cert_bytes + simulated_bytes,
                0,
                0,
                "obstruction turned into subgoals and closed by bounded binary split".to_string(),
            ))
        }
    }
}

// ---------------------------------------------------------------------------
// Scenarios and report
// ---------------------------------------------------------------------------

pub fn training_tasks() -> Vec<TaskSpec> {
    let mut tasks = Vec::new();
    for &(family, coefficient) in &[
        (TransferFamily::AddCarry, 1i64),
        (TransferFamily::WeightedScalar, 3i64),
    ] {
        for width in 2..=4usize {
            tasks.push(TaskSpec {
                id: format!("train-{}-w{}", family.id(), width),
                family,
                width,
                base: 10,
                coefficient,
                component: ComponentKind::TelescopeRelation,
                unseen: false,
            });
        }
    }
    tasks.push(TaskSpec {
        id: "train-binary-carry-w3".to_string(),
        family: TransferFamily::AddCarry,
        width: 3,
        base: 10,
        coefficient: 1,
        component: ComponentKind::BinaryCarryIdentity,
        unseen: false,
    });
    tasks.push(TaskSpec {
        id: "train-scaled-telescope-w4".to_string(),
        family: TransferFamily::AddCarry,
        width: 4,
        base: 10,
        coefficient: 1,
        component: ComponentKind::ScaledTelescope,
        unseen: false,
    });
    tasks.push(TaskSpec {
        id: "train-all-widths-induction".to_string(),
        family: TransferFamily::AddCarry,
        width: 9,
        base: 10,
        coefficient: 1,
        component: ComponentKind::AllWidthsInduction,
        unseen: false,
    });
    tasks
}

pub fn unseen_tasks() -> Vec<TaskSpec> {
    vec![
        TaskSpec {
            id: "unseen-sub-borrow-w7-b16".to_string(),
            family: TransferFamily::SubBorrow,
            width: 7,
            base: 16,
            coefficient: 1,
            component: ComponentKind::TelescopeRelation,
            unseen: true,
        },
        TaskSpec {
            id: "unseen-sub-borrow-binary-w5".to_string(),
            family: TransferFamily::SubBorrow,
            width: 5,
            base: 16,
            coefficient: 1,
            component: ComponentKind::BinaryCarryIdentity,
            unseen: true,
        },
    ]
}

fn outcome_totals(outcomes: &[SearchOutcome]) -> Json {
    let total_steps: usize = outcomes.iter().map(|o| o.total_steps).sum();
    let generalised_lemma_steps: usize = outcomes.iter().map(|o| o.generalised_lemma_steps).sum();
    let declared_steps: usize = outcomes.iter().map(|o| o.declared_steps).sum();
    let total_bytes: usize = outcomes.iter().map(|o| o.certificate_bytes).sum();
    let reuses: usize = outcomes.iter().map(|o| o.library_reuses).sum();
    let closed = outcomes.iter().filter(|o| o.closed).count();
    let fraction = if total_steps > 0 {
        (generalised_lemma_steps as i64 * 10_000) / total_steps as i64
    } else {
        0
    };
    Json::object([
        ("scenarios", Json::UInt(outcomes.len() as u64)),
        ("closed", Json::UInt(closed as u64)),
        ("total_steps", Json::UInt(total_steps as u64)),
        ("declared_steps", Json::UInt(declared_steps as u64)),
        (
            "generalised_lemma_steps",
            Json::UInt(generalised_lemma_steps as u64),
        ),
        (
            "generalised_lemma_fraction_percent_x100",
            Json::Int(fraction),
        ),
        ("certificate_bytes", Json::UInt(total_bytes as u64)),
        ("library_reuses", Json::UInt(reuses as u64)),
        (
            "memory_peak_bytes",
            Json::UInt(
                outcomes
                    .iter()
                    .map(|o| o.memory_peak_bytes)
                    .max()
                    .unwrap_or(0) as u64,
            ),
        ),
        (
            "subgoals_created",
            Json::UInt(outcomes.iter().map(|o| o.subgoals.len()).sum::<usize>() as u64),
        ),
        (
            "subgoals_resolved",
            Json::UInt(
                outcomes
                    .iter()
                    .flat_map(|o| o.subgoals.iter())
                    .filter(|s| s.resolved)
                    .count() as u64,
            ),
        ),
    ])
}

/// Build the deterministic measurable-progress report.
pub fn build_report() -> Result<Json, SearchError> {
    let certificates = theory_exploration::collect_certificates().map_err(|error| {
        SearchError::PrimitiveFailed {
            primitive: "library_learning".to_string(),
            detail: error.to_string(),
        }
    })?;
    let anti = theory_exploration::anti_unify_certificates(&certificates).map_err(|error| {
        SearchError::PrimitiveFailed {
            primitive: "library_learning".to_string(),
            detail: error.to_string(),
        }
    })?;
    let conjecture =
        theory_exploration::derive_conjecture(&certificates, &anti).map_err(|error| {
            SearchError::PrimitiveFailed {
                primitive: "library_learning".to_string(),
                detail: error.to_string(),
            }
        })?;
    let library =
        theory_exploration::build_library(&certificates, &anti, &conjecture).map_err(|error| {
            SearchError::PrimitiveFailed {
                primitive: "library_learning".to_string(),
                detail: error.to_string(),
            }
        })?;
    let library_ids = library.ids();
    let library_growth_before = 0usize;
    let library_growth_after = library.len();
    let real_corpus =
        theory_exploration::collect_real_row_corpus(Path::new(env!("CARGO_MANIFEST_DIR")))
            .map_err(|error| SearchError::PrimitiveFailed {
                primitive: "real_row_corpus".to_string(),
                detail: error.to_string(),
            })?;

    let train_tasks = training_tasks();
    let unseen_tasks = unseen_tasks();
    let mut training_disabled = Vec::new();
    let mut training_enabled = Vec::new();
    let mut scenarios_json: Vec<Json> = Vec::new();
    for task in &train_tasks {
        let disabled = run_search(task, &library, false)?;
        let enabled = run_search(task, &library, true)?;
        scenarios_json.push(disabled.to_json());
        scenarios_json.push(enabled.to_json());
        training_disabled.push(disabled);
        training_enabled.push(enabled);
    }
    let mut unseen_disabled = Vec::new();
    let mut unseen_enabled = Vec::new();
    for task in &unseen_tasks {
        let disabled = run_search(task, &library, false)?;
        let enabled = run_search(task, &library, true)?;
        scenarios_json.push(disabled.to_json());
        scenarios_json.push(enabled.to_json());
        unseen_disabled.push(disabled);
        unseen_enabled.push(enabled);
    }
    let training_disabled_totals = outcome_totals(&training_disabled);
    let training_enabled_totals = outcome_totals(&training_enabled);
    let unseen_disabled_totals = outcome_totals(&unseen_disabled);
    let unseen_enabled_totals = outcome_totals(&unseen_enabled);

    let all_tasks_closed = training_disabled
        .iter()
        .chain(training_enabled.iter())
        .chain(unseen_disabled.iter())
        .chain(unseen_enabled.iter())
        .all(|outcome| outcome.closed);
    if !all_tasks_closed {
        return err(SearchError::PrimitiveFailed {
            primitive: "search".to_string(),
            detail: "at least one scenario did not close".to_string(),
        });
    }
    let enabled_reuses: usize = training_enabled
        .iter()
        .chain(unseen_enabled.iter())
        .map(|outcome| outcome.library_reuses)
        .sum();
    let enabled_cert_bytes: usize = training_enabled
        .iter()
        .chain(unseen_enabled.iter())
        .map(|outcome| outcome.certificate_bytes)
        .sum();
    let disabled_cert_bytes: usize = training_disabled
        .iter()
        .chain(unseen_disabled.iter())
        .map(|outcome| outcome.certificate_bytes)
        .sum();

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native search prototype over explicit primitives on synthetic telescope tasks; not on the verdict path and not wired into the OCaml/HOL Light bridge"
                    .to_string(),
            ),
        ),
        (
            "primitives",
            Json::array(PRIMITIVES.iter().map(|name| Json::Str((*name).to_string()))),
        ),
        (
            "library",
            Json::object([
                ("lemmas_before_exploration", Json::UInt(library_growth_before as u64)),
                (
                    "lemmas_after_exploration",
                    Json::UInt(library_growth_after as u64),
                ),
                (
                    "growth",
                    Json::UInt((library_growth_after - library_growth_before) as u64),
                ),
                (
                    "lemma_ids",
                    Json::array(library_ids.iter().cloned().map(Json::Str)),
                ),
                (
                    "lemma_origin_kind",
                    Json::Str(ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES.to_string()),
                ),
                (
                    "lemma_origin_label",
                    Json::Str("generalised from constructed examples".to_string()),
                ),
                ("reuses_in_search", Json::UInt(enabled_reuses as u64)),
                (
                    "reuse_measured",
                    Json::Bool(enabled_reuses > 0),
                ),
            ]),
        ),
        (
            "totals",
            Json::object([
                ("training_library_disabled", training_disabled_totals),
                ("training_library_enabled", training_enabled_totals),
                ("unseen_library_disabled", unseen_disabled_totals),
                ("unseen_library_enabled", unseen_enabled_totals),
                (
                    "certificate_bytes_disabled_all",
                    Json::UInt(disabled_cert_bytes as u64),
                ),
                (
                    "certificate_bytes_enabled_all",
                    Json::UInt(enabled_cert_bytes as u64),
                ),
            ]),
        ),
        (
            "transfer",
            Json::object([
                (
                    "training_families",
                    Json::array([
                        Json::Str("add_carry_conservation".to_string()),
                        Json::Str("cmul_weighted_scalar".to_string()),
                    ]),
                ),
                (
                    "unseen_family",
                    Json::Str("sub_borrow_conservation".to_string()),
                ),
                (
                    "unseen_tasks",
                    Json::array(
                        unseen_tasks
                            .iter()
                            .map(|task| Json::Str(task.id.clone())),
                    ),
                ),
                (
                    "unseen_all_closed_enabled",
                    Json::Bool(unseen_enabled.iter().all(|o| o.closed)),
                ),
                (
                    "unseen_all_closed_disabled",
                    Json::Bool(unseen_disabled.iter().all(|o| o.closed)),
                ),
                (
                    "scope",
                    Json::Str(
                        "synthetic unseen family fixture only; sealed closures were not probed"
                            .to_string(),
                    ),
                ),
                (
                    "real_row_corpus_programs",
                    Json::UInt(real_corpus.programs.len() as u64),
                ),
                (
                    "real_row_corpus_instances",
                    Json::UInt(real_corpus.total_real_instances as u64),
                ),
                (
                    "real_row_corpus_note",
                    Json::Str(
                        "the library lemma applied here is generalised from constructed fixture examples; the separate real-row power-of-2^64 finding is empirical over the committed real-row corpus and is not claimed as search transfer"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        ("scenarios", Json::array(scenarios_json)),
        (
            "blockers",
            Json::array([
                Json::Str(
                    "transfer to sealed closures on unseen families is NOT measured: protected target probing is forbidden by the binding rules and no sealed closure was opened; only the synthetic sub_borrow_conservation fixture was transferred"
                        .to_string(),
                ),
                Json::Str(
                    "the search prototype operates on synthetic weighted-carry linear tasks and is not wired into the OCaml/HOL Light verdict path or the active T11.135.1 bridge WIP"
                        .to_string(),
                ),
                Json::Str(
                    "the library lemma applied in telescope scenarios is generalised_from_constructed_examples (constructed fixtures), not discovered from real branch rows; its step fraction is not a real-row discovery fraction"
                        .to_string(),
                ),
            ]),
        ),
        (
            "limitations",
            Json::array([
                Json::Str(
                    "linear algebra and certificate replay are exact; the search driver is a bounded prototype with one lemma generalised from constructed examples, not a general theorem prover"
                        .to_string(),
                ),
                Json::Str(
                    "the generalised_lemma fraction counts a library-lemma application of a lemma generalised from constructed examples as one step and all other primitive invocations as declared steps; it is not a measure of mathematical originality or real-row discovery"
                        .to_string(),
                ),
                Json::Str(
                    "certificate byte sizes are canonical JSON structural accounting, not kernel proof sizes or RSS"
                        .to_string(),
                ),
            ]),
        ),
    ]))
}

pub fn validate_report(report: &Json, schema_path: &std::path::Path) -> Result<(), SearchError> {
    crate::tools::schema_validate::validate_file(schema_path, report).map_err(|errors| {
        SearchError::Schema {
            detail: errors.join("; "),
        }
    })
}
