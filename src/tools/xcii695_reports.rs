//! Native ports of the XCII.695 deterministic reports (T11.131.7h):
//! * `research/experiments/xcii695/optimisation.py`
//! * `research/experiments/xcii695/scaling.py`
//!
//! Both use the native constructor (`dev_corpus_tactics` / `dev_corpus_generators`)
//! and read only committed receipts and stored read-only run logs.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::tools::dev_corpus_generators;
use crate::tools::dev_corpus_tactics;
use crate::tools::experiment_identity::{repo_root, resolve_path};
use crate::tools::measurement_regex::{Regex, RegexOptions};
use crate::tools::measurement_util::{py_float_repr, py_round};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn rel(root: &Path, path: &Path) -> String {
    let resolved = resolve_path(path);
    let root_resolved = resolve_path(root);
    match resolved.strip_prefix(&root_resolved) {
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

fn join_root(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}

fn source_record(
    root: &Path,
    path: &Path,
    role: &str,
    include_null_absent: bool,
) -> Result<J, String> {
    if !path.is_file() {
        let mut members = vec![
            ("path".to_string(), J::str(rel(root, path))),
            ("role".to_string(), J::str(role)),
            ("present".to_string(), J::bool(false)),
        ];
        if include_null_absent {
            members.push(("bytes".to_string(), J::Null));
            members.push(("sha256".to_string(), J::Null));
        }
        return Ok(J::Obj(members));
    }
    let data = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(J::obj(vec![
        ("path", J::str(rel(root, path))),
        ("role", J::str(role)),
        ("present", J::bool(true)),
        ("bytes", J::int(data.len() as i64)),
        ("sha256", J::str(sha256_file(path)?)),
    ]))
}

fn get_str<'a>(obj: &'a J, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(J::as_str)
}

fn get_i64(obj: &J, key: &str) -> Option<i64> {
    obj.get(key).and_then(J::as_i64)
}

fn get_bool(obj: &J, key: &str) -> Option<bool> {
    obj.get(key).and_then(J::as_bool)
}

fn comma_i64(value: i64) -> String {
    let negative = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    let len = digits.len();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (len - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

fn signed_comma_i64(value: i64) -> String {
    if value >= 0 {
        format!("+{}", comma_i64(value))
    } else {
        comma_i64(value)
    }
}

fn py_bool_str(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn py_opt_str(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(v) => v.py_str(),
    }
}

fn py_float_str(value: f64) -> String {
    py_float_repr(value)
}

fn py_fixed(value: f64, digits: usize) -> String {
    format!("{:.*}", digits, value)
}

fn signed_pct(value: f64) -> String {
    format!("{:+.2}", value)
}

fn read_receipts(root: &Path) -> (PathBuf, PathBuf) {
    (
        join_root(root, "research/receipts/xcii637-montmul-top-carry.md"),
        join_root(root, "research/receipts/xcii638-montmul-width9.md"),
    )
}

fn parse_named_field(line: &str, name: &str) -> Option<String> {
    let pattern = format!(r"{name}=([^\s]+)");
    let re = Regex::new(&pattern).ok()?;
    let found = re.find(line)?;
    found.group(line, 1).map(|s| s.to_string())
}

fn parse_u64_field(line: &str, name: &str) -> Option<i64> {
    let pattern = format!(r"{name}=(\d+)");
    let re = Regex::new(&pattern).ok()?;
    let found = re.find(line)?;
    found.group(line, 1)?.parse::<i64>().ok()
}

fn parse_sha_field(line: &str, name: &str) -> Option<String> {
    let pattern = format!(r"{name}=([0-9a-f]{{64}})");
    let re = Regex::new(&pattern).ok()?;
    let found = re.find(line)?;
    found.group(line, 1).map(|s| s.to_string())
}

// ---------------------------------------------------------------------------
// optimisation.py
// ---------------------------------------------------------------------------

const PHASE_TAGS: [&str; 16] = [
    "tactic_entry",
    "derive_start",
    "after_nths",
    "after_splits",
    "after_cells",
    "after_pins",
    "after_lows",
    "after_bnds",
    "before_rounds",
    "after_round_data",
    "after_rounds",
    "after_pcells",
    "after_rows",
    "after_prod",
    "after_final_prove",
    "correction_done",
];

struct RunSpec {
    name: &'static str,
    n: i64,
    variant: &'static str,
    kind: &'static str,
    rel_path: &'static str,
}

const RUNS: [RunSpec; 6] = [
    RunSpec {
        name: "base_profile_n4",
        n: 4,
        variant: "profile",
        kind: "fresh_committed_lib_profile",
        rel_path: ".bench/xcii695/profile_n4.run.out",
    },
    RunSpec {
        name: "base_profile_n5",
        n: 5,
        variant: "profile",
        kind: "fresh_committed_lib_profile",
        rel_path: ".bench/xcii695/profile_n5.run.out",
    },
    RunSpec {
        name: "opt_profile_n5",
        n: 5,
        variant: "opt_profile",
        kind: "opt_profile",
        rel_path: ".bench/xcii695/opt_profile_n5.run.out",
    },
    RunSpec {
        name: "opt_n4",
        n: 4,
        variant: "opt",
        kind: "opt_unprofiled",
        rel_path: ".bench/xcii695/opt_n4.run.out",
    },
    RunSpec {
        name: "opt_n5",
        n: 5,
        variant: "opt",
        kind: "opt_unprofiled",
        rel_path: ".bench/xcii695/opt_n5.run.out",
    },
    RunSpec {
        name: "opt_n6",
        n: 6,
        variant: "opt",
        kind: "opt_unprofiled",
        rel_path: ".bench/xcii695/opt_n6.run.out",
    },
];

struct HistoricalRow {
    n: i64,
    peak_rss_kb: i64,
    cap: String,
    answer_sha256: String,
    source: String,
}

fn historical_rows(root: &Path) -> Result<BTreeMap<i64, HistoricalRow>, String> {
    let row_re = Regex::new(
        r"^\|\s*(\d+)\s*\|\s*`CheckedVerdict`\s*\|\s*(\d+)\s*/\s*(\d+)\s*\|\s*`([0-9a-f]{64})`\s*\|\s*([\d,]+)\s*kB\s*\((\d+G)\)\s*\|$",
    )?;
    let (r637, r638) = read_receipts(root);
    let mut rows: BTreeMap<i64, HistoricalRow> = BTreeMap::new();
    for (name, path) in [("xcii637", r637), ("xcii638", r638)] {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for line in text.lines() {
            let stripped = line.trim();
            let Some(m) = row_re.match_anchored(stripped) else {
                continue;
            };
            let n: i64 = m.group(stripped, 1).unwrap_or("0").parse().unwrap_or(0);
            let peak = m
                .group(stripped, 5)
                .unwrap_or("0")
                .replace(',', "")
                .parse::<i64>()
                .unwrap_or(0);
            rows.insert(
                n,
                HistoricalRow {
                    n,
                    peak_rss_kb: peak,
                    cap: m.group(stripped, 6).unwrap_or("").to_string(),
                    answer_sha256: m.group(stripped, 4).unwrap_or("").to_string(),
                    source: format!(
                        "research/receipts/{}",
                        path.file_name().unwrap().to_string_lossy()
                    ),
                },
            );
            let _ = name;
        }
    }
    Ok(rows)
}

struct ProfPhase {
    tag: String,
    vmhwm_kb: i64,
    heap_words: i64,
    live_words: i64,
    top_heap_words: i64,
}

struct ProfLog {
    phases: Vec<ProfPhase>,
    cap_line: Option<String>,
    verdict_line: Option<String>,
}

fn parse_prof_log(path: &Path) -> Result<Option<ProfLog>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(path).unwrap_or_default();
    let prof_re = Regex::new(
        r"(.*?) vmhwm_kb=(\d+) kB heap=(\d+) live=(\d+) top=(\d+) minor=(\d+) major=(\d+)",
    )?;
    let mut phases = Vec::new();
    let mut cap_line = None;
    let mut verdict_line = None;
    for line in text.lines() {
        if let Some(body) = line.strip_prefix("PROF ") {
            if let Some(m) = prof_re.match_anchored(body) {
                phases.push(ProfPhase {
                    tag: m.group(body, 1).unwrap_or("").to_string(),
                    vmhwm_kb: m.group(body, 2).unwrap_or("0").parse().unwrap_or(0),
                    heap_words: m.group(body, 3).unwrap_or("0").parse().unwrap_or(0),
                    live_words: m.group(body, 4).unwrap_or("0").parse().unwrap_or(0),
                    top_heap_words: m.group(body, 5).unwrap_or("0").parse().unwrap_or(0),
                });
            }
        } else if line.starts_with("cap.sh:") {
            cap_line = Some(line.to_string());
        } else if line.starts_with("CheckedVerdict ") {
            verdict_line = Some(line.to_string());
        }
    }
    Ok(Some(ProfLog {
        phases,
        cap_line,
        verdict_line,
    }))
}

struct CapFields {
    group: i64,
    rc: i64,
    sampled_group_peak_rss_kb: i64,
    max_process_vmhwm_kb: i64,
    elapsed_s: f64,
}

struct Verdict {
    theorem: Option<String>,
    conclusion_sha256: Option<String>,
    answer_sha256: Option<String>,
    hyp: String,
    frees: String,
    mask: String,
    source: Option<String>,
    line: String,
}

fn verdict_to_json(v: &Verdict) -> J {
    let opt = |value: &Option<String>| match value {
        Some(s) => J::str(s.clone()),
        None => J::Null,
    };
    J::obj(vec![
        ("theorem", opt(&v.theorem)),
        ("conclusion_sha256", opt(&v.conclusion_sha256)),
        ("answer_sha256", opt(&v.answer_sha256)),
        ("hyp", J::str(v.hyp.clone())),
        ("frees", J::str(v.frees.clone())),
        ("mask", J::str(v.mask.clone())),
        ("source", opt(&v.source)),
        ("line", J::str(v.line.clone())),
    ])
}

fn cap_fields_to_json(c: &CapFields) -> J {
    J::obj(vec![
        ("group", J::int(c.group)),
        ("rc", J::int(c.rc)),
        (
            "sampled_group_peak_rss_kb",
            J::int(c.sampled_group_peak_rss_kb),
        ),
        ("max_process_vmhwm_kb", J::int(c.max_process_vmhwm_kb)),
        ("elapsed_s", J::Float(c.elapsed_s)),
    ])
}

struct RunRecord {
    present: bool,
    path: String,
    body: J,
    cap_fields: Option<CapFields>,
    verdict: Option<Verdict>,
}

fn parse_run(root: &Path, path: &Path) -> Result<RunRecord, String> {
    if !path.is_file() {
        return Ok(RunRecord {
            present: false,
            path: rel(root, path),
            body: J::obj(vec![
                ("present", J::bool(false)),
                ("path", J::str(rel(root, path))),
            ]),
            cap_fields: None,
            verdict: None,
        });
    }
    let text = fs::read_to_string(path).unwrap_or_default();
    let mut cap_line: Option<String> = None;
    let mut cap_fields: Option<CapFields> = None;
    let mut verdict_line: Option<String> = None;
    let mut sealed_line: Option<String> = None;
    let mut markers: Vec<(String, J)> = Vec::new();
    let cap_re = Regex::new(
        r"group=(\d+) rc=(\d+) sampled_group_peak_rss_kb=(\d+) max_process_vmhwm_kb=(\d+) elapsed_s=([0-9.]+)",
    )?;
    let bnds_re = Regex::new(r"BNDS (\d+) COMPS (\d+) WVBS (\d+)$")?;
    for line in text.lines() {
        if line.starts_with("cap.sh:") {
            cap_line = Some(line.to_string());
            if let Some(m) = cap_re.find(line) {
                cap_fields = Some(CapFields {
                    group: m.group(line, 1).unwrap_or("0").parse().unwrap_or(0),
                    rc: m.group(line, 2).unwrap_or("0").parse().unwrap_or(0),
                    sampled_group_peak_rss_kb: m.group(line, 3).unwrap_or("0").parse().unwrap_or(0),
                    max_process_vmhwm_kb: m.group(line, 4).unwrap_or("0").parse().unwrap_or(0),
                    elapsed_s: m.group(line, 5).unwrap_or("0").parse().unwrap_or(0.0),
                });
            }
        } else if line.starts_with("CheckedVerdict ") {
            verdict_line = Some(line.to_string());
        } else if line.starts_with("sealed: CHECKED") {
            sealed_line = Some(line.to_string());
        } else {
            for key in [
                "CELL_DERIVED",
                "PINS",
                "LOWS",
                "TOP_ZEROS",
                "DERIVED_TOTAL",
                "FINAL_HYPS",
            ] {
                if let Some(rest) = line.strip_prefix(&format!("{key} ")) {
                    if let Ok(value) = rest.trim().parse::<i64>() {
                        markers.push((key.to_string(), J::int(value)));
                    }
                }
            }
            if let Some(m) = bnds_re.match_anchored(line) {
                markers.push((
                    "BNDS".to_string(),
                    J::int(m.group(line, 1).unwrap_or("0").parse().unwrap_or(0)),
                ));
                markers.push((
                    "COMPS".to_string(),
                    J::int(m.group(line, 2).unwrap_or("0").parse().unwrap_or(0)),
                ));
                markers.push((
                    "WVBS".to_string(),
                    J::int(m.group(line, 3).unwrap_or("0").parse().unwrap_or(0)),
                ));
            }
        }
    }
    let verdict = verdict_line.as_ref().map(|line| Verdict {
        theorem: parse_named_field(line, "theorem"),
        conclusion_sha256: parse_named_field(line, "conclusion_sha256"),
        answer_sha256: parse_named_field(line, "answer_sha256"),
        hyp: parse_named_field(line, "hyp").unwrap_or_default(),
        frees: parse_named_field(line, "frees").unwrap_or_default(),
        mask: parse_named_field(line, "mask").unwrap_or_default(),
        source: parse_named_field(line, "source"),
        line: line.clone(),
    });
    let opt_str = |value: &Option<String>| match value {
        Some(s) => J::str(s.clone()),
        None => J::Null,
    };
    let body = J::obj(vec![
        ("present", J::bool(true)),
        ("path", J::str(rel(root, path))),
        (
            "bytes",
            J::int(fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0)),
        ),
        ("sha256", J::str(sha256_file(path)?)),
        ("cap_line", opt_str(&cap_line)),
        (
            "cap_fields",
            cap_fields
                .as_ref()
                .map(cap_fields_to_json)
                .unwrap_or(J::Null),
        ),
        (
            "verdict",
            verdict.as_ref().map(verdict_to_json).unwrap_or(J::Null),
        ),
        ("sealed_line", opt_str(&sealed_line)),
        ("markers", J::obj(markers)),
    ]);
    Ok(RunRecord {
        present: true,
        path: rel(root, path),
        body,
        cap_fields,
        verdict,
    })
}

fn phase_table(base_log: Option<&ProfLog>, opt_log: Option<&ProfLog>) -> J {
    let (Some(base_log), Some(opt_log)) = (base_log, opt_log) else {
        return J::Arr(Vec::new());
    };
    let base_by_tag = |tag: &str| base_log.phases.iter().find(|p| p.tag == tag);
    let opt_by_tag = |tag: &str| opt_log.phases.iter().find(|p| p.tag == tag);
    let mut rows = Vec::new();
    for tag in PHASE_TAGS {
        let b = base_by_tag(tag);
        let o = opt_by_tag(tag);
        if b.is_none() && o.is_none() {
            continue;
        }
        let mut members: Vec<(String, J)> = vec![("tag".to_string(), J::str(tag))];
        for (prefix, item) in [("base", b), ("opt", o)] {
            match item {
                None => members.push((prefix.to_string(), J::Null)),
                Some(p) => members.push((
                    prefix.to_string(),
                    J::obj(vec![
                        ("vmhwm_kb", J::int(p.vmhwm_kb)),
                        ("live_words", J::int(p.live_words)),
                        ("heap_words", J::int(p.heap_words)),
                        ("top_heap_words", J::int(p.top_heap_words)),
                    ]),
                )),
            }
        }
        if let (Some(b), Some(o)) = (b, o) {
            members.push((
                "delta_live_words".to_string(),
                J::int(o.live_words - b.live_words),
            ));
            members.push((
                "delta_vmhwm_kb".to_string(),
                J::int(o.vmhwm_kb - b.vmhwm_kb),
            ));
        }
        rows.push(J::obj(members));
    }
    J::Arr(rows)
}

fn read_template(root: &Path) -> Result<String, String> {
    let path = join_root(root, "research/dev-corpus/mont/montmul_n4_base.tactic");
    fs::read_to_string(&path).map_err(|e| format!("cannot read montmul_n4_base.tactic: {e}"))
}

fn generate_tactic(root: &Path, template: &str, n: usize, variant: &str) -> Result<String, String> {
    dev_corpus_tactics::generate_tactic_with_template(template, n, variant)
}

pub fn build_optimisation_report(root: &Path) -> Result<J, String> {
    let template = read_template(root)?;
    let hist = historical_rows(root)?;
    let mut runs: Vec<(String, RunRecord)> = Vec::new();
    for spec in RUNS {
        let path = join_root(root, spec.rel_path);
        let mut record = parse_run(root, &path)?;
        let mut members = match record.body.clone() {
            J::Obj(m) => m,
            _ => Vec::new(),
        };
        members.push(("n".to_string(), J::int(spec.n)));
        members.push(("variant".to_string(), J::str(spec.variant)));
        members.push(("kind".to_string(), J::str(spec.kind)));
        record.body = J::obj(members);
        runs.push((spec.name.to_string(), record));
    }
    let run_by_name =
        |name: &str| -> Option<&RunRecord> { runs.iter().find(|(n, _)| n == name).map(|(_, r)| r) };

    let mut variants: Vec<(String, J)> = Vec::new();
    for n in [4usize, 5, 6] {
        let opt_text = generate_tactic(root, &template, n, "opt")?;
        let opt_bytes = opt_text.as_bytes();
        let stored = join_root(root, &format!(".bench/xcii695/opt/montmul_n{n}.tactic"));
        let stored_bytes = if stored.is_file() {
            fs::read(&stored).map_err(|e| format!("{}: {e}", stored.display()))?
        } else {
            Vec::new()
        };
        if stored_bytes != opt_bytes {
            return Err(format!(
                "stored opt answer {} does not match tracked generator",
                rel(root, &stored)
            ));
        }
        let prof_text = generate_tactic(root, &template, n, "opt_profile")?;
        variants.push((
            n.to_string(),
            J::obj(vec![
                ("n", J::int(n as i64)),
                ("opt_bytes", J::int(opt_bytes.len() as i64)),
                ("opt_sha256", J::str(sha256_bytes(opt_bytes))),
                (
                    "opt_profile_bytes",
                    J::int(prof_text.as_bytes().len() as i64),
                ),
                (
                    "opt_profile_sha256",
                    J::str(sha256_bytes(prof_text.as_bytes())),
                ),
                ("matches_generator", J::bool(true)),
            ]),
        ));
    }

    let base_profile_n5 = parse_prof_log(&join_root(root, ".bench/xcii695/profile_n5.run.out"))?;
    let opt_profile_n5 = parse_prof_log(&join_root(root, ".bench/xcii695/opt_profile_n5.run.out"))?;

    let mut comparisons = Vec::new();
    for n in [4i64, 5, 6] {
        let h = hist
            .get(&n)
            .ok_or_else(|| format!("historical row missing for n={n}"))?;
        let opt =
            run_by_name(&format!("opt_n{n}")).ok_or_else(|| format!("run missing for opt_n{n}"))?;
        let opt_peak = if opt.present {
            opt.cap_fields.as_ref().map(|c| c.sampled_group_peak_rss_kb)
        } else {
            None
        };
        let opt_rc = if opt.present {
            opt.cap_fields.as_ref().map(|c| c.rc)
        } else {
            None
        };
        let opt_elapsed = if opt.present {
            opt.cap_fields.as_ref().map(|c| c.elapsed_s)
        } else {
            None
        };
        let opt_answer = opt.verdict.as_ref().and_then(|v| v.answer_sha256.clone());
        let opt_conclusion = opt
            .verdict
            .as_ref()
            .and_then(|v| v.conclusion_sha256.clone());
        let opt_hyp = opt.verdict.as_ref().map(|v| v.hyp.clone());
        let opt_frees = opt.verdict.as_ref().map(|v| v.frees.clone());
        let mut historical_delta_kb: Option<i64> = None;
        let mut historical_delta_pct: Option<f64> = None;
        let mut fresh_peak: Option<i64> = None;
        let mut fresh_delta_kb: Option<i64> = None;
        let mut fresh_delta_pct: Option<f64> = None;
        if let Some(peak) = opt_peak {
            let delta = peak - h.peak_rss_kb;
            historical_delta_kb = Some(delta);
            historical_delta_pct = Some(py_round(100.0 * delta as f64 / h.peak_rss_kb as f64, 2));
        }
        let fresh_key = format!("base_profile_n{n}");
        if let Some(fresh) = run_by_name(&fresh_key) {
            if fresh.present {
                if let Some(c) = &fresh.cap_fields {
                    let fresh_kb = c.sampled_group_peak_rss_kb;
                    fresh_peak = Some(fresh_kb);
                    if let Some(peak) = opt_peak {
                        let delta = peak - fresh_kb;
                        fresh_delta_kb = Some(delta);
                        fresh_delta_pct = Some(py_round(100.0 * delta as f64 / fresh_kb as f64, 2));
                    }
                }
            }
        }
        let opt_opt = |v: &Option<String>| match v {
            Some(s) => J::str(s.clone()),
            None => J::Null,
        };
        let opt_int = |v: Option<i64>| v.map(J::int).unwrap_or(J::Null);
        let opt_float = |v: Option<f64>| v.map(J::Float).unwrap_or(J::Null);
        comparisons.push(J::obj(vec![
            ("n", J::int(n)),
            ("historical_baseline_peak_rss_kb", J::int(h.peak_rss_kb)),
            ("historical_baseline_cap", J::str(h.cap.clone())),
            ("historical_baseline_source", J::str(h.source.clone())),
            ("opt_peak_rss_kb", opt_int(opt_peak)),
            ("opt_rc", opt_int(opt_rc)),
            ("opt_elapsed_s", opt_float(opt_elapsed)),
            ("opt_answer_sha256", opt_opt(&opt_answer)),
            ("opt_conclusion_sha256", opt_opt(&opt_conclusion)),
            ("opt_hyp", opt_opt(&opt_hyp)),
            ("opt_frees", opt_opt(&opt_frees)),
            ("historical_delta_kb", opt_int(historical_delta_kb)),
            ("historical_delta_pct", opt_float(historical_delta_pct)),
            (
                "fresh_committed_lib_baseline_peak_rss_kb",
                opt_int(fresh_peak),
            ),
            ("fresh_delta_kb", opt_int(fresh_delta_kb)),
            ("fresh_delta_pct", opt_float(fresh_delta_pct)),
        ]));
    }

    let phase_rows = phase_table(base_profile_n5.as_ref(), opt_profile_n5.as_ref());
    let base_n5 = run_by_name("base_profile_n5").ok_or("missing base_profile_n5")?;
    let optprof_n5 = run_by_name("opt_profile_n5").ok_or("missing opt_profile_n5")?;
    let base_peak = if base_n5.present {
        base_n5
            .cap_fields
            .as_ref()
            .map(|c| c.sampled_group_peak_rss_kb)
    } else {
        None
    };
    let opt_peak = if optprof_n5.present {
        optprof_n5
            .cap_fields
            .as_ref()
            .map(|c| c.sampled_group_peak_rss_kb)
    } else {
        None
    };
    let base_top_heap = base_profile_n5
        .as_ref()
        .and_then(|l| l.phases.last())
        .map(|p| p.top_heap_words);
    let opt_top_heap = opt_profile_n5
        .as_ref()
        .and_then(|l| l.phases.last())
        .map(|p| p.top_heap_words);
    let mut summary_members: Vec<(String, J)> = vec![
        (
            "base_profile_peak_rss_kb".to_string(),
            base_peak.map(J::int).unwrap_or(J::Null),
        ),
        (
            "opt_profile_peak_rss_kb".to_string(),
            opt_peak.map(J::int).unwrap_or(J::Null),
        ),
        (
            "base_top_heap_words".to_string(),
            base_top_heap.map(J::int).unwrap_or(J::Null),
        ),
        (
            "opt_top_heap_words".to_string(),
            opt_top_heap.map(J::int).unwrap_or(J::Null),
        ),
    ];
    if let (Some(bp), Some(op)) = (base_peak, opt_peak) {
        if bp != 0 && op != 0 {
            let delta = op - bp;
            summary_members.push(("delta_kb".to_string(), J::int(delta)));
            summary_members.push((
                "delta_pct".to_string(),
                J::Float(py_round(100.0 * delta as f64 / bp as f64, 2)),
            ));
        }
    }
    let phase_summary = J::obj(summary_members);

    let (r637, r638) = read_receipts(root);
    let mut sources: Vec<J> = Vec::new();
    sources.push(source_record(
        root,
        &r637,
        "committed receipt xcii637",
        false,
    )?);
    sources.push(source_record(
        root,
        &r638,
        "committed receipt xcii638",
        false,
    )?);
    sources.push(source_record(
        root,
        &join_root(root, "src/bin/dev_corpus_mont_gen_tactics.rs"),
        "tracked native constructor (opt/profile variants)",
        false,
    )?);
    for n in [4, 5, 6] {
        sources.push(source_record(
            root,
            &join_root(root, &format!(".bench/xcii695/opt/montmul_n{n}.tactic")),
            &format!("stored opt answer n={n}"),
            false,
        )?);
    }
    for spec in RUNS {
        sources.push(source_record(
            root,
            &join_root(root, spec.rel_path),
            &format!("{} run log", spec.name),
            false,
        )?);
    }
    for name in ["profile_n5", "diag_n5"] {
        sources.push(source_record(
            root,
            &join_root(root, &format!(".bench/xcii695/{name}.run.out")),
            &format!("{name} diagnostic log"),
            false,
        )?);
    }
    sources.push(source_record(
        root,
        &join_root(root, ".bench/xcii695/build_mont_help.out"),
        "committed helper build/load-test log",
        false,
    )?);

    let limits = [
        "Kernel checks were run for the opt variant at widths 4, 5 and 6 only; widths 7, 8 and 9 were not run (no memory/time budget), so the width-9 3.27 GB point is not yet shown improved.",
        "Historical baseline peaks for widths 4..6 come from committed receipts XCII.637/XCII.638 (scratch helper build); the fresh committed-library baseline profile logs exist only for widths 4 and 5. Width 4 is near the ~350-362 MB helper-module load floor, so its delta is small and the historical 330,388 kB figure used an earlier scratch helper build.",
        "Instrumented `profile`/`opt_profile` logs add /proc polling and heap probes; peak differences between instrumented and unprofiled runs are a few MB (width 4: fresh base profile 361,844 kB vs unprofiled opt 350,876 kB).",
        "Each sealed capture spends ~623 s just evaluating the committed mont_help module (load-test peak 362,000 kB); the actual proof phase is ~25-70 s of the ~650-695 s elapsed time. Peak RSS still includes the helper-load major-heap high-water in both baseline and opt.",
        "The diagnostic at width 5 measured only 26,092 term nodes across the 397 hypothesis theorems, while live words jumped from 27.1M at tactic_entry to 51.4M at derive_start; the dominant retained proof state is therefore the outer symbolic-execution proof state/continuation and its goal/heap high-water, not the hypothesis equation terms themselves. The opt variant prunes what it can inside derive_tac and forces major collection at phase boundaries.",
        "The opt variant is a deterministic generator variant behind `--variant opt`; the committed base answers (widths 4..9, including the n=4 template) are unchanged and their sha256 tests still pass.",
    ];
    let mut historical_members = Vec::new();
    for n in [4i64, 5, 6] {
        let h = hist
            .get(&n)
            .ok_or_else(|| format!("historical row missing n={n}"))?;
        historical_members.push((
            n.to_string(),
            J::obj(vec![
                ("n", J::int(h.n)),
                ("peak_rss_kb", J::int(h.peak_rss_kb)),
                ("cap", J::str(h.cap.clone())),
                ("answer_sha256", J::str(h.answer_sha256.clone())),
                ("source", J::str(h.source.clone())),
            ]),
        ));
    }
    let mut runs_obj = Vec::new();
    for (name, record) in runs {
        runs_obj.push((name, record.body));
    }
    Ok(J::obj(vec![
        ("experiment", J::str("XCII.695")),
        ("task", J::str("T11.109.8")),
        (
            "optimisation",
            J::str("phase-local proof-state pruning + lazy boundary scan + early split_ths/count-only checklist + POP_ASSUM_LIST + Gc.full_major at phase boundaries"),
        ),
        ("variants", J::obj(variants)),
        ("runs", J::obj(runs_obj)),
        ("historical_baseline", J::obj(historical_members)),
        ("comparisons", J::Arr(comparisons)),
        (
            "width5_phase_profile",
            J::obj(vec![("summary", phase_summary), ("phases", phase_rows)]),
        ),
        ("sources", J::Arr(sources)),
        (
            "limits",
            J::Arr(limits.iter().map(|s| J::str(*s)).collect()),
        ),
    ]))
}

pub fn render_optimisation_md(report: &J) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# XCII.695 — Montgomery constructor memory optimisation".to_string());
    lines.push(String::new());
    lines.push(
        "Deterministic report from the native `experiment_xcii695_optimisation` tool.".to_string(),
    );
    lines.push(
        "The tracked generator variant `--variant opt` applies generic phase-local".to_string(),
    );
    lines.push("proof-state pruning; the committed base answers remain unchanged.".to_string());
    lines.push(String::new());
    lines.push("## Optimisation applied (`--variant opt`)".to_string());
    lines.push(String::new());
    lines.push(
        "- lazy boundary/complement/word-bitval scan for every width (previously n=9 only);"
            .to_string(),
    );
    lines.push("- compute `split_ths` immediately after round construction so heavy round records die after the top-carry loop;".to_string());
    lines.push("- keep only integer counts for `cell_derived`, `pins`, `bnds`, `comps`, `wvbs`, `top_zeros` instead of retaining theorem lists for the unused `base_derived`;".to_string());
    lines.push("- use `POP_ASSUM_LIST` instead of `ASSUM_LIST` so the goal assumption list is emptied before `derive_tac`;".to_string());
    lines.push(
        "- force `Gc.full_major ()` after the dead-list phase and after the top-carry loop."
            .to_string(),
    );
    lines.push(String::new());
    lines.push("## Before / after kernel checks".to_string());
    lines.push(String::new());
    lines.push("| n | historical baseline kB | opt kB | Δ vs historical | fresh committed-lib baseline kB | Δ vs fresh | opt verdict | answer sha256 (12) |".to_string());
    lines.push("|---:|---:|---:|---:|---:|---:|---|---|".to_string());
    if let Some(comparisons) = report.get("comparisons").and_then(J::as_arr) {
        for c in comparisons {
            let n = get_i64(c, "n").unwrap_or(0);
            let hist = comma_i64(get_i64(c, "historical_baseline_peak_rss_kb").unwrap_or(0));
            let opt_peak = get_i64(c, "opt_peak_rss_kb");
            let opt = opt_peak.map(comma_i64).unwrap_or_else(|| "—".to_string());
            let dhist = match (
                get_i64(c, "historical_delta_kb"),
                c.get("historical_delta_pct").and_then(J::as_f64),
            ) {
                (Some(delta), Some(pct)) => {
                    format!(
                        "{} kB ({})",
                        signed_comma_i64(delta),
                        signed_pct_suffix(pct)
                    )
                }
                _ => "—".to_string(),
            };
            let fresh = get_i64(c, "fresh_committed_lib_baseline_peak_rss_kb")
                .map(comma_i64)
                .unwrap_or_else(|| "—".to_string());
            let dfresh = match (
                get_i64(c, "fresh_delta_kb"),
                c.get("fresh_delta_pct").and_then(J::as_f64),
            ) {
                (Some(delta), Some(pct)) => {
                    format!(
                        "{} kB ({})",
                        signed_comma_i64(delta),
                        signed_pct_suffix(pct)
                    )
                }
                _ => "—".to_string(),
            };
            let opt_hyp = c.get("opt_hyp");
            let verdict = if opt_hyp.and_then(J::as_str) == Some("0") {
                "CheckedVerdict"
            } else {
                "?"
            };
            let sha = c
                .get("opt_answer_sha256")
                .and_then(J::as_str)
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().take(12).collect::<String>())
                .unwrap_or_else(|| "—".to_string());
            lines.push(format!(
                "| {n} | {hist} | {opt} | {dhist} | {fresh} | {dfresh} | {verdict} (hyp={}, frees={}) | `{sha}` |",
                py_opt_str(c.get("opt_hyp")),
                py_opt_str(c.get("opt_frees"))
            ));
        }
    }
    lines.push(String::new());
    lines.push(
        "Width-5 instrumented profile comparison (both fresh, committed helper library):"
            .to_string(),
    );
    lines.push(String::new());
    let summary = report
        .get("width5_phase_profile")
        .and_then(|p| p.get("summary"))
        .cloned()
        .unwrap_or(J::Null);
    let base_peak = get_i64(&summary, "base_profile_peak_rss_kb");
    let opt_peak = get_i64(&summary, "opt_profile_peak_rss_kb");
    if let (Some(bp), Some(op)) = (base_peak, opt_peak) {
        if bp != 0 && op != 0 {
            lines.push(format!(
                "- peak RSS: {} kB -> {} kB ({} kB, {})",
                comma_i64(bp),
                comma_i64(op),
                signed_comma_i64(get_i64(&summary, "delta_kb").unwrap_or(0)),
                signed_pct_suffix(summary.get("delta_pct").and_then(J::as_f64).unwrap_or(0.0))
            ));
        }
    }
    let base_top = get_i64(&summary, "base_top_heap_words");
    let opt_top = get_i64(&summary, "opt_top_heap_words");
    if let (Some(b), Some(o)) = (base_top, opt_top) {
        if b != 0 && o != 0 {
            lines.push(format!(
                "- top_heap_words: {} -> {} words",
                comma_i64(b),
                comma_i64(o)
            ));
        }
    }
    lines.push(String::new());
    lines.push("Selected width-5 phase probes (`live_words`):".to_string());
    lines.push(String::new());
    lines.push(
        "| phase | base live | opt live | Δ live | base VmHWM kB | opt VmHWM kB |".to_string(),
    );
    lines.push("|---|---:|---:|---:|---:|---:|".to_string());
    if let Some(phases) = report
        .get("width5_phase_profile")
        .and_then(|p| p.get("phases"))
        .and_then(J::as_arr)
    {
        for row in phases {
            let b = row.get("base");
            let o = row.get("opt");
            let b_present = matches!(b, Some(J::Obj(_)));
            let o_present = matches!(o, Some(J::Obj(_)));
            if !b_present && !o_present {
                continue;
            }
            let bl = if b_present {
                comma_i64(b.and_then(|v| get_i64(v, "live_words")).unwrap_or(0))
            } else {
                "—".to_string()
            };
            let ol = if o_present {
                comma_i64(o.and_then(|v| get_i64(v, "live_words")).unwrap_or(0))
            } else {
                "—".to_string()
            };
            let dl = row
                .get("delta_live_words")
                .and_then(J::as_i64)
                .map(signed_comma_i64)
                .unwrap_or_else(|| "—".to_string());
            let bh = if b_present {
                comma_i64(b.and_then(|v| get_i64(v, "vmhwm_kb")).unwrap_or(0))
            } else {
                "—".to_string()
            };
            let oh = if o_present {
                comma_i64(o.and_then(|v| get_i64(v, "vmhwm_kb")).unwrap_or(0))
            } else {
                "—".to_string()
            };
            lines.push(format!(
                "| {} | {bl} | {ol} | {dl} | {bh} | {oh} |",
                get_str(row, "tag").unwrap_or("")
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Variant answer bytes (tracked generator, deterministic)".to_string());
    lines.push(String::new());
    lines.push("| n | opt bytes | opt sha256 | opt_profile sha256 |".to_string());
    lines.push("|---:|---:|---|---|".to_string());
    for n in ["4", "5", "6"] {
        let v = report
            .get("variants")
            .and_then(|vs| vs.get(n))
            .cloned()
            .unwrap_or(J::Null);
        lines.push(format!(
            "| {n} | {} | `{}` | `{}` |",
            get_i64(&v, "opt_bytes").unwrap_or(0),
            get_str(&v, "opt_sha256").unwrap_or(""),
            get_str(&v, "opt_profile_sha256").unwrap_or("")
        ));
    }
    lines.push(String::new());
    lines.push("## Verdict lines (verbatim)".to_string());
    lines.push(String::new());
    for name in ["opt_n4", "opt_n5", "opt_n6", "opt_profile_n5"] {
        let run = report
            .get("runs")
            .and_then(|runs| runs.get(name))
            .cloned()
            .unwrap_or(J::Null);
        if get_bool(&run, "present") == Some(true) {
            if let Some(verdict) = run.get("verdict").filter(|v| matches!(v, J::Obj(_))) {
                lines.push(format!(
                    "- `{name}` (`{}`):",
                    get_str(&run, "path").unwrap_or("")
                ));
                lines.push(String::new());
                lines.push("```text".to_string());
                lines.push(get_str(&run, "cap_line").unwrap_or("").to_string());
                lines.push(get_str(verdict, "line").unwrap_or("").to_string());
                lines.push(get_str(&run, "sealed_line").unwrap_or("").to_string());
                lines.push("```".to_string());
                lines.push(String::new());
            }
        }
    }
    lines.push("## Sources and digests".to_string());
    lines.push(String::new());
    lines.push("| path | role | bytes | sha256 |".to_string());
    lines.push("|---|---|---:|---|".to_string());
    if let Some(sources) = report.get("sources").and_then(J::as_arr) {
        for src in sources {
            if get_bool(src, "present") != Some(true) {
                lines.push(format!(
                    "| `{}` | {} | — | missing |",
                    get_str(src, "path").unwrap_or(""),
                    get_str(src, "role").unwrap_or("")
                ));
            } else {
                lines.push(format!(
                    "| `{}` | {} | {} | `{}` |",
                    get_str(src, "path").unwrap_or(""),
                    get_str(src, "role").unwrap_or(""),
                    get_i64(src, "bytes").unwrap_or(0),
                    get_str(src, "sha256").unwrap_or("")
                ));
            }
        }
    }
    lines.push(String::new());
    lines.push("## Limits".to_string());
    lines.push(String::new());
    if let Some(limits) = report.get("limits").and_then(J::as_arr) {
        for item in limits {
            lines.push(format!("- {}", item.py_str()));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

fn signed_pct_suffix(value: f64) -> String {
    format!("{}%", signed_pct(value))
}

// ---------------------------------------------------------------------------
// scaling.py
// ---------------------------------------------------------------------------

struct ReceiptRow {
    n: i64,
    verdict: String,
    top_zeros: i64,
    top_zeros_expected: i64,
    answer_sha256: String,
    peak_rss_kb: i64,
    cap: String,
    source: String,
    cross_checked_by: Vec<String>,
}

struct FailedReceipt {
    n: i64,
    cap: String,
    verdict: String,
    answer_sha256: String,
    peak_rss_kb: i64,
    rc: i64,
    source: String,
    top_zeros: i64,
    top_zeros_expected: i64,
}

fn parse_receipt_tables(
    root: &Path,
) -> Result<(BTreeMap<i64, ReceiptRow>, Vec<FailedReceipt>), String> {
    let (r637, r638) = read_receipts(root);
    let text638 = fs::read_to_string(&r638).map_err(|e| format!("{}: {e}", r638.display()))?;
    let text637 = fs::read_to_string(&r637).map_err(|e| format!("{}: {e}", r637.display()))?;
    let checked_row = Regex::new(
        r"^\|\s*(\d+)\s*\|\s*`CheckedVerdict`\s*\|\s*(\d+)\s*/\s*(\d+)\s*\|\s*`([0-9a-f]{64})`\s*\|\s*([\d,]+)\s*kB\s*\((\d+G)\)\s*\|$",
    )?;
    let mut rows: BTreeMap<i64, ReceiptRow> = BTreeMap::new();
    for (source_name, text, path) in [("xcii637", &text637, &r637), ("xcii638", &text638, &r638)] {
        let source = format!(
            "research/receipts/{}",
            path.file_name().unwrap().to_string_lossy()
        );
        for line in text.lines() {
            let stripped = line.trim();
            let Some(m) = checked_row.match_anchored(stripped) else {
                continue;
            };
            let n: i64 = m.group(stripped, 1).unwrap_or("0").parse().unwrap_or(0);
            let row = ReceiptRow {
                n,
                verdict: "CheckedVerdict".to_string(),
                top_zeros: m.group(stripped, 2).unwrap_or("0").parse().unwrap_or(0),
                top_zeros_expected: m.group(stripped, 3).unwrap_or("0").parse().unwrap_or(0),
                answer_sha256: m.group(stripped, 4).unwrap_or("").to_string(),
                peak_rss_kb: m
                    .group(stripped, 5)
                    .unwrap_or("0")
                    .replace(',', "")
                    .parse()
                    .unwrap_or(0),
                cap: m.group(stripped, 6).unwrap_or("").to_string(),
                source: source.clone(),
                cross_checked_by: Vec::new(),
            };
            if let Some(old) = rows.get_mut(&n) {
                for (key, old_val, new_val) in [
                    (
                        "answer_sha256",
                        old.answer_sha256.clone(),
                        row.answer_sha256.clone(),
                    ),
                    (
                        "peak_rss_kb",
                        old.peak_rss_kb.to_string(),
                        row.peak_rss_kb.to_string(),
                    ),
                    ("cap", old.cap.clone(), row.cap.clone()),
                    (
                        "top_zeros",
                        old.top_zeros.to_string(),
                        row.top_zeros.to_string(),
                    ),
                    (
                        "top_zeros_expected",
                        old.top_zeros_expected.to_string(),
                        row.top_zeros_expected.to_string(),
                    ),
                ] {
                    if old_val != new_val {
                        return Err(format!(
                            "receipt disagreement for n={n} field {key}: {old_val:?} vs {new_val:?}"
                        ));
                    }
                }
                old.cross_checked_by.push(row.source.clone());
                let _ = source_name;
            } else {
                rows.insert(n, row);
            }
        }
    }
    let failed_row = Regex::new(
        r"^\|\s*9\s*\|\s*\*\*capped \(3G\), not checked\*\*\s*\|.*\|\s*`([0-9a-f]{64})`\s*\(failed variant\)\s*\|\s*([\d,]+)\s*kB\s*\(rc=(\d+)\)\s*\|$",
    )?;
    let mut failed = Vec::new();
    for line in text637.lines() {
        let stripped = line.trim();
        let Some(m) = failed_row.match_anchored(stripped) else {
            continue;
        };
        failed.push(FailedReceipt {
            n: 9,
            cap: "3G".to_string(),
            verdict: "capped".to_string(),
            answer_sha256: m.group(stripped, 1).unwrap_or("").to_string(),
            peak_rss_kb: m
                .group(stripped, 2)
                .unwrap_or("0")
                .replace(',', "")
                .parse()
                .unwrap_or(0),
            rc: m.group(stripped, 3).unwrap_or("0").parse().unwrap_or(0),
            source: format!(
                "research/receipts/{}",
                r637.file_name().unwrap().to_string_lossy()
            ),
            top_zeros: 0,
            top_zeros_expected: 26,
        });
    }
    let got: Vec<i64> = rows.keys().copied().collect();
    if got != vec![4, 5, 6, 7, 8, 9] {
        let rendered = format!(
            "[{}]",
            got.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(format!("receipt table missing widths: got {rendered}"));
    }
    Ok((rows, failed))
}

struct LogData {
    present: bool,
    path: String,
    bytes: i64,
    sha256: String,
    cap_line: Option<String>,
    cap_group: Option<i64>,
    cap_rc: Option<i64>,
    cap_peak: Option<i64>,
    cap_max: Option<i64>,
    verdict_theorem: Option<String>,
    verdict_conclusion: Option<String>,
    verdict_answer_sha: Option<String>,
    verdict_source_line: Option<String>,
    answer_line_sha: Option<String>,
    round_derived_count: i64,
    markers: Vec<(String, J)>,
}

impl LogData {
    fn cap_fields_json(&self) -> J {
        match (self.cap_group, self.cap_rc, self.cap_peak, self.cap_max) {
            (Some(group), Some(rc), Some(peak), Some(max)) => J::obj(vec![
                ("group", J::int(group)),
                ("rc", J::int(rc)),
                ("sampled_group_peak_rss_kb", J::int(peak)),
                ("max_process_vmhwm_kb", J::int(max)),
            ]),
            _ => J::Null,
        }
    }
    fn verdict_json(&self) -> J {
        match &self.verdict_source_line {
            None => J::Null,
            Some(line) => {
                let opt = |v: &Option<String>| v.clone().map(J::str).unwrap_or(J::Null);
                J::obj(vec![
                    ("theorem", opt(&self.verdict_theorem)),
                    ("conclusion_sha256", opt(&self.verdict_conclusion)),
                    ("answer_sha256", opt(&self.verdict_answer_sha)),
                    ("source_line", J::str(line.clone())),
                ])
            }
        }
    }
    fn to_json(&self) -> J {
        let opt = |v: &Option<String>| v.clone().map(J::str).unwrap_or(J::Null);
        J::obj(vec![
            ("present", J::bool(self.present)),
            ("path", J::str(self.path.clone())),
            ("bytes", J::int(self.bytes)),
            ("sha256", J::str(self.sha256.clone())),
            ("cap_line", opt(&self.cap_line)),
            ("cap_fields", self.cap_fields_json()),
            ("verdict", self.verdict_json()),
            ("answer_line_sha", opt(&self.answer_line_sha)),
            ("round_derived_count", J::int(self.round_derived_count)),
            ("markers", J::obj(self.markers.clone())),
        ])
    }
}

fn parse_log(root: &Path, path: &Path) -> Result<Option<LogData>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(path).unwrap_or_default();
    let cap_re = Regex::new(
        r"group=(\d+) rc=(\d+) sampled_group_peak_rss_kb=(\d+) max_process_vmhwm_kb=(\d+)",
    )?;
    let bnds_re = Regex::new(r"BNDS (\d+) COMPS (\d+) WVBS (\d+)$")?;
    let top_splits_re = Regex::new(
        r"TOP_SPLITS (\d+) FIRST (\d+) MID (\d+) TOPSUB (\d+) ADDFIRST (\d+) ADDNEXT (\d+) COMB (\d+)$",
    )?;
    let splits_re = Regex::new(r"SPLITS (\d+) POS (\d+)$")?;
    let answer_sha_re = Regex::new(r"sha256=([0-9a-f]{64})")?;
    let mut markers: Vec<(String, J)> = Vec::new();
    let set_marker = |markers: &mut Vec<(String, J)>, key: &str, value: i64| {
        if let Some((_, existing)) = markers.iter_mut().find(|(k, _)| k == key) {
            *existing = J::int(value);
        } else {
            markers.push((key.to_string(), J::int(value)));
        }
    };
    let mut round_derived_count = 0i64;
    let mut verdict_line: Option<String> = None;
    let mut cap_line: Option<String> = None;
    let mut cap_group = None;
    let mut cap_rc = None;
    let mut cap_peak = None;
    let mut cap_max = None;
    let mut answer_line_sha: Option<String> = None;
    for line in text.lines() {
        if line.starts_with("CheckedVerdict ") {
            verdict_line = Some(line.to_string());
        } else if line.starts_with("cap.sh:") {
            cap_line = Some(line.to_string());
            if let Some(m) = cap_re.find(line) {
                cap_group = Some(m.group(line, 1).unwrap_or("0").parse().unwrap_or(0));
                cap_rc = Some(m.group(line, 2).unwrap_or("0").parse().unwrap_or(0));
                cap_peak = Some(m.group(line, 3).unwrap_or("0").parse().unwrap_or(0));
                cap_max = Some(m.group(line, 4).unwrap_or("0").parse().unwrap_or(0));
            }
        } else if line.starts_with("ROUND_DERIVED ") {
            round_derived_count += 1;
        } else if let Some(m) = bnds_re.match_anchored(line) {
            set_marker(
                &mut markers,
                "BNDS",
                m.group(line, 1).unwrap_or("0").parse().unwrap_or(0),
            );
            set_marker(
                &mut markers,
                "COMPS",
                m.group(line, 2).unwrap_or("0").parse().unwrap_or(0),
            );
            set_marker(
                &mut markers,
                "WVBS",
                m.group(line, 3).unwrap_or("0").parse().unwrap_or(0),
            );
        } else if let Some(m) = top_splits_re.match_anchored(line) {
            for (idx, key) in [
                "TOP_SPLITS",
                "FIRST",
                "MID",
                "TOPSUB",
                "ADDFIRST",
                "ADDNEXT",
                "COMB",
            ]
            .iter()
            .enumerate()
            {
                let value = m.group(line, idx + 1).unwrap_or("0").parse().unwrap_or(0);
                set_marker(&mut markers, key, value);
            }
        } else if let Some(m) = splits_re.match_anchored(line) {
            set_marker(
                &mut markers,
                "SPLITS",
                m.group(line, 1).unwrap_or("0").parse().unwrap_or(0),
            );
            set_marker(
                &mut markers,
                "POS",
                m.group(line, 2).unwrap_or("0").parse().unwrap_or(0),
            );
        } else if line.starts_with("PROD_STATE_MATCH ") {
            let value = line.split_whitespace().nth(1).unwrap_or("");
            markers.push(("PROD_STATE_MATCH".to_string(), J::str(value)));
        } else if line.starts_with("answer=") {
            if let Some(m) = answer_sha_re.find(line) {
                answer_line_sha = m.group(line, 1).map(|s| s.to_string());
            }
        } else {
            for key in [
                "CELL_DERIVED",
                "PINS",
                "LOWS",
                "TOP_ZEROS",
                "DERIVED_TOTAL",
                "FINAL_HYPS",
            ] {
                let prefix = format!("{key} ");
                if let Some(rest) = line.strip_prefix(&prefix) {
                    if let Ok(value) = rest.trim().parse::<i64>() {
                        set_marker(&mut markers, key, value);
                    }
                }
            }
        }
    }
    let (verdict_theorem, verdict_conclusion, verdict_answer_sha, verdict_source_line) =
        match &verdict_line {
            None => (None, None, None, None),
            Some(line) => (
                parse_named_field(line, "theorem"),
                parse_sha_field(line, "conclusion_sha256"),
                parse_sha_field(line, "answer_sha256"),
                Some(line.clone()),
            ),
        };
    Ok(Some(LogData {
        present: true,
        path: rel(root, path),
        bytes: fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0),
        sha256: sha256_file(path)?,
        cap_line,
        cap_group,
        cap_rc,
        cap_peak,
        cap_max,
        verdict_theorem,
        verdict_conclusion,
        verdict_answer_sha,
        verdict_source_line,
        answer_line_sha,
        round_derived_count,
        markers,
    }))
}

fn loglog_fit(xs: &[f64], ys: &[f64]) -> J {
    let lx: Vec<f64> = xs.iter().map(|x| x.ln()).collect();
    let ly: Vec<f64> = ys.iter().map(|y| y.ln()).collect();
    let mx = lx.iter().sum::<f64>() / lx.len() as f64;
    let my = ly.iter().sum::<f64>() / ly.len() as f64;
    let sxx: f64 = lx.iter().map(|x| (x - mx).powi(2)).sum();
    let sxy: f64 = lx
        .iter()
        .zip(ly.iter())
        .map(|(x, y)| (x - mx) * (y - my))
        .sum();
    let slope = sxy / sxx;
    let intercept = my - slope * mx;
    let ss_res: f64 = lx
        .iter()
        .zip(ly.iter())
        .map(|(x, y)| (y - (intercept + slope * x)).powi(2))
        .sum();
    let ss_tot: f64 = ly.iter().map(|y| (y - my).powi(2)).sum();
    let r2 = if ss_tot != 0.0 {
        1.0 - ss_res / ss_tot
    } else {
        1.0
    };
    let min_x = xs.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    J::obj(vec![
        ("slope", J::Float(py_round(slope, 6))),
        ("intercept", J::Float(py_round(intercept, 6))),
        ("r2", J::Float(py_round(r2, 6))),
        ("points", J::int(xs.len() as i64)),
        (
            "x_range",
            J::Arr(vec![J::int(min_x as i64), J::int(max_x as i64)]),
        ),
    ])
}

fn block_entry(text: &str) -> J {
    J::obj(vec![
        ("bytes", J::int(text.as_bytes().len() as i64)),
        ("lines", J::int(text.lines().count() as i64)),
        ("sha256", J::str(sha256_bytes(text.as_bytes()))),
    ])
}

fn block_info(n: usize) -> J {
    J::obj(vec![
        (
            "power_block",
            block_entry(&dev_corpus_tactics::power_block(n)),
        ),
        (
            "digit_block",
            block_entry(&dev_corpus_tactics::digit_block(n)),
        ),
        (
            "prod_block",
            block_entry(&dev_corpus_tactics::prod_block(n)),
        ),
        ("power_equations", J::int(n as i64)),
        ("digit_terms", J::int(n as i64)),
        ("prod_columns", J::int((2 * n - 1) as i64)),
        ("prod_monomials", J::int((n * n) as i64)),
    ])
}

const SCALING_LOGS: [(i64, &str); 6] = [
    (4, ".bench/xcii637/recur_n4_full.run.out"),
    (5, ".bench/xcii637/recur_n5_full.run.out"),
    (6, ".bench/xcii637/recur_n6_full.run.out"),
    (7, ".bench/xcii637/recur_n7_full.run.out"),
    (8, ".bench/xcii637/recur_n8_full.run.out"),
    (9, ".bench/xcii638/recur_n9_full.run.out"),
];

const FAILED_LOGS: [(i64, &str, &str, &str); 2] = [
    (
        9,
        "3G",
        "xcii637 lazy-scan variant capped",
        ".bench/xcii637/recur_n9_full.run.out",
    ),
    (
        9,
        "3G",
        "xcii637 original variant capped",
        ".bench/xcii637/recur_n9_full.capped.run.out",
    ),
];

const CONSTRUCTOR_INPUTS: [&str; 7] = [
    "src/bin/dev_corpus_mont_gen_tactics.rs",
    "src/tools/dev_corpus_generators.rs",
    "research/dev-corpus/mont/montmul_n4_base.tactic",
    "src/bin/dev_corpus_mont_gen_mont_help_widths.rs",
    "research/dev-corpus/mont/mont_help_widths.ml",
    "research/dev-corpus/mont/mont_help_extra.ml",
    "src/bin/dev_corpus_mont.rs",
];

fn mod_inverse_u64(c: u64) -> u64 {
    // C is odd; Newton iteration for the inverse modulo 2^64.
    let mut inv: u64 = 1;
    for _ in 0..6 {
        inv = inv.wrapping_mul(2u64.wrapping_sub(c.wrapping_mul(inv)));
    }
    inv
}

pub fn build_scaling_report(root: &Path) -> Result<J, String> {
    let template = read_template(root)?;
    let (rows, failed_receipt) = parse_receipt_tables(root)?;
    let mut source_records = Vec::new();
    let (r637, r638) = read_receipts(root);
    source_records.push(source_record(
        root,
        &r637,
        "committed receipt xcii637",
        false,
    )?);
    source_records.push(source_record(
        root,
        &r638,
        "committed receipt xcii638",
        false,
    )?);
    for input in CONSTRUCTOR_INPUTS {
        source_records.push(source_record(
            root,
            &join_root(root, input),
            "constructor input",
            false,
        )?);
    }
    for (n, rel_path) in SCALING_LOGS {
        source_records.push(source_record(
            root,
            &join_root(root, rel_path),
            &format!("stored run log n={n}"),
            false,
        )?);
    }
    for (_n, _cap, label, rel_path) in FAILED_LOGS {
        source_records.push(source_record(
            root,
            &join_root(root, rel_path),
            label,
            false,
        )?);
    }

    let mut widths: Vec<J> = Vec::new();
    let mut width_data: Vec<(i64, i64, i64, i64, i64, i64)> = Vec::new(); // n,rss,bytes,lines,derived,cells
    for n in [4i64, 5, 6, 7, 8, 9] {
        let row = rows
            .get(&n)
            .ok_or_else(|| format!("receipt row missing n={n}"))?;
        let b: u64 = 1u64 << 63; // only 2^64 used conceptually; compute below
        let _ = b;
        let c_val: u64 = 0x1_0000_0000u64 + 2 * (n as u64) + 1;
        let m = mod_inverse_u64(c_val);
        let layout = dev_corpus_generators::layout(n as usize, m, c_val);
        let steps = layout.ins.len() as i64 - 1;
        let last_top = layout.last_top;
        let layout_counts = J::obj(vec![
            ("instructions_executed", J::int(steps)),
            ("last_top_instruction", J::int(last_top)),
            ("product_cells", J::int(layout.cells.len() as i64)),
            ("rounds", J::int(layout.rounds.len() as i64)),
            ("pin_terms", J::int(n)),
            ("pin_specs", J::int(n)),
            ("low_specs", J::int(n)),
            ("low_terms", J::int(2 * n)),
            ("cell_derived_terms", J::int(2 * n * n)),
            ("top_carry_terms", J::int(3 * n - 1)),
            ("top_zeros_expected", J::int(3 * n - 1)),
            ("derived_total_expected", J::int(2 * n * n + 9 * n - 1)),
        ]);
        let text = generate_tactic(root, &template, n as usize, "base")?;
        let data = text.as_bytes();
        let log_path = join_root(
            root,
            SCALING_LOGS
                .iter()
                .find(|(ln, _)| *ln == n)
                .map(|(_, p)| *p)
                .unwrap_or(""),
        );
        let log = parse_log(root, &log_path)?;
        if let Some(log) = &log {
            if let Some(peak) = log.cap_peak {
                let peak_proc = log.cap_max.unwrap_or(0);
                if peak != row.peak_rss_kb || peak_proc != row.peak_rss_kb {
                    return Err(format!(
                        "peak RSS disagreement n={n}: receipt {} log {peak}/{peak_proc}",
                        row.peak_rss_kb
                    ));
                }
                if log.cap_rc.unwrap_or(-1) != 0 {
                    return Err(format!("checked run n={n} has rc != 0"));
                }
            }
            if let Some(answer) = &log.verdict_answer_sha {
                if answer != &row.answer_sha256 {
                    return Err(format!("answer sha disagreement n={n}"));
                }
            }
            let marker_i = |key: &str| -> Option<i64> {
                log.markers
                    .iter()
                    .find(|(k, _)| k == key)
                    .and_then(|(_, v)| v.as_i64())
            };
            for (key, layout_key, expected) in [
                ("PINS", "pin_terms", n),
                ("CELL_DERIVED", "cell_derived_terms", 2 * n * n),
                ("LOWS", "low_terms", 2 * n),
                ("TOP_ZEROS", "top_carry_terms", 3 * n - 1),
                (
                    "DERIVED_TOTAL",
                    "derived_total_expected",
                    2 * n * n + 9 * n - 1,
                ),
            ] {
                if let Some(value) = marker_i(key) {
                    if value != expected {
                        return Err(format!(
                            "constructor/layout vs log disagreement n={n} {key}: {value} vs {expected}"
                        ));
                    }
                }
                let _ = layout_key;
            }
        }
        let tactic_obj = J::obj(vec![
            ("bytes", J::int(data.len() as i64)),
            ("lines", J::int(text.lines().count() as i64)),
            ("sha256", J::str(sha256_bytes(data))),
            ("blocks", block_info(n as usize)),
        ]);
        widths.push(J::obj(vec![
            ("n", J::int(n)),
            ("verdict", J::str(row.verdict.clone())),
            ("top_zeros", J::int(row.top_zeros)),
            ("top_zeros_expected", J::int(row.top_zeros_expected)),
            ("answer_sha256", J::str(row.answer_sha256.clone())),
            ("peak_rss_kb", J::int(row.peak_rss_kb)),
            ("cap", J::str(row.cap.clone())),
            ("verdict_source", J::str(row.source.clone())),
            (
                "verdict_cross_checked_by",
                J::Arr(
                    row.cross_checked_by
                        .iter()
                        .map(|s| J::str(s.clone()))
                        .collect(),
                ),
            ),
            ("tactic", tactic_obj),
            ("constructor_counts", layout_counts),
            ("log", log.as_ref().map(|l| l.to_json()).unwrap_or(J::Null)),
        ]));
        width_data.push((
            n,
            row.peak_rss_kb,
            data.len() as i64,
            text.lines().count() as i64,
            2 * n * n + 9 * n - 1,
            layout.cells.len() as i64,
        ));
    }
    for w in &widths {
        let tactic_sha = w
            .get("tactic")
            .and_then(|t| get_str(t, "sha256"))
            .unwrap_or("");
        let answer_sha = get_str(w, "answer_sha256").unwrap_or("");
        if tactic_sha != answer_sha {
            return Err(
                "constructor output does not match kernel-checked answer sha256".to_string(),
            );
        }
    }

    let mut failed_from_logs = Vec::new();
    for (n, cap, label, rel_path) in FAILED_LOGS {
        let path = join_root(root, rel_path);
        match parse_log(root, &path)? {
            None => {
                failed_from_logs.push(J::obj(vec![
                    ("n", J::int(n)),
                    ("cap", J::str(cap)),
                    ("label", J::str(label)),
                    ("path", J::str(rel(root, &path))),
                    ("present", J::bool(false)),
                ]));
            }
            Some(log) => {
                failed_from_logs.push(J::obj(vec![
                    ("n", J::int(n)),
                    ("cap", J::str(cap)),
                    ("label", J::str(label)),
                    ("path", J::str(rel(root, &path))),
                    ("present", J::bool(true)),
                    ("bytes", J::int(log.bytes)),
                    ("sha256", J::str(log.sha256.clone())),
                    (
                        "cap_line",
                        log.cap_line.clone().map(J::str).unwrap_or(J::Null),
                    ),
                    ("cap_fields", log.cap_fields_json()),
                    (
                        "answer_line_sha",
                        log.answer_line_sha.clone().map(J::str).unwrap_or(J::Null),
                    ),
                    ("markers", J::obj(log.markers.clone())),
                ]));
            }
        }
    }

    let ns: Vec<f64> = width_data.iter().map(|w| w.0 as f64).collect();
    let rss: Vec<f64> = width_data.iter().map(|w| w.1 as f64).collect();
    let bytes_: Vec<f64> = width_data.iter().map(|w| w.2 as f64).collect();
    let lines_: Vec<f64> = width_data.iter().map(|w| w.3 as f64).collect();
    let derived: Vec<f64> = width_data.iter().map(|w| w.4 as f64).collect();
    let cells: Vec<f64> = width_data.iter().map(|w| w.5 as f64).collect();
    let mut ratios = Vec::new();
    for pair in width_data.windows(2) {
        let prev = &pair[0];
        let cur = &pair[1];
        ratios.push(J::obj(vec![
            ("from", J::int(prev.0)),
            ("to", J::int(cur.0)),
            (
                "rss_ratio",
                J::Float(py_round(cur.1 as f64 / prev.1 as f64, 6)),
            ),
            (
                "local_exponent",
                J::Float(py_round(
                    ((cur.1 as f64) / (prev.1 as f64)).ln()
                        / ((cur.0 as f64) / (prev.0 as f64)).ln(),
                    6,
                )),
            ),
            (
                "bytes_ratio",
                J::Float(py_round(cur.2 as f64 / prev.2 as f64, 6)),
            ),
        ]));
    }
    let mut rss_per_term = Vec::new();
    for w in &width_data {
        rss_per_term.push((
            w.0.to_string(),
            J::Float(py_round(w.1 as f64 / w.4 as f64, 6)),
        ));
    }
    let fits = J::obj(vec![
        ("rss_vs_n_widths_4_9", loglog_fit(&ns, &rss)),
        ("rss_vs_n_widths_4_8", loglog_fit(&ns[..5], &rss[..5])),
        ("rss_vs_n_widths_5_9", loglog_fit(&ns[1..], &rss[1..])),
        ("answer_bytes_vs_n_widths_4_9", loglog_fit(&ns, &bytes_)),
        ("tactic_lines_vs_n_widths_4_9", loglog_fit(&ns, &lines_)),
        ("derived_terms_vs_n_widths_4_9", loglog_fit(&ns, &derived)),
        ("product_cells_vs_n_widths_4_9", loglog_fit(&ns, &cells)),
        ("rss_per_derived_term_kb", J::obj(rss_per_term)),
    ]);

    let limits = [
        "Only six widths (n=4..9) exist and each width has a single historical closed run; no repeats, variance, or confidence interval is available.",
        "Peak RSS is cap.sh sampled_group_peak_rss_kb (0.5 s sample) and equals max_process_vmhwm_kb in every stored log; the sample can miss a shorter peak.",
        "Widths 4..8 closed under the recorded 3G cap; width 9 closed only under the recorded 6G cap (its 3G run capped at rc=134, peak 2,879,128 kB), so the width-9 peak is measured under a different cap.",
        "Stored .bench run logs are git-ignored scratch; their paths and digests are recorded, and committed receipts XCII.637/XCII.638 supply the table values and cross-checks.",
        "Width-9 capped runs printed CELL_DERIVED, PINS, LOWS and then aborted before BNDS/TOP_SPLITS/ROUND_DERIVED/TOP_ZEROS/DERIVED_TOTAL/FINAL_HYPS; those fields are absent in the failed-run records.",
        "Historical logs contain no wall-clock timing and no phase-resolved memory profile; constructor generation timing is measured separately (constructor-timing.json) and is host-dependent.",
        "The fitted exponent is empirical over the synthetic constant family C = 2^32 + (2n+1) and widths 4..9 only; it is not a prediction for other widths, moduli, or assembly shapes.",
    ];
    let failed_receipt_json = J::Arr(
        failed_receipt
            .iter()
            .map(|f| {
                J::obj(vec![
                    ("n", J::int(f.n)),
                    ("cap", J::str(f.cap.clone())),
                    ("verdict", J::str(f.verdict.clone())),
                    ("answer_sha256", J::str(f.answer_sha256.clone())),
                    ("peak_rss_kb", J::int(f.peak_rss_kb)),
                    ("rc", J::int(f.rc)),
                    ("source", J::str(f.source.clone())),
                    ("top_zeros", J::int(f.top_zeros)),
                    ("top_zeros_expected", J::int(f.top_zeros_expected)),
                ])
            })
            .collect(),
    );
    Ok(J::obj(vec![
        ("experiment", J::str("XCII.695")),
        ("task", J::str("T11.109.8")),
        (
            "scope",
            J::str("Development-corpus Montgomery multiplication constructor widths 4..9 (no coverage or synthesis claim)."),
        ),
        ("sources", J::Arr(source_records)),
        ("widths", J::Arr(widths)),
        ("failed_runs", J::Arr(failed_from_logs)),
        ("failed_receipt_row", failed_receipt_json),
        ("fits", fits),
        ("consecutive_ratios", J::Arr(ratios)),
        (
            "missing_data_limits",
            J::Arr(limits.iter().map(|s| J::str(*s)).collect()),
        ),
    ]))
}

pub fn render_scaling_md(report: &J) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# XCII.695 — Montgomery proof-construction scaling curve".to_string());
    lines.push(String::new());
    lines.push("Task **T11.109.8**, receipt **XCII.695**.  Deterministic output of".to_string());
    lines.push("the native `experiment_xcii695_scaling` tool from committed receipts,".to_string());
    lines.push(
        "stored run logs and the tracked constructor.  No coverage, synthesis or".to_string(),
    );
    lines.push("official-evaluator claim is made.".to_string());
    lines.push(String::new());
    lines.push("## Per-width measurements and constructor sizes".to_string());
    lines.push(String::new());
    lines.push("| n | verdict | cap | peak RSS (kB) | answer sha256 (12) | answer bytes | tactic lines | p block B | digit B | prod B | pins | rounds | cells | derived terms |".to_string());
    lines.push("|---:|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|".to_string());
    if let Some(widths) = report.get("widths").and_then(J::as_arr) {
        for w in widths {
            let t = w.get("tactic").cloned().unwrap_or(J::Null);
            let b = t.get("blocks").cloned().unwrap_or(J::Null);
            let c = w.get("constructor_counts").cloned().unwrap_or(J::Null);
            let sha = get_str(w, "answer_sha256").unwrap_or("");
            let sha12: String = sha.chars().take(12).collect();
            lines.push(format!(
                "| {} | {} | {} | {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                get_i64(w, "n").unwrap_or(0),
                get_str(w, "verdict").unwrap_or(""),
                get_str(w, "cap").unwrap_or(""),
                comma_i64(get_i64(w, "peak_rss_kb").unwrap_or(0)),
                sha12,
                get_i64(&t, "bytes").unwrap_or(0),
                get_i64(&t, "lines").unwrap_or(0),
                b.get("power_block")
                    .and_then(|v| get_i64(v, "bytes"))
                    .unwrap_or(0),
                b.get("digit_block")
                    .and_then(|v| get_i64(v, "bytes"))
                    .unwrap_or(0),
                b.get("prod_block")
                    .and_then(|v| get_i64(v, "bytes"))
                    .unwrap_or(0),
                get_i64(&c, "pin_terms").unwrap_or(0),
                get_i64(&c, "rounds").unwrap_or(0),
                get_i64(&c, "product_cells").unwrap_or(0),
                get_i64(&c, "derived_total_expected").unwrap_or(0),
            ));
        }
    }
    lines.push(String::new());
    lines.push("Block sizes are the UTF-8 byte lengths of the constructor's generated".to_string());
    lines.push("`power_block(n)`, `digit_block(n)` and `prod_block(n)` strings; the".to_string());
    lines.push("line-count and sha256 details are in `scaling.json`.  `pins` = number".to_string());
    lines.push("of `pin_specs` terms (= n), `rounds` = number of Montgomery reduction".to_string());
    lines.push("rounds (= n), `cells` = n^2 product cells, `derived terms` =".to_string());
    lines.push("2n^2 + 9n - 1 (matches the stored `DERIVED_TOTAL` marker at every".to_string());
    lines.push("closed width).".to_string());
    lines.push(String::new());
    lines.push("## Empirical scaling fits (log-log least squares)".to_string());
    lines.push(String::new());
    lines.push("| series | width range | points | slope (exponent) | R^2 |".to_string());
    lines.push("|---|---|---:|---:|---:|".to_string());
    if let Some(fits) = report.get("fits").and_then(J::as_obj) {
        for (key, fit) in fits {
            if fit.get("slope").is_some() {
                let x_range = fit.get("x_range").and_then(J::as_arr).unwrap_or(&[]);
                lines.push(format!(
                    "| `{key}` | {}..{} | {} | {} | {} |",
                    x_range.get(0).map(|v| v.py_str()).unwrap_or_default(),
                    x_range.get(1).map(|v| v.py_str()).unwrap_or_default(),
                    get_i64(fit, "points").unwrap_or(0),
                    py_fixed(fit.get("slope").and_then(J::as_f64).unwrap_or(0.0), 6),
                    py_fixed(fit.get("r2").and_then(J::as_f64).unwrap_or(0.0), 6),
                ));
            }
        }
    }
    lines.push(String::new());
    lines.push("Consecutive-width ratios and local exponents:".to_string());
    lines.push(String::new());
    lines.push("| step | RSS ratio | local exponent | answer bytes ratio |".to_string());
    lines.push("|---|---:|---:|---:|".to_string());
    if let Some(ratios) = report.get("consecutive_ratios").and_then(J::as_arr) {
        for r in ratios {
            lines.push(format!(
                "| {} -> {} | {} | {} | {} |",
                get_i64(r, "from").unwrap_or(0),
                get_i64(r, "to").unwrap_or(0),
                py_fixed(r.get("rss_ratio").and_then(J::as_f64).unwrap_or(0.0), 6),
                py_fixed(
                    r.get("local_exponent").and_then(J::as_f64).unwrap_or(0.0),
                    6
                ),
                py_fixed(r.get("bytes_ratio").and_then(J::as_f64).unwrap_or(0.0), 6),
            ));
        }
    }
    lines.push(String::new());
    lines.push("Peak RSS per derived term (kB/term):".to_string());
    lines.push(String::new());
    lines.push("| n | RSS kB / derived term |".to_string());
    lines.push("|---:|---:|".to_string());
    if let Some(table) = report
        .get("fits")
        .and_then(|f| f.get("rss_per_derived_term_kb"))
        .and_then(J::as_obj)
    {
        for (n, value) in table {
            lines.push(format!(
                "| {n} | {} |",
                py_fixed(value.as_f64().unwrap_or(0.0), 6)
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Failed width-9 3G runs".to_string());
    lines.push(String::new());
    if let Some(failed) = report.get("failed_runs").and_then(J::as_arr) {
        for fr in failed {
            if get_bool(fr, "present") != Some(true) {
                lines.push(format!(
                    "- n={} cap={} `{}`: missing",
                    get_i64(fr, "n").unwrap_or(0),
                    get_str(fr, "cap").unwrap_or(""),
                    get_str(fr, "path").unwrap_or("")
                ));
                continue;
            }
            let cap_line = fr
                .get("cap_line")
                .map(|v| v.py_str())
                .unwrap_or_else(|| "None".to_string());
            let markers = fr
                .get("markers")
                .cloned()
                .unwrap_or(J::obj(Vec::<(String, J)>::new()))
                .dumps_default(true);
            lines.push(format!(
                "- {}: `{}` (sha256 `{}`, {} B), cap line `{}`, markers `{}`",
                get_str(fr, "label").unwrap_or(""),
                get_str(fr, "path").unwrap_or(""),
                get_str(fr, "sha256").unwrap_or(""),
                get_i64(fr, "bytes").unwrap_or(0),
                cap_line,
                markers
            ));
        }
    }
    lines.push(String::new());
    lines.push("## Constructor generation time".to_string());
    lines.push(String::new());
    lines.push(
        "Sizes above are deterministic.  Wall-clock generation timing is measured".to_string(),
    );
    lines.push("separately because it is host-dependent:".to_string());
    lines.push(String::new());
    lines.push("```sh".to_string());
    lines.push(
        "cargo run --offline --quiet --bin experiment_xcii695_scaling -- --timing".to_string(),
    );
    lines.push("```".to_string());
    lines.push(String::new());
    lines.push("The measured result is written to `constructor-timing.json`.".to_string());
    lines.push(String::new());
    lines.push("## Sources and digests".to_string());
    lines.push(String::new());
    lines.push("| path | role | bytes | sha256 |".to_string());
    lines.push("|---|---|---:|---|".to_string());
    if let Some(sources) = report.get("sources").and_then(J::as_arr) {
        for src in sources {
            if get_bool(src, "present") != Some(true) {
                lines.push(format!(
                    "| `{}` | {} | — | missing |",
                    get_str(src, "path").unwrap_or(""),
                    get_str(src, "role").unwrap_or("")
                ));
            } else {
                lines.push(format!(
                    "| `{}` | {} | {} | `{}` |",
                    get_str(src, "path").unwrap_or(""),
                    get_str(src, "role").unwrap_or(""),
                    get_i64(src, "bytes").unwrap_or(0),
                    get_str(src, "sha256").unwrap_or("")
                ));
            }
        }
    }
    lines.push(String::new());
    lines.push("## Missing-data limits".to_string());
    lines.push(String::new());
    if let Some(limits) = report.get("missing_data_limits").and_then(J::as_arr) {
        for item in limits {
            lines.push(format!("- {}", item.py_str()));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

fn median(samples: &[u64]) -> u64 {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else if sorted.is_empty() {
        0
    } else {
        ((sorted[mid - 1] as u128 + sorted[mid] as u128) / 2) as u64
    }
}

pub fn measure_timing(root: &Path, repeats: usize) -> Result<J, String> {
    let template = read_template(root)?;
    let mut widths: Vec<(String, J)> = Vec::new();
    for n in [4usize, 5, 6, 7, 8, 9] {
        let mut samples: Vec<u64> = Vec::with_capacity(repeats);
        let mut last_text = String::new();
        for _ in 0..repeats {
            let start = Instant::now();
            let text = generate_tactic(root, &template, n, "base")?;
            let elapsed = start.elapsed().as_nanos() as u64;
            samples.push(elapsed);
            last_text = text;
        }
        if last_text.is_empty() {
            return Err("constructor generation returned empty text".to_string());
        }
        let min_ns = *samples.iter().min().unwrap_or(&0);
        let max_ns = *samples.iter().max().unwrap_or(&0);
        let mean = samples.iter().map(|v| *v as f64).sum::<f64>() / samples.len() as f64;
        widths.push((
            n.to_string(),
            J::obj(vec![
                ("min_ns", J::int(min_ns as i64)),
                ("median_ns", J::int(median(&samples) as i64)),
                ("mean_ns", J::Float(py_round(mean, 1))),
                ("max_ns", J::int(max_ns as i64)),
                ("bytes", J::int(last_text.as_bytes().len() as i64)),
            ]),
        ));
    }
    Ok(J::obj(vec![
        ("experiment", J::str("XCII.695")),
        (
            "method",
            J::str("time.perf_counter_ns around generate_tactic(n); timing is host-dependent"),
        ),
        ("repeats_per_width", J::int(repeats as i64)),
        ("widths", J::obj(widths)),
    ]))
}

// ---------------------------------------------------------------------------
// CLI entry points
// ---------------------------------------------------------------------------

fn parse_check_args(argv: &[String]) -> Result<(bool, bool), i32> {
    let mut check = false;
    let mut timing = false;
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: experiment_xcii695_optimisation [-h] [--check]");
                return Err(0);
            }
            "--check" => check = true,
            "--timing" => timing = true,
            other => {
                eprintln!(
                    "experiment_xcii695_optimisation: error: unrecognized arguments: {other}"
                );
                return Err(2);
            }
        }
    }
    Ok((check, timing))
}

pub fn run_optimisation_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let (check, _timing) = match parse_check_args(argv) {
        Ok(value) => value,
        Err(code) => return code,
    };
    let report = match build_optimisation_report(&root) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let json_text = format!("{}\n", report.dumps_pretty(2, true, true));
    let md_text = render_optimisation_md(&report);
    let here = root.join("research/experiments/xcii695");
    let json_out = here.join("optimisation.json");
    let md_out = here.join("optimisation.md");
    if check {
        let mut ok = true;
        if fs::read_to_string(&json_out)
            .map(|t| t != json_text)
            .unwrap_or(true)
        {
            eprintln!("optimisation: OUT OF DATE {}", json_out.display());
            ok = false;
        }
        if fs::read_to_string(&md_out)
            .map(|t| t != md_text)
            .unwrap_or(true)
        {
            eprintln!("optimisation: OUT OF DATE {}", md_out.display());
            ok = false;
        }
        if !ok {
            return 1;
        }
        println!(
            "optimisation: OK {} {}",
            json_out.display(),
            md_out.display()
        );
        return 0;
    }
    if let Err(error) = fs::write(&json_out, json_text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    if let Err(error) = fs::write(&md_out, md_text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    println!(
        "wrote {} ({} bytes)",
        json_out.display(),
        json_text.chars().count()
    );
    println!(
        "wrote {} ({} bytes)",
        md_out.display(),
        md_text.chars().count()
    );
    0
}

pub fn run_scaling_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let mut check = false;
    let mut timing = false;
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: experiment_xcii695_scaling [-h] [--check] [--timing]");
                return 0;
            }
            "--check" => check = true,
            "--timing" => timing = true,
            other => {
                eprintln!("experiment_xcii695_scaling: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let here = root.join("research/experiments/xcii695");
    if timing {
        let result = match measure_timing(&root, 201) {
            Ok(v) => v,
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        };
        let out = here.join("constructor-timing.json");
        let text = format!("{}\n", result.dumps_pretty(2, true, true));
        if let Err(error) = fs::write(&out, text.as_bytes()) {
            eprintln!("{error}");
            return 1;
        }
        println!("wrote {}", out.display());
        if let Some(widths) = result.get("widths").and_then(J::as_obj) {
            for (n, row) in widths {
                println!(
                    "n={n} bytes={} median_ns={} min_ns={} mean_ns={}",
                    get_i64(row, "bytes").unwrap_or(0),
                    get_i64(row, "median_ns").unwrap_or(0),
                    get_i64(row, "min_ns").unwrap_or(0),
                    row.get("mean_ns")
                        .and_then(J::as_f64)
                        .map(py_float_str)
                        .unwrap_or_default()
                );
            }
        }
        return 0;
    }
    let report = match build_scaling_report(&root) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let json_text = format!("{}\n", report.dumps_pretty(2, true, true));
    let md_text = render_scaling_md(&report);
    let json_out = here.join("scaling.json");
    let md_out = here.join("scaling.md");
    if check {
        let mut ok = true;
        if fs::read_to_string(&json_out)
            .map(|t| t != json_text)
            .unwrap_or(true)
        {
            eprintln!("scaling: OUT OF DATE {}", json_out.display());
            ok = false;
        }
        if fs::read_to_string(&md_out)
            .map(|t| t != md_text)
            .unwrap_or(true)
        {
            eprintln!("scaling: OUT OF DATE {}", md_out.display());
            ok = false;
        }
        if !ok {
            return 1;
        }
        println!("scaling: OK {} {}", json_out.display(), md_out.display());
        return 0;
    }
    if let Err(error) = fs::write(&json_out, json_text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    if let Err(error) = fs::write(&md_out, md_text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    println!(
        "wrote {} ({} bytes)",
        json_out.display(),
        json_text.chars().count()
    );
    println!(
        "wrote {} ({} bytes)",
        md_out.display(),
        md_text.chars().count()
    );
    0
}

#[allow(dead_code)]
fn _unused_parse_options() -> ParseOptions {
    ParseOptions::relaxed()
}
