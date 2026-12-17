//! Integration tests for the typed relational / constant-time obligation layer
//! (T11.108.6, XCII.697).
//!
//! The chosen development-corpus component is the straight-line
//! `bignum_demont_dev_n4` routine from
//! `research/dev-corpus/mont/bignum_demont_dev_n4.S` (object
//! `bignum_demont_dev_n4.o`).  Its 25 executed instructions have no
//! control-flow steps and only public pointer addresses (`x0`/`x1`); x2..x6
//! carry secret-derived values.  The test pins the typed obligation record,
//! not a new benchmark or synthesis claim.

use tekmerion::tools::arith_derive::{
    certify_relational_ct, AtomClassification, DataClass, LatencyPolicy, PublicInput,
    PublicInputKind, RelationalCtObligation, RelationalCtObligationClass, RelationalCtRefusal,
    RelationalCtSpec, RelationalStatePair, SecretRelation, StateAtom,
};
use tekmerion::tools::derive::Step;

fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        index,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

fn addressed_step(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
    let mut item = step(index, mnemonic, operands);
    item.address = address;
    item
}

/// The 25 executed instructions of `bignum_demont_dev_n4` (the 26th decoded
/// instruction is the terminal `ret` at `pc + 0x64`).
fn demont_n4_steps() -> Vec<Step> {
    vec![
        step(1, "ldp", &["x2", "x3", "[x1]"]),
        step(2, "ldp", &["x4", "x5", "[x1, #0x10]"]),
        step(3, "movz", &["x7", "#0x8e39"]),
        step(4, "movk", &["x7", "#0x38e3", "lsl #16"]),
        step(5, "movk", &["x7", "#0x9add", "lsl #32"]),
        step(6, "movk", &["x7", "#0x161f", "lsl #48"]),
        step(7, "mov", &["x8", "#0x9"]),
        step(8, "orr", &["x8", "x8", "#0x100000000"]),
        step(9, "mul", &["x2", "x7", "x2"]),
        step(10, "umulh", &["x6", "x2", "x8"]),
        step(11, "subs", &["x3", "x3", "x6"]),
        step(12, "mul", &["x3", "x7", "x3"]),
        step(13, "umulh", &["x6", "x3", "x8"]),
        step(14, "sbcs", &["x4", "x4", "x6"]),
        step(15, "mul", &["x4", "x7", "x4"]),
        step(16, "umulh", &["x6", "x4", "x8"]),
        step(17, "sbcs", &["x5", "x5", "x6"]),
        step(18, "mul", &["x5", "x7", "x5"]),
        step(19, "umulh", &["x6", "x5", "x8"]),
        step(20, "sbcs", &["x2", "x2", "x6"]),
        step(21, "sbcs", &["x3", "x3", "xzr"]),
        step(22, "sbcs", &["x4", "x4", "xzr"]),
        step(23, "sbc", &["x5", "x5", "xzr"]),
        step(24, "stp", &["x2", "x3", "[x0]"]),
        step(25, "stp", &["x4", "x5", "[x0, #0x10]"]),
    ]
}

fn public_inputs() -> Vec<PublicInput> {
    vec![
        PublicInput::new("pc", PublicInputKind::Code, Some("0x68".to_string()))
            .expect("public input"),
        PublicInput::new("z", PublicInputKind::Pointer, None).expect("public input"),
        PublicInput::new("x", PublicInputKind::Pointer, None).expect("public input"),
        PublicInput::new("n", PublicInputKind::Length, Some("4".to_string()))
            .expect("public input"),
    ]
}

fn classifications() -> Vec<AtomClassification> {
    let mut out = Vec::new();
    for register in ["x0", "x1", "x7", "x8"] {
        out.push(
            AtomClassification::new(StateAtom::register(register), DataClass::Public)
                .expect("classification"),
        );
    }
    for register in ["x2", "x3", "x4", "x5", "x6"] {
        out.push(
            AtomClassification::new(StateAtom::register(register), DataClass::Secret)
                .expect("classification"),
        );
    }
    out.push(
        AtomClassification::new(StateAtom::carry(), DataClass::Secret).expect("classification"),
    );
    out
}

fn demont_n4_obligations() -> Vec<RelationalCtObligation> {
    let subject = "bignum_demont_dev_n4";
    vec![
        RelationalCtObligation::new(
            RelationalCtObligationClass::PublicInputInvariant,
            subject,
            "both runs share pc, output pointer z, input pointer x and public length 4",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::SecretDataRelation,
            subject,
            "x2..x6 are independent secret-derived atoms across the two runs",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::AddressIndependence,
            subject,
            "every memory address is computed only from explicit public x0/x1 pointer registers",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::MemoryAccessIndependence,
            subject,
            "the four loads and four stores have fixed public addresses and sizes",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::InstructionScheduleInvariance,
            subject,
            "the decoded 25-step straight-line schedule has no secret-dependent path",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::FixedLatencyClass,
            subject,
            "each decoded mnemonic is explicitly fixed-latency under the named policy; this is the same assumption made by the prelude uarch_event model",
        )
        .expect("obligation"),
    ]
}

fn demont_n4_latency() -> LatencyPolicy {
    LatencyPolicy::new(
        "arm64-base-integer-fixed-latency-model",
        [
            "ldp", "movz", "movk", "mov", "orr", "mul", "umulh", "subs", "sbcs", "sbc", "stp",
        ],
        Vec::<String>::new(),
    )
    .expect("latency policy")
}

fn demont_n4_spec() -> RelationalCtSpec {
    let state = RelationalStatePair::new(
        "run-a",
        "run-b",
        public_inputs(),
        vec![
            StateAtom::register("x0"),
            StateAtom::register("x1"),
            StateAtom::register("x7"),
            StateAtom::register("x8"),
        ],
        SecretRelation::Independent {
            atoms: vec![
                StateAtom::register("x2"),
                StateAtom::register("x3"),
                StateAtom::register("x4"),
                StateAtom::register("x5"),
                StateAtom::register("x6"),
            ],
        },
    )
    .expect("state pair");
    RelationalCtSpec::new(
        "bignum_demont_dev_n4",
        state,
        classifications(),
        demont_n4_obligations(),
        demont_n4_latency(),
    )
    .expect("spec")
}

#[test]
fn straight_line_demont_dev_corpus_component_certifies() {
    let steps = demont_n4_steps();
    let spec = demont_n4_spec();
    let certificate = certify_relational_ct("arm", &steps, &spec).expect("certificate");
    assert_eq!(certificate.steps_checked, 25);
    assert_eq!(certificate.component, "bignum_demont_dev_n4");
    assert!(certificate
        .required
        .contains(&RelationalCtObligationClass::AddressIndependence));
    assert!(certificate
        .required
        .contains(&RelationalCtObligationClass::MemoryAccessIndependence));
    assert!(!certificate
        .required
        .contains(&RelationalCtObligationClass::ControlFlowIndependence));
    assert!(!certificate
        .required
        .contains(&RelationalCtObligationClass::FlagPathIndependence));
    for required in &certificate.required {
        assert!(
            certificate
                .discharged
                .iter()
                .any(|discharge| discharge.class == *required),
            "missing discharge for {}",
            required.token()
        );
    }
    assert_eq!(
        certificate.fingerprint(),
        certify_relational_ct("arm", &steps, &spec)
            .expect("certificate")
            .fingerprint()
    );
    assert!(certificate.render().contains("bignum_demont_dev_n4"));
}

#[test]
fn dev_corpus_component_refuses_missing_explicit_obligation() {
    let mut spec = demont_n4_spec();
    spec.obligations.retain(|obligation| {
        obligation.class() != RelationalCtObligationClass::MemoryAccessIndependence
    });
    let refusal = certify_relational_ct("arm", &demont_n4_steps(), &spec)
        .expect_err("missing explicit memory obligation");
    assert!(matches!(
        refusal,
        RelationalCtRefusal::MissingExplicitObligation {
            class: RelationalCtObligationClass::MemoryAccessIndependence,
            ..
        }
    ));
}

#[test]
fn dev_corpus_component_refuses_secret_dependent_address_and_variable_latency() {
    let mut secret_address = demont_n4_spec();
    secret_address
        .state
        .public_atoms
        .retain(|atom| atom != &StateAtom::register("x0"));
    secret_address.state.secret_relation = SecretRelation::Independent {
        atoms: vec![
            StateAtom::register("x0"),
            StateAtom::register("x2"),
            StateAtom::register("x3"),
            StateAtom::register("x4"),
            StateAtom::register("x5"),
            StateAtom::register("x6"),
        ],
    };
    for classification in &mut secret_address.classifications {
        if classification.atom == StateAtom::register("x0") {
            classification.class = DataClass::Secret;
        }
    }
    let refusal = certify_relational_ct("arm", &demont_n4_steps(), &secret_address)
        .expect_err("secret store address");
    assert!(matches!(
        refusal,
        RelationalCtRefusal::SecretDependentAddress { register, .. } if register == "x0"
    ));

    let mut variable_latency = demont_n4_spec();
    variable_latency.latency = LatencyPolicy::new(
        "arm64-with-variable-mul",
        [
            "ldp", "movz", "movk", "mov", "orr", "umulh", "subs", "sbcs", "sbc", "stp",
        ],
        ["mul"],
    )
    .expect("latency policy");
    let refusal = certify_relational_ct("arm", &demont_n4_steps(), &variable_latency)
        .expect_err("variable latency mul");
    assert!(matches!(
        refusal,
        RelationalCtRefusal::VariableLatencyInstruction { mnemonic, .. } if mnemonic == "mul"
    ));
}

/// The 12 decoded instructions of the private loop+select routine
/// `research/dev-corpus/ct-loop/bignum_loop_select_dev_n4.o`.
fn loop_select_steps() -> Vec<Step> {
    vec![
        step(1, "mov", &["x2", "#0x4"]),
        step(2, "mov", &["x3", "x1"]),
        step(3, "mov", &["x4", "x0"]),
        step(4, "ldp", &["x5", "x6", "[x3]"]),
        step(5, "cmp", &["x5", "x6"]),
        step(6, "csel", &["x7", "x5", "x6", "lo"]),
        step(7, "str", &["x7", "[x4]"]),
        step(8, "add", &["x3", "x3", "#0x10"]),
        step(9, "add", &["x4", "x4", "#0x8"]),
        step(10, "sub", &["x2", "x2", "#0x1"]),
        addressed_step(
            11,
            0x28,
            "cbnz",
            &["x2", "0xc <bignum_loop_select_dev_n4+0xc>"],
        ),
        step(12, "ret", &[]),
    ]
}

fn loop_select_spec() -> RelationalCtSpec {
    let state = RelationalStatePair::new(
        "run-a",
        "run-b",
        vec![
            PublicInput::new("pc", PublicInputKind::Code, Some("0x30".to_string()))
                .expect("public input"),
            PublicInput::new("z", PublicInputKind::Pointer, None).expect("public input"),
            PublicInput::new("x", PublicInputKind::Pointer, None).expect("public input"),
            PublicInput::new("n", PublicInputKind::Length, Some("4".to_string()))
                .expect("public input"),
        ],
        vec![
            StateAtom::register("x0"),
            StateAtom::register("x1"),
            StateAtom::register("x2"),
            StateAtom::register("x3"),
            StateAtom::register("x4"),
            StateAtom::register("x30"),
        ],
        SecretRelation::Independent {
            atoms: vec![
                StateAtom::register("x5"),
                StateAtom::register("x6"),
                StateAtom::register("x7"),
            ],
        },
    )
    .expect("state pair");
    let mut classifications = Vec::new();
    for register in ["x0", "x1", "x2", "x3", "x4", "x30"] {
        classifications.push(
            AtomClassification::new(StateAtom::register(register), DataClass::Public)
                .expect("classification"),
        );
    }
    for register in ["x5", "x6", "x7"] {
        classifications.push(
            AtomClassification::new(StateAtom::register(register), DataClass::Secret)
                .expect("classification"),
        );
    }
    classifications.push(
        AtomClassification::new(StateAtom::carry(), DataClass::Secret).expect("classification"),
    );
    let subject = "bignum_loop_select_dev_n4";
    let obligations = vec![
        RelationalCtObligation::new(
            RelationalCtObligationClass::PublicInputInvariant,
            subject,
            "both runs share pc, z, x and the fixed public 4-iteration loop count",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::SecretDataRelation,
            subject,
            "x5..x7 are independent secret-derived atoms across the two runs",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::ControlFlowIndependence,
            subject,
            "control flow is the fixed unrolled loop and terminal ret only",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::LoopControlIndependence,
            subject,
            "the backward cbnz loop branch tests only the public literal counter x2",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::ConditionalSelectionIndependence,
            subject,
            "csel on secret-derived cmp flags is fixed-latency data selection in a fixed instruction/event sequence",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::FlagPathIndependence,
            subject,
            "only the fixed-latency csel reads secret flags; no branch reads them",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::AddressIndependence,
            subject,
            "every memory address is computed only from public x0/x1/x3/x4",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::MemoryAccessIndependence,
            subject,
            "the 4 loop iterations issue fixed public load/store addresses",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::InstructionScheduleInvariance,
            subject,
            "the decoded 12-step static schedule has a public loop bound and no secret path",
        )
        .expect("obligation"),
        RelationalCtObligation::new(
            RelationalCtObligationClass::FixedLatencyClass,
            subject,
            "each decoded mnemonic is explicitly fixed-latency under the named policy",
        )
        .expect("obligation"),
    ];
    let latency = LatencyPolicy::new(
        "arm64-base-integer-fixed-latency-model",
        ["mov", "ldp", "cmp", "csel", "str", "add", "sub", "cbnz", "ret"],
        Vec::<String>::new(),
    )
    .expect("latency policy")
    .require_assumption("csel")
    .expect("require csel assumption")
    .with_assumption(
        "csel",
        "caller-supplied fixed-latency data-selection assumption (ARM DIT-class policy); not proved from hardware",
    )
    .expect("named csel assumption");
    RelationalCtSpec::new(subject, state, classifications, obligations, latency).expect("spec")
}

#[test]
fn loop_and_secret_select_dev_corpus_component_certifies() {
    let steps = loop_select_steps();
    let spec = loop_select_spec();
    let certificate = certify_relational_ct("arm", &steps, &spec).expect("certificate");
    assert_eq!(certificate.steps_checked, 12);
    for class in [
        RelationalCtObligationClass::LoopControlIndependence,
        RelationalCtObligationClass::ConditionalSelectionIndependence,
        RelationalCtObligationClass::ControlFlowIndependence,
        RelationalCtObligationClass::FlagPathIndependence,
    ] {
        assert!(
            certificate.required.contains(&class),
            "missing required {class}"
        );
        assert!(
            certificate
                .discharged
                .iter()
                .any(|discharge| discharge.class == class),
            "missing discharge {class}"
        );
    }
    let rendered = certificate.render();
    assert!(rendered.contains("conditional-selection-independence"));
    assert!(rendered.contains("loop-control-independence"));
    assert!(rendered.contains("latency-assumption(csel)"));
    assert!(rendered.contains("not proved from hardware"));
    assert_eq!(
        certificate.fingerprint(),
        certify_relational_ct("arm", &steps, &spec)
            .expect("certificate")
            .fingerprint()
    );
}

#[test]
fn loop_and_secret_select_dev_corpus_refuses_missing_and_secret_bounds() {
    let steps = loop_select_steps();

    let mut no_selection = loop_select_spec();
    no_selection.obligations.retain(|obligation| {
        obligation.class() != RelationalCtObligationClass::ConditionalSelectionIndependence
    });
    assert!(matches!(
        certify_relational_ct("arm", &steps, &no_selection),
        Err(RelationalCtRefusal::SecretDependentFlagPath { mnemonic, .. }) if mnemonic == "csel"
    ));

    let mut no_loop = loop_select_spec();
    no_loop.obligations.retain(|obligation| {
        obligation.class() != RelationalCtObligationClass::LoopControlIndependence
    });
    assert!(matches!(
        certify_relational_ct("arm", &steps, &no_loop),
        Err(RelationalCtRefusal::MissingExplicitObligation {
            class: RelationalCtObligationClass::LoopControlIndependence,
            ..
        })
    ));

    let mut secret_loop = loop_select_spec();
    secret_loop
        .state
        .public_atoms
        .retain(|atom| atom != &StateAtom::register("x2"));
    if let SecretRelation::Independent { atoms } = &mut secret_loop.state.secret_relation {
        atoms.push(StateAtom::register("x2"));
    }
    for classification in &mut secret_loop.classifications {
        if classification.atom == StateAtom::register("x2") {
            classification.class = DataClass::Secret;
        }
    }
    assert!(matches!(
        certify_relational_ct("arm", &steps, &secret_loop),
        Err(RelationalCtRefusal::SecretDependentLoopBound { mnemonic, .. }) if mnemonic == "cbnz"
    ));

    let mut no_assumption = loop_select_spec();
    no_assumption.latency = LatencyPolicy::new(
        "arm64-base-integer-fixed-latency-model",
        [
            "mov", "ldp", "cmp", "csel", "str", "add", "sub", "cbnz", "ret",
        ],
        Vec::<String>::new(),
    )
    .expect("latency")
    .require_assumption("csel")
    .expect("require assumption");
    assert!(matches!(
        certify_relational_ct("arm", &steps, &no_assumption),
        Err(RelationalCtRefusal::MissingLatencyAssumption { mnemonic, .. }) if mnemonic == "csel"
    ));
}

#[test]
fn functional_correctness_alone_is_refused() {
    let state = demont_n4_spec().state;
    let result = RelationalCtSpec::new(
        "bignum_demont_dev_n4",
        state,
        classifications(),
        Vec::new(),
        demont_n4_latency(),
    );
    assert!(matches!(result, Err(RelationalCtRefusal::EmptyObligations)));
}
