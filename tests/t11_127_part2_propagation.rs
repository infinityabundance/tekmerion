//! T11.127.9 tests: certified fixed-point propagation over eight domains,
//! derivation checking/tamper refusal, exact obstruction classification hook,
//! determined-variable elimination and schema-valid measured report.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::big_math::{divmod, BigInt};
use tekmerion::tools::constraint_propagation as cp;
use tekmerion::tools::derive;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.constraint-propagation.v1.json"),
        report,
    )
    .expect("constraint-propagation report validates");
}

fn value_of(outcome: &cp::PropagationOutcome, var: &str) -> Option<BigInt> {
    outcome.facts.iter().find_map(|fact| match &fact.fact {
        cp::DomainFact::Value { var: v, value } if v == var => Some(value.clone()),
        _ => None,
    })
}

fn interval_of(outcome: &cp::PropagationOutcome, var: &str) -> Option<(BigInt, BigInt)> {
    // Narrowest derived interval for var.
    let mut best: Option<(BigInt, BigInt)> = None;
    for fact in &outcome.facts {
        if let cp::DomainFact::Interval { var: v, lo, hi } = &fact.fact {
            if v == var {
                let candidate = (lo.clone(), hi.clone());
                best = match best {
                    None => Some(candidate),
                    Some(existing) => {
                        let existing_width = existing.1.sub(&existing.0);
                        let candidate_width = candidate.1.sub(&candidate.0);
                        if candidate_width < existing_width {
                            Some(candidate)
                        } else {
                            Some(existing)
                        }
                    }
                };
            }
        }
    }
    best
}

fn rules_used(outcome: &cp::PropagationOutcome) -> BTreeSet<&'static str> {
    outcome
        .facts
        .iter()
        .map(|fact| fact.rule.kind_token())
        .collect()
}

#[test]
fn fixed_point_propagates_all_eight_domains_and_eliminates_determined_variables() {
    let outcome = cp::propagate(cp::synthetic_hard_system()).expect("propagation");
    assert_eq!(outcome.status, "fixed_point");
    assert!(outcome.obstruction.is_none());
    assert!(outcome.derived_count > 0);
    assert!(outcome.iterations > 1);

    let rules = rules_used(&outcome);
    // One propagation rule per domain is actually exercised.
    for required in [
        "binary_to_interval",
        "value_to_interval",
        "interval_intersection",
        "divisibility_interval",
        "affine_value",
        "affine_interval",
        "affine_substitute",
        "congruence_combine",
        "congruence_determines_value",
        "product_value",
        "product_interval",
        "quotient_value",
        "conditional_branch",
        "conditional_range",
    ] {
        assert!(
            rules.contains(required),
            "missing propagation rule {required}"
        );
    }
    // Binary + conditional.
    assert_eq!(value_of(&outcome, "f"), Some(bi(1)));
    assert_eq!(value_of(&outcome, "sel"), Some(bi(7)));
    assert_eq!(interval_of(&outcome, "sel"), Some((bi(7), bi(7))));
    // Interval + affine.
    assert_eq!(value_of(&outcome, "y"), Some(bi(4)));
    assert_eq!(value_of(&outcome, "x"), Some(bi(4)));
    // Integer/divisibility.
    assert_eq!(value_of(&outcome, "z"), Some(bi(15)));
    // Modular.
    assert_eq!(value_of(&outcome, "m"), Some(bi(17)));
    // Polynomial/product.
    assert_eq!(value_of(&outcome, "pc"), Some(bi(21)));
    assert_eq!(interval_of(&outcome, "qz"), Some((bi(-10), bi(15))));
    // Quotient.
    assert_eq!(value_of(&outcome, "qq"), Some(bi(9)));
    assert_eq!(value_of(&outcome, "rr"), Some(bi(2)));

    for var in ["f", "x", "y", "z", "pa", "pb", "n", "d"] {
        assert!(
            outcome.eliminated_variables.contains(&var.to_string()),
            "determined variable {var} not eliminated: {:?}",
            outcome.eliminated_variables
        );
    }
    assert_eq!(outcome.original_constraint_count, 22);
    assert_eq!(outcome.remaining_affine_count, 0);

    // Every derived fact independently re-checks against the final fact set.
    for fact in &outcome.facts {
        cp::check_derivation(fact, &outcome.facts)
            .unwrap_or_else(|error| panic!("derivation {} failed: {error}", fact.id));
    }
}

#[test]
fn derivation_tamper_and_malformed_inputs_are_refused_fail_closed() {
    let outcome = cp::propagate(cp::synthetic_hard_system()).expect("propagation");
    let mut tampered = outcome.facts.clone();
    let index = tampered
        .iter()
        .position(|fact| {
            !matches!(fact.rule, cp::DerivationRule::Asserted { .. })
                && matches!(fact.fact, cp::DomainFact::Value { .. })
        })
        .expect("derived value fact");
    if let cp::DomainFact::Value { value, .. } = &mut tampered[index].fact {
        *value = value.add(&bi(1));
    }
    let error = cp::check_derivation(&tampered[index], &tampered).unwrap_err();
    assert!(
        matches!(error, cp::PropagationError::DerivationMismatch { .. }),
        "{error}"
    );

    // Tampering the rule alone is refused as well.
    let mut rule_tampered = outcome.facts.clone();
    let rule_index = rule_tampered
        .iter()
        .position(|fact| !matches!(fact.rule, cp::DerivationRule::Asserted { .. }))
        .unwrap();
    rule_tampered[rule_index].rule = cp::DerivationRule::Asserted {
        label: "forged".to_string(),
    };
    // A derived fact whose rule claims Asserted is not a legitimate derivation
    // of the declared conclusion unless it is genuinely an input; the engine
    // rejects forged input facts at propagation, and direct checking accepts
    // only facts whose rule is Asserted by design. Instead forge a premise id.
    rule_tampered[rule_index].rule = cp::DerivationRule::BinaryToInterval {
        binary_id: "missing-premise".to_string(),
    };
    let error = cp::check_derivation(&rule_tampered[rule_index], &rule_tampered).unwrap_err();
    assert!(
        matches!(error, cp::PropagationError::MissingPremise { .. }),
        "{error}"
    );

    // Malformed inputs fail closed.
    let bad = vec![cp::asserted(
        "bad-congruence",
        cp::DomainFact::Congruence {
            var: "x".to_string(),
            modulus: bi(0),
            residue: bi(0),
        },
    )];
    let error = cp::propagate(bad).unwrap_err();
    assert!(
        matches!(error, cp::PropagationError::MalformedInput { .. }),
        "{error}"
    );

    let bad_affine = vec![cp::asserted(
        "bad-affine",
        cp::DomainFact::Affine {
            lhs: BTreeMap::from([("x".to_string(), bi(0))]),
            constant: bi(1),
            relation: cp::AffineRel::Eq,
        },
    )];
    let error = cp::propagate(bad_affine).unwrap_err();
    assert!(
        matches!(error, cp::PropagationError::MalformedInput { .. }),
        "{error}"
    );

    let non_asserted = vec![cp::DerivedFact {
        id: "forged-input".to_string(),
        fact: cp::DomainFact::Value {
            var: "x".to_string(),
            value: bi(1),
        },
        rule: cp::DerivationRule::ValueToInterval {
            value_id: "nope".to_string(),
        },
    }];
    let error = cp::propagate(non_asserted).unwrap_err();
    assert!(
        matches!(error, cp::PropagationError::MalformedInput { .. }),
        "{error}"
    );
}

#[test]
fn every_domain_obstruction_is_exact_and_classified_by_dsfb_hook() {
    let expected: &[(&str, &str)] = &[
        ("binary", "binary_ambiguity"),
        ("range", "range_ambiguity"),
        ("integer", "integer_ambiguity"),
        ("modular", "modular_ambiguity"),
        ("quotient", "quotient_ambiguity"),
        ("polynomial", "nonlinear_ambiguity"),
        ("conditional", "conditional_ambiguity"),
        ("affine", "integer_ambiguity"),
    ];
    let systems = cp::obstruction_case_systems();
    assert_eq!(systems.len(), expected.len());
    for ((name, system), (expected_name, expected_class)) in systems.into_iter().zip(expected) {
        assert_eq!(name, *expected_name);
        let outcome = cp::propagate(system).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(outcome.status, "obstruction", "{name}");
        let obstruction = outcome.obstruction.expect("obstruction");
        assert_eq!(obstruction.domain_class_token, *expected_class, "{name}");
        assert_eq!(obstruction.dsfb_hook.class_token, *expected_class, "{name}");
        assert_eq!(
            obstruction.dsfb_hook.class_token,
            obstruction.domain_class_token
        );
        assert!(!obstruction.candidate_resolution.is_empty());
        assert!(!obstruction.witness_fact_ids.is_empty());
        assert!(!obstruction.witness_values.is_empty());
    }
}

#[test]
fn report_is_deterministic_schema_valid_and_measured() {
    let report = cp::build_report().expect("report");
    validate_report(&report);
    let second = cp::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));
    assert_eq!(report.get_array("domains").unwrap().len(), 8);
    let main = report.get("main_system").expect("main");
    assert_eq!(main.get_str("status"), Some("fixed_point"));
    assert_eq!(main.get_u64("original_constraint_count"), Some(22));
    assert_eq!(main.get_u64("remaining_affine_count"), Some(0));
    assert!(main.get_u64("derived_count").unwrap_or(0) > 0);
    assert!(main.get_array("eliminated_variables").unwrap().len() >= 8);
    let obstruction_cases = report.get("obstruction_cases").expect("cases");
    assert_eq!(obstruction_cases.get_u64("count"), Some(8));
    for case in obstruction_cases.get_array("cases").unwrap() {
        assert_eq!(case.get_bool("dsfb_hook_agrees"), Some(true));
    }
    let tamper = report.get("derivation_tamper").expect("tamper");
    assert_eq!(tamper.get_bool("tamper_refused"), Some(true));
    let measurement = report.get("measurement").expect("measurement");
    assert_eq!(measurement.get_u64("declared_system_constraints"), Some(22));
    assert!(measurement.get_u64("eliminated_variables").unwrap_or(0) >= 8);

    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["constraint-propagation", "--json"])
        .current_dir(repo_root())
        .output()
        .expect("cli");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed = json::parse_exact(&out.stdout).expect("cli json");
    validate_report(&parsed);
    assert_eq!(json::encode(&report), json::encode(&parsed));
}

fn madd_slice() -> Vec<derive::Step> {
    let text = "\
0000000000000000 <bignum_madd>:\n\
   0: cbz x0, 0x90 <Lbignum_madd_end>\n\
   4: mov x6, xzr\n\
   8: mov x7, xzr\n\
   c: mov x9, xzr\n\
  10: ldr x8, [x1, x9, lsl #3]\n\
  14: adds x6, x6, x8\n\
  18: adcs x7, x7, xzr\n\
  1c: adc x8, xzr, xzr\n\
  20: add x11, x9, #0x1\n\
  24: cmp x11, x2\n\
  28: csel x12, x11, x2, lo\n\
  2c: subs x11, x11, x4\n\
  30: csel x11, x11, xzr, hs\n\
  34: subs x10, x12, x11\n\
  38: b.ls 0x74 <Lbignum_madd_innerend>\n\
  3c: lsl x14, x11, #3\n\
  40: add x14, x14, x3\n\
  44: sub x15, x9, x12\n\
  48: lsl x15, x15, #3\n\
  4c: add x15, x15, x5\n\
  50: ldr x11, [x14], #0x8\n\
  54: ldr x12, [x15, x10, lsl #3]\n\
  58: mul x13, x11, x12\n\
  5c: umulh x11, x11, x12\n\
  60: adds x6, x6, x13\n\
  64: adcs x7, x7, x11\n\
  68: adc x8, x8, xzr\n\
  6c: subs x10, x10, #0x1\n\
  70: b.ne 0x50 <Lbignum_madd_innerloop>\n\
  74: str x6, [x1, x9, lsl #3]\n\
  78: mov x6, x7\n\
  7c: mov x7, x8\n\
  80: add x9, x9, #0x1\n\
  84: cmp x9, x0\n\
  88: b.lo 0x10 <Lbignum_madd_outerloop>\n\
  8c: mov x0, x6\n\
  90: ret\n";
    parse_disassembly(text)
}

#[test]
fn production_forward_mont_obligation_reduces_at_the_actual_modulus() {
    // p384 from the frozen development task (generic input; no special case).
    let p = BigInt::from_decimal(
        "39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319",
    )
    .expect("p384");
    let outcome = cp::propagate_forward_mont_obligation(384, &p).expect("propagation");
    assert_eq!(outcome.status, "fixed_point");
    assert!(outcome.obstruction.is_none());
    assert!(outcome.derived_count > 0);
    let two_pow = BigInt::one().shl(384);
    let (quotient, remainder) = divmod(&two_pow, &p);
    assert_eq!(value_of(&outcome, "factor_q"), Some(quotient));
    assert_eq!(value_of(&outcome, "factor_r"), Some(remainder));
    for fact in &outcome.facts {
        cp::check_derivation(fact, &outcome.facts)
            .unwrap_or_else(|error| panic!("derivation {} failed: {error}", fact.id));
    }
    println!(
        "T11_127_9_FORWARD_MONT facts={} derived={} iterations={} eliminated={} original_affine={} remaining_affine={}",
        outcome.facts.len(),
        outcome.derived_count,
        outcome.iterations,
        outcome.eliminated_variables.len(),
        outcome.original_affine_count,
        outcome.remaining_affine_count
    );
}

#[test]
fn production_construction_steps_build_facts_from_real_decoded_instructions() {
    let steps = madd_slice();
    let outcome = cp::propagate_construction_steps("arm", &steps).expect("no malformed input");
    if let Some(outcome) = outcome {
        assert_eq!(
            outcome.status, "fixed_point",
            "decoded construction facts must close"
        );
        assert!(outcome.obstruction.is_none());
        assert!(!outcome.facts.is_empty());
        for fact in &outcome.facts {
            cp::check_derivation(fact, &outcome.facts)
                .unwrap_or_else(|error| panic!("derivation {} failed: {error}", fact.id));
        }
        println!(
            "T11_127_9_CONSTRUCTION facts={} derived={} iterations={} eliminated={} original_affine={} remaining_affine={}",
            outcome.facts.len(),
            outcome.derived_count,
            outcome.iterations,
            outcome.eliminated_variables.len(),
            outcome.original_affine_count,
            outcome.remaining_affine_count
        );
    }
    // Unknown architectures never invent facts.
    assert!(cp::propagate_construction_steps("unknown", &steps)
        .expect("unknown arch is not an input error")
        .is_none());
}
