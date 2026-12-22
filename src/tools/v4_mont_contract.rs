//! Additive shared MontOutputContract derivation report for v4 target contracts
//! (T11.118.9).
//!
//! The frozen `reserve_v4_metadata` native port must keep its emitted JSON
//! byte-identical to the frozen Python oracle, so its output cannot be changed.
//! This report consumes the same committed v4 target-contract public-query
//! fields and derives typed [`crate::tools::arith_derive::MontOutputContract`]
//! data from the shared Montgomery calculus, validating every supported row and
//! reporting the exact typed refusal for classes the seven named Montgomery
//! operations do not cover.  Gates can consume this report without touching the
//! frozen-oracle parity stream.

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_derive::{
    derive_v4_mont_contract, validate_v4_mont_derivation, V4MontRefusal,
};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.v4-mont-contract/v1";
pub const TASK: &str = "T11.118.9";
pub const CONTRACTS_REL: &str = "research/axis-a/reserve-target-contracts-v4.json";

fn jstr(value: Option<&J>) -> String {
    value
        .and_then(J::as_str)
        .map(str::to_string)
        .unwrap_or_default()
}

fn contract_json(contract: crate::tools::arith_derive::MontOutputContract) -> J {
    J::obj([
        ("guard", J::str(contract.guard.token())),
        ("equality", J::str(contract.equality.token())),
        (
            "input_guard_bound",
            J::Bool(contract.bounds.input_guard_bound),
        ),
        (
            "intermediate_below_multiple",
            contract
                .bounds
                .intermediate_below_multiple
                .map(|m| J::int(m as i64))
                .unwrap_or(J::Null),
        ),
        (
            "result_below_modulus",
            J::Bool(contract.bounds.result_below_modulus),
        ),
        ("correction", J::str(contract.correction.token())),
    ])
}

/// Build the deterministic v4 typed-contract derivation report.
pub fn build_report(root: &Path) -> Result<J, String> {
    let path = root.join(CONTRACTS_REL);
    let raw = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let text = std::str::from_utf8(&raw).map_err(|error| error.to_string())?;
    let document =
        py_json::parse(text, ParseOptions::relaxed()).map_err(|error| format!("{error:?}"))?;
    let rows = document
        .get("rows")
        .and_then(J::as_arr)
        .ok_or_else(|| "v4 target contracts has no rows array".to_string())?;
    let mut out_rows: Vec<J> = Vec::new();
    let mut total = 0i64;
    let mut v4_supported = 0i64;
    let mut derived = 0i64;
    let mut refused = 0i64;
    let mut revoked_obligations: std::collections::BTreeMap<String, i64> =
        std::collections::BTreeMap::new();
    for row in rows {
        total += 1;
        let task = jstr(row.get("task"));
        let supported = row.get("v4_supported").and_then(J::as_bool) == Some(true);
        if !supported {
            out_rows.push(J::obj([
                ("task", J::str(task)),
                ("v4_supported", J::Bool(false)),
                ("status", J::str("not_v4_supported")),
            ]));
            continue;
        }
        v4_supported += 1;
        let operation_class = jstr(row.get("operation_class"));
        let preconditions = row.get("preconditions");
        let guard_shape = jstr(preconditions.and_then(|p| p.get("guard_shape")));
        let limb_count = preconditions
            .and_then(|p| p.get("limb_count"))
            .and_then(J::as_i64)
            .unwrap_or(0)
            .max(0) as u64;
        let reduction_requirement =
            jstr(preconditions.and_then(|p| p.get("reduction_requirement")));
        match derive_v4_mont_contract(
            &operation_class,
            &guard_shape,
            limb_count,
            &reduction_requirement,
        ) {
            Ok(derivation) => {
                let obligations: Vec<String> = derivation
                    .obligations
                    .iter()
                    .map(|o| o.token().to_string())
                    .collect();
                for obligation in &obligations {
                    *revoked_obligations.entry(obligation.clone()).or_insert(0) += 1;
                }
                let validation = validate_v4_mont_derivation(&derivation);
                let (status, extra) = match validation {
                    Ok(()) => ("derived_validated", J::Null),
                    Err(ref error) => (
                        "derived_validation_refused",
                        J::obj([("reason", J::str(error.to_string()))]),
                    ),
                };
                if validation.is_ok() {
                    derived += 1;
                } else {
                    refused += 1;
                }
                out_rows.push(J::obj([
                    ("task", J::str(task)),
                    ("v4_supported", J::Bool(true)),
                    ("operation_class", J::str(derivation.operation_class)),
                    ("status", J::str(status)),
                    ("operation", J::str(derivation.operation.token())),
                    ("contract", contract_json(derivation.contract)),
                    (
                        "obligations",
                        J::Arr(obligations.into_iter().map(J::str).collect()),
                    ),
                    ("matches_preset", J::Bool(derivation.matches_preset)),
                    ("limb_count", J::int(derivation.limb_count as i64)),
                    ("guard_shape", J::str(derivation.guard_shape)),
                    (
                        "reduction_requirement",
                        J::str(derivation.reduction_requirement),
                    ),
                    ("validation", extra),
                ]));
            }
            Err(error) => {
                refused += 1;
                out_rows.push(J::obj([
                    ("task", J::str(task)),
                    ("v4_supported", J::Bool(true)),
                    ("operation_class", J::str(operation_class)),
                    ("status", J::str("refused")),
                    (
                        "refusal",
                        J::obj([
                            ("code", J::str(error.code())),
                            ("detail", J::str(error.detail())),
                        ]),
                    ),
                ]));
            }
        }
    }
    Ok(J::obj([
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        (
            "source",
            J::obj([
                ("path", J::str(CONTRACTS_REL)),
                ("sha256", J::str(sha256::hex(&raw))),
                ("bytes", J::int(raw.len() as i64)),
            ]),
        ),
        (
            "counts",
            J::obj([
                ("total", J::int(total)),
                ("v4_supported", J::int(v4_supported)),
                ("derived_validated", J::int(derived)),
                ("refused", J::int(refused)),
                (
                    "obligations",
                    J::Obj(
                        revoked_obligations
                            .into_iter()
                            .map(|(k, v)| (k, J::int(v)))
                            .collect(),
                    ),
                ),
            ]),
        ),
        ("rows", J::Arr(out_rows)),
    ]))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                let Some(v) = argv.get(i) else {
                    eprintln!("v4_mont_contract: --root needs a value");
                    return 2;
                };
                root = PathBuf::from(v);
            }
            "-h" | "--help" => {
                println!("usage: v4_mont_contract [--root DIR]");
                return 0;
            }
            other => {
                eprintln!("v4_mont_contract: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    match build_report(&root) {
        Ok(report) => {
            println!("{}", report.dumps_pretty(2, true, true));
            0
        }
        Err(error) => {
            eprintln!("v4_mont_contract: {error}");
            1
        }
    }
}

#[allow(dead_code)]
fn _keep_import() {
    let _ = V4MontRefusal::UnknownClass {
        operation_class: String::new(),
    };
}
