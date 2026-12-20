//! Native port of `tools/variant_manifest.py` (T11.131.6c).
//!
//! Frozen identity manifest for the XCII.464 register/schedule/substitution
//! variants, recomputing object/query/answer digests from bytes and binding
//! checked kernel verdicts per variant. **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const SOURCE_MANIFEST_REL: &str = "research/experiments/xcii464/manifest.json";
pub const OUT_JSON_REL: &str = "research/experiments/xcii464/variant-manifest.json";
pub const OUT_MD_REL: &str = "research/experiments/xcii464/variant-manifest.md";

pub const ANSWER_CANDIDATES: [(&str, &[&str]); 3] = [
    (
        "register_permutation",
        &[".bench/xcii464/answer/register_permutation_{:03d}.generated.answer"],
    ),
    (
        "schedule_reordering",
        &[
            ".bench/xcii464/answer/schedule_reordering_{:03d}.generated.answer",
            ".bench/xcii483/answer/schedule_reordering_{:03d}.generated.answer",
        ],
    ),
    (
        "instruction_substitution",
        &[
            ".bench/xcii464/answer/instruction_substitution_{:03d}.generated.answer",
            ".bench/xcii490/answer/{:03d}.answer",
        ],
    ),
];

fn answer_templates(operator: &str) -> &'static [&'static str] {
    for (name, templates) in ANSWER_CANDIDATES {
        if name == operator {
            return templates;
        }
    }
    &[]
}

fn format_index(template: &str, index: i64) -> String {
    template.replace("{:03d}", &format!("{index:03}"))
}

fn verdict_regex() -> Regex {
    Regex::new(
        r"===VERDICT===\s+status=(\S+)\s+theorem=(\S+)\s+conclusion_sha256=([0-9a-f]{64})\s+hyp=(\d+)\s+frees=(\d+)\s+axiom_mask=([\d,]+)\s+object_sha256=([0-9a-f]{64})",
    )
    .expect("verdict regex")
}

#[derive(Debug, Clone)]
struct VerdictRecord {
    path: PathBuf,
    status: String,
    theorem: String,
    conclusion_sha256: String,
    hyp: i64,
    frees: i64,
    axiom_mask: String,
    object_sha256: String,
    transcript_sha256: String,
}

impl VerdictRecord {
    fn is_full_checked(&self) -> bool {
        self.status == "checked" && self.hyp == 0 && self.frees == 0 && self.axiom_mask == "1,2,3"
    }
}

#[derive(Debug, Clone)]
struct AnswerRecord {
    path: String,
    sha256: Option<String>,
    bytes: Option<i64>,
}

fn parse_verdict_record(path: &Path) -> Option<VerdictRecord> {
    if !path.is_file() {
        return None;
    }
    let raw = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let re = verdict_regex();
    let m = re.find(&text)?;
    Some(VerdictRecord {
        path: path.to_path_buf(),
        status: m.group(&text, 1)?.to_string(),
        theorem: m.group(&text, 2)?.to_string(),
        conclusion_sha256: m.group(&text, 3)?.to_string(),
        hyp: m.group(&text, 4)?.parse().unwrap_or(0),
        frees: m.group(&text, 5)?.parse().unwrap_or(0),
        axiom_mask: m.group(&text, 6)?.to_string(),
        object_sha256: m.group(&text, 7)?.to_string(),
        transcript_sha256: sha256::hex(&raw),
    })
}

fn rel(root: &Path, path: &Path) -> String {
    match rel_to(root, path) {
        Ok(rel) => rel,
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

fn recompute(
    root: &Path,
    record: &str,
    recorded_sha: Option<&str>,
    what: &str,
) -> Result<(String, i64), String> {
    let path = root.join(record);
    if !path.is_file() {
        return Err(format!("MISSING:{what} missing: {record}"));
    }
    let digest = sha256::hex_file(&path).map_err(|e| format!("MISSING:{e}"))?;
    let size = fs::metadata(&path).map_err(|e| e.to_string())?.len() as i64;
    if let Some(recorded) = recorded_sha {
        if digest != recorded {
            return Err(format!(
                "MISMATCH:{what} digest disagrees with the committed manifest: {record} recorded={recorded} recomputed={digest}"
            ));
        }
    }
    Ok((digest, size))
}

fn recompute_optional(
    root: &Path,
    relpath: &str,
    record: Option<&AnswerRecord>,
    what: &str,
    refresh_answers: bool,
) -> Result<(String, i64), String> {
    let path = root.join(relpath);
    if !path.is_file() {
        return Err(format!("MISSING:{what} missing: {relpath}"));
    }
    let digest = sha256::hex_file(&path).map_err(|e| format!("MISSING:{e}"))?;
    let size = fs::metadata(&path).map_err(|e| e.to_string())?.len() as i64;
    let record = if refresh_answers && what == "answer" {
        None
    } else {
        record
    };
    if let Some(rec) = record {
        if relpath == rec.path {
            if let Some(recorded) = &rec.sha256 {
                if &digest != recorded {
                    return Err(format!(
                        "MISMATCH:{what} digest disagrees with the committed manifest: {relpath} recorded={recorded} recomputed={digest}"
                    ));
                }
            }
            if let Some(bytes) = rec.bytes {
                if size != bytes {
                    return Err(format!(
                        "MISMATCH:{what} size disagrees with the committed manifest: {relpath} recorded={bytes} recomputed={size}"
                    ));
                }
            }
        }
    }
    Ok((digest, size))
}

fn record_answers(operator: &PValue) -> BTreeMap<i64, AnswerRecord> {
    let mut out = BTreeMap::new();
    let arm = operator.get("arms").and_then(|v| v.get("generated_query"));
    let Some(arm) = arm else {
        return out;
    };
    let Some(results) = arm.get("results").and_then(PValue::as_arr) else {
        return out;
    };
    for result in results {
        let wrote = matches!(result.get("wrote"), Some(PValue::Bool(true)));
        let answer = result.get("answer");
        if wrote && truthy(answer) {
            let Some(index) = result.get("index").and_then(PValue::as_i64) else {
                continue;
            };
            out.insert(
                index,
                AnswerRecord {
                    path: answer.and_then(PValue::as_str).unwrap_or("").to_string(),
                    sha256: result
                        .get("answer_sha256")
                        .and_then(PValue::as_str)
                        .map(|s| s.to_string()),
                    bytes: result.get("answer_bytes").and_then(PValue::as_i64),
                },
            );
        }
    }
    out
}

fn truthy(value: Option<&PValue>) -> bool {
    match value {
        None | Some(PValue::Null) => false,
        Some(PValue::Bool(b)) => *b,
        Some(PValue::Int(n)) => *n != 0,
        Some(PValue::UInt(n)) => *n != 0,
        Some(PValue::Float(n)) => *n != 0.0,
        Some(PValue::Str(s)) => !s.is_empty(),
        Some(PValue::Arr(items)) => !items.is_empty(),
        Some(PValue::Obj(items)) => !items.is_empty(),
    }
}

fn resolve_answer(root: &Path, operator: &str, index: i64) -> Option<String> {
    for template in answer_templates(operator) {
        let candidate = format_index(template, index);
        if root.join(&candidate).is_file() {
            return Some(candidate);
        }
    }
    None
}

fn validate_verdict<'a>(
    record: &'a VerdictRecord,
    object_sha: &str,
) -> Result<Option<&'a VerdictRecord>, String> {
    if !record.is_full_checked() {
        return Ok(None);
    }
    if record.object_sha256 != object_sha {
        return Err(format!(
            "MISMATCH:verdict {} binds object {}, variant object is {object_sha}",
            record.path.display(),
            record.object_sha256
        ));
    }
    Ok(Some(record))
}

fn schedule_candidates(root: &Path, index: i64) -> Vec<PathBuf> {
    vec![
        root.join(format!(".bench/xcii516/run_{index:03}.log")),
        root.join(format!(
            ".bench/xcii516/sealed_{index:03}/verdict.transcript"
        )),
        root.join(format!(".bench/xcii515/run_{index:03}.log")),
        root.join(format!(
            ".bench/xcii515/sealed_{index:03}/verdict.transcript"
        )),
        root.join(format!(".bench/xcii512/run_{index:03}.log")),
        root.join(format!(
            ".bench/xcii512/sealed_{index:03}/verdict.transcript"
        )),
        root.join(format!(".bench/xcii510/sealed/{index:03}.log")),
    ]
}

fn substitution_candidates(root: &Path, index: i64) -> Vec<PathBuf> {
    vec![
        root.join(format!(
            ".bench/xcii521/sealed_{index:03}/verdict.transcript"
        )),
        root.join(format!(
            ".bench/xcii520/sealed/final_{index:03}/verdict.transcript"
        )),
        root.join(format!(
            ".bench/xcii520/sealed/{index:03}/verdict.transcript"
        )),
        root.join(format!(
            ".bench/xcii519/sealed_new_{index:03}/verdict.transcript"
        )),
        root.join(format!(
            ".bench/xcii519/sealed_{index:03}/verdict.transcript"
        )),
    ]
}

fn find_variant_verdict(
    candidates: &[PathBuf],
    object_sha: &str,
) -> Result<Option<VerdictRecord>, String> {
    let records: Vec<VerdictRecord> = candidates
        .iter()
        .filter_map(|path| parse_verdict_record(path))
        .collect();
    for record in &records {
        if record.is_full_checked() && record.object_sha256 == object_sha {
            return Ok(Some(record.clone()));
        }
    }
    for record in &records {
        if record.is_full_checked() {
            return Err(format!(
                "MISMATCH:verdict {} binds object {}, variant object is {object_sha}",
                record.path.display(),
                record.object_sha256
            ));
        }
    }
    Ok(None)
}

fn parse_register_verdicts(
    root: &Path,
    operator: &PValue,
) -> Result<BTreeMap<i64, VerdictRecord>, String> {
    let mut verdicts = BTreeMap::new();
    let variants = operator
        .get("variants")
        .and_then(PValue::as_arr)
        .map(|v| v.to_vec())
        .unwrap_or_default();
    for variant in variants {
        let Some(index) = variant.get("index").and_then(PValue::as_i64) else {
            continue;
        };
        let path = root.join(format!(
            ".bench/xcii474/sealed_{index:03}/verdict.transcript"
        ));
        if !path.is_file() {
            return Err(format!(
                "MISSING:register verdict transcript missing: {}",
                rel(root, &path)
            ));
        }
        let Some(record) = parse_verdict_record(&path) else {
            return Err(format!(
                "MISSING:no ===VERDICT=== line in {}",
                rel(root, &path)
            ));
        };
        verdicts.insert(index, record);
    }
    Ok(verdicts)
}

fn frozen_conclusion(
    manifest: &PValue,
    verdicts: &BTreeMap<i64, VerdictRecord>,
) -> Result<String, String> {
    let variants = manifest
        .get("operators")
        .and_then(|o| o.get("register_permutation"))
        .and_then(|o| o.get("variants"))
        .and_then(PValue::as_arr)
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let mut found: Vec<String> = Vec::new();
    for variant in variants {
        if truthy(variant.get("generated_query_equals_frozen")) {
            if let Some(index) = variant.get("index").and_then(PValue::as_i64) {
                if let Some(record) = verdicts.get(&index) {
                    if !found.contains(&record.conclusion_sha256) {
                        found.push(record.conclusion_sha256.clone());
                    }
                }
            }
        }
    }
    if found.is_empty() {
        return Err("MISSING:no register variant carries generated_query_equals_frozen; cannot fix the frozen conclusion".to_string());
    }
    if found.len() != 1 {
        found.sort();
        return Err(format!(
            "MISMATCH:frozen-query register variants disagree on the conclusion: {}",
            gov_util::py_list_repr(&found)
        ));
    }
    Ok(found.remove(0))
}

#[derive(Default, Clone)]
struct Tally {
    total: i64,
    emitted: i64,
    not_emitted: i64,
    checked: i64,
    admitted: i64,
    object_mismatch: i64,
    conclusion_mismatch: i64,
    not_checked: i64,
}

impl Tally {
    fn to_pvalue(&self) -> PValue {
        PValue::obj(vec![
            ("total", PValue::int(self.total)),
            ("emitted", PValue::int(self.emitted)),
            ("not_emitted", PValue::int(self.not_emitted)),
            ("checked", PValue::int(self.checked)),
            ("admitted", PValue::int(self.admitted)),
            ("object_mismatch", PValue::int(self.object_mismatch)),
            ("conclusion_mismatch", PValue::int(self.conclusion_mismatch)),
            ("not_checked", PValue::int(self.not_checked)),
        ])
    }
}

fn pv_str_or_null(value: Option<&PValue>) -> PValue {
    value.cloned().unwrap_or(PValue::Null)
}

fn build(
    manifest: &PValue,
    root: &Path,
    out_json: &Path,
    refresh_answers: bool,
) -> Result<(PValue, Vec<String>, BTreeMap<String, Tally>), String> {
    let operators_order: Vec<String> = manifest
        .get("operators_order")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let baseline = manifest
        .get("baseline_original")
        .cloned()
        .unwrap_or_else(|| PValue::obj(Vec::new()));
    let baseline_answer = baseline
        .get("answer_sha256")
        .and_then(PValue::as_str)
        .unwrap_or("")
        .to_string();
    let baseline_object = baseline
        .get("object_sha256")
        .and_then(PValue::as_str)
        .unwrap_or("")
        .to_string();
    let task = manifest
        .get("task")
        .and_then(PValue::as_str)
        .unwrap_or("")
        .to_string();

    let register_operator = manifest
        .get("operators")
        .and_then(|o| o.get("register_permutation"))
        .cloned()
        .unwrap_or(PValue::Null);
    let register_verdicts = parse_register_verdicts(root, &register_operator)?;
    let frozen = frozen_conclusion(manifest, &register_verdicts)?;

    let mut entries: Vec<PValue> = Vec::new();
    let mut counts: BTreeMap<String, Tally> = BTreeMap::new();
    let mut counts_order: Vec<(String, Tally)> = Vec::new();

    for operator_name in &operators_order {
        let operator = manifest
            .get("operators")
            .and_then(|o| o.get(operator_name))
            .cloned()
            .unwrap_or(PValue::Null);
        let recorded = record_answers(&operator);
        let mut tally = Tally::default();
        let mut variants: Vec<PValue> = operator
            .get("variants")
            .and_then(PValue::as_arr)
            .map(|v| v.to_vec())
            .unwrap_or_default();
        variants.sort_by_key(|v| v.get("index").and_then(PValue::as_i64).unwrap_or(0));
        for variant in &variants {
            let Some(index) = variant.get("index").and_then(PValue::as_i64) else {
                continue;
            };
            let object_path = variant
                .get("object")
                .and_then(PValue::as_str)
                .unwrap_or("")
                .to_string();
            let object_sha = recompute(
                root,
                &object_path,
                variant.get("object_sha256").and_then(PValue::as_str),
                "object",
            )
            .map_err(strip_kind)?;
            let query_path = variant
                .get("generated_query")
                .and_then(PValue::as_str)
                .unwrap_or("")
                .to_string();
            let query_sha = recompute(
                root,
                &query_path,
                variant
                    .get("generated_query_sha256")
                    .and_then(PValue::as_str),
                "query",
            )
            .map_err(strip_kind)?;
            let answer_path = resolve_answer(root, operator_name, index);
            let mut answer_sha: Option<String> = None;
            let mut answer_bytes: Option<i64> = None;
            if let Some(path) = &answer_path {
                let rec = recorded.get(&index);
                let (sha, bytes) = recompute_optional(root, path, rec, "answer", refresh_answers)
                    .map_err(strip_kind)?;
                answer_sha = Some(sha);
                answer_bytes = Some(bytes);
            }

            let (kernel_status, conclusion, verdict_record, admission): (
                String,
                Option<String>,
                Option<VerdictRecord>,
                String,
            ) = if operator_name == "register_permutation" {
                let Some(record) = register_verdicts.get(&index) else {
                    return Err(format!(
                        "MISSING:register verdict missing for variant {index:03}"
                    ));
                };
                let Some(validated) =
                    validate_verdict(record, &object_sha.0).map_err(strip_kind)?
                else {
                    return Err(format!(
                        "MISMATCH:register variant {index:03} verdict is not a full checked verdict"
                    ));
                };
                let conclusion = validated.conclusion_sha256.clone();
                let admission = if conclusion != frozen {
                    "ConclusionMismatch"
                } else if object_sha.0 != baseline_object {
                    "ObjectMismatch"
                } else {
                    "admitted"
                };
                (
                    "checked".to_string(),
                    Some(conclusion),
                    Some(validated.clone()),
                    admission.to_string(),
                )
            } else {
                let candidates = if operator_name == "schedule_reordering" {
                    schedule_candidates(root, index)
                } else {
                    substitution_candidates(root, index)
                };
                let record =
                    find_variant_verdict(&candidates, &object_sha.0).map_err(strip_kind)?;
                let (status, conclusion, validated) =
                    kernel_status_for(record, &object_sha.0, answer_sha.as_deref())
                        .map_err(strip_kind)?;
                let admission = if status == "checked" {
                    if object_sha.0 != baseline_object {
                        "ObjectMismatch"
                    } else {
                        "admitted"
                    }
                } else {
                    "not-checked"
                };
                (
                    status.to_string(),
                    conclusion,
                    validated,
                    admission.to_string(),
                )
            };
            let verdict_source = verdict_record
                .as_ref()
                .map(|record| format!("transcript:{}", rel(root, &record.path)));
            let entry = PValue::obj(vec![
                ("task", PValue::str(task.clone())),
                ("operator", PValue::str(operator_name.clone())),
                ("index", PValue::int(index)),
                ("object_path", PValue::str(object_path)),
                ("object_sha256", PValue::str(object_sha.0.clone())),
                ("query_path", PValue::str(query_path)),
                ("query_sha256", PValue::str(query_sha.0)),
                (
                    "answer_path",
                    answer_path
                        .as_ref()
                        .map(|p| PValue::str(p.clone()))
                        .unwrap_or(PValue::Null),
                ),
                (
                    "answer_sha256",
                    answer_sha
                        .as_ref()
                        .map(|s| PValue::str(s.clone()))
                        .unwrap_or(PValue::Null),
                ),
                (
                    "answer_bytes",
                    answer_bytes.map(PValue::int).unwrap_or(PValue::Null),
                ),
                (
                    "conclusion_sha256",
                    conclusion
                        .as_ref()
                        .map(|s| PValue::str(s.clone()))
                        .unwrap_or(PValue::Null),
                ),
                ("kernel_status", PValue::str(kernel_status.clone())),
                (
                    "verdict_source",
                    verdict_source.map(PValue::str).unwrap_or(PValue::Null),
                ),
                (
                    "verdict_transcript_sha256",
                    verdict_record
                        .as_ref()
                        .map(|r| PValue::str(r.transcript_sha256.clone()))
                        .unwrap_or(PValue::Null),
                ),
                ("admission_class", PValue::str(admission.clone())),
            ]);
            entries.push(entry);

            tally.total += 1;
            if answer_sha.is_some() {
                tally.emitted += 1;
            } else {
                tally.not_emitted += 1;
            }
            if kernel_status == "checked" {
                tally.checked += 1;
            } else if kernel_status == "emitted-unchecked" {
                tally.not_checked += 1;
            }
            match admission.as_str() {
                "admitted" => tally.admitted += 1,
                "ObjectMismatch" => tally.object_mismatch += 1,
                "ConclusionMismatch" => tally.conclusion_mismatch += 1,
                _ => {}
            }
        }
        counts.insert(operator_name.clone(), tally.clone());
        counts_order.push((operator_name.clone(), tally));
    }

    entries.sort_by(|a, b| {
        let ao = a.get("operator").and_then(PValue::as_str).unwrap_or("");
        let bo = b.get("operator").and_then(PValue::as_str).unwrap_or("");
        let ai = a.get("index").and_then(PValue::as_i64).unwrap_or(0);
        let bi = b.get("index").and_then(PValue::as_i64).unwrap_or(0);
        (ao, ai).cmp(&(bo, bi))
    });
    let source_path = root.join(SOURCE_MANIFEST_REL);
    let source_sha = sha256::hex_file(&source_path)
        .map_err(|e| format!("cannot read {}: {e}", source_path.display()))?;
    let answer_sources = PValue::Obj(
        operators_order
            .iter()
            .map(|op| {
                (
                    op.clone(),
                    PValue::Arr(
                        answer_templates(op)
                            .iter()
                            .map(|t| PValue::str(t.to_string()))
                            .collect(),
                    ),
                )
            })
            .collect(),
    );
    let header = PValue::obj(vec![
        ("manifest", PValue::str(rel(root, out_json))),
        ("deliverable", PValue::str("T11.89.8")),
        (
            "source_experiment",
            pv_str_or_null(manifest.get("experiment")),
        ),
        ("source_manifest", PValue::str(rel(root, &source_path))),
        ("source_manifest_sha256", PValue::str(source_sha)),
        ("generator_task", PValue::str(task)),
        (
            "baseline_original",
            PValue::obj(vec![
                ("object_sha256", PValue::str(baseline_object)),
                ("answer_sha256", PValue::str(baseline_answer)),
                ("conclusion_sha256", PValue::str(frozen)),
            ]),
        ),
        (
            "operators_order",
            PValue::Arr(
                operators_order
                    .iter()
                    .map(|s| PValue::str(s.clone()))
                    .collect(),
            ),
        ),
        ("answer_sources", answer_sources),
        (
            "counts",
            PValue::Obj(
                counts_order
                    .iter()
                    .map(|(name, tally)| (name.clone(), tally.to_pvalue()))
                    .collect(),
            ),
        ),
        ("variants", PValue::Arr(entries)),
    ]);
    let _ = counts;
    Ok((header, operators_order, counts_order.into_iter().collect()))
}

struct Digest(String, i64);

fn strip_kind(error: String) -> String {
    // Prefix encodes MissingInput vs DigestMismatch; CLI only needs the text.
    error
        .strip_prefix("MISSING:")
        .or_else(|| error.strip_prefix("MISMATCH:"))
        .map(|s| s.to_string())
        .unwrap_or(error)
}

fn kernel_status_for(
    record: Option<VerdictRecord>,
    object_sha: &str,
    answer_sha: Option<&str>,
) -> Result<(String, Option<String>, Option<VerdictRecord>), String> {
    if answer_sha.is_none() {
        return Ok(("not-emitted".to_string(), None, None));
    }
    let Some(record) = record else {
        return Ok(("emitted-unchecked".to_string(), None, None));
    };
    match validate_verdict(&record, object_sha) {
        Ok(Some(validated)) => Ok((
            "checked".to_string(),
            Some(validated.conclusion_sha256.clone()),
            Some(validated.clone()),
        )),
        Ok(None) => Ok(("emitted-unchecked".to_string(), None, None)),
        Err(error) => Err(error),
    }
}

fn write_json(header: &PValue, path: &Path) -> Result<(), String> {
    let text = format!("{}\n", header.dumps_pretty(2, false, true));
    fs::write(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

fn count_str(counts: &PValue, operator: &str, key: &str) -> i64 {
    counts
        .get(operator)
        .and_then(|c| c.get(key))
        .and_then(PValue::as_i64)
        .unwrap_or(0)
}

fn write_markdown(header: &PValue, path: &Path) -> Result<(), String> {
    let order: Vec<String> = header
        .get("operators_order")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let counts = header.get("counts").cloned().unwrap_or(PValue::Null);
    let mut lines: Vec<String> = vec![
        "# XCII.464 variant manifest (T11.89.8)".to_string(),
        String::new(),
        "Frozen population identity for the register/schedule/substitution variants,".to_string(),
        "generated by `tools/variant_manifest.py` from the committed generator manifest".to_string(),
        "`research/experiments/xcii464/manifest.json`. Object and query digests are".to_string(),
        "recomputed from the bytes; an absent answer is `not-emitted`, never invented.".to_string(),
        String::new(),
        "This manifest is a population identity record, not a new benchmark row.".to_string(),
        "Admission stays separate: the strict-admission gate still binds the pinned".to_string(),
        "original object, so these variants remain refused on identity. Coverage is".to_string(),
        "unchanged.".to_string(),
        String::new(),
        "| operator | total | emitted | checked | admitted | ObjectMismatch | ConclusionMismatch | not-checked | not-emitted |".to_string(),
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- |".to_string(),
    ];
    let keys = [
        "total",
        "emitted",
        "checked",
        "admitted",
        "object_mismatch",
        "conclusion_mismatch",
        "not_checked",
        "not_emitted",
    ];
    for op in &order {
        let c = counts.get(op).cloned().unwrap_or(PValue::Null);
        lines.push(format!(
            "| {op} | {} | {} | {} | {} | {} | {} | {} | {} |",
            count_str(&counts, op, "total"),
            count_str(&counts, op, "emitted"),
            count_str(&counts, op, "checked"),
            count_str(&counts, op, "admitted"),
            count_str(&counts, op, "object_mismatch"),
            count_str(&counts, op, "conclusion_mismatch"),
            count_str(&counts, op, "not_checked"),
            count_str(&counts, op, "not_emitted"),
        ));
        let _ = c;
    }
    let mut totals = [0i64; 8];
    for op in &order {
        for (i, key) in keys.iter().enumerate() {
            totals[i] += count_str(&counts, op, key);
        }
    }
    lines.push(format!(
        "| **all** | {} | {} | {} | {} | {} | {} | {} | {} |",
        totals[0], totals[1], totals[2], totals[3], totals[4], totals[5], totals[6], totals[7]
    ));
    lines.push(String::new());
    lines.push(
        "`checked` counts variants with a per-variant verdict transcript that binds".to_string(),
    );
    lines.push(
        "`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3` and the variant's own"
            .to_string(),
    );
    lines.push(
        "object digest. `not-checked` counts emitted variants with no such verdict".to_string(),
    );
    lines.push(
        "(`emitted-unchecked`). An answer digest shared with the standard answer is not"
            .to_string(),
    );
    lines.push(
        "a verdict: the 27 schedule variants whose answer is `ac6c4c0e...` are only".to_string(),
    );
    lines.push("`emitted-unchecked` unless they also carry their own transcript.".to_string());
    lines.push(String::new());
    let baseline = header
        .get("baseline_original")
        .cloned()
        .unwrap_or(PValue::Null);
    lines.push(format!(
        "Baseline original: object `{}`, answer `{}`, frozen conclusion `{}`.",
        baseline
            .get("object_sha256")
            .and_then(PValue::as_str)
            .unwrap_or(""),
        baseline
            .get("answer_sha256")
            .and_then(PValue::as_str)
            .unwrap_or(""),
        baseline
            .get("conclusion_sha256")
            .and_then(PValue::as_str)
            .unwrap_or(""),
    ));
    lines.push(String::new());
    let text = lines.join("\n");
    fs::write(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

fn print_summary(header: &PValue, root: &Path, out_md: &Path) {
    let order: Vec<String> = header
        .get("operators_order")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let counts = header.get("counts").cloned().unwrap_or(PValue::Null);
    let variants_len = header
        .get("variants")
        .and_then(PValue::as_arr)
        .map(|v| v.len())
        .unwrap_or(0);
    let source_manifest = header
        .get("source_manifest")
        .and_then(PValue::as_str)
        .unwrap_or("");
    let manifest_path = header
        .get("manifest")
        .and_then(PValue::as_str)
        .unwrap_or("");
    println!("variant_manifest: {variants_len} entries from {source_manifest}");
    println!("operator                  total emitted checked admitted ObjectMismatch ConclusionMismatch not-checked not-emitted");
    for op in &order {
        println!(
            "{:<25} {:>5} {:>7} {:>7} {:>8} {:>14} {:>17} {:>11} {:>10}",
            op,
            count_str(&counts, op, "total"),
            count_str(&counts, op, "emitted"),
            count_str(&counts, op, "checked"),
            count_str(&counts, op, "admitted"),
            count_str(&counts, op, "object_mismatch"),
            count_str(&counts, op, "conclusion_mismatch"),
            count_str(&counts, op, "not_checked"),
            count_str(&counts, op, "not_emitted"),
        );
    }
    let keys = [
        "total",
        "emitted",
        "checked",
        "admitted",
        "object_mismatch",
        "conclusion_mismatch",
        "not_checked",
        "not_emitted",
    ];
    let mut totals = [0i64; 8];
    for op in &order {
        for (i, key) in keys.iter().enumerate() {
            totals[i] += count_str(&counts, op, key);
        }
    }
    println!(
        "{:<25} {:>5} {:>7} {:>7} {:>8} {:>14} {:>17} {:>11} {:>10}",
        "all",
        totals[0],
        totals[1],
        totals[2],
        totals[3],
        totals[4],
        totals[5],
        totals[6],
        totals[7]
    );
    println!("wrote {manifest_path}");
    println!("wrote {}", rel(root, out_md));
}

fn py_int(value: Option<&PValue>) -> i64 {
    value.and_then(PValue::as_i64).unwrap_or(0)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let mut refresh_answers = false;
    let mut out_json = root.join(OUT_JSON_REL);
    let mut out_md = root.join(OUT_MD_REL);
    let mut i = 0usize;
    while i < argv.len() {
        let token = &argv[i];
        if token == "--refresh-answers" {
            refresh_answers = true;
        } else if token == "--out-json" || token == "--out-md" {
            let position = i + 1;
            let Some(value) = argv.get(position) else {
                eprintln!("variant_manifest: {token} needs a path");
                return 2;
            };
            if token == "--out-json" {
                out_json = PathBuf::from(value);
            } else {
                out_md = PathBuf::from(value);
            }
            i += 1;
        } else if let Some(value) = token.strip_prefix("--out-json=") {
            out_json = PathBuf::from(value);
        } else if let Some(value) = token.strip_prefix("--out-md=") {
            out_md = PathBuf::from(value);
        }
        i += 1;
    }
    let source_path = root.join(SOURCE_MANIFEST_REL);
    if !source_path.is_file() {
        eprintln!(
            "variant_manifest: source manifest missing: {}",
            rel(&root, &source_path)
        );
        return 1;
    }
    let manifest = match fs::read_to_string(&source_path)
        .ok()
        .and_then(|text| crate::tools::measurement_util::read_json_str_py_loose(&text).ok())
    {
        Some(doc) => doc,
        None => {
            eprintln!("variant_manifest: REFUSED: unreadable source manifest");
            return 1;
        }
    };
    let (header, _order, _counts) = match build(&manifest, &root, &out_json, refresh_answers) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("variant_manifest: REFUSED: {}", strip_kind(error));
            return 1;
        }
    };
    if let Err(error) = write_json(&header, &out_json) {
        eprintln!("variant_manifest: REFUSED: {error}");
        return 1;
    }
    if let Err(error) = write_markdown(&header, &out_md) {
        eprintln!("variant_manifest: REFUSED: {error}");
        return 1;
    }
    print_summary(&header, &root, &out_md);
    let _ = py_int(None);
    0
}
