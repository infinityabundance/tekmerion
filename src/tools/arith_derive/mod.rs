//! Derive the conservation invariant from the decoded arithmetic transition.
//!
//! The invariant used to be a formatted string inside the three arithmetic
//! renderers (`arith_close_arm`, `arith_close_x86`, `arith_close_x86_sub`).
//! This module performs the reviewer's *derive rather than render* step:
//!
//!  * [`lift_step`] reads the decoded loop body and produces a typed
//!    [`StepEquation`] -- the per-iteration carry recurrence (T11.6.1).  The
//!    arithmetic form comes from [`crate::tools::derive`]'s instruction
//!    semantics, the operand names from the decoded instruction, and the
//!    carry encoding from [`CarryEncoding`];
//!  * [`StepEquation::sum`] weights the step equation by `B^j`, sums over
//!    `j < i` and telescopes the carries to `B^i c_i - c_0`; with the initial
//!    `c_0 = 0` established, this is the fixed-`k` aggregate (T11.6.2).  When
//!    that equality is not established, [`StepEquation::sum_with_initial`]
//!    retains the `c_0` boundary term instead of assuming it away (T11.17.3).
//!    The result is a typed [`InvariantTerm`], not a string;
//!  * [`InvariantTerm::render_with`] is the single renderer that turns the
//!    typed term into HOL text (T11.6.3).
//!
//! The lift refuses (`LiftRefusal`) rather than guessing: a body with two
//! independent carry-writing instructions does not determine a single stored
//! value (T11.17.1), and a mask materialisation is recognised from operand
//! equality and a reaching definition, never from the mnemonic alone
//! (T11.17.4).
//!
//! Nothing here knows a routine name, a curve, or a theorem.  The only tables
//! consulted are the existing decoded semantics in [`crate::tools::derive`].
//!
//! # Orientation
//!
//! The step equation is *not* selected by "is it subtraction".  A decoded
//! addition computes `z + B*c_out = x + y + c_in`, so the destination limb sits
//! on the left; a decoded subtraction computes `x + B*b_out = z + y + b_in`, so
//! the minuend sits on the left.  Summing with weight `B^j` and telescoping
//! therefore yields, respectively,
//!
//! ```text
//! add:  B^i c_i + Z_i = A_i + B_i + c_0
//! sub:  B^i b_i + A_i = Z_i + B_i + c_0
//! ```
//!
//! where the trailing `c_0` is the pre-loop boundary; it is omitted only when
//! the initialisation obligation has established `c_0 = 0`.  The mathematical
//! carry/borrow is rendered from [`CarryEncoding`] (ARM `SBCS` stores *no
//! borrow*, so the borrow is `bitval(~C)`; ARM `ADCS` and both x86 forms store
//! the carry/borrow directly).

mod ablation;
mod accumulator;
mod branch;
mod carry_graph;
mod certification;
mod check;
mod cmadd;
mod cmadd_frame;
mod cmadd_primitives;
mod coarsen;
mod compact_certificate;
mod configs;
mod conjecture_refinement;
mod construct;
mod defect;
mod destination;
mod egraph;
mod eliminate;
pub(crate) mod exact_int;
mod exit_frame;
mod expr;
mod flags;
mod fold;
mod frame;
mod ghost;
mod history;
mod induction;
mod inner_addend;
mod inverse;
mod library_fact;
mod lift;
mod linear_certificate;
mod literal_word;
mod madd_library;
mod mont_calculus;
mod mont_unguarded_primitives;
mod montgomery;
mod multiflag;
mod multiscale;
mod normal_forms;
mod partition;
mod pass_close;
mod pass_close_primitives;
mod pass_conservation;
mod positional;
mod product_lattice_bridge;
mod range;
pub mod range_engine;
mod relational_canonical;
mod relational_ct;
mod relational_ir;
mod relationship_discovery;
mod remainder;
mod returned;
mod scalar_calculus;
mod schedule;
mod sequential;
mod signature;
mod signed_product;
mod solve;
mod state_transition;
mod structured_answer;
mod sum;
mod v4_contract;
mod weighted_sum;

pub use ablation::*;
pub use accumulator::*;
pub use branch::*;
pub use carry_graph::*;
pub use certification::*;
pub use check::*;
pub use cmadd::{
    cmadd_assembled_answer_from_repo, cmadd_assembled_answer_with_frame_and_normalizers_from_repo,
    cmadd_assembled_answer_with_frame_from_repo, cmadd_kept_read_normalizers,
    cmadd_library_from_repo, cmadd_library_with_frame_and_normalizers_from_repo,
    cmadd_library_with_frame_from_repo, cmadd_m1_library, cmadd_order_roles, cmadd_register_roles,
    cmadd_route_tactic_from_repo, cmadd_span_bound_lemma, let_chain_from_script, CmaddOrderRoles,
    CmaddRegisterRoles, CmaddRoles, CmaddTacticParams, CMADD_FIXED_ABI_REGS, CMADD_LIBRARY_SCRIPT,
    CMADD_M1_LIBRARY_SCRIPT, CMADD_MAX_CODE_SPAN, CMADD_TACTIC_TEMPLATE,
};
pub use cmadd_frame::{CmaddFrameRegister, CmaddKeptReadFrame};
pub use cmadd_primitives::{
    render_bindings as render_cmadd_bindings, CaptureOperator, CmaddPrimitive,
};
pub use coarsen::*;
pub use compact_certificate::{
    build_synthetic_certificate, check_certificate, check_serialized, inverse_odd_u64,
    synthetic_modulus, CertificateSizeAccounting, ChainCheckSummary, CheckedCompactCertificate,
    CompactCertificate, CompactCertificateRefusal, LimbBoundary, LimbChainChecker,
    LimbLocalOperation, LimbModulusRelation, LimbSideCondition, LocalLimbStep, LocalLinkObligation,
    SparseCheckFootprint, CERTIFICATE_SCHEMA, LIMB_BASE, LIMB_BITS, LOCAL_CARRY_BOUND_LIMIT,
};
pub use configs::*;
pub use conjecture_refinement::{
    countermodel_refinement_causal_control, refine_failed_candidate,
    refine_failed_candidate_controlled, refine_refused_decision,
    refine_refused_decision_controlled, refine_refused_dispositions_with_countermodels,
    run_countermodel_refinement_workload, synthesize_exact_countermodel, AcceptedRefinement,
    CandidateAxisComparison, CausalControlComparison, CausalControlDelta, CausalControlMetrics,
    ConditionalGuard, CounterexampleGuidance, CounterexampleWitness, CountermodelRefinementRecord,
    CountermodelRefinementWorkload, CountermodelSearchBudget, CountermodelStatus,
    ExactCountermodel, RefinementAttempt, RefinementAttemptOutcome, RefinementAxis,
    RefinementBudget, RefinementCandidate, RefinementDiagnostics, RefinementRecord,
    RefinementRefusal, RefinementStatus, RefinementTrigger,
};
pub use construct::*;
pub use defect::*;
pub use destination::*;
pub use egraph::*;
pub use eliminate::*;
pub use exact_int::*;
pub use exit_frame::*;
pub use expr::*;
pub use flags::*;
pub use fold::*;
pub use frame::*;
pub use ghost::*;
pub use history::*;
pub use induction::*;
pub use inner_addend::*;
pub use inverse::*;
pub use library_fact::{
    LibraryFact, MONT_ENTRY_CARRY, MONT_FOLD_FACTOR, MONT_INVERSE_PRECONDITION, MONT_OUTER_LINEAR,
    NSUM_FACTOR, NSUM_LMUL, NSUM_LMUL_WEIGHTED,
};
pub use lift::*;
pub use linear_certificate::{
    classify_obstruction, conclusion_lemma, find_certificate, find_certificate_with_budgets,
    find_obstruction, find_obstruction_with_budgets, find_obstruction_with_context,
    obstruction_witness_with_budgets, render_combination, render_conclusion_step,
    render_scaled_certificate, required_relationships, required_relationships_with_budgets,
    required_relationships_with_context, required_relationships_with_context_and_budgets,
    BudgetExceeded, BudgetKind, Budgets, Certificate, Fraction, LinearForm, Obstruction,
    ObstructionClass, ObstructionContext, ObstructionRefusal, ObstructionWitness,
    RequiredRelationship, RequiredRelationshipStep, RequiredRelationships,
};
pub use literal_word::*;
pub use madd_library::{
    madd_library_from_repo, madd_library_from_repo_for_state, madd_library_from_sources,
    parse_blocks, parse_blocks_with_definitions, LemmaBlock, MADD_BRIDGE_X86_SCRIPT,
    MADD_CORE_SCRIPT, MADD_PRELUDE_SCRIPT, MADD_PRELUDE_X86_SCRIPT, MADD_ROOTS,
};
pub use mont_calculus::*;
pub use mont_unguarded_primitives::*;
pub use montgomery::{
    certify_machine_transition, check_symbolic_transport, falsify_small_radix,
    guarded_source_is_zero_when_taken, telescope_check, weighted_transport_contribution,
    CombinedAccumulator, CombinedPass, EntryCancellation, FirstLimbComposition,
    InversePrecondition, KernelTheorem, MachineCertification, MachineCertificationRefusal,
    MachineTransitionRefusal, SmallRadixCounterexample, SymbolicTransportRefusal,
    SymbolicTransportVerdict, TelescopeVerdicts,
};
pub use multiflag::*;
pub use multiscale::*;
pub use normal_forms::*;
pub use partition::{is_deleted_sum, is_weighted_atom, MemoryPartition};
pub use pass_close::{append_to_assembled_answer, PASS_CLOSE_TACTIC};
pub use pass_close_primitives::{render_bindings, PassClosePrimitive};
pub use pass_conservation::*;
pub use positional::*;
pub use product_lattice_bridge::{
    parse_recognition as parse_product_lattice_recognition,
    recognition_json as product_lattice_recognition_json, recognize_decoded_instructions,
    recognize_file as recognize_product_lattice_file,
    recognize_source as recognize_product_lattice_source,
    recognize_source_for_arch as recognize_product_lattice_source_for_arch, DecodedInstruction,
    LatticeKind, ProductLatticeRecognition,
};
pub use range::{
    assess_window, terminal_carry_max, AccumulatorDerivation, Bound as RangeBound, DiagonalExtent,
    RangeFact, RangeObligation, RangeRefusal, RangeReplay, SymbolTable, SymbolicExpr,
    WindowAssessment, WindowVerdict, LIMB_BASE_BITS,
};
pub use range_engine::{
    derive_range_bound, go_adx_bounds, go_adx_bounds_without_conservation, go_generic_bounds,
    montgomery_top_carry, x86_madd_bounds, BoundSource, CertificateState, ConservationIdentity,
    EngineRefusal, GoAdxBounds, GoAdxSymbols, GoGenericBounds, GoGenericSymbols, Interval,
    MontgomeryTopCarry, Poly, RangeAnswer, RangeBound as EngineBound, RangeCertificate,
    RangeEngine, RangeObligation as EngineRangeObligation, RangeSubject, RefusalKind,
    X86MaddBounds, GO_ADX_LIMBS,
};
pub use relational_canonical::{
    carry_relation_from_step_equation, emit_preflight, CanonicalEmissionForm, CanonicalRefusal,
    CanonicalRelationSet, CanonicalTransitionForm,
};
pub use relational_ct::*;
pub use relational_ir::*;
pub use relationship_discovery::{
    discover_relationships, discover_relationships_from_semantics,
    discover_relationships_from_semantics_with_budgets, discover_relationships_with_budgets,
    discover_relationships_with_candidates, discover_relationships_with_verifier,
    generate_candidates_from_semantics, AdoptedRelationship, CandidateDecisionRecord,
    CandidateDisposition, CandidateOutcome, CandidateStatus, CarryBoundCertificate,
    DiscoveredRelationships, MachineSemantics, RecurrenceStep, RelationshipCandidate,
    RelationshipClass, RelationshipDiscoveryStep, RelationshipRefusal, RelationshipVerifier,
    SuppliedNonnegativityWitness, VerificationEvidence, VerificationOutcome,
};
pub use remainder::*;
pub use returned::{derive_return_transition, ReturnTransition};
pub use scalar_calculus::*;
pub use schedule::*;
pub use sequential::*;
pub use signature::*;
pub use signed_product::*;
pub use solve::*;
pub use state_transition::{
    compose_transitions, decode_double_shift_step, decode_general_register_operand,
    decode_register_copy_step, decode_step_transition, decode_zeroing_step, CertifiedTransition,
    DecodedOperand, DecodedOperation, DoubleShiftDirection, DoubleShiftEffect, RegisterCopyEffect,
    StateAtom, StateRole, SymbolicTerm, TransitionCertificate, TransitionDischarge,
    TransitionRefusal, TransitionRelation, ZeroingEffect, ZeroingIdiom,
};
pub use structured_answer::{
    BridgeBinding, ExceptionHandler, RoleBoundRegisterLists, SpanBoundOperator, StructuredAnswer,
    COMMITTED_LIBRARY_SPAN,
};
pub use sum::*;
pub use v4_contract::{
    derive_v4_mont_contract, validate_derivation as validate_v4_mont_derivation, V4MontDerivation,
    V4MontRefusal,
};
pub use weighted_sum::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::derive::{Form, Step};
    use crate::tools::proof_ir::{Bound, CarryEncoding, MemoryRegion, ProofObligation};
    use crate::tools::verdict::{adjudicate, ExpectedTheorem};

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            1,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    fn arrays() -> Arrays<'static> {
        Arrays {
            a: "a",
            b: "b",
            z: "z",
        }
    }

    fn preamble_witness() -> ZeroCarryWitness {
        let obligation =
            ProofObligation::preamble_zero_carry("CF", 1, MemoryRegion::limbs("z", Bound::Zero));
        ZeroCarryWitness::from_preamble_obligation(
            &obligation,
            ProgramPointId::preamble(),
            StateVersionId::initial(),
        )
        .expect("the typed preamble obligation establishes c_0 = 0")
    }

    const KERNEL_OBJECT: &str = "69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1";

    fn kernel_witness() -> ZeroCarryWitness {
        let boundary = ProgramPointId::preamble();
        let state = StateVersionId::initial();
        let obligation = ObligationId::preamble_initialization();
        let init = InitialisationObligation::new(boundary.clone(), state.clone());
        let source = SemanticContextId::of_initialisation(&init);
        let conclusion = init.proposition_digest();
        let transcript = format!(
            "===VERDICT=== status=checked theorem=PREAMBLE_ZERO_CONFIRMED \
             conclusion_sha256={} hyp=0 frees=0 axiom_mask=1,2,3 \
             object_sha256={KERNEL_OBJECT}\n",
            conclusion.as_str()
        );
        let expected = ExpectedTheorem::new(
            "PREAMBLE_ZERO_CONFIRMED",
            conclusion.as_str(),
            KERNEL_OBJECT,
        )
        .with_source(source.as_str());
        let verdict = adjudicate(Some(0), true, &transcript, &expected, b"preamble answer")
            .expect("a checked verdict");
        ZeroCarryWitness::from_checked_verdict(&verdict, obligation, boundary, state)
            .expect("the verdict binds the declared obligation/boundary/state")
    }

    fn arm_add() -> StepEquation {
        lift_step(Arch::Arm, &[step("adcs", &["x4", "x4", "x8"])]).expect("adcs lifts")
    }

    fn two_write_chain() -> (StepEquation, StepEquation) {
        let carry = |name: &str| CarryTerm {
            register: name.to_string(),
            encoding: CarryEncoding::BooleanFlag,
            origin: CarryOrigin::Synthetic,
        };
        let first = StepEquation {
            arch: Arch::Arm,
            form: Form::Add,
            result: "t".to_string(),
            left: "x".to_string(),
            right: "y".to_string(),
            carry_in: Some(carry("c0")),
            carry_out: Some(carry("c1")),
            word: None,
        };
        let second = StepEquation {
            arch: Arch::Arm,
            form: Form::Add,
            result: "z".to_string(),
            left: "t".to_string(),
            right: "w".to_string(),
            carry_in: Some(carry("c1")),
            carry_out: Some(carry("c2")),
            word: None,
        };
        (first, second)
    }

    #[test]
    fn an_adcs_lifts_to_the_add_recurrence() {
        let body = vec![step("adcs", &["x4", "x4", "x8"])];
        let equation = lift_step(Arch::Arm, &body).expect("adcs lifts");
        assert_eq!(equation.form, Form::Add);
        assert_eq!(
            equation.recurrence().lhs,
            vec![Role::Result, Role::CarryOut]
        );
        assert_eq!(
            equation.recurrence().rhs,
            vec![Role::Left, Role::Right, Role::CarryIn]
        );
        let carry_in = equation
            .carry_in
            .as_ref()
            .expect("adcs reads and writes CF");
        assert_eq!(carry_in.register, "CF");
        assert_eq!(carry_in.encoding, CarryEncoding::BooleanFlag);
    }

    #[test]
    fn a_chain_without_a_carry_is_refused() {
        let body = vec![step("add", &["x4", "x4", "x8"])];
        assert_eq!(
            lift_step(Arch::Arm, &body),
            Err(LiftRefusal::NoArithmeticStep)
        );
    }

    #[test]
    fn conflicting_forms_are_refused() {
        let body = vec![
            step("adcs", &["x4", "x4", "x8"]),
            step("sbcs", &["x5", "x5", "x9"]),
        ];
        assert_eq!(
            lift_step(Arch::Arm, &body),
            Err(LiftRefusal::AmbiguousForm { candidates: 2 })
        );
    }

    // T11.21.1: a 32-bit operand squared is 2^64, exactly.  In `i64` this is the
    // wrapping zero; the exact coefficient must be neither zero nor negative.
    #[test]
    fn the_square_of_two_to_the_thirty_two_is_exact() {
        let root = BasePoly::constant(1 << 32);
        let square = root.mul(&root);
        assert!(!square.is_zero(), "2^32 squared must not wrap to zero");
        assert_eq!(square.leading_sign(), 1, "the square is positive");
        assert_eq!(
            square
                .coefficient(0)
                .expect("a Z[B] square has Z[B] coefficients")
                .to_string(),
            "18446744073709551616",
            "2^64 is 18446744073709551616, not 0 and not negative"
        );
    }

    // T11.21.1: `B = 2^64`, so `B^2 = 2^128`.  The coefficient type must
    // represent it exactly; `madd`'s product channel needs coefficients this
    // large.
    #[test]
    fn b_squared_is_two_to_the_128() {
        let b = ExactInt::from_u128(1u128 << 64);
        let b_squared = b.mul(&b);
        assert_eq!(
            b_squared.to_string(),
            "340282366920938463463374607431768211456",
            "B^2 = 2^128 must be exact"
        );
        let polynomial = BasePoly::from_exact_coeffs(vec![b_squared.clone()]);
        assert_eq!(
            polynomial
                .coefficient(0)
                .expect("a Z[B] polynomial has Z[B] coefficients"),
            b_squared
        );
        assert_eq!(polynomial.leading_sign(), 1);
        // The same representation handles signs and comparison exactly.
        assert_eq!(
            ExactInt::from_i64(5)
                .sub(&ExactInt::from_i64(7))
                .to_string(),
            "-2"
        );
        assert!(ExactInt::from_i64(-3) < ExactInt::from_i64(2));
    }

    // T11.21.1: the two-write composition's `B-1` coefficient is the polynomial
    // `[-1, +1]`; evaluated at `B = 2^64` it is `2^64 - 1`, which is larger than
    // `i64::MAX`, so it cannot be a wrapped fixed-width value.
    #[test]
    fn the_composed_coefficient_b_minus_one_is_exact() {
        let (first, second) = two_write_chain();
        let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
        let coefficient = composed
            .relation
            .coefficient(&Quantity::carry_label("c1"))
            .expect("the shared carry has a combined coefficient");
        let coeffs = coefficient
            .coeffs()
            .expect("the composed coefficient is Z[B]");
        assert_eq!(
            coeffs,
            [ExactInt::from_i64(-1), ExactInt::from_i64(1)],
            "the coefficient is the polynomial B-1"
        );
        let b = ExactInt::from_u128(1u128 << 64);
        let evaluated = coeffs[0].add(&coeffs[1].mul(&b));
        assert_eq!(
            evaluated.to_string(),
            "18446744073709551615",
            "(B-1) = 2^64 - 1 is exact"
        );
        assert_eq!(coefficient.leading_sign(), 1);
        assert!(!coefficient.is_zero());
    }

    // T11.21.1: a coefficient larger than `i64::MAX` round-trips through the
    // certificate.  The checker recomputes with the exact integers and accepts
    // only when the large value is reproduced exactly.
    #[test]
    fn a_polynomial_larger_than_i64_round_trips_through_the_certificate() {
        let b = ExactInt::from_u128(1u128 << 64);
        let huge = b.mul(&b); // 2^128 > i64::MAX
        let quantity = Quantity::value("x");
        let equation = CertificateEquation {
            label: "first".to_string(),
            terms: vec![CertificateTerm {
                quantity: quantity.clone(),
                coefficient: BasePoly::from_exact_coeffs(vec![huge.clone()]),
            }],
        };
        let multiplier = BasePoly::constant(2);
        let result = CertificateEquation {
            label: "result".to_string(),
            terms: vec![CertificateTerm {
                quantity,
                coefficient: BasePoly::from_exact_coeffs(vec![huge.mul(&ExactInt::from_i64(2))]),
            }],
        };
        let certificate = EliminationCertificate {
            base_bits: 64,
            equations: vec![equation],
            multipliers: vec![multiplier],
            eliminated: Vec::new(),
            result,
            side_conditions: vec![SideCondition::LimbBase { base_bits: 64 }],
        };
        certificate
            .check()
            .expect("the exact coefficient replays through the certificate");
        assert_eq!(
            certificate.result.terms[0]
                .coefficient
                .coefficient(0)
                .expect("the round-tripped coefficient is Z[B]")
                .to_string(),
            "680564733841876926926749214863536422912",
            "2^129 round-trips exactly"
        );
    }

    // T11.21.5: pending in the proof and checked by the kernel are distinct
    // variants, not a `kernel_checked = false` field on one witness.
    #[test]
    fn a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness() {
        let pending = preamble_witness();
        assert!(!pending.is_kernel_checked());
        assert!(pending.theorem().is_none());
        match pending.discharge() {
            Discharge::PendingInProof(obligation) => {
                assert_eq!(obligation.as_str(), "initialization/preamble")
            }
            other => panic!("expected a pending obligation, got {other:?}"),
        }

        let checked = kernel_witness();
        assert!(checked.is_kernel_checked());
        assert!(matches!(checked.discharge(), Discharge::CheckedByKernel(_)));
        assert_eq!(
            checked
                .theorem()
                .expect("the verdict mints a theorem identity")
                .theorem(),
            "PREAMBLE_ZERO_CONFIRMED"
        );
        assert_ne!(pending.discharge(), checked.discharge());
    }

    // T11.21.5: `Established` takes the opaque witness, which names its
    // discharge; the negative half (a hand-built `Established` is a compile
    // error) is pinned by the `compile_fail` doctest on `InitialCarry`.  The
    // positive half omits `c_0`, exactly like the anchor path.
    #[test]
    fn an_established_carry_names_its_discharge_and_omits_c_0() {
        let witness = preamble_witness();
        assert!(matches!(witness.discharge(), Discharge::PendingInProof(_)));
        let equation = arm_add();
        let rendered = equation
            .sum_with_initial(
                CarryValue::from_term(
                    equation
                        .carry_in
                        .as_ref()
                        .expect("the recurrence reads a carry"),
                ),
                InitialCarry::Established(witness),
                Expr::var("i"),
                &arrays(),
            )
            .render();
        assert!(
            !rendered.contains("c_0"),
            "the discharge omits c_0: {rendered}"
        );
    }

    // T11.21.5: `Unestablished` names no discharge, so the boundary term stays
    // and has to be discharged by the caller.
    #[test]
    fn unestablished_retains_c_0() {
        let equation = arm_add();
        let rendered = equation
            .sum_with_initial(
                CarryValue::from_term(
                    equation
                        .carry_in
                        .as_ref()
                        .expect("the recurrence reads a carry"),
                ),
                InitialCarry::Unestablished,
                Expr::var("i"),
                &arrays(),
            )
            .render();
        assert!(
            rendered.contains("c_0"),
            "an unestablished initial carry must retain c_0: {rendered}"
        );
    }
}
