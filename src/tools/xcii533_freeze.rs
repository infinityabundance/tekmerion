//! Native Rust port of `research/experiments/xcii533/freeze_run.py`
//! (T11.131.7f), including the two-phase (blended) freeze validation.

use std::path::{Path, PathBuf};

use crate::tools::experiment_freeze as common;
use crate::tools::experiment_identity::{self as identity, IdentitySpec};
use crate::tools::py_json::J;

pub const DELIVERABLE: &str = "T11.93.2";
pub const EXPERIMENT: &str = "XCII.533";
pub const EMITTER: &str = "target/debug/emit_x86";
pub const PASS_CLOSE: &str = "src/tools/arith_derive/pass_close.rs";
pub const GENERATOR: &str = "research/experiments/xcii464/generate_variants.py";
pub const POPULATION: &str = ".bench/xcii533/generator-manifest.json";
pub const MANIFEST: &str = "research/experiments/xcii533/variant-manifest.json";
pub const FREEZE: &str = "research/experiments/xcii533/sweep-freeze.json";
pub const PHASES: &str = "research/experiments/xcii533/phases.json";
pub const OPERATORS: &[&str] = &[
    "register_permutation",
    "schedule_reordering",
    "instruction_substitution",
];

pub fn spec() -> IdentitySpec {
    IdentitySpec {
        deliverable: DELIVERABLE.to_string(),
        experiment: EXPERIMENT.to_string(),
        emitter_path: EMITTER.to_string(),
        pass_close_path: PASS_CLOSE.to_string(),
        generator_path: GENERATOR.to_string(),
        population_path: POPULATION.to_string(),
        manifest_path: MANIFEST.to_string(),
        hol_entry_files: vec![
            ".bench/hol-light-stamp3/hol.sh".to_string(),
            ".bench/hol-light-stamp3/hol_lib.cmxa".to_string(),
        ],
        library_files: vec![
            ".bench/xcii34/gen/x25_prelude_x86.cmx".to_string(),
            ".bench/xcii34/gen/x25_prelude_x86.ml".to_string(),
            ".bench/xcii34/gen/x25_defs.cmx".to_string(),
            ".bench/xcii34/gen/x25_defs.ml".to_string(),
        ],
        seeds: vec![
            ("register_permutation".to_string(), J::int(5331)),
            ("schedule_reordering".to_string(), J::int(5332)),
            ("instruction_substitution".to_string(), J::int(5333)),
        ],
        budgets: vec![
            ("cap".to_string(), "3G".to_string()),
            ("timeout".to_string(), "900".to_string()),
        ],
    }
}

pub fn compute_identity(repo: &Path) -> Result<J, String> {
    common::compute_identity(&spec(), repo)
}

pub fn compute_freeze(repo: &Path) -> Result<J, String> {
    common::compute_freeze(&spec(), repo)
}

pub fn write_freeze(path: &Path, repo: &Path) -> Result<J, String> {
    common::write_freeze(&spec(), path, repo)
}

fn truthy(value: Option<&J>) -> bool {
    match value {
        Some(J::Null) | None => false,
        Some(J::Bool(b)) => *b,
        Some(J::Int(i)) => *i != 0,
        Some(J::UInt(u)) => *u != 0,
        Some(J::Str(s)) => !s.is_empty(),
        Some(J::Arr(a)) => !a.is_empty(),
        Some(J::Obj(o)) => !o.is_empty(),
        Some(J::IntKeyObj(o)) => !o.is_empty(),
        Some(J::BigInt(t)) => t != "0",
        Some(J::Float(f)) => *f != 0.0,
    }
}

fn phases_of(freeze: &J) -> Option<&[J]> {
    freeze.get("phases").and_then(J::as_arr)
}

fn phase_number(phase: &J) -> J {
    phase.get("phase").cloned().unwrap_or(J::Null)
}

fn phase_for<'a>(
    phases: &'a [J],
    operator: Option<&str>,
    index: Option<i64>,
) -> Result<Option<&'a J>, String> {
    let mut hits: Vec<&J> = Vec::new();
    if let (Some(operator), Some(index)) = (operator, index) {
        for phase in phases {
            if let Some(bounds) = phase
                .get("ranges")
                .and_then(|ranges| ranges.get(operator))
                .and_then(J::as_arr)
            {
                if bounds.len() == 2 {
                    let lo = bounds[0].as_i64();
                    let hi = bounds[1].as_i64();
                    if let (Some(lo), Some(hi)) = (lo, hi) {
                        if lo <= index && index <= hi {
                            hits.push(phase);
                        }
                    }
                }
            }
        }
    }
    if hits.len() > 1 {
        let op_repr = operator
            .map(crate::tools::gov_util::py_repr)
            .unwrap_or_else(|| "None".to_string());
        let idx_text = index
            .map(|i| i.to_string())
            .unwrap_or_else(|| "None".to_string());
        let phase_list: Vec<String> = hits.iter().map(|p| phase_number(p).py_repr()).collect();
        return Err(format!(
            "({op_repr}, {idx_text}) is covered by more than one phase: [{}]",
            phase_list.join(", ")
        ));
    }
    Ok(hits.into_iter().next())
}

/// Structural and cross-phase validation of a blended record.
pub fn validate_phases(freeze: &J) -> Result<(), String> {
    let phases = match freeze.get("phases").and_then(J::as_arr) {
        Some(phases) if !phases.is_empty() => phases,
        _ => return Err("blended freeze has no phases".to_string()),
    };
    let mut numbers: Vec<J> = Vec::new();
    for phase in phases {
        let number = phase_number(phase);
        if numbers
            .iter()
            .any(|existing| identity::py_eq(existing, &number))
        {
            return Err(format!("duplicate phase number {}", number.py_str()));
        }
        numbers.push(number.clone());
        let identity_value = match phase.get("identity") {
            Some(J::Obj(_)) => phase.get("identity").cloned().unwrap_or(J::Null),
            _ => return Err(format!("phase {} has no identity", number.py_str())),
        };
        let expected = identity::experiment_id(&identity_value).map_err(|e| e.0)?;
        let recorded_id = phase.get("experiment_id");
        let matches = recorded_id
            .and_then(J::as_str)
            .map(|s| s == expected)
            .unwrap_or(false);
        if !matches {
            return Err(format!(
                "phase {} experiment_id {} does not hash its identity ({expected})",
                number.py_str(),
                common::option_str(recorded_id)
            ));
        }
        let ranges = match phase.get("ranges") {
            Some(J::Obj(members)) if !members.is_empty() => members,
            _ => return Err(format!("phase {} has no ranges", number.py_str())),
        };
        for (op, bounds) in ranges {
            if !OPERATORS.contains(&op.as_str()) {
                return Err(format!(
                    "phase {} names an unknown operator {}",
                    number.py_str(),
                    crate::tools::gov_util::py_repr(op)
                ));
            }
            let valid = match bounds {
                J::Arr(items) if items.len() == 2 => match (items[0].as_i64(), items[1].as_i64()) {
                    (Some(lo), Some(hi)) => lo <= hi,
                    _ => false,
                },
                _ => false,
            };
            if !valid {
                return Err(format!(
                    "phase {} range for {op} is invalid: {}",
                    number.py_str(),
                    bounds.py_repr()
                ));
            }
        }
        let counts = match phase.get("counts") {
            Some(J::Obj(_)) => phase.get("counts").cloned().unwrap_or(J::Null),
            _ => J::Obj(Vec::new()),
        };
        let mut values: Vec<(String, i64)> = Vec::new();
        for key in ["attempted", "checked", "failed"] {
            let value = counts.get(key);
            let valid = match value {
                Some(J::Int(v)) if *v >= 0 => Some(*v),
                Some(J::UInt(v)) => i64::try_from(*v).ok().filter(|v| *v >= 0),
                _ => None,
            };
            match valid {
                Some(v) => values.push((key.to_string(), v)),
                None => {
                    return Err(format!(
                        "phase {} count {key} is not a non-negative int",
                        number.py_str()
                    ))
                }
            }
        }
        let attempted = values
            .iter()
            .find(|(k, _)| k == "attempted")
            .map(|(_, v)| *v)
            .unwrap_or(0);
        let checked = values
            .iter()
            .find(|(k, _)| k == "checked")
            .map(|(_, v)| *v)
            .unwrap_or(0);
        let failed = values
            .iter()
            .find(|(k, _)| k == "failed")
            .map(|(_, v)| *v)
            .unwrap_or(0);
        if checked + failed != attempted {
            return Err(format!(
                "phase {} counts do not add up: {checked}+{failed} != {attempted}",
                number.py_str()
            ));
        }
        if let Some(reconstructed) = phase.get("reconstructed") {
            if !matches!(reconstructed, J::Null) {
                let members = match reconstructed {
                    J::Obj(members) => members,
                    _ => {
                        return Err(format!(
                            "phase {} reconstructed is not an object",
                            number.py_str()
                        ))
                    }
                };
                let identity_keys: Vec<String> = match &identity_value {
                    J::Obj(members) => members.iter().map(|(k, _)| k.clone()).collect(),
                    _ => Vec::new(),
                };
                let mut unknown: Vec<String> = members
                    .iter()
                    .map(|(k, _)| k.clone())
                    .filter(|k| !identity_keys.contains(k))
                    .collect();
                unknown.sort();
                if !unknown.is_empty() {
                    let rendered: Vec<String> = unknown
                        .iter()
                        .map(|k| crate::tools::gov_util::py_repr(k))
                        .collect();
                    return Err(format!(
                        "phase {} marks unknown components reconstructed: [{}]",
                        number.py_str(),
                        rendered.join(", ")
                    ));
                }
                if members
                    .iter()
                    .any(|(_, value)| !matches!(value, J::Bool(true)))
                {
                    return Err(format!(
                        "phase {} reconstructed markers must all be true",
                        number.py_str()
                    ));
                }
            }
        }
    }
    for (i, a) in phases.iter().enumerate() {
        for b in phases.iter().skip(i + 1) {
            if let (Some(ranges_a), Some(ranges_b)) = (
                a.get("ranges").and_then(J::as_obj),
                b.get("ranges").and_then(J::as_obj),
            ) {
                for (op, ra) in ranges_a {
                    if let Some((_, rb)) = ranges_b.iter().find(|(k, _)| k == op) {
                        let overlap = match (ra.as_arr(), rb.as_arr()) {
                            (Some(a_arr), Some(b_arr)) if a_arr.len() == 2 && b_arr.len() == 2 => {
                                match (
                                    a_arr[0].as_i64(),
                                    a_arr[1].as_i64(),
                                    b_arr[0].as_i64(),
                                    b_arr[1].as_i64(),
                                ) {
                                    (Some(a0), Some(a1), Some(b0), Some(b1)) => {
                                        !(a1 < b0 || b1 < a0)
                                    }
                                    _ => false,
                                }
                            }
                            _ => false,
                        };
                        if overlap {
                            return Err(format!(
                                "phase {} and {} overlap on {op}: {} vs {}",
                                phase_number(a).py_str(),
                                phase_number(b).py_str(),
                                ra.py_repr(),
                                rb.py_repr()
                            ));
                        }
                    }
                }
            }
        }
    }
    let expected_ids = J::obj(
        phases
            .iter()
            .map(|p| {
                (
                    format!("phase{}", phase_number(p).py_str()),
                    p.get("experiment_id").cloned().unwrap_or(J::Null),
                )
            })
            .collect::<Vec<_>>(),
    );
    let actual_ids = freeze.get("experiment_ids");
    let matches = actual_ids
        .map(|actual| identity::py_eq(actual, &expected_ids))
        .unwrap_or(false);
    if !matches {
        return Err(format!(
            "experiment_ids {} do not match the phases ({})",
            common::option_repr(actual_ids),
            expected_ids.py_repr()
        ));
    }
    Ok(())
}

pub fn load_freeze(path: Option<&Path>, repo: &Path) -> Result<J, String> {
    let resolved = match path {
        Some(path) => path.to_path_buf(),
        None => repo.join(FREEZE),
    };
    if !resolved.is_file() {
        return Err(format!(
            "freeze file missing: {}; run 'freeze_run.py --write' first",
            resolved.display()
        ));
    }
    common::read_json(&resolved)
}

pub fn check_freeze(path: Option<&Path>, repo: &Path, live: Option<&J>) -> Result<J, String> {
    identity::require_clean_src(repo).map_err(|e| e.0)?;
    let resolved = match path {
        Some(path) => path.to_path_buf(),
        None => repo.join(FREEZE),
    };
    let frozen = load_freeze(Some(&resolved), repo)?;
    if truthy(frozen.get("blended")) {
        validate_phases(&frozen)?;
        return Ok(frozen);
    }
    common::check_single_identity(&frozen, &resolved, &spec(), repo, live, true)?;
    Ok(frozen)
}

pub fn write_blended(path: &Path, repo: &Path, phases_file: Option<&Path>) -> Result<J, String> {
    if !path.is_file() {
        return Err(format!(
            "no single-phase freeze at {}; run 'freeze_run.py --write' first",
            path.display()
        ));
    }
    let current = common::read_json(path)?;
    let base = if truthy(current.get("blended")) {
        phases_of(&current)
            .and_then(|phases| {
                phases
                    .iter()
                    .find(|p| p.get("phase").and_then(J::as_i64) == Some(2))
            })
            .and_then(|p| p.get("identity"))
            .cloned()
            .ok_or_else(|| "blended freeze has no phase 2 identity".to_string())?
    } else {
        let base = current
            .get("identity")
            .cloned()
            .ok_or_else(|| "current freeze has no identity".to_string())?;
        let record = identity::freeze_record(&spec(), &base).map_err(|e| e.0)?;
        for key in common::MIRROR_KEYS {
            if let Some(value) = current.get(key) {
                let expected = record.get(key).cloned().unwrap_or(J::Null);
                if !identity::py_eq(value, &expected) {
                    return Err(format!(
                        "current freeze {key} does not match its identity; rewrite it"
                    ));
                }
            }
        }
        base
    };
    let phases_path = match phases_file {
        Some(path) => path.to_path_buf(),
        None => repo.join(PHASES),
    };
    let spec_doc = common::read_json(&phases_path)?;
    let base = identity::bind_src(&base, repo).map_err(|e| e.0)?;
    let spec_phases = spec_doc
        .get("phases")
        .and_then(J::as_arr)
        .ok_or_else(|| "phases file has no phases".to_string())?;
    let mut phases: Vec<J> = Vec::new();
    for phase in spec_phases {
        let mut phase_identity = base.clone();
        let overrides = match phase.get("overrides") {
            Some(J::Obj(members)) => members.clone(),
            _ => Vec::new(),
        };
        let identity_keys: Vec<String> = match &phase_identity {
            J::Obj(members) => members.iter().map(|(k, _)| k.clone()).collect(),
            _ => Vec::new(),
        };
        let mut unknown: Vec<String> = overrides
            .iter()
            .map(|(k, _)| k.clone())
            .filter(|k| !identity_keys.contains(k))
            .collect();
        unknown.sort();
        if !unknown.is_empty() {
            let rendered: Vec<String> = unknown
                .iter()
                .map(|k| crate::tools::gov_util::py_repr(k))
                .collect();
            return Err(format!(
                "phase {} overrides unknown keys: [{}]",
                phase_number(phase).py_str(),
                rendered.join(", ")
            ));
        }
        for (key, value) in overrides {
            phase_identity.insert(&key, value);
        }
        let experiment_id = identity::experiment_id(&phase_identity).map_err(|e| e.0)?;
        let mut record_members: Vec<(String, J)> = vec![
            ("phase".to_string(), phase_number(phase)),
            (
                "label".to_string(),
                phase.get("label").cloned().unwrap_or_else(|| J::str("")),
            ),
            ("identity".to_string(), phase_identity),
            ("experiment_id".to_string(), J::str(experiment_id)),
            (
                "ranges".to_string(),
                phase.get("ranges").cloned().unwrap_or(J::Null),
            ),
            (
                "counts".to_string(),
                phase.get("counts").cloned().unwrap_or(J::Null),
            ),
        ];
        if truthy(phase.get("reconstructed")) {
            let reconstructed = match phase.get("reconstructed") {
                Some(J::Obj(members)) => J::obj(members.clone()),
                other => other.cloned().unwrap_or(J::Null),
            };
            record_members.push(("reconstructed".to_string(), reconstructed));
        }
        phases.push(J::obj(record_members));
    }
    let experiment_ids = J::obj(
        phases
            .iter()
            .map(|p| {
                (
                    format!("phase{}", phase_number(p).py_str()),
                    p.get("experiment_id").cloned().unwrap_or(J::Null),
                )
            })
            .collect::<Vec<_>>(),
    );
    let record = J::obj(vec![
        ("schema", J::str("tekmerion-sweep-freeze/2")),
        ("deliverable", J::str(DELIVERABLE)),
        ("experiment", J::str(EXPERIMENT)),
        ("emitter_path", J::str(EMITTER)),
        ("pass_close_path", J::str(PASS_CLOSE)),
        ("generator_path", J::str(GENERATOR)),
        ("population_manifest_path", J::str(POPULATION)),
        ("manifest_path", J::str(MANIFEST)),
        ("blended", J::bool(true)),
        (
            "boundary_commits",
            spec_doc
                .get("boundary_commits")
                .cloned()
                .unwrap_or_else(|| J::Arr(Vec::new())),
        ),
        ("phases", J::arr(phases)),
        ("experiment_ids", experiment_ids),
    ]);
    validate_phases(&record)?;
    common::write_pretty(path, &record)?;
    Ok(record)
}

pub fn check_manifest(freeze: &J, manifest: &J) -> Result<J, String> {
    if !truthy(freeze.get("blended")) {
        return Err("check_manifest needs a blended freeze".to_string());
    }
    validate_phases(freeze)?;
    if !matches!(manifest.get("blended"), Some(J::Bool(true))) {
        return Err("blended manifest must record blended=true".to_string());
    }
    let freeze_ids = freeze.get("experiment_ids").cloned().unwrap_or(J::Null);
    let manifest_ids = manifest.get("experiment_ids");
    if manifest_ids
        .map(|value| !identity::py_eq(value, &freeze_ids))
        .unwrap_or(true)
    {
        return Err(format!(
            "manifest experiment_ids {} do not match the freeze {}",
            common::option_repr(manifest_ids),
            freeze_ids.py_repr()
        ));
    }
    let phases = freeze.get("phases").and_then(J::as_arr).unwrap_or(&[]);
    let declared_counts = J::obj(
        phases
            .iter()
            .map(|p| {
                (
                    format!("phase{}", phase_number(p).py_str()),
                    p.get("counts").cloned().unwrap_or(J::Null),
                )
            })
            .collect::<Vec<_>>(),
    );
    let manifest_phase_counts = manifest.get("phase_counts");
    if manifest_phase_counts
        .map(|value| !identity::py_eq(value, &declared_counts))
        .unwrap_or(true)
    {
        return Err(format!(
            "manifest phase_counts {} do not match the freeze {}",
            common::option_repr(manifest_phase_counts),
            declared_counts.py_repr()
        ));
    }

    let mut counts: Vec<(i64, [i64; 3])> = Vec::new();
    for phase in phases {
        let n = phase.get("phase").and_then(J::as_i64).unwrap_or(0);
        counts.push((n, [0, 0, 0]));
    }
    let variants = manifest.get("variants").and_then(J::as_arr).unwrap_or(&[]);
    for row in variants {
        let op = row.get("operator").and_then(J::as_str);
        let index = row.get("index").and_then(J::as_i64);
        let phase = phase_for(phases, op, index)?.ok_or_else(|| {
            format!(
                "row {} {} is outside every phase range",
                common::option_str(row.get("operator")),
                common::option_str(row.get("index"))
            )
        })?;
        let expected = phase.get("experiment_id").and_then(J::as_str).unwrap_or("");
        let actual = row.get("experiment_id");
        let actual_matches = actual
            .and_then(J::as_str)
            .map(|s| s == expected)
            .unwrap_or(false);
        if !actual_matches {
            let index_text = match index {
                Some(i) => format!("{i:03}"),
                None => "None".to_string(),
            };
            return Err(format!(
                "row {} {index_text} carries experiment_id {}, but phase {} is {expected}",
                common::option_str(row.get("operator")),
                common::option_str(actual),
                phase_number(phase).py_str()
            ));
        }
        let status = row.get("kernel_status").and_then(J::as_str);
        if status != Some("not-run") {
            let n = phase.get("phase").and_then(J::as_i64).unwrap_or(0);
            if let Some((_, bucket)) = counts.iter_mut().find(|(num, _)| *num == n) {
                bucket[0] += 1;
                if status == Some("checked") {
                    bucket[1] += 1;
                } else {
                    bucket[2] += 1;
                }
            }
        }
    }
    for phase in phases {
        let n = phase.get("phase").and_then(J::as_i64).unwrap_or(0);
        let declared = phase.get("counts").cloned().unwrap_or(J::Null);
        let got_bucket = counts
            .iter()
            .find(|(num, _)| *num == n)
            .map(|(_, b)| *b)
            .unwrap_or([0, 0, 0]);
        let got = J::obj(vec![
            ("attempted", J::int(got_bucket[0])),
            ("checked", J::int(got_bucket[1])),
            ("failed", J::int(got_bucket[2])),
        ]);
        if !identity::py_eq(&got, &declared) {
            return Err(format!(
                "phase {} rows count {}, which does not reconcile with the record {}",
                phase_number(phase).py_str(),
                got.py_repr(),
                declared.py_repr()
            ));
        }
    }
    let result = J::IntKeyObj(
        counts
            .into_iter()
            .map(|(n, bucket)| {
                (
                    n,
                    J::obj(vec![
                        ("attempted", J::int(bucket[0])),
                        ("checked", J::int(bucket[1])),
                        ("failed", J::int(bucket[2])),
                    ]),
                )
            })
            .collect(),
    );
    Ok(result)
}

pub fn stamp_manifest(manifest_path: &Path, freeze_path: &Path, repo: &Path) -> Result<J, String> {
    let freeze = common::read_json(freeze_path)?;
    if !truthy(freeze.get("blended")) {
        return identity::stamp_manifest(manifest_path, freeze_path, repo).map_err(|e| e.0);
    }
    validate_phases(&freeze)?;
    if !manifest_path.is_file() {
        return Err(format!(
            "variant manifest missing: {}",
            manifest_path.display()
        ));
    }
    let mut data = common::read_json(manifest_path)?;
    let phases = freeze.get("phases").and_then(J::as_arr).unwrap_or(&[]);
    if let Some(J::Arr(rows)) = data.get_mut("variants") {
        for row in rows.iter_mut() {
            let op = row
                .get("operator")
                .and_then(J::as_str)
                .map(|s| s.to_string());
            let index = row.get("index").and_then(J::as_i64);
            let phase = phase_for(phases, op.as_deref(), index)?.ok_or_else(|| {
                format!(
                    "row {} {} is outside every phase range",
                    common::option_str(row.get("operator")),
                    common::option_str(row.get("index"))
                )
            })?;
            let experiment_id = phase.get("experiment_id").cloned().unwrap_or(J::Null);
            row.insert("experiment_id", experiment_id);
        }
    }
    data.insert("blended", J::bool(true));
    data.insert(
        "experiment_ids",
        freeze.get("experiment_ids").cloned().unwrap_or(J::Null),
    );
    let phase_counts = J::obj(
        phases
            .iter()
            .map(|p| {
                (
                    format!("phase{}", phase_number(p).py_str()),
                    p.get("counts").cloned().unwrap_or(J::Null),
                )
            })
            .collect::<Vec<_>>(),
    );
    data.insert("phase_counts", phase_counts);
    if let J::Obj(members) = &mut data {
        members.retain(|(key, _)| key != "experiment_id");
    }
    data.insert("freeze", freeze.clone());
    check_manifest(&freeze, &data)?;
    common::write_pretty(manifest_path, &data)?;
    Ok(data)
}

pub fn migrate(legacy_path: &Path, path: &Path, repo: &Path) -> Result<J, String> {
    common::migrate(&spec(), legacy_path, path, repo)
}

fn arg_path(root: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    let mut write = false;
    let mut check = false;
    let mut write_blended_flag = false;
    let mut migrate_flag: Option<String> = None;
    let mut stamp_flag: Option<String> = None;
    let mut file: Option<String> = None;
    let mut phases_file: Option<String> = None;
    let mut manifest_arg: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                (name.to_string(), Some(value.to_string()))
            }
            _ => (arg.clone(), None),
        };
        let value_of = |i: &mut usize| -> Result<String, String> {
            match inline.clone() {
                Some(value) => Ok(value),
                None => {
                    *i += 1;
                    if *i >= argv.len() {
                        Err(format!("argument {name}: expected one argument"))
                    } else {
                        Ok(argv[*i].clone())
                    }
                }
            }
        };
        match name.as_str() {
            "--write" => write = true,
            "--check" => check = true,
            "--write-blended" => write_blended_flag = true,
            "--migrate" => match value_of(&mut i) {
                Ok(value) => migrate_flag = Some(value),
                Err(error) => {
                    eprintln!("freeze_run.py: error: {error}");
                    return 2;
                }
            },
            "--stamp-manifest" => match value_of(&mut i) {
                Ok(value) => stamp_flag = Some(value),
                Err(error) => {
                    eprintln!("freeze_run.py: error: {error}");
                    return 2;
                }
            },
            "--file" => match value_of(&mut i) {
                Ok(value) => file = Some(value),
                Err(error) => {
                    eprintln!("freeze_run.py: error: {error}");
                    return 2;
                }
            },
            "--phases-file" => match value_of(&mut i) {
                Ok(value) => phases_file = Some(value),
                Err(error) => {
                    eprintln!("freeze_run.py: error: {error}");
                    return 2;
                }
            },
            "--manifest" => match value_of(&mut i) {
                Ok(value) => manifest_arg = Some(value),
                Err(error) => {
                    eprintln!("freeze_run.py: error: {error}");
                    return 2;
                }
            },
            "-h" | "--help" => {
                println!("usage: freeze_run.py [-h] (--write | --check | --write-blended | --migrate OLD | --stamp-manifest MANIFEST) [--file FILE] [--phases-file PHASES_FILE] [--manifest MANIFEST]");
                return 0;
            }
            other => {
                eprintln!("freeze_run.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let modes = usize::from(write)
        + usize::from(check)
        + usize::from(write_blended_flag)
        + usize::from(migrate_flag.is_some())
        + usize::from(stamp_flag.is_some());
    if modes == 0 {
        eprintln!("freeze_run.py: error: one of the arguments --write --check --write-blended --migrate --stamp-manifest is required");
        return 2;
    }
    if modes > 1 {
        eprintln!("freeze_run.py: error: the arguments --write --check --write-blended --migrate --stamp-manifest are mutually exclusive");
        return 2;
    }
    let default_path = common::default_path(root, FREEZE, file.as_deref());
    let path = if file.is_some() {
        default_path
    } else {
        root.join(FREEZE)
    };
    if let Some(manifest) = stamp_flag {
        let manifest_path = arg_path(root, &manifest);
        return match stamp_manifest(&manifest_path, &path, root) {
            Ok(data) => {
                let rows = data
                    .get("variants")
                    .and_then(J::as_arr)
                    .map(|items| items.len())
                    .unwrap_or(0);
                let ids = data
                    .get("experiment_ids")
                    .or_else(|| data.get("experiment_id"))
                    .cloned()
                    .unwrap_or(J::Null);
                println!(
                    "stamped manifest: {manifest} rows= {rows} experiment_ids= {}",
                    ids.py_str()
                );
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
    }
    if let Some(legacy) = migrate_flag {
        let legacy_path = arg_path(root, &legacy);
        return match migrate(&legacy_path, &path, root) {
            Ok(data) => {
                let id = common::option_str(data.get("experiment_id"));
                let payload = J::obj(vec![("experiment_id", J::str(id))]);
                println!("migrated freeze: {}", payload.dumps_default(true));
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
    }
    if write {
        return match write_freeze(&path, root) {
            Ok(data) => {
                let id = common::option_str(data.get("experiment_id"));
                let payload = J::obj(vec![("experiment_id", J::str(id))]);
                println!("wrote freeze: {}", payload.dumps_default(true));
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
    }
    if write_blended_flag {
        let phases_path = phases_file.as_deref().map(|value| {
            let path = Path::new(value);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                root.join(path)
            }
        });
        return match write_blended(&path, root, phases_path.as_deref()) {
            Ok(data) => {
                let ids = data.get("experiment_ids").cloned().unwrap_or(J::Null);
                let payload = J::obj(vec![("experiment_ids", ids)]);
                println!("wrote blended freeze: {}", payload.dumps_default(true));
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
    }
    match check_freeze(Some(&path), root, None) {
        Ok(frozen) => {
            if truthy(frozen.get("blended")) {
                let manifest_path = match &manifest_arg {
                    Some(value) => arg_path(root, value),
                    None => {
                        let rel_manifest = frozen
                            .get("manifest_path")
                            .and_then(J::as_str)
                            .unwrap_or("");
                        root.join(rel_manifest)
                    }
                };
                let manifest = match common::read_json(&manifest_path) {
                    Ok(value) => value,
                    Err(error) => {
                        eprintln!("freeze check FAILED: {error}");
                        return 1;
                    }
                };
                match check_manifest(&frozen, &manifest) {
                    Ok(counts) => {
                        let ids = frozen.get("experiment_ids").cloned().unwrap_or(J::Null);
                        println!(
                            "freeze matches blended record experiment_ids={} counts={}",
                            ids.py_str(),
                            counts.py_repr()
                        );
                        0
                    }
                    Err(error) => {
                        eprintln!("freeze check FAILED: {error}");
                        1
                    }
                }
            } else {
                let id = common::option_str(frozen.get("experiment_id"));
                println!("freeze matches experiment_id={id}");
                0
            }
        }
        Err(error) => {
            eprintln!("freeze check FAILED: {error}");
            1
        }
    }
}
