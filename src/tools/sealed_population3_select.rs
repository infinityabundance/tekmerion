//! Native port of `research/sealed/population3/select_population3.py`
//! (T11.131.6b). **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::select_sealed_targets::{
    build_manifest, is_canonical, load_receipts, load_rows_from, resolve_object, resolve_spec,
    Candidate, Selection,
};

pub const PRIMARY_OPS: [&str; 5] = ["inv", "mldsa", "mlkem", "montinv", "sha3"];
pub const RELAXED_OPS: [&str; 3] = ["demont", "inv", "montinv"];
pub const TARGET_OPS: [&str; 6] = ["demont", "inv", "mldsa", "mlkem", "montinv", "sha3"];
pub const CENSUS_ONLY_RELAXED: [&str; 1] = ["arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT"];
pub const HELD_OUT: [&str; 4] = ["25519", "secp256k1", "p256k1", "sm2"];
pub const PER_ARCH: usize = 6;
pub const MIN_DISTINCT_OPS: usize = 6;

fn relaxation_document() -> PValue {
    PValue::obj(vec![
        ("kind", PValue::str("op-level-exclusion")),
        (
            "ops",
            PValue::Arr(
                RELAXED_OPS
                    .iter()
                    .map(|s| PValue::str(*s))
                    .collect(),
            ),
        ),
        (
            "census_only_task_ids",
            PValue::Arr(
                CENSUS_ONLY_RELAXED
                    .iter()
                    .map(|s| PValue::str(*s))
                    .collect(),
            ),
        ),
        (
            "reason",
            PValue::str(
                "The preregistered rule excludes every op of a population-1/2 task, and the ledger leaves only 5 untouched ops.  To reach the 6-op gate and honour the Montgomery preference, the op-level exclusion is relaxed for three census-only Montgomery ops: demont (admitting only the untouched arm.bignum_demont_p384, whose full id appears in no receipt and whose range is omitted from the XCII.552 §2 calibration set), and inv and montinv (admitting only untouched ids whose full id appears in no receipt and which XCII.546 types as close refusals).",
            ),
        ),
        (
            "not_relaxed",
            PValue::str(
                "No population-1/2 task id is relaxed; the 8 development-exposed/unknown census montgomery_reduction ids and every montmul/montsqr id named in the XCII.17-20/38 development receipts stay excluded.",
            ),
        ),
    ])
}

fn top_level_keys(text: &str) -> Result<Vec<String>, String> {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let skip_ws = |pos: &mut usize| {
        while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\r' | b'\n') {
            *pos += 1;
        }
    };
    let parse_string = |pos: &mut usize| -> Result<String, String> {
        if bytes.get(*pos) != Some(&b'"') {
            return Err(format!("invalid JSON at byte {}", *pos));
        }
        *pos += 1;
        let start = *pos;
        let mut escaped = false;
        while *pos < bytes.len() {
            let b = bytes[*pos];
            if escaped {
                escaped = false;
                *pos += 1;
                continue;
            }
            if b == b'\\' {
                escaped = true;
                *pos += 1;
                continue;
            }
            if b == b'"' {
                let raw = &text[start..*pos];
                *pos += 1;
                return Ok(raw.to_string());
            }
            *pos += 1;
        }
        Err("unterminated string".to_string())
    };
    skip_ws(&mut pos);
    if bytes.get(pos) != Some(&b'{') {
        return Err("problems.json is not a JSON object".to_string());
    }
    pos += 1;
    skip_ws(&mut pos);
    let mut keys = Vec::new();
    if bytes.get(pos) == Some(&b'}') {
        return Ok(keys);
    }
    loop {
        skip_ws(&mut pos);
        let key = parse_string(&mut pos)?;
        keys.push(key);
        skip_ws(&mut pos);
        if bytes.get(pos) != Some(&b':') {
            return Err(format!("invalid JSON at byte {pos}"));
        }
        pos += 1;
        // Skip value with a depth-aware scanner.
        let mut depth = 0i32;
        let mut in_string = false;
        let mut escaped = false;
        loop {
            let b = *bytes
                .get(pos)
                .ok_or_else(|| "unexpected end of JSON".to_string())?;
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                }
                pos += 1;
                continue;
            }
            match b {
                b'"' => {
                    in_string = true;
                    pos += 1;
                }
                b'{' | b'[' => {
                    depth += 1;
                    pos += 1;
                }
                b'}' | b']' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    pos += 1;
                    if depth == 0 {
                        break;
                    }
                }
                b',' if depth == 0 => break,
                _ => pos += 1,
            }
        }
        skip_ws(&mut pos);
        match bytes.get(pos).copied() {
            Some(b',') => pos += 1,
            Some(b'}') => {
                pos += 1;
                break;
            }
            _ => return Err(format!("invalid JSON at byte {pos}")),
        }
    }
    Ok(keys)
}

fn build_pool(
    root: &Path,
    rows: &[BTreeMap<String, String>],
    excluded: &BTreeSet<String>,
    receipt_text: &str,
    problems: &BTreeSet<String>,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    for row in rows {
        let status = row.get("status").cloned().unwrap_or_default();
        if status == "official_accepted" {
            continue;
        }
        let task = row.get("task").cloned().unwrap_or_default();
        if excluded.contains(&task) {
            continue;
        }
        if HELD_OUT.iter().any(|m| task.contains(m)) {
            continue;
        }
        if !problems.contains(&task) {
            continue;
        }
        let parts: Vec<&str> = task.split('.').collect();
        if parts.len() < 3 {
            continue;
        }
        let suffix = parts[2];
        if suffix.starts_with("LOCAL_") || suffix.starts_with("CORE_") {
            continue;
        }
        let base_name = parts[1];
        if suffix != format!("{}_CORRECT", base_name.to_uppercase()) {
            continue;
        }
        let op = row.get("op").cloned().unwrap_or_default();
        if PRIMARY_OPS.contains(&op.as_str()) {
            if receipt_text.contains(&task) {
                continue;
            }
        } else if !CENSUS_ONLY_RELAXED.contains(&task.as_str()) {
            continue;
        }
        let arch = row.get("arch").cloned().unwrap_or_default();
        let Some(object) = resolve_object(root, &arch, base_name) else {
            continue;
        };
        let Some(spec) = resolve_spec(root, &arch, base_name) else {
            continue;
        };
        out.push(Candidate {
            task,
            arch,
            op,
            family: row.get("family").cloned().unwrap_or_default(),
            object,
            spec: Some(spec),
            canonical: is_canonical(row),
        });
    }
    out
}

struct Group {
    arm: Vec<Candidate>,
    x86: Vec<Candidate>,
}

fn group_key(op: &str, family: &str) -> (String, String) {
    (op.to_string(), family.to_string())
}

fn select_pool(
    pool: &[Candidate],
    mentions: &BTreeMap<String, i64>,
) -> Result<(Vec<Candidate>, BTreeMap<(String, String), Group>), String> {
    let mut groups: BTreeMap<(String, String), Group> = BTreeMap::new();
    for candidate in pool {
        let key = group_key(&candidate.op, &candidate.family);
        let group = groups.entry(key).or_insert_with(|| Group {
            arm: Vec::new(),
            x86: Vec::new(),
        });
        if candidate.arch == "arm" {
            group.arm.push(candidate.clone());
        } else {
            group.x86.push(candidate.clone());
        }
    }
    if groups.is_empty() {
        return Err("select_population3: empty candidate pool".to_string());
    }
    for group in groups.values_mut() {
        group
            .arm
            .sort_by(|a, b| (!a.canonical, a.task.clone()).cmp(&(!b.canonical, b.task.clone())));
        group
            .x86
            .sort_by(|a, b| (!a.canonical, a.task.clone()).cmp(&(!b.canonical, b.task.clone())));
    }
    let group_canonical = |group: &Group| {
        group.arm.iter().any(|c| c.canonical) || group.x86.iter().any(|c| c.canonical)
    };
    let mut order: Vec<(String, String)> = groups.keys().cloned().collect();
    order.sort_by(|a, b| {
        let ca = group_canonical(&groups[a]);
        let cb = group_canonical(&groups[b]);
        (
            !ca,
            mentions.get(&a.0).copied().unwrap_or(0),
            a.0.clone(),
            a.1.clone(),
        )
            .cmp(&(
                !cb,
                mentions.get(&b.0).copied().unwrap_or(0),
                b.0.clone(),
                b.1.clone(),
            ))
    });
    let mut selected: Vec<Candidate> = Vec::new();
    let mut used: BTreeSet<(String, String)> = BTreeSet::new();
    let mut count_arm = 0usize;
    let mut count_x86 = 0usize;
    let arch_for = |key: &(String, String),
                    prefer: &str,
                    groups: &BTreeMap<(String, String), Group>,
                    count_arm: usize,
                    count_x86: usize|
     -> Option<&'static str> {
        let order = if prefer == "arm" {
            ["arm", "x86"]
        } else {
            ["x86", "arm"]
        };
        for arch in order {
            let group = &groups[key];
            let nonempty = if arch == "arm" {
                !group.arm.is_empty()
            } else {
                !group.x86.is_empty()
            };
            let count = if arch == "arm" { count_arm } else { count_x86 };
            if nonempty && count < PER_ARCH {
                return Some(if arch == "arm" { "arm" } else { "x86" });
            }
        }
        None
    };
    for op in TARGET_OPS {
        let op_groups: Vec<(String, String)> = order
            .iter()
            .filter(|g| g.0 == op && !used.contains(*g))
            .cloned()
            .collect();
        if op_groups.is_empty() {
            return Err(format!(
                "select_population3: no group for required op {}",
                crate::tools::gov_util::py_repr(op)
            ));
        }
        let prefer = if count_arm <= count_x86 { "arm" } else { "x86" };
        let mut chosen = false;
        for key in op_groups {
            let Some(arch) = arch_for(&key, prefer, &groups, count_arm, count_x86) else {
                continue;
            };
            let group = &groups[&key];
            let candidate = if arch == "arm" {
                group.arm[0].clone()
            } else {
                group.x86[0].clone()
            };
            selected.push(candidate);
            used.insert(key);
            if arch == "arm" {
                count_arm += 1;
            } else {
                count_x86 += 1;
            }
            chosen = true;
            break;
        }
        if !chosen {
            return Err(format!(
                "select_population3: cannot place op {} under quota",
                crate::tools::gov_util::py_repr(op)
            ));
        }
    }
    for key in &order {
        if count_arm == PER_ARCH && count_x86 == PER_ARCH {
            break;
        }
        if used.contains(key) {
            continue;
        }
        let prefer = if count_arm < count_x86 { "arm" } else { "x86" };
        let Some(arch) = arch_for(key, prefer, &groups, count_arm, count_x86) else {
            continue;
        };
        let group = &groups[key];
        let candidate = if arch == "arm" {
            group.arm[0].clone()
        } else {
            group.x86[0].clone()
        };
        selected.push(candidate);
        used.insert(key.clone());
        if arch == "arm" {
            count_arm += 1;
        } else {
            count_x86 += 1;
        }
    }
    if count_arm != PER_ARCH || count_x86 != PER_ARCH {
        return Err(format!(
            "select_population3: quota not met (arm={count_arm}, x86={count_x86})"
        ));
    }
    selected.sort_by(|a, b| a.task.cmp(&b.task));
    Ok((selected, groups))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut out = root.join("research/sealed/population3/targets.json");
    let mut dry_run = false;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_population3: error: --out requires a value");
                    return 2;
                }
                out = PathBuf::from(&argv[i]);
            }
            "--dry-run" => dry_run = true,
            "-h" | "--help" => {
                println!("usage: select_population3 [-h] [--out OUT] [--dry-run]");
                return 0;
            }
            other => {
                eprintln!("select_population3: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    match run(&root, &out, dry_run) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn run(root: &Path, out: &Path, dry_run: bool) -> Result<i32, String> {
    let plan_path = root.join("research/sealed/population3-plan.json");
    let plan = read_json_pv(&plan_path)?;
    let exclusions = plan
        .get("exclusions")
        .ok_or_else(|| "population3 plan has no exclusions".to_string())?;
    let mut excluded: BTreeSet<String> = BTreeSet::new();
    for key in ["population1_pilot", "population2"] {
        if let Some(items) = exclusions.get(key).and_then(PValue::as_arr) {
            for item in items {
                if let Some(text) = item.as_str() {
                    excluded.insert(text.to_string());
                }
            }
        }
    }
    let excluded_ops: BTreeSet<String> = exclusions
        .get("excluded_ops")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let rows_path = root.join("research/sealed/coverage-at-freeze.csv");
    let rows = if rows_path.is_file() {
        load_rows_from(&rows_path)?
    } else {
        load_rows_from(&root.join("research/axis-a/coverage.csv"))?
    };
    let evidence_path = root.join("research/sealed/freeze-epoch-evidence.json");
    let evidence = read_json_pv(&evidence_path)?;
    let mut mentions: BTreeMap<String, i64> = BTreeMap::new();
    if let Some(obj) = evidence.get("op_mentions").and_then(PValue::as_obj) {
        for (k, v) in obj {
            mentions.insert(k.clone(), v.as_i64().unwrap_or(0));
        }
    }
    let touched: BTreeSet<String> = evidence
        .get("touched_ops")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let receipts_root = root.join("research/receipts");
    let receipts = load_receipts(root, &receipts_root, true);
    let mut receipt_chunks: Vec<String> = Vec::new();
    let mut receipt_files = walk_files_sorted(&receipts_root);
    receipt_files.sort_by(|a, b| {
        a.to_string_lossy()
            .replace('\\', "/")
            .cmp(&b.to_string_lossy().replace('\\', "/"))
    });
    for path in receipt_files {
        if let Ok(bytes) = fs::read(&path) {
            receipt_chunks.push(String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    let receipt_text = receipt_chunks.join("\n");
    let problems_raw = read_bytes(&root.join(".bench/problems.json"))?;
    let problems_text = std::str::from_utf8(&problems_raw)
        .map_err(|_| "problems.json is not valid UTF-8".to_string())?;
    let problems: BTreeSet<String> = top_level_keys(problems_text)?.into_iter().collect();
    let pool = build_pool(root, &rows, &excluded, &receipt_text, &problems);
    let (selected, groups) = select_pool(&pool, &mentions)?;
    let mut ops: Vec<String> = selected.iter().map(|c| c.op.clone()).collect();
    ops.sort();
    ops.dedup();
    let families: BTreeSet<(String, String)> = selected
        .iter()
        .map(|c| (c.op.clone(), c.family.clone()))
        .collect();
    let arm = selected.iter().filter(|c| c.arch == "arm").count();
    let x86 = selected.len() - arm;
    if ops.len() < MIN_DISTINCT_OPS {
        return Err(format!(
            "select_population3: only {} distinct ops",
            ops.len()
        ));
    }
    if families.len() != selected.len() {
        return Err("select_population3: duplicate (op, family) pair".to_string());
    }
    println!(
        "pool={} groups={} selected={} (arm={}, x86={}, ops={}: {})",
        pool.len(),
        groups.len(),
        selected.len(),
        arm,
        x86,
        ops.len(),
        ops.join(", ")
    );
    for candidate in &selected {
        println!(
            "  {:<52} op={:<8} family={}",
            candidate.task, candidate.op, candidate.family
        );
    }
    if dry_run {
        return Ok(0);
    }
    let mut effective_touched = touched.clone();
    effective_touched.extend(excluded_ops.iter().cloned());
    let candidate_count = pool.len();
    let candidate_arm = pool.iter().filter(|c| c.arch == "arm").count();
    let candidate_x86 = candidate_count - candidate_arm;
    let selection = Selection {
        selected,
        candidates: pool.clone(),
        candidate_count,
        candidate_arm,
        candidate_x86,
    };
    let mut manifest = build_manifest(
        root,
        &selection,
        &effective_touched,
        &receipts,
        Some(&mentions),
        PER_ARCH,
        MIN_DISTINCT_OPS,
        &excluded,
        &excluded_ops,
        Some("freeze-epoch"),
        false,
    );
    manifest.set("population", PValue::str("population3"));
    manifest.set("relaxation", relaxation_document());
    manifest.set(
        "relaxed_ops",
        PValue::Arr(RELAXED_OPS.iter().map(|s| PValue::str(*s)).collect()),
    );
    manifest.set(
        "candidate_ops",
        PValue::Arr(TARGET_OPS.iter().map(|s| PValue::str(*s)).collect()),
    );
    manifest.set(
        "generated_by",
        PValue::str("research/sealed/population3/select_population3.py"),
    );
    let text = json_indent2_sorted(&manifest);
    write_text(out, &text)?;
    println!("wrote {}", out.display());
    Ok(0)
}
