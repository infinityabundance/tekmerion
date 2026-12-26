//! Mathematical dependency-compression metrics (T11.120.12).
//! **Not on the verdict path.**
//!
//! Deterministic derived metric report over committed repository files only.
//! Every denominator is named and counted from the committed source named in
//! `inputs`; missing or renamed inputs fail closed.  No protected `.bench`
//! proof path, answer text, network or Python runtime is used.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::json;
use crate::tools::measurement_util::PValue;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.math-dependency-compression-metrics/1";
pub const TASK: &str = "T11.120.12";
pub const DEFAULT_JSON_REL: &str = "research/axis-a/math-dependency-compression-metrics.json";
pub const DEFAULT_MD_REL: &str = "research/axis-a/math-dependency-compression-metrics.md";
pub const CONSTRUCTION_RECORDS_REL: &str = "research/axis-a/construction-records";

pub const REQUIRED_INPUTS: [&str; 10] = [
    "research/axis-a/coverage.csv",
    "research/axis-a/coverage-summary.json",
    "research/axis-a/template-provenance.json",
    "research/axis-a/template-provenance-rows.json",
    "research/axis-a/kernel-lemmas.json",
    "research/axis-a/conservation-lemmas.json",
    "research/axis-a/answer-self-containment.json",
    "research/axis-a/marginal-cost.json",
    "research/axis-a/clean-provenance-status.json",
    "src/tools/arith_derive/pass_close_primitives.rs",
];

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn read_required(root: &Path, rel: &str) -> Result<(Vec<u8>, String), String> {
    let path = root.join(rel);
    let bytes = fs::read(&path).map_err(|error| format!("missing-input: {rel}: {error}"))?;
    let digest = sha256::hex(&bytes);
    Ok((bytes, digest))
}

fn read_pv(root: &Path, rel: &str) -> Result<(PValue, String), String> {
    let (bytes, digest) = read_required(root, rel)?;
    let doc = json::parse_exact(&bytes).map_err(|error| format!("{rel}: invalid JSON: {error}"))?;
    Ok((PValue::from_json(&doc), digest))
}

fn get_i64(v: &PValue, key: &str, ctx: &str) -> Result<i64, String> {
    v.get(key)
        .and_then(PValue::as_i64)
        .ok_or_else(|| format!("{ctx}: missing integer field {key}"))
}

fn ratio_string(num: i128, den: i128, decimals: u32) -> Result<String, String> {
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

fn decimal_to_scaled(text: &str, decimals: u32) -> Result<i128, String> {
    let trimmed = text.trim();
    let (int_part, frac_part) = match trimmed.split_once('.') {
        Some((a, b)) => (a, b),
        None => (trimmed, ""),
    };
    if int_part.is_empty()
        || !int_part.chars().all(|c| c.is_ascii_digit())
        || !frac_part.chars().all(|c| c.is_ascii_digit())
        || frac_part.len() > decimals as usize
    {
        return Err(format!("cannot parse decimal {text:?} at scale {decimals}"));
    }
    let mut digits = format!("{int_part}{frac_part}");
    while digits.len() < int_part.len() + decimals as usize {
        digits.push('0');
    }
    digits
        .parse::<i128>()
        .map_err(|e| format!("decimal overflow {text:?}: {e}"))
}

fn pv_str(v: &PValue, key: &str, ctx: &str) -> Result<String, String> {
    v.get_str(key)
        .map(str::to_string)
        .ok_or_else(|| format!("{ctx}: missing string field {key}"))
}

fn pv_obj<'a>(v: &'a PValue, key: &str, ctx: &str) -> Result<&'a PValue, String> {
    v.get(key)
        .filter(|x| x.as_obj().is_some())
        .ok_or_else(|| format!("{ctx}: missing object field {key}"))
}

fn pv_arr<'a>(v: &'a PValue, key: &str, ctx: &str) -> Result<&'a [PValue], String> {
    v.get(key)
        .and_then(PValue::as_arr)
        .ok_or_else(|| format!("{ctx}: missing array field {key}"))
}

fn sorted_json_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(dir).map_err(|error| format!("missing-input: {}: {error}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        .collect();
    paths.sort();
    Ok(paths)
}

struct RecordSummary {
    records: i64,
    methods: BTreeMap<String, i64>,
    emitter_reproduces_true: i64,
    hand_choice_count_sum: i64,
    routine_specific_hand_authored_texts_sum: i64,
    still_hand_supplied_sum: i64,
    with_hand_choices: i64,
}

fn load_record_summary(records: &[(String, PValue)]) -> Result<RecordSummary, String> {
    let mut summary = RecordSummary {
        records: records.len() as i64,
        methods: BTreeMap::new(),
        emitter_reproduces_true: 0,
        hand_choice_count_sum: 0,
        routine_specific_hand_authored_texts_sum: 0,
        still_hand_supplied_sum: 0,
        with_hand_choices: 0,
    };
    for (name, doc) in records {
        let method = pv_str(doc, "method", name)?;
        *summary.methods.entry(method).or_insert(0) += 1;
        if doc.get_bool("emitter_reproduces") == Some(true) {
            summary.emitter_reproduces_true += 1;
        }
        if let Some(choices) = doc.get("hand_choices").filter(|v| v.as_obj().is_some()) {
            summary.with_hand_choices += 1;
            summary.hand_choice_count_sum +=
                get_i64(choices, "count", &format!("{name}.hand_choices"))?;
            if let Some(value) = choices
                .get("routine_specific_hand_authored_texts")
                .and_then(PValue::as_i64)
            {
                summary.routine_specific_hand_authored_texts_sum += value;
            }
            if let Some(value) = choices.get("still_hand_supplied").and_then(PValue::as_i64) {
                summary.still_hand_supplied_sum += value;
            }
        }
    }
    Ok(summary)
}

fn load_construction_records(
    root: &Path,
    rel_dir: &str,
) -> Result<(Vec<(String, PValue)>, Vec<PValue>), String> {
    let dir = root.join(rel_dir);
    let paths = sorted_json_files(&dir)?;
    let mut records = Vec::new();
    let mut inputs = Vec::new();
    for path in paths {
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if !name.ends_with(".construction.json") {
            continue;
        }
        let bytes = fs::read(&path).map_err(|error| format!("missing-input: {name}: {error}"))?;
        let rel = format!("{rel_dir}/{name}");
        inputs.push(PValue::obj(vec![
            ("path", PValue::str(rel.clone())),
            ("sha256", PValue::str(sha256::hex(&bytes))),
        ]));
        let doc =
            json::parse_exact(&bytes).map_err(|error| format!("{rel}: invalid JSON: {error}"))?;
        records.push((rel, PValue::from_json(&doc)));
    }
    if records.is_empty() {
        return Err(format!(
            "missing-input: {rel_dir} has no *.construction.json records"
        ));
    }
    Ok((records, inputs))
}

fn load_dev_construction_records(
    root: &Path,
) -> Result<(Vec<(String, PValue)>, Vec<PValue>), String> {
    let mut records = Vec::new();
    let mut inputs = Vec::new();
    for corpus in ["cmul", "cmul-real", "mod", "mont", "tomont", "tomont-real"] {
        let rel_dir = format!("research/dev-corpus/{corpus}/construction-records");
        let dir = root.join(&rel_dir);
        if !dir.is_dir() {
            continue;
        }
        let paths = sorted_json_files(&dir)?;
        for path in paths {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if !name.ends_with(".construction.json") {
                continue;
            }
            let bytes = fs::read(&path)
                .map_err(|error| format!("missing-input: {rel_dir}/{name}: {error}"))?;
            let rel = format!("{rel_dir}/{name}");
            inputs.push(PValue::obj(vec![
                ("path", PValue::str(rel.clone())),
                ("sha256", PValue::str(sha256::hex(&bytes))),
            ]));
            let doc = json::parse_exact(&bytes)
                .map_err(|error| format!("{rel}: invalid JSON: {error}"))?;
            records.push((rel, PValue::from_json(&doc)));
        }
    }
    if records.is_empty() {
        return Err("missing-input: no dev-corpus construction records".to_string());
    }
    Ok((records, inputs))
}

fn count_pass_close_primitives(text: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("pub const ") else {
            continue;
        };
        let Some((name, after)) = rest.split_once(':') else {
            continue;
        };
        if after.trim_start().starts_with("&str") {
            let name = name.trim();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
            {
                names.push(name.to_string());
            }
        }
    }
    names.sort();
    names.dedup();
    Ok(names)
}

fn names_of(v: &PValue, key: &str, field: &str, ctx: &str) -> Result<Vec<String>, String> {
    let items = pv_arr(v, key, ctx)?;
    let mut names = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let name = item
            .get_str(field)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("{ctx}: {key}[{index}].{field} is missing"))?;
        names.push(name.to_string());
    }
    names.sort();
    names.dedup();
    Ok(names)
}

pub fn build_report(root: &Path) -> Result<PValue, String> {
    let mut inputs: Vec<PValue> = Vec::new();
    // Coverage ledger (derived count, not the summary alone).
    let (coverage_bytes, coverage_sha) = read_required(root, "research/axis-a/coverage.csv")?;
    inputs.push(PValue::obj(vec![
        ("path", PValue::str("research/axis-a/coverage.csv")),
        ("sha256", PValue::str(coverage_sha)),
    ]));
    let coverage_text = std::str::from_utf8(&coverage_bytes)
        .map_err(|_| "research/axis-a/coverage.csv: not UTF-8".to_string())?;
    let coverage_rows = csv::parse_dicts(coverage_text)?;
    let accepted_rows: Vec<&BTreeMap<String, String>> = coverage_rows
        .iter()
        .filter(|row| row.get("status").map(String::as_str) == Some("official_accepted"))
        .collect();
    let accepted = accepted_rows.len() as i64;
    let total_tasks = coverage_rows.len() as i64;
    if total_tasks == 0 {
        return Err("research/axis-a/coverage.csv: no coverage rows".to_string());
    }
    let (coverage_summary, summary_sha) = read_pv(root, "research/axis-a/coverage-summary.json")?;
    inputs.push(PValue::obj(vec![
        ("path", PValue::str("research/axis-a/coverage-summary.json")),
        ("sha256", PValue::str(summary_sha)),
    ]));
    let summary_total = get_i64(&coverage_summary, "total", "coverage-summary")?;
    let summary_accepted = get_i64(&coverage_summary, "official_accepted", "coverage-summary")?;
    if summary_total != total_tasks || summary_accepted != accepted {
        return Err(format!(
            "coverage-summary disagrees with coverage.csv: total={summary_total} vs {total_tasks}, accepted={summary_accepted} vs {accepted}"
        ));
    }

    let (template_doc, template_sha) = read_pv(root, "research/axis-a/template-provenance.json")?;
    inputs.push(PValue::obj(vec![
        (
            "path",
            PValue::str("research/axis-a/template-provenance.json"),
        ),
        ("sha256", PValue::str(template_sha)),
    ]));
    let template_counts = pv_obj(&template_doc, "counts", "template-provenance")?;
    let templates_total = get_i64(
        template_counts,
        "templates_total",
        "template-provenance.counts",
    )?;
    let const_templates = get_i64(
        template_counts,
        "const_templates",
        "template-provenance.counts",
    )?;
    let dynamic_templates = get_i64(
        template_counts,
        "dynamic_templates",
        "template-provenance.counts",
    )?;
    let consulted_templates = get_i64(
        template_counts,
        "consulted_proof_derived",
        "template-provenance.counts",
    )?;
    let accepted_by_template = template_doc
        .get("accepted_rows_by_template")
        .and_then(PValue::as_obj)
        .ok_or_else(|| "template-provenance: accepted_rows_by_template missing".to_string())?;
    let templates_with_accepted_rows = accepted_by_template
        .iter()
        .filter(|(_, rows)| rows.as_arr().map(|a| !a.is_empty()).unwrap_or(false))
        .count() as i64;

    let (template_rows_doc, template_rows_sha) =
        read_pv(root, "research/axis-a/template-provenance-rows.json")?;
    inputs.push(PValue::obj(vec![
        (
            "path",
            PValue::str("research/axis-a/template-provenance-rows.json"),
        ),
        ("sha256", PValue::str(template_rows_sha)),
    ]));
    let template_rows = pv_arr(&template_rows_doc, "rows", "template-provenance-rows")?;
    if template_rows.len() as i64 != accepted {
        return Err(format!(
            "template-provenance-rows has {} rows, coverage accepted is {accepted}",
            template_rows.len()
        ));
    }

    let (kernel_doc, kernel_sha) = read_pv(root, "research/axis-a/kernel-lemmas.json")?;
    inputs.push(PValue::obj(vec![
        ("path", PValue::str("research/axis-a/kernel-lemmas.json")),
        ("sha256", PValue::str(kernel_sha)),
    ]));
    let kernel_names = names_of(&kernel_doc, "lemmas", "id", "kernel-lemmas")?;
    let mul_library_lemmas = kernel_doc
        .get("mul_library")
        .and_then(|v| v.get("lemmas"))
        .and_then(PValue::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);

    let (conservation_doc, conservation_sha) =
        read_pv(root, "research/axis-a/conservation-lemmas.json")?;
    inputs.push(PValue::obj(vec![
        (
            "path",
            PValue::str("research/axis-a/conservation-lemmas.json"),
        ),
        ("sha256", PValue::str(conservation_sha)),
    ]));
    let conservation_names = names_of(&conservation_doc, "lemmas", "name", "conservation-lemmas")?;

    let (primitive_text_bytes, primitive_sha) =
        read_required(root, "src/tools/arith_derive/pass_close_primitives.rs")?;
    inputs.push(PValue::obj(vec![
        (
            "path",
            PValue::str("src/tools/arith_derive/pass_close_primitives.rs"),
        ),
        ("sha256", PValue::str(primitive_sha)),
    ]));
    let primitive_text = std::str::from_utf8(&primitive_text_bytes)
        .map_err(|_| "pass_close_primitives.rs: not UTF-8".to_string())?;
    let pass_names = count_pass_close_primitives(primitive_text)?;
    let general_primitives =
        (pass_names.len() + kernel_names.len() + conservation_names.len()) as i64;

    let (self_doc, self_sha) = read_pv(root, "research/axis-a/answer-self-containment.json")?;
    inputs.push(PValue::obj(vec![
        (
            "path",
            PValue::str("research/axis-a/answer-self-containment.json"),
        ),
        ("sha256", PValue::str(self_sha)),
    ]));
    let self_summary = pv_obj(&self_doc, "summary", "answer-self-containment")?;
    let scanned_rows = get_i64(
        self_summary,
        "scanned_rows",
        "answer-self-containment.summary",
    )?;
    let self_contained_rows = get_i64(
        self_summary,
        "self_contained_rows",
        "answer-self-containment.summary",
    )?;
    let unbound_rows = get_i64(
        self_summary,
        "unbound_rows",
        "answer-self-containment.summary",
    )?;
    if scanned_rows != accepted || self_contained_rows + unbound_rows != accepted {
        return Err(format!(
            "answer-self-containment summary disagrees with accepted rows: scanned={scanned_rows} self={self_contained_rows} unbound={unbound_rows} accepted={accepted}"
        ));
    }

    let (marginal_doc, marginal_sha) = read_pv(root, "research/axis-a/marginal-cost.json")?;
    inputs.push(PValue::obj(vec![
        ("path", PValue::str("research/axis-a/marginal-cost.json")),
        ("sha256", PValue::str(marginal_sha)),
    ]));
    let current_summary = pv_obj(&marginal_doc, "current_summary", "marginal-cost")?;
    let sessions_total = pv_obj(
        current_summary,
        "measured_sessions_total",
        "marginal-cost.current_summary",
    )?;
    let kernel_sessions = get_i64(sessions_total, "kernel_sessions", "measured_sessions_total")?;
    let elapsed_s_str = pv_str(sessions_total, "elapsed_s", "measured_sessions_total")?;
    let elapsed_micro = decimal_to_scaled(&elapsed_s_str, 6)?;

    let windows = pv_arr(&marginal_doc, "windows", "marginal-cost")?;
    let mut linked_elapsed_micro: i128 = 0;
    let mut linked_sessions: i64 = 0;
    let mut linked_rows: i64 = 0;
    let mut linked_window_ids: Vec<String> = Vec::new();
    for window in windows {
        let linked = pv_obj(window, "construction_linked", "marginal-cost.window")?;
        let rows = get_i64(linked, "linked_rows", "construction_linked")?;
        if rows <= 0 {
            continue;
        }
        let id = pv_str(window, "id", "marginal-cost.window")?;
        linked_elapsed_micro +=
            decimal_to_scaled(&pv_str(linked, "elapsed_s", "construction_linked")?, 6)?;
        linked_sessions += get_i64(linked, "kernel_sessions", "construction_linked")?;
        linked_rows += rows;
        linked_window_ids.push(id);
    }

    let (clean_doc, clean_sha) = read_pv(root, "research/axis-a/clean-provenance-status.json")?;
    inputs.push(PValue::obj(vec![
        (
            "path",
            PValue::str("research/axis-a/clean-provenance-status.json"),
        ),
        ("sha256", PValue::str(clean_sha)),
    ]));
    let clean_counts = pv_obj(&clean_doc, "counts", "clean-provenance-status")?;
    let clean_included = get_i64(
        clean_counts,
        "included_rows",
        "clean-provenance-status.counts",
    )?;
    let official_accepted_rows = get_i64(
        clean_counts,
        "official_accepted_rows",
        "clean-provenance-status.counts",
    )?;
    if official_accepted_rows != accepted {
        return Err(format!(
            "clean-provenance-status official_accepted_rows={official_accepted_rows} != coverage accepted={accepted}"
        ));
    }

    let (official_records, mut record_inputs) =
        load_construction_records(root, CONSTRUCTION_RECORDS_REL)?;
    inputs.append(&mut record_inputs);
    let official_record_summary = load_record_summary(&official_records)?;
    let (dev_records, mut dev_record_inputs) = load_dev_construction_records(root)?;
    inputs.append(&mut dev_record_inputs);
    let dev_record_summary = load_record_summary(&dev_records)?;
    inputs.sort_by(|a, b| {
        a.get_str("path")
            .unwrap_or("")
            .cmp(b.get_str("path").unwrap_or(""))
    });

    let l_math = ratio_string(accepted as i128, templates_total as i128, 6)?;
    let l_math_used = ratio_string(accepted as i128, templates_with_accepted_rows as i128, 6)?;
    let l_math_projection = ratio_string(898, templates_total as i128, 6)?;
    let obligations_per_primitive = ratio_string(accepted as i128, general_primitives as i128, 6)?;
    let obligations_per_primitive_projection = ratio_string(898, general_primitives as i128, 6)?;
    let sessions_per_obligation = ratio_string(kernel_sessions as i128, accepted as i128, 6)?;
    let elapsed_per_obligation = ratio_string(elapsed_micro, accepted as i128 * 1_000_000, 6)?;
    let linked_sessions_per_obligation =
        ratio_string(linked_sessions as i128, linked_rows as i128, 6)?;
    let linked_elapsed_per_obligation =
        ratio_string(linked_elapsed_micro, linked_rows as i128 * 1_000_000, 6)?;
    let strict_coverage = ratio_string(self_contained_rows as i128, total_tasks as i128, 6)?;
    let strict_coverage_percent =
        ratio_string(self_contained_rows as i128 * 100, total_tasks as i128, 6)?;
    let strict_of_accepted = ratio_string(self_contained_rows as i128, accepted as i128, 6)?;
    let clean_coverage = ratio_string(clean_included as i128, total_tasks as i128, 6)?;
    let clean_of_accepted = ratio_string(clean_included as i128, accepted as i128, 6)?;

    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(TASK)),
        (
            "scope",
            PValue::str(
                "Deterministic derived metric over committed repository files only. It makes no coverage, synthesis, admission or soundness claim; denominators are counted from the named inputs and every limitation is explicit.",
            ),
        ),
        (
            "inputs",
            PValue::Arr(inputs),
        ),
        (
            "definitions",
            PValue::obj(vec![
                (
                    "supported_obligations",
                    PValue::str("Count of research/axis-a/coverage.csv rows with status == official_accepted."),
                ),
                (
                    "specialised_construction_rules",
                    PValue::str("Count of templates_total in research/axis-a/template-provenance.json (const + dynamic named emitter templates). templates_with_accepted_rows is reported as a sensitivity denominator."),
                ),
                (
                    "routine_specific_proof_text",
                    PValue::str(format!(
                        "Sum of hand_choices.routine_specific_hand_authored_texts in the committed construction records, reported separately for the {} official accepted records and the {} dev-corpus records.",
                        official_record_summary.records, dev_record_summary.records
                    )),
                ),
                (
                    "general_certified_primitives",
                    PValue::str("The three committed inventories in marginal-cost.json: pub const NAME: &str declarations in src/tools/arith_derive/pass_close_primitives.rs plus lemmas[].id in research/axis-a/kernel-lemmas.json plus lemmas[].name in research/axis-a/conservation-lemmas.json. mul_library lemmas are reported separately and not in this denominator."),
                ),
                (
                    "obligations_per_primitive",
                    PValue::str("N_supported_obligations / N_general_certified_primitives."),
                ),
                (
                    "private_corpus_success",
                    PValue::str("Committed private dev-corpus construction records with emitter_reproduces == true divided by all committed dev-corpus construction records. The denominator is the 5 private-corpus records only; success outside the sealed/private corpus remains 0 and no broader unfamiliar-population or external-generalisation claim is made."),
                ),
                (
                    "construction_effort_per_obligation",
                    PValue::str("Aggregate: measured_sessions_total in research/axis-a/marginal-cost.json divided by N_supported_obligations. Construction-linked sample: summed construction_linked elapsed_s / kernel_sessions of windows with linked_rows > 0 divided by summed linked_rows."),
                ),
                (
                    "strictly_admissible_coverage",
                    PValue::str("answer-self-containment.json self_contained_rows divided by coverage.csv total rows (primary) and by official_accepted rows (secondary). clean-provenance-status included_rows is reported separately."),
                ),
            ]),
        ),
        (
            "metrics",
            PValue::obj(vec![
                (
                    "L_math",
                    PValue::str(l_math.clone()),
                ),
                (
                    "L_math_inputs",
                    PValue::obj(vec![
                        ("N_supported_obligations", PValue::int(accepted)),
                        (
                            "N_specialised_construction_rules",
                            PValue::int(templates_total),
                        ),
                        (
                            "N_specialised_construction_rules_used",
                            PValue::int(templates_with_accepted_rows),
                        ),
                        (
                            "L_math_with_used_rules_denominator",
                            PValue::str(l_math_used),
                        ),
                    ]),
                ),
                (
                    "routine_specific_proof_text",
                    PValue::obj(vec![
                        (
                            "official_records",
                            PValue::obj(vec![
                                ("records_total", PValue::int(official_record_summary.records)),
                                (
                                    "records_with_hand_choices",
                                    PValue::int(official_record_summary.with_hand_choices),
                                ),
                                (
                                    "routine_specific_hand_authored_texts_sum",
                                    PValue::int(
                                        official_record_summary
                                            .routine_specific_hand_authored_texts_sum,
                                    ),
                                ),
                                (
                                    "hand_choice_count_sum",
                                    PValue::int(official_record_summary.hand_choice_count_sum),
                                ),
                                (
                                    "still_hand_supplied_sum",
                                    PValue::int(official_record_summary.still_hand_supplied_sum),
                                ),
                                (
                                    "methods",
                                    PValue::Obj(
                                        official_record_summary
                                            .methods
                                            .iter()
                                            .map(|(k, v)| (k.clone(), PValue::int(*v)))
                                            .collect(),
                                    ),
                                ),
                            ]),
                        ),
                        (
                            "dev_corpus_records",
                            PValue::obj(vec![
                                ("records_total", PValue::int(dev_record_summary.records)),
                                (
                                    "routine_specific_hand_authored_texts_sum",
                                    PValue::int(
                                        dev_record_summary
                                            .routine_specific_hand_authored_texts_sum,
                                    ),
                                ),
                                (
                                    "hand_choice_count_sum",
                                    PValue::int(dev_record_summary.hand_choice_count_sum),
                                ),
                                (
                                    "still_hand_supplied_sum",
                                    PValue::int(dev_record_summary.still_hand_supplied_sum),
                                ),
                            ]),
                        ),
                    ]),
                ),
                (
                    "specialised_mathematical_rules",
                    PValue::obj(vec![
                        ("templates_total", PValue::int(templates_total)),
                        ("const_templates", PValue::int(const_templates)),
                        ("dynamic_templates", PValue::int(dynamic_templates)),
                        (
                            "consulted_proof_derived_templates",
                            PValue::int(consulted_templates),
                        ),
                        (
                            "templates_with_accepted_rows",
                            PValue::int(templates_with_accepted_rows),
                        ),
                    ]),
                ),
                (
                    "general_certified_primitives",
                    PValue::obj(vec![
                        ("total_count", PValue::int(general_primitives)),
                        ("pass_close_const_str", PValue::int(pass_names.len() as i64)),
                        ("kernel_lemmas", PValue::int(kernel_names.len() as i64)),
                        (
                            "conservation_lemmas",
                            PValue::int(conservation_names.len() as i64),
                        ),
                        (
                            "additional_mul_library_lemmas_not_in_denominator",
                            PValue::int(mul_library_lemmas),
                        ),
                    ]),
                ),
                (
                    "obligations_per_primitive",
                    PValue::str(obligations_per_primitive.clone()),
                ),
                (
                    "private_corpus_success",
                    PValue::obj(vec![
                        (
                            "num",
                            PValue::int(dev_record_summary.emitter_reproduces_true),
                        ),
                        ("den", PValue::int(dev_record_summary.records)),
                        (
                            "value",
                            PValue::str(ratio_string(
                                dev_record_summary.emitter_reproduces_true as i128,
                                dev_record_summary.records as i128,
                                6,
                            )?),
                        ),
                        ("outside_private_corpus_success", PValue::int(0)),
                        (
                            "outside_private_corpus_note",
                            PValue::str("No success outside the sealed/private corpus is measured or claimed; external unfamiliar-implementation success remains 0."),
                        ),
                        (
                            "official_construction_records_num",
                            PValue::int(official_record_summary.emitter_reproduces_true),
                        ),
                        (
                            "official_construction_records_den",
                            PValue::int(official_record_summary.records),
                        ),
                    ]),
                ),
                (
                    "construction_effort_per_obligation",
                    PValue::obj(vec![
                        (
                            "aggregate",
                            PValue::obj(vec![
                                (
                                    "kernel_sessions",
                                    PValue::obj(vec![
                                        ("numerator", PValue::int(kernel_sessions)),
                                        ("denominator", PValue::int(accepted)),
                                        ("value", PValue::str(sessions_per_obligation)),
                                    ]),
                                ),
                                (
                                    "elapsed_s",
                                    PValue::obj(vec![
                                        ("numerator", PValue::str(elapsed_s_str)),
                                        ("denominator", PValue::int(accepted)),
                                        ("value", PValue::str(elapsed_per_obligation.clone())),
                                    ]),
                                ),
                            ]),
                        ),
                        (
                            "construction_linked_sample",
                            PValue::obj(vec![
                                ("linked_rows", PValue::int(linked_rows)),
                                ("kernel_sessions", PValue::int(linked_sessions)),
                                (
                                    "elapsed_s",
                                    PValue::str(ratio_string(linked_elapsed_micro, 1_000_000, 6)?),
                                ),
                                (
                                    "kernel_sessions_per_obligation",
                                    PValue::str(linked_sessions_per_obligation),
                                ),
                                (
                                    "elapsed_s_per_obligation",
                                    PValue::str(linked_elapsed_per_obligation.clone()),
                                ),
                                (
                                    "windows",
                                    PValue::Arr(
                                        linked_window_ids
                                            .iter()
                                            .map(|s| PValue::str(s.clone()))
                                            .collect(),
                                    ),
                                ),
                            ]),
                        ),
                    ]),
                ),
                (
                    "strictly_admissible_coverage",
                    PValue::obj(vec![
                        (
                            "strict_self_contained_accepted",
                            PValue::int(self_contained_rows),
                        ),
                        ("unbound_accepted", PValue::int(unbound_rows)),
                        ("official_accepted", PValue::int(accepted)),
                        ("coverage_total", PValue::int(total_tasks)),
                        (
                            "value_over_total",
                            PValue::str(strict_coverage.clone()),
                        ),
                        (
                            "percent_over_total",
                            PValue::str(format!("{strict_coverage_percent}%")),
                        ),
                        (
                            "value_over_accepted",
                            PValue::str(strict_of_accepted.clone()),
                        ),
                        (
                            "clean_provenance_included_rows",
                            PValue::int(clean_included),
                        ),
                        (
                            "clean_provenance_value_over_total",
                            PValue::str(clean_coverage),
                        ),
                        (
                            "clean_provenance_value_over_accepted",
                            PValue::str(clean_of_accepted),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "desired_trajectories",
            PValue::obj(vec![
                (
                    "target_coverage",
                    PValue::str(format!(
                        "898/898 official_accepted tasks (current {accepted}/{total_tasks})"
                    )),
                ),
                (
                    "L_math",
                    PValue::obj(vec![
                        ("direction", PValue::str("increase")),
                        ("current", PValue::str(l_math)),
                        (
                            "mechanical_projection_at_898_holding_81_rules",
                            PValue::str(l_math_projection),
                        ),
                        (
                            "note",
                            PValue::str("Projection is arithmetic only, not a forecast; the denominator must grow sublinearly with accepted obligations."),
                        ),
                    ]),
                ),
                (
                    "routine_specific_proof_text",
                    PValue::obj(vec![
                        ("direction", PValue::str("decrease to zero for new constructions")),
                        (
                            "current_official_records",
                            PValue::int(
                                official_record_summary.routine_specific_hand_authored_texts_sum,
                            ),
                        ),
                        (
                            "note",
                            PValue::str(format!(
                                "Only {} of {accepted} accepted rows have a committed construction record, so this is not a full-corpus count.",
                                official_record_summary.records
                            )),
                        ),
                    ]),
                ),
                (
                    "specialised_mathematical_rules",
                    PValue::obj(vec![
                        ("direction", PValue::str("sublinear growth relative to accepted obligations")),
                        ("current", PValue::int(templates_total)),
                    ]),
                ),
                (
                    "general_certified_primitives",
                    PValue::obj(vec![
                        ("direction", PValue::str("increase by certified reusable lemmas/constructions")),
                        ("current", PValue::int(general_primitives)),
                    ]),
                ),
                (
                    "obligations_per_primitive",
                    PValue::obj(vec![
                        ("direction", PValue::str("increase")),
                        ("current", PValue::str(obligations_per_primitive)),
                        (
                            "mechanical_projection_at_898_holding_26_primitives",
                            PValue::str(obligations_per_primitive_projection),
                        ),
                    ]),
                ),
                (
                    "private_corpus_success",
                    PValue::obj(vec![
                        (
                            "direction",
                            PValue::str("measure on a broader private corpus without claiming external unfamiliar success"),
                        ),
                        (
                            "current_committed_dev_construction_records",
                            PValue::str(format!(
                                "{}/{}",
                                dev_record_summary.emitter_reproduces_true,
                                dev_record_summary.records
                            )),
                        ),
                        (
                            "note",
                            PValue::str("Bounded to 5 private dev-corpus construction records; success outside the sealed/private corpus remains 0; not a generalisation claim."),
                        ),
                    ]),
                ),
                (
                    "construction_effort_per_obligation",
                    PValue::obj(vec![
                        ("direction", PValue::str("decrease")),
                        (
                            "current_aggregate_elapsed_s_per_obligation",
                            PValue::str(elapsed_per_obligation.clone()),
                        ),
                        (
                            "current_construction_linked_elapsed_s_per_obligation",
                            PValue::str(linked_elapsed_per_obligation.clone()),
                        ),
                    ]),
                ),
                (
                    "strictly_admissible_coverage",
                    PValue::obj(vec![
                        ("direction", PValue::str("increase toward 898/898 strict self-contained")),
                        (
                            "current_fraction",
                            PValue::str(strict_coverage),
                        ),
                        (
                            "current_percent",
                            PValue::str(format!("{strict_coverage_percent}%")),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "limitations",
            PValue::Arr(vec![
                PValue::str(format!(
                    "Supported obligations are the {accepted} official_accepted rows; the 898 target is the full benchmark denominator."
                )),
                PValue::str(format!(
                    "Specialised construction rules are the {templates_total} named templates in template-provenance.json, not every hand-authored line or proof step."
                )),
                PValue::str(format!(
                    "Routine-specific proof text is inventoried only for the {} official accepted construction records and {} dev-corpus records; the remaining accepted rows have no committed construction record.",
                    official_record_summary.records, dev_record_summary.records
                )),
                PValue::str("General certified primitives use the narrow three-inventory denominator (26); additional kernel mul_library lemmas (30) are reported separately and not counted."),
                PValue::str("Construction effort aggregates measured sessions across development history and is not per-row attributable; the construction-linked window sample covers only 5 accepted rows."),
                PValue::str("Private-corpus success is 5/5 over committed dev-corpus construction records only; success outside the sealed/private corpus remains 0 and no independent unfamiliar-population or external-generalisation claim is made."),
                PValue::str(format!(
                    "Strictly admissible coverage is the committed self-containment status ({self_contained_rows}/{total_tasks}) and is separate from the {accepted}/898 historical accepted ledger."
                )),
            ]),
        ),
    ]))
}

pub fn render_json(report: &PValue) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

pub fn render_markdown(report: &PValue) -> String {
    let metrics = report.get("metrics").cloned().unwrap_or(PValue::Null);
    let l = metrics.get_str("L_math").unwrap_or("?");
    let l_inputs = metrics
        .get("L_math_inputs")
        .cloned()
        .unwrap_or(PValue::Null);
    let n_obl = l_inputs
        .get("N_supported_obligations")
        .and_then(PValue::as_i64)
        .unwrap_or(0);
    let n_rules = l_inputs
        .get("N_specialised_construction_rules")
        .and_then(PValue::as_i64)
        .unwrap_or(0);
    let l_used = l_inputs
        .get_str("L_math_with_used_rules_denominator")
        .unwrap_or("?");
    let primitives = metrics
        .get("general_certified_primitives")
        .and_then(|v| v.get("total_count"))
        .and_then(PValue::as_i64)
        .unwrap_or(0);
    let opp = metrics.get_str("obligations_per_primitive").unwrap_or("?");
    let strict = metrics
        .get("strictly_admissible_coverage")
        .cloned()
        .unwrap_or(PValue::Null);
    let strict_total = strict
        .get_i64("strict_self_contained_accepted")
        .unwrap_or(0);
    let coverage_total = strict.get_i64("coverage_total").unwrap_or(0);
    let strict_pct = strict.get_str("percent_over_total").unwrap_or("?");
    let strict_over_accepted = strict.get_str("value_over_accepted").unwrap_or("?");
    let effort = metrics
        .get("construction_effort_per_obligation")
        .cloned()
        .unwrap_or(PValue::Null);
    let agg_sessions = effort
        .get("aggregate")
        .and_then(|v| v.get("kernel_sessions"))
        .and_then(|v| v.get_str("value"))
        .unwrap_or("?");
    let agg_elapsed = effort
        .get("aggregate")
        .and_then(|v| v.get("elapsed_s"))
        .and_then(|v| v.get_str("value"))
        .unwrap_or("?");
    let linked_rows = effort
        .get("construction_linked_sample")
        .and_then(|v| v.get("linked_rows"))
        .and_then(PValue::as_i64)
        .unwrap_or(0);
    let linked_elapsed = effort
        .get("construction_linked_sample")
        .and_then(|v| v.get_str("elapsed_s_per_obligation"))
        .unwrap_or("?");
    let routine = metrics
        .get("routine_specific_proof_text")
        .cloned()
        .unwrap_or(PValue::Null);
    let official_texts = routine
        .get("official_records")
        .and_then(|v| v.get("routine_specific_hand_authored_texts_sum"))
        .and_then(PValue::as_i64)
        .unwrap_or(0);
    let official_records = routine
        .get("official_records")
        .and_then(|v| v.get("records_total"))
        .and_then(PValue::as_i64)
        .unwrap_or(0);
    let private_corpus = metrics
        .get("private_corpus_success")
        .cloned()
        .unwrap_or(PValue::Null);
    let private_corpus_num = private_corpus.get_i64("num").unwrap_or(0);
    let private_corpus_den = private_corpus.get_i64("den").unwrap_or(0);
    let outside_private_corpus_success = private_corpus
        .get_i64("outside_private_corpus_success")
        .unwrap_or(0);
    let rules = metrics
        .get("specialised_mathematical_rules")
        .cloned()
        .unwrap_or(PValue::Null);
    let const_rules = rules.get_i64("const_templates").unwrap_or(0);
    let dynamic_rules = rules.get_i64("dynamic_templates").unwrap_or(0);
    let consulted = rules
        .get_i64("consulted_proof_derived_templates")
        .unwrap_or(0);
    let used_rules = rules.get_i64("templates_with_accepted_rows").unwrap_or(0);
    let mut out = String::new();
    out.push_str("# Mathematical dependency-compression metrics (T11.120.12)\n\n");
    out.push_str(&format!("- schema: `{SCHEMA}`\n"));
    out.push_str("- scope: derived metric over committed repository files only; no coverage, synthesis, admission or soundness claim.\n\n");
    out.push_str("## Derived values\n\n");
    out.push_str(&format!(
        "- `L_math = N_supported_obligations / N_specialised_construction_rules = {n_obl} / {n_rules} = {l}`\n"
    ));
    out.push_str(&format!(
        "- sensitivity with used templates denominator ({used_rules}): `{l_used}`\n"
    ));
    out.push_str(&format!(
        "- specialised mathematical rules: {n_rules} templates ({const_rules} const + {dynamic_rules} dynamic; {consulted} consulted-proof-derived)\n"
    ));
    out.push_str(&format!(
        "- general certified primitives: {primitives} (three committed inventories; mul_library lemmas reported separately)\n"
    ));
    out.push_str(&format!(
        "- obligations per primitive: `{n_obl} / {primitives} = {opp}`\n"
    ));
    out.push_str(&format!(
        "- routine-specific proof text: {official_texts} across {official_records} official accepted construction records\n"
    ));
    out.push_str(&format!(
        "- private-corpus success: {private_corpus_num}/{private_corpus_den} committed private dev-corpus construction records; success outside the sealed/private corpus remains {outside_private_corpus_success}\n"
    ));
    out.push_str(&format!(
        "- construction effort per obligation: aggregate {agg_sessions} kernel sessions and {agg_elapsed} s per accepted obligation; construction-linked sample ({linked_rows} rows) {linked_elapsed} s per obligation\n"
    ));
    out.push_str(&format!(
        "- strictly admissible coverage: {strict_total}/{coverage_total} = {strict_pct} of all tasks (and {strict_over_accepted} of official_accepted)\n\n"
    ));
    out.push_str("## Desired trajectories\n\n");
    if let Some(traj) = report.get("desired_trajectories").and_then(PValue::as_obj) {
        for (key, value) in traj {
            let text = match value {
                PValue::Str(s) => s.clone(),
                other => other.dumps_compact(false, false),
            };
            out.push_str(&format!("- `{key}`: {text}\n"));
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
    "usage: math_dependency_metrics [--root DIR] [--out-json PATH] [--out-md PATH] [--write|--check|--json]"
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
            Some(v) => Some(v.clone()),
            None => {
                eprintln!("math_dependency_metrics: {flag} needs a value");
                None
            }
        }
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => match take(argv, &mut i, "--root") {
                Some(v) => root = PathBuf::from(v),
                None => return 2,
            },
            "--out-json" => match take(argv, &mut i, "--out-json") {
                Some(v) => out_json = PathBuf::from(v),
                None => return 2,
            },
            "--out-md" => match take(argv, &mut i, "--out-md") {
                Some(v) => out_md = PathBuf::from(v),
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
                    "math_dependency_metrics: unknown argument {other}\n{}",
                    usage()
                );
                return 2;
            }
        }
        i += 1;
    }
    if write && check {
        eprintln!("math_dependency_metrics: --write and --check are mutually exclusive");
        return 2;
    }
    let report = match build_report(&root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("math_dependency_metrics: error: {error}");
            return 1;
        }
    };
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    if as_json {
        print!("{json_text}");
        return 0;
    }
    if write {
        for (rel, text) in [(&out_json, &json_text), (&out_md, &md_text)] {
            let path = if rel.is_absolute() {
                rel.clone()
            } else {
                root.join(rel)
            };
            if let Some(parent) = path.parent() {
                if let Err(error) = fs::create_dir_all(parent) {
                    eprintln!(
                        "math_dependency_metrics: cannot create {}: {error}",
                        parent.display()
                    );
                    return 1;
                }
            }
            if let Err(error) = fs::write(&path, text.as_bytes()) {
                eprintln!(
                    "math_dependency_metrics: cannot write {}: {error}",
                    path.display()
                );
                return 1;
            }
        }
        let l_math = report
            .get("metrics")
            .and_then(|m| m.get_str("L_math"))
            .unwrap_or("?");
        println!(
            "math_dependency_metrics: wrote {} and {} L_math={}",
            out_json.display(),
            out_md.display(),
            l_math
        );
        return 0;
    }
    if check {
        let mut problems = Vec::new();
        for (rel, text) in [(&out_json, &json_text), (&out_md, &md_text)] {
            let path = if rel.is_absolute() {
                rel.clone()
            } else {
                root.join(rel)
            };
            let actual = fs::read(&path).ok();
            if actual.as_deref() != Some(text.as_bytes()) {
                problems.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        if problems.is_empty() {
            let l_math = report
                .get("metrics")
                .and_then(|m| m.get_str("L_math"))
                .unwrap_or("?");
            println!(
                "math_dependency_metrics: OK json={} md={} L_math={}",
                out_json.display(),
                out_md.display(),
                l_math
            );
            return 0;
        }
        println!(
            "math_dependency_metrics: check=FAILED mismatch={}",
            problems.join(",")
        );
        return 1;
    }
    let l_math = report
        .get("metrics")
        .and_then(|m| m.get_str("L_math"))
        .unwrap_or("?");
    println!(
        "math_dependency_metrics: L_math={} accepted={} rules={} primitives={} strict={}/{}",
        l_math,
        report
            .get("metrics")
            .and_then(|m| m.get("L_math_inputs"))
            .and_then(|v| v.get("N_supported_obligations"))
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        report
            .get("metrics")
            .and_then(|m| m.get("L_math_inputs"))
            .and_then(|v| v.get("N_specialised_construction_rules"))
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        report
            .get("metrics")
            .and_then(|m| m.get("general_certified_primitives"))
            .and_then(|v| v.get("total_count"))
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        report
            .get("metrics")
            .and_then(|m| m.get("strictly_admissible_coverage"))
            .and_then(|v| v.get("strict_self_contained_accepted"))
            .and_then(PValue::as_i64)
            .unwrap_or(0),
        report
            .get("metrics")
            .and_then(|m| m.get("strictly_admissible_coverage"))
            .and_then(|v| v.get("coverage_total"))
            .and_then(PValue::as_i64)
            .unwrap_or(0),
    );
    0
}
