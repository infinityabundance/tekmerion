//! `countermodel_refinement` — production wiring of independently validated
//! exact countermodels into conjecture refinement, with deterministic causal
//! controls (T11.152.3).
//!
//! The workload is a fixed deterministic set of refused relationship
//! candidates over exact abstract `MachineSemantics`.  For each refused
//! candidate an exact countermodel is synthesized and independently validated
//! against every supplied fact, nonnegativity witness and the failed relation;
//! only then is it supplied as guidance (never as a certificate premise) to
//! the existing discovery/refinement adapter.  Every accepted refinement
//! carries the exact `VerificationEvidence` of the `MachineSemantics` verifier;
//! refusals fail closed.  The same workload is also run with witness guidance
//! disabled to report deterministic causal-attribution deltas.

use std::process::ExitCode;

use tekmerion::tools::arith_derive::{
    countermodel_refinement_causal_control, Budgets, CausalControlComparison, CausalControlMetrics,
    CountermodelRefinementRecord, CountermodelRefinementWorkload, CountermodelSearchBudget,
    CountermodelStatus, ExactInt, Fraction, LinearForm, MachineSemantics, RefinementAttemptOutcome,
    RefinementBudget, RefinementRefusal, RefinementStatus, RelationshipCandidate,
    SuppliedNonnegativityWitness, VerificationEvidence,
};
use tekmerion::tools::json::{self, Json};

fn number(value: &ExactInt) -> String {
    value.to_string()
}

fn fraction_text(value: &Fraction) -> String {
    if value.denominator().to_string() == "1" {
        number(value.numerator())
    } else {
        format!(
            "{}/{}",
            number(value.numerator()),
            number(value.denominator())
        )
    }
}

fn linear(terms: &[(&str, Fraction)], constant: Fraction) -> LinearForm {
    let mut form = LinearForm::zero();
    for (atom, coefficient) in terms {
        form.atom(atom, coefficient.clone());
    }
    if !constant.is_zero() {
        form = form.with_constant(constant);
    }
    form
}

fn linear_text(form: &LinearForm) -> String {
    let mut parts: Vec<String> = form
        .atoms()
        .map(|atom| format!("({})*{atom}", fraction_text(&form.coefficient(atom))))
        .collect();
    if !form.constant().is_zero() {
        parts.push(format!("({})", fraction_text(form.constant())));
    }
    if parts.is_empty() {
        "0".to_string()
    } else {
        parts.join(" + ")
    }
}

fn two_pow(bits: u32) -> ExactInt {
    ExactInt::one().shl(bits as u64)
}

fn equality(left: &str, right: &str) -> RelationshipCandidate {
    RelationshipCandidate::Equality {
        left: left.to_string(),
        right: right.to_string(),
    }
}

fn workloads() -> Vec<CountermodelRefinementWorkload> {
    let one = Fraction::one();
    let neg_one = Fraction::from_i64(-1);
    let zero = Fraction::zero();
    let bits = 64u32;
    let modulus = Fraction::from_exact_int(two_pow(bits));
    let neg_modulus = modulus.neg();

    let congruence_semantics = MachineSemantics::new(vec![
        linear(
            &[
                ("x", one.clone()),
                ("y", neg_one.clone()),
                ("q", neg_modulus.clone()),
            ],
            zero.clone(),
        ),
        linear(&[("q", one.clone())], neg_one.clone()),
    ]);
    let congruence_target = linear(&[("x", one.clone()), ("y", neg_one.clone())], zero.clone());

    let carry_semantics = MachineSemantics::new(vec![
        linear(
            &[
                ("x", one.clone()),
                ("y", neg_one.clone()),
                ("c", modulus.clone()),
            ],
            zero.clone(),
        ),
        linear(&[("c", one.clone()), ("r", one.clone())], neg_one.clone()),
    ])
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "r",
        "generic bounded carry complement witness",
    ));

    let conditional_semantics = MachineSemantics::new(vec![linear(
        &[
            ("x", one.clone()),
            ("y", neg_one.clone()),
            ("b", neg_one.clone()),
        ],
        zero.clone(),
    )])
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "a",
        "generic unconstrained nonnegativity witness",
    ))
    .with_nonnegativity(SuppliedNonnegativityWitness::new(
        "b",
        "generic conditional guard nonnegativity witness",
    ));

    let unweakenable_semantics = MachineSemantics::new(vec![linear(
        &[
            ("x", one.clone()),
            ("y", neg_one.clone()),
            ("z", neg_one.clone()),
        ],
        zero.clone(),
    )]);

    let unsupported_semantics =
        MachineSemantics::new(vec![linear(&[("y", one.clone())], neg_one.clone())]);

    vec![
        CountermodelRefinementWorkload {
            label: "congruence".to_string(),
            semantics: congruence_semantics,
            target: congruence_target.clone(),
            candidates: vec![equality("x", "y")],
        },
        CountermodelRefinementWorkload {
            label: "carry_orientation".to_string(),
            semantics: carry_semantics,
            target: linear(&[("x", one.clone()), ("y", neg_one.clone())], zero.clone()),
            candidates: vec![equality("x", "y")],
        },
        CountermodelRefinementWorkload {
            label: "conditional_guard_prune".to_string(),
            semantics: conditional_semantics,
            target: linear(&[("x", one.clone()), ("y", neg_one.clone())], zero.clone()),
            candidates: vec![equality("x", "y")],
        },
        CountermodelRefinementWorkload {
            label: "unweakenable_fail_closed".to_string(),
            semantics: unweakenable_semantics,
            target: linear(&[("x", one.clone()), ("y", neg_one.clone())], zero.clone()),
            candidates: vec![equality("x", "y")],
        },
        CountermodelRefinementWorkload {
            label: "unsupported_bounds_refused".to_string(),
            semantics: unsupported_semantics,
            target: linear(&[("x", one.clone())], zero.clone()),
            candidates: vec![RelationshipCandidate::Bounds {
                atom: "x".to_string(),
                lower: zero.clone(),
                upper: one.clone(),
            }],
        },
    ]
}

fn evidence_json(evidence: &VerificationEvidence) -> Json {
    match evidence {
        VerificationEvidence::ExactLinearSpan {
            semantics_facts,
            rank_facts,
            rank_with_relation,
            lambda,
            denominator,
            mu,
        } => Json::object([
            ("kind", Json::Str("exact_linear_span".to_string())),
            ("semantics_facts", Json::UInt(*semantics_facts as u64)),
            ("rank_facts", Json::UInt(*rank_facts as u64)),
            ("rank_with_relation", Json::UInt(*rank_with_relation as u64)),
            (
                "lambda",
                Json::array(lambda.iter().map(|v| Json::Str(fraction_text(v)))),
            ),
            ("denominator", Json::Str(number(denominator))),
            ("mu", Json::array(mu.iter().map(|v| Json::Str(number(v))))),
        ]),
        VerificationEvidence::SuppliedExactWitness { detail } => Json::object([
            ("kind", Json::Str("supplied_exact_witness".to_string())),
            ("detail", Json::Str(detail.clone())),
        ]),
        VerificationEvidence::CertifiedCarryBound(certificate) => Json::object([
            ("kind", Json::Str("certified_carry_bound".to_string())),
            ("atom", Json::Str(certificate.atom.clone())),
            ("upper", Json::Str(fraction_text(&certificate.upper))),
            ("residue_atom", Json::Str(certificate.residue_atom.clone())),
            ("witness_atom", Json::Str(certificate.witness.atom.clone())),
            (
                "semantics_facts",
                Json::UInt(certificate.semantics_facts as u64),
            ),
            ("rank_facts", Json::UInt(certificate.rank_facts as u64)),
            (
                "rank_with_relation",
                Json::UInt(certificate.rank_with_relation as u64),
            ),
            (
                "lambda",
                Json::array(
                    certificate
                        .lambda
                        .iter()
                        .map(|v| Json::Str(fraction_text(v))),
                ),
            ),
            ("denominator", Json::Str(number(&certificate.denominator))),
            (
                "mu",
                Json::array(certificate.mu.iter().map(|v| Json::Str(number(v)))),
            ),
        ]),
        VerificationEvidence::CertifiedMaskMeaning(_) => {
            Json::object([("kind", Json::Str("certified_mask_meaning".to_string()))])
        }
        VerificationEvidence::CertifiedSignedProduct(_) => {
            Json::object([("kind", Json::Str("certified_signed_product".to_string()))])
        }
    }
}

fn refusal_attempts(refusal: &RefinementRefusal) -> Option<(usize, bool, Json)> {
    match refusal {
        RefinementRefusal::NoWeakerRelationCertified {
            attempts,
            remaining,
            budget_exhausted,
        } => {
            let rendered = Json::array(attempts.iter().map(|attempt| {
                let outcome = match &attempt.outcome {
                    RefinementAttemptOutcome::Certified { .. } => "certified",
                    RefinementAttemptOutcome::Refused(_) => "refused",
                };
                Json::object([
                    ("index", Json::UInt(attempt.candidate_index as u64)),
                    ("candidate", Json::Str(attempt.candidate.render())),
                    (
                        "axis",
                        Json::Str(attempt.candidate.axis().as_str().to_string()),
                    ),
                    ("outcome", Json::Str(outcome.to_string())),
                ])
            }));
            Some((
                attempts.len(),
                *budget_exhausted,
                Json::object([
                    ("remaining", Json::Str(remaining.to_string())),
                    ("attempts", rendered),
                ]),
            ))
        }
        _ => None,
    }
}

fn record_json(record: &CountermodelRefinementRecord) -> Json {
    let countermodel = match &record.countermodel {
        CountermodelStatus::Validated(model) => Json::object([
            ("status", Json::Str("validated".to_string())),
            ("source", Json::Str(model.witness.source.clone())),
            (
                "max_abs_bits",
                Json::UInt(model.witness.max_abs_bits as u64),
            ),
            ("facts_validated", Json::UInt(model.facts_validated as u64)),
            (
                "nonnegativity_validated",
                Json::UInt(model.nonnegativity_validated as u64),
            ),
            ("required_atoms", Json::UInt(model.required_atoms as u64)),
            (
                "failed_relation_residual",
                Json::Str(fraction_text(&model.failed_relation_residual)),
            ),
            (
                "values",
                Json::object(
                    model
                        .witness
                        .values
                        .iter()
                        .map(|(atom, value)| (atom.clone(), Json::Str(number(value)))),
                ),
            ),
        ]),
        CountermodelStatus::Refused(refusal) => Json::object([
            ("status", Json::Str("refused".to_string())),
            ("detail", Json::Str(refusal.to_string())),
        ]),
    };
    let refinement = match &record.refinement {
        RefinementStatus::Accepted(accepted) => Json::object([
            ("status", Json::Str("accepted".to_string())),
            (
                "axis",
                Json::Str(accepted.accepted.axis.as_str().to_string()),
            ),
            (
                "candidate_index",
                Json::UInt(accepted.accepted.candidate_index as u64),
            ),
            ("candidate", Json::Str(accepted.accepted.candidate.render())),
            (
                "relation",
                Json::Str(linear_text(&accepted.accepted.relation)),
            ),
            ("attempts", Json::UInt(accepted.attempts.len() as u64)),
            ("trigger", Json::Str(accepted.trigger.as_str().to_string())),
            (
                "verification",
                evidence_json(&accepted.accepted.verification),
            ),
            (
                "has_carry_bound_certificate",
                Json::Bool(accepted.accepted.carry_bound.is_some()),
            ),
            ("has_guard", Json::Bool(accepted.accepted.guard.is_some())),
        ]),
        RefinementStatus::Refused(refusal) => {
            let mut pairs: Vec<(&str, Json)> = vec![
                ("status", Json::Str("fail_closed".to_string())),
                ("detail", Json::Str(refusal.to_string())),
            ];
            if let Some((attempts, budget_exhausted, detail)) = refusal_attempts(refusal) {
                pairs.push(("attempts", Json::UInt(attempts as u64)));
                pairs.push(("budget_exhausted", Json::Bool(budget_exhausted)));
                pairs.push(("refusal_detail", detail));
            }
            Json::object(pairs)
        }
        RefinementStatus::Skipped => Json::object([
            ("status", Json::Str("skipped".to_string())),
            (
                "detail",
                Json::Str("no validated countermodel; refinement not attempted".to_string()),
            ),
        ]),
    };
    Json::object([
        ("workload", Json::Str(record.workload.clone())),
        ("candidate_index", Json::UInt(record.candidate_index as u64)),
        ("candidate", Json::Str(record.candidate_rendered.clone())),
        (
            "class",
            Json::Str(record.candidate.class().as_str().to_string()),
        ),
        ("proposed", Json::Bool(true)),
        ("refused", Json::Bool(true)),
        ("refusal", Json::Str(record.refusal.to_string())),
        ("guidance", Json::Str(record.guidance.as_str().to_string())),
        ("countermodel", countermodel),
        ("refinement", refinement),
        (
            "diagnostics",
            Json::object([
                (
                    "exact_verifier_calls",
                    Json::UInt(record.diagnostics.exact_verifier_calls as u64),
                ),
                (
                    "exact_certificate_searches",
                    Json::UInt(record.diagnostics.exact_certificate_searches as u64),
                ),
                (
                    "candidates_attempted",
                    Json::UInt(record.diagnostics.candidates_attempted as u64),
                ),
                (
                    "guard_candidates_total",
                    Json::UInt(record.diagnostics.guard_candidates_total as u64),
                ),
                (
                    "guard_candidates_excluded_by_witness",
                    Json::UInt(record.diagnostics.guard_candidates_excluded_by_witness as u64),
                ),
            ]),
        ),
    ])
}

fn metrics_json(metrics: &CausalControlMetrics) -> Json {
    Json::object([
        ("workload_size", Json::UInt(metrics.workload_size as u64)),
        (
            "candidates_refused",
            Json::UInt(metrics.candidates_refused as u64),
        ),
        (
            "countermodels_validated",
            Json::UInt(metrics.countermodels_validated as u64),
        ),
        (
            "countermodel_synthesis_refusals",
            Json::UInt(metrics.countermodel_synthesis_refusals as u64),
        ),
        (
            "candidates_attempted",
            Json::UInt(metrics.candidates_attempted as u64),
        ),
        (
            "guard_candidates_total",
            Json::UInt(metrics.guard_candidates_total as u64),
        ),
        (
            "guard_candidates_excluded_by_witness",
            Json::UInt(metrics.guard_candidates_excluded_by_witness as u64),
        ),
        (
            "accepted_refinements",
            Json::UInt(metrics.accepted_refinements as u64),
        ),
        (
            "accepted_word_congruence",
            Json::UInt(metrics.accepted_word_congruence as u64),
        ),
        (
            "accepted_carry_difference",
            Json::UInt(metrics.accepted_carry_difference as u64),
        ),
        (
            "accepted_conditional",
            Json::UInt(metrics.accepted_conditional as u64),
        ),
        (
            "fail_closed_refusals",
            Json::UInt(metrics.fail_closed_refusals as u64),
        ),
        (
            "exact_verifier_calls",
            Json::UInt(metrics.exact_verifier_calls as u64),
        ),
        (
            "exact_certificate_searches",
            Json::UInt(metrics.exact_certificate_searches as u64),
        ),
    ])
}

fn comparison_json(comparison: &CausalControlComparison) -> Json {
    let delta = &comparison.delta;
    Json::object([
        (
            "schema",
            Json::Str("tekmerion.countermodel-refinement/v1".to_string()),
        ),
        (
            "workload_count",
            Json::UInt(comparison.workload_count as u64),
        ),
        (
            "guided_records",
            Json::array(comparison.guided_records.iter().map(record_json)),
        ),
        (
            "unguided_records",
            Json::array(comparison.unguided_records.iter().map(record_json)),
        ),
        (
            "causal_control",
            Json::object([
                ("guided", metrics_json(&comparison.guided)),
                ("unguided", metrics_json(&comparison.unguided)),
                (
                    "delta_guided_minus_unguided",
                    Json::object([
                        (
                            "candidates_attempted",
                            Json::Int(delta.candidates_attempted),
                        ),
                        (
                            "guard_candidates_total",
                            Json::Int(delta.guard_candidates_total),
                        ),
                        (
                            "guard_candidates_excluded_by_witness",
                            Json::Int(delta.guard_candidates_excluded_by_witness),
                        ),
                        (
                            "accepted_refinements",
                            Json::Int(delta.accepted_refinements),
                        ),
                        (
                            "fail_closed_refusals",
                            Json::Int(delta.fail_closed_refusals),
                        ),
                        (
                            "exact_verifier_calls",
                            Json::Int(delta.exact_verifier_calls),
                        ),
                        (
                            "exact_certificate_searches",
                            Json::Int(delta.exact_certificate_searches),
                        ),
                    ]),
                ),
                (
                    "per_candidate_axes",
                    Json::array(comparison.per_candidate_axes.iter().map(|axis| {
                        Json::object([
                            ("workload", Json::Str(axis.workload.clone())),
                            ("candidate_index", Json::UInt(axis.candidate_index as u64)),
                            (
                                "guided_axis",
                                match &axis.guided_axis {
                                    Some(value) => Json::Str(value.clone()),
                                    None => Json::Null,
                                },
                            ),
                            (
                                "unguided_axis",
                                match &axis.unguided_axis {
                                    Some(value) => Json::Str(value.clone()),
                                    None => Json::Null,
                                },
                            ),
                        ])
                    })),
                ),
            ]),
        ),
    ])
}

fn run_inner() -> Result<String, String> {
    let workloads = workloads();
    let comparison = countermodel_refinement_causal_control(
        &workloads,
        &Budgets::default(),
        &RefinementBudget::default(),
        &CountermodelSearchBudget::default(),
    )
    .map_err(|err| format!("causal control failed closed: {err}"))?;
    Ok(json::encode(&comparison_json(&comparison)))
}

pub fn run_cli(argv: &[String]) -> i32 {
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: countermodel_refinement [--help]\nprints deterministic structured records for validated exact countermodels wired into conjecture refinement and the guided-vs-unguided causal control"
                );
                return 0;
            }
            other => {
                eprintln!("countermodel_refinement: error: unrecognized argument {other}");
                return 2;
            }
        }
    }
    match run_inner() {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(message) => {
            eprintln!("countermodel_refinement: refused: {message}");
            5
        }
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(run_cli(&argv).clamp(0, 255) as u8)
}
