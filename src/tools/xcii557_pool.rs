//! Native Rust port of `research/experiments/xcii557/pool.py` (T11.131.7f).
//!
//! Pools the reordering seeds, deduplicates by object digest and stratifies
//! failures by exit-region tag. Offline and read-only against the repository
//! except for `--write` of the deterministic JSON/Markdown pair.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::tools::measurement_util::{fmt_fixed, py_round};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const BASELINE_REL: &str = ".bench/s2n-bignum/x86/generic/bignum_madd.o";
pub const OUT_JSON_REL: &str = "research/experiments/xcii557/pooled-analysis.json";
pub const OUT_MD_REL: &str = "research/experiments/xcii557/pooled-analysis.md";
pub const STATUS_PASS: &str = "checked";
pub const STATUS_FAIL: &str = "tactic-failed";
pub const Z95: f64 = 1.959963984540054;
pub const TAGS: &[&str] = &[
    "exit-unchanged",
    "moved-into-exit",
    "moved-out-of-exit",
    "within-exit",
    "mixed",
    "undecodable",
];

pub const SEED_SPECS: &[(i64, &str, &str, bool)] = &[
    (
        5332,
        "xcii533",
        "research/experiments/xcii533/variant-manifest.json",
        false,
    ),
    (
        5334,
        "xcii534",
        "research/experiments/xcii534/variant-manifest.json",
        false,
    ),
    (
        5335,
        "xcii548",
        "research/experiments/xcii548/variant-manifest.json",
        true,
    ),
];

pub const ENGINE_META: &[(&str, &str, &str)] = &[
    (
        "554fd911a12cadcb2e4e9aa5ae26d2e6ed0cdec9377d885d0572fe6706841c62",
        "5332-phase1",
        "seed 5332 phase 1 (pre-freeze, old emitter, reconstructed identity)",
    ),
    (
        "b9b4fb15f7e375bcd13882e7cdb76679bbafdb1d474c7d2153291dadcc3fc20f",
        "5332-phase2",
        "seed 5332 phase 2 (frozen)",
    ),
    (
        "dfd81ec94d643143af40a91991ac3684413c1cccb9005137a0f124176daf5ee6",
        "5334",
        "seed 5334 (deduplicated, frozen)",
    ),
    (
        "03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1",
        "5335",
        "seed 5335 (single engine, frozen pre-drift rows)",
    ),
];
pub const ENGINE_ORDER: &[&str] = &["5332-phase1", "5332-phase2", "5334", "5335"];

#[derive(Debug, Clone)]
pub struct Instr {
    pub addr: u64,
    pub raw: String,
    pub text: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct Baseline {
    pub exit_start: u64,
    pub exit_start_index: usize,
    pub instruction_count: usize,
    pub function_end: u64,
    pub back_edge: String,
    pub exit_window: Vec<(u64, String)>,
    pub instrs: Vec<Instr>,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub seed: i64,
    pub seed_label: String,
    pub row_index: i64,
    pub operator: String,
    pub object_path: String,
    pub object_sha256: String,
    pub kernel_status: String,
    pub status: String,
    pub engine_id: String,
    pub engine_label: String,
    pub classification: Option<J>,
    pub engines: Vec<String>,
    pub occurrence_count: usize,
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn strip_jump_target(raw: &str) -> String {
    // re.sub(r"\b[0-9a-f]+ <", "<", raw)
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == ' ' && i + 1 < chars.len() && chars[i + 1] == '<' {
            // Look back over hex digits in the current output.
            let out_chars: Vec<char> = out.chars().collect();
            let mut start = out_chars.len();
            while start > 0 && matches!(out_chars[start - 1], '0'..='9' | 'a'..='f') {
                start -= 1;
            }
            let has_hex = start < out_chars.len();
            let boundary = start == 0 || {
                let prev = out_chars[start - 1];
                !(prev.is_alphanumeric() || prev == '_')
            };
            if has_hex && boundary {
                let prefix: String = out_chars[..start].iter().collect();
                out = prefix;
                out.push('<');
                i += 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Disassemble an object with `objdump -d --no-show-raw-insn`.
pub fn disassemble(path: &Path) -> Result<Vec<Instr>, String> {
    let output = Command::new("objdump")
        .arg("-d")
        .arg("--no-show-raw-insn")
        .arg(path)
        .output()
        .map_err(|error| format!("objdump rc=-1 on {}: {error}", path.display()))?;
    if !output.status.success() {
        return Err(format!(
            "objdump rc={} on {}: {}",
            output.status.code().unwrap_or(-1),
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut instrs: Vec<Instr> = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim_start();
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let addr_text = &trimmed[..colon];
        if addr_text.is_empty() || !addr_text.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let after = &trimmed[colon + 1..];
        if after.is_empty() || !after.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        let addr = match u64::from_str_radix(addr_text, 16) {
            Ok(addr) => addr,
            Err(_) => continue,
        };
        let raw = after.trim().to_string();
        let text = strip_jump_target(&raw);
        instrs.push(Instr {
            addr,
            raw,
            text,
            size: 0,
        });
    }
    if instrs.is_empty() {
        return Err(format!("no instructions decoded from {}", path.display()));
    }
    for i in 0..instrs.len() {
        let next = if i + 1 < instrs.len() {
            instrs[i + 1].addr
        } else {
            instrs[i].addr + 1
        };
        instrs[i].size = next.saturating_sub(instrs[i].addr);
    }
    Ok(instrs)
}

fn jump_target(raw: &str) -> Option<u64> {
    let chars: Vec<char> = raw.chars().collect();
    if chars.is_empty() || chars[0] != 'j' {
        return None;
    }
    let mut i = 1usize;
    while i < chars.len() && is_word_char(chars[i]) {
        i += 1;
    }
    if i == 1 || i >= chars.len() || !chars[i].is_whitespace() {
        return None;
    }
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    let start = i;
    while i < chars.len() && chars[i].is_ascii_hexdigit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    let target: String = chars[start..i].iter().collect();
    if i >= chars.len() || !chars[i].is_whitespace() {
        return None;
    }
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    if i >= chars.len() || chars[i] != '<' {
        return None;
    }
    u64::from_str_radix(&target, 16).ok()
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

pub fn decode_baseline(root: &Path) -> Result<Baseline, String> {
    let instrs = disassemble(&root.join(BASELINE_REL))?;
    let last_text = instrs.last().map(|i| i.text.as_str()).unwrap_or("");
    if last_text != "ret" {
        return Err(format!(
            "baseline does not end in ret: {}",
            crate::tools::gov_util::py_repr(last_text)
        ));
    }
    let mut backward: Vec<(u64, usize)> = Vec::new();
    for (pos, ins) in instrs.iter().enumerate() {
        if let Some(target) = jump_target(&ins.raw) {
            if target < ins.addr {
                backward.push((ins.addr, pos));
            }
        }
    }
    if backward.is_empty() {
        return Err("baseline has no backward conditional branch".to_string());
    }
    let (_addr, branch_pos) = *backward
        .iter()
        .max_by_key(|(addr, pos)| (*addr, *pos))
        .unwrap();
    if branch_pos == 0 {
        return Err("back-edge has no preceding test instruction".to_string());
    }
    let test_pos = branch_pos - 1;
    let exit_start = instrs[test_pos].addr;
    let test_text = instrs[test_pos].text.clone();
    let first_word = test_text.split_whitespace().next().unwrap_or("");
    if !first_word.starts_with("cmp") && !first_word.starts_with("test") {
        return Err(format!(
            "instruction before back-edge is not a test: {}",
            crate::tools::gov_util::py_repr(&test_text)
        ));
    }
    let exit_window: Vec<(u64, String)> = instrs[test_pos..]
        .iter()
        .map(|ins| (ins.addr, ins.text.clone()))
        .collect();
    let function_end = instrs.last().unwrap().addr;
    Ok(Baseline {
        exit_start,
        exit_start_index: test_pos,
        instruction_count: instrs.len(),
        function_end,
        back_edge: instrs[branch_pos].text.clone(),
        exit_window,
        instrs,
    })
}

fn text_counts(items: &[String]) -> BTreeMap<String, i64> {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for item in items {
        *counts.entry(item.clone()).or_insert(0) += 1;
    }
    counts
}

fn counter_difference(
    a: &BTreeMap<String, i64>,
    b: &BTreeMap<String, i64>,
) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for (key, value) in a {
        let delta = *value - b.get(key).copied().unwrap_or(0);
        if delta > 0 {
            out.insert(key.clone(), delta);
        }
    }
    out
}

fn counter_strings(diff: &BTreeMap<String, i64>) -> Vec<J> {
    diff.iter()
        .map(|(text, count)| J::str(format!("{text} x{count}")))
        .collect()
}

pub fn classify_variant(path: &Path, baseline: &Baseline) -> J {
    let mut record_members: Vec<(String, J)> = vec![
        ("tag".to_string(), J::str("undecodable")),
        ("moved_into".to_string(), J::arr(Vec::new())),
        ("moved_out".to_string(), J::arr(Vec::new())),
        ("within_exit".to_string(), J::bool(false)),
        ("exit_sequence_equals_baseline".to_string(), J::Null),
        ("straddling_instructions".to_string(), J::arr(Vec::new())),
        ("decode_error".to_string(), J::Null),
    ];
    let finish = |members: Vec<(String, J)>| J::obj(members);
    let v_instrs = match disassemble(path) {
        Ok(instrs) => instrs,
        Err(error) => {
            record_members[6].1 = J::str(error);
            return finish(record_members);
        }
    };
    let last = v_instrs.last().unwrap();
    if last.text != "ret" {
        record_members[6].1 = J::str(format!(
            "variant does not end in ret: {}",
            crate::tools::gov_util::py_repr(&last.text)
        ));
        return finish(record_members);
    }
    if last.addr != baseline.function_end {
        record_members[6].1 = J::str(format!(
            "function extent differs: {:#x} vs {:#x}",
            last.addr, baseline.function_end
        ));
        return finish(record_members);
    }
    let v_texts: Vec<String> = v_instrs.iter().map(|i| i.text.clone()).collect();
    let b_texts: Vec<String> = baseline.instrs.iter().map(|i| i.text.clone()).collect();
    if text_counts(&v_texts) != text_counts(&b_texts) {
        record_members[6].1 = J::str("instruction multiset is not a permutation of baseline");
        return finish(record_members);
    }
    let v_exit: Vec<String> = v_instrs
        .iter()
        .filter(|i| i.addr >= baseline.exit_start)
        .map(|i| i.text.clone())
        .collect();
    let v_body: Vec<String> = v_instrs
        .iter()
        .filter(|i| i.addr < baseline.exit_start)
        .map(|i| i.text.clone())
        .collect();
    let b_exit: Vec<String> = baseline
        .instrs
        .iter()
        .filter(|i| i.addr >= baseline.exit_start)
        .map(|i| i.text.clone())
        .collect();
    let b_body: Vec<String> = baseline
        .instrs
        .iter()
        .filter(|i| i.addr < baseline.exit_start)
        .map(|i| i.text.clone())
        .collect();
    let moved_into = counter_difference(&text_counts(&v_exit), &text_counts(&b_exit));
    let moved_out = counter_difference(&text_counts(&v_body), &text_counts(&b_body));
    let straddle: Vec<J> = v_instrs
        .iter()
        .filter(|i| i.addr < baseline.exit_start && baseline.exit_start < i.addr + i.size)
        .map(|i| J::obj(vec![("addr", J::uint(i.addr)), ("text", J::str(&i.text))]))
        .collect();
    let has_in = moved_into.values().sum::<i64>() > 0;
    let has_out = moved_out.values().sum::<i64>() > 0;
    let seq_equal = v_exit == b_exit;
    let within_exit = !has_in && !has_out && !seq_equal;
    let flags = usize::from(has_in) + usize::from(has_out) + usize::from(within_exit);
    let tag = if flags == 0 {
        "exit-unchanged"
    } else if flags >= 2 {
        "mixed"
    } else if has_in {
        "moved-into-exit"
    } else if has_out {
        "moved-out-of-exit"
    } else {
        "within-exit"
    };
    record_members[0].1 = J::str(tag);
    record_members[1].1 = J::arr(counter_strings(&moved_into));
    record_members[2].1 = J::arr(counter_strings(&moved_out));
    record_members[3].1 = J::bool(within_exit);
    record_members[4].1 = J::bool(seq_equal);
    record_members[5].1 = J::arr(straddle);
    finish(record_members)
}

pub fn normalise_status(kernel_status: &str) -> String {
    if kernel_status == STATUS_PASS {
        "pass".to_string()
    } else if kernel_status == STATUS_FAIL {
        "fail".to_string()
    } else {
        "other".to_string()
    }
}

fn expected_counts(manifest: &J) -> (i64, i64, i64) {
    let block = if manifest.get("pre_drift_counts").is_some() {
        manifest
            .get("pre_drift_counts")
            .and_then(|v| v.get("schedule_reordering"))
    } else {
        manifest
            .get("counts")
            .and_then(|v| v.get("schedule_reordering"))
    }
    .cloned()
    .unwrap_or(J::Null);
    let total = block.get("total").and_then(J::as_i64).unwrap_or(0);
    let checked = block.get("checked").and_then(J::as_i64).unwrap_or(0);
    let failed = block
        .get("failed")
        .filter(|v| !matches!(v, J::Null))
        .or_else(|| block.get("refused"))
        .and_then(J::as_i64)
        .unwrap_or(0);
    (total, checked, failed)
}

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

#[allow(dead_code)]
fn engine_label(index: usize) -> &'static str {
    ENGINE_META[index].1
}

#[derive(Debug, Clone)]
struct Expectation {
    seed: i64,
    raw_schedule_rows: i64,
    frozen_rows: i64,
    total: i64,
    checked: i64,
    failed: i64,
}

fn load_population(root: &Path) -> Result<(Vec<Record>, Vec<Expectation>), String> {
    let mut records = Vec::new();
    let mut expectations = Vec::new();
    for (seed, label, manifest_rel, pre_drift_only) in SEED_SPECS {
        let manifest = read_json(&root.join(manifest_rel))?;
        let all_rows: Vec<&J> = manifest
            .get("variants")
            .and_then(J::as_arr)
            .unwrap_or(&[])
            .iter()
            .filter(|r| r.get("operator").and_then(J::as_str) == Some("schedule_reordering"))
            .collect();
        let raw_count = all_rows.len() as i64;
        let rows: Vec<&J> = if *pre_drift_only {
            all_rows
                .into_iter()
                .filter(|r| r.get("phase").and_then(J::as_str) == Some("pre-drift"))
                .collect()
        } else {
            all_rows
        };
        let (total, checked, failed) = expected_counts(&manifest);
        expectations.push(Expectation {
            seed: *seed,
            raw_schedule_rows: raw_count,
            frozen_rows: rows.len() as i64,
            total,
            checked,
            failed,
        });
        for row in rows {
            let engine_id = row
                .get("experiment_id")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            let meta = ENGINE_META
                .iter()
                .find(|(id, ..)| *id == engine_id)
                .ok_or_else(|| format!("unknown engine experiment_id {engine_id} in {label}"))?;
            let kernel_status = row
                .get("kernel_status")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            records.push(Record {
                seed: *seed,
                seed_label: (*label).to_string(),
                row_index: row.get("index").and_then(J::as_i64).unwrap_or(0),
                operator: row
                    .get("operator")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
                object_path: row
                    .get("object_path")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
                object_sha256: row
                    .get("object_sha256")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
                kernel_status: kernel_status.clone(),
                status: normalise_status(&kernel_status),
                engine_id,
                engine_label: meta.1.to_string(),
                classification: None,
                engines: vec![meta.1.to_string()],
                occurrence_count: 1,
            });
        }
    }
    Ok((records, expectations))
}

fn reconcile(
    records: &[Record],
    expectations: &[Expectation],
) -> Result<BTreeMap<i64, (i64, i64, i64)>, String> {
    let mut per_seed = BTreeMap::new();
    for exp in expectations {
        let rows: Vec<&Record> = records.iter().filter(|r| r.seed == exp.seed).collect();
        let mut seen: Vec<i64> = Vec::new();
        for row in &rows {
            if seen.contains(&row.row_index) {
                return Err(format!("duplicate row index for seed {}", exp.seed));
            }
            seen.push(row.row_index);
        }
        if rows.len() as i64 != exp.frozen_rows {
            return Err(format!(
                "seed {}: selected {} rows, manifest expects {}",
                exp.seed,
                rows.len(),
                exp.frozen_rows
            ));
        }
        let passed = rows.iter().filter(|r| r.status == "pass").count() as i64;
        let failed = rows.iter().filter(|r| r.status == "fail").count() as i64;
        let other = rows.iter().filter(|r| r.status == "other").count() as i64;
        if other != 0 {
            return Err(format!(
                "seed {}: {other} rows have a non pass/fail status",
                exp.seed
            ));
        }
        if passed != exp.checked {
            return Err(format!(
                "seed {}: checked {passed}, manifest says {}",
                exp.seed, exp.checked
            ));
        }
        if failed != exp.failed {
            return Err(format!(
                "seed {}: failed {failed}, manifest says {}",
                exp.seed, exp.failed
            ));
        }
        if passed + failed != exp.total {
            return Err(format!(
                "seed {}: {passed}+{failed} != total {}",
                exp.seed, exp.total
            ));
        }
        per_seed.insert(exp.seed, (rows.len() as i64, passed, failed));
    }
    Ok(per_seed)
}

fn deduplicate(records: &[Record]) -> (Vec<Record>, J) {
    let mut by_digest: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, record) in records.iter().enumerate() {
        by_digest
            .entry(record.object_sha256.clone())
            .or_default()
            .push(index);
    }
    let mut unique: Vec<Record> = Vec::new();
    let mut duplicate_objects: Vec<J> = Vec::new();
    let mut conflicts: Vec<J> = Vec::new();
    for (digest, occurrences) in &by_digest {
        if occurrences.len() > 1 {
            let occ_json: Vec<J> = occurrences
                .iter()
                .map(|&i| {
                    let o = &records[i];
                    J::obj(vec![
                        ("seed", J::int(o.seed)),
                        ("row_index", J::int(o.row_index)),
                        ("engine", J::str(&o.engine_label)),
                        ("status", J::str(&o.status)),
                    ])
                })
                .collect();
            duplicate_objects.push(J::obj(vec![
                ("object_sha256", J::str(digest)),
                ("occurrences", J::arr(occ_json)),
            ]));
            let statuses: BTreeSet<String> = occurrences
                .iter()
                .map(|&i| records[i].status.clone())
                .collect();
            if statuses.len() > 1 {
                conflicts.push(J::obj(vec![
                    ("object_sha256", J::str(digest)),
                    (
                        "statuses",
                        J::arr(statuses.iter().map(|s| J::str(s)).collect()),
                    ),
                ]));
            }
        }
        let primary = records[occurrences[0]].clone();
        let engines_set: BTreeSet<String> = occurrences
            .iter()
            .map(|&i| records[i].engine_label.clone())
            .collect();
        let mut engines: Vec<String> = engines_set.into_iter().collect();
        engines.sort();
        let mut merged = primary;
        merged.engines = engines;
        merged.occurrence_count = occurrences.len();
        unique.push(merged);
    }
    let mut per_seed_members: Vec<(String, J)> = Vec::new();
    for (seed, _, _, _) in SEED_SPECS {
        let rows = records.iter().filter(|r| r.seed == *seed).count();
        let uniq = unique.iter().filter(|r| r.seed == *seed).count();
        per_seed_members.push((
            seed.to_string(),
            J::obj(vec![
                ("rows", J::uint(rows as u64)),
                ("unique_objects", J::uint(uniq as u64)),
                ("duplicates_removed", J::uint((rows - uniq) as u64)),
            ]),
        ));
    }
    let info = J::obj(vec![
        ("key", J::str("object_sha256")),
        ("rows", J::uint(records.len() as u64)),
        ("unique_objects", J::uint(unique.len() as u64)),
        (
            "duplicates_removed",
            J::uint((records.len() - unique.len()) as u64),
        ),
        ("duplicate_objects", J::arr(duplicate_objects)),
        ("status_conflicts", J::arr(conflicts)),
        ("per_seed", J::obj(per_seed_members)),
    ]);
    (unique, info)
}

pub fn wilson(k: i64, n: i64, z: f64) -> Vec<f64> {
    if n == 0 {
        return vec![0.0, 0.0];
    }
    let nf = n as f64;
    let p = k as f64 / nf;
    let denom = 1.0 + z * z / nf;
    let centre = (p + z * z / (2.0 * nf)) / denom;
    let half = (z * (p * (1.0 - p) / nf + z * z / (4.0 * nf * nf)).sqrt()) / denom;
    vec![
        py_round((centre - half).max(0.0), 12),
        py_round((centre + half).min(1.0), 12),
    ]
}

fn round12(value: f64) -> f64 {
    py_round(value, 12)
}

fn status_sum(records: &[&Record], status: &str) -> i64 {
    records.iter().filter(|r| r.status == status).count() as i64
}

fn rate_block(records: &[&Record]) -> J {
    let passed = status_sum(records, "pass");
    let failed = status_sum(records, "fail");
    let other = status_sum(records, "other");
    let n = passed + failed;
    let rate = if n != 0 {
        round12(passed as f64 / n as f64)
    } else {
        0.0
    };
    J::obj(vec![
        ("checked", J::int(passed)),
        ("failed", J::int(failed)),
        ("other", J::int(other)),
        ("total", J::int(n)),
        ("rate", J::Float(rate)),
        (
            "wilson95",
            J::arr(wilson(passed, n, Z95).into_iter().map(J::Float).collect()),
        ),
    ])
}

#[derive(Default, Clone, Copy)]
struct TagCounts {
    checked: i64,
    failed: i64,
    other: i64,
    total: i64,
    pass_rate: f64,
}

fn tag_table(records: &[Record]) -> J {
    let mut table: BTreeMap<String, TagCounts> = BTreeMap::new();
    for tag in TAGS {
        table.insert((*tag).to_string(), TagCounts::default());
    }
    for record in records {
        let tag = record
            .classification
            .as_ref()
            .and_then(|c| c.get("tag"))
            .and_then(J::as_str)
            .unwrap_or("undecodable");
        if let Some(row) = table.get_mut(tag) {
            if record.status == "pass" {
                row.checked += 1;
            } else if record.status == "fail" {
                row.failed += 1;
            } else {
                row.other += 1;
            }
            row.total += 1;
        }
    }
    for row in table.values_mut() {
        row.pass_rate = if row.total != 0 {
            round12(row.checked as f64 / row.total as f64)
        } else {
            0.0
        };
    }
    J::obj(
        TAGS.iter()
            .map(|tag| {
                let row = table.get(*tag).copied().unwrap_or_default();
                (
                    (*tag).to_string(),
                    J::obj(vec![
                        ("checked", J::int(row.checked)),
                        ("failed", J::int(row.failed)),
                        ("other", J::int(row.other)),
                        ("total", J::int(row.total)),
                        ("pass_rate", J::Float(row.pass_rate)),
                    ]),
                )
            })
            .collect::<Vec<_>>(),
    )
}

fn pct1(value: f64) -> String {
    format!("{:.1}%", value * 100.0)
}

fn tag_count<'a>(tags_pooled: &'a J, tag: &str, field: &str) -> i64 {
    tags_pooled
        .get(tag)
        .and_then(|row| row.get(field))
        .and_then(J::as_i64)
        .unwrap_or(0)
}

fn tag_rate(tags_pooled: &J, tag: &str) -> f64 {
    tags_pooled
        .get(tag)
        .and_then(|row| row.get("pass_rate"))
        .and_then(J::as_f64)
        .unwrap_or(0.0)
}

fn record_to_json(record: &Record) -> J {
    J::obj(vec![
        ("seed", J::int(record.seed)),
        ("row_index", J::int(record.row_index)),
        ("object_sha256", J::str(&record.object_sha256)),
        ("engine", J::str(&record.engine_label)),
        ("engine_id", J::str(&record.engine_id)),
        ("kernel_status", J::str(&record.kernel_status)),
    ])
}

pub fn build_document(root: &Path) -> Result<J, String> {
    let baseline = decode_baseline(root)?;
    let (records, expectations) = load_population(root)?;
    let reconciled = reconcile(&records, &expectations)?;
    let (mut unique, dedup) = deduplicate(&records);

    for obj in unique.iter_mut() {
        let path = root.join(&obj.object_path);
        obj.classification = Some(classify_variant(&path, &baseline));
    }

    let pooled_refs: Vec<&Record> = unique.iter().collect();
    let mut by_engine: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    let mut by_seed: BTreeMap<i64, Vec<&Record>> = BTreeMap::new();
    for obj in &unique {
        by_engine
            .entry(obj.engine_label.clone())
            .or_default()
            .push(obj);
        by_seed.entry(obj.seed).or_default().push(obj);
    }
    let mut engine_members: Vec<(String, J)> = Vec::new();
    for label in ENGINE_ORDER {
        if let Some(objs) = by_engine.get(*label) {
            let description = ENGINE_META
                .iter()
                .find(|(_, l, _)| l == label)
                .map(|(_, _, d)| *d)
                .unwrap_or("");
            let seeds: BTreeSet<i64> = objs.iter().map(|o| o.seed).collect();
            let rate = rate_block(objs);
            let mut members: Vec<(String, J)> = vec![
                ("description".to_string(), J::str(description)),
                (
                    "seeds".to_string(),
                    J::arr(seeds.into_iter().map(J::int).collect()),
                ),
            ];
            if let Some(obj) = rate.as_obj() {
                members.extend(obj.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
            engine_members.push(((**label).to_string(), J::obj(members)));
        }
    }
    let mut seed_rate_members: Vec<(String, J)> = Vec::new();
    for (seed, objs) in &by_seed {
        seed_rate_members.push((seed.to_string(), rate_block(objs)));
    }
    let rates = J::obj(vec![
        ("all_seeds_pooled", rate_block(&pooled_refs)),
        ("by_engine", J::obj(engine_members)),
        ("by_seed", J::obj(seed_rate_members)),
    ]);

    let pooled_tags = tag_table(&unique);
    let mut seed_tag_members: Vec<(String, J)> = Vec::new();
    for (seed, objs) in &by_seed {
        let owned: Vec<Record> = objs.iter().map(|r| (*r).clone()).collect();
        seed_tag_members.push((seed.to_string(), tag_table(&owned)));
    }
    let tags = J::obj(vec![
        (
            "definitions",
            J::obj(vec![
                (
                    "exit-unchanged",
                    J::str("exit-region instruction sequence identical to baseline"),
                ),
                (
                    "moved-into-exit",
                    J::str("a baseline body instruction now occupies the exit region"),
                ),
                (
                    "moved-out-of-exit",
                    J::str("a baseline exit-region instruction now occupies the body"),
                ),
                (
                    "within-exit",
                    J::str("exit-region instructions reordered, none crossing the boundary"),
                ),
                (
                    "mixed",
                    J::str("more than one of the above crossing/within conditions"),
                ),
                (
                    "undecodable",
                    J::str("object could not be decoded; retained in all denominators"),
                ),
            ]),
        ),
        ("pooled", pooled_tags.clone()),
        ("by_seed", J::obj(seed_tag_members)),
    ]);

    let failures_by_tag: Vec<(String, J)> = TAGS
        .iter()
        .map(|tag| {
            (
                (*tag).to_string(),
                J::int(tag_count(&pooled_tags, tag, "failed")),
            )
        })
        .collect();
    let total_failures: i64 = TAGS
        .iter()
        .map(|tag| tag_count(&pooled_tags, tag, "failed"))
        .sum();
    let mut dominant = TAGS[0].to_string();
    let mut best_key: (i64, String) = (
        tag_count(&pooled_tags, TAGS[0], "failed"),
        TAGS[0].to_string(),
    );
    for tag in TAGS.iter().skip(1) {
        let key = (tag_count(&pooled_tags, tag, "failed"), (*tag).to_string());
        if key > best_key {
            best_key = key;
            dominant = (*tag).to_string();
        } else if key == best_key && key.1 > dominant {
            dominant = key.1;
        }
    }
    // Python max(TAGS, key=lambda t: (failures[t], t)) picks the greatest tuple.
    let mut dominant_key = (
        tag_count(&pooled_tags, &dominant, "failed"),
        dominant.clone(),
    );
    for tag in TAGS {
        let key = (tag_count(&pooled_tags, tag, "failed"), (*tag).to_string());
        if key > dominant_key {
            dominant_key = key;
            dominant = (*tag).to_string();
        }
    }
    let dominant_frac = if total_failures != 0 {
        round12(tag_count(&pooled_tags, &dominant, "failed") as f64 / total_failures as f64)
    } else {
        0.0
    };
    let crossing_tags = ["moved-into-exit", "moved-out-of-exit", "within-exit"];
    let crossing_failures: i64 = crossing_tags
        .iter()
        .map(|tag| tag_count(&pooled_tags, tag, "failed"))
        .sum();
    let total_objects = unique.len();
    let non_empty_other: Vec<&str> = TAGS
        .iter()
        .filter(|tag| **tag != dominant && tag_count(&pooled_tags, tag, "total") > 0)
        .copied()
        .collect();
    let dominant_share = if total_objects != 0 {
        round12(tag_count(&pooled_tags, &dominant, "total") as f64 / total_objects as f64)
    } else {
        0.0
    };
    let concentration = if dominant_frac >= 0.8 {
        format!(
            "Nearly all failures ({}) are in the `{dominant}` tag.",
            pct1(dominant_frac)
        )
    } else {
        format!(
            "Failures are not concentrated in one tag (largest share {} in `{dominant}`).",
            pct1(dominant_frac)
        )
    };
    let explanation = if !non_empty_other.is_empty() {
        let others = non_empty_other
            .iter()
            .map(|tag| {
                format!(
                    "`{tag}` {} objects, {} pass",
                    tag_count(&pooled_tags, tag, "total"),
                    pct1(tag_rate(&pooled_tags, tag))
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        format!(
            "But `{dominant}` is also {} of the population and has the lower pass rate ({}); {others}. The failures are therefore not produced by a reordering that crosses the decoded exit boundary: they occur predominantly where the exit instructions are byte-identical to the baseline. The tag does not explain the failures as an exit-crossing event.",
            pct1(dominant_share),
            pct1(tag_rate(&pooled_tags, &dominant))
        )
    } else {
        "No other tag contains a variant, so the tag does not explain the failures.".to_string()
    };
    let tags_with_zero: Vec<J> = TAGS
        .iter()
        .filter(|tag| tag_count(&pooled_tags, tag, "total") == 0)
        .map(|tag| J::str(*tag))
        .collect();
    let pass_rate_by_tag = J::obj(
        TAGS.iter()
            .map(|tag| ((*tag).to_string(), J::Float(tag_rate(&pooled_tags, tag))))
            .collect::<Vec<_>>(),
    );
    let prediction = J::obj(vec![
        ("total_failures", J::int(total_failures)),
        ("failures_by_tag", J::obj(failures_by_tag)),
        ("dominant_failure_tag", J::str(&dominant)),
        (
            "fraction_of_failures_in_dominant_tag",
            J::Float(dominant_frac),
        ),
        ("failures_in_crossing_only_tags", J::int(crossing_failures)),
        ("tags_with_zero_variants", J::arr(tags_with_zero)),
        ("pass_rate_by_tag", pass_rate_by_tag),
        ("dominant_tag_share_of_population", J::Float(dominant_share)),
        ("concentration_statement", J::str(concentration)),
        ("explanation_statement", J::str(explanation)),
        (
            "crossing_tag_statement",
            J::str(if crossing_failures == 0 {
                "No variant is tagged moved-into-exit, moved-out-of-exit or within-exit alone: every reordering that crosses the boundary moves an instruction in both directions and is tagged mixed."
            } else {
                "Some variants fall in a crossing-only tag."
            }),
        ),
    ]);

    let mut manifest_inputs: Vec<(String, J)> = Vec::new();
    for (_, _, manifest_rel, _) in SEED_SPECS {
        manifest_inputs.push((
            (*manifest_rel).to_string(),
            J::str(sha256_file(&root.join(manifest_rel))?),
        ));
    }
    let mut expectations_members: Vec<(String, J)> = Vec::new();
    let mut sorted_expectations = expectations.clone();
    sorted_expectations.sort_by_key(|e| e.seed);
    for exp in &sorted_expectations {
        expectations_members.push((
            exp.seed.to_string(),
            J::obj(vec![
                ("raw_schedule_rows", J::int(exp.raw_schedule_rows)),
                ("frozen_rows", J::int(exp.frozen_rows)),
                ("total", J::int(exp.total)),
                ("checked", J::int(exp.checked)),
                ("failed", J::int(exp.failed)),
            ]),
        ));
    }
    let mut reconciled_members: Vec<(String, J)> = Vec::new();
    for (seed, (rows, checked, failed)) in &reconciled {
        reconciled_members.push((
            seed.to_string(),
            J::obj(vec![
                ("rows", J::int(*rows)),
                ("checked", J::int(*checked)),
                ("failed", J::int(*failed)),
            ]),
        ));
    }
    let mut sorted_records: Vec<&Record> = unique.iter().collect();
    sorted_records.sort_by_key(|r| (r.seed, r.row_index));
    let objects: Vec<J> = sorted_records
        .iter()
        .map(|record| {
            let class = record.classification.as_ref().cloned().unwrap_or(J::Null);
            let get = |key: &str| class.get(key).cloned().unwrap_or(J::Null);
            J::obj(vec![
                ("seed", J::int(record.seed)),
                ("row_index", J::int(record.row_index)),
                ("object_sha256", J::str(&record.object_sha256)),
                ("engine", J::str(&record.engine_label)),
                ("engine_id", J::str(&record.engine_id)),
                ("kernel_status", J::str(&record.kernel_status)),
                ("tag", get("tag")),
                ("moved_into", get("moved_into")),
                ("moved_out", get("moved_out")),
                ("within_exit", get("within_exit")),
                (
                    "exit_sequence_equals_baseline",
                    get("exit_sequence_equals_baseline"),
                ),
                ("straddling_instructions", get("straddling_instructions")),
                ("decode_error", get("decode_error")),
            ])
        })
        .collect();
    let _ = record_to_json;

    Ok(J::obj(vec![
        ("schema", J::str("tekmerion-pooled-reordering/1")),
        ("experiment", J::str("XCII.557")),
        (
            "tasks",
            J::arr(vec![J::str("T11.95.8"), J::str("T11.95.9")]),
        ),
        (
            "inputs",
            J::obj(vec![
                (
                    "baseline_object",
                    J::obj(vec![
                        ("path", J::str(BASELINE_REL)),
                        ("sha256", J::str(sha256_file(&root.join(BASELINE_REL))?)),
                    ]),
                ),
                ("manifests", J::obj(manifest_inputs)),
                ("disassembler", J::str("objdump -d --no-show-raw-insn")),
            ]),
        ),
        (
            "population",
            J::obj(vec![
                ("operator", J::str("schedule_reordering")),
                ("pre_drift_only_seeds", J::arr(vec![J::int(5335)])),
                (
                    "status_mapping",
                    J::obj(vec![
                        ("checked", J::str("pass (kernel closed the proof)")),
                        ("tactic-failed", J::str("fail")),
                    ]),
                ),
                ("per_seed_expectations", J::obj(expectations_members)),
            ]),
        ),
        (
            "exit_boundary",
            J::obj(vec![
                ("principal_loop_back_edge", J::str(&baseline.back_edge)),
                ("test_instruction_address", J::uint(baseline.exit_start)),
                (
                    "test_instruction_index",
                    J::uint(baseline.exit_start_index as u64),
                ),
                ("function_end_address", J::uint(baseline.function_end)),
                (
                    "instruction_count",
                    J::uint(baseline.instruction_count as u64),
                ),
                (
                    "decoded_window",
                    J::arr(
                        baseline
                            .exit_window
                            .iter()
                            .map(|(addr, text)| {
                                J::obj(vec![("addr", J::uint(*addr)), ("text", J::str(text))])
                            })
                            .collect(),
                    ),
                ),
            ]),
        ),
        ("dedup", dedup),
        ("reconciled", J::obj(reconciled_members)),
        ("rates", rates),
        ("tags", tags),
        ("prediction", prediction),
        ("objects", J::arr(objects)),
    ]))
}

fn fmt_rate(block: &J) -> String {
    let checked = block.get("checked").and_then(J::as_i64).unwrap_or(0);
    let total = block.get("total").and_then(J::as_i64).unwrap_or(0);
    let rate = block.get("rate").and_then(J::as_f64).unwrap_or(0.0);
    let wilson = block
        .get("wilson95")
        .and_then(J::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let lo = wilson.first().and_then(J::as_f64).unwrap_or(0.0);
    let hi = wilson.get(1).and_then(J::as_f64).unwrap_or(0.0);
    format!(
        "{checked}/{total} = {} [{}, {}]",
        fmt_fixed(rate, 4),
        fmt_fixed(lo, 4),
        fmt_fixed(hi, 4)
    )
}

pub fn render_markdown(doc: &J) -> String {
    let mut lines: Vec<String> = Vec::new();
    let boundary_doc = doc.get("exit_boundary").cloned().unwrap_or(J::Null);
    let add = |lines: &mut Vec<String>, line: &str| lines.push(line.to_string());

    let header = [
        "# XCII.557 — pooled reordering rate and exit-region tag stratification",
        "",
        "Generated deterministically by `research/experiments/xcii557/pool.py` from the",
        "recorded manifests and decoded objects. No HOL run, no emitter rebuild.",
        "",
        "## Population and deduplication",
        "",
        "Operator: `schedule_reordering`. XCII.548 contributes only its pre-drift rows.",
        "",
        "| seed | rows | unique objects | duplicates removed |",
        "| ---: | ---: | ---: | ---: |",
    ];
    for line in header {
        add(&mut lines, line);
    }
    let dedup = doc.get("dedup").cloned().unwrap_or(J::Null);
    if let Some(members) = dedup.get("per_seed").and_then(J::as_obj) {
        for (seed, row) in members {
            add(
                &mut lines,
                &format!(
                    "| {seed} | {} | {} | {} |",
                    row.get("rows").and_then(J::as_i64).unwrap_or(0),
                    row.get("unique_objects").and_then(J::as_i64).unwrap_or(0),
                    row.get("duplicates_removed")
                        .and_then(J::as_i64)
                        .unwrap_or(0)
                ),
            );
        }
    }
    add(
        &mut lines,
        &format!(
            "| **pooled** | {} | {} | {} |",
            dedup.get("rows").and_then(J::as_i64).unwrap_or(0),
            dedup.get("unique_objects").and_then(J::as_i64).unwrap_or(0),
            dedup
                .get("duplicates_removed")
                .and_then(J::as_i64)
                .unwrap_or(0)
        ),
    );
    add(&mut lines, "");
    add(
        &mut lines,
        &format!(
            "Deduplicated by `{}`. Status conflicts across duplicates: {}.",
            dedup.get("key").and_then(J::as_str).unwrap_or(""),
            dedup
                .get("status_conflicts")
                .and_then(J::as_arr)
                .map(|a| a.len())
                .unwrap_or(0)
        ),
    );
    add(&mut lines, "");
    add(&mut lines, "## Exit boundary (decoded baseline)");
    add(&mut lines, "");
    add(
        &mut lines,
        &format!(
            "Principal loop back-edge: `{}`. Test instruction at `{:#x}` (index {}); function ends at `{:#x}`.",
            boundary_doc
                .get("principal_loop_back_edge")
                .and_then(J::as_str)
                .unwrap_or(""),
            boundary_doc
                .get("test_instruction_address")
                .and_then(J::as_i64)
                .unwrap_or(0),
            boundary_doc
                .get("test_instruction_index")
                .and_then(J::as_i64)
                .unwrap_or(0),
            boundary_doc
                .get("function_end_address")
                .and_then(J::as_i64)
                .unwrap_or(0)
        ),
    );
    add(&mut lines, "");
    add(&mut lines, "Decoded exit-region window:");
    add(&mut lines, "");
    add(&mut lines, "```");
    if let Some(window) = boundary_doc.get("decoded_window").and_then(J::as_arr) {
        for ins in window {
            let addr = ins.get("addr").and_then(J::as_i64).unwrap_or(0);
            add(
                &mut lines,
                &format!(
                    "{:>4x}: {}",
                    addr,
                    ins.get("text").and_then(J::as_str).unwrap_or("")
                ),
            );
        }
    }
    add(&mut lines, "```");
    add(&mut lines, "");
    add(&mut lines, "## Pooled pass rate (Wilson 95%)");
    add(&mut lines, "");
    add(
        &mut lines,
        "The all-seed pooled rate mixes populations (three seeds, two of them blended or",
    );
    add(
        &mut lines,
        "partially frozen) and four engine identities. It is not a single-engine number.",
    );
    add(&mut lines, "");
    add(&mut lines, "| pool | checked/total | rate [95% CI] |");
    add(&mut lines, "| --- | ---: | --- |");
    let rates = doc.get("rates").cloned().unwrap_or(J::Null);
    add(
        &mut lines,
        &format!(
            "| all seeds pooled | {} |",
            fmt_rate(&rates.get("all_seeds_pooled").cloned().unwrap_or(J::Null))
        ),
    );
    if let Some(members) = rates.get("by_engine").and_then(J::as_obj) {
        for (label, block) in members {
            let seeds = block
                .get("seeds")
                .and_then(J::as_arr)
                .map(|items| items.iter().map(J::py_str).collect::<Vec<_>>().join(", "))
                .unwrap_or_default();
            add(
                &mut lines,
                &format!("| engine {label} (seed {seeds}) | {} |", fmt_rate(block)),
            );
        }
    }
    let per_seed_header = [
        "",
        "Per seed (for reconciliation; not the pooled estimate):",
        "",
        "| seed | checked/total | rate [95% CI] |",
        "| ---: | ---: | --- |",
    ];
    for line in per_seed_header {
        add(&mut lines, line);
    }
    if let Some(members) = rates.get("by_seed").and_then(J::as_obj) {
        for (seed, block) in members {
            add(&mut lines, &format!("| {seed} | {} |", fmt_rate(block)));
        }
    }
    let tag_header = [
        "",
        "## Tag stratification",
        "",
        "Tags are assigned from the decoded object against the fixed baseline exit",
        "boundary. `undecodable` is retained in every denominator.",
        "",
        "Pooled:",
        "",
        "| tag | checked | failed | total | pass rate |",
        "| --- | ---: | ---: | ---: | ---: |",
    ];
    for line in tag_header {
        add(&mut lines, line);
    }
    let tags = doc.get("tags").cloned().unwrap_or(J::Null);
    let pooled_tags = tags.get("pooled").cloned().unwrap_or(J::Null);
    let tag_row_with_name = |tag: &str, row: &J| -> String {
        format!(
            "| {tag} | {} | {} | {} | {} |",
            row.get("checked").and_then(J::as_i64).unwrap_or(0),
            row.get("failed").and_then(J::as_i64).unwrap_or(0),
            row.get("total").and_then(J::as_i64).unwrap_or(0),
            fmt_fixed(row.get("pass_rate").and_then(J::as_f64).unwrap_or(0.0), 4)
        )
    };
    for tag in TAGS {
        let row = pooled_tags.get(tag).cloned().unwrap_or(J::Null);
        add(&mut lines, &tag_row_with_name(tag, &row));
    }
    if let Some(members) = tags.get("by_seed").and_then(J::as_obj) {
        for (seed, table) in members {
            add(&mut lines, "");
            add(&mut lines, &format!("Seed {seed}:"));
            add(&mut lines, "");
            add(&mut lines, "| tag | checked | failed | total | pass rate |");
            add(&mut lines, "| --- | ---: | ---: | ---: | ---: |");
            for tag in TAGS {
                let row = table.get(tag).cloned().unwrap_or(J::Null);
                add(&mut lines, &tag_row_with_name(tag, &row));
            }
        }
    }
    let prediction = doc.get("prediction").cloned().unwrap_or(J::Null);
    add(&mut lines, "");
    add(&mut lines, "## Predictive statement");
    add(&mut lines, "");
    add(
        &mut lines,
        &format!(
            "- Total failures: {}.",
            prediction
                .get("total_failures")
                .and_then(J::as_i64)
                .unwrap_or(0)
        ),
    );
    let failures_by_tag = prediction
        .get("failures_by_tag")
        .cloned()
        .unwrap_or(J::Null);
    let failure_parts: Vec<String> = TAGS
        .iter()
        .map(|tag| {
            format!(
                "`{tag}` {}",
                failures_by_tag.get(tag).and_then(J::as_i64).unwrap_or(0)
            )
        })
        .collect();
    add(
        &mut lines,
        &format!("- Failures by tag: {}.", failure_parts.join(", ")),
    );
    add(
        &mut lines,
        &format!(
            "- Dominant failure tag: `{}` ({} of all failures).",
            prediction
                .get("dominant_failure_tag")
                .and_then(J::as_str)
                .unwrap_or(""),
            fmt_fixed(
                prediction
                    .get("fraction_of_failures_in_dominant_tag")
                    .and_then(J::as_f64)
                    .unwrap_or(0.0),
                4
            )
        ),
    );
    add(
        &mut lines,
        &format!(
            "- Failures in crossing-only tags (`moved-into-exit`, `moved-out-of-exit`, `within-exit`): {}.",
            prediction
                .get("failures_in_crossing_only_tags")
                .and_then(J::as_i64)
                .unwrap_or(0)
        ),
    );
    let zero_tags = prediction
        .get("tags_with_zero_variants")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(J::as_str)
                .map(|tag| format!("`{tag}`"))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "none".to_string());
    add(
        &mut lines,
        &format!("- Tags with zero variants: {zero_tags}."),
    );
    add(&mut lines, "");
    add(
        &mut lines,
        prediction
            .get("concentration_statement")
            .and_then(J::as_str)
            .unwrap_or(""),
    );
    add(&mut lines, "");
    add(
        &mut lines,
        prediction
            .get("crossing_tag_statement")
            .and_then(J::as_str)
            .unwrap_or(""),
    );
    add(&mut lines, "");
    add(
        &mut lines,
        prediction
            .get("explanation_statement")
            .and_then(J::as_str)
            .unwrap_or(""),
    );
    add(&mut lines, "");
    format!("{}\n", lines.join("\n"))
}

pub fn render_json(doc: &J) -> String {
    format!("{}\n", doc.dumps_pretty(2, true, true))
}

pub fn write(root: &Path) -> Result<J, String> {
    let doc = build_document(root)?;
    let json_path = root.join(OUT_JSON_REL);
    let md_path = root.join(OUT_MD_REL);
    if let Some(parent) = json_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&json_path, render_json(&doc))
        .map_err(|error| format!("cannot write {}: {error}", json_path.display()))?;
    fs::write(&md_path, render_markdown(&doc))
        .map_err(|error| format!("cannot write {}: {error}", md_path.display()))?;
    Ok(doc)
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    let mut write_flag = false;
    let mut check_flag = false;
    for arg in argv {
        match arg.as_str() {
            "--write" => write_flag = true,
            "--check" => check_flag = true,
            "-h" | "--help" => {
                println!("usage: pool.py [-h] [--write] [--check]");
                return 0;
            }
            other => {
                eprintln!("pool.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    if write_flag {
        match write(root) {
            Ok(doc) => {
                let pooled = doc
                    .get("rates")
                    .and_then(|r| r.get("all_seeds_pooled"))
                    .cloned()
                    .unwrap_or(J::Null);
                let tags_pooled = doc
                    .get("tags")
                    .and_then(|t| t.get("pooled"))
                    .cloned()
                    .unwrap_or(J::Null);
                let tags_summary = J::obj(
                    TAGS.iter()
                        .map(|tag| {
                            (
                                (*tag).to_string(),
                                J::int(tag_count(&tags_pooled, tag, "total")),
                            )
                        })
                        .collect::<Vec<_>>(),
                );
                let payload = J::obj(vec![
                    (
                        "unique_objects",
                        J::int(
                            doc.get("dedup")
                                .and_then(|d| d.get("unique_objects"))
                                .and_then(J::as_i64)
                                .unwrap_or(0),
                        ),
                    ),
                    ("pooled", pooled),
                    ("tags", tags_summary),
                    (
                        "dominant_failure_tag",
                        doc.get("prediction")
                            .and_then(|p| p.get("dominant_failure_tag"))
                            .cloned()
                            .unwrap_or(J::Null),
                    ),
                ]);
                println!("{}", payload.dumps_default(true));
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        }
    } else if check_flag {
        let fresh = match build_document(root) {
            Ok(doc) => doc,
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        };
        let mut ok = true;
        for (path, rendered) in [
            (root.join(OUT_JSON_REL), render_json(&fresh)),
            (root.join(OUT_MD_REL), render_markdown(&fresh)),
        ] {
            let matches = fs::read_to_string(&path)
                .map(|text| text == rendered)
                .unwrap_or(false);
            if !matches {
                println!("STALE: {}", path.display());
                ok = false;
            }
        }
        println!("{}", if ok { "rc=0" } else { "rc=1" });
        if ok {
            0
        } else {
            1
        }
    } else {
        match build_document(root) {
            Ok(doc) => {
                let pooled = doc
                    .get("rates")
                    .and_then(|r| r.get("all_seeds_pooled"))
                    .cloned()
                    .unwrap_or(J::Null);
                println!("{}", pooled.dumps_default(true));
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        }
    }
}
