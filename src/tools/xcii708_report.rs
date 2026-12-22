//! Native port of `research/experiments/xcii708/report.py` (T11.131.7h).
//! Combines XCII.695 scaling, XCII.706 preloaded timing, the XCII.708
//! prototype report and the native `arith_boundary` audit.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::arith_boundary;
use crate::tools::experiment_identity::{repo_root, resolve_path};
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::{py_float_repr, py_round};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.xcii708-rsa-compact-certificate-plan/1";
pub const TASK: &str = "T11.112.9";

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

fn rel(root: &Path, path: &Path) -> String {
    let resolved = resolve_path(path);
    let root_resolved = resolve_path(root);
    match resolved.strip_prefix(&root_resolved) {
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn source_record(root: &Path, path: &Path, role: &str) -> Result<J, String> {
    let present = path.is_file();
    let (bytes, sha) = if present {
        (
            J::int(fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0)),
            J::str(sha256_file(path)?),
        )
    } else {
        (J::Null, J::Null)
    };
    Ok(J::obj(vec![
        ("path", J::str(rel(root, path))),
        ("role", J::str(role)),
        ("present", J::bool(present)),
        ("bytes", bytes),
        ("sha256", sha),
    ]))
}

fn get_str<'a>(obj: &'a J, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(J::as_str)
}

fn get_i64(obj: &J, key: &str) -> Option<i64> {
    obj.get(key).and_then(J::as_i64)
}

fn get_f64(obj: &J, key: &str) -> Option<f64> {
    obj.get(key).and_then(J::as_f64)
}

fn py_str(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(v) => v.py_str(),
    }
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

fn py_float_str(value: f64) -> String {
    py_float_repr(value)
}

fn parse_preloaded_timing(root: &Path, path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let baseline_re =
        Regex::new(r"\|\s*baseline committed helper load\s*\|\s*([0-9.]+)\s*\|\s*([0-9,]+)\s*\|")?;
    let preloaded_re = Regex::new(r"\|\s*preloaded image\s*\|\s*([0-9.]+)\s*\|\s*([0-9,]+)\s*\|")?;
    let (Some(baseline), Some(preloaded)) = (baseline_re.find(&text), preloaded_re.find(&text))
    else {
        return Err(format!(
            "xcii708 report: preloaded timing table not found in {}",
            rel(root, path)
        ));
    };
    let baseline_elapsed: f64 = baseline
        .group(&text, 1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0.0);
    let baseline_peak: i64 = baseline
        .group(&text, 2)
        .unwrap_or("0")
        .replace(',', "")
        .parse()
        .unwrap_or(0);
    let preloaded_elapsed: f64 = preloaded
        .group(&text, 1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0.0);
    let preloaded_peak: i64 = preloaded
        .group(&text, 2)
        .unwrap_or("0")
        .replace(',', "")
        .parse()
        .unwrap_or(0);
    Ok(J::obj(vec![
        ("source", J::str(rel(root, path))),
        (
            "baseline_commit_helper_load_elapsed_s",
            J::Float(baseline_elapsed),
        ),
        (
            "baseline_commit_helper_load_peak_rss_kb",
            J::int(baseline_peak),
        ),
        ("preloaded_image_elapsed_s", J::Float(preloaded_elapsed)),
        ("preloaded_image_peak_rss_kb", J::int(preloaded_peak)),
        (
            "elapsed_ratio_baseline_over_preloaded",
            J::Float(py_round(baseline_elapsed / preloaded_elapsed, 6)),
        ),
        (
            "elapsed_saved_s",
            J::Float(py_round(baseline_elapsed - preloaded_elapsed, 3)),
        ),
        (
            "peak_rss_difference_kb",
            J::int(preloaded_peak - baseline_peak),
        ),
        (
            "interpretation",
            J::str("Preloaded image removes helper-module load wall time only; the measured peak RSS is essentially unchanged (not a proof-memory reduction)"),
        ),
        (
            "measurement_status",
            J::str("measured_in_receipt_xcii706_width4_capture"),
        ),
        (
            "scope_note",
            J::str("XCII.706 compared one width-4 capture; only the ~620 s Mont_help helper evaluation is removed, the base prelude/defs startup remains"),
        ),
    ]))
}

fn parse_token_map(line: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for token in line.split_whitespace() {
        let Some((key, value)) = token.split_once('=') else {
            return Err(format!("bad token {token:?}"));
        };
        out.push((key.to_string(), value.to_string()));
    }
    Ok(out)
}

fn token_get<'a>(map: &'a [(String, String)], key: &str) -> Result<&'a str, String> {
    map.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .ok_or_else(|| format!("missing field {key}"))
}

fn parse_int_json(map: &[(String, String)], key: &str) -> Result<J, String> {
    let text = token_get(map, key)?;
    if let Ok(value) = text.parse::<i64>() {
        return Ok(J::int(value));
    }
    if let Ok(value) = text.parse::<u64>() {
        return Ok(J::uint(value));
    }
    if !text.is_empty()
        && text
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_digit() || (i == 0 && b == b'-'))
    {
        let trimmed = text.trim_start_matches('0');
        let canonical = if trimmed.is_empty() || trimmed == "-" {
            "0".to_string()
        } else {
            text.to_string()
        };
        return Ok(J::BigInt(canonical));
    }
    Err(format!("invalid int {key}"))
}

fn parse_int_token(map: &[(String, String)], key: &str) -> Result<i64, String> {
    token_get(map, key)?
        .parse::<i64>()
        .map_err(|_| format!("invalid int {key}"))
}

fn parse_prototype_report(root: &Path, path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.first().copied() != Some("COMPACT_CERTIFICATE_PROTOTYPE_V1") {
        return Err("xcii708 report: unexpected prototype report header".to_string());
    }
    let mut widths: Vec<J> = Vec::new();
    let mut refusals: Vec<(String, J)> = Vec::new();
    let mut summary: Vec<(String, J)> = Vec::new();
    let mut scope: Option<String> = None;
    for line in lines.iter().skip(1) {
        if let Some(rest) = line.strip_prefix("scope=") {
            scope = Some(rest.to_string());
        } else if line.starts_with("width=") {
            let map = parse_token_map(line)?;
            let width = parse_int_token(&map, "width")?;
            widths.push(J::obj(vec![
                ("width", J::int(width)),
                ("modulus", parse_int_json(&map, "modulus")?),
                ("inverse", parse_int_json(&map, "inverse")?),
                ("chains", J::int(parse_int_token(&map, "chains")?)),
                ("local_steps", J::int(parse_int_token(&map, "local_steps")?)),
                ("links", J::int(parse_int_token(&map, "links")?)),
                (
                    "serialized_bytes",
                    J::int(parse_int_token(&map, "serialized_bytes")?),
                ),
                (
                    "serialized_lines",
                    J::int(parse_int_token(&map, "serialized_lines")?),
                ),
                (
                    "header_bytes",
                    J::int(parse_int_token(&map, "header_bytes")?),
                ),
                (
                    "local_step_bytes",
                    J::int(parse_int_token(&map, "local_step_bytes")?),
                ),
                ("link_bytes", J::int(parse_int_token(&map, "link_bytes")?)),
                (
                    "boundary_records",
                    J::int(parse_int_token(&map, "boundary_records")?),
                ),
                (
                    "unique_boundary_records",
                    J::int(parse_int_token(&map, "unique_boundary_records")?),
                ),
                (
                    "max_live_boundaries",
                    J::int(parse_int_token(&map, "max_live_boundaries")?),
                ),
                (
                    "max_live_local_steps",
                    J::int(parse_int_token(&map, "max_live_local_steps")?),
                ),
                (
                    "max_live_links",
                    J::int(parse_int_token(&map, "max_live_links")?),
                ),
                (
                    "retained_derived_theorems",
                    J::int(parse_int_token(&map, "retained_derived_theorems")?),
                ),
                ("checked", J::str(token_get(&map, "checked")?)),
            ]));
        } else if line.starts_with("summary_") {
            let (key, rest) = line
                .split_once(' ')
                .ok_or_else(|| "bad summary line".to_string())?;
            let map = parse_token_map(rest)?;
            summary.push((
                key.to_string(),
                J::obj(
                    map.into_iter()
                        .map(|(k, v)| (k, J::str(v)))
                        .collect::<Vec<_>>(),
                ),
            ));
        } else if line.starts_with("refusal_") {
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| "bad refusal line".to_string())?;
            refusals.push((key.to_string(), J::str(value)));
        }
    }
    widths.sort_by_key(|w| get_i64(w, "width").unwrap_or(0));
    let got: Vec<i64> = widths
        .iter()
        .map(|w| get_i64(w, "width").unwrap_or(0))
        .collect();
    if got != (4..=16).collect::<Vec<i64>>() {
        return Err("xcii708 report: prototype report must cover widths 4..16".to_string());
    }
    for item in &widths {
        let width = get_i64(item, "width").unwrap_or(0);
        let local_steps = get_i64(item, "local_steps").unwrap_or(0);
        if local_steps != width * width {
            return Err(format!(
                "xcii708 report: width {width} local_steps mismatch"
            ));
        }
        if get_i64(item, "links").unwrap_or(0) != width * (width - 1) {
            return Err(format!("xcii708 report: width {width} link mismatch"));
        }
        if get_i64(item, "max_live_boundaries").unwrap_or(0) != 1 {
            return Err(format!("xcii708 report: width {width} footprint mismatch"));
        }
        if get_i64(item, "retained_derived_theorems").unwrap_or(0) != 0 {
            return Err(format!("xcii708 report: width {width} retained theorems"));
        }
        if get_str(item, "checked") != Some("yes") {
            return Err(format!("xcii708 report: width {width} not checked"));
        }
    }
    Ok(J::obj(vec![
        ("source", J::str(rel(root, path))),
        ("scope", scope.map(J::str).unwrap_or(J::Null)),
        (
            "concrete_widths",
            J::Arr(vec![4, 5, 6, 7, 8, 9].iter().map(|v| J::int(*v)).collect()),
        ),
        (
            "structural_only_widths",
            J::Arr(
                (10..=16)
                    .map(J::int)
                    .collect::<Vec<_>>(),
            ),
        ),
        ("widths", J::Arr(widths)),
        ("summary", J::obj(summary)),
        ("refusal_demonstrations", J::obj(refusals)),
        (
            "classification",
            J::str("structural/prototype certificate-data check; not a HOL Light kernel proof and not a measured RSA memory prediction"),
        ),
        ("kernel_proofs_run", J::bool(false)),
        ("measured_rsa_memory", J::Null),
    ]))
}

fn build_scaling_section(root: &Path, scaling_path: &Path, scaling: &J) -> Result<J, String> {
    let mut widths = Vec::new();
    if let Some(rows) = scaling.get("widths").and_then(J::as_arr) {
        for row in rows {
            let answer_bytes = match get_i64(row, "answer_bytes") {
                Some(v) => J::int(v),
                None => row
                    .get("tactic")
                    .and_then(|t| get_i64(t, "bytes"))
                    .map(J::int)
                    .unwrap_or(J::Null),
            };
            let tactic_lines = row
                .get("tactic")
                .and_then(|t| get_i64(t, "lines"))
                .map(J::int)
                .unwrap_or(J::Null);
            let derived_terms = row
                .get("constructor_counts")
                .and_then(|c| get_i64(c, "derived_total_expected"))
                .map(J::int)
                .unwrap_or(J::Null);
            let product_cells = row
                .get("constructor_counts")
                .and_then(|c| get_i64(c, "product_cells"))
                .map(J::int)
                .unwrap_or(J::Null);
            widths.push(J::obj(vec![
                ("n", row.get("n").cloned().unwrap_or(J::Null)),
                ("verdict", row.get("verdict").cloned().unwrap_or(J::Null)),
                ("cap", row.get("cap").cloned().unwrap_or(J::Null)),
                (
                    "peak_rss_kb",
                    row.get("peak_rss_kb").cloned().unwrap_or(J::Null),
                ),
                ("answer_bytes", answer_bytes),
                (
                    "answer_sha256",
                    row.get("answer_sha256").cloned().unwrap_or(J::Null),
                ),
                ("tactic_lines", tactic_lines),
                ("derived_terms", derived_terms),
                ("product_cells", product_cells),
            ]));
        }
    }
    widths.sort_by_key(|w| get_i64(w, "n").unwrap_or(0));
    let fits = scaling.get("fits").cloned().unwrap_or(J::Null);
    let ratios = scaling
        .get("consecutive_ratios")
        .cloned()
        .unwrap_or(J::Arr(Vec::new()));
    let local_8_9 = ratios.as_arr().and_then(|items| {
        items
            .iter()
            .find(|item| get_i64(item, "from") == Some(8) && get_i64(item, "to") == Some(9))
            .cloned()
    });
    let Some(local_8_9) = local_8_9 else {
        return Err("xcii708 report: missing 8->9 consecutive ratio".to_string());
    };
    let rss_fit = fits.get("rss_vs_n_widths_4_9").cloned().unwrap_or(J::Null);
    Ok(J::obj(vec![
        ("source", J::str(rel(root, scaling_path))),
        ("widths", J::Arr(widths)),
        (
            "fitted_slope_rss_4_9",
            rss_fit.get("slope").cloned().unwrap_or(J::Null),
        ),
        (
            "fitted_r2_rss_4_9",
            rss_fit.get("r2").cloned().unwrap_or(J::Null),
        ),
        (
            "local_exponent_8_to_9",
            local_8_9.get("local_exponent").cloned().unwrap_or(J::Null),
        ),
        (
            "rss_ratio_8_to_9",
            local_8_9.get("rss_ratio").cloned().unwrap_or(J::Null),
        ),
        ("consecutive_ratios", ratios),
        (
            "missing_data_limits",
            scaling
                .get("missing_data_limits")
                .cloned()
                .unwrap_or(J::Arr(Vec::new())),
        ),
        (
            "fits_are_empirical_for",
            J::str("synthetic constant family C = 2^32 + (2n+1), widths 4..9 only"),
        ),
    ]))
}

fn build_extrapolation_section(scaling_section: &J) -> J {
    let slope = get_f64(scaling_section, "fitted_slope_rss_4_9").unwrap_or(0.0);
    let local_exponent = get_f64(scaling_section, "local_exponent_8_to_9").unwrap_or(0.0);
    let mut illustrative = Vec::new();
    for width in [10.0f64, 12.0, 16.0] {
        illustrative.push(J::obj(vec![
            ("width", J::int(width as i64)),
            (
                "ratio_vs_width_9_using_fitted_slope_2_828396",
                J::Float(py_round((width / 9.0).powf(slope), 6)),
            ),
            (
                "ratio_vs_width_9_using_local_exponent_3_904718",
                J::Float(py_round((width / 9.0).powf(local_exponent), 6)),
            ),
            (
                "status",
                J::str("hypothetical_unmeasured_not_a_memory_prediction"),
            ),
        ]));
    }
    J::obj(vec![
        (
            "explanation",
            J::str("A fixed extrapolation is arithmetic from an empirical fit, not a measurement. The local exponent itself rises monotonically across the observed steps (1.976785, 2.651121, 3.014735, 3.328788, 3.904718), so the curve is not a fixed power law; there is only one closed run per width (no repeats/variance), the peak is a 0.5 s sampled group peak, width 9 used a 6G cap while widths 4..8 used 3G, and the family is synthetic only. Extrapolating to larger widths (including RSA-sized widths) would therefore be unmeasured."),
        ),
        ("measured_local_exponent_rising", J::bool(true)),
        (
            "local_exponent_8_to_9",
            J::Float(local_exponent),
        ),
        ("illustrative_ratios_only", J::Arr(illustrative)),
        ("rsa_memory_claim", J::Null),
        (
            "rsa_memory_claim_status",
            J::str("not made; no measured RSA memory data exists"),
        ),
    ])
}

fn extract_keys(obj: &J, keys: &[&str]) -> J {
    J::obj(
        keys.iter()
            .map(|key| ((*key).to_string(), obj.get(key).cloned().unwrap_or(J::Null)))
            .collect::<Vec<_>>(),
    )
}

pub fn build_report(root: &Path) -> Result<J, String> {
    let here = root.join("research/experiments/xcii708");
    let scaling_path = root.join("research/experiments/xcii695/scaling.json");
    let receipt_path = root.join("research/receipts/xcii706-montmul-preloaded-image.md");
    let prototype_path = here.join("prototype-report.txt");
    let baseline_path = root.join("tools/arith_boundary_baseline.json");

    let scaling = read_json(&scaling_path)?;
    let scaling_section = build_scaling_section(root, &scaling_path, &scaling)?;
    let preloaded = parse_preloaded_timing(root, &receipt_path)?;
    let prototype = parse_prototype_report(root, &prototype_path)?;
    let baseline = if baseline_path.is_file() {
        Some(read_json(&baseline_path)?)
    } else {
        None
    };
    let (boundary_report, boundary_refusals) = arith_boundary::evaluate(root, baseline.as_ref());
    let emit_keys = [
        "path",
        "bytes",
        "lines",
        "raw_string_blocks",
        "raw_string_bytes",
        "proof_string_blocks",
        "proof_string_bytes",
        "pub_const_str",
        "macro_rules",
    ];
    let module_keys = [
        "bytes",
        "lines",
        "raw_string_blocks",
        "proof_string_blocks",
        "proof_string_bytes",
        "pub_const_str",
        "macro_rules",
    ];
    let emit = boundary_report
        .get("emit")
        .map(|e| extract_keys(e, &emit_keys))
        .unwrap_or(J::Null);
    let mut dedicated_members: Vec<(String, J)> = Vec::new();
    if let Some(members) = boundary_report.get("dedicated_modules").and_then(J::as_obj) {
        for (path, item) in members {
            if item.get("present").and_then(J::as_bool) == Some(true) {
                dedicated_members.push((path.clone(), extract_keys(item, &module_keys)));
            }
        }
    }
    let boundary = J::obj(vec![
        ("source", J::str("src/bin/arith_boundary.rs")),
        ("baseline_source", J::str(rel(root, &baseline_path))),
        (
            "check",
            J::str(if boundary_refusals.is_empty() {
                "ok"
            } else {
                "failed"
            }),
        ),
        (
            "refusals",
            J::Arr(boundary_refusals.iter().map(|r| r.to_json()).collect()),
        ),
        ("emit", emit),
        ("dedicated_modules", J::obj(dedicated_members)),
        (
            "arith_derive_all",
            boundary_report
                .get("arith_derive_all")
                .cloned()
                .unwrap_or(J::Null),
        ),
    ]);
    let extrapolation = build_extrapolation_section(&scaling_section);
    let mut sources = Vec::new();
    sources.push(source_record(
        root,
        &scaling_path,
        "XCII.695 measured scaling",
    )?);
    sources.push(source_record(
        root,
        &receipt_path,
        "XCII.706 preloaded image timing",
    )?);
    sources.push(source_record(
        root,
        &prototype_path,
        "XCII.708 prototype output",
    )?);
    sources.push(source_record(
        root,
        &baseline_path,
        "arithmetic boundary baseline",
    )?);
    Ok(J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        (
            "scope",
            J::str("Honest scaling record, sparse per-limb compact-certificate prototype/interface record, and arithmetic-boundary audit. No coverage, synthesis, kernel-proof or RSA-memory claim is made."),
        ),
        ("scaling_measured", scaling_section),
        ("preloaded_image", preloaded),
        ("extrapolation_honesty", extrapolation),
        ("compact_certificate_prototype", prototype),
        ("arith_boundary", boundary),
        ("sources", J::Arr(sources)),
    ]))
}

pub fn render_md(report: &J) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(
        "# XCII.708 — RSA-sized width compact-certificate plan and compiler boundary".to_string(),
    );
    lines.push(String::new());
    lines.push(format!(
        "Task **{}**, receipt **XCII.708**. Deterministic output of",
        get_str(report, "task").unwrap_or("")
    ));
    lines.push(
        "the native Rust `experiment_xcii708_report` tool. No coverage, synthesis,".to_string(),
    );
    lines.push("kernel-proof or RSA-memory claim is made.".to_string());
    lines.push(String::new());
    lines.push("## Measured scaling (XCII.695, widths 4..9)".to_string());
    lines.push(String::new());
    lines.push(
        "| n | verdict | cap | peak RSS (kB) | answer bytes | tactic lines | derived terms |"
            .to_string(),
    );
    lines.push("|---:|---|---|---:|---:|---:|---:|".to_string());
    let scaling = report.get("scaling_measured").cloned().unwrap_or(J::Null);
    if let Some(widths) = scaling.get("widths").and_then(J::as_arr) {
        for row in widths {
            lines.push(format!(
                "| {} | {} | {} | {} | {} | {} | {} |",
                py_str(row.get("n")),
                py_str(row.get("verdict")),
                py_str(row.get("cap")),
                comma_i64(get_i64(row, "peak_rss_kb").unwrap_or(0)),
                py_str(row.get("answer_bytes")),
                py_str(row.get("tactic_lines")),
                py_str(row.get("derived_terms")),
            ));
        }
    }
    lines.push(String::new());
    lines.push(format!(
        "Empirical log-log fit over widths 4..9: slope `{}` (R^2 `{}`). The 8->9 local exponent is `{}` (RSS ratio `{}`).",
        py_str(scaling.get("fitted_slope_rss_4_9")),
        py_str(scaling.get("fitted_r2_rss_4_9")),
        py_str(scaling.get("local_exponent_8_to_9")),
        py_str(scaling.get("rss_ratio_8_to_9")),
    ));
    lines.push(String::new());
    lines.push("| step | RSS ratio | local exponent |".to_string());
    lines.push("|---|---:|---:|".to_string());
    if let Some(ratios) = scaling.get("consecutive_ratios").and_then(J::as_arr) {
        for item in ratios {
            lines.push(format!(
                "| {} -> {} | {} | {} |",
                py_str(item.get("from")),
                py_str(item.get("to")),
                py_str(item.get("rss_ratio")),
                py_str(item.get("local_exponent")),
            ));
        }
    }
    lines.push(String::new());
    lines.push("### Why a fixed extrapolation is not a measurement".to_string());
    lines.push(String::new());
    let extra = report
        .get("extrapolation_honesty")
        .cloned()
        .unwrap_or(J::Null);
    lines.push(get_str(&extra, "explanation").unwrap_or("").to_string());
    lines.push(String::new());
    lines.push(
        "Illustrative ratios only (explicitly **hypothetical, unmeasured**; not an".to_string(),
    );
    lines.push("RSA memory prediction and not an absolute memory value):".to_string());
    lines.push(String::new());
    lines.push(
        "| width | ratio vs n=9 (fitted slope) | ratio vs n=9 (local exponent 8->9) | status |"
            .to_string(),
    );
    lines.push("|---:|---:|---:|---|".to_string());
    if let Some(items) = extra.get("illustrative_ratios_only").and_then(J::as_arr) {
        for item in items {
            lines.push(format!(
                "| {} | {} | {} | {} |",
                py_str(item.get("width")),
                py_str(item.get("ratio_vs_width_9_using_fitted_slope_2_828396")),
                py_str(item.get("ratio_vs_width_9_using_local_exponent_3_904718")),
                py_str(item.get("status")),
            ));
        }
    }
    lines.push(String::new());
    lines.push(format!(
        "**RSA memory claim:** `{}` ({}).",
        py_str(extra.get("rsa_memory_claim")),
        py_str(extra.get("rsa_memory_claim_status")),
    ));
    lines.push(String::new());
    let pre = report.get("preloaded_image").cloned().unwrap_or(J::Null);
    lines.push("## Preloaded HOL image (XCII.706): load wall time only".to_string());
    lines.push(String::new());
    lines.push("| path | elapsed (s) | peak RSS (kB) |".to_string());
    lines.push("|---|---:|---:|".to_string());
    lines.push(format!(
        "| baseline committed helper load | {} | {} |",
        py_str(pre.get("baseline_commit_helper_load_elapsed_s")),
        comma_i64(get_i64(&pre, "baseline_commit_helper_load_peak_rss_kb").unwrap_or(0)),
    ));
    lines.push(format!(
        "| preloaded image | {} | {} |",
        py_str(pre.get("preloaded_image_elapsed_s")),
        comma_i64(get_i64(&pre, "preloaded_image_peak_rss_kb").unwrap_or(0)),
    ));
    lines.push(String::new());
    lines.push(format!(
        "Elapsed ratio `{}` (`{}` s saved). Peak RSS difference `{}` kB. {}. {}.",
        py_str(pre.get("elapsed_ratio_baseline_over_preloaded")),
        py_str(pre.get("elapsed_saved_s")),
        py_str(pre.get("peak_rss_difference_kb")),
        get_str(&pre, "interpretation").unwrap_or(""),
        get_str(&pre, "scope_note").unwrap_or(""),
    ));
    lines.push(String::new());
    let proto = report
        .get("compact_certificate_prototype")
        .cloned()
        .unwrap_or(J::Null);
    lines.push(
        "## Compact per-limb certificate prototype (structural, not kernel proof)".to_string(),
    );
    lines.push(String::new());
    lines.push(format!(
        "Scope: {}.",
        get_str(&proto, "classification").unwrap_or("")
    ));
    lines.push(String::new());
    lines.push("| width | local steps | links | serialized bytes | lines | max live boundaries | retained derived theorems |".to_string());
    lines.push("|---:|---:|---:|---:|---:|---:|---:|".to_string());
    if let Some(widths) = proto.get("widths").and_then(J::as_arr) {
        for row in widths {
            let width = get_i64(row, "width").unwrap_or(0);
            let tag = if width <= 9 { "concrete" } else { "structural" };
            lines.push(format!(
                "| {} ({tag}) | {} | {} | {} | {} | {} | {} |",
                width,
                py_str(row.get("local_steps")),
                py_str(row.get("links")),
                py_str(row.get("serialized_bytes")),
                py_str(row.get("serialized_lines")),
                py_str(row.get("max_live_boundaries")),
                py_str(row.get("retained_derived_theorems")),
            ));
        }
    }
    lines.push(String::new());
    lines.push("Refusal demonstrations:".to_string());
    lines.push(String::new());
    if let Some(refusals) = proto.get("refusal_demonstrations").and_then(J::as_obj) {
        let mut sorted: Vec<&(String, J)> = refusals.iter().collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, value) in sorted {
            lines.push(format!("- `{key}`: `{}`", py_str(Some(value))));
        }
    }
    lines.push(String::new());
    let boundary = report.get("arith_boundary").cloned().unwrap_or(J::Null);
    lines.push("## Arithmetic boundary audit (`src/bin/arith_boundary.rs`)".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Check: `{}`; refusals: `{}`.",
        py_str(boundary.get("check")),
        boundary
            .get("refusals")
            .and_then(J::as_arr)
            .map(|a| a.len())
            .unwrap_or(0)
    ));
    lines.push(String::new());
    let emit = boundary.get("emit").cloned().unwrap_or(J::Null);
    lines.push(format!(
        "`src/tools/emit.rs`: lines `{}`, bytes `{}`, raw string blocks `{}` (`{}` B), opaque proof-string blocks `{}` (`{}` B), `macro_rules!` `{}`.",
        py_str(emit.get("lines")),
        py_str(emit.get("bytes")),
        py_str(emit.get("raw_string_blocks")),
        py_str(emit.get("raw_string_bytes")),
        py_str(emit.get("proof_string_blocks")),
        py_str(emit.get("proof_string_bytes")),
        py_str(emit.get("macro_rules")),
    ));
    lines.push(String::new());
    lines.push("| dedicated module | lines | bytes | raw blocks | proof blocks | proof bytes | pub const &str | macro_rules |".to_string());
    lines.push("|---|---:|---:|---:|---:|---:|---:|---:|".to_string());
    if let Some(modules) = boundary.get("dedicated_modules").and_then(J::as_obj) {
        for (path, item) in modules {
            lines.push(format!(
                "| `{path}` | {} | {} | {} | {} | {} | {} | {} |",
                py_str(item.get("lines")),
                py_str(item.get("bytes")),
                py_str(item.get("raw_string_blocks")),
                py_str(item.get("proof_string_blocks")),
                py_str(item.get("proof_string_bytes")),
                py_str(item.get("pub_const_str")),
                py_str(item.get("macro_rules")),
            ));
        }
    }
    lines.push(String::new());
    let all = boundary.get("arith_derive_all").cloned().unwrap_or(J::Null);
    lines.push(format!(
        "All `arith_derive` files: `{}` files, `{}` lines, `{}` bytes, proof-string blocks `{}`.",
        py_str(all.get("files")),
        py_str(all.get("lines")),
        py_str(all.get("bytes")),
        py_str(all.get("proof_string_blocks")),
    ));
    lines.push(String::new());
    lines.push("## Sources and digests".to_string());
    lines.push(String::new());
    lines.push("| path | role | bytes | sha256 |".to_string());
    lines.push("|---|---|---:|---|".to_string());
    if let Some(sources) = report.get("sources").and_then(J::as_arr) {
        for src in sources {
            lines.push(format!(
                "| `{}` | {} | {} | `{}` |",
                py_str(src.get("path")),
                py_str(src.get("role")),
                py_str(src.get("bytes")),
                py_str(src.get("sha256")),
            ));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_json(report: &J) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let mut check = false;
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: experiment_xcii708_report [-h] [--check]");
                return 0;
            }
            "--check" => check = true,
            other => {
                eprintln!("experiment_xcii708_report: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let report = match build_report(&root) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let json_text = render_json(&report);
    let md_text = render_md(&report);
    let here = root.join("research/experiments/xcii708");
    let json_out = here.join("report.json");
    let md_out = here.join("report.md");
    if check {
        let mut ok = true;
        for (path, expected) in [(&json_out, &json_text), (&md_out, &md_text)] {
            let matches = fs::read_to_string(path)
                .map(|text| text == *expected)
                .unwrap_or(false);
            if !matches {
                eprintln!("xcii708 report: MISMATCH {}", rel(&root, path));
                ok = false;
            }
        }
        if !ok {
            return 1;
        }
        println!("report: OK {} {}", json_out.display(), md_out.display());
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
    println!("report: wrote {} {}", json_out.display(), md_out.display());
    0
}
