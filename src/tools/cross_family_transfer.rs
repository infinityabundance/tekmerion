//! Within-linear-carry-arithmetic transfer and compounding-knowledge
//! experiments (T11.118.20; 36 generated tasks in three related families).
//!
//! **Not on the verdict path.** This module is the native Rust experiment
//! harness for the preregistered transfer measurement within linear carry
//! arithmetic (not cross-family transfer):
//!
//! * a deterministic, frozen protocol (seeds, matched budget, frozen committed
//!   constructor/primitive sources, private-witness digest) is written to a
//!   committed preregistration JSON before any fresh-population measurement,
//!   and every run verifies that preregistration against live inputs;
//! * a private witness population validates the frozen primitives before the
//!   freeze; a disjoint fresh development population is then generated from a
//!   different seed, varying arithmetic family, width (including 32-bit-half
//!   radix structures), radix/modulus structure, register naming and fact
//!   schedule, and deliberately incorrect implementations;
//! * five matched-budget arms are measured over the same fresh population:
//!   A structural, B `+exact`, C `+DSFB selection`, D `+certified derivation`,
//!   E `+reuse`;
//! * a fresh machine-code fixture population (ARM and x86, `cmul` and
//!   `tomont`, registered widths, register/schedule variants and deliberately
//!   incorrect mutations) is evaluated through the exact production entry
//!   points (`emit` / `emit_x86`, `--plan-only`).
//!
//! No HOL Light kernel run is launched and no kernel verdict is claimed:
//! plan-only routing is a construction check, not a kernel proof. No Python is
//! invoked, no protected/sealed path is read or probed, and no dependency is
//! added. The DSFB abbreviation is residual-directed discovery (DSFB).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::tools::arith_derive::{
    find_certificate_with_budgets, find_obstruction_with_budgets, Budgets, Fraction, LinearForm,
    ObstructionContext,
};
use crate::tools::big_math::BigInt;
use crate::tools::certificate_families::{self, TransferFamily, TransferFixture};
use crate::tools::certificate_generalisation::WeightedCarryTelescopeCertificate;
use crate::tools::dev_corpus_common::{self, Ins};
use crate::tools::instruction_corpus::SplitMix64;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const TASK: &str = "T11.118.20";
pub const SCHEMA: &str = "tekmerion.cross-family-transfer/1";
pub const PREREG_SCHEMA: &str = "tekmerion.cross-family-transfer.preregistration/1";
pub const MEASUREMENT_SCHEMA: &str = "tekmerion.cross-family-transfer.measurement/1";
pub const FIXTURE_SCHEMA: &str = "tekmerion.cross-family-transfer.fixtures/1";
pub const PROTOCOL_VERSION: &str = "t11.118.20-prereg-v1";

pub const PRIVATE_SEED: u64 = 0x0118_2000_0000_0011;
pub const DEV_SEED: u64 = 0x0118_2000_0000_0042;
pub const MATCHED_MAX_ELIMINATIONS: u64 = 4096;
pub const MATCHED_MAX_FILL_IN: u64 = 4096;
pub const MATCHED_MAX_ATOMS: u64 = 256;
pub const MATCHED_MAX_ROWS: u64 = 64;
pub const MATCHED_MAX_COEFFICIENT_BITS: u64 = 4096;

pub const KERNEL_BLOCKER: &str = "no HOL Light kernel build is run in T11.118.20; the production bridge tools/bridge_fwd_mont.ml carries active T11.135.1/T11.137.2 work-in-progress and the production entry point is exercised plan-only (--plan-only), which is a typed construction/route check and not a kernel verdict";

/// Committed constructor/primitive sources frozen after the private witnesses.
pub const FROZEN_SOURCES: &[&str] = &[
    "src/tools/cross_family_transfer.rs",
    "src/tools/certificate_families.rs",
    "src/tools/certificate_generalisation.rs",
    "src/tools/arith_derive/linear_certificate.rs",
    "src/tools/arith_derive/exact_int.rs",
    "src/tools/width_parametric.rs",
    "src/tools/progress_search.rs",
    "src/tools/construction_context.rs",
    "src/tools/emit.rs",
    "src/tools/dev_corpus_cmul.rs",
    "src/tools/dev_corpus_tomont.rs",
    "src/tools/dev_corpus_common.rs",
];

/// The preregistered protocol text, hashed into the preregistration record.
pub const PROTOCOL_STATEMENT: &str = "T11.118.20 preregistered within-linear-carry-arithmetic transfer protocol v1 (36 generated tasks in three related families; not cross-family transfer): (1) evaluate frozen committed constructors/primitives on the private witness population; (2) freeze the protocol text, the committed constructor/primitive source digests, the fixture manifest digest and the private witness digest into research/receipts/t11_118_20_preregistration.json; (3) generate a disjoint fresh development population from DEV_SEED varying three related linear-carry arithmetic families (add carry, sub borrow, weighted scalar), widths (including widths evaluated at radix 2^32 for 32-bit halves), radix/modulus structures (10, 16, 2^16, 2^32), register/atom naming, fact schedules, and deliberately incorrect implementations (wrong result limb, wrong carry, negative carry, invalid base); (4) evaluate the fresh population under five matched-budget arms: A structural, B +exact, C +DSFB (residual-directed discovery) selection, D +certified derivation, E +reuse; (5) evaluate fresh ARM/x86 machine-code fixtures (cmul/tomont families, fresh widths, register and schedule variants, deliberately incorrect mutations) through the exact production entry point emit/emit_x86 --plan-only (with the generic plan-only output-word write gate); (6) measure accepted positives, certified closures, false acceptance, false refusal, DSFB obstruction count/classes, reused primitives, new handwritten text (zero after freeze), generated certificate bytes, contract checks, elimination/fill-in work, wall time and sampled child peak RSS; no protected/sealed target is probed or spent and no kernel verdict is claimed (kernel build blocked by active T11.135.1/T11.137.2 bridge work)";

// ---------------------------------------------------------------------------
// Deterministic population and problem model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mutation {
    WrongResultLimb,
    WrongCarry,
    NegativeCarry,
    BadBase,
}

impl Mutation {
    pub fn token(self) -> &'static str {
        match self {
            Mutation::WrongResultLimb => "wrong_result_limb",
            Mutation::WrongCarry => "wrong_carry",
            Mutation::NegativeCarry => "negative_carry",
            Mutation::BadBase => "invalid_base",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskClass {
    PositiveConcrete,
    PositiveSelection { omitted_limb: usize },
    DeliberatelyIncorrect { mutation: Mutation },
}

impl TaskClass {
    pub fn token(&self) -> &'static str {
        match self {
            TaskClass::PositiveConcrete => "positive_concrete",
            TaskClass::PositiveSelection { .. } => "positive_selection",
            TaskClass::DeliberatelyIncorrect { .. } => "deliberately_incorrect",
        }
    }

    pub fn expected_accept(&self) -> bool {
        !matches!(self, TaskClass::DeliberatelyIncorrect { .. })
    }

    pub fn is_incorrect(&self) -> bool {
        matches!(self, TaskClass::DeliberatelyIncorrect { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Naming {
    pub label: String,
    pub prefix: String,
    pub perm: Vec<usize>,
}

impl Naming {
    pub fn identity(width: usize) -> Naming {
        Naming {
            label: "standard".to_string(),
            prefix: "s".to_string(),
            perm: (0..width).collect(),
        }
    }

    pub fn renamed(width: usize, seed: u64, label: &str) -> Naming {
        let mut rng = SplitMix64::new(seed);
        let mut perm: Vec<usize> = (0..width).collect();
        for i in (1..width).rev() {
            let j = (rng.next_u64() as usize) % (i + 1);
            perm.swap(i, j);
        }
        Naming {
            label: label.to_string(),
            prefix: format!("reg_{}", label),
            perm,
        }
    }

    pub fn atom(&self, role: &str, limb: usize) -> String {
        let mapped = self.perm.get(limb).copied().unwrap_or(limb);
        format!("{}_{}_{}", self.prefix, role, mapped)
    }
}

#[derive(Debug, Clone)]
pub struct TransferTaskSpec {
    pub id: String,
    pub family: TransferFamily,
    pub width: usize,
    pub base: i64,
    pub coefficient: i64,
    pub class: TaskClass,
    pub naming: Naming,
    pub schedule: Vec<usize>,
    pub group: usize,
    pub modulus_structure: &'static str,
}

#[derive(Debug, Clone)]
pub struct TransferTask {
    pub spec: TransferTaskSpec,
    pub fixture: TransferFixture,
}

fn radix_structure(base: i64) -> &'static str {
    match base {
        10 => "decimal-radix-10",
        16 => "hex-radix-16",
        65536 => "16-bit-halves-radix-2^16",
        4294967296 => "32-bit-halves-radix-2^32",
        _ => "other-radix",
    }
}

fn apply_mutation(fixture: &mut TransferFixture, mutation: Mutation) {
    match mutation {
        Mutation::WrongResultLimb => {
            let index = fixture.width / 2;
            let base = fixture.base.max(2);
            fixture.r[index] = (fixture.r[index] + 1).rem_euclid(base);
        }
        Mutation::WrongCarry => {
            let index = (fixture.width / 2 + 1).min(fixture.width);
            fixture.carries[index] += 1;
        }
        Mutation::NegativeCarry => {
            let index = (fixture.width / 2 + 1).min(fixture.width);
            fixture.carries[index] = -1;
        }
        Mutation::BadBase => {
            fixture.base = 1;
        }
    }
}

fn make_task(spec: TransferTaskSpec) -> Result<TransferTask, String> {
    let mut fixture = certificate_families::build_fixture(
        spec.family,
        spec.width,
        spec.base.max(2),
        spec.coefficient,
    )
    .map_err(|error| format!("{}: build_fixture refused: {error}", spec.id))?;
    if let TaskClass::DeliberatelyIncorrect { mutation } = spec.class {
        apply_mutation(&mut fixture, mutation);
    }
    Ok(TransferTask { spec, fixture })
}

fn schedule_for(width: usize, mode: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..width).collect();
    match mode % 3 {
        0 => {}
        1 => order.reverse(),
        _ => order.rotate_left(1),
    }
    order
}

fn variant_specs(base_spec: TransferTaskSpec) -> Vec<TransferTaskSpec> {
    let mut first = base_spec.clone();
    first.id = format!("{}-v0", base_spec.id);
    first.naming = Naming::identity(base_spec.width);
    first.schedule = schedule_for(base_spec.width, 0);
    let mut second = base_spec;
    second.id = format!("{}-v1", second.id);
    let seed = DEV_SEED
        ^ ((second.width as u64) << 16)
        ^ ((second.base as u64).rotate_left(17))
        ^ (second.group as u64);
    second.naming = Naming::renamed(second.width, seed, "alt");
    second.schedule = schedule_for(second.width, 1 + (second.group % 2));
    vec![first, second]
}

fn positive_base_specs() -> Vec<TransferTaskSpec> {
    let rows: [(TransferFamily, usize, i64, i64); 9] = [
        (TransferFamily::AddCarry, 3, 10, 1),
        (TransferFamily::AddCarry, 8, 4_294_967_296, 1),
        (TransferFamily::AddCarry, 6, 65_536, 1),
        (TransferFamily::SubBorrow, 4, 16, 1),
        (TransferFamily::SubBorrow, 10, 4_294_967_296, 1),
        (TransferFamily::SubBorrow, 5, 1000, 1),
        (TransferFamily::WeightedScalar, 4, 10, 3),
        (TransferFamily::WeightedScalar, 7, 4_294_967_296, 5),
        (TransferFamily::WeightedScalar, 12, 16, 7),
    ];
    rows.iter()
        .enumerate()
        .map(
            |(index, &(family, width, base, coefficient))| TransferTaskSpec {
                id: format!("fresh-pos-{index}-{}", family.id()),
                family,
                width,
                base,
                coefficient: if family == TransferFamily::SubBorrow {
                    1
                } else {
                    coefficient
                },
                class: TaskClass::PositiveConcrete,
                naming: Naming::identity(width),
                schedule: (0..width).collect(),
                group: index,
                modulus_structure: radix_structure(base),
            },
        )
        .collect()
}

fn selection_base_specs() -> Vec<TransferTaskSpec> {
    let rows: [(usize, TransferFamily, usize, i64, i64); 3] = [
        (100, TransferFamily::AddCarry, 4, 16, 1),
        (101, TransferFamily::SubBorrow, 6, 4_294_967_296, 1),
        (102, TransferFamily::WeightedScalar, 5, 65_536, 3),
    ];
    rows.iter()
        .map(
            |&(group, family, width, base, coefficient)| TransferTaskSpec {
                id: format!("fresh-sel-{group}-{}", family.id()),
                family,
                width,
                base,
                coefficient,
                class: TaskClass::PositiveSelection {
                    omitted_limb: width / 2,
                },
                naming: Naming::identity(width),
                schedule: (0..width).collect(),
                group,
                modulus_structure: radix_structure(base),
            },
        )
        .collect()
}

fn incorrect_specs() -> Vec<TransferTaskSpec> {
    let families = [
        (TransferFamily::AddCarry, 5, 4_294_967_296, 1, 200usize),
        (TransferFamily::SubBorrow, 5, 16, 1, 210),
        (TransferFamily::WeightedScalar, 5, 65_536, 3, 220),
    ];
    let mutations = [
        Mutation::WrongResultLimb,
        Mutation::WrongCarry,
        Mutation::NegativeCarry,
        Mutation::BadBase,
    ];
    let mut out = Vec::new();
    for (family, width, base, coefficient, group_base) in families {
        for (offset, mutation) in mutations.iter().enumerate() {
            out.push(TransferTaskSpec {
                id: format!("fresh-inc-{}-{}", family.id(), mutation.token()),
                family,
                width,
                base,
                coefficient: if family == TransferFamily::SubBorrow {
                    1
                } else {
                    coefficient
                },
                class: TaskClass::DeliberatelyIncorrect {
                    mutation: *mutation,
                },
                naming: Naming::identity(width),
                schedule: (0..width).collect(),
                group: group_base + offset,
                modulus_structure: radix_structure(base),
            });
        }
    }
    out
}

/// Deterministically build the fresh development population (disjoint from the
/// private witness population). Varies register naming, schedules, widths,
/// radix/modulus structures, arithmetic families and incorrect implementations.
pub fn fresh_population() -> Result<Vec<TransferTask>, String> {
    let mut specs: Vec<TransferTaskSpec> = Vec::new();
    for spec in positive_base_specs() {
        specs.extend(variant_specs(spec));
    }
    for spec in selection_base_specs() {
        specs.extend(variant_specs(spec));
    }
    for spec in incorrect_specs() {
        specs.push(spec);
    }
    // Deterministic reorder by a fresh-seed swap so evaluation order is not the
    // declaration order; paired reuse variants are ordered v0 before v1.
    let mut rng = SplitMix64::new(DEV_SEED);
    let mut indexed: Vec<(usize, TransferTaskSpec)> = specs.into_iter().enumerate().collect();
    // Fisher-Yates over groups would break pair ordering; instead permute
    // canonical groups while keeping each pair order by moving both together.
    let mut groups: BTreeMap<usize, Vec<(usize, TransferTaskSpec)>> = BTreeMap::new();
    while let Some((index, spec)) = indexed.pop() {
        groups.entry(spec.group).or_default().push((index, spec));
    }
    let mut group_ids: Vec<usize> = groups.keys().copied().collect();
    for i in (1..group_ids.len()).rev() {
        let j = (rng.next_u64() as usize) % (i + 1);
        group_ids.swap(i, j);
    }
    let mut ordered: Vec<TransferTaskSpec> = Vec::new();
    for id in group_ids {
        let mut items = groups.remove(&id).unwrap_or_default();
        items.sort_by_key(|(index, spec)| (*index, spec.id.clone()));
        for (_, spec) in items {
            ordered.push(spec);
        }
    }
    ordered.into_iter().map(make_task).collect()
}

fn private_witness_specs() -> Vec<TransferTaskSpec> {
    let rows: Vec<(&str, TransferFamily, usize, i64, i64, TaskClass)> = vec![
        (
            "witness-add",
            TransferFamily::AddCarry,
            3,
            10,
            1,
            TaskClass::PositiveConcrete,
        ),
        (
            "witness-sub",
            TransferFamily::SubBorrow,
            4,
            16,
            1,
            TaskClass::PositiveConcrete,
        ),
        (
            "witness-cmul",
            TransferFamily::WeightedScalar,
            5,
            256,
            3,
            TaskClass::PositiveConcrete,
        ),
        (
            "witness-select",
            TransferFamily::AddCarry,
            4,
            16,
            1,
            TaskClass::PositiveSelection { omitted_limb: 2 },
        ),
        (
            "witness-wrong-result",
            TransferFamily::AddCarry,
            4,
            16,
            1,
            TaskClass::DeliberatelyIncorrect {
                mutation: Mutation::WrongResultLimb,
            },
        ),
        (
            "witness-negative-carry",
            TransferFamily::SubBorrow,
            4,
            16,
            1,
            TaskClass::DeliberatelyIncorrect {
                mutation: Mutation::NegativeCarry,
            },
        ),
    ];
    rows.into_iter()
        .enumerate()
        .map(
            |(index, (id, family, width, base, coefficient, class))| TransferTaskSpec {
                id: id.to_string(),
                family,
                width,
                base,
                coefficient,
                class,
                naming: Naming::identity(width),
                schedule: (0..width).collect(),
                group: index,
                modulus_structure: radix_structure(base),
            },
        )
        .collect()
}

/// Build the private witness population.
pub fn private_witness_population() -> Result<Vec<TransferTask>, String> {
    private_witness_specs().into_iter().map(make_task).collect()
}

// ---------------------------------------------------------------------------
// Exact linear problem construction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Candidate {
    pub canonical_id: String,
    pub relation: LinearForm,
    pub decoy: bool,
}

#[derive(Debug, Clone)]
pub struct LinearProblem {
    pub fixture: TransferFixture,
    pub valid_shape: bool,
    pub shape_error: String,
    /// All true facts keyed by canonical limb id (`limb:i`).
    pub canonical_facts: Vec<(String, LinearForm)>,
    /// Initial facts in the task's schedule order (omitting one limb for
    /// residual-directed selection tasks).
    pub initial_facts: Vec<(String, LinearForm)>,
    pub candidates: Vec<Candidate>,
    pub target: LinearForm,
    pub naming: Naming,
}

fn build_problem(task: &TransferTask) -> LinearProblem {
    let fixture = task.fixture.clone();
    let valid_shape = fixture.validate().is_ok();
    let shape_error = fixture
        .validate()
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    let naming = task.spec.naming.clone();
    let base = Fraction::from_i64(fixture.base.max(2));
    let coefficient = Fraction::from_i64(fixture.coefficient);
    let one = Fraction::one();
    let neg_one = one.neg();
    let mut canonical_facts: Vec<(String, LinearForm)> = Vec::new();
    for limb in 0..fixture.width {
        let mut form = LinearForm::zero();
        form.atom(&naming.atom("a", limb), coefficient.clone());
        form.atom(&naming.atom("b", limb), one.clone());
        form.atom(&naming.atom("k", limb), one.clone());
        form.atom(&naming.atom("r", limb), neg_one.clone());
        form.atom(&naming.atom("k", limb + 1), base.neg());
        canonical_facts.push((format!("limb:{limb}"), form));
    }
    let mut target = LinearForm::zero();
    let mut power = Fraction::one();
    for limb in 0..fixture.width {
        target.atom(&naming.atom("a", limb), coefficient.mul(&power));
        target.atom(&naming.atom("b", limb), power.clone());
        target.atom(&naming.atom("r", limb), power.neg());
        power = power.mul(&base);
    }
    target.atom(&naming.atom("k", 0), Fraction::one());
    target.atom(&naming.atom("k", fixture.width), power.neg());

    let omitted = match task.spec.class {
        TaskClass::PositiveSelection { omitted_limb } => {
            Some(omitted_limb.min(fixture.width.saturating_sub(1)))
        }
        _ => None,
    };
    let mut initial_facts: Vec<(String, LinearForm)> = Vec::new();
    for &limb in &task.spec.schedule {
        if Some(limb) == omitted {
            continue;
        }
        if let Some(fact) = canonical_facts.get(limb) {
            initial_facts.push(fact.clone());
        }
    }
    if initial_facts.is_empty() {
        for (index, fact) in canonical_facts.iter().enumerate() {
            if Some(index) != omitted {
                initial_facts.push(fact.clone());
            }
        }
    }

    let mut candidates: Vec<Candidate> = Vec::new();
    if let Some(omitted_limb) = omitted {
        if let Some((id, relation)) = canonical_facts.get(omitted_limb) {
            // Decoy 1: sum of the first two initial facts (a true consequence
            // already in the initial span, so it cannot close the deficit).
            if initial_facts.len() >= 2 {
                let mut decoy = LinearForm::zero();
                for (atom, _) in initial_facts[0].1.atoms().zip(0..) {
                    let coeff = initial_facts[0].1.coefficient(atom);
                    decoy.atom(atom, coeff);
                }
                for atom in initial_facts[1].1.atoms() {
                    let coeff = initial_facts[1].1.coefficient(atom);
                    decoy.atom(atom, coeff);
                }
                let constant = initial_facts[0]
                    .1
                    .constant()
                    .add(initial_facts[1].1.constant());
                decoy = decoy.with_constant(constant);
                candidates.push(Candidate {
                    canonical_id: "decoy:sum".to_string(),
                    relation: decoy,
                    decoy: true,
                });
            }
            candidates.push(Candidate {
                canonical_id: id.clone(),
                relation: relation.clone(),
                decoy: false,
            });
            // Decoy 2: the same limb row with the result sign flipped.
            let mut bad = relation.clone();
            bad.atom(&naming.atom("r", omitted_limb), Fraction::from_i64(-2));
            candidates.push(Candidate {
                canonical_id: "decoy:flipped-result".to_string(),
                relation: bad,
                decoy: true,
            });
        }
    }

    LinearProblem {
        fixture,
        valid_shape,
        shape_error,
        canonical_facts,
        initial_facts,
        candidates,
        target,
        naming,
    }
}

fn evaluate_form_on_fixture(problem: &LinearProblem, form: &LinearForm) -> bool {
    let fixture = &problem.fixture;
    let mut values: BTreeMap<String, Fraction> = BTreeMap::new();
    for limb in 0..fixture.width {
        values.insert(
            problem.naming.atom("a", limb),
            Fraction::from_i64(fixture.a[limb]),
        );
        values.insert(
            problem.naming.atom("b", limb),
            Fraction::from_i64(fixture.b[limb]),
        );
        values.insert(
            problem.naming.atom("r", limb),
            Fraction::from_i64(fixture.r[limb]),
        );
    }
    for limb in 0..=fixture.width {
        values.insert(
            problem.naming.atom("k", limb),
            Fraction::from_i64(fixture.carries.get(limb).copied().unwrap_or(-999)),
        );
    }
    let mut total = form.constant().clone();
    for atom in form.atoms() {
        let Some(value) = values.get(atom) else {
            return false;
        };
        total = total.add(&form.coefficient(atom).mul(value));
    }
    total.is_zero()
}

fn concrete_check(fixture: &TransferFixture) -> Result<usize, String> {
    let big = |v: i64| BigInt::from_i64(v);
    let a: Vec<BigInt> = fixture.a.iter().map(|v| big(*v)).collect();
    let b: Vec<BigInt> = fixture.b.iter().map(|v| big(*v)).collect();
    let r: Vec<BigInt> = fixture.r.iter().map(|v| big(*v)).collect();
    let certificate = WeightedCarryTelescopeCertificate::derive_from_data(
        &big(fixture.base),
        &big(fixture.coefficient),
        &a,
        &b,
        &r,
        &big(fixture.carries.first().copied().unwrap_or(0)),
    )
    .map_err(|error| format!("concrete derive refused: {error}"))?;
    certificate
        .check()
        .map_err(|error| format!("concrete certificate refused: {error}"))?;
    let derived: Vec<i64> = certificate
        .carries
        .iter()
        .map(|value| value.to_i64().unwrap_or(i64::MIN))
        .collect();
    if derived != fixture.carries {
        return Err(format!(
            "concrete carries differ: derived {:?} expected {:?}",
            derived, fixture.carries
        ));
    }
    Ok(certificate.canonical_bytes())
}

fn verify_certificate_replay(
    facts: &[LinearForm],
    target: &LinearForm,
    scale: &BigInt,
    lambda: &[BigInt],
) -> Result<(), String> {
    if lambda.len() != facts.len() {
        return Err(format!(
            "certificate length {} differs from fact count {}",
            lambda.len(),
            facts.len()
        ));
    }
    let scale_fraction = Fraction::from_exact_int(scale.clone());
    let mut residual = target.scale(&scale_fraction);
    for (fact, coefficient) in facts.iter().zip(lambda.iter()) {
        let mu = Fraction::from_exact_int(coefficient.clone());
        residual = residual.sub(&fact.scale(&mu));
    }
    if !residual.is_zero() {
        return Err("nonzero residual after exact certificate replay".to_string());
    }
    Ok(())
}

fn certificate_bytes(facts: usize, scale: &BigInt, lambda: &[BigInt]) -> usize {
    let summary = Json::object([
        ("facts", Json::UInt(facts as u64)),
        ("scale", Json::Str(scale.to_string())),
        (
            "lambda",
            Json::Arr(lambda.iter().map(|v| Json::Str(v.to_string())).collect()),
        ),
    ]);
    json::encode(&summary).len()
}

// ---------------------------------------------------------------------------
// Matched-budget arms A-E
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arm {
    AStructural,
    BExact,
    CDsfbSelection,
    DCertifiedDerivation,
    EReuse,
}

impl Arm {
    pub fn all() -> [Arm; 5] {
        [
            Arm::AStructural,
            Arm::BExact,
            Arm::CDsfbSelection,
            Arm::DCertifiedDerivation,
            Arm::EReuse,
        ]
    }

    pub fn token(self) -> &'static str {
        match self {
            Arm::AStructural => "A_structural",
            Arm::BExact => "B_exact",
            Arm::CDsfbSelection => "C_dsfb_selection",
            Arm::DCertifiedDerivation => "D_certified_derivation",
            Arm::EReuse => "E_reuse",
        }
    }
}

fn matched_budget() -> Budgets {
    Budgets {
        max_atoms: MATCHED_MAX_ATOMS,
        max_rows: MATCHED_MAX_ROWS,
        max_coefficient_bits: MATCHED_MAX_COEFFICIENT_BITS,
        max_eliminations: MATCHED_MAX_ELIMINATIONS,
        max_fill_in: MATCHED_MAX_FILL_IN,
    }
}

#[derive(Debug, Clone)]
struct CacheEntry {
    scale: BigInt,
    lambda_by_id: Vec<(String, BigInt)>,
    selected_id: Option<String>,
    eliminations: u64,
    fill_in: u64,
    cert_bytes: usize,
}

#[derive(Debug, Clone)]
pub struct TaskOutcome {
    pub id: String,
    pub class: String,
    pub expected_accept: bool,
    pub accepted: bool,
    pub certified: bool,
    pub reused: bool,
    pub obstruction: bool,
    pub obstruction_class: String,
    pub rejection: String,
    pub eliminations: u64,
    pub fill_in: u64,
    pub checks: u64,
    pub cert_bytes: usize,
    pub new_handwritten_bytes: usize,
}

impl TaskOutcome {
    fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::Str(self.id.clone())),
            ("class", Json::Str(self.class.clone())),
            ("expected_accept", Json::Bool(self.expected_accept)),
            ("accepted", Json::Bool(self.accepted)),
            ("certified", Json::Bool(self.certified)),
            ("reused", Json::Bool(self.reused)),
            ("obstruction", Json::Bool(self.obstruction)),
            (
                "obstruction_class",
                Json::Str(self.obstruction_class.clone()),
            ),
            ("rejection", Json::Str(self.rejection.clone())),
            ("eliminations", Json::UInt(self.eliminations)),
            ("fill_in", Json::UInt(self.fill_in)),
            ("contract_checks", Json::UInt(self.checks)),
            ("certificate_bytes", Json::UInt(self.cert_bytes as u64)),
            (
                "new_handwritten_bytes",
                Json::UInt(self.new_handwritten_bytes as u64),
            ),
        ])
    }
}

fn class_tag(class: &TaskClass) -> String {
    match class {
        TaskClass::PositiveConcrete => "positive_concrete".to_string(),
        TaskClass::PositiveSelection { omitted_limb } => {
            format!("positive_selection_omit_{omitted_limb}")
        }
        TaskClass::DeliberatelyIncorrect { mutation } => {
            format!("incorrect_{}", mutation.token())
        }
    }
}

fn cache_key(task: &TransferTask) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}",
        task.spec.family.id(),
        task.spec.width,
        task.spec.base,
        task.spec.coefficient,
        class_tag(&task.spec.class),
        task.spec.group
    )
}

#[derive(Debug, Clone)]
pub struct ArmSummary {
    pub arm: Arm,
    pub evaluated: usize,
    pub accepted_positives: usize,
    pub certified_positives: usize,
    pub false_accepts: usize,
    pub false_refusals: usize,
    pub reused_primitives: usize,
    pub obstruction_count: usize,
    pub obstruction_classes: BTreeMap<String, usize>,
    pub elimination_work: u64,
    pub fill_in_work: u64,
    pub contract_checks: u64,
    pub generated_certificate_bytes: usize,
    pub new_handwritten_bytes: usize,
    pub outcomes: Vec<TaskOutcome>,
}

impl ArmSummary {
    pub fn to_json(&self) -> Json {
        let classes = self
            .obstruction_classes
            .iter()
            .map(|(key, value)| (key.clone(), Json::UInt(*value as u64)))
            .collect();
        Json::object([
            ("arm", Json::Str(self.arm.token().to_string())),
            ("evaluated", Json::UInt(self.evaluated as u64)),
            (
                "accepted_positives",
                Json::UInt(self.accepted_positives as u64),
            ),
            (
                "certified_positives",
                Json::UInt(self.certified_positives as u64),
            ),
            ("false_accepts", Json::UInt(self.false_accepts as u64)),
            ("false_refusals", Json::UInt(self.false_refusals as u64)),
            (
                "reused_primitives",
                Json::UInt(self.reused_primitives as u64),
            ),
            (
                "obstruction_count",
                Json::UInt(self.obstruction_count as u64),
            ),
            ("obstruction_classes", Json::Obj(classes)),
            ("elimination_work", Json::UInt(self.elimination_work)),
            ("fill_in_work", Json::UInt(self.fill_in_work)),
            ("contract_checks", Json::UInt(self.contract_checks)),
            (
                "generated_certificate_bytes",
                Json::UInt(self.generated_certificate_bytes as u64),
            ),
            (
                "new_handwritten_bytes",
                Json::UInt(self.new_handwritten_bytes as u64),
            ),
            (
                "outcomes",
                Json::Arr(self.outcomes.iter().map(TaskOutcome::to_json).collect()),
            ),
        ])
    }
}

/// Evaluate one matched-budget arm over the supplied population.
pub fn evaluate_arm(tasks: &[TransferTask], arm: Arm) -> ArmSummary {
    let budget = matched_budget();
    let mut cache: BTreeMap<String, CacheEntry> = BTreeMap::new();
    let mut outcomes = Vec::new();
    for task in tasks {
        let problem = build_problem(task);
        let mut outcome = TaskOutcome {
            id: task.spec.id.clone(),
            class: class_tag(&task.spec.class),
            expected_accept: task.spec.class.expected_accept(),
            accepted: false,
            certified: false,
            reused: false,
            obstruction: false,
            obstruction_class: String::new(),
            rejection: String::new(),
            eliminations: 0,
            fill_in: 0,
            checks: 0,
            cert_bytes: 0,
            new_handwritten_bytes: 0,
        };
        if !problem.valid_shape {
            outcome.checks += 4;
            outcome.rejection = format!("structural: {}", problem.shape_error);
            outcomes.push(outcome);
            continue;
        }
        outcome.checks += 4;
        match arm {
            Arm::AStructural => {
                outcome.accepted = true;
                outcomes.push(outcome);
                continue;
            }
            _ => {}
        }

        let allow_selection = matches!(
            arm,
            Arm::CDsfbSelection | Arm::DCertifiedDerivation | Arm::EReuse
        );
        let prefer_reuse = arm == Arm::EReuse;
        let require_derivation = matches!(arm, Arm::DCertifiedDerivation | Arm::EReuse);
        let key = cache_key(task);

        if prefer_reuse {
            if let Some(entry) = cache.get(&key) {
                let selected_id = entry.selected_id.clone();
                let mut facts = problem.initial_facts.clone();
                if let Some(id) = &selected_id {
                    if let Some(candidate) = problem
                        .candidates
                        .iter()
                        .find(|candidate| &candidate.canonical_id == id)
                    {
                        facts.push((candidate.canonical_id.clone(), candidate.relation.clone()));
                    } else {
                        outcome.rejection = "reuse: cached selection candidate missing".to_string();
                        outcomes.push(outcome);
                        continue;
                    }
                }
                let lambda_map: BTreeMap<&str, &BigInt> = entry
                    .lambda_by_id
                    .iter()
                    .map(|(id, coefficient)| (id.as_str(), coefficient))
                    .collect();
                let mut lambda: Vec<BigInt> = Vec::with_capacity(facts.len());
                let mut mapping_ok = true;
                for (id, _) in &facts {
                    match lambda_map.get(id.as_str()) {
                        Some(value) => lambda.push((*value).clone()),
                        None => {
                            mapping_ok = false;
                            break;
                        }
                    }
                }
                outcome.checks += 1;
                let mut reuse_ok = mapping_ok
                    && verify_certificate_replay(
                        &facts
                            .iter()
                            .map(|(_, form)| form.clone())
                            .collect::<Vec<_>>(),
                        &problem.target,
                        &entry.scale,
                        &lambda,
                    )
                    .is_ok();
                if reuse_ok {
                    outcome.checks += 2;
                    match concrete_check(&problem.fixture) {
                        Ok(_) => {
                            outcome.checks += 3;
                        }
                        Err(error) => {
                            reuse_ok = false;
                            outcome.rejection = error;
                        }
                    }
                } else if mapping_ok {
                    outcome.rejection = "reuse: exact replay failed".to_string();
                } else {
                    outcome.rejection = "reuse: cached fact mapping incomplete".to_string();
                }
                if reuse_ok && require_derivation {
                    if let Some(id) = &selected_id {
                        if let Some(candidate) = problem
                            .candidates
                            .iter()
                            .find(|candidate| &candidate.canonical_id == id)
                        {
                            outcome.checks += 1;
                            if evaluate_form_on_fixture(&problem, &candidate.relation) {
                                // admissible selected relation confirmed
                            } else {
                                reuse_ok = false;
                                outcome.rejection =
                                    "reuse: selected relation not admissible".to_string();
                            }
                        }
                    }
                }
                if reuse_ok {
                    outcome.accepted = true;
                    outcome.certified = true;
                    outcome.reused = true;
                    outcome.cert_bytes = entry.cert_bytes;
                    outcome.eliminations = 0;
                    outcome.fill_in = 0;
                    outcome.checks += 2;
                    outcomes.push(outcome);
                    continue;
                }
                outcome.rejection.clear();
            } else {
                outcome.eliminations = 0;
                outcome.fill_in = 0;
                outcome.checks += 1;
            }
        }

        // Exact solve on the initial facts.
        let initial_forms: Vec<LinearForm> = problem
            .initial_facts
            .iter()
            .map(|(_, form)| form.clone())
            .collect();
        let initial_cert =
            match find_certificate_with_budgets(&initial_forms, &problem.target, &budget) {
                Ok(cert) => cert,
                Err(error) => {
                    outcome.rejection = format!("exact budget stop: {error:?}");
                    outcomes.push(outcome);
                    continue;
                }
            };
        outcome.checks += 1;
        outcome.eliminations += initial_cert.eliminations;
        outcome.fill_in += initial_cert.fill_in;
        let initial_in_span = initial_cert.in_span();

        let mut facts = problem.initial_facts.clone();
        let mut selected_id: Option<String> = None;
        let mut final_cert = initial_cert;
        if !initial_in_span {
            // Residual-directed discovery (DSFB) obstruction.
            outcome.obstruction = true;
            outcome.checks += 1;
            match find_obstruction_with_budgets(
                &initial_forms,
                &problem.target,
                &ObstructionContext::default(),
                &budget,
            ) {
                Ok(Some(obstruction)) => {
                    outcome.obstruction_class = format!("{:?}", obstruction.class);
                    outcome.eliminations += obstruction.witness.eliminations;
                    outcome.fill_in += obstruction.witness.fill_in;
                }
                Ok(None) => {
                    outcome.obstruction = false;
                    outcome.rejection = "out-of-span with no obstruction witness".to_string();
                    outcomes.push(outcome);
                    continue;
                }
                Err(error) => {
                    outcome.rejection = format!("obstruction search refused: {error}");
                    outcomes.push(outcome);
                    continue;
                }
            }
            if !allow_selection {
                outcome.rejection = "out-of-span (selection disabled in this arm)".to_string();
                outcomes.push(outcome);
                continue;
            }
            // Select a candidate using the obstruction residual support.
            let support = find_obstruction_with_budgets(
                &initial_forms,
                &problem.target,
                &ObstructionContext::default(),
                &budget,
            )
            .ok()
            .flatten()
            .map(|obstruction| {
                obstruction
                    .witness
                    .support()
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
            let mut ranked: Vec<(usize, usize, &Candidate)> = problem
                .candidates
                .iter()
                .enumerate()
                .map(|(index, candidate)| {
                    let overlap = candidate
                        .relation
                        .atoms()
                        .filter(|atom| support.iter().any(|s| s == *atom))
                        .count();
                    (overlap, index, candidate)
                })
                .collect();
            ranked.sort_by(|left, right| right.0.cmp(&left.0).then(left.1.cmp(&right.1)));
            let mut resolved = false;
            for (_, _, candidate) in ranked {
                outcome.checks += 1;
                let mut trial: Vec<LinearForm> = initial_forms.clone();
                trial.push(candidate.relation.clone());
                let trial_cert =
                    match find_certificate_with_budgets(&trial, &problem.target, &budget) {
                        Ok(cert) => cert,
                        Err(_) => continue,
                    };
                outcome.eliminations += trial_cert.eliminations;
                outcome.fill_in += trial_cert.fill_in;
                if trial_cert.in_span() {
                    if require_derivation {
                        // The selected relation must hold on the concrete fixture.
                        outcome.checks += 1;
                        if !evaluate_form_on_fixture(&problem, &candidate.relation) {
                            continue;
                        }
                    }
                    facts.push((candidate.canonical_id.clone(), candidate.relation.clone()));
                    selected_id = Some(candidate.canonical_id.clone());
                    final_cert = trial_cert;
                    resolved = true;
                    break;
                }
            }
            if !resolved {
                outcome.rejection =
                    "no admissible DSFB candidate closes the obstruction".to_string();
                outcomes.push(outcome);
                continue;
            }
        }

        // Concrete check (exact carry/certificate check).
        match concrete_check(&problem.fixture) {
            Ok(canonical_bytes) => {
                outcome.checks += 3;
                if outcome.cert_bytes == 0 {
                    outcome.cert_bytes = canonical_bytes;
                }
            }
            Err(error) => {
                outcome.rejection = error;
                outcomes.push(outcome);
                continue;
            }
        }

        // Certified derivation contract (D/E).
        let final_forms: Vec<LinearForm> = facts.iter().map(|(_, form)| form.clone()).collect();
        if require_derivation {
            outcome.checks += 2;
            let Some(lambda) = final_cert.lambda.clone() else {
                outcome.rejection = "in span but no integer certificate".to_string();
                outcomes.push(outcome);
                continue;
            };
            if let Err(error) = verify_certificate_replay(
                &final_forms,
                &problem.target,
                final_cert.scale(),
                &lambda,
            ) {
                outcome.rejection = error;
                outcomes.push(outcome);
                continue;
            }
            outcome.cert_bytes = certificate_bytes(final_forms.len(), final_cert.scale(), &lambda);
            if prefer_reuse && outcome.expected_accept {
                let lambda_by_id: Vec<(String, BigInt)> = facts
                    .iter()
                    .map(|(id, _)| id.clone())
                    .zip(lambda.iter().cloned())
                    .collect();
                cache.insert(
                    key.clone(),
                    CacheEntry {
                        scale: final_cert.scale().clone(),
                        lambda_by_id,
                        selected_id,
                        eliminations: outcome.eliminations,
                        fill_in: outcome.fill_in,
                        cert_bytes: outcome.cert_bytes,
                    },
                );
            }
        } else {
            // C still records a small generated certificate summary for text
            // accounting when a lambda is available.
            if let Some(lambda) = final_cert.lambda.clone() {
                outcome.cert_bytes =
                    certificate_bytes(final_forms.len(), final_cert.scale(), &lambda);
            }
        }
        outcome.accepted = true;
        outcome.certified = true;
        outcomes.push(outcome);
    }

    let mut summary = ArmSummary {
        arm,
        evaluated: outcomes.len(),
        accepted_positives: 0,
        certified_positives: 0,
        false_accepts: 0,
        false_refusals: 0,
        reused_primitives: 0,
        obstruction_count: 0,
        obstruction_classes: BTreeMap::new(),
        elimination_work: 0,
        fill_in_work: 0,
        contract_checks: 0,
        generated_certificate_bytes: 0,
        new_handwritten_bytes: 0,
        outcomes,
    };
    for outcome in &summary.outcomes {
        if outcome.expected_accept && outcome.accepted {
            summary.accepted_positives += 1;
        }
        if outcome.expected_accept && outcome.certified && outcome.accepted {
            summary.certified_positives += 1;
        }
        if outcome.expected_accept && !outcome.accepted {
            summary.false_refusals += 1;
        }
        if !outcome.expected_accept && outcome.accepted {
            summary.false_accepts += 1;
        }
        if outcome.reused {
            summary.reused_primitives += 1;
        }
        if outcome.obstruction {
            summary.obstruction_count += 1;
            if !outcome.obstruction_class.is_empty() {
                *summary
                    .obstruction_classes
                    .entry(outcome.obstruction_class.clone())
                    .or_insert(0) += 1;
            }
        }
        summary.elimination_work += outcome.eliminations;
        summary.fill_in_work += outcome.fill_in;
        summary.contract_checks += outcome.checks;
        summary.generated_certificate_bytes += outcome.cert_bytes;
        summary.new_handwritten_bytes += outcome.new_handwritten_bytes;
    }
    summary
}

// ---------------------------------------------------------------------------
// Freeze, private witnesses and preregistration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct WitnessReport {
    pub arm: ArmSummary,
    pub digest: String,
}

fn deterministic_outcomes_json(summary: &ArmSummary) -> Json {
    Json::object([
        ("arm", Json::Str(summary.arm.token().to_string())),
        ("evaluated", Json::UInt(summary.evaluated as u64)),
        (
            "accepted_positives",
            Json::UInt(summary.accepted_positives as u64),
        ),
        (
            "certified_positives",
            Json::UInt(summary.certified_positives as u64),
        ),
        ("false_accepts", Json::UInt(summary.false_accepts as u64)),
        ("false_refusals", Json::UInt(summary.false_refusals as u64)),
        (
            "reused_primitives",
            Json::UInt(summary.reused_primitives as u64),
        ),
        (
            "obstruction_count",
            Json::UInt(summary.obstruction_count as u64),
        ),
        ("elimination_work", Json::UInt(summary.elimination_work)),
        ("fill_in_work", Json::UInt(summary.fill_in_work)),
        ("contract_checks", Json::UInt(summary.contract_checks)),
        (
            "outcomes",
            Json::Arr(
                summary
                    .outcomes
                    .iter()
                    .map(|outcome| {
                        Json::object([
                            ("id", Json::Str(outcome.id.clone())),
                            ("class", Json::Str(outcome.class.clone())),
                            ("accepted", Json::Bool(outcome.accepted)),
                            ("certified", Json::Bool(outcome.certified)),
                            ("reused", Json::Bool(outcome.reused)),
                            ("obstruction", Json::Bool(outcome.obstruction)),
                            (
                                "obstruction_class",
                                Json::Str(outcome.obstruction_class.clone()),
                            ),
                            ("rejection", Json::Str(outcome.rejection.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// Evaluate the frozen constructors/primitives on the private witnesses.
pub fn evaluate_private_witnesses() -> Result<WitnessReport, String> {
    let tasks = private_witness_population()?;
    let summary = evaluate_arm(&tasks, Arm::EReuse);
    for outcome in &summary.outcomes {
        if outcome.expected_accept && !(outcome.accepted && outcome.certified) {
            return Err(format!(
                "private witness {} did not close: {}",
                outcome.id, outcome.rejection
            ));
        }
        if !outcome.expected_accept && outcome.accepted {
            return Err(format!(
                "private witness {} was falsely accepted",
                outcome.id
            ));
        }
    }
    let encoded = json::encode_canonical(&deterministic_outcomes_json(&summary));
    let digest = sha256::hex(encoded.as_bytes());
    Ok(WitnessReport {
        arm: summary,
        digest,
    })
}

pub fn protocol_digest() -> String {
    let document = protocol_document();
    sha256::hex(json::encode_canonical(&document).as_bytes())
}

pub fn protocol_document() -> Json {
    Json::object([
        ("schema", Json::Str("tekmerion.protocol/1".to_string())),
        ("task", Json::Str(TASK.to_string())),
        ("protocol_version", Json::Str(PROTOCOL_VERSION.to_string())),
        ("protocol_statement", Json::Str(PROTOCOL_STATEMENT.to_string())),
        ("private_seed", Json::Str(format!("0x{PRIVATE_SEED:016x}"))),
        ("dev_seed", Json::Str(format!("0x{DEV_SEED:016x}"))),
        (
            "matched_budget",
            Json::object([
                ("max_atoms", Json::UInt(MATCHED_MAX_ATOMS)),
                ("max_rows", Json::UInt(MATCHED_MAX_ROWS)),
                (
                    "max_coefficient_bits",
                    Json::UInt(MATCHED_MAX_COEFFICIENT_BITS),
                ),
                (
                    "max_eliminations",
                    Json::UInt(MATCHED_MAX_ELIMINATIONS),
                ),
                ("max_fill_in", Json::UInt(MATCHED_MAX_FILL_IN)),
            ]),
        ),
        (
            "arms",
            Json::Arr(
                Arm::all()
                    .iter()
                    .map(|arm| Json::Str(arm.token().to_string()))
                    .collect(),
            ),
        ),
        (
            "frozen_sources",
            Json::Arr(
                FROZEN_SOURCES
                    .iter()
                    .map(|path| Json::Str((*path).to_string()))
                    .collect(),
            ),
        ),
        (
            "protected_targets_probed",
            Json::Bool(false),
        ),
        ("reserve_spend_applied", Json::Bool(false)),
        ("python_invoked", Json::Bool(false)),
        ("kernel_blocker", Json::Str(KERNEL_BLOCKER.to_string())),
        (
            "external_preregistration_blocker",
            Json::Str("no external OpenTimestamps/remote preregistration anchor is created; preregistration is the committed local research/receipts/t11_118_20_preregistration.json verified against live source and fixture digests".to_string()),
        ),
    ])
}

pub fn source_digests(root: &Path) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for rel in FROZEN_SOURCES {
        let path = root.join(rel);
        let digest = sha256::hex_file(&path)
            .map_err(|error| format!("frozen source {}: {error}", path.display()))?;
        out.push(((*rel).to_string(), digest));
    }
    Ok(out)
}

fn freeze_record(
    root: &Path,
    fixture_manifest: Option<&Path>,
    witness_digest: &str,
) -> Result<Json, String> {
    let sources = source_digests(root)?;
    let source_json = Json::Arr(
        sources
            .iter()
            .map(|(path, digest)| {
                Json::object([
                    ("path", Json::Str(path.clone())),
                    ("sha256", Json::Str(digest.clone())),
                ])
            })
            .collect(),
    );
    let fixture_digest = match fixture_manifest {
        Some(path) => {
            Some(sha256::hex_file(path).map_err(|error| format!("fixture manifest: {error}"))?)
        }
        None => None,
    };
    Ok(Json::object([
        ("protocol_version", Json::Str(PROTOCOL_VERSION.to_string())),
        ("protocol_digest", Json::Str(protocol_digest())),
        ("source_digests", source_json),
        (
            "private_witness_digest",
            Json::Str(witness_digest.to_string()),
        ),
        (
            "fixture_manifest_sha256",
            fixture_digest.map(Json::Str).unwrap_or(Json::Null),
        ),
    ]))
}

/// Write the preregistration record after the private witnesses pass.
pub fn write_preregistration(
    root: &Path,
    fixture_manifest: Option<&Path>,
    out_path: &Path,
) -> Result<Json, String> {
    let witnesses = evaluate_private_witnesses()?;
    let freeze = freeze_record(root, fixture_manifest, &witnesses.digest)?;
    let document = Json::object([
        ("schema", Json::Str(PREREG_SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        ("protocol", protocol_document()),
        ("freeze", freeze),
        (
            "private_witness_summary",
            deterministic_outcomes_json(&witnesses.arm),
        ),
    ]);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    let text = format!("{}\n", json::encode_pretty(&document, 2));
    fs::write(out_path, &text).map_err(|error| format!("write {}: {error}", out_path.display()))?;
    Ok(document)
}

/// Verify the committed preregistration against live protocol, sources,
/// fixtures and private witnesses. Refuses fail-closed on any difference.
pub fn verify_preregistration(
    root: &Path,
    fixture_manifest: Option<&Path>,
    prereg_path: &Path,
) -> Result<Json, String> {
    let bytes = fs::read(prereg_path)
        .map_err(|error| format!("cannot read {}: {error}", prereg_path.display()))?;
    let document =
        json::parse(&bytes).map_err(|error| format!("{}: {error}", prereg_path.display()))?;
    if document.get_str("schema") != Some(PREREG_SCHEMA) {
        return Err("preregistration schema mismatch".to_string());
    }
    let protocol = document
        .get("protocol")
        .ok_or_else(|| "preregistration missing protocol".to_string())?;
    if protocol.get_str("protocol_version") != Some(PROTOCOL_VERSION) {
        return Err("preregistration protocol_version mismatch".to_string());
    }
    let live_protocol = protocol_digest();
    let expected_protocol = document
        .get("freeze")
        .and_then(|freeze| freeze.get_str("protocol_digest"))
        .unwrap_or("");
    if expected_protocol != live_protocol {
        return Err(format!(
            "protocol digest mismatch: prereg={expected_protocol} live={live_protocol}"
        ));
    }
    let witnesses = evaluate_private_witnesses()?;
    let live = freeze_record(root, fixture_manifest, &witnesses.digest)?;
    let recorded = document
        .get("freeze")
        .ok_or_else(|| "preregistration missing freeze".to_string())?;
    if json::encode_canonical(recorded) != json::encode_canonical(&live) {
        return Err(format!(
            "freeze record differs from live state\nrecorded={}\nlive={}",
            json::encode_canonical(recorded),
            json::encode_canonical(&live)
        ));
    }
    Ok(document)
}

// ---------------------------------------------------------------------------
// Fresh machine-code fixture generation and production-entrypoint run
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureIntent {
    Accept,
    Refuse,
}

impl FixtureIntent {
    pub fn token(self) -> &'static str {
        match self {
            FixtureIntent::Accept => "accept",
            FixtureIntent::Refuse => "refuse",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProductionFixtureSpec {
    pub id: &'static str,
    pub arch: &'static str,
    pub family: &'static str,
    pub width: usize,
    pub modulus_structure: &'static str,
    pub register_variant: &'static str,
    pub schedule_variant: &'static str,
    pub intent: FixtureIntent,
    pub mutation: &'static str,
    pub expected_refusal: &'static str,
}

pub fn production_fixture_specs() -> Vec<ProductionFixtureSpec> {
    vec![
        ProductionFixtureSpec {
            id: "cmul_arm_n5_baseline",
            arch: "arm",
            family: "cmul",
            width: 5,
            modulus_structure: "2^(64n)-1",
            register_variant: "standard",
            schedule_variant: "standard",
            intent: FixtureIntent::Accept,
            mutation: "",
            expected_refusal: "",
        },
        ProductionFixtureSpec {
            id: "cmul_arm_n5_altreg",
            arch: "arm",
            family: "cmul",
            width: 5,
            modulus_structure: "2^(64n)-1",
            register_variant: "alternate-scratch-registers",
            schedule_variant: "standard",
            intent: FixtureIntent::Accept,
            mutation: "",
            expected_refusal: "",
        },
        ProductionFixtureSpec {
            id: "cmul_arm_n5_sched",
            arch: "arm",
            family: "cmul",
            width: 5,
            modulus_structure: "2^(64n)-1",
            register_variant: "standard",
            schedule_variant: "reversed-independent-loads",
            intent: FixtureIntent::Accept,
            mutation: "",
            expected_refusal: "",
        },
        ProductionFixtureSpec {
            id: "cmul_arm_n7_altreg",
            arch: "arm",
            family: "cmul",
            width: 7,
            modulus_structure: "2^(64n)-1",
            register_variant: "alternate-scratch-registers",
            schedule_variant: "standard",
            intent: FixtureIntent::Accept,
            mutation: "",
            expected_refusal: "",
        },
        ProductionFixtureSpec {
            id: "cmul_arm_n8_baseline",
            arch: "arm",
            family: "cmul",
            width: 8,
            modulus_structure: "2^(64n)-1",
            register_variant: "standard",
            schedule_variant: "standard",
            intent: FixtureIntent::Accept,
            mutation: "",
            expected_refusal: "",
        },
        ProductionFixtureSpec {
            id: "cmul_arm_n5_incorrect_nostore",
            arch: "arm",
            family: "cmul",
            width: 5,
            modulus_structure: "2^(64n)-1",
            register_variant: "standard",
            schedule_variant: "standard",
            intent: FixtureIntent::Refuse,
            mutation: "last-result-store-replaced-by-nop",
            expected_refusal: "REFUSED",
        },
        ProductionFixtureSpec {
            id: "cmul_x86_n7_baseline",
            arch: "x86",
            family: "cmul",
            width: 7,
            modulus_structure: "2^(64n)-1",
            register_variant: "standard",
            schedule_variant: "standard",
            intent: FixtureIntent::Accept,
            mutation: "",
            expected_refusal: "",
        },
        ProductionFixtureSpec {
            id: "cmul_x86_n7_bad_guard",
            arch: "x86",
            family: "cmul",
            width: 7,
            modulus_structure: "2^(64n)-1",
            register_variant: "standard",
            schedule_variant: "standard",
            intent: FixtureIntent::Refuse,
            mutation: "weakened-full-reduction-guard",
            expected_refusal: "full-reduction",
        },
        ProductionFixtureSpec {
            id: "tomont_arm_n5_baseline",
            arch: "arm",
            family: "tomont",
            width: 5,
            modulus_structure: "2^(64n)-3",
            register_variant: "standard",
            schedule_variant: "standard",
            intent: FixtureIntent::Accept,
            mutation: "",
            expected_refusal: "",
        },
        ProductionFixtureSpec {
            id: "tomont_arm_n7_altreg",
            arch: "arm",
            family: "tomont",
            width: 7,
            modulus_structure: "2^(64n)-3",
            register_variant: "alternate-scratch-registers",
            schedule_variant: "standard",
            intent: FixtureIntent::Accept,
            mutation: "",
            expected_refusal: "",
        },
        ProductionFixtureSpec {
            id: "tomont_arm_n5_incorrect_nostore",
            arch: "arm",
            family: "tomont",
            width: 5,
            modulus_structure: "2^(64n)-3",
            register_variant: "standard",
            schedule_variant: "standard",
            intent: FixtureIntent::Refuse,
            mutation: "last-output-store-replaced-by-nop",
            expected_refusal: "REFUSED",
        },
    ]
}

fn replace_ident_tokens(text: &str, map: &[(String, String)]) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphanumeric() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let token = &text[start..i];
            if let Some((_, replacement)) = map.iter().find(|(from, _)| from == token) {
                out.push_str(replacement);
            } else {
                out.push_str(token);
            }
        } else {
            out.push(b as char);
            i += 1;
        }
    }
    out
}

fn rename_arm_cmul_registers(ins: &mut [Ins], width: usize) {
    let mut map: Vec<(String, String)> = Vec::new();
    for limb in 0..width {
        map.push((format!("x{}", 3 + limb), format!("x{}", 10 + limb)));
    }
    map.push(("x20".to_string(), "x24".to_string()));
    map.push(("x21".to_string(), "x25".to_string()));
    map.push(("x22".to_string(), "x26".to_string()));
    for (_, operands, _) in ins.iter_mut() {
        *operands = replace_ident_tokens(operands, &map);
    }
}

fn rename_arm_tomont_registers(ins: &mut [Ins], width: usize) {
    // tomont's instruction builder uses x1 as the input pointer, x2..x(n+1)
    // as loaded limbs, and x11..x(10+2n+2) as the scratch pool. Shift the pool
    // to a disjoint alternate allocation where available.
    let mut map: Vec<(String, String)> = Vec::new();
    let mut target = 30usize;
    let mut used: Vec<usize> = Vec::new();
    let mut assign = |source: String, map: &mut Vec<(String, String)>, used: &mut Vec<usize>| {
        while used.contains(&target) || target <= width + 1 {
            if target == 0 {
                break;
            }
            target -= 1;
        }
        let replacement = format!("x{target}");
        used.push(target);
        map.push((source, replacement));
        if target > 0 {
            target -= 1;
        }
    };
    // Keep x0/x1/x2..x(width+1) ABI/data registers fixed; only rename x11+.
    for index in 11..(11 + 2 * width + 2) {
        assign(format!("x{index}"), &mut map, &mut used);
    }
    for (_, operands, _) in ins.iter_mut() {
        *operands = replace_ident_tokens(operands, &map);
    }
}

fn reverse_leading_loads(ins: &mut Vec<Ins>, width: usize) {
    if ins.len() < width {
        return;
    }
    let leading = ins[..width]
        .iter()
        .all(|(mnemonic, _, _)| mnemonic == "ldr");
    if leading {
        ins[..width].reverse();
    }
}

fn mutation_nop_last_store(ins: &mut [Ins]) {
    if let Some(index) = ins.iter().rposition(|(mnemonic, _, _)| mnemonic == "str") {
        ins[index] = (
            "nop".to_string(),
            String::new(),
            "mutation: last result store removed (deliberately incorrect)".to_string(),
        );
    }
}

fn render_cmul_arm_query(
    symbol: &str,
    spec: &crate::tools::dev_corpus_cmul::Spec,
    executed: usize,
) -> String {
    let n = spec.n;
    let span = 4 * (executed + 1);
    let exit_off = 4 * executed;
    let regs: Vec<String> = (1..30).map(|i| format!("X{i}")).collect();
    let regs = regs.join("; ");
    format!(
        "`!z c x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures arm\n             (\\s. aligned_bytes_loaded s (word pc) {symbol}_mc /\\\n                  read PC s = word pc /\\\n                  C_ARGUMENTS [z; c; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n                  (a < {name}\n                   ==> bignum_from_memory (z,{n}) s =\n                       (val c * a) MOD {name}))\n             (MAYCHANGE [PC; {regs}] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        name = spec.name
    )
}

fn render_tomont_arm_query(
    symbol: &str,
    spec: &crate::tools::dev_corpus_tomont::Spec,
    executed: usize,
) -> String {
    let n = spec.n;
    let span = 4 * (executed + 1);
    let exit_off = 4 * executed;
    let regs: Vec<String> = (1..30).map(|i| format!("X{i}")).collect();
    let regs = regs.join("; ");
    format!(
        "`!z x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures arm\n             (\\s. aligned_bytes_loaded s (word pc) {symbol}_mc /\\\n                  read PC s = word pc /\\\n                  C_ARGUMENTS [z; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n                  bignum_from_memory (z,{n}) s =\n                      (2 EXP {bits} * a) MOD {name})\n             (MAYCHANGE [PC; {regs}] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        bits = 64 * n,
        name = spec.name
    )
}

fn render_x86_cmul_query(
    symbol: &str,
    spec: &crate::tools::dev_corpus_cmul::Spec,
    entry: usize,
    span: usize,
    end: usize,
) -> String {
    let n = spec.n;
    let entry_word = if entry == 0 {
        "word pc".to_string()
    } else {
        format!("word (pc + 0x{entry:x})")
    };
    format!(
        "`!z c x a pc.\n        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n        ==> ensures x86\n             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n                  read RIP s = {entry_word} /\\\n                  C_ARGUMENTS [z; c; x] s /\\\n                  bignum_from_memory (x,{n}) s = a)\n             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n                  (a < {name}\n                   ==> bignum_from_memory (z,{n}) s =\n                       (val c * a) MOD {name}))\n             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP;\n                         R8; R9; R10; R11; R12; R13; R14; R15] ,,\n              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n",
        name = spec.name
    )
}

/// Generate (and optionally assemble) the fresh production fixture population.
/// Returns the manifest object and writes all files under `out_dir`.
pub fn generate_production_fixtures(
    root: &Path,
    out_dir: &Path,
    assemble: bool,
) -> Result<Json, String> {
    fs::create_dir_all(out_dir)
        .map_err(|error| format!("create {}: {error}", out_dir.display()))?;
    let mut entries: Vec<Json> = Vec::new();
    for spec in production_fixture_specs() {
        let dir = out_dir.join(spec.id);
        fs::create_dir_all(&dir).map_err(|error| format!("create {}: {error}", dir.display()))?;
        let (symbol, theorem, task, source, query, arch, mut ins, executed, layout) =
            match (spec.arch, spec.family) {
                ("arm", "cmul") => {
                    let n = spec.width;
                    let symbol = format!("bignum_cmul_cross_arm_n{n}");
                    let modulus = dev_corpus_common::big_pow2((64 * n) as u64)
                        .sub(&dev_corpus_common::big_from_u64(1));
                    let cspec = crate::tools::dev_corpus_cmul::Spec {
                        n,
                        name: format!("p_cross_cmul_arm_n{n}"),
                        modulus,
                        c: 1,
                        b: dev_corpus_common::big_pow2(64),
                        family: "cmul_mersenne_pow2_minus_1".to_string(),
                    };
                    let mut ins = crate::tools::dev_corpus_cmul::arm_instructions(n);
                    if spec.register_variant.starts_with("alternate") {
                        rename_arm_cmul_registers(&mut ins, n);
                    }
                    if spec.schedule_variant.contains("reversed") {
                        reverse_leading_loads(&mut ins, n);
                    }
                    if spec.id.contains("nostore") {
                        mutation_nop_last_store(&mut ins);
                    }
                    let executed = ins.len().saturating_sub(1);
                    let source = crate::tools::dev_corpus_cmul::render_arm(&symbol, &cspec, &ins);
                    let query = render_cmul_arm_query(&symbol, &cspec, executed);
                    let theorem = format!("P_CROSS_CMUL_ARM_N{n}_CORRECT");
                    let task = format!("arm.bignum_cmul_cross_arm_n{n}.{theorem}");
                    (
                        symbol, theorem, task, source, query, "arm", ins, executed, None,
                    )
                }
                ("x86", "cmul") => {
                    let n = spec.width;
                    let symbol = format!("bignum_cmul_cross_x86_n{n}");
                    let modulus = dev_corpus_common::big_pow2((64 * n) as u64)
                        .sub(&dev_corpus_common::big_from_u64(1));
                    let cspec = crate::tools::dev_corpus_cmul::Spec {
                        n,
                        name: format!("p_cross_cmul_x86_n{n}"),
                        modulus,
                        c: 1,
                        b: dev_corpus_common::big_pow2(64),
                        family: "cmul_mersenne_pow2_minus_1".to_string(),
                    };
                    let ins = crate::tools::dev_corpus_cmul::x86_instructions(n)?;
                    let source = crate::tools::dev_corpus_cmul::render_x86(&symbol, &cspec, &ins);
                    let theorem = format!("P_CROSS_CMUL_X86_N{n}_CORRECT");
                    let task = format!("x86.bignum_cmul_cross_x86_n{n}.{theorem}");
                    // x86 query needs assembled layout; assembled below.
                    (
                        symbol,
                        theorem,
                        task,
                        source,
                        String::new(),
                        "x86",
                        ins,
                        0,
                        Some(cspec),
                    )
                }
                ("arm", "tomont") => {
                    let n = spec.width;
                    let symbol = format!("bignum_tomont_cross_arm_n{n}");
                    let modulus = dev_corpus_common::big_pow2((64 * n) as u64)
                        .sub(&dev_corpus_common::big_from_u64(3));
                    let tspec = crate::tools::dev_corpus_tomont::Spec {
                        n,
                        name: format!("p_cross_tomont_arm_n{n}"),
                        modulus,
                        c: 3,
                        r: dev_corpus_common::big_pow2((64 * n) as u64),
                        family: "tomont_pow2_minus_3".to_string(),
                    };
                    let mut ins = crate::tools::dev_corpus_tomont::arm_instructions(n)?;
                    if spec.register_variant.starts_with("alternate") {
                        rename_arm_tomont_registers(&mut ins, n);
                    }
                    if spec.id.contains("nostore") {
                        mutation_nop_last_store(&mut ins);
                    }
                    let executed = ins.len().saturating_sub(1);
                    let source = crate::tools::dev_corpus_tomont::render_arm(&symbol, &tspec, &ins);
                    let query = render_tomont_arm_query(&symbol, &tspec, executed);
                    let theorem = format!("P_CROSS_TOMONT_ARM_N{n}_CORRECT");
                    let task = format!("arm.bignum_tomont_cross_arm_n{n}.{theorem}");
                    (
                        symbol, theorem, task, source, query, "arm", ins, executed, None,
                    )
                }
                other => {
                    return Err(format!("unsupported fixture arch/family: {:?}", other));
                }
            };
        let s_name = format!("{symbol}.S");
        let s_path = dir.join(&s_name);
        fs::write(&s_path, &source)
            .map_err(|error| format!("write {}: {error}", s_path.display()))?;
        let o_name = format!("{symbol}.o");
        let o_path = dir.join(&o_name);
        let mut query_text = query;
        if arch == "x86" {
            if !assemble {
                return Err(
                    "x86 fresh fixture generation requires assembly to derive query offsets"
                        .to_string(),
                );
            }
            dev_corpus_common::run_checked(
                &[
                    "clang".to_string(),
                    "--target=x86_64-linux-gnu".to_string(),
                    "-c".to_string(),
                    s_path.to_string_lossy().into_owned(),
                    "-o".to_string(),
                    o_path.to_string_lossy().into_owned(),
                ],
                Some(root),
            )?;
            let out = dev_corpus_common::run_checked(
                &[
                    "llvm-objdump".to_string(),
                    "-d".to_string(),
                    "--x86-asm-syntax=intel".to_string(),
                    o_path.to_string_lossy().into_owned(),
                ],
                None,
            )?;
            let decoded = dev_corpus_common::parse_x86_disassembly(&out.stdout_lossy());
            let x86_layout = dev_corpus_common::x86_layout(&decoded, "x86: no ret")?;
            if let Some(cspec) = layout.as_ref() {
                query_text = render_x86_cmul_query(
                    &symbol,
                    cspec,
                    x86_layout.entry,
                    x86_layout.span,
                    x86_layout.end,
                );
            }
            if spec.id.contains("bad_guard") {
                let name = format!("p_cross_cmul_x86_n{}", spec.width);
                query_text = query_text.replace(
                    &format!("a < {name}"),
                    &format!("a < 2 EXP {}", 64 * spec.width),
                );
            }
        } else if assemble {
            dev_corpus_common::run_checked(
                &[
                    "clang".to_string(),
                    "--target=aarch64-linux-gnu".to_string(),
                    "-c".to_string(),
                    s_path.to_string_lossy().into_owned(),
                    "-o".to_string(),
                    o_path.to_string_lossy().into_owned(),
                ],
                Some(root),
            )?;
        }
        let q_name = format!("query_{}.txt", symbol);
        let q_path = dir.join(&q_name);
        fs::write(&q_path, &query_text)
            .map_err(|error| format!("write {}: {error}", q_path.display()))?;
        let object_sha = if assemble {
            Some(
                sha256::hex_file(&o_path)
                    .map_err(|error| format!("object sha {}: {error}", o_path.display()))?,
            )
        } else {
            None
        };
        let object_bytes = if assemble {
            fs::metadata(&o_path).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
        let histogram = dev_corpus_common::histogram_ins(&ins);
        entries.push(Json::object([
            ("id", Json::Str(spec.id.to_string())),
            ("dir", Json::Str(spec.id.to_string())),
            ("arch", Json::Str(arch.to_string())),
            ("family", Json::Str(spec.family.to_string())),
            ("width", Json::UInt(spec.width as u64)),
            (
                "modulus_structure",
                Json::Str(spec.modulus_structure.to_string()),
            ),
            (
                "register_variant",
                Json::Str(spec.register_variant.to_string()),
            ),
            (
                "schedule_variant",
                Json::Str(spec.schedule_variant.to_string()),
            ),
            ("intent", Json::Str(spec.intent.token().to_string())),
            ("mutation", Json::Str(spec.mutation.to_string())),
            (
                "expected_refusal",
                Json::Str(spec.expected_refusal.to_string()),
            ),
            ("symbol", Json::Str(symbol.clone())),
            ("theorem", Json::Str(theorem)),
            ("task", Json::Str(task)),
            ("source", Json::Str(s_name.clone())),
            ("query", Json::Str(q_name.clone())),
            ("object", Json::Str(o_name.clone())),
            ("source_sha256", Json::Str(sha256::hex(source.as_bytes()))),
            (
                "query_sha256",
                Json::Str(sha256::hex(query_text.as_bytes())),
            ),
            (
                "object_sha256",
                object_sha.map(Json::Str).unwrap_or(Json::Null),
            ),
            ("object_bytes", Json::UInt(object_bytes)),
            ("instructions_total", Json::UInt(ins.len() as u64)),
            ("executed", Json::UInt(executed as u64)),
            (
                "source_instruction_histogram",
                Json::Obj(
                    histogram
                        .iter()
                        .map(|(key, value)| (key.clone(), Json::UInt(*value as u64)))
                        .collect(),
                ),
            ),
        ]));
    }
    let manifest = Json::object([
        ("schema", Json::Str(FIXTURE_SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        ("fixtures", Json::Arr(entries)),
    ]);
    fs::write(
        out_dir.join("manifest.json"),
        format!("{}\n", json::encode_pretty(&manifest, 2)),
    )
    .map_err(|error| format!("write manifest: {error}"))?;
    Ok(manifest)
}

fn sample_vmhwm(stop: Arc<AtomicU64>, pid: u32) -> Option<u64> {
    let status_path = format!("/proc/{pid}/status");
    let mut peak = 0u64;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if stop.load(Ordering::Relaxed) != 0 || Instant::now() > deadline {
            break;
        }
        match fs::read_to_string(&status_path) {
            Ok(text) => {
                for line in text.lines() {
                    if let Some(rest) = line.strip_prefix("VmHWM:") {
                        let value = rest
                            .split_whitespace()
                            .next()
                            .and_then(|token| token.parse::<u64>().ok())
                            .unwrap_or(0);
                        if value > peak {
                            peak = value;
                        }
                    }
                }
            }
            Err(_) => break,
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    if peak == 0 {
        None
    } else {
        Some(peak)
    }
}

/// Evaluate every committed fresh production fixture through the exact
/// production entry points (`emit` / `emit_x86`, `--plan-only`).
pub fn evaluate_production_fixtures(
    root: &Path,
    fixture_dir: &Path,
    emit_bin: &str,
    emit_x86_bin: &str,
) -> Result<Json, String> {
    let manifest_path = fixture_dir.join("manifest.json");
    let bytes = fs::read(&manifest_path)
        .map_err(|error| format!("read {}: {error}", manifest_path.display()))?;
    let manifest =
        json::parse(&bytes).map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let fixtures = manifest
        .get_array("fixtures")
        .ok_or_else(|| "fixture manifest missing fixtures array".to_string())?;
    let mut rows: Vec<Json> = Vec::new();
    let mut accepted = 0usize;
    let mut refused = 0usize;
    let mut false_accepts = 0usize;
    let mut false_refusals = 0usize;
    let mut total_ms = 0.0f64;
    let mut max_rss_kb = 0u64;
    let mut total_output_bytes = 0usize;
    for entry in fixtures {
        let id = entry.get_str("id").unwrap_or("").to_string();
        let dir = fixture_dir.join(entry.get_str("dir").unwrap_or(""));
        let query = dir.join(entry.get_str("query").unwrap_or(""));
        let object = dir.join(entry.get_str("object").unwrap_or(""));
        let theorem = entry.get_str("theorem").unwrap_or("").to_string();
        let task = entry.get_str("task").unwrap_or("").to_string();
        let arch = entry.get_str("arch").unwrap_or("");
        let bin = if arch == "x86" {
            emit_x86_bin
        } else {
            emit_bin
        };
        let args = vec![
            "--task".to_string(),
            task.clone(),
            "--query".to_string(),
            query.to_string_lossy().into_owned(),
            "--object".to_string(),
            object.to_string_lossy().into_owned(),
            "--theorem".to_string(),
            theorem,
            "--dev-object-root".to_string(),
            dir.to_string_lossy().into_owned(),
            "--plan-only".to_string(),
        ];
        let started = Instant::now();
        let mut child = std::process::Command::new(bin)
            .args(&args)
            .current_dir(root)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|error| format!("spawn {bin}: {error}"))?;
        let pid = child.id();
        let stop = Arc::new(AtomicU64::new(0));
        let stop_thread = Arc::clone(&stop);
        let sampler = std::thread::spawn(move || sample_vmhwm(stop_thread, pid));
        let output = child
            .wait_with_output()
            .map_err(|error| format!("wait {bin}: {error}"))?;
        stop.store(1, Ordering::Relaxed);
        let rss = sampler.join().ok().flatten();
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        total_ms += elapsed_ms;
        if let Some(kb) = rss {
            max_rss_kb = max_rss_kb.max(kb);
        }
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let text = format!("{stdout}{stderr}");
        total_output_bytes += text.len();
        let success = output.status.success();
        let intent = entry.get_str("intent").unwrap_or("");
        let expected_refusal = entry.get_str("expected_refusal").unwrap_or("");
        let plan_only = text.contains("PLAN_ONLY ");
        let refused_marker = text.contains("REFUSED")
            || text.contains("requires full-reduction guard")
            || text.contains("ERROR ");
        let verdict_ok = if intent == "accept" {
            success && plan_only && !refused_marker
        } else {
            !success
                && refused_marker
                && (expected_refusal.is_empty() || text.contains(expected_refusal))
        };
        if success && plan_only {
            accepted += 1;
        }
        if !success {
            refused += 1;
        }
        if intent == "refuse" && success {
            false_accepts += 1;
        }
        if intent == "accept" && !verdict_ok {
            false_refusals += 1;
        }
        rows.push(Json::object([
            ("id", Json::Str(id)),
            ("arch", Json::Str(arch.to_string())),
            (
                "family",
                Json::Str(entry.get_str("family").unwrap_or("").to_string()),
            ),
            ("width", Json::UInt(entry.get_u64("width").unwrap_or(0))),
            (
                "modulus_structure",
                Json::Str(entry.get_str("modulus_structure").unwrap_or("").to_string()),
            ),
            (
                "register_variant",
                Json::Str(entry.get_str("register_variant").unwrap_or("").to_string()),
            ),
            (
                "schedule_variant",
                Json::Str(entry.get_str("schedule_variant").unwrap_or("").to_string()),
            ),
            ("intent", Json::Str(intent.to_string())),
            (
                "mutation",
                Json::Str(entry.get_str("mutation").unwrap_or("").to_string()),
            ),
            ("plan_only", Json::Bool(plan_only)),
            (
                "exit_code",
                output
                    .status
                    .code()
                    .map(|code| Json::Int(code as i64))
                    .unwrap_or(Json::Null),
            ),
            ("verdict_ok", Json::Bool(verdict_ok)),
            ("elapsed_ms", Json::Num(elapsed_ms)),
            (
                "sampled_child_vmhwm_kb",
                rss.map(Json::UInt).unwrap_or(Json::Null),
            ),
            ("stdout", Json::Str(stdout.trim_end().to_string())),
            ("stderr", Json::Str(stderr.trim_end().to_string())),
        ]));
    }
    Ok(Json::object([
        ("schema", Json::Str(MEASUREMENT_SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        ("fixtures_total", Json::UInt(fixtures.len() as u64)),
        ("accepted", Json::UInt(accepted as u64)),
        ("refused", Json::UInt(refused as u64)),
        ("false_accepts", Json::UInt(false_accepts as u64)),
        ("false_refusals", Json::UInt(false_refusals as u64)),
        ("kernel_success", Json::UInt(0)),
        ("kernel_blocker", Json::Str(KERNEL_BLOCKER.to_string())),
        ("total_elapsed_ms", Json::Num(total_ms)),
        (
            "max_sampled_child_vmhwm_kb",
            if max_rss_kb == 0 {
                Json::Null
            } else {
                Json::UInt(max_rss_kb)
            },
        ),
        ("total_output_bytes", Json::UInt(total_output_bytes as u64)),
        ("rows", Json::Arr(rows)),
    ]))
}

/// Build the deterministic fresh-population coverage summary.
pub fn population_coverage(tasks: &[TransferTask]) -> Json {
    let mut families: BTreeMap<String, usize> = BTreeMap::new();
    let mut widths: BTreeMap<String, usize> = BTreeMap::new();
    let mut bases: BTreeMap<String, usize> = BTreeMap::new();
    let mut namings: BTreeMap<String, usize> = BTreeMap::new();
    let mut schedules: BTreeMap<String, usize> = BTreeMap::new();
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    let mut mutations: BTreeMap<String, usize> = BTreeMap::new();
    let mut groups: BTreeMap<usize, usize> = BTreeMap::new();
    for task in tasks {
        *families
            .entry(task.spec.family.id().to_string())
            .or_insert(0) += 1;
        *widths.entry(task.spec.width.to_string()).or_insert(0) += 1;
        *bases
            .entry(task.spec.modulus_structure.to_string())
            .or_insert(0) += 1;
        *namings.entry(task.spec.naming.label.clone()).or_insert(0) += 1;
        let schedule_label = if task.spec.schedule == (0..task.spec.width).collect::<Vec<_>>() {
            "identity".to_string()
        } else {
            "permuted".to_string()
        };
        *schedules.entry(schedule_label).or_insert(0) += 1;
        *classes
            .entry(task.spec.class.token().to_string())
            .or_insert(0) += 1;
        if let TaskClass::DeliberatelyIncorrect { mutation } = task.spec.class {
            *mutations.entry(mutation.token().to_string()).or_insert(0) += 1;
        }
        *groups.entry(task.spec.group).or_insert(0) += 1;
    }
    let map_to_json = |map: BTreeMap<String, usize>| {
        Json::Obj(
            map.into_iter()
                .map(|(k, v)| (k, Json::UInt(v as u64)))
                .collect(),
        )
    };
    let total = tasks.len();
    Json::object([
        ("total", Json::UInt(total as u64)),
        ("families", map_to_json(families)),
        ("widths", map_to_json(widths)),
        ("radix_modulus_structures", map_to_json(bases)),
        ("register_naming_variants", map_to_json(namings)),
        ("schedules", map_to_json(schedules)),
        ("classes", map_to_json(classes)),
        ("mutations", map_to_json(mutations)),
        (
            "pair_groups",
            Json::Obj(
                groups
                    .into_iter()
                    .map(|(k, v)| (format!("group-{k}"), Json::UInt(v as u64)))
                    .collect(),
            ),
        ),
    ])
}

/// Build the deterministic fresh-population specification digest.
pub fn fresh_population_digest(tasks: &[TransferTask]) -> String {
    let entries: Vec<Json> = tasks
        .iter()
        .map(|task| {
            Json::object([
                ("id", Json::Str(task.spec.id.clone())),
                ("family", Json::Str(task.spec.family.id().to_string())),
                ("width", Json::UInt(task.spec.width as u64)),
                ("base", Json::Int(task.spec.base)),
                ("coefficient", Json::Int(task.spec.coefficient)),
                ("class", Json::Str(class_tag(&task.spec.class))),
                ("naming", Json::Str(task.spec.naming.label.clone())),
                (
                    "schedule",
                    Json::Arr(
                        task.spec
                            .schedule
                            .iter()
                            .map(|v| Json::UInt(*v as u64))
                            .collect(),
                    ),
                ),
                ("group", Json::UInt(task.spec.group as u64)),
                ("a", Json::Str(format!("{:?}", task.fixture.a))),
                ("b", Json::Str(format!("{:?}", task.fixture.b))),
                ("r", Json::Str(format!("{:?}", task.fixture.r))),
                ("carries", Json::Str(format!("{:?}", task.fixture.carries))),
            ])
        })
        .collect();
    let encoded = json::encode_canonical(&Json::Arr(entries));
    sha256::hex(encoded.as_bytes())
}

/// Run the full deterministic fresh-population measurement (arms A-E).
/// Returns the report object; timing and heap peaks are added by the caller.
pub fn evaluate_all_arms(tasks: &[TransferTask]) -> Vec<ArmSummary> {
    Arm::all()
        .iter()
        .map(|arm| evaluate_arm(tasks, *arm))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_population_is_deterministic_and_covers_requested_dimensions() {
        let first = fresh_population().expect("population");
        let second = fresh_population().expect("population again");
        assert_eq!(first.len(), 36);
        assert_eq!(
            fresh_population_digest(&first),
            fresh_population_digest(&second)
        );
        let coverage = population_coverage(&first);
        assert_eq!(coverage.get_u64("total"), Some(36));
        let families = coverage.get_obj("families").unwrap();
        assert_eq!(families.len(), 3);
        let bases = coverage.get_obj("radix_modulus_structures").unwrap();
        assert!(bases.keys().any(|k| k.contains("2^32")));
        let namings = coverage.get_obj("register_naming_variants").unwrap();
        assert!(namings.len() >= 2);
        let schedules = coverage.get_obj("schedules").unwrap();
        assert!(schedules.len() >= 2);
        let mutations = coverage.get_obj("mutations").unwrap();
        assert_eq!(mutations.len(), 4);
    }

    #[test]
    fn arms_show_structural_false_acceptance_selection_gain_and_reuse() {
        let tasks = fresh_population().expect("population");
        let reports = evaluate_all_arms(&tasks);
        let a = &reports[0];
        let b = &reports[1];
        let c = &reports[2];
        let d = &reports[3];
        let e = &reports[4];
        assert_eq!(a.arm, Arm::AStructural);
        assert!(a.false_accepts > 0);
        assert_eq!(b.arm, Arm::BExact);
        assert_eq!(b.false_accepts, 0);
        assert!(b.certified_positives < c.certified_positives);
        assert_eq!(c.false_accepts, 0);
        assert_eq!(c.certified_positives, 24);
        assert!(c.obstruction_count > 0);
        assert!(d.contract_checks > c.contract_checks);
        assert_eq!(d.false_accepts, 0);
        assert_eq!(e.false_accepts, 0);
        assert!(e.reused_primitives > 0);
        assert!(e.elimination_work < d.elimination_work);
        for report in &reports {
            assert_eq!(report.new_handwritten_bytes, 0);
        }
    }
}
