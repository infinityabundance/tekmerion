//! `quotient_calculus` native demonstration/measurement CLI (T11.125.1/.2).
//! **Not on the verdict path.**

use std::process::ExitCode;

use tekmerion::tools::big_math::BigInt;
use tekmerion::tools::certificate_generalisation;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::quotient_calculus as qc;

fn bi(value: i64) -> BigInt {
    BigInt::from_i64(value)
}

fn str_of(value: &BigInt) -> Json {
    Json::Str(value.to_string())
}

fn measure_json() -> Result<Json, String> {
    // Division / truncation / radix / high-word examples.
    let x = bi(-7);
    let divisor = bi(3);
    let division = qc::DivisionCertificate::derive(&x, &divisor)
        .map_err(|error| format!("division: {error}"))?;
    division
        .check()
        .map_err(|error| format!("division check: {error}"))?;
    let truncation = qc::TruncationCertificate::derive(&x, &divisor)
        .map_err(|error| format!("truncation: {error}"))?;
    truncation
        .check()
        .map_err(|error| format!("truncation check: {error}"))?;
    let radix = qc::RadixSplitCertificate::derive(&bi(2703), &bi(8))
        .map_err(|error| format!("radix: {error}"))?;
    radix
        .check()
        .map_err(|error| format!("radix check: {error}"))?;
    let high_word = qc::HighWordProductCertificate::derive(&bi(12345), &bi(6789), &bi(1000))
        .map_err(|error| format!("high-word: {error}"))?;
    high_word
        .check()
        .map_err(|error| format!("high-word check: {error}"))?;
    let congruence = qc::CongruenceCertificate::derive(&bi(41), &bi(5), &bi(12))
        .map_err(|error| format!("congruence: {error}"))?;
    congruence
        .check()
        .map_err(|error| format!("congruence check: {error}"))?;
    let preservation =
        qc::CongruencePreservationCertificate::derive(&bi(41), &bi(5), &bi(12), &bi(-2), &bi(7))
            .map_err(|error| format!("congruence preservation: {error}"))?;
    preservation
        .check()
        .map_err(|error| format!("congruence preservation check: {error}"))?;
    let symbolic_congruence = qc::symbolic_modular_congruence("lhs", "rhs", "q", &bi(12))
        .map_err(|error| format!("symbolic congruence: {error}"))?;
    let symbolic_equation = symbolic_congruence
        .to_linear_equation()
        .map_err(|error| format!("symbolic congruence lowering: {error}"))?;
    let correction = qc::ConditionalCorrectionCertificate::derive(&bi(45), &bi(17))
        .map_err(|error| format!("correction: {error}"))?;
    correction
        .check()
        .map_err(|error| format!("correction check: {error}"))?;
    // Barrett-style certificate.
    let barrett = qc::BarrettCertificate::derive(&bi(8), 2, &bi(17), &bi(2703))
        .map_err(|error| format!("barrett: {error}"))?;
    barrett
        .check()
        .map_err(|error| format!("barrett check: {error}"))?;
    // Generalisation measurement (T11.125.2).
    let generalisation = certificate_generalisation::build_measurement_report()
        .map_err(|error| format!("generalisation: {error}"))?;
    Ok(Json::object([
        (
            "schema",
            Json::Str("tekmerion.t11-125-1-quotient-calculus-measurement/1".to_string()),
        ),
        (
            "scope",
            Json::Str(
                "exact BigInt concrete verification and exact integer symbolic linear certificates; no floating point; not a HOL Light kernel proof and not a universal kernel theorem"
                    .to_string(),
            ),
        ),
        (
            "division",
            Json::object([
                ("x", str_of(&division.x)),
                ("divisor", str_of(&division.divisor)),
                ("floor_quotient", str_of(&division.floor_quotient)),
                ("floor_remainder", str_of(&division.floor_remainder)),
                ("ceil_quotient", str_of(&division.ceil_quotient)),
                ("ceil_remainder", str_of(&division.ceil_remainder)),
                ("verified", Json::Bool(true)),
            ]),
        ),
        (
            "truncation",
            Json::object([
                ("x", str_of(&truncation.x)),
                ("divisor", str_of(&truncation.divisor)),
                ("floor_quotient", str_of(&truncation.floor_quotient)),
                ("floor_remainder", str_of(&truncation.floor_remainder)),
                ("ceil_quotient", str_of(&truncation.ceil_quotient)),
                ("ceil_remainder", str_of(&truncation.ceil_remainder)),
                ("trunc_quotient", str_of(&truncation.trunc_quotient)),
                ("trunc_remainder", str_of(&truncation.trunc_remainder)),
                ("remainder_wrap", str_of(&truncation.remainder_wrap)),
                ("verified", Json::Bool(true)),
            ]),
        ),
        (
            "radix",
            Json::object([
                ("value", str_of(&radix.value)),
                ("base", str_of(&radix.base)),
                ("high", str_of(&radix.high)),
                ("low", str_of(&radix.low)),
                ("verified", Json::Bool(true)),
            ]),
        ),
        (
            "high_word_product",
            Json::object([
                ("left", str_of(&high_word.left)),
                ("right", str_of(&high_word.right)),
                ("base", str_of(&high_word.base)),
                ("product", str_of(&high_word.product)),
                ("high", str_of(&high_word.high)),
                ("low", str_of(&high_word.low)),
                ("cross_terms", str_of(&high_word.cross_terms)),
                ("low_product", str_of(&high_word.low_product)),
                ("verified", Json::Bool(true)),
            ]),
        ),
        (
            "congruence",
            Json::object([
                ("lhs", str_of(&congruence.lhs)),
                ("rhs", str_of(&congruence.rhs)),
                ("modulus", str_of(&congruence.modulus)),
                ("quotient", str_of(&congruence.quotient)),
                ("preserved_lhs", str_of(&preservation.result_lhs)),
                ("preserved_rhs", str_of(&preservation.result_rhs)),
                ("preserved_quotient", str_of(&preservation.result_quotient)),
                (
                    "symbolic_relation",
                    Json::Str(symbolic_congruence.render()),
                ),
                (
                    "symbolic_relation_nonzero",
                    Json::Bool(!symbolic_equation.is_zero()),
                ),
                ("verified", Json::Bool(true)),
            ]),
        ),
        (
            "conditional_correction",
            Json::object([
                ("raw", str_of(&correction.raw)),
                ("modulus", str_of(&correction.modulus)),
                ("steps", Json::UInt(correction.count() as u64)),
                ("result", str_of(&correction.result)),
                ("verified", Json::Bool(true)),
            ]),
        ),
        ("barrett", qc::barrett_summary(&barrett)),
        (
            "barrett_checks",
            Json::object([
                (
                    "quotient_error_bound",
                    Json::Bool(barrett.quotient_error <= bi(barrett.scale as i64)),
                ),
                (
                    "r0_below_k_plus_one_times_modulus",
                    Json::Bool(
                        barrett.r0 < barrett.modulus.mul(&bi(barrett.scale as i64 + 1)),
                    ),
                ),
                (
                    "corrections_at_most_k",
                    Json::Bool(barrett.correction.count() <= barrett.scale),
                ),
                ("verified", Json::Bool(true)),
            ]),
        ),
        ("generalisation", generalisation),
    ]))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = "json";
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                mode = "json";
                index += 1;
            }
            "--check" => {
                mode = "check";
                index += 1;
            }
            "--help" | "-h" => {
                println!(
                    "usage: quotient_calculus [--json | --check]\n\
                     --json   emit deterministic measurement JSON (default)\n\
                     --check  verify the default certificates and print a summary\n\
                     Not on the verdict path; not a HOL Light kernel proof."
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("quotient_calculus: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    match measure_json() {
        Ok(doc) => {
            if mode == "check" {
                let widths = doc
                    .get("generalisation")
                    .and_then(|g| g.get("widths_checked"))
                    .and_then(Json::as_array)
                    .map(|array| array.len())
                    .unwrap_or(0);
                println!(
                    "quotient_calculus: OK (division=1 barrett=1 high_word=1 congruence=1 correction=1 generalisation_widths={widths})"
                );
            } else {
                println!("{}", json::encode(&doc));
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("quotient_calculus: REFUSED {error}");
            ExitCode::from(1)
        }
    }
}
