//! Semantic coverage and capability metrics (T11.139.22).
//! **Not on the verdict path.**
//!
//! Deterministic derived report over committed repository files only. Every
//! number is derived from a named committed input (digest in `provenance`) or
//! from a bounded historical evidence file named in the report; missing,
//! renamed, malformed or internally inconsistent inputs fail closed. The
//! report never modifies coverage, admission, sealed evidence or historical
//! receipts, and never opens protected `.bench` proof paths or a network.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::json;
use crate::tools::measurement_util::PValue;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.semantic-coverage-metrics/1";
pub const TASK: &str = "T11.139.22";
pub const DEFAULT_JSON_REL: &str = "research/axis-a/semantic-coverage-metrics.json";
pub const DEFAULT_MD_REL: &str = "research/axis-a/semantic-coverage-metrics.md";
pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const COVERAGE_SUMMARY_REL: &str = "research/axis-a/coverage-summary.json";
pub const CLEAN_PROVENANCE_REL: &str = "research/axis-a/clean-provenance-status.json";
pub const SELF_CONTAINMENT_REL: &str = "research/axis-a/answer-self-containment.json";
pub const MARGINAL_COST_REL: &str = "research/axis-a/marginal-cost.json";
pub const CONSTRUCTION_RECORDS_REL: &str = "research/axis-a/construction-records";
pub const OBSERVATIONS_REL: &str = "research/axis-a/observations";
pub const FWD_MISSING_DOC_REL: &str = "research/receipts/t11_138_mulx_adcx_and_amontsqr.md";
pub const MULX_VERIFY_REL: &str =
    "research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/mulx_coverage_verification.txt";
pub const TOMONT_DUMP_REL: &str =
    "research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/tomont_p256_refusal_dump.txt";
pub const TOMONT_REFUSAL_REL: &str =
    "research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/kernel_tomont_p256.out";
pub const EMIT_LOG_P256_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p256.out";
pub const EMIT_LOG_P256_ALT_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p256_alt.out";
pub const EMIT_LOG_P384_ALT_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p384_alt.out";
pub const EMIT_LOG_P521_ALT_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p521_alt.out";
pub const EMIT_LOG_TOMONT_P256_REL: &str =
    "research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/emit_tomont_p256.out";
pub const CAPTURE_P256_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_outer.out";
pub const CAPTURE_P256_ALT_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_alt_outer.out";
pub const CAPTURE_P384_ALT_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p384_alt_outer.out";
pub const CAPTURE_P521_ALT_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p521_alt_outer.out";
pub const CAPTURE_TOMONT_P256_REL: &str =
    "research/receipts/t11_139_seven_construction_verification_measurements/p256_gate.out";
pub const CAPTURE_TOMONT_P256_ALT_REL: &str =
    "research/receipts/t11_139_seven_construction_verification_measurements/p256_alt_gate.out";
pub const REFUSAL_P384_ALT_REL: &str =
    "research/receipts/t11_139_shld_sbb_mask_measurements/refusal_p384_alt.txt";
pub const REFUSAL_P521_ALT_REL: &str =
    "research/receipts/t11_139_shld_sbb_mask_measurements/refusal_p521_alt.txt";
pub const STAGE_A_P256_REL: &str =
    "research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p256_residual.tsv";
pub const STAGE_A_P256_ALT_REL: &str =
    "research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p256_alt_residual.tsv";
pub const STAGE_A_P384_ALT_REL: &str =
    "research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p384_alt_residual.tsv";
pub const STAGE_A_P521_ALT_REL: &str =
    "research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p521_alt_residual.tsv";
pub const GATE_286_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/finalize/gate_286.tsv";
pub const GATE_279_REL: &str =
    "research/receipts/t11_139_seven_construction_verification_measurements/gate_279.tsv";
pub const TRANSCRIPT_P256_CONSOLE_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_console.out";
pub const TRANSCRIPT_P256_ALT_CONSOLE_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_alt_console.out";
pub const TRANSCRIPT_P384_ALT_CONSOLE_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p384_alt_console.out";
pub const TRANSCRIPT_P521_ALT_CONSOLE_REL: &str =
    "research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p521_alt_console.out";

pub const REQUIRED_INPUTS: &[&str] = &[
    COVERAGE_REL,
    COVERAGE_SUMMARY_REL,
    CLEAN_PROVENANCE_REL,
    SELF_CONTAINMENT_REL,
    MARGINAL_COST_REL,
    EMIT_LOG_P256_REL,
    EMIT_LOG_P256_ALT_REL,
    EMIT_LOG_P384_ALT_REL,
    EMIT_LOG_P521_ALT_REL,
    EMIT_LOG_TOMONT_P256_REL,
    MULX_VERIFY_REL,
    CAPTURE_P256_REL,
    CAPTURE_P256_ALT_REL,
    CAPTURE_P384_ALT_REL,
    CAPTURE_P521_ALT_REL,
    CAPTURE_TOMONT_P256_REL,
    CAPTURE_TOMONT_P256_ALT_REL,
    REFUSAL_P384_ALT_REL,
    REFUSAL_P521_ALT_REL,
    STAGE_A_P256_REL,
    STAGE_A_P256_ALT_REL,
    STAGE_A_P384_ALT_REL,
    STAGE_A_P521_ALT_REL,
    TOMONT_DUMP_REL,
    TOMONT_REFUSAL_REL,
    GATE_286_REL,
    GATE_279_REL,
    TRANSCRIPT_P256_CONSOLE_REL,
    TRANSCRIPT_P256_ALT_CONSOLE_REL,
    TRANSCRIPT_P384_ALT_CONSOLE_REL,
    TRANSCRIPT_P521_ALT_CONSOLE_REL,
    FWD_MISSING_DOC_REL,
];

const EMIT_SPECS: [(&str, &str); 5] = [
    (
        "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT",
        EMIT_LOG_P256_REL,
    ),
    (
        "x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT",
        EMIT_LOG_P256_ALT_REL,
    ),
    (
        "x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT",
        EMIT_LOG_P384_ALT_REL,
    ),
    (
        "x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT",
        EMIT_LOG_P521_ALT_REL,
    ),
    (
        "x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT",
        EMIT_LOG_TOMONT_P256_REL,
    ),
];

const CAPTURE_SPECS: [(&str, &str); 6] = [
    (
        "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT",
        CAPTURE_P256_REL,
    ),
    (
        "x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT",
        CAPTURE_P256_ALT_REL,
    ),
    (
        "x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT",
        CAPTURE_P384_ALT_REL,
    ),
    (
        "x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT",
        CAPTURE_P521_ALT_REL,
    ),
    (
        "x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT",
        CAPTURE_TOMONT_P256_REL,
    ),
    (
        "x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT",
        CAPTURE_TOMONT_P256_ALT_REL,
    ),
];

const STAGE_A_SPECS: [(&str, &str); 4] = [
    (
        "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT",
        STAGE_A_P256_REL,
    ),
    (
        "x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT",
        STAGE_A_P256_ALT_REL,
    ),
    (
        "x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT",
        STAGE_A_P384_ALT_REL,
    ),
    (
        "x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT",
        STAGE_A_P521_ALT_REL,
    ),
];

const TRANSCRIPT_INPUTS: [&str; 14] = [
    TOMONT_DUMP_REL,
    EMIT_LOG_TOMONT_P256_REL,
    TOMONT_REFUSAL_REL,
    TRANSCRIPT_P256_CONSOLE_REL,
    TRANSCRIPT_P256_ALT_CONSOLE_REL,
    TRANSCRIPT_P384_ALT_CONSOLE_REL,
    TRANSCRIPT_P521_ALT_CONSOLE_REL,
    GATE_286_REL,
    REFUSAL_P384_ALT_REL,
    REFUSAL_P521_ALT_REL,
    CAPTURE_TOMONT_P256_REL,
    CAPTURE_TOMONT_P256_ALT_REL,
    GATE_279_REL,
    CAPTURE_P256_REL,
];

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

#[derive(Default)]
struct Provenance {
    entries: BTreeMap<String, ProvenanceEntry>,
}

struct ProvenanceEntry {
    sha256: String,
    bytes: usize,
    roles: BTreeSet<String>,
    files: Option<usize>,
}

impl Provenance {
    fn add(&mut self, path: &str, role: &str, sha: String, bytes: usize) {
        let entry = self
            .entries
            .entry(path.to_string())
            .or_insert_with(|| ProvenanceEntry {
                sha256: sha.clone(),
                bytes,
                roles: BTreeSet::new(),
                files: None,
            });
        if entry.sha256 != sha {
            entry.sha256 = sha;
            entry.bytes = bytes;
        }
        entry.roles.insert(role.to_string());
    }

    fn add_with_files(&mut self, path: &str, role: &str, sha: String, bytes: usize, files: usize) {
        self.entries.insert(
            path.to_string(),
            ProvenanceEntry {
                sha256: sha,
                bytes,
                roles: BTreeSet::from([role.to_string()]),
                files: Some(files),
            },
        );
    }

    fn to_json(&self) -> PValue {
        let mut items = Vec::new();
        for (path, entry) in &self.entries {
            let roles: Vec<&str> = entry.roles.iter().map(String::as_str).collect();
            let mut fields = vec![
                ("path", PValue::str(path.clone())),
                ("sha256", PValue::str(entry.sha256.clone())),
                ("bytes", PValue::int(entry.bytes as i64)),
                ("role", PValue::str(roles.join(","))),
            ];
            if let Some(files) = entry.files {
                fields.push(("files", PValue::int(files as i64)));
            }
            items.push(PValue::obj(fields));
        }
        PValue::Arr(items)
    }
}

fn read_required_bytes(
    root: &Path,
    rel: &str,
    prov: &mut Provenance,
    role: &str,
) -> Result<Vec<u8>, String> {
    let path = root.join(rel);
    let bytes = fs::read(&path).map_err(|error| format!("missing-input: {rel}: {error}"))?;
    prov.add(rel, role, sha256::hex(&bytes), bytes.len());
    Ok(bytes)
}

fn read_required_text(
    root: &Path,
    rel: &str,
    prov: &mut Provenance,
    role: &str,
) -> Result<String, String> {
    let bytes = read_required_bytes(root, rel, prov, role)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn read_required_json(
    root: &Path,
    rel: &str,
    prov: &mut Provenance,
    role: &str,
) -> Result<PValue, String> {
    let bytes = read_required_bytes(root, rel, prov, role)?;
    let doc = json::parse_exact(&bytes).map_err(|error| format!("{rel}: invalid JSON: {error}"))?;
    Ok(PValue::from_json(&doc))
}

fn get_i64(v: &PValue, key: &str, ctx: &str) -> Result<i64, String> {
    v.get(key)
        .and_then(PValue::as_i64)
        .ok_or_else(|| format!("{ctx}: missing integer field {key}"))
}

fn get_str<'a>(v: &'a PValue, key: &str, ctx: &str) -> Result<&'a str, String> {
    v.get_str(key)
        .ok_or_else(|| format!("{ctx}: missing string field {key}"))
}

fn get_arr<'a>(v: &'a PValue, key: &str, ctx: &str) -> Result<&'a [PValue], String> {
    v.get(key)
        .and_then(PValue::as_arr)
        .ok_or_else(|| format!("{ctx}: missing array field {key}"))
}

fn get_obj<'a>(v: &'a PValue, key: &str, ctx: &str) -> Result<&'a PValue, String> {
    v.get(key)
        .filter(|x| x.as_obj().is_some())
        .ok_or_else(|| format!("{ctx}: missing object field {key}"))
}

fn map_i64(map: &BTreeMap<String, i64>) -> PValue {
    PValue::Obj(
        map.iter()
            .map(|(key, value)| (key.clone(), PValue::int(*value)))
            .collect(),
    )
}

fn sorted_i64_map(v: &PValue, ctx: &str) -> Result<BTreeMap<String, i64>, String> {
    let members = v
        .as_obj()
        .ok_or_else(|| format!("{ctx}: expected object"))?;
    let mut out = BTreeMap::new();
    for (key, value) in members {
        let number = value
            .as_i64()
            .ok_or_else(|| format!("{ctx}.{key}: expected integer"))?;
        out.insert(key.clone(), number);
    }
    Ok(out)
}

fn ratio_decimal(num: i128, den: i128, decimals: u32) -> Result<String, String> {
    if den <= 0 {
        return Err(format!("ratio denominator must be positive: {den}"));
    }
    let negative = num < 0;
    let num = num.abs();
    let scale = 10i128
        .checked_pow(decimals)
        .ok_or_else(|| "ratio scale overflow".to_string())?;
    let scaled = num
        .checked_mul(scale)
        .ok_or_else(|| "ratio numerator overflow".to_string())?;
    let quotient = scaled / den;
    let remainder = scaled % den;
    let rounded = if remainder * 2 >= den {
        quotient + 1
    } else {
        quotient
    };
    let whole = rounded / scale;
    let frac = rounded % scale;
    let sign = if negative && rounded != 0 { "-" } else { "" };
    if decimals == 0 {
        return Ok(format!("{sign}{whole}"));
    }
    Ok(format!(
        "{sign}{whole}.{frac:0width$}",
        width = decimals as usize
    ))
}

fn take_digits_after<'a>(text: &'a str, needle: &str) -> Option<&'a str> {
    let start = text.find(needle)? + needle.len();
    let rest = &text[start..];
    let end = rest
        .char_indices()
        .find(|(_, c)| !c.is_ascii_digit())
        .map(|(index, _)| index)
        .unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some(&rest[..end])
    }
}

fn parse_digits_after(text: &str, needle: &str, ctx: &str) -> Result<i64, String> {
    let digits = take_digits_after(text, needle)
        .ok_or_else(|| format!("{ctx}: missing numeric field after {needle:?}"))?;
    digits
        .parse::<i64>()
        .map_err(|error| format!("{ctx}: invalid integer after {needle:?}: {error}"))
}

fn token_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key}=");
    line.split_whitespace()
        .find_map(|token| token.strip_prefix(&prefix))
}

#[derive(Debug)]
struct CoverageRow {
    task: String,
    arch: String,
    op: String,
    family: String,
    status: String,
    solver: String,
    provenance: String,
    construction: String,
}

fn load_coverage(root: &Path, prov: &mut Provenance) -> Result<Vec<CoverageRow>, String> {
    let text = read_required_text(root, COVERAGE_REL, prov, "coverage-ledger")?;
    let dicts = csv::parse_dicts(&text).map_err(|error| format!("{COVERAGE_REL}: {error}"))?;
    let mut rows = Vec::with_capacity(dicts.len());
    for (index, dict) in dicts.iter().enumerate() {
        let field = |name: &str| -> Result<String, String> {
            dict.get(name)
                .cloned()
                .ok_or_else(|| format!("{COVERAGE_REL}: row {} missing column {name}", index + 1))
        };
        rows.push(CoverageRow {
            task: field("task")?,
            arch: field("arch")?,
            op: field("op")?,
            family: field("family")?,
            status: field("status")?,
            solver: field("solver")?,
            provenance: field("provenance")?,
            construction: field("construction")?,
        });
    }
    if rows.is_empty() {
        return Err(format!("{COVERAGE_REL}: no data rows"));
    }
    Ok(rows)
}

#[derive(Debug)]
struct EmitLog {
    task: String,
    last_step_index: i64,
    accumulate_steps: Vec<i64>,
}

fn parse_emit_log(text: &str, rel: &str) -> Result<EmitLog, String> {
    let line = text
        .lines()
        .find(|line| {
            line.starts_with("wrote ")
                && line.contains(" task=")
                && line.contains(" last=")
                && line.contains("accumulate=[")
        })
        .ok_or_else(|| format!("{rel}: no wrote line with task=, last= and accumulate=["))?;
    let task = token_value(line, "task")
        .ok_or_else(|| format!("{rel}: missing task= on wrote line"))?
        .to_string();
    let last_step_index = parse_digits_after(line, "last=", rel)?;
    let open = line
        .find("accumulate=[")
        .ok_or_else(|| format!("{rel}: missing accumulate=["))?
        + "accumulate=[".len();
    let close = line[open..]
        .find(']')
        .ok_or_else(|| format!("{rel}: unterminated accumulate list"))?
        + open;
    let inner = line[open..close].trim();
    let mut accumulate_steps = Vec::new();
    if !inner.is_empty() {
        for item in inner.split(',') {
            let value = item
                .trim()
                .parse::<i64>()
                .map_err(|error| format!("{rel}: invalid accumulate step {item:?}: {error}"))?;
            if value < 0 || value > last_step_index {
                return Err(format!(
                    "{rel}: accumulate step {value} outside 0..={last_step_index}"
                ));
            }
            accumulate_steps.push(value);
        }
    }
    Ok(EmitLog {
        task,
        last_step_index,
        accumulate_steps,
    })
}

#[derive(Debug)]
struct CaptureSummary {
    closed: bool,
    inner_rc: Option<i64>,
    inner_peak_rss_kb: Option<i64>,
    inner_sampled_group_peak_rss_kb: Option<i64>,
    inner_elapsed_s: Option<String>,
}

fn parse_capture_summary(text: &str, rel: &str) -> Result<CaptureSummary, String> {
    let closed = text.contains("===CLOSED===");
    let tail = match text.rfind("===CLOSED===") {
        Some(index) => &text[index..],
        None => text,
    };
    let cap_line = tail
        .lines()
        .find(|line| line.trim_start().starts_with("cap.sh: group="))
        .or_else(|| {
            text.lines()
                .rev()
                .find(|line| line.trim_start().starts_with("cap.sh: group="))
        })
        .ok_or_else(|| format!("{rel}: no cap.sh group summary line"))?;
    let parse_optional_i64 = |key: &str| -> Result<Option<i64>, String> {
        match token_value(cap_line, key) {
            Some(value) => value
                .parse::<i64>()
                .map(Some)
                .map_err(|error| format!("{rel}: invalid {key} value {value:?}: {error}")),
            None => Ok(None),
        }
    };
    let inner_rc = parse_optional_i64("rc")?;
    let inner_peak_rss_kb = parse_optional_i64("max_process_vmhwm_kb")?;
    let inner_sampled_group_peak_rss_kb = parse_optional_i64("sampled_group_peak_rss_kb")?;
    let inner_elapsed_s = token_value(cap_line, "elapsed_s").map(str::to_string);
    Ok(CaptureSummary {
        closed,
        inner_rc,
        inner_peak_rss_kb,
        inner_sampled_group_peak_rss_kb,
        inner_elapsed_s,
    })
}

fn parse_refusal_counts(text: &str, rel: &str) -> Result<(i64, i64), String> {
    let count = parse_digits_after(text, "count=", rel)?;
    let rows = parse_digits_after(text, "rows=", rel)?;
    Ok((count, rows))
}

fn count_nonempty_lines(text: &str) -> usize {
    text.lines().filter(|line| !line.trim().is_empty()).count()
}

fn parse_dump_header(text: &str, rel: &str) -> Result<BTreeMap<String, i64>, String> {
    let line = text
        .lines()
        .next()
        .ok_or_else(|| format!("{rel}: empty dump"))?;
    let mut map = BTreeMap::new();
    for token in line.split_whitespace() {
        if let Some((key, value)) = token.split_once('=') {
            if let Ok(number) = value.parse::<i64>() {
                map.insert(key.to_string(), number);
            }
        }
    }
    for key in ["n_atoms", "n_rows", "n_bounds", "bad", "split", "forced"] {
        if !map.contains_key(key) {
            return Err(format!("{rel}: dump header missing {key}="));
        }
    }
    Ok(map)
}

fn parse_mulx_verification(text: &str, rel: &str) -> Result<BTreeMap<String, i64>, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            if let Ok(number) = value.trim().parse::<i64>() {
                out.insert(key.to_string(), number);
            }
        }
    }
    for key in [
        "mulx_steps_total",
        "accumulate_steps_total",
        "missing_mulx_count",
    ] {
        if !out.contains_key(key) {
            return Err(format!("{rel}: missing {key}="));
        }
    }
    Ok(out)
}

#[derive(Debug)]
struct ObservationInfo {
    task: String,
    path: String,
    verdict_status: String,
    nhyps: Option<i64>,
    nfrees: Option<i64>,
    axiom_mask_ids: Option<Vec<i64>>,
    peak_rss_kb: Option<i64>,
    peak_source: Option<String>,
}

fn load_observations(
    root: &Path,
    prov: &mut Provenance,
) -> Result<(Vec<ObservationInfo>, String, usize), String> {
    let dir = root.join(OBSERVATIONS_REL);
    let entries = fs::read_dir(&dir)
        .map_err(|error| format!("missing-input: {OBSERVATIONS_REL}: {error}"))?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    let mut observations = Vec::new();
    let mut digest_input = String::new();
    let mut total_bytes = 0usize;
    for dir in dirs {
        let path = dir.join("observation.json");
        if !path.is_file() {
            continue;
        }
        let rel = format!(
            "{OBSERVATIONS_REL}/{}/observation.json",
            dir.file_name().and_then(|name| name.to_str()).unwrap_or("")
        );
        let bytes = fs::read(&path).map_err(|error| format!("missing-input: {rel}: {error}"))?;
        let file_sha = sha256::hex(&bytes);
        total_bytes += bytes.len();
        digest_input.push_str(&format!("{rel}\t{file_sha}\n"));
        let doc =
            json::parse_exact(&bytes).map_err(|error| format!("{rel}: invalid JSON: {error}"))?;
        let value = PValue::from_json(&doc);
        let task = value
            .get_str("task")
            .or_else(|| value.get("observation").and_then(|obs| obs.get_str("task")))
            .ok_or_else(|| format!("{rel}: missing task"))?
            .to_string();
        let verdict = value
            .get("verdict")
            .ok_or_else(|| format!("{rel}: missing verdict"))?;
        let verdict_status = verdict
            .get_str("status")
            .ok_or_else(|| format!("{rel}: missing verdict.status"))?
            .to_string();
        let nhyps = verdict.get("nhyps").and_then(PValue::as_i64);
        let nfrees = verdict.get("nfrees").and_then(PValue::as_i64);
        let axiom_mask_ids = verdict
            .get("axiom_mask_ids")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(PValue::as_i64)
                    .collect::<Vec<i64>>()
            });
        let resource = value.get("resource");
        let mut peak_rss_kb = None;
        let mut peak_source = None;
        if let Some(resource) = resource {
            if let Some(peak) = resource.get("peak") {
                if let Some(value) = peak.get("max_process_vmhwm_kb").and_then(PValue::as_i64) {
                    peak_rss_kb = Some(value);
                    peak_source = Some("resource.peak.max_process_vmhwm_kb".to_string());
                }
            }
            if peak_rss_kb.is_none() {
                if let Some(lines) = resource.get("peak_lines").and_then(PValue::as_arr) {
                    let best = lines
                        .iter()
                        .filter_map(|line| {
                            line.get("max_process_vmhwm_kb").and_then(PValue::as_i64)
                        })
                        .max();
                    if let Some(value) = best {
                        peak_rss_kb = Some(value);
                        peak_source = Some("resource.peak_lines.max_process_vmhwm_kb".to_string());
                    }
                }
            }
        }
        observations.push(ObservationInfo {
            task,
            path: rel,
            verdict_status,
            nhyps,
            nfrees,
            axiom_mask_ids,
            peak_rss_kb,
            peak_source,
        });
    }
    if observations.is_empty() {
        return Err(format!(
            "missing-input: {OBSERVATIONS_REL} has no */observation.json files"
        ));
    }
    let combined_sha = sha256::hex(digest_input.as_bytes());
    prov.add_with_files(
        "research/axis-a/observations/*/observation.json",
        "bound-observation-verdicts",
        combined_sha.clone(),
        total_bytes,
        observations.len(),
    );
    Ok((observations, combined_sha, total_bytes))
}

fn load_construction_records(
    root: &Path,
    prov: &mut Provenance,
) -> Result<Vec<(String, PValue)>, String> {
    let dir = root.join(CONSTRUCTION_RECORDS_REL);
    let entries = fs::read_dir(&dir)
        .map_err(|error| format!("missing-input: {CONSTRUCTION_RECORDS_REL}: {error}"))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .collect();
    paths.sort();
    let mut records = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        if !name.ends_with(".construction.json") {
            continue;
        }
        let rel = format!("{CONSTRUCTION_RECORDS_REL}/{name}");
        let bytes = fs::read(&path).map_err(|error| format!("missing-input: {rel}: {error}"))?;
        prov.add(
            &rel,
            "construction-record",
            sha256::hex(&bytes),
            bytes.len(),
        );
        let doc =
            json::parse_exact(&bytes).map_err(|error| format!("{rel}: invalid JSON: {error}"))?;
        records.push((rel, PValue::from_json(&doc)));
    }
    if records.is_empty() {
        return Err(format!(
            "missing-input: {CONSTRUCTION_RECORDS_REL} has no *.construction.json records"
        ));
    }
    Ok(records)
}

pub fn build_report(root: &Path) -> Result<PValue, String> {
    let mut prov = Provenance::default();

    // Core committed ledgers.
    let coverage_rows = load_coverage(root, &mut prov)?;
    let coverage_total = coverage_rows.len() as i64;
    let mut status_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut accepted_by_arch: BTreeMap<String, i64> = BTreeMap::new();
    let mut accepted_by_kind: BTreeMap<String, i64> = BTreeMap::new();
    let mut accepted_by_solver: BTreeMap<String, i64> = BTreeMap::new();
    let mut accepted_by_provenance: BTreeMap<String, i64> = BTreeMap::new();
    let mut accepted_rows: BTreeMap<String, &CoverageRow> = BTreeMap::new();
    for row in &coverage_rows {
        *status_counts.entry(row.status.clone()).or_insert(0) += 1;
        if row.status == "official_accepted" {
            if accepted_rows.insert(row.task.clone(), row).is_some() {
                return Err(format!(
                    "{COVERAGE_REL}: duplicate accepted task {}",
                    row.task
                ));
            }
            *accepted_by_arch.entry(row.arch.clone()).or_insert(0) += 1;
            let kind = row.construction.split(':').next().unwrap_or("").to_string();
            *accepted_by_kind.entry(kind).or_insert(0) += 1;
            *accepted_by_solver.entry(row.solver.clone()).or_insert(0) += 1;
            *accepted_by_provenance
                .entry(row.provenance.clone())
                .or_insert(0) += 1;
        }
    }
    let accepted = accepted_rows.len() as i64;
    let status_count = |name: &str| -> i64 { *status_counts.get(name).unwrap_or(&0) };
    let official_accepted = status_count("official_accepted");
    let official_failure = status_count("official_failure");
    let superseded = status_count("superseded");
    let unsupported = status_count("unsupported");

    // coverage-summary.json cross-check.
    let coverage_summary =
        read_required_json(root, COVERAGE_SUMMARY_REL, &mut prov, "coverage-summary")?;
    let ctx = COVERAGE_SUMMARY_REL;
    if get_i64(&coverage_summary, "total", ctx)? != coverage_total {
        return Err(format!(
            "{COVERAGE_SUMMARY_REL}: total disagrees with coverage.csv"
        ));
    }
    if get_i64(&coverage_summary, "official_accepted", ctx)? != official_accepted
        || get_i64(&coverage_summary, "unsupported", ctx)? != unsupported
        || get_i64(&coverage_summary, "official_failure", ctx)? != official_failure
        || get_i64(&coverage_summary, "superseded", ctx)? != superseded
    {
        return Err(format!(
            "{COVERAGE_SUMMARY_REL}: status counts disagree with coverage.csv"
        ));
    }
    let summary_arch = get_obj(&coverage_summary, "by_arch", ctx)?;
    for (arch, count) in &accepted_by_arch {
        let summary_accepted = summary_arch
            .get(arch)
            .ok_or_else(|| format!("{COVERAGE_SUMMARY_REL}: missing by_arch.{arch}"))?;
        if get_i64(
            summary_accepted,
            "accepted",
            &format!("{ctx}.by_arch.{arch}"),
        )? != *count
        {
            return Err(format!(
                "{COVERAGE_SUMMARY_REL}: by_arch.{arch}.accepted disagrees with coverage.csv"
            ));
        }
    }
    let summary_construction = sorted_i64_map(
        get_obj(&coverage_summary, "construction", ctx)?,
        &format!("{ctx}.construction"),
    )?;
    if summary_construction != accepted_by_kind {
        return Err(format!(
            "{COVERAGE_SUMMARY_REL}: construction counts disagree with coverage.csv"
        ));
    }
    let summary_provenance = sorted_i64_map(
        get_obj(&coverage_summary, "provenance", ctx)?,
        &format!("{ctx}.provenance"),
    )?;
    if summary_provenance != accepted_by_provenance {
        return Err(format!(
            "{COVERAGE_SUMMARY_REL}: provenance counts disagree with coverage.csv"
        ));
    }

    // Clean-provenance and self-containment cross-checks.
    let clean_provenance = read_required_json(
        root,
        CLEAN_PROVENANCE_REL,
        &mut prov,
        "clean-provenance-status",
    )?;
    let clean_counts = get_obj(&clean_provenance, "counts", CLEAN_PROVENANCE_REL)?;
    let strict_self_contained = get_i64(
        clean_counts,
        "strict_self_contained_accepted",
        &format!("{CLEAN_PROVENANCE_REL}.counts"),
    )?;
    let strict_pending_repair = get_i64(
        clean_counts,
        "strict_pending_repair",
        &format!("{CLEAN_PROVENANCE_REL}.counts"),
    )?;
    if get_i64(
        clean_counts,
        "official_accepted_rows",
        &format!("{CLEAN_PROVENANCE_REL}.counts"),
    )? != official_accepted
    {
        return Err(format!(
            "{CLEAN_PROVENANCE_REL}: official_accepted_rows disagrees with coverage.csv"
        ));
    }
    if strict_self_contained + strict_pending_repair != official_accepted {
        return Err(format!(
            "{CLEAN_PROVENANCE_REL}: strict_self_contained + strict_pending_repair != official_accepted"
        ));
    }

    let self_containment = read_required_json(
        root,
        SELF_CONTAINMENT_REL,
        &mut prov,
        "answer-self-containment",
    )?;
    let self_summary = get_obj(&self_containment, "summary", SELF_CONTAINMENT_REL)?;
    let self_accepted = get_i64(
        self_summary,
        "accepted_rows",
        &format!("{SELF_CONTAINMENT_REL}.summary"),
    )?;
    let self_contained_rows = get_i64(
        self_summary,
        "self_contained_rows",
        &format!("{SELF_CONTAINMENT_REL}.summary"),
    )?;
    let self_unbound_rows = get_i64(
        self_summary,
        "unbound_rows",
        &format!("{SELF_CONTAINMENT_REL}.summary"),
    )?;
    if self_accepted != official_accepted
        || self_contained_rows != strict_self_contained
        || self_unbound_rows != strict_pending_repair
    {
        return Err(format!(
            "{SELF_CONTAINMENT_REL}: summary disagrees with clean-provenance-status and coverage.csv"
        ));
    }
    let self_rows = get_arr(&self_containment, "rows", SELF_CONTAINMENT_REL)?;
    let mut self_contained_tasks = BTreeSet::new();
    let mut self_unbound_tasks = BTreeSet::new();
    if self_rows.len() as i64 != official_accepted {
        return Err(format!(
            "{SELF_CONTAINMENT_REL}: rows length {} disagrees with official_accepted {official_accepted}",
            self_rows.len()
        ));
    }
    for row in self_rows {
        let task = get_str(row, "task", &format!("{SELF_CONTAINMENT_REL}.rows"))?;
        let status = get_str(row, "status", &format!("{SELF_CONTAINMENT_REL}.rows"))?;
        if !accepted_rows.contains_key(task) {
            return Err(format!(
                "{SELF_CONTAINMENT_REL}: row task {task} is not official_accepted in coverage.csv"
            ));
        }
        match status {
            "self_contained" => {
                self_contained_tasks.insert(task.to_string());
            }
            "unbound" => {
                self_unbound_tasks.insert(task.to_string());
            }
            other => {
                return Err(format!(
                    "{SELF_CONTAINMENT_REL}: unknown row status {other:?} for {task}"
                ));
            }
        }
    }
    if self_contained_tasks.len() as i64 != strict_self_contained
        || self_unbound_tasks.len() as i64 != strict_pending_repair
    {
        return Err(format!(
            "{SELF_CONTAINMENT_REL}: row status counts disagree with summary"
        ));
    }

    // Marginal-cost accepted rows and aggregate.
    let marginal_cost = read_required_json(root, MARGINAL_COST_REL, &mut prov, "marginal-cost")?;
    let marginal_accepted = get_arr(&marginal_cost, "accepted_rows", MARGINAL_COST_REL)?;
    if marginal_accepted.len() as i64 != official_accepted {
        return Err(format!(
            "{MARGINAL_COST_REL}: accepted_rows length {} disagrees with coverage accepted {official_accepted}",
            marginal_accepted.len()
        ));
    }
    let mut marginal_by_task: BTreeMap<String, &PValue> = BTreeMap::new();
    for row in marginal_accepted {
        let task = get_str(row, "task", &format!("{MARGINAL_COST_REL}.accepted_rows"))?;
        if !accepted_rows.contains_key(task) {
            return Err(format!(
                "{MARGINAL_COST_REL}: accepted row {task} is not accepted in coverage.csv"
            ));
        }
        if marginal_by_task.insert(task.to_string(), row).is_some() {
            return Err(format!(
                "{MARGINAL_COST_REL}: duplicate accepted row {task}"
            ));
        }
    }
    let marginal_summary = get_obj(&marginal_cost, "current_summary", MARGINAL_COST_REL)?;
    if get_i64(
        marginal_summary,
        "accepted",
        &format!("{MARGINAL_COST_REL}.current_summary"),
    )? != official_accepted
    {
        return Err(format!(
            "{MARGINAL_COST_REL}: current_summary.accepted disagrees with coverage.csv"
        ));
    }
    let mc_kind = sorted_i64_map(
        get_obj(
            marginal_summary,
            "accepted_by_construction_kind",
            &format!("{MARGINAL_COST_REL}.current_summary"),
        )?,
        &format!("{MARGINAL_COST_REL}.current_summary.accepted_by_construction_kind"),
    )?;
    if mc_kind != accepted_by_kind {
        return Err(format!(
            "{MARGINAL_COST_REL}: construction-kind counts disagree with coverage.csv"
        ));
    }
    let mc_solver = sorted_i64_map(
        get_obj(
            marginal_summary,
            "accepted_by_solver",
            &format!("{MARGINAL_COST_REL}.current_summary"),
        )?,
        &format!("{MARGINAL_COST_REL}.current_summary.accepted_by_solver"),
    )?;
    if mc_solver != accepted_by_solver {
        return Err(format!(
            "{MARGINAL_COST_REL}: solver counts disagree with coverage.csv"
        ));
    }
    let mc_provenance = sorted_i64_map(
        get_obj(
            marginal_summary,
            "accepted_by_provenance",
            &format!("{MARGINAL_COST_REL}.current_summary"),
        )?,
        &format!("{MARGINAL_COST_REL}.current_summary.accepted_by_provenance"),
    )?;
    if mc_provenance != accepted_by_provenance {
        return Err(format!(
            "{MARGINAL_COST_REL}: provenance counts disagree with coverage.csv"
        ));
    }

    // Boundary observations (253 strict self-contained rows).
    let (observations, observation_set_sha, _observation_bytes) =
        load_observations(root, &mut prov)?;
    if observations.len() as i64 != strict_self_contained {
        return Err(format!(
            "{OBSERVATIONS_REL}: observation file count {} disagrees with strict_self_contained_accepted {strict_self_contained}",
            observations.len()
        ));
    }
    let mut observation_by_task: BTreeMap<String, &ObservationInfo> = BTreeMap::new();
    let mut observation_status_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut hyp_zero = 0i64;
    let mut frees_zero = 0i64;
    let mut mask_123 = 0i64;
    let mut peak_count = 0i64;
    let mut peak_sum = 0i64;
    let mut peak_max = 0i64;
    for obs in &observations {
        if observation_by_task.insert(obs.task.clone(), obs).is_some() {
            return Err(format!(
                "{OBSERVATIONS_REL}: duplicate observation task {}",
                obs.task
            ));
        }
        if !accepted_rows.contains_key(&obs.task) {
            return Err(format!(
                "{OBSERVATIONS_REL}: observation task {} is not accepted in coverage.csv",
                obs.task
            ));
        }
        *observation_status_counts
            .entry(obs.verdict_status.clone())
            .or_insert(0) += 1;
        if obs.verdict_status != "checked" {
            return Err(format!(
                "{OBSERVATIONS_REL}: task {} verdict.status is {:?}, not checked",
                obs.task, obs.verdict_status
            ));
        }
        if obs.nhyps == Some(0) {
            hyp_zero += 1;
        }
        if obs.nfrees == Some(0) {
            frees_zero += 1;
        }
        if obs.axiom_mask_ids.as_deref() == Some(&[1, 2, 3][..]) {
            mask_123 += 1;
        }
        if let Some(peak) = obs.peak_rss_kb {
            peak_count += 1;
            peak_sum += peak;
            if peak > peak_max {
                peak_max = peak;
            }
        }
    }
    if observation_by_task.len() != self_contained_tasks.len()
        || !observation_by_task
            .keys()
            .all(|task| self_contained_tasks.contains(task))
    {
        return Err(format!(
            "{OBSERVATIONS_REL}: observation task set disagrees with self-containment self_contained rows"
        ));
    }
    if hyp_zero != observations.len() as i64
        || frees_zero != observations.len() as i64
        || mask_123 != observations.len() as i64
    {
        return Err(format!(
            "{OBSERVATIONS_REL}: not all bound observations record nhyps=0 nfrees=0 axiom_mask_ids=[1,2,3]"
        ));
    }

    // Construction records (14 authenticated records).
    let construction_records = load_construction_records(root, &mut prov)?;
    let marginal_record_count = get_i64(
        marginal_summary,
        "accepted_rows_with_construction_record",
        &format!("{MARGINAL_COST_REL}.current_summary"),
    )?;
    if construction_records.len() as i64 != marginal_record_count {
        return Err(format!(
            "{CONSTRUCTION_RECORDS_REL}: record count {} disagrees with marginal-cost accepted_rows_with_construction_record {marginal_record_count}",
            construction_records.len()
        ));
    }
    let marginal_construction_records =
        get_obj(&marginal_cost, "construction_records", MARGINAL_COST_REL)?;
    let marginal_record_summary = get_obj(
        marginal_construction_records,
        "summary",
        &format!("{MARGINAL_COST_REL}.construction_records"),
    )?;
    if get_i64(
        marginal_record_summary,
        "record_count",
        &format!("{MARGINAL_COST_REL}.construction_records.summary"),
    )? != construction_records.len() as i64
    {
        return Err(format!(
            "{MARGINAL_COST_REL}: construction_records.summary.record_count disagrees with construction records"
        ));
    }
    let mut record_methods: BTreeMap<String, i64> = BTreeMap::new();
    let mut emitter_reproduces_true = 0i64;
    let mut independently_false = 0i64;
    let mut hand_choice_sum = 0i64;
    let mut routine_specific_sum = 0i64;
    let mut still_hand_sum = 0i64;
    let mut sealed_status_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut sealed_hyp_zero = 0i64;
    let mut sealed_frees_zero = 0i64;
    let mut sealed_mask_123 = 0i64;
    let mut exposure_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut records_json = Vec::new();
    for (rel, doc) in &construction_records {
        let ctx = rel.as_str();
        let task = get_str(doc, "task", ctx)?;
        let method = get_str(doc, "method", ctx)?;
        let emitter_reproduces = doc.get_bool("emitter_reproduces").unwrap_or(false);
        let independently = doc.get_bool("independently_constructed").unwrap_or(false);
        let hand_choices = get_obj(doc, "hand_choices", ctx)?;
        let hand_count = get_i64(hand_choices, "count", &format!("{ctx}.hand_choices"))?;
        let routine_specific = hand_choices
            .get("routine_specific_hand_authored_texts")
            .and_then(PValue::as_i64)
            .unwrap_or(0);
        let still_hand = hand_choices
            .get("still_hand_supplied")
            .and_then(PValue::as_i64)
            .unwrap_or(0);
        let sealed = get_obj(doc, "sealed_verdict", ctx)?;
        let sealed_status = get_str(sealed, "status", &format!("{ctx}.sealed_verdict"))?;
        let sealed_hyp = sealed.get("hyp").and_then(PValue::as_i64);
        let sealed_frees = sealed.get("frees").and_then(PValue::as_i64);
        let sealed_mask: Vec<i64> = sealed
            .get("axiom_mask")
            .and_then(PValue::as_arr)
            .map(|items| items.iter().filter_map(PValue::as_i64).collect())
            .unwrap_or_default();
        if !accepted_rows.contains_key(task) {
            return Err(format!(
                "{rel}: task {task} is not accepted in coverage.csv"
            ));
        }
        *record_methods.entry(method.to_string()).or_insert(0) += 1;
        if emitter_reproduces {
            emitter_reproduces_true += 1;
        }
        if !independently {
            independently_false += 1;
        }
        hand_choice_sum += hand_count;
        routine_specific_sum += routine_specific;
        still_hand_sum += still_hand;
        *sealed_status_counts
            .entry(sealed_status.to_string())
            .or_insert(0) += 1;
        if sealed_hyp == Some(0) {
            sealed_hyp_zero += 1;
        }
        if sealed_frees == Some(0) {
            sealed_frees_zero += 1;
        }
        if sealed_mask == [1, 2, 3] {
            sealed_mask_123 += 1;
        }
        let marginal_row = marginal_by_task.get(task).ok_or_else(|| {
            format!("{rel}: task {task} missing from marginal-cost accepted_rows")
        })?;
        if marginal_row.get_bool("construction_record_present") != Some(true) {
            return Err(format!(
                "{rel}: marginal-cost accepted row {task} does not set construction_record_present=true"
            ));
        }
        let exposure = marginal_row
            .get_str("exposure_class")
            .unwrap_or("not-recorded")
            .to_string();
        *exposure_counts.entry(exposure.clone()).or_insert(0) += 1;
        records_json.push(PValue::obj(vec![
            ("task", PValue::str(task)),
            ("method", PValue::str(method)),
            ("emitter_reproduces", PValue::Bool(emitter_reproduces)),
            ("independently_constructed", PValue::Bool(independently)),
            ("hand_choice_count", PValue::int(hand_count)),
            (
                "routine_specific_hand_authored_texts",
                PValue::int(routine_specific),
            ),
            ("still_hand_supplied", PValue::int(still_hand)),
            ("sealed_verdict_status", PValue::str(sealed_status)),
            (
                "sealed_verdict_hyp",
                sealed_hyp.map(PValue::int).unwrap_or(PValue::Null),
            ),
            (
                "sealed_verdict_frees",
                sealed_frees.map(PValue::int).unwrap_or(PValue::Null),
            ),
            (
                "sealed_verdict_axiom_mask",
                PValue::Arr(sealed_mask.into_iter().map(PValue::int).collect()),
            ),
            ("exposure_class", PValue::str(exposure)),
            ("source_path", PValue::str(rel.clone())),
        ]));
    }
    records_json.sort_by(|a, b| a.get_str("task").cmp(&b.get_str("task")));
    if record_methods
        != sorted_i64_map(
            get_obj(
                marginal_record_summary,
                "methods",
                &format!("{MARGINAL_COST_REL}.construction_records.summary"),
            )?,
            &format!("{MARGINAL_COST_REL}.construction_records.summary.methods"),
        )?
    {
        return Err(format!(
            "{MARGINAL_COST_REL}: construction record methods disagree with construction records"
        ));
    }

    // Semantic coverage: bounded instructions -> relationships emit logs.
    let mut emit_measurements = Vec::new();
    let mut emit_span_sum = 0i64;
    let mut emit_accumulate_sum = 0i64;
    for (expected_task, rel) in EMIT_SPECS {
        let text = read_required_text(root, rel, &mut prov, "emit-log")?;
        let parsed = parse_emit_log(&text, rel)?;
        if parsed.task != expected_task {
            return Err(format!(
                "{rel}: emit log task {} does not match expected {expected_task}",
                parsed.task
            ));
        }
        let span_positions = parsed.last_step_index + 1;
        let accumulate_steps = parsed.accumulate_steps.len() as i64;
        if accumulate_steps > span_positions {
            return Err(format!(
                "{rel}: accumulate step count {accumulate_steps} exceeds span positions {span_positions}"
            ));
        }
        let fraction = ratio_decimal(accumulate_steps as i128, span_positions as i128, 6)?;
        let max_accumulate_index = parsed
            .accumulate_steps
            .iter()
            .copied()
            .max()
            .map(PValue::int);
        emit_span_sum += span_positions;
        emit_accumulate_sum += accumulate_steps;
        emit_measurements.push(PValue::obj(vec![
            ("task", PValue::str(expected_task)),
            ("source_path", PValue::str(rel)),
            ("last_step_index", PValue::int(parsed.last_step_index)),
            ("span_positions", PValue::int(span_positions)),
            ("accumulate_steps", PValue::int(accumulate_steps)),
            ("accumulate_fraction", PValue::str(fraction)),
            (
                "max_accumulate_index",
                max_accumulate_index.unwrap_or(PValue::Null),
            ),
        ]));
    }
    let emit_fraction_total = ratio_decimal(emit_accumulate_sum as i128, emit_span_sum as i128, 6)?;

    let mulx_text = read_required_text(
        root,
        MULX_VERIFY_REL,
        &mut prov,
        "mulx-coverage-verification",
    )?;
    let mulx_verification = parse_mulx_verification(&mulx_text, MULX_VERIFY_REL)?;

    // FWD_MISSING_EQUATION evidence scan.
    const FWD_TOKEN: &str = "FWD_MISSING_EQUATION";
    let mut transcript_occurrences = 0i64;
    let mut transcript_files_with_token = 0i64;
    let mut transcript_details = Vec::new();
    for rel in TRANSCRIPT_INPUTS {
        let text = read_required_text(root, rel, &mut prov, "evidence-transcript")?;
        let occurrences = text.matches(FWD_TOKEN).count() as i64;
        if occurrences > 0 {
            transcript_files_with_token += 1;
            transcript_occurrences += occurrences;
            transcript_details.push(PValue::obj(vec![
                ("path", PValue::str(rel)),
                ("occurrences", PValue::int(occurrences)),
            ]));
        }
    }
    let doc_text = read_required_text(root, FWD_MISSING_DOC_REL, &mut prov, "fwd-missing-doc")?;
    let doc_occurrences = doc_text.matches(FWD_TOKEN).count() as i64;

    // Latest capture outcomes and historical residual independent atoms.
    let mut residual_latest = Vec::new();
    let mut latest_closed = 0i64;
    let mut latest_residual_sum = 0i64;
    let mut capture_measurements = Vec::new();
    for (task, rel) in CAPTURE_SPECS {
        let text = read_required_text(root, rel, &mut prov, "latest-capture-log")?;
        let capture = parse_capture_summary(&text, rel)?;
        let status = if capture.closed {
            "closed"
        } else {
            "not_closed"
        };
        if capture.closed {
            latest_closed += 1;
        }
        let residual_atoms = if capture.closed { Some(0i64) } else { None };
        if let Some(value) = residual_atoms {
            latest_residual_sum += value;
        }
        let entry = PValue::obj(vec![
            ("task", PValue::str(task)),
            ("status", PValue::str(status)),
            (
                "residual_independent_atoms",
                residual_atoms.map(PValue::int).unwrap_or(PValue::Null),
            ),
            ("source_path", PValue::str(rel)),
            (
                "inner_rc",
                capture.inner_rc.map(PValue::int).unwrap_or(PValue::Null),
            ),
            (
                "inner_peak_rss_kb",
                capture
                    .inner_peak_rss_kb
                    .map(PValue::int)
                    .unwrap_or(PValue::Null),
            ),
            (
                "inner_sampled_group_peak_rss_kb",
                capture
                    .inner_sampled_group_peak_rss_kb
                    .map(PValue::int)
                    .unwrap_or(PValue::Null),
            ),
            (
                "inner_elapsed_s",
                capture
                    .inner_elapsed_s
                    .clone()
                    .map(PValue::str)
                    .unwrap_or(PValue::Null),
            ),
        ]);
        residual_latest.push(entry.clone());
        capture_measurements.push(entry);
    }

    let mut residual_history = Vec::new();
    for (task, rel) in [
        (
            "x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT",
            REFUSAL_P384_ALT_REL,
        ),
        (
            "x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT",
            REFUSAL_P521_ALT_REL,
        ),
    ] {
        let text = read_required_text(root, rel, &mut prov, "quotient-refusal-line")?;
        let (count, rows) = parse_refusal_counts(&text, rel)?;
        residual_history.push(PValue::obj(vec![
            ("task", PValue::str(task)),
            ("source_kind", PValue::str("quotient_atom_refusal_line")),
            ("source_path", PValue::str(rel)),
            ("residual_independent_atoms", PValue::int(count)),
            ("rows", PValue::int(rows)),
        ]));
    }
    for (task, rel) in STAGE_A_SPECS {
        let text = read_required_text(root, rel, &mut prov, "stage-a-residual-system")?;
        let atoms = count_nonempty_lines(&text) as i64;
        if atoms <= 0 {
            return Err(format!("{rel}: residual system has no atoms"));
        }
        residual_history.push(PValue::obj(vec![
            ("task", PValue::str(task)),
            ("source_kind", PValue::str("stage_a_residual_system_tsv")),
            ("source_path", PValue::str(rel)),
            ("residual_independent_atoms", PValue::int(atoms)),
        ]));
    }
    let dump_text = read_required_text(root, TOMONT_DUMP_REL, &mut prov, "split-refusal-dump")?;
    let dump = parse_dump_header(&dump_text, TOMONT_DUMP_REL)?;
    residual_history.push(PValue::obj(vec![
        (
            "task",
            PValue::str("x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT"),
        ),
        (
            "source_kind",
            PValue::str("split_limit_refusal_dump_header"),
        ),
        ("source_path", PValue::str(TOMONT_DUMP_REL)),
        (
            "residual_independent_atoms",
            PValue::int(*dump.get("split").unwrap_or(&0)),
        ),
        ("bad_atoms", PValue::int(*dump.get("bad").unwrap_or(&0))),
        ("n_atoms", PValue::int(*dump.get("n_atoms").unwrap_or(&0))),
        ("n_rows", PValue::int(*dump.get("n_rows").unwrap_or(&0))),
        ("n_bounds", PValue::int(*dump.get("n_bounds").unwrap_or(&0))),
        ("forced", PValue::int(*dump.get("forced").unwrap_or(&0))),
    ]));
    let refusal_text = read_required_text(
        root,
        TOMONT_REFUSAL_REL,
        &mut prov,
        "split-refusal-transcript",
    )?;
    let split_atoms = parse_digits_after(
        &refusal_text,
        "FWD_SPLIT_LIMIT: refusing to split ",
        TOMONT_REFUSAL_REL,
    )?;
    let split_limit = parse_digits_after(
        &refusal_text,
        " residual binary atoms (limit ",
        TOMONT_REFUSAL_REL,
    )?;
    residual_history.push(PValue::obj(vec![
        (
            "task",
            PValue::str("x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT"),
        ),
        ("source_kind", PValue::str("split_limit_refusal_token")),
        ("source_path", PValue::str(TOMONT_REFUSAL_REL)),
        ("residual_independent_atoms", PValue::int(split_atoms)),
        ("split_limit", PValue::int(split_limit)),
    ]));

    // Computational expenditure per routine.
    let mut per_routine = Vec::new();
    let mut measured_construction_rows = 0i64;
    let mut rows_with_observation_peak = 0i64;
    for (task, coverage_row) in &accepted_rows {
        let marginal = marginal_by_task
            .get(task)
            .ok_or_else(|| format!("{MARGINAL_COST_REL}: accepted row {task} missing"))?;
        let measured = marginal
            .get_bool("construction_receipt_measured")
            .unwrap_or(false);
        if measured {
            measured_construction_rows += 1;
        }
        let elapsed = marginal
            .get("construction_receipt_elapsed_s")
            .and_then(PValue::as_str)
            .map(PValue::str)
            .unwrap_or(PValue::Null);
        let sessions = marginal
            .get("construction_receipt_kernel_sessions")
            .and_then(PValue::as_i64)
            .map(PValue::int)
            .unwrap_or(PValue::Null);
        let receipt = marginal
            .get_str("construction_receipt")
            .map(PValue::str)
            .unwrap_or(PValue::Null);
        let record_present = marginal
            .get_bool("construction_record_present")
            .unwrap_or(false);
        let observation = observation_by_task.get(task);
        let observation_path = observation
            .map(|obs| PValue::str(obs.path.clone()))
            .unwrap_or(PValue::Null);
        let observed_peak = observation
            .and_then(|obs| obs.peak_rss_kb)
            .map(PValue::int)
            .unwrap_or(PValue::Null);
        if observation.and_then(|obs| obs.peak_rss_kb).is_some() {
            rows_with_observation_peak += 1;
        }
        let peak_source = observation
            .and_then(|obs| obs.peak_source.clone())
            .map(PValue::str)
            .unwrap_or(PValue::Null);
        per_routine.push(PValue::obj(vec![
            ("task", PValue::str(task.clone())),
            ("arch", PValue::str(coverage_row.arch.clone())),
            ("op", PValue::str(coverage_row.op.clone())),
            ("family", PValue::str(coverage_row.family.clone())),
            (
                "construction_kind",
                PValue::str(marginal.get_str("construction_kind").unwrap_or("")),
            ),
            ("solver", PValue::str(coverage_row.solver.clone())),
            ("provenance", PValue::str(coverage_row.provenance.clone())),
            ("construction_receipt", receipt),
            ("construction_receipt_measured", PValue::Bool(measured)),
            ("construction_receipt_elapsed_s", elapsed),
            ("construction_receipt_kernel_sessions", sessions),
            ("construction_record_present", PValue::Bool(record_present)),
            ("observation_path", observation_path),
            ("observed_peak_rss_kb", observed_peak),
            ("observed_peak_source", peak_source),
        ]));
    }
    per_routine.sort_by(|a, b| a.get_str("task").cmp(&b.get_str("task")));

    let measured_total = get_obj(
        marginal_summary,
        "measured_sessions_total",
        &format!("{MARGINAL_COST_REL}.current_summary"),
    )?;
    let marginal_measured_elapsed = get_str(
        measured_total,
        "elapsed_s",
        &format!("{MARGINAL_COST_REL}.current_summary.measured_sessions_total"),
    )?;
    let marginal_kernel_sessions = get_i64(
        measured_total,
        "kernel_sessions",
        &format!("{MARGINAL_COST_REL}.current_summary.measured_sessions_total"),
    )?;
    let marginal_max_session_s = get_str(
        measured_total,
        "max_session_s",
        &format!("{MARGINAL_COST_REL}.current_summary.measured_sessions_total"),
    )?;
    let marginal_nonzero_rc = get_i64(
        measured_total,
        "nonzero_rc",
        &format!("{MARGINAL_COST_REL}.current_summary.measured_sessions_total"),
    )?;
    if measured_construction_rows
        != get_i64(
            marginal_summary,
            "accepted_rows_with_measured_construction_receipt",
            &format!("{MARGINAL_COST_REL}.current_summary"),
        )?
    {
        return Err(format!(
            "{MARGINAL_COST_REL}: measured construction receipt row count disagrees with current_summary"
        ));
    }

    let definitions = PValue::obj(vec![
        (
            "autonomous_construction",
            PValue::str(
                "Counts are from the 286 official_accepted rows of research/axis-a/coverage.csv. construction_kind is the prefix before ':' in the ledger construction field; solver and provenance are the ledger fields; construction-record method, hand_choice_count, routine_specific_hand_authored_texts, still_hand_supplied and sealed_verdict are read from the 14 committed construction records. No undisclosed construction is inferred.",
            ),
        ),
        (
            "checked_outcomes",
            PValue::str(
                "Ledger status counts are from coverage.csv cross-checked against coverage-summary.json. strict_self_contained_accepted and strict_pending_repair are from clean-provenance-status.json counts, cross-checked against answer-self-containment.json summary and its 286 row statuses. Bound observations are the committed research/axis-a/observations/*/observation.json files (253 files whose tasks equal the self_contained row set); each verdict.status, nhyps, nfrees and axiom_mask_ids is read directly.",
            ),
        ),
        (
            "instructions_to_relationships",
            PValue::str(
                "Measured only where a committed emitter log line carries 'last=' and 'accumulate=[...]': span_positions = last_step_index + 1 (steps 0..=last); accumulate_steps = entries in the emitted accumulate equation list; accumulate_fraction = accumulate_steps / span_positions (6 decimals, half-up). This is a bounded construction-side signal, not a kernel-verified relationship count and not a substitute for a full per-routine mapping.",
            ),
        ),
        (
            "fwd_missing_equation",
            PValue::str(
                "FWD_MISSING_EQUATION is a pre-kernel refusal token emitted by src/tools/emit.rs when a required product/add-sub step in the simulated forward-Montgomery/const-mul-mod span has no accumulator equation. This report scans a fixed list of 14 committed historical evidence/transcript files for the literal token and separately records occurrences in the T11.138 documentation receipt. Per-routine refusal counts are not derived from code or fabricated; when no committed transcript records the token, that is reported as unavailable.",
            ),
        ),
        (
            "residual_independent_atoms",
            PValue::str(
                "latest_observed parses committed capture logs (fixed paths): ===CLOSED=== means residual independent atoms = 0 for that tracked routine. history_observed parses saved residual quotient-atom refusal lines (count= and rows=), Stage-A residual system TSV row counts, and the tomont_p256 split-limit dump header (bad=, split=, n_atoms=, n_rows=, n_bounds=) plus the FWD_SPLIT_LIMIT token line. It is a bounded history, not an obstruction census of all 612 unsupported rows.",
            ),
        ),
        (
            "computational_expenditure",
            PValue::str(
                "Aggregate numbers come from marginal-cost.json current_summary: measured kernel sessions are capped harness sessions summarised in receipt marker blocks (63 receipts), not necessarily per-row construction cost. Per accepted row, construction_receipt_elapsed_s and construction_receipt_kernel_sessions are included only when construction_receipt_measured is true; observed_peak_rss_kb is the committed bound-observation capture peak (max_process_vmhwm_kb, taking the maximum over resource.peak_lines when that list is present) where an observation file exists. Neither is total development expenditure for all 286 rows.",
            ),
        ),
    ]);

    let report = PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(TASK)),
        (
            "scope",
            PValue::str(
                "Derived read-only metric report over committed repository files. Not on the verdict path; does not change coverage, admission, soundness, sealed evidence or historical receipts.",
            ),
        ),
        ("definitions", definitions),
        (
            "inputs",
            PValue::obj(vec![
                (
                    "required_files",
                    PValue::int(REQUIRED_INPUTS.len() as i64),
                ),
                (
                    "construction_records",
                    PValue::int(construction_records.len() as i64),
                ),
                (
                    "observation_files",
                    PValue::int(observations.len() as i64),
                ),
                ("observation_set_sha256", PValue::str(observation_set_sha)),
            ]),
        ),
        ("provenance", prov.to_json()),
        (
            "autonomous_construction",
            PValue::obj(vec![
                ("accepted", PValue::int(accepted)),
                ("coverage_rows", PValue::int(coverage_total)),
                ("accepted_by_arch", map_i64(&accepted_by_arch)),
                ("accepted_by_construction_kind", map_i64(&accepted_by_kind)),
                ("accepted_by_solver", map_i64(&accepted_by_solver)),
                ("accepted_by_provenance", map_i64(&accepted_by_provenance)),
                (
                    "construction_records",
                    PValue::obj(vec![
                        ("record_count", PValue::int(construction_records.len() as i64)),
                        ("methods", map_i64(&record_methods)),
                        (
                            "emitter_reproduces_true",
                            PValue::int(emitter_reproduces_true),
                        ),
                        (
                            "independently_constructed_false",
                            PValue::int(independently_false),
                        ),
                        ("hand_choice_count_sum", PValue::int(hand_choice_sum)),
                        (
                            "routine_specific_hand_authored_texts_sum",
                            PValue::int(routine_specific_sum),
                        ),
                        ("still_hand_supplied_sum", PValue::int(still_hand_sum)),
                        ("exposure_classes", map_i64(&exposure_counts)),
                        ("sealed_verdict_status", map_i64(&sealed_status_counts)),
                        ("sealed_verdict_hyp_zero", PValue::int(sealed_hyp_zero)),
                        (
                            "sealed_verdict_frees_zero",
                            PValue::int(sealed_frees_zero),
                        ),
                        (
                            "sealed_verdict_axiom_mask_1_2_3",
                            PValue::int(sealed_mask_123),
                        ),
                        ("records", PValue::Arr(records_json)),
                    ]),
                ),
            ]),
        ),
        (
            "checked_outcomes",
            PValue::obj(vec![
                ("ledger_statuses", map_i64(&status_counts)),
                ("official_accepted", PValue::int(official_accepted)),
                ("official_failure", PValue::int(official_failure)),
                ("superseded", PValue::int(superseded)),
                ("unsupported", PValue::int(unsupported)),
                (
                    "strict_self_contained_accepted",
                    PValue::int(strict_self_contained),
                ),
                ("strict_pending_repair", PValue::int(strict_pending_repair)),
                (
                    "answer_self_containment",
                    PValue::obj(vec![
                        ("accepted_rows", PValue::int(self_accepted)),
                        (
                            "scanned_rows",
                            PValue::int(get_i64(
                                self_summary,
                                "scanned_rows",
                                &format!("{SELF_CONTAINMENT_REL}.summary"),
                            )?),
                        ),
                        (
                            "self_contained_rows",
                            PValue::int(self_contained_rows),
                        ),
                        ("unbound_rows", PValue::int(self_unbound_rows)),
                        (
                            "distinct_unbound_identifiers",
                            PValue::int(get_i64(
                                self_summary,
                                "distinct_unbound_identifiers",
                                &format!("{SELF_CONTAINMENT_REL}.summary"),
                            )?),
                        ),
                        (
                            "unbound_identifier_occurrences",
                            PValue::int(get_i64(
                                self_summary,
                                "unbound_identifier_occurrences",
                                &format!("{SELF_CONTAINMENT_REL}.summary"),
                            )?),
                        ),
                    ]),
                ),
                (
                    "clean_provenance",
                    PValue::obj(vec![
                        (
                            "official_accepted_rows",
                            PValue::int(get_i64(
                                clean_counts,
                                "official_accepted_rows",
                                &format!("{CLEAN_PROVENANCE_REL}.counts"),
                            )?),
                        ),
                        (
                            "included_rows",
                            PValue::int(get_i64(
                                clean_counts,
                                "included_rows",
                                &format!("{CLEAN_PROVENANCE_REL}.counts"),
                            )?),
                        ),
                        (
                            "post_lock_rows_exact_boundary",
                            PValue::int(get_i64(
                                clean_counts,
                                "post_lock_rows_exact_boundary",
                                &format!("{CLEAN_PROVENANCE_REL}.counts"),
                            )?),
                        ),
                        (
                            "excluded_post_lock_rows",
                            PValue::int(get_i64(
                                clean_counts,
                                "excluded_post_lock_rows",
                                &format!("{CLEAN_PROVENANCE_REL}.counts"),
                            )?),
                        ),
                    ]),
                ),
                (
                    "bound_observations",
                    PValue::obj(vec![
                        ("observation_files", PValue::int(observations.len() as i64)),
                        (
                            "verdict_status",
                            map_i64(&observation_status_counts),
                        ),
                        ("hyp_zero", PValue::int(hyp_zero)),
                        ("frees_zero", PValue::int(frees_zero)),
                        (
                            "axiom_mask_1_2_3",
                            PValue::int(mask_123),
                        ),
                        (
                            "tasks_equal_self_contained_set",
                            PValue::Bool(true),
                        ),
                        ("peak_rss_measured", PValue::int(peak_count)),
                        ("peak_rss_max_kb", PValue::int(peak_max)),
                        ("peak_rss_sum_kb", PValue::int(peak_sum)),
                    ]),
                ),
                (
                    "construction_records_with_sealed_checked_verdict",
                    PValue::int(*sealed_status_counts.get("CHECKED").unwrap_or(&0)),
                ),
            ]),
        ),
        (
            "semantic_coverage",
            PValue::obj(vec![
                (
                    "instructions_to_relationships",
                    PValue::obj(vec![
                        ("status", PValue::str("bounded_measurement")),
                        ("routines", PValue::Arr(emit_measurements)),
                        (
                            "summary",
                            PValue::obj(vec![
                                ("routines_measured", PValue::int(EMIT_SPECS.len() as i64)),
                                ("span_positions_sum", PValue::int(emit_span_sum)),
                                (
                                    "accumulate_steps_sum",
                                    PValue::int(emit_accumulate_sum),
                                ),
                                (
                                    "accumulate_fraction_sum",
                                    PValue::str(emit_fraction_total),
                                ),
                            ]),
                        ),
                        (
                            "mulx_coverage_verification",
                            PValue::obj(vec![
                                (
                                    "mulx_steps_total",
                                    PValue::int(*mulx_verification.get("mulx_steps_total").unwrap_or(&0)),
                                ),
                                (
                                    "accumulate_steps_total",
                                    PValue::int(
                                        *mulx_verification
                                            .get("accumulate_steps_total")
                                            .unwrap_or(&0),
                                    ),
                                ),
                                (
                                    "missing_mulx_count",
                                    PValue::int(
                                        *mulx_verification
                                            .get("missing_mulx_count")
                                            .unwrap_or(&0),
                                    ),
                                ),
                                ("source_path", PValue::str(MULX_VERIFY_REL)),
                            ]),
                        ),
                        (
                            "not_measured",
                            PValue::obj(vec![
                                (
                                    "accepted_rows_without_saved_complete_emit_log",
                                    PValue::int(
                                        official_accepted - EMIT_SPECS.len() as i64,
                                    ),
                                ),
                                (
                                    "note",
                                    PValue::str(
                                        "Only the five fixed saved emitter logs with both last= and accumulate=[...] are reported; the remaining 281 accepted rows and the 612 unsupported rows have no complete saved log in the fixed evidence set and are not inferred.",
                                    ),
                                ),
                            ]),
                        ),
                    ]),
                ),
                (
                    "fwd_missing_equation",
                    PValue::obj(vec![
                        ("token", PValue::str(FWD_TOKEN)),
                        (
                            "status",
                            PValue::str("not_measured_per_routine_from_committed_evidence"),
                        ),
                        (
                            "per_routine_counts",
                            PValue::Null,
                        ),
                        ("documentation_file", PValue::str(FWD_MISSING_DOC_REL)),
                        (
                            "documentation_occurrences",
                            PValue::int(doc_occurrences),
                        ),
                        (
                            "transcript_files_scanned",
                            PValue::int(TRANSCRIPT_INPUTS.len() as i64),
                        ),
                        (
                            "transcript_files_with_token",
                            PValue::int(transcript_files_with_token),
                        ),
                        (
                            "transcript_token_occurrences",
                            PValue::int(transcript_occurrences),
                        ),
                        (
                            "refusal_transcripts_recorded",
                            PValue::int(transcript_occurrences),
                        ),
                        (
                            "files_with_token",
                            PValue::Arr(transcript_details),
                        ),
                        (
                            "note",
                            PValue::str(
                                "The fixed evidence transcripts contain no FWD_MISSING_EQUATION refusal; the token appears only in the historical documentation receipt among the scanned files. Per-routine counts are unavailable and are not fabricated.",
                            ),
                        ),
                    ]),
                ),
                (
                    "residual_independent_atoms",
                    PValue::obj(vec![
                        ("latest_observed", PValue::Arr(residual_latest)),
                        ("history_observed", PValue::Arr(residual_history)),
                        (
                            "summary",
                            PValue::obj(vec![
                                (
                                    "tracked_routines",
                                    PValue::int(CAPTURE_SPECS.len() as i64),
                                ),
                                ("latest_closed", PValue::int(latest_closed)),
                                (
                                    "latest_residual_independent_atoms_sum",
                                    PValue::int(latest_residual_sum),
                                ),
                            ]),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "computational_expenditure",
            PValue::obj(vec![
                (
                    "aggregate_from_marginal_cost",
                    PValue::obj(vec![
                        (
                            "measured_sessions_total",
                            PValue::obj(vec![
                                ("elapsed_s", PValue::str(marginal_measured_elapsed)),
                                (
                                    "kernel_sessions",
                                    PValue::int(marginal_kernel_sessions),
                                ),
                                ("max_session_s", PValue::str(marginal_max_session_s)),
                                ("nonzero_rc", PValue::int(marginal_nonzero_rc)),
                            ]),
                        ),
                        (
                            "receipts_with_measured_footer",
                            PValue::int(get_i64(
                                marginal_summary,
                                "receipts_with_measured_footer",
                                &format!("{MARGINAL_COST_REL}.current_summary"),
                            )?),
                        ),
                        (
                            "construction_receipts_referenced",
                            PValue::int(get_i64(
                                marginal_summary,
                                "construction_receipts_referenced",
                                &format!("{MARGINAL_COST_REL}.current_summary"),
                            )?),
                        ),
                        (
                            "construction_receipts_with_measured_footer",
                            PValue::int(get_i64(
                                marginal_summary,
                                "construction_receipts_with_measured_footer",
                                &format!("{MARGINAL_COST_REL}.current_summary"),
                            )?),
                        ),
                        (
                            "accepted_rows_with_measured_construction_receipt",
                            PValue::int(measured_construction_rows),
                        ),
                        (
                            "accepted_rows_without_measured_construction_receipt",
                            PValue::int(official_accepted - measured_construction_rows),
                        ),
                        (
                            "accepted_rows_with_construction_record",
                            PValue::int(construction_records.len() as i64),
                        ),
                        (
                            "windows_total",
                            PValue::int(get_arr(&marginal_cost, "windows", MARGINAL_COST_REL)?.len() as i64),
                        ),
                    ]),
                ),
                (
                    "per_routine_summary",
                    PValue::obj(vec![
                        ("rows", PValue::int(official_accepted)),
                        (
                            "rows_with_measured_construction_receipt",
                            PValue::int(measured_construction_rows),
                        ),
                        (
                            "rows_without_measured_construction_receipt",
                            PValue::int(official_accepted - measured_construction_rows),
                        ),
                        (
                            "rows_with_observation_peak_rss",
                            PValue::int(rows_with_observation_peak),
                        ),
                        (
                            "rows_without_observation_peak_rss",
                            PValue::int(official_accepted - rows_with_observation_peak),
                        ),
                        ("observed_peak_rss_kb_max", PValue::int(peak_max)),
                        ("observed_peak_rss_kb_sum", PValue::int(peak_sum)),
                    ]),
                ),
                (
                    "bounded_capture_measurements",
                    PValue::Arr(capture_measurements),
                ),
                ("per_routine", PValue::Arr(per_routine)),
            ]),
        ),
        (
            "limitations",
            PValue::Arr(vec![
                PValue::str(
                    "Per-routine FWD_MISSING_EQUATION counts are not available from the fixed committed evidence: zero of 14 scanned transcripts contain the token, and the token appears only in the T11.138 documentation receipt. No code-path count is substituted.",
                ),
                PValue::str(
                    "Instructions-to-relationships coverage is measured on 5 routines with saved complete emitter logs (last= and accumulate=[...]); the remaining 281 accepted rows and 612 unsupported rows have no complete saved log in the fixed evidence set.",
                ),
                PValue::str(
                    "Computational expenditure is sparse per routine: 5/286 accepted rows have measured construction-receipt elapsed/kernel sessions; 253/286 have bound-observation peak RSS; 33 pending-repair rows have neither measured construction receipt nor observation peak.",
                ),
                PValue::str(
                    "Observed peak RSS is the single bound-observation kernel capture peak (max_process_vmhwm_kb), not total development cost; aggregate measured session elapsed/sessions are historical receipt footer totals across development history, not per-row attributable.",
                ),
                PValue::str(
                    "Residual independent atom counts come from saved CMUL/tomont refusal dumps and Stage-A residual systems; they are not a census of all 612 unsupported rows.",
                ),
                PValue::str(
                    "research/axis-a/observations/index.json is a historical partial index (256 entries: 223 admitted, 33 refused) and is not used as the denominator; the report reads the 253 committed */observation.json files directly.",
                ),
                PValue::str(
                    "This report makes no coverage, admission, soundness or capability-claim change; it is a derived measurement summary and is not on the verdict path.",
                ),
            ]),
        ),
    ]);
    Ok(report)
}

pub fn render_json(report: &PValue) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

fn pv_i64(v: &PValue, key: &str) -> i64 {
    v.get(key).and_then(PValue::as_i64).unwrap_or(0)
}

fn pv_str<'a>(v: &'a PValue, key: &str) -> &'a str {
    v.get_str(key).unwrap_or("?")
}

pub fn render_markdown(report: &PValue) -> String {
    let auto = report
        .get("autonomous_construction")
        .cloned()
        .unwrap_or(PValue::Null);
    let checked = report
        .get("checked_outcomes")
        .cloned()
        .unwrap_or(PValue::Null);
    let semantic = report
        .get("semantic_coverage")
        .cloned()
        .unwrap_or(PValue::Null);
    let expenditure = report
        .get("computational_expenditure")
        .cloned()
        .unwrap_or(PValue::Null);
    let mut out = String::new();
    out.push_str("# Semantic coverage and capability metrics (T11.139.22)\n\n");
    out.push_str(&format!("- schema: `{SCHEMA}`\n"));
    out.push_str("- scope: derived read-only metric report over committed repository files; not on the verdict path; no coverage, admission or soundness change.\n\n");
    out.push_str("## Headline\n\n");
    out.push_str(&format!(
        "- ledger: {}/{} official_accepted; {} unsupported; {} official_failure; {} superseded\n",
        pv_i64(&checked, "official_accepted"),
        pv_i64(&auto, "coverage_rows"),
        pv_i64(&checked, "unsupported"),
        pv_i64(&checked, "official_failure"),
        pv_i64(&checked, "superseded"),
    ));
    out.push_str(&format!(
        "- strict self-contained accepted: {}; pending repair: {}\n",
        pv_i64(&checked, "strict_self_contained_accepted"),
        pv_i64(&checked, "strict_pending_repair"),
    ));
    out.push_str(&format!(
        "- autonomous construction ledger: generated {} / transplanted {}; solver-free {} / solver-assisted {}; provenance structural {} / mixed {} / ported {}\n",
        auto.get("accepted_by_construction_kind").map(|v| pv_i64(v, "generated")).unwrap_or(0),
        auto.get("accepted_by_construction_kind").map(|v| pv_i64(v, "transplanted")).unwrap_or(0),
        auto.get("accepted_by_solver").map(|v| pv_i64(v, "solver-free")).unwrap_or(0),
        auto.get("accepted_by_solver").map(|v| pv_i64(v, "solver-assisted")).unwrap_or(0),
        auto.get("accepted_by_provenance").map(|v| pv_i64(v, "structural")).unwrap_or(0),
        auto.get("accepted_by_provenance").map(|v| pv_i64(v, "mixed")).unwrap_or(0),
        auto.get("accepted_by_provenance").map(|v| pv_i64(v, "ported")).unwrap_or(0),
    ));
    let records = auto
        .get("construction_records")
        .cloned()
        .unwrap_or(PValue::Null);
    out.push_str(&format!(
        "- construction records: {}; methods emitter {} / hand-guided {} / templated {}; emitter_reproduces=true {}; independently_constructed=false {}; hand_choice_count sum {}; routine-specific hand-authored texts {}\n",
        pv_i64(&records, "record_count"),
        records.get("methods").map(|v| pv_i64(v, "emitter")).unwrap_or(0),
        records.get("methods").map(|v| pv_i64(v, "hand-guided")).unwrap_or(0),
        records.get("methods").map(|v| pv_i64(v, "templated")).unwrap_or(0),
        pv_i64(&records, "emitter_reproduces_true"),
        pv_i64(&records, "independently_constructed_false"),
        pv_i64(&records, "hand_choice_count_sum"),
        pv_i64(&records, "routine_specific_hand_authored_texts_sum"),
    ));
    let obs = checked
        .get("bound_observations")
        .cloned()
        .unwrap_or(PValue::Null);
    out.push_str(&format!(
        "- bound observations: {} files; verdict.status checked {}; nhyps=0 {}; nfrees=0 {}; axiom_mask=[1,2,3] {}; peak RSS measured {} (max {} KiB)\n",
        pv_i64(&obs, "observation_files"),
        obs.get("verdict_status").map(|v| pv_i64(v, "checked")).unwrap_or(0),
        pv_i64(&obs, "hyp_zero"),
        pv_i64(&obs, "frees_zero"),
        pv_i64(&obs, "axiom_mask_1_2_3"),
        pv_i64(&obs, "peak_rss_measured"),
        pv_i64(&obs, "peak_rss_max_kb"),
    ));
    let instr = semantic
        .get("instructions_to_relationships")
        .cloned()
        .unwrap_or(PValue::Null);
    out.push_str(&format!(
        "- instructions→relationships (bounded): {} routines; accumulate steps {} / span positions {} = {}\n",
        instr.get("summary").map(|v| pv_i64(v, "routines_measured")).unwrap_or(0),
        instr.get("summary").map(|v| pv_i64(v, "accumulate_steps_sum")).unwrap_or(0),
        instr.get("summary").map(|v| pv_i64(v, "span_positions_sum")).unwrap_or(0),
        instr.get("summary").map(|v| pv_str(v, "accumulate_fraction_sum")).unwrap_or("?"),
    ));
    let fwd = semantic
        .get("fwd_missing_equation")
        .cloned()
        .unwrap_or(PValue::Null);
    out.push_str(&format!(
        "- FWD_MISSING_EQUATION: per_routine_counts={} (not measured from committed evidence); documentation occurrences {}, transcript files with token {} of {} scanned\n",
        if fwd.get("per_routine_counts").map(PValue::is_null).unwrap_or(true) { "null" } else { "value" },
        pv_i64(&fwd, "documentation_occurrences"),
        pv_i64(&fwd, "transcript_files_with_token"),
        pv_i64(&fwd, "transcript_files_scanned"),
    ));
    let residual = semantic
        .get("residual_independent_atoms")
        .cloned()
        .unwrap_or(PValue::Null);
    let residual_summary = residual.get("summary").cloned().unwrap_or(PValue::Null);
    out.push_str(&format!(
        "- residual independent atoms: tracked {}; latest closed {}; latest residual sum {}\n",
        pv_i64(&residual_summary, "tracked_routines"),
        pv_i64(&residual_summary, "latest_closed"),
        pv_i64(&residual_summary, "latest_residual_independent_atoms_sum"),
    ));
    let per_summary = expenditure
        .get("per_routine_summary")
        .cloned()
        .unwrap_or(PValue::Null);
    let agg = expenditure
        .get("aggregate_from_marginal_cost")
        .cloned()
        .unwrap_or(PValue::Null);
    out.push_str(&format!(
        "- computational expenditure: measured construction receipts {}/{} rows; observation peak RSS {}/{} rows; reported aggregate measured sessions {} ({} s)\n\n",
        pv_i64(&per_summary, "rows_with_measured_construction_receipt"),
        pv_i64(&per_summary, "rows"),
        pv_i64(&per_summary, "rows_with_observation_peak_rss"),
        pv_i64(&per_summary, "rows"),
        agg.get("measured_sessions_total").map(|v| pv_i64(v, "kernel_sessions")).unwrap_or(0),
        agg.get("measured_sessions_total").map(|v| pv_str(v, "elapsed_s")).unwrap_or("?"),
    ));

    out.push_str("## Semantic coverage: instructions→relationships (bounded)\n\n");
    out.push_str("Definition: `span_positions = last_step_index + 1`; `accumulate_steps` is the emitted `accumulate=[...]` equation list length; fraction is `accumulate_steps / span_positions`. Only the five fixed saved emitter logs are measured.\n\n");
    out.push_str("| task | last | span | accumulate steps | fraction | source |\n|---|---:|---:|---:|---:|---|\n");
    if let Some(routines) = instr.get("routines").and_then(PValue::as_arr) {
        for item in routines {
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | `{}` |\n",
                pv_str(item, "task"),
                pv_i64(item, "last_step_index"),
                pv_i64(item, "span_positions"),
                pv_i64(item, "accumulate_steps"),
                pv_str(item, "accumulate_fraction"),
                pv_str(item, "source_path"),
            ));
        }
    }
    let mulx = instr
        .get("mulx_coverage_verification")
        .cloned()
        .unwrap_or(PValue::Null);
    out.push_str(&format!(
        "\n`mulx` verification: `mulx_steps_total={}`, `accumulate_steps_total={}`, `missing_mulx_count={}` (`{}`).\n\n",
        pv_i64(&mulx, "mulx_steps_total"),
        pv_i64(&mulx, "accumulate_steps_total"),
        pv_i64(&mulx, "missing_mulx_count"),
        pv_str(&mulx, "source_path"),
    ));
    out.push_str("`FWD_MISSING_EQUATION`: not measured per routine from committed evidence; no scanned transcript records the token. See JSON `semantic_coverage.fwd_missing_equation` for the exact scan counts.\n\n");

    out.push_str("## Residual independent atoms\n\n");
    out.push_str("Latest observed for tracked routines (parsed from committed capture logs; `===CLOSED===` = 0):\n\n");
    out.push_str("| task | status | residual atoms | inner elapsed s | inner peak RSS KiB | source |\n|---|---|---:|---:|---:|---|\n");
    if let Some(items) = residual.get("latest_observed").and_then(PValue::as_arr) {
        for item in items {
            let atoms = match item.get("residual_independent_atoms") {
                Some(PValue::Int(value)) => value.to_string(),
                _ => "null".to_string(),
            };
            let elapsed = item.get_str("inner_elapsed_s").unwrap_or("null");
            let peak = match item.get("inner_peak_rss_kb") {
                Some(PValue::Int(value)) => value.to_string(),
                _ => "null".to_string(),
            };
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | `{}` |\n",
                pv_str(item, "task"),
                pv_str(item, "status"),
                atoms,
                elapsed,
                peak,
                pv_str(item, "source_path"),
            ));
        }
    }
    out.push_str(
        "\nHistorical observed residual counts (saved dumps/refusal lines/residual systems):\n\n",
    );
    out.push_str("| task | source kind | residual atoms | source |\n|---|---|---:|---|\n");
    if let Some(items) = residual.get("history_observed").and_then(PValue::as_arr) {
        for item in items {
            out.push_str(&format!(
                "| `{}` | {} | {} | `{}` |\n",
                pv_str(item, "task"),
                pv_str(item, "source_kind"),
                pv_i64(item, "residual_independent_atoms"),
                pv_str(item, "source_path"),
            ));
        }
    }
    out.push('\n');

    out.push_str("## Computational expenditure\n\n");
    out.push_str(
        "Aggregate measured receipt footer (from `research/axis-a/marginal-cost.json`):\n\n",
    );
    out.push_str(&format!(
        "- measured kernel sessions: {}; elapsed: {} s; max session: {} s; nonzero rc: {}\n",
        agg.get("measured_sessions_total")
            .map(|v| pv_i64(v, "kernel_sessions"))
            .unwrap_or(0),
        agg.get("measured_sessions_total")
            .map(|v| pv_str(v, "elapsed_s"))
            .unwrap_or("?"),
        agg.get("measured_sessions_total")
            .map(|v| pv_str(v, "max_session_s"))
            .unwrap_or("?"),
        agg.get("measured_sessions_total")
            .map(|v| pv_i64(v, "nonzero_rc"))
            .unwrap_or(0),
    ));
    out.push_str(&format!(
        "- receipts with measured footer: {}; construction-linked measured rows: {}; rows without measured construction receipt: {}; per-row full table: `{}`\n\n",
        pv_i64(&agg, "receipts_with_measured_footer"),
        pv_i64(&agg, "accepted_rows_with_measured_construction_receipt"),
        pv_i64(&agg, "accepted_rows_without_measured_construction_receipt"),
        DEFAULT_JSON_REL,
    ));
    out.push_str("Latest bounded capture measurements (inner capture line):\n\n");
    out.push_str("| task | residual atoms | inner elapsed s | inner peak RSS KiB | source |\n|---|---:|---:|---:|---|\n");
    if let Some(items) = expenditure
        .get("bounded_capture_measurements")
        .and_then(PValue::as_arr)
    {
        for item in items {
            let elapsed = item.get_str("inner_elapsed_s").unwrap_or("null");
            let peak = match item.get("inner_peak_rss_kb") {
                Some(PValue::Int(value)) => value.to_string(),
                _ => "null".to_string(),
            };
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | `{}` |\n",
                pv_str(item, "task"),
                pv_i64(item, "residual_independent_atoms"),
                elapsed,
                peak,
                pv_str(item, "source_path"),
            ));
        }
    }
    out.push('\n');

    out.push_str("## Autonomous construction records\n\n");
    out.push_str("| task | method | sealed verdict | hand choices | routine-specific texts | exposure |\n|---|---|---|---:|---:|---|\n");
    if let Some(items) = records.get("records").and_then(PValue::as_arr) {
        for item in items {
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {} |\n",
                pv_str(item, "task"),
                pv_str(item, "method"),
                pv_str(item, "sealed_verdict_status"),
                pv_i64(item, "hand_choice_count"),
                pv_i64(item, "routine_specific_hand_authored_texts"),
                pv_str(item, "exposure_class"),
            ));
        }
    }
    out.push('\n');

    out.push_str("## Provenance (committed inputs)\n\n");
    out.push_str("| path | sha256 | bytes | role |\n|---|---|---:|---|\n");
    if let Some(items) = report.get("provenance").and_then(PValue::as_arr) {
        for item in items {
            out.push_str(&format!(
                "| `{}` | `{}` | {} | {} |\n",
                pv_str(item, "path"),
                pv_str(item, "sha256"),
                pv_i64(item, "bytes"),
                pv_str(item, "role"),
            ));
        }
    }
    out.push_str("\n## Limitations\n\n");
    if let Some(items) = report.get("limitations").and_then(PValue::as_arr) {
        for item in items {
            if let Some(text) = item.as_str() {
                out.push_str(&format!("- {text}\n"));
            }
        }
    }
    out
}

fn usage() -> &'static str {
    "usage: semantic_coverage_metrics [--root DIR] [--out-json PATH] [--out-md PATH] [--write|--check|--json]"
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = root_dir();
    let mut out_json = PathBuf::from(DEFAULT_JSON_REL);
    let mut out_md = PathBuf::from(DEFAULT_MD_REL);
    let mut write = false;
    let mut check = false;
    let mut as_json = false;
    let mut i = 0usize;
    let take = |argv: &[String], i: &mut usize, flag: &str| -> Option<String> {
        *i += 1;
        match argv.get(*i) {
            Some(value) => Some(value.clone()),
            None => {
                eprintln!("semantic_coverage_metrics: {flag} needs a value");
                None
            }
        }
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => match take(argv, &mut i, "--root") {
                Some(value) => root = PathBuf::from(value),
                None => return 2,
            },
            "--out-json" => match take(argv, &mut i, "--out-json") {
                Some(value) => out_json = PathBuf::from(value),
                None => return 2,
            },
            "--out-md" => match take(argv, &mut i, "--out-md") {
                Some(value) => out_md = PathBuf::from(value),
                None => return 2,
            },
            "--write" => write = true,
            "--check" => check = true,
            "--json" => as_json = true,
            "-h" | "--help" => {
                println!("{}", usage());
                return 0;
            }
            other => {
                eprintln!(
                    "semantic_coverage_metrics: unknown argument {other}\n{}",
                    usage()
                );
                return 2;
            }
        }
        i += 1;
    }
    if write && check {
        eprintln!("semantic_coverage_metrics: --write and --check are mutually exclusive");
        return 2;
    }
    let report = match build_report(&root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("semantic_coverage_metrics: error: {error}");
            return 1;
        }
    };
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    if as_json {
        print!("{json_text}");
        return 0;
    }
    let resolved = |path: &Path| -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            root.join(path)
        }
    };
    if write {
        for (rel, text) in [(&out_json, &json_text), (&out_md, &md_text)] {
            let path = resolved(rel);
            if let Err(error) = crate::tools::measurement_util::write_text_atomic(&path, text) {
                eprintln!("semantic_coverage_metrics: {error}");
                return 1;
            }
        }
        let accepted = report
            .get("checked_outcomes")
            .map(|v| pv_i64(v, "official_accepted"))
            .unwrap_or(0);
        let strict = report
            .get("checked_outcomes")
            .map(|v| pv_i64(v, "strict_self_contained_accepted"))
            .unwrap_or(0);
        println!(
            "semantic_coverage_metrics: wrote {} and {} accepted={} strict_self_contained={}",
            out_json.display(),
            out_md.display(),
            accepted,
            strict
        );
        return 0;
    }
    if check {
        let mut problems = Vec::new();
        for (rel, text) in [(&out_json, &json_text), (&out_md, &md_text)] {
            let path = resolved(rel);
            let actual = fs::read(&path).ok();
            if actual.as_deref() != Some(text.as_bytes()) {
                problems.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        if problems.is_empty() {
            let accepted = report
                .get("checked_outcomes")
                .map(|v| pv_i64(v, "official_accepted"))
                .unwrap_or(0);
            let strict = report
                .get("checked_outcomes")
                .map(|v| pv_i64(v, "strict_self_contained_accepted"))
                .unwrap_or(0);
            println!(
                "semantic_coverage_metrics: OK accepted={} strict_self_contained={}",
                accepted, strict
            );
            return 0;
        }
        println!(
            "semantic_coverage_metrics: check=FAILED mismatch={}",
            problems.join(",")
        );
        return 1;
    }
    let accepted = report
        .get("checked_outcomes")
        .map(|v| pv_i64(v, "official_accepted"))
        .unwrap_or(0);
    let strict = report
        .get("checked_outcomes")
        .map(|v| pv_i64(v, "strict_self_contained_accepted"))
        .unwrap_or(0);
    let pending = report
        .get("checked_outcomes")
        .map(|v| pv_i64(v, "strict_pending_repair"))
        .unwrap_or(0);
    let records = report
        .get("autonomous_construction")
        .and_then(|v| v.get("construction_records"))
        .map(|v| pv_i64(v, "record_count"))
        .unwrap_or(0);
    println!(
        "semantic_coverage_metrics: accepted={} strict_self_contained={} pending_repair={} construction_records={}",
        accepted, strict, pending, records
    );
    0
}
