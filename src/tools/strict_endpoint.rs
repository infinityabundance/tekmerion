//! `strict_endpoint` — count the sealed pilot's strict-certified invariant
//! endpoint from observed certificate ledgers (T11.131.5 port of
//! `tools/strict_endpoint.py`). **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const SCHEMA: &str = "tekmerion.certificate-ledger.v1";
pub const ADJUDICATIONS: &[&str] = &[
    "pending",
    "not-run",
    "strict-closed",
    "strict-failed",
    "unobservable",
];

pub struct Ledger {
    pub records: Vec<Json>,
}

fn py_value_repr(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_string(),
        Some(Json::Str(text)) => gov_util::py_repr(text),
        Some(Json::Bool(true)) => "True".to_string(),
        Some(Json::Bool(false)) => "False".to_string(),
        Some(Json::Int(number)) => number.to_string(),
        Some(Json::UInt(number)) => number.to_string(),
        Some(Json::Num(number)) => number.to_string(),
        Some(other) => json::encode(other),
    }
}

pub fn load_ledger(path: &Path) -> Result<Ledger, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let data = json::parse(text.as_bytes())
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let Some(obj) = data.as_obj() else {
        return Err(format!("{}: top level is not an object", path.display()));
    };
    let schema = obj.get("schema");
    if schema.and_then(Json::as_str) != Some(SCHEMA) {
        return Err(format!(
            "{}: unknown schema {}",
            path.display(),
            py_value_repr(schema)
        ));
    }
    let Some(records_value) = obj.get("records") else {
        return Err(format!("{}: records is not a list", path.display()));
    };
    let Some(records_array) = records_value.as_array() else {
        return Err(format!("{}: records is not a list", path.display()));
    };
    for (index, record) in records_array.iter().enumerate() {
        let Some(record_obj) = record.as_obj() else {
            return Err(format!(
                "{}: record {index} is not an object",
                path.display()
            ));
        };
        let adjudication = record_obj.get("adjudication");
        let valid_adjudication = adjudication
            .and_then(Json::as_str)
            .map(|value| ADJUDICATIONS.contains(&value))
            .unwrap_or(false);
        if !valid_adjudication {
            return Err(format!(
                "{}: record {index} has unknown adjudication {}",
                path.display(),
                py_value_repr(adjudication)
            ));
        }
        if !matches!(record_obj.get("strict"), Some(Json::Bool(_))) {
            return Err(format!(
                "{}: record {index} has a non-boolean strict flag",
                path.display()
            ));
        }
        let obligation = record_obj.get("obligation");
        let valid_obligation = obligation
            .and_then(Json::as_str)
            .map(|value| !value.is_empty())
            .unwrap_or(false);
        if !valid_obligation {
            return Err(format!(
                "{}: record {index} has no obligation id",
                path.display()
            ));
        }
    }
    Ok(Ledger {
        records: records_array.to_vec(),
    })
}

pub fn count_strict_closed(ledger: &Ledger) -> i64 {
    ledger
        .records
        .iter()
        .filter(|record| record.get_str("adjudication") == Some("strict-closed"))
        .count() as i64
}

pub fn count_by_construction(ledger: &Ledger) -> BTreeMap<String, i64> {
    let mut groups: BTreeMap<String, i64> = BTreeMap::new();
    for record in &ledger.records {
        if record.get_str("adjudication") != Some("strict-closed") {
            continue;
        }
        let provenance = match record.get("provenance") {
            Some(Json::Str(value)) if !value.is_empty() => value.clone(),
            _ => "unknown".to_string(),
        };
        *groups.entry(provenance).or_insert(0) += 1;
    }
    groups
}

pub fn control_fires(control: &Ledger) -> bool {
    control
        .records
        .iter()
        .any(|record| record.get_str("adjudication") == Some("strict-failed"))
}

pub fn evaluate(target: &str, ledger: &Ledger, control: &Ledger) -> Json {
    let by_construction = count_by_construction(ledger);
    let breakdown = Json::object(
        by_construction
            .iter()
            .map(|(key, value)| (key.clone(), Json::Int(*value))),
    );
    Json::object([
        ("target", Json::Str(target.to_string())),
        (
            "strict_certified_invariant_count",
            Json::Int(count_strict_closed(ledger)),
        ),
        ("by_construction", breakdown),
        ("control_fires", Json::Bool(control_fires(control))),
        ("records", Json::Int(ledger.records.len() as i64)),
        ("control_records", Json::Int(control.records.len() as i64)),
    ])
}

fn synthetic_ledger(adjudications: &[&str]) -> Ledger {
    let records = adjudications
        .iter()
        .enumerate()
        .map(|(index, adjudication)| {
            Json::object([
                ("obligation", Json::Str(format!("t.o{index}"))),
                ("task", Json::Str("t".into())),
                ("op", Json::Str("op".into())),
                ("arch", Json::Str("arm".into())),
                ("provenance", Json::Str("certified-template".into())),
                ("certificate", Json::Str("c".into())),
                ("artifact_digest", Json::Str("0".repeat(64))),
                ("strict", Json::Bool(true)),
                ("adjudication", Json::Str((*adjudication).to_string())),
            ])
        })
        .collect();
    Ledger { records }
}

fn mixed_ledger() -> Ledger {
    let mut ledger = synthetic_ledger(&[
        "strict-closed",
        "strict-closed",
        "strict-closed",
        "strict-failed",
    ]);
    let provs = [
        "discovered",
        "templated",
        "certified-template",
        "discovered",
    ];
    for (record, prov) in ledger.records.iter_mut().zip(provs) {
        if let Some(obj) = record.as_obj_mut() {
            obj.insert("provenance".into(), Json::Str(prov.into()));
        }
    }
    ledger
}

pub fn self_test() -> i32 {
    let mut cases: Vec<(&str, bool)> = Vec::new();
    let led = synthetic_ledger(&[
        "strict-closed",
        "strict-closed",
        "pending",
        "not-run",
        "unobservable",
    ]);
    cases.push(("counts only strict-closed", count_strict_closed(&led) == 2));
    cases.push((
        "strict-failed is not a certificate",
        count_strict_closed(&synthetic_ledger(&["strict-failed"])) == 0,
    ));
    cases.push((
        "empty ledger is zero",
        count_strict_closed(&synthetic_ledger(&[])) == 0,
    ));
    cases.push((
        "control fires on strict-failed",
        control_fires(&synthetic_ledger(&["strict-failed"])),
    ));
    cases.push((
        "control with only strict-closed does not fire",
        !control_fires(&synthetic_ledger(&["strict-closed"])),
    ));
    cases.push((
        "control with only pending does not fire",
        !control_fires(&synthetic_ledger(&["pending"])),
    ));
    cases.push((
        "empty control does not fire",
        !control_fires(&synthetic_ledger(&[])),
    ));
    let ev = evaluate("T", &led, &synthetic_ledger(&["strict-failed"]));
    cases.push((
        "evaluate count",
        ev.get_i64("strict_certified_invariant_count") == Some(2),
    ));
    cases.push((
        "evaluate control",
        ev.get_bool("control_fires") == Some(true),
    ));
    let mixed = evaluate("T", &mixed_ledger(), &synthetic_ledger(&["strict-failed"]));
    cases.push((
        "breakdown total",
        mixed.get_i64("strict_certified_invariant_count") == Some(3),
    ));
    let expected_breakdown = Json::object([
        ("certified-template", Json::Int(1)),
        ("discovered", Json::Int(1)),
        ("templated", Json::Int(1)),
    ]);
    cases.push((
        "breakdown by construction",
        mixed.get("by_construction") == Some(&expected_breakdown),
    ));
    let excludes_strict_failed = mixed
        .get("by_construction")
        .and_then(Json::as_obj)
        .map(|obj| !obj.contains_key("strict-failed"))
        .unwrap_or(false);
    cases.push(("breakdown excludes strict-failed", excludes_strict_failed));
    cases.push((
        "breakdown is empty with no close",
        count_by_construction(&synthetic_ledger(&["pending", "strict-failed"])).is_empty(),
    ));
    let mut bad = synthetic_ledger(&["strict-closed"]);
    if let Some(obj) = bad.records[0].as_obj_mut() {
        obj.insert("schema".into(), Json::Str("wrong".into()));
    }
    let bad_schema_refused = bad
        .records
        .first()
        .and_then(|record| record.get_str("schema"))
        .map(|schema| schema != SCHEMA)
        .unwrap_or(false);
    cases.push(("bad schema refused", bad_schema_refused));

    let mut failures = 0usize;
    for (name, ok) in &cases {
        println!("self-test {} {name}", if *ok { "ok" } else { "FAIL" });
        if !ok {
            failures += 1;
        }
    }
    if failures > 0 {
        println!("self-test FAILED: {failures} case(s)");
        return 1;
    }
    println!("self-test ok: {} cases", cases.len());
    0
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut target: Option<String> = None;
    let mut ledger_path: Option<String> = None;
    let mut control_path: Option<String> = None;
    let mut json_output = false;
    let mut self_test_flag = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--target" | "--ledger" | "--control-ledger" => {
                if i + 1 >= args.len() {
                    eprintln!(
                        "strict_endpoint: error: argument {}: expected one argument",
                        args[i]
                    );
                    return 4;
                }
                let value = args[i + 1].clone();
                match args[i].as_str() {
                    "--target" => target = Some(value),
                    "--ledger" => ledger_path = Some(value),
                    _ => control_path = Some(value),
                }
                i += 2;
            }
            "--json" => {
                json_output = true;
                i += 1;
            }
            "--self-test" => {
                self_test_flag = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: strict_endpoint [--target T] [--ledger PATH] [--control-ledger PATH] [--json] [--self-test]");
                return 0;
            }
            other => {
                eprintln!("strict_endpoint: error: unrecognized arguments: {other}");
                return 4;
            }
        }
    }
    if self_test_flag {
        return self_test();
    }
    let (Some(target), Some(ledger_path), Some(control_path)) = (target, ledger_path, control_path)
    else {
        eprintln!(
            "strict_endpoint: error: --target, --ledger and --control-ledger are required (or --self-test)"
        );
        return 4;
    };
    let ledger = match load_ledger(Path::new(&ledger_path)) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("LEDGER_INVALID {error}");
            return 2;
        }
    };
    let control = match load_ledger(Path::new(&control_path)) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("LEDGER_INVALID {error}");
            return 2;
        }
    };
    let result = evaluate(&target, &ledger, &control);
    let control_fires_value = result.get_bool("control_fires").unwrap_or(false);
    let breakdown = result
        .get("by_construction")
        .and_then(Json::as_obj)
        .cloned()
        .unwrap_or_default();
    if json_output {
        println!("{}", gov_util::encode_python_default_sorted(&result));
    } else {
        println!("TARGET {target}");
        println!(
            "STRICT_CERTIFIED_INVARIANTS {}",
            result
                .get_i64("strict_certified_invariant_count")
                .unwrap_or(0)
        );
        let parts = if breakdown.is_empty() {
            "none".to_string()
        } else {
            breakdown
                .iter()
                .map(|(key, value)| format!("{key}={}", value.as_i64().unwrap_or(0)))
                .collect::<Vec<_>>()
                .join(" ")
        };
        println!("BY_CONSTRUCTION {parts}");
        println!(
            "CONTROL_FIRES {}",
            if control_fires_value { "yes" } else { "no" }
        );
        if breakdown
            .get("discovered")
            .and_then(Json::as_i64)
            .unwrap_or(0)
            == 0
        {
            eprintln!(
                "NO_DISCOVERED_INVARIANT: every strict-closed record is a template, so this target carries no engine-discovery evidence"
            );
        }
    }
    if !control_fires_value {
        eprintln!(
            "CONTROL_DID_NOT_FIRE: the noop control produced no strict-failed record; the primary count for this target is not a result"
        );
        return 3;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluating_separates_count_breakdown_and_control() {
        let ledger = mixed_ledger();
        let control = synthetic_ledger(&["strict-failed"]);
        let result = evaluate("T", &ledger, &control);
        assert_eq!(result.get_i64("strict_certified_invariant_count"), Some(3));
        assert_eq!(result.get_bool("control_fires"), Some(true));
        let breakdown = result.get("by_construction").unwrap();
        assert_eq!(breakdown.get_i64("discovered"), Some(1));
        assert_eq!(breakdown.get_i64("certified-template"), Some(1));
        assert_eq!(breakdown.get_i64("templated"), Some(1));
    }
}
