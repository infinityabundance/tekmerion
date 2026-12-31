//! Native port of `tools/sampled_mutation.py` (T11.131.6e).
//! **Not on the verdict path; no Python runtime dependency.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::big_math::BigInt;
use crate::tools::concrete_counterexample::{
    self as cc, ConcreteTask, Execution, InputCase, PythonRandom, Refusal as CcRefusal, Routine,
    SearchConfig,
};
use crate::tools::dev_corpus_common::big_mod_inv;
use crate::tools::gov_util;
use crate::tools::measurement_regex::{Regex, RegexMatch, RegexOptions};
use crate::tools::measurement_util::py_round;
use crate::tools::mutation_harness as mh;
use crate::tools::py_json::{self, J};
use crate::tools::sealed_common;
use crate::tools::sha256;

pub const TASK: &str = "T11.119.8";
pub const SCHEMA_SAMPLE: &str = "tekmerion.sampled-mutation-sample/v1";
pub const SCHEMA_RESULTS: &str = "tekmerion.sampled-mutation-results/v1";
pub const SCHEMA_REPORT: &str = "tekmerion.sampled-mutation-report/v1";
pub const SCHEMA_BINDING: &str = "tekmerion.sampled-mutation-binding-manifest/v1";
pub const SEED: &str = "T11.119.8:xcii772:seed-v1";
pub const DEFAULT_SAMPLE_SIZE: i64 = 48;
pub const EXPECTED_ELIGIBLE_ROWS: usize = 259;
pub const EXPECTED_EXCLUDED_ROWS: usize = 33;
pub const MUTATION_SEED: i64 = 77211908;
pub const RANDOM_CASES: i64 = 32;
pub const MASK64: u64 = u64::MAX;

pub const ADMISSION_REL: &str = "research/axis-a/self-containment-admission-status.json";
pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const EXPECTED_STATEMENTS_REL: &str = "research/axis-a/expected-statements.csv";
pub const S2N_INCLUDE_REL: &str = ".bench/s2n-bignum/include";

pub const OP_CLASSES: &[(&str, &[&str])] = &[
    (
        "addsub",
        &[
            "add",
            "sub",
            "optadd",
            "optsub",
            "modadd",
            "modsub",
            "moddouble",
            "modoptneg",
            "double",
            "triple",
            "neg",
            "optneg",
        ],
    ),
    (
        "mulmont",
        &[
            "mul", "sqr", "muladd10", "cmadd", "madd", "montmul", "montsqr", "demont", "deamont",
        ],
    ),
    ("modhalf", &["mod", "half"]),
    ("mux", &["mux"]),
    (
        "word",
        &[
            "word",
            "bitsize",
            "clz",
            "ctz",
            "nonzero",
            "iszero",
            "even",
            "odd",
            "digit",
            "digitsize",
            "cld",
            "ctd",
            "copy",
            "pow2",
            "shl",
            "shr",
        ],
    ),
    ("compare", &["eq", "ge", "gt", "le", "lt", "of"]),
    (
        "endian",
        &["bigendian", "littleendian", "fromlebytes", "tolebytes"],
    ),
];

#[derive(Debug, Clone)]
pub struct Refusal {
    pub reason: String,
    pub detail: String,
}

impl Refusal {
    pub fn new(reason: impl Into<String>, detail: impl Into<String>) -> Self {
        Refusal {
            reason: reason.into(),
            detail: detail.into(),
        }
    }

    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("reason", J::str(self.reason.clone())),
            ("detail", J::str(self.detail.clone())),
        ])
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.detail.is_empty() {
            write!(f, "{}", self.reason)
        } else {
            write!(f, "{}: {}", self.reason, self.detail)
        }
    }
}

fn from_mh(error: mh::Refusal) -> Refusal {
    Refusal::new(error.reason, error.detail)
}

impl From<mh::Refusal> for Refusal {
    fn from(error: mh::Refusal) -> Self {
        from_mh(error)
    }
}

fn from_cc(error: CcRefusal) -> Refusal {
    Refusal::new(error.reason, error.detail)
}

pub fn root() -> PathBuf {
    sealed_common::repo_root()
}

pub fn canonical_json(value: &J) -> String {
    format!("{}\n", value.dumps_pretty(2, true, true))
}

pub fn sha256_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn path_sha256(path: &Path) -> Result<String, Refusal> {
    mh::read_bytes_allowed(path)
        .map(|bytes| sha256::hex(&bytes))
        .map_err(Refusal::from)
}

fn relative_path(path: &Path) -> String {
    mh::display_path(path)
}

fn json_error_text(error: &py_json::JsonError) -> String {
    match error {
        py_json::JsonError::Malformed(message)
        | py_json::JsonError::DuplicateKey(message)
        | py_json::JsonError::UnsupportedFloat(message)
        | py_json::JsonError::InvalidConstant(message) => message.clone(),
    }
}

fn parse_json_text(text: &str) -> Result<J, String> {
    py_json::parse(text, py_json::ParseOptions::relaxed()).map_err(|error| json_error_text(&error))
}

pub fn read_json_allowed(path: &Path) -> Result<J, Refusal> {
    let text = mh::read_text_allowed(path).map_err(Refusal::from)?;
    parse_json_text(&text).map_err(|exc| {
        Refusal::new(
            "malformed-json",
            format!("{}: {exc}", mh::display_path(path)),
        )
    })
}

fn jval(value: &J, key: &str) -> J {
    value.get(key).cloned().unwrap_or(J::Null)
}

fn jstr(value: &J, key: &str) -> Option<String> {
    value.get(key).and_then(J::as_str).map(|s| s.to_string())
}

fn jbool(value: &J, key: &str) -> Option<bool> {
    value.get(key).and_then(J::as_bool)
}

fn jint(value: &J, key: &str) -> Option<i64> {
    value.get(key).and_then(J::as_i64)
}

fn jarr(value: &J, key: &str) -> Vec<J> {
    value
        .get(key)
        .and_then(J::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default()
}

pub fn op_class(op: &str) -> String {
    let norm = op.trim().to_lowercase();
    for (name, members) in OP_CLASSES {
        if members.contains(&norm.as_str()) {
            return (*name).to_string();
        }
    }
    "other".to_string()
}

pub fn construction_kind(construction: &str) -> String {
    let text = construction.trim();
    if let Some((head, _)) = text.split_once(':') {
        if head.is_empty() {
            "none".to_string()
        } else {
            head.to_string()
        }
    } else if text.is_empty() {
        "none".to_string()
    } else {
        text.to_string()
    }
}

// ---------------------------------------------------------------------------
// Population loading and deterministic stratified selection
// ---------------------------------------------------------------------------

pub struct Population {
    pub entries: Vec<J>,
    pub excluded_tasks: Vec<String>,
    pub total_admission_rows: i64,
    pub admission_sha256: String,
    pub coverage_sha256: String,
    pub expected_statements_sha256: String,
}

fn rows_by_task(rows: &[BTreeMap<String, String>]) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for row in rows {
        if let Some(task) = row.get("task") {
            out.insert(task.clone(), row.clone());
        }
    }
    out
}

pub fn load_population() -> Result<Population, Refusal> {
    let root = root();
    let admission_path = root.join(ADMISSION_REL);
    let admission = read_json_allowed(&admission_path)?;
    let rows = admission.get("rows").and_then(J::as_arr).ok_or_else(|| {
        Refusal::new("malformed-population", "admission status has no rows array")
    })?;
    let is_eligible = |row: &J| -> bool {
        jbool(row, "strict_admission_eligible") == Some(true)
            && jstr(row, "classification").as_deref() == Some("self_contained_accepted")
            && jstr(row, "status").as_deref() == Some("self_contained")
            && jbool(row, "pending_repair") == Some(false)
    };
    let eligible_rows: Vec<J> = rows
        .iter()
        .filter(|row| matches!(row, J::Obj(_)) && is_eligible(row))
        .cloned()
        .collect();
    let excluded_rows: Vec<J> = rows
        .iter()
        .filter(|row| !(matches!(row, J::Obj(_)) && is_eligible(row)))
        .cloned()
        .collect();
    if eligible_rows.len() != EXPECTED_ELIGIBLE_ROWS {
        return Err(Refusal::new(
            "population-size-mismatch",
            format!(
                "expected {EXPECTED_ELIGIBLE_ROWS} eligible self-contained accepted rows, got {}",
                eligible_rows.len()
            ),
        ));
    }
    if excluded_rows.len() != EXPECTED_EXCLUDED_ROWS
        || excluded_rows
            .iter()
            .any(|row| jstr(row, "classification").as_deref() != Some("pending_repair_unbound"))
    {
        return Err(Refusal::new(
            "excluded-population-mismatch",
            format!(
                "expected {EXPECTED_EXCLUDED_ROWS} pending_repair_unbound exclusions, got {}",
                excluded_rows.len()
            ),
        ));
    }
    let coverage_path = root.join(COVERAGE_REL);
    let coverage_text = mh::read_text_allowed(&coverage_path).map_err(Refusal::from)?;
    let coverage_rows = crate::tools::csv::parse_dicts(&coverage_text)
        .map_err(|e| Refusal::new("malformed-coverage", e))?;
    let coverage = rows_by_task(&coverage_rows);
    let expected_path = root.join(EXPECTED_STATEMENTS_REL);
    let expected_text = mh::read_text_allowed(&expected_path).map_err(Refusal::from)?;
    let expected_rows_raw = crate::tools::csv::parse_dicts(&expected_text)
        .map_err(|e| Refusal::new("malformed-expected-statements", e))?;
    let expected_rows = rows_by_task(&expected_rows_raw);

    let mut entries: Vec<J> = Vec::new();
    for row in &eligible_rows {
        let task = jstr(row, "task").unwrap_or_default();
        if !coverage.contains_key(&task) {
            return Err(Refusal::new("missing-coverage-row", task));
        }
        if !expected_rows.contains_key(&task) {
            return Err(Refusal::new("missing-expected-statement", task));
        }
        let answer_path = jstr(row, "answer_path").unwrap_or_default();
        let query_path = jstr(row, "query_path").unwrap_or_default();
        let obs_path_str = Path::new(&answer_path)
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join("observation.json")
            .to_string_lossy()
            .replace('\\', "/");
        let obs_path = root.join(&obs_path_str);
        let obs = read_json_allowed(&obs_path)?;
        let artifact = match obs.get("artifact") {
            Some(value) if is_truthy(value) => value.clone(),
            _ => J::obj(Vec::<(String, J)>::new()),
        };
        let statement = match obs.get("statement") {
            Some(value) if is_truthy(value) => value.clone(),
            _ => J::obj(Vec::<(String, J)>::new()),
        };
        let cov = &coverage[&task];
        let arch = task.split('.').next().unwrap_or("").to_string();
        let op = cov.get("op").cloned().unwrap_or_default();
        let klass = op_class(&op);
        let construction = cov.get("construction").cloned().unwrap_or_default();
        let ckind = construction_kind(&construction);
        let provenance = cov.get("provenance").cloned().unwrap_or_default();
        let family = cov.get("family").cloned().unwrap_or_default();
        let stratum = format!("{arch}|{klass}|{provenance}|{ckind}");
        entries.push(J::obj(vec![
            ("task", J::str(task.clone())),
            ("arch", J::str(arch)),
            ("op", J::str(op)),
            ("op_class", J::str(klass)),
            ("family", J::str(family)),
            ("provenance", J::str(provenance)),
            ("construction", J::str(construction)),
            ("construction_kind", J::str(ckind)),
            ("stratum", J::str(stratum)),
            ("answer_path", J::str(answer_path)),
            ("answer_sha256", jval(row, "answer_sha256")),
            ("query_path", J::str(query_path)),
            ("query_sha256", jval(&statement, "file_sha256")),
            (
                "expected_conclusion_sha256",
                jval(&statement, "expected_statement_sha256"),
            ),
            (
                "expected_statement_row_sha256",
                jval(
                    &J::Obj(
                        expected_rows[&task]
                            .iter()
                            .map(|(k, v)| (k.clone(), J::str(v.clone())))
                            .collect(),
                    ),
                    "expected_statement_sha256",
                ),
            ),
            ("object_path", jval(&artifact, "path")),
            ("object_sha256", jval(&artifact, "sha256")),
            ("artifact_bytes", jval(&artifact, "bytes")),
            ("observation_path", J::str(obs_path_str)),
            ("observation_sha256", J::str(path_sha256(&obs_path)?)),
            ("unbound_count", jval(row, "unbound_count")),
        ]));
    }
    entries.sort_by(|a, b| {
        jstr(a, "task")
            .unwrap_or_default()
            .cmp(&jstr(b, "task").unwrap_or_default())
    });
    let mut excluded_tasks: Vec<String> = excluded_rows
        .iter()
        .map(|row| jstr(row, "task").unwrap_or_default())
        .collect();
    excluded_tasks.sort();
    Ok(Population {
        entries,
        excluded_tasks,
        total_admission_rows: rows.len() as i64,
        admission_sha256: path_sha256(&admission_path)?,
        coverage_sha256: path_sha256(&coverage_path)?,
        expected_statements_sha256: path_sha256(&expected_path)?,
    })
}

fn is_truthy(value: &J) -> bool {
    match value {
        J::Null => false,
        J::Bool(b) => *b,
        J::Int(n) => *n != 0,
        J::UInt(n) => *n != 0,
        J::BigInt(t) => t != "0",
        J::Float(n) => *n != 0.0,
        J::Str(s) => !s.is_empty(),
        J::Arr(a) => !a.is_empty(),
        J::Obj(o) => !o.is_empty(),
        J::IntKeyObj(o) => !o.is_empty(),
    }
}

pub fn allocate_strata(
    strata: &BTreeMap<String, Vec<String>>,
    sample_size: i64,
) -> Result<BTreeMap<String, i64>, Refusal> {
    let population: i64 = strata.values().map(|tasks| tasks.len() as i64).sum();
    let stratum_count = strata.len() as i64;
    if sample_size < stratum_count || sample_size > population {
        return Err(Refusal::new(
            "bad-sample-size",
            format!("sample_size {sample_size} must be in [{stratum_count}, {population}]"),
        ));
    }
    let names: Vec<String> = strata.keys().cloned().collect();
    let quotas: BTreeMap<String, f64> = names
        .iter()
        .map(|name| {
            (
                name.clone(),
                sample_size as f64 * strata[name].len() as f64 / population as f64,
            )
        })
        .collect();
    let mut allocation: BTreeMap<String, i64> = names
        .iter()
        .map(|name| {
            let len = strata[name].len() as i64;
            let quota = (quotas[name]).floor() as i64;
            (name.clone(), 1i64.max(len.min(quota)))
        })
        .collect();
    let total = |allocation: &BTreeMap<String, i64>| -> i64 { allocation.values().sum() };
    while total(&allocation) > sample_size {
        let candidates: Vec<&String> = names.iter().filter(|name| allocation[*name] > 1).collect();
        let chosen = candidates
            .into_iter()
            .max_by(|a, b| {
                let ka = (
                    allocation[*a] as f64 - quotas[*a],
                    -(strata[*a].len() as i64),
                    (*a).clone(),
                );
                let kb = (
                    allocation[*b] as f64 - quotas[*b],
                    -(strata[*b].len() as i64),
                    (*b).clone(),
                );
                ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned();
        let Some(chosen) = chosen else { break };
        *allocation.get_mut(&chosen).unwrap() -= 1;
    }
    while total(&allocation) < sample_size {
        let candidates: Vec<&String> = names
            .iter()
            .filter(|name| allocation[*name] < strata[*name].len() as i64)
            .collect();
        let chosen = candidates
            .into_iter()
            .max_by(|a, b| {
                let ka = (
                    quotas[*a] - allocation[*a] as f64,
                    strata[*a].len() as i64,
                    (*a).clone(),
                );
                let kb = (
                    quotas[*b] - allocation[*b] as f64,
                    strata[*b].len() as i64,
                    (*b).clone(),
                );
                ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned();
        let Some(chosen) = chosen else { break };
        *allocation.get_mut(&chosen).unwrap() += 1;
    }
    if total(&allocation) != sample_size {
        let text = format!("{allocation:?}");
        return Err(Refusal::new("allocation-failed", text));
    }
    Ok(allocation)
}

pub fn selection_key(seed: &str, task: &str) -> String {
    sha256_text(&format!("{seed}|{task}"))
}

pub fn build_sample(sample_size: i64, seed: &str) -> Result<J, Refusal> {
    let pop = load_population()?;
    let entries = pop.entries;
    let total_admission_rows = pop.total_admission_rows;
    let eligible_self_contained_accepted = entries.len() as i64;
    let excluded_pending_repair_unbound = pop.excluded_tasks.len() as i64;
    if sample_size < 1 || sample_size > entries.len() as i64 {
        return Err(Refusal::new("bad-sample-size", sample_size.to_string()));
    }
    let mut strata: BTreeMap<String, Vec<J>> = BTreeMap::new();
    for entry in &entries {
        let stratum = jstr(entry, "stratum").unwrap_or_default();
        strata.entry(stratum).or_default().push(entry.clone());
    }
    let strata_tasks: BTreeMap<String, Vec<String>> = strata
        .iter()
        .map(|(name, items)| {
            let mut tasks: Vec<String> = items
                .iter()
                .map(|item| jstr(item, "task").unwrap_or_default())
                .collect();
            tasks.sort();
            (name.clone(), tasks)
        })
        .collect();
    let allocation = allocate_strata(&strata_tasks, sample_size)?;
    let mut selected_tasks: BTreeSet<String> = BTreeSet::new();
    for name in strata.keys() {
        let mut ordered = strata[name].clone();
        ordered.sort_by(|a, b| {
            let ta = jstr(a, "task").unwrap_or_default();
            let tb = jstr(b, "task").unwrap_or_default();
            (selection_key(seed, &ta), ta.clone()).cmp(&(selection_key(seed, &tb), tb))
        });
        let take = allocation[name].max(0) as usize;
        for item in ordered.into_iter().take(take) {
            selected_tasks.insert(jstr(&item, "task").unwrap_or_default());
        }
    }
    let selected_entries: Vec<J> = entries
        .iter()
        .filter(|entry| selected_tasks.contains(&jstr(entry, "task").unwrap_or_default()))
        .cloned()
        .collect();
    if selected_entries.len() as i64 != sample_size {
        return Err(Refusal::new(
            "selection-size-mismatch",
            format!("selected {} != {sample_size}", selected_entries.len()),
        ));
    }
    let mut strata_records: Vec<J> = Vec::new();
    for name in strata.keys() {
        let pop_size = strata[name].len() as i64;
        let count = allocation[name];
        let first = &strata[name][0];
        let selected: Vec<J> = strata_tasks[name]
            .iter()
            .filter(|task| selected_tasks.contains(*task))
            .map(|task| J::str(task.clone()))
            .collect();
        let selected_plain: Vec<String> = strata_tasks[name]
            .iter()
            .filter(|task| selected_tasks.contains(*task))
            .cloned()
            .collect();
        let _ = selected;
        let inclusion_float = py_round(count as f64 / pop_size as f64, 6);
        strata_records.push(J::obj(vec![
            ("stratum", J::str(name.clone())),
            ("arch", jval(first, "arch")),
            ("op_class", jval(first, "op_class")),
            ("provenance", jval(first, "provenance")),
            ("construction_kind", jval(first, "construction_kind")),
            ("population", J::int(pop_size)),
            ("sample", J::int(count)),
            (
                "inclusion_probability",
                J::str(format!("{count}/{pop_size}")),
            ),
            ("inclusion_probability_float", J::Float(inclusion_float)),
            (
                "selected",
                J::Arr(selected_plain.into_iter().map(J::str).collect()),
            ),
        ]));
    }
    let mut selected_public: Vec<J> = Vec::new();
    for entry in selected_entries {
        let stratum = jstr(&entry, "stratum").unwrap_or_default();
        let task = jstr(&entry, "task").unwrap_or_default();
        let mut item = entry.clone();
        item.insert(
            "inclusion_probability",
            J::str(format!(
                "{}/{}",
                allocation[&stratum],
                strata[&stratum].len()
            )),
        );
        item.insert("selection_key_sha256", J::str(selection_key(seed, &task)));
        selected_public.push(item);
    }
    let mut op_groups: Vec<(String, J)> = Vec::new();
    for (name, members) in OP_CLASSES {
        op_groups.push((
            (*name).to_string(),
            J::Arr(members.iter().map(|m| J::str(*m)).collect()),
        ));
    }
    let admission_path = root().join(ADMISSION_REL);
    let coverage_path = root().join(COVERAGE_REL);
    let expected_path = root().join(EXPECTED_STATEMENTS_REL);
    let _ = (&admission_path, &coverage_path, &expected_path);
    Ok(J::obj(vec![
        ("schema", J::str(SCHEMA_SAMPLE)),
        ("task", J::str(TASK)),
        ("seed", J::str(seed)),
        (
            "population",
            J::obj(vec![
                ("total_admission_rows", J::int(total_admission_rows)),
                (
                    "eligible_self_contained_accepted",
                    J::int(eligible_self_contained_accepted),
                ),
                (
                    "excluded_pending_repair_unbound",
                    J::int(excluded_pending_repair_unbound),
                ),
                (
                    "excluded_reason",
                    J::str("strict_admission_eligible is false; pending_repair_unbound rows are never sampled"),
                ),
                (
                    "source",
                    J::str(relative_path(&admission_path)),
                ),
                ("source_sha256", J::str(pop.admission_sha256.clone())),
                (
                    "coverage_source",
                    J::str(relative_path(&coverage_path)),
                ),
                ("coverage_sha256", J::str(pop.coverage_sha256.clone())),
                (
                    "expected_statements_source",
                    J::str(relative_path(&expected_path)),
                ),
                (
                    "expected_statements_sha256",
                    J::str(pop.expected_statements_sha256.clone()),
                ),
            ]),
        ),
        ("sample_size", J::int(sample_size)),
        ("stratum_count", J::int(strata.len() as i64)),
        (
            "selection_rule",
            J::obj(vec![
                (
                    "strata",
                    J::str("arch x op_class x provenance x construction_kind"),
                ),
                (
                    "allocation",
                    J::str("quota_s = sample_size * N_s / N; base = max(1, floor(quota_s)); deterministic surplus/remainder adjustment to sample_size"),
                ),
                (
                    "within_stratum",
                    J::str("ascending sha256(seed + '|' + task), tie by task; take first n_s"),
                ),
                ("seed", J::str(seed)),
                ("op_class_groups", J::obj(op_groups)),
                (
                    "construction_kind",
                    J::str("text before ':' in coverage.construction, else 'none'"),
                ),
                ("no_hand_picking", J::Bool(true)),
            ]),
        ),
        ("strata", J::Arr(strata_records)),
        ("selected", J::Arr(selected_public)),
        (
            "exclusions",
            J::obj(vec![
                ("pending_repair_unbound_count", J::int(excluded_pending_repair_unbound)),
                (
                    "pending_repair_unbound_tasks",
                    J::Arr(
                        pop.excluded_tasks
                            .iter()
                            .map(|t| J::str(t.clone()))
                            .collect(),
                    ),
                ),
                (
                    "note",
                    J::str(format!(
                        "all {excluded_pending_repair_unbound} pending-repair/unbound rows are excluded before selection"
                    )),
                ),
            ]),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// Bounded concrete specification oracle derived from committed statements
// ---------------------------------------------------------------------------

fn big_u64(value: u64) -> BigInt {
    BigInt::from_u128(value as u128)
}

fn big_pow2(bits: u64) -> BigInt {
    BigInt::one().shl(bits)
}

fn big_from_hex(text: &str) -> BigInt {
    let mut value = BigInt::zero();
    let sixteen = BigInt::from_i64(16);
    for ch in text.chars() {
        if let Some(digit) = ch.to_digit(16) {
            value = value.mul(&sixteen).add(&BigInt::from_u128(digit as u128));
        }
    }
    value
}

fn limbs_of(value: &BigInt, n: usize) -> Vec<u64> {
    cc::limbs_u64(value, n)
}

fn limbs_to_bigint(values: &[u64]) -> BigInt {
    let mut total = BigInt::zero();
    for (i, limb) in values.iter().enumerate() {
        total = total.add(&BigInt::from_u128(*limb as u128).shl((64 * i) as u64));
    }
    total
}

pub fn modulus_value(name: &str) -> Option<BigInt> {
    let one = BigInt::one();
    Some(match name {
        "p_25519" => big_pow2(255).sub(&BigInt::from_i64(19)),
        "p_256" => big_pow2(256)
            .sub(&big_pow2(224))
            .add(&big_pow2(192))
            .add(&big_pow2(96))
            .sub(&one),
        "p_256k1" => big_pow2(256).sub(&big_pow2(32)).sub(&BigInt::from_i64(977)),
        "p_384" => big_pow2(384)
            .sub(&big_pow2(128))
            .sub(&big_pow2(96))
            .add(&big_pow2(32))
            .sub(&one),
        "p_521" => big_pow2(521).sub(&one),
        "p_sm2" => big_pow2(256)
            .sub(&big_pow2(224))
            .sub(&big_pow2(96))
            .add(&big_pow2(64))
            .sub(&one),
        "m_25519" => {
            big_from_hex("80000000000000000000000000000000A6F7CEF517BCE6B2C09318D2E7AE9F68")
        }
        "n_256k1" => big_pow2(256).sub(
            &BigInt::from_decimal("432420386565659656852420866394968145599")
                .unwrap_or_else(BigInt::zero),
        ),
        "n_sm2" => big_from_hex("FFFFFFFEFFFFFFFFFFFFFFFFFFFFFFFF7203DF6B21C6052B53BBF40939D54123"),
        _ => return None,
    })
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub kind: String,
    pub arch: String,
    pub width: i64,
    pub input_width: Option<i64>,
    pub modulus_name: Option<String>,
    pub modulus: Option<BigInt>,
    pub exponent: Option<i64>,
    pub precondition: Option<String>,
    pub args: Vec<String>,
}

fn re_find(pattern: &str, text: &str) -> Result<Option<RegexMatch>, String> {
    let regex = Regex::new(pattern)?;
    Ok(regex.find(text))
}

fn re_find_dotall(pattern: &str, text: &str) -> Result<Option<RegexMatch>, String> {
    let regex = Regex::new_with(
        pattern,
        RegexOptions {
            dotall: true,
            ..RegexOptions::default()
        },
    )?;
    Ok(regex.find(text))
}

fn refusal_json(reason: &str, detail: &str) -> Refusal {
    Refusal::new(reason, detail)
}

pub fn derive_spec(statement_text: &str) -> Result<Spec, Refusal> {
    let arch_match = re_find(r"ensures\s+(arm|x86)\b", statement_text)
        .map_err(|e| Refusal::new("regex-error", e))?;
    let Some(arch_match) = arch_match else {
        return Err(refusal_json("statement-arch-not-found", ""));
    };
    let arch = arch_match
        .group(statement_text, 1)
        .unwrap_or("")
        .to_string();
    let args_match = re_find(r"C_ARGUMENTS\s*\[([^\]]+)\]", statement_text)
        .map_err(|e| Refusal::new("regex-error", e))?;
    let Some(args_match) = args_match else {
        return Err(refusal_json("statement-arguments-not-found", ""));
    };
    let args: Vec<String> = args_match
        .group(statement_text, 1)
        .unwrap_or("")
        .split(';')
        .map(|part| part.trim().to_string())
        .collect();
    if statement_text.contains("C_RETURN s = word_umax a b") && args == ["a", "b"] {
        return Ok(Spec {
            kind: "word_max".to_string(),
            arch,
            width: 1,
            input_width: None,
            modulus_name: None,
            modulus: None,
            exponent: None,
            precondition: None,
            args,
        });
    }
    if statement_text.contains("C_RETURN s = word_umin a b") && args == ["a", "b"] {
        return Ok(Spec {
            kind: "word_min".to_string(),
            arch,
            width: 1,
            input_width: None,
            modulus_name: None,
            modulus: None,
            exponent: None,
            precondition: None,
            args,
        });
    }
    let width_match = re_find(
        r"bignum_from_memory\s*\(\s*z\s*,\s*(?:8\s*\*\s*)?(\d+)\s*\)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    let Some(width_match) = width_match else {
        return Err(refusal_json(
            "statement-output-width-not-found",
            "dynamic or non-numeric bignum_from_memory width",
        ));
    };
    let width: i64 = width_match
        .group(statement_text, 1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let make_spec = |kind: &str,
                     modulus_name: Option<String>,
                     input_width: Option<i64>,
                     exponent: Option<i64>,
                     precondition: Option<String>|
     -> Result<Spec, Refusal> {
        let modulus = if let Some(name) = &modulus_name {
            match modulus_value(name) {
                Some(value) => Some(value),
                None => {
                    return Err(refusal_json(
                        "unsupported-modulus-constant",
                        &format!(
                            "modulus {} is not in the committed-constant table",
                            gov_util::py_repr(name)
                        ),
                    ))
                }
            }
        } else {
            None
        };
        Ok(Spec {
            kind: kind.to_string(),
            arch: arch.clone(),
            width,
            input_width,
            modulus_name,
            modulus,
            exponent,
            precondition,
            args: args.clone(),
        })
    };

    let add_m = re_find(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*\(\s*m\s*\+\s*n\s*\)\s*MOD\s+([A-Za-z0-9_]+)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = add_m {
        if args == ["z", "x", "y"] {
            return make_spec(
                "add",
                m.group(statement_text, 1).map(|s| s.to_string()),
                None,
                None,
                None,
            );
        }
    }
    let sub_m = re_find(
        r"&\(bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\)\s*=\s*\(&m\s*-\s*&n\)\s*rem\s*&([A-Za-z0-9_]+)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = sub_m {
        if args == ["z", "x", "y"] {
            return make_spec(
                "sub",
                m.group(statement_text, 1).map(|s| s.to_string()),
                None,
                None,
                None,
            );
        }
    }
    let double_m = re_find(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*\(2\s*\*\s*n\)\s*MOD\s+([A-Za-z0-9_]+)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = double_m {
        if args == ["z", "x"] {
            return make_spec(
                "double",
                m.group(statement_text, 1).map(|s| s.to_string()),
                None,
                None,
                None,
            );
        }
    }
    let optneg_m = re_find(
        r"if\s*~\(p\s*=\s*word\s*0\)\s*then\s*\(\s*([A-Za-z0-9_]+)\s*-\s*n\s*\)\s*MOD\s*([A-Za-z0-9_]+)\s*else\s*n",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = optneg_m {
        let first = m.group(statement_text, 1).unwrap_or("");
        let second = m.group(statement_text, 2).unwrap_or("");
        if args == ["z", "p", "x"] && first == second {
            return make_spec(
                "optneg",
                Some(first.to_string()),
                None,
                None,
                Some("n < p".to_string()),
            );
        }
    }
    let neg_m = re_find(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*\(\s*([A-Za-z0-9_]+)\s*-\s*n\s*\)\s*MOD\s*([A-Za-z0-9_]+)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = neg_m {
        let first = m.group(statement_text, 1).unwrap_or("");
        let second = m.group(statement_text, 2).unwrap_or("");
        if args == ["z", "x"] && first == second {
            let pattern = format!(r"n\s*<=\s*{}", regex_escape(first));
            let le = re_find(&pattern, statement_text).ok().flatten().is_some();
            let pre = if le { "n <= p" } else { "n < p" };
            return make_spec(
                "neg",
                Some(first.to_string()),
                None,
                None,
                Some(pre.to_string()),
            );
        }
    }
    let mod_m = re_find(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*n\s*MOD\s+([A-Za-z0-9_]+)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = mod_m {
        if args == ["z", "x"] {
            return make_spec(
                "mod",
                m.group(statement_text, 1).map(|s| s.to_string()),
                None,
                None,
                None,
            );
        }
    }
    let mux_m = re_find_dotall(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*if\s*~\(p\s*=\s*word\s*0\)\s*then\s*m\s*else\s*n",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if mux_m.is_some() && args == ["p", "z", "x", "y"] {
        return make_spec("mux", None, None, None, None);
    }
    let sqr_m = re_find(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*a\s*EXP\s*2",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if sqr_m.is_some() && args == ["z", "x"] {
        let in_m = re_find(
            r"bignum_from_memory\s*\(\s*x\s*,\s*(\d+)\s*\)",
            statement_text,
        )
        .map_err(|e| Refusal::new("regex-error", e))?;
        let Some(in_m) = in_m else {
            return Err(refusal_json("statement-input-width-not-found", ""));
        };
        let in_width: i64 = in_m
            .group(statement_text, 1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if width != 2 * in_width {
            return Err(refusal_json(
                "statement-sqr-width-mismatch",
                &format!("output width {width} != 2 * input width {in_width}"),
            ));
        }
        return make_spec("sqr", None, Some(in_width), None, None);
    }
    let sqrmod_m = re_find(
        r"\(\s*n\s*<\s*p_521\s*==>\s*bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*\(\s*n\s*EXP\s*2\s*\)\s*MOD\s+([A-Za-z0-9_]+)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = sqrmod_m {
        if args == ["z", "x"] {
            return make_spec(
                "sqrmod",
                m.group(statement_text, 1).map(|s| s.to_string()),
                None,
                None,
                Some("n < p".to_string()),
            );
        }
    }
    let half_m = re_find(
        r"inverse_mod\s+([A-Za-z0-9_]+)\s+2\s*\*\s*n\s*\)\s*MOD\s+([A-Za-z0-9_]+)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = half_m {
        let first = m.group(statement_text, 1).unwrap_or("");
        let second = m.group(statement_text, 2).unwrap_or("");
        if args == ["z", "x"] && first == second {
            return make_spec(
                "half",
                Some(first.to_string()),
                None,
                None,
                Some("n < p".to_string()),
            );
        }
    }
    let mul_m = re_find(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*a\s*\*\s*b",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if mul_m.is_some() && args == ["z", "x", "y"] {
        let in_m = re_find(
            r"bignum_from_memory\s*\(\s*x\s*,\s*(\d+)\s*\)",
            statement_text,
        )
        .map_err(|e| Refusal::new("regex-error", e))?;
        let Some(in_m) = in_m else {
            return Err(refusal_json("statement-input-width-not-found", ""));
        };
        let in_width: i64 = in_m
            .group(statement_text, 1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if width != 2 * in_width {
            return Err(refusal_json(
                "statement-mul-width-mismatch",
                &format!("output width {width} != 2 * input width {in_width}"),
            ));
        }
        return make_spec("mul", None, Some(in_width), None, None);
    }
    let demont_m = re_find(
        r"inverse_mod\s+([A-Za-z0-9_]+)\s+\(2\s*EXP\s*(\d+)\)\s*\*\s*a\)\s*MOD\s*([A-Za-z0-9_]+)",
        statement_text,
    )
    .map_err(|e| Refusal::new("regex-error", e))?;
    if let Some(m) = demont_m {
        let first = m.group(statement_text, 1).unwrap_or("");
        let third = m.group(statement_text, 3).unwrap_or("");
        if args == ["z", "x"] && first == third {
            let exponent: i64 = m
                .group(statement_text, 2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            return make_spec(
                "demont",
                Some(first.to_string()),
                None,
                Some(exponent),
                None,
            );
        }
    }
    Err(refusal_json(
        "no-concrete-spec-oracle",
        "statement postcondition is not one of the supported concrete spec templates",
    ))
}

fn regex_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if matches!(
            ch,
            '.' | '^' | '$' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn interesting_values(modulus: Option<&BigInt>, width: i64, limit: usize) -> Vec<BigInt> {
    let bits = 64 * width;
    let max_val = big_pow2(bits as u64).sub(&BigInt::one());
    let u64_max = big_u64(MASK64);
    let mut candidates: Vec<BigInt> = vec![
        BigInt::zero(),
        BigInt::one(),
        BigInt::from_i64(2),
        BigInt::from_i64(3),
        u64_max.clone(),
        u64_max.sub(&BigInt::one()),
        u64_max.sub(&BigInt::from_i64(18)),
        u64_max.sub(&BigInt::from_i64(19)),
        u64_max.sub(&BigInt::from_i64(37)),
        u64_max.sub(&BigInt::from_i64(40)),
        big_pow2(63),
        big_pow2(64),
        max_val.clone(),
        max_val.sub(&BigInt::one()),
    ];
    let mut alt = BigInt::zero();
    let mut alt2 = BigInt::zero();
    for i in 0..width as u64 {
        alt = alt.add(&big_u64(0xAAAAAAAAAAAAAAAA).shl(64 * i));
        alt2 = alt2.add(&big_u64(0x5555555555555555).shl(64 * i));
    }
    candidates.push(alt);
    candidates.push(alt2);
    if let Some(modulus) = modulus {
        let half_minus = modulus.sub(&BigInt::one()).floor_div(&BigInt::from_i64(2));
        let half_plus = modulus.add(&BigInt::one()).floor_div(&BigInt::from_i64(2));
        let bit_len = modulus.bit_length().max(1);
        candidates.extend([
            modulus.sub(&BigInt::one()),
            modulus.sub(&BigInt::from_i64(2)),
            modulus.clone(),
            modulus.add(&BigInt::one()),
            half_minus,
            half_plus,
            big_pow2(bit_len - 1),
        ]);
    }
    let high = big_pow2(bits.saturating_sub(2).max(0) as u64);
    for low in [
        BigInt::zero(),
        BigInt::one(),
        big_u64(MASK64),
        big_u64(MASK64 - 18),
        big_u64(0x5555555555555555),
        big_u64(0xAAAAAAAAAAAAAAAA),
    ] {
        candidates.push(high.add(&low));
    }
    for i in 0..width as u64 {
        candidates.push(big_pow2(64 * i));
        candidates.push(big_pow2(64 * i + 63));
        candidates.push(u64_max.shl(64 * i));
        candidates.push(big_u64(0xAAAAAAAAAAAAAAAA).shl(64 * i));
        candidates.push(big_u64(0x5555555555555555).shl(64 * i));
    }
    for i in 0..width as u64 {
        for j in (i + 1)..width as u64 {
            for limb in [1u64, 0x5555555555555555, 0xAAAAAAAAAAAAAAAA] {
                candidates.push(big_u64(limb).shl(64 * i).add(&big_u64(limb).shl(64 * j)));
            }
        }
    }
    let mut out: Vec<BigInt> = Vec::new();
    for value in candidates {
        if value.cmp(&BigInt::zero()) == std::cmp::Ordering::Equal
            || value.cmp(&BigInt::zero()) == std::cmp::Ordering::Greater
        {
            if value.cmp(&max_val) == std::cmp::Ordering::Greater {
                continue;
            }
        } else {
            continue;
        }
        if out.iter().any(|v| v == &value) {
            continue;
        }
        out.push(value);
        if out.len() >= limit {
            break;
        }
    }
    out
}

pub struct ConcreteSpecTask {
    pub spec: Spec,
    pub kind: String,
    pub width: i64,
    pub in_width: i64,
    pub name: String,
    pub routine: Routine,
    pub word_count: usize,
    pub alias_modes: Vec<String>,
    pub x_base: u64,
    pub y_base: u64,
    pub z_disjoint: u64,
    pub sentinel: u64,
}

impl ConcreteSpecTask {
    pub fn new(
        spec: &Spec,
        instructions: &[String],
        name: &str,
    ) -> Result<ConcreteSpecTask, CcRefusal> {
        Self::new_with_profile(spec, instructions, name, false)
    }

    pub fn new_legacy(
        spec: &Spec,
        instructions: &[String],
        name: &str,
    ) -> Result<ConcreteSpecTask, CcRefusal> {
        Self::new_with_profile(spec, instructions, name, true)
    }

    fn new_with_profile(
        spec: &Spec,
        instructions: &[String],
        name: &str,
        legacy: bool,
    ) -> Result<ConcreteSpecTask, CcRefusal> {
        if spec.arch != "arm" {
            return Err(CcRefusal::new(
                "unsupported-arch",
                format!(
                    "concrete model supports arm only, got {}",
                    gov_util::py_repr(&spec.arch)
                ),
            ));
        }
        let kind = spec.kind.clone();
        let width = spec.width;
        let routine = if legacy {
            cc::compile_routine_legacy(name, "arm", instructions)?
        } else {
            cc::compile_routine(name, "arm", instructions)?
        };
        let (word_count, alias_modes, in_width) = match kind.as_str() {
            "add" | "sub" => (
                2 * width as usize,
                vec!["disjoint", "exact_z_x", "exact_z_y"],
                0,
            ),
            "double" | "neg" | "mod" | "demont" => {
                (width as usize, vec!["disjoint", "exact_z_x"], 0)
            }
            "optneg" => (1 + width as usize, vec!["disjoint", "exact_z_x"], 0),
            "mux" => (
                1 + 2 * width as usize,
                vec!["disjoint", "exact_z_x", "exact_z_y"],
                0,
            ),
            "mul" => {
                let iw = spec.input_width.unwrap_or(0);
                (
                    2 * iw as usize,
                    vec!["disjoint", "exact_z_x", "exact_z_y"],
                    iw,
                )
            }
            "sqr" => {
                let iw = spec.input_width.unwrap_or(0);
                (iw as usize, vec!["disjoint", "exact_z_x"], iw)
            }
            "sqrmod" | "half" => (width as usize, vec!["disjoint", "exact_z_x"], 0),
            "word_max" | "word_min" => (2, vec!["disjoint"], 0),
            other => return Err(CcRefusal::new("unsupported-spec-kind", other.to_string())),
        };
        Ok(ConcreteSpecTask {
            spec: spec.clone(),
            kind,
            width,
            in_width,
            name: name.to_string(),
            routine,
            word_count,
            alias_modes: alias_modes.into_iter().map(|s| s.to_string()).collect(),
            x_base: 0x10000,
            y_base: 0x20000,
            z_disjoint: 0x30000,
            sentinel: 0x5A5A5A5A5A5A5A5A,
        })
    }

    fn bases(&self, alias_mode: &str) -> Result<(u64, u64, u64), CcRefusal> {
        match alias_mode {
            "disjoint" => Ok((self.x_base, self.y_base, self.z_disjoint)),
            "exact_z_x" => Ok((self.x_base, self.y_base, self.x_base)),
            "exact_z_y" => Ok((self.x_base, self.y_base, self.y_base)),
            _ => Err(CcRefusal::new(
                "bad-alias-mode",
                format!("unknown alias mode {}", gov_util::py_repr(alias_mode)),
            )),
        }
    }

    fn values_allowed(&self, values: &[u64]) -> bool {
        let modulus = match &self.spec.modulus {
            Some(value) => value,
            None => return true,
        };
        match self.kind.as_str() {
            "add" | "sub" => {
                let x = limbs_to_bigint(&values[..self.width as usize]);
                let y = limbs_to_bigint(&values[self.width as usize..2 * self.width as usize]);
                x.cmp(modulus) != std::cmp::Ordering::Greater
                    && x.cmp(modulus) != std::cmp::Ordering::Equal
                    && y.cmp(modulus) != std::cmp::Ordering::Greater
                    && y.cmp(modulus) != std::cmp::Ordering::Equal
            }
            "double" | "optneg" | "demont" | "sqrmod" | "half" => {
                let offset = if self.kind == "optneg" { 1 } else { 0 };
                let x = limbs_to_bigint(&values[offset..]);
                x.cmp(modulus) == std::cmp::Ordering::Less
            }
            "neg" => {
                let x = limbs_to_bigint(values);
                if self.spec.precondition.as_deref() == Some("n <= p") {
                    x.cmp(modulus) != std::cmp::Ordering::Greater
                } else {
                    x.cmp(modulus) == std::cmp::Ordering::Less
                }
            }
            _ => true,
        }
    }

    fn push_unique_cases(&self, cases: Vec<(String, Vec<u64>)>) -> Vec<(String, Vec<u64>)> {
        let mut seen: BTreeSet<Vec<u64>> = BTreeSet::new();
        let mut unique = Vec::new();
        for (label, values) in cases {
            if seen.contains(&values) || !self.values_allowed(&values) {
                continue;
            }
            seen.insert(values.clone());
            unique.push((label, values));
        }
        unique
    }
}

impl ConcreteTask for ConcreteSpecTask {
    fn routine(&self) -> &Routine {
        &self.routine
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn family(&self) -> String {
        "sampled-statement-spec".to_string()
    }
    fn word_count(&self) -> usize {
        self.word_count
    }
    fn alias_modes(&self) -> Vec<String> {
        self.alias_modes.clone()
    }
    fn build_case(
        &self,
        values: &[u64],
        alias_mode: &str,
        input_kind: &str,
    ) -> Result<InputCase, CcRefusal> {
        if values.len() != self.word_count {
            return Err(CcRefusal::new(
                "bad-values",
                format!("expected {} words, got {}", self.word_count, values.len()),
            ));
        }
        let (x_base, y_base, z_base) = self.bases(alias_mode)?;
        let mut memory = BTreeMap::new();
        let mut regs = vec![0u64; 32];
        let pattern = 0x9E3779B97F4A7C15u64;
        for index in 1..31usize {
            regs[index] = pattern.wrapping_mul((index + 1) as u64);
        }
        let mut output_limbs = self.width as usize;
        let mut output_addr = z_base;
        if matches!(self.kind.as_str(), "word_max" | "word_min") {
            regs[0] = values[0];
            regs[1] = values[1];
            return Ok(InputCase {
                values: values.to_vec(),
                alias_mode: alias_mode.to_string(),
                registers: regs,
                memory,
                output_addr: 0,
                output_limbs: 0,
                input_kind: input_kind.to_string(),
                flags: None,
            });
        }
        let w = self.width as usize;
        match self.kind.as_str() {
            "add" | "sub" => {
                let x = limbs_to_bigint(&values[..w]);
                let y = limbs_to_bigint(&values[w..2 * w]);
                for (i, limb) in limbs_of(&x, w).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, x_base + 8 * i as u64, limb);
                }
                for (i, limb) in limbs_of(&y, w).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, y_base + 8 * i as u64, limb);
                }
                regs[0] = z_base;
                regs[1] = x_base;
                regs[2] = y_base;
            }
            "double" | "neg" | "mod" | "demont" | "sqrmod" | "half" => {
                let x = limbs_to_bigint(&values[..w]);
                for (i, limb) in limbs_of(&x, w).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, x_base + 8 * i as u64, limb);
                }
                regs[0] = z_base;
                regs[1] = x_base;
            }
            "optneg" => {
                let flag = values[0];
                let x = limbs_to_bigint(&values[1..]);
                for (i, limb) in limbs_of(&x, w).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, x_base + 8 * i as u64, limb);
                }
                regs[0] = z_base;
                regs[1] = flag;
                regs[2] = x_base;
            }
            "mux" => {
                let flag = values[0];
                let m = limbs_to_bigint(&values[1..1 + w]);
                let n = limbs_to_bigint(&values[1 + w..]);
                for (i, limb) in limbs_of(&m, w).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, x_base + 8 * i as u64, limb);
                }
                for (i, limb) in limbs_of(&n, w).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, y_base + 8 * i as u64, limb);
                }
                regs[0] = flag;
                regs[1] = z_base;
                regs[2] = x_base;
                regs[3] = y_base;
            }
            "mul" => {
                let iw = self.in_width as usize;
                let a = limbs_to_bigint(&values[..iw]);
                let b = limbs_to_bigint(&values[iw..]);
                for (i, limb) in limbs_of(&a, iw).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, x_base + 8 * i as u64, limb);
                }
                for (i, limb) in limbs_of(&b, iw).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, y_base + 8 * i as u64, limb);
                }
                regs[0] = z_base;
                regs[1] = x_base;
                regs[2] = y_base;
                output_limbs = w;
            }
            "sqr" => {
                let iw = self.in_width as usize;
                let a = limbs_to_bigint(&values[..iw]);
                for (i, limb) in limbs_of(&a, iw).into_iter().enumerate() {
                    cc::write_memory64(&mut memory, x_base + 8 * i as u64, limb);
                }
                regs[0] = z_base;
                regs[1] = x_base;
                output_limbs = w;
            }
            _ => {}
        }
        if alias_mode == "disjoint" {
            for i in 0..output_limbs as u64 {
                cc::write_memory64(&mut memory, z_base + 8 * i, self.sentinel);
            }
        }
        Ok(InputCase {
            values: values.to_vec(),
            alias_mode: alias_mode.to_string(),
            registers: regs,
            memory,
            output_addr,
            output_limbs,
            input_kind: input_kind.to_string(),
            flags: None,
        })
    }
    fn observe(&self, execution: &Execution, case: &InputCase) -> Vec<u64> {
        if matches!(self.kind.as_str(), "word_max" | "word_min") {
            return vec![execution.registers[0] & MASK64];
        }
        (0..case.output_limbs)
            .map(|i| cc::read_memory64(&execution.memory, case.output_addr + 8 * i as u64))
            .collect()
    }
    fn reference(&self, values: &[u64]) -> Result<Vec<u64>, CcRefusal> {
        if matches!(self.kind.as_str(), "word_max" | "word_min") {
            let a = values[0];
            let b = values[1];
            let result = if self.kind == "word_max" {
                a.max(b)
            } else {
                a.min(b)
            };
            return Ok(vec![result]);
        }
        let w = self.width as usize;
        let modulus_opt = self.spec.modulus.as_ref();
        let need_modulus = |kind: &str| -> Result<&BigInt, CcRefusal> {
            modulus_opt.ok_or_else(|| {
                CcRefusal::new("unsupported-spec-kind", format!("{kind} lacks modulus"))
            })
        };
        if self.kind == "mux" {
            let flag = values[0];
            if flag != 0 {
                return Ok(values[1..1 + w].to_vec());
            }
            return Ok(values[1 + w..].to_vec());
        }
        if self.kind == "mul" {
            let iw = self.in_width as usize;
            let a = limbs_to_bigint(&values[..iw]);
            let b = limbs_to_bigint(&values[iw..]);
            return Ok(limbs_of(&a.mul(&b), w));
        }
        if self.kind == "sqr" {
            let iw = self.in_width as usize;
            let a = limbs_to_bigint(&values[..iw]);
            return Ok(limbs_of(&a.mul(&a), w));
        }
        let value = match self.kind.as_str() {
            "add" | "sub" => {
                let modulus = need_modulus(&self.kind)?;
                let x = limbs_to_bigint(&values[..w]);
                let y = limbs_to_bigint(&values[w..]);
                if self.kind == "add" {
                    x.add(&y).floor_mod(modulus)
                } else {
                    x.sub(&y).floor_mod(modulus)
                }
            }
            "double" => {
                let modulus = need_modulus(&self.kind)?;
                let x = limbs_to_bigint(values);
                x.mul(&BigInt::from_i64(2)).floor_mod(modulus)
            }
            "neg" => {
                let modulus = need_modulus(&self.kind)?;
                let x = limbs_to_bigint(values);
                modulus.sub(&x).floor_mod(modulus)
            }
            "optneg" => {
                let modulus = need_modulus(&self.kind)?;
                let flag = values[0];
                let x = limbs_to_bigint(&values[1..]);
                if flag != 0 {
                    modulus.sub(&x).floor_mod(modulus)
                } else {
                    x
                }
            }
            "mod" => {
                let modulus = need_modulus(&self.kind)?;
                limbs_to_bigint(values).floor_mod(modulus)
            }
            "demont" => {
                let modulus = need_modulus(&self.kind)?;
                let x = limbs_to_bigint(values);
                let exponent = self.spec.exponent.unwrap_or(0);
                let base = big_pow2(exponent as u64).floor_mod(modulus);
                let inv = big_mod_inv(&base, modulus)
                    .map_err(|e| CcRefusal::new("modular-inverse-failed", e))?;
                inv.mul(&x).floor_mod(modulus)
            }
            "sqrmod" => {
                let modulus = need_modulus(&self.kind)?;
                let x = limbs_to_bigint(values);
                x.mul(&x).floor_mod(modulus)
            }
            "half" => {
                let modulus = need_modulus(&self.kind)?;
                let x = limbs_to_bigint(values);
                let inv = big_mod_inv(&BigInt::from_i64(2), modulus)
                    .map_err(|e| CcRefusal::new("modular-inverse-failed", e))?;
                inv.mul(&x).floor_mod(modulus)
            }
            other => return Err(CcRefusal::new("unsupported-spec-kind", other.to_string())),
        };
        Ok(limbs_of(&value, w))
    }
    fn describe(&self, _values: &[u64]) -> J {
        J::obj(vec![
            ("kind", J::str(self.kind.clone())),
            ("width", J::int(self.width)),
            (
                "modulus",
                self.spec
                    .modulus_name
                    .as_ref()
                    .map(|s| J::str(s.clone()))
                    .unwrap_or(J::Null),
            ),
            (
                "args",
                J::Arr(self.spec.args.iter().map(|s| J::str(s.clone())).collect()),
            ),
        ])
    }
    fn boundary_cases(&self) -> Vec<(String, Vec<u64>)> {
        let w = self.width as usize;
        let modulus = self.spec.modulus.as_ref();
        let mut cases: Vec<(String, Vec<u64>)> = Vec::new();
        let push_limbs = |label: String, parts: &[&[u64]], cases: &mut Vec<(String, Vec<u64>)>| {
            let mut values = Vec::new();
            for part in parts {
                values.extend_from_slice(part);
            }
            cases.push((label, values));
        };
        let push_val = |label: String, value: &BigInt, cases: &mut Vec<(String, Vec<u64>)>| {
            cases.push((label, limbs_of(value, w)));
        };
        match self.kind.as_str() {
            "word_max" | "word_min" => {
                let vals = [0u64, 1, 2, 1u64 << 63, MASK64 - 1, MASK64];
                for a in vals {
                    for b in vals {
                        cases.push((format!("a_{a}_b_{b}"), vec![a, b]));
                    }
                }
                return cases;
            }
            "add" | "sub" => {
                let mut vals = interesting_values(modulus, self.width, 80);
                if let Some(m) = modulus {
                    vals.retain(|v| v.cmp(m) == std::cmp::Ordering::Less);
                }
                for a in vals.iter().take(8) {
                    let al = limbs_of(a, w);
                    let zero = limbs_of(&BigInt::zero(), w);
                    push_limbs(format!("a_{a}_b_0"), &[&al, &zero], &mut cases);
                    push_limbs(format!("a_0_b_{a}"), &[&zero, &al], &mut cases);
                    push_limbs(format!("a_{a}_b_{a}"), &[&al, &al], &mut cases);
                }
                if let Some(m) = modulus {
                    if m.cmp(&BigInt::one()) == std::cmp::Ordering::Greater {
                        let one = BigInt::one();
                        let two = BigInt::from_i64(2);
                        let half_m = m.sub(&one).floor_div(&two);
                        let half_p = m.add(&one).floor_div(&two);
                        let pairs: Vec<(BigInt, BigInt)> = vec![
                            (m.sub(&one), one.clone()),
                            (one.clone(), m.sub(&one)),
                            (m.sub(&one), m.sub(&one)),
                            (m.sub(&one), m.sub(&two)),
                            (half_m.clone(), half_m.clone()),
                            (half_p, half_m),
                            (big_u64(MASK64), m.sub(&one)),
                            (m.sub(&one), big_u64(MASK64)),
                            (big_u64(MASK64 - 1), m.sub(&one)),
                            (m.sub(&one), big_u64(MASK64 - 1)),
                        ];
                        for (a, b) in pairs {
                            if a.cmp(m) == std::cmp::Ordering::Less
                                && b.cmp(m) == std::cmp::Ordering::Less
                            {
                                let al = limbs_of(&a, w);
                                let bl = limbs_of(&b, w);
                                push_limbs(format!("a_{a}_b_{b}"), &[&al, &bl], &mut cases);
                            }
                        }
                        let pattern_vals: Vec<BigInt> = vals
                            .iter()
                            .filter(|v| (*v).cmp(m) == std::cmp::Ordering::Less)
                            .take(28)
                            .cloned()
                            .collect();
                        for a in &pattern_vals {
                            for b in &pattern_vals {
                                let al = limbs_of(a, w);
                                let bl = limbs_of(b, w);
                                push_limbs(format!("cross_a_{a}_b_{b}"), &[&al, &bl], &mut cases);
                            }
                        }
                    }
                }
            }
            "double" | "neg" | "half" | "sqrmod" => {
                let mut vals = interesting_values(modulus, self.width, 80);
                if let Some(m) = modulus {
                    if self.kind == "neg" && self.spec.precondition.as_deref() == Some("n <= p") {
                        vals.retain(|v| v.cmp(m) != std::cmp::Ordering::Greater);
                    } else {
                        vals.retain(|v| v.cmp(m) == std::cmp::Ordering::Less);
                    }
                }
                for v in vals {
                    push_val(format!("n_{v}"), &v, &mut cases);
                }
                if let Some(m) = modulus {
                    push_val("n_eq_p".to_string(), m, &mut cases);
                    push_val(
                        "n_eq_p_minus_1".to_string(),
                        &m.sub(&BigInt::one()),
                        &mut cases,
                    );
                }
            }
            "mod" => {
                let max_val = big_pow2(64 * self.width as u64).sub(&BigInt::one());
                let mut vals = interesting_values(modulus, self.width, 80);
                vals.extend([
                    max_val.clone(),
                    max_val.sub(&BigInt::one()),
                    big_pow2(64 * (self.width as u64 - 1)),
                    big_pow2(64 * self.width as u64 - 1),
                ]);
                for v in vals {
                    if v.cmp(&BigInt::zero()) != std::cmp::Ordering::Less
                        && v.cmp(&max_val) != std::cmp::Ordering::Greater
                    {
                        push_val(format!("n_{v}"), &v, &mut cases);
                    }
                }
                if let Some(m) = modulus {
                    let offsets: Vec<BigInt> = vec![
                        BigInt::zero(),
                        BigInt::one(),
                        BigInt::from_i64(2),
                        BigInt::from_i64(3),
                        big_u64(MASK64),
                        big_u64(MASK64 - 1),
                        big_pow2(63),
                        big_pow2(64),
                        big_pow2(127),
                        big_u64(0x5555555555555555),
                        big_u64(0xAAAAAAAAAAAAAAAA),
                        big_u64(0x5555555555555555)
                            .shl(64)
                            .add(&big_u64(0x5555555555555555)),
                        big_u64(0xAAAAAAAAAAAAAAAA)
                            .shl(64)
                            .add(&big_u64(0xAAAAAAAAAAAAAAAA)),
                    ];
                    for off in offsets {
                        let v = m.add(&off);
                        if v.cmp(&BigInt::zero()) != std::cmp::Ordering::Less
                            && v.cmp(&max_val) != std::cmp::Ordering::Greater
                        {
                            push_val(format!("p_plus_{off}"), &v, &mut cases);
                        }
                    }
                    for mult in [1i64, 2, 3] {
                        let v = m.mul(&BigInt::from_i64(mult));
                        if v.cmp(&max_val) != std::cmp::Ordering::Greater {
                            push_val(format!("mult_{mult}_p"), &v, &mut cases);
                        }
                        let vm1 = v.sub(&BigInt::one());
                        if vm1.cmp(&BigInt::zero()) != std::cmp::Ordering::Less
                            && vm1.cmp(&max_val) != std::cmp::Ordering::Greater
                        {
                            push_val(format!("mult_{mult}_p_minus_1"), &vm1, &mut cases);
                        }
                    }
                }
            }
            "optneg" => {
                let vals: Vec<BigInt> = interesting_values(modulus, self.width, 80)
                    .into_iter()
                    .filter(|v| {
                        modulus
                            .map(|m| v.cmp(m) == std::cmp::Ordering::Less)
                            .unwrap_or(true)
                    })
                    .collect();
                for flag in [0u64, 1, MASK64] {
                    for v in &vals {
                        let mut values = vec![flag];
                        values.extend(limbs_of(v, w));
                        cases.push((format!("flag_{flag}_n_{v}"), values));
                    }
                }
            }
            "mux" => {
                let limb_vals = [0u64, 1, MASK64, 0xAAAAAAAAAAAAAAAA, 0x5555555555555555];
                for flag in [0u64, 1, MASK64] {
                    for (idx, lv) in limb_vals.iter().enumerate() {
                        let m = vec![*lv; w];
                        let n = vec![limb_vals[(idx + 1) % limb_vals.len()]; w];
                        let mut values = vec![flag];
                        values.extend(m);
                        values.extend(n);
                        cases.push((format!("flag_{flag}_m_{lv}"), values));
                    }
                }
            }
            "mul" => {
                let iw = self.in_width as usize;
                let small = [0u64, 1, 2, MASK64, 1u64 << 63];
                for a in small {
                    for b in small {
                        let mut values = limbs_of(&big_u64(a), iw);
                        values.extend(limbs_of(&big_u64(b), iw));
                        cases.push((format!("a_{a}_b_{b}"), values));
                    }
                }
                let max_in = big_pow2(64 * iw as u64).sub(&BigInt::one());
                let mut values = limbs_of(&max_in, iw);
                values.extend(limbs_of(&max_in, iw));
                cases.push(("max_max".to_string(), values));
            }
            "sqr" => {
                let iw = self.in_width as usize;
                for a in [0u64, 1, 2, MASK64, 1u64 << 63] {
                    cases.push((format!("a_{a}"), limbs_of(&big_u64(a), iw)));
                }
                let max_in = big_pow2(64 * iw as u64).sub(&BigInt::one());
                cases.push(("max".to_string(), limbs_of(&max_in, iw)));
            }
            "demont" => {
                let vals: Vec<BigInt> = interesting_values(modulus, self.width, 80)
                    .into_iter()
                    .filter(|v| {
                        modulus
                            .map(|m| v.cmp(m) == std::cmp::Ordering::Less)
                            .unwrap_or(true)
                    })
                    .collect();
                for v in vals {
                    push_val(format!("a_{v}"), &v, &mut cases);
                }
            }
            _ => {}
        }
        self.push_unique_cases(cases)
    }
    fn carry_cases(&self) -> Vec<(String, Vec<u64>)> {
        let w = self.width as usize;
        let modulus = self.spec.modulus.as_ref();
        let mut cases: Vec<(String, Vec<u64>)> = Vec::new();
        match self.kind.as_str() {
            "add" | "sub" => {
                let Some(m) = modulus else {
                    return cases;
                };
                let one = BigInt::one();
                let two = BigInt::from_i64(2);
                let half = m.sub(&one).floor_div(&two);
                let pairs: Vec<(BigInt, BigInt)> = vec![
                    (m.sub(&one), m.sub(&one)),
                    (m.sub(&one), m.sub(&two)),
                    (m.sub(&two), one.clone()),
                    (half.clone(), half.add(&one)),
                    (big_u64(MASK64), m.sub(&one)),
                    (m.sub(&one), big_u64(MASK64)),
                    (big_u64(MASK64 - 18), m.sub(&one)),
                    (big_u64(MASK64 - 19), m.sub(&one)),
                ];
                for (a, b) in pairs {
                    if a.cmp(&BigInt::zero()) != std::cmp::Ordering::Less
                        && a.cmp(m) == std::cmp::Ordering::Less
                        && b.cmp(&BigInt::zero()) != std::cmp::Ordering::Less
                        && b.cmp(m) == std::cmp::Ordering::Less
                    {
                        let mut values = limbs_of(&a, w);
                        values.extend(limbs_of(&b, w));
                        cases.push((format!("carry_{a}_{b}"), values));
                    }
                }
            }
            "double" | "neg" | "optneg" | "mod" | "demont" | "half" | "sqrmod" => {
                let Some(m) = modulus else {
                    return cases;
                };
                let mut candidates: Vec<BigInt> = vec![
                    m.sub(&BigInt::one()),
                    m.floor_div(&BigInt::from_i64(2)),
                    m.add(&BigInt::one()).floor_div(&BigInt::from_i64(2)),
                ];
                if matches!(self.kind.as_str(), "mod" | "demont") {
                    candidates.push(m.clone());
                    candidates.push(m.mul(&BigInt::from_i64(2)).sub(&BigInt::one()));
                    let max_val = big_pow2(64 * self.width as u64).sub(&BigInt::one());
                    candidates.retain(|v| {
                        v.cmp(&BigInt::zero()) != std::cmp::Ordering::Less
                            && v.cmp(&max_val) != std::cmp::Ordering::Greater
                    });
                }
                for value in candidates {
                    if self.kind == "optneg" {
                        for flag in [0u64, 1] {
                            let mut values = vec![flag];
                            values.extend(limbs_of(&value, w));
                            cases.push((format!("flag_{flag}_n_{value}"), values));
                        }
                    } else {
                        cases.push((format!("n_{value}"), limbs_of(&value, w)));
                    }
                }
            }
            "mul" => {
                let iw = self.in_width as usize;
                let max_in = big_pow2(64 * self.in_width as u64).sub(&BigInt::one());
                let mut values = limbs_of(&max_in, iw);
                values.extend(limbs_of(&max_in, iw));
                cases.push(("max_x_max".to_string(), values));
                let mut values = limbs_of(&max_in, iw);
                values.extend(limbs_of(&BigInt::one(), iw));
                cases.push(("max_x_one".to_string(), values));
            }
            "sqr" => {
                let iw = self.in_width as usize;
                let max_in = big_pow2(64 * self.in_width as u64).sub(&BigInt::one());
                cases.push(("max".to_string(), limbs_of(&max_in, iw)));
            }
            "mux" => {
                for flag in [0u64, 1] {
                    let m: Vec<u64> = (0..w)
                        .map(|i| {
                            if i % 2 == 0 {
                                0xAAAAAAAAAAAAAAAA
                            } else {
                                0x5555555555555555
                            }
                        })
                        .collect();
                    let n: Vec<u64> = (0..w)
                        .map(|i| {
                            if i % 2 == 0 {
                                0x5555555555555555
                            } else {
                                0xAAAAAAAAAAAAAAAA
                            }
                        })
                        .collect();
                    let mut values = vec![flag];
                    values.extend(m);
                    values.extend(n);
                    cases.push((format!("alt_flag_{flag}"), values));
                }
            }
            _ => {}
        }
        self.push_unique_cases(cases)
    }
    fn random_values(&self, rng: &mut PythonRandom) -> Vec<u64> {
        let w = self.width as usize;
        match self.kind.as_str() {
            "word_max" | "word_min" => vec![rng.getrandbits64(), rng.getrandbits64()],
            "add" | "sub" => {
                let m = self.spec.modulus.as_ref().unwrap();
                let x = rng.randbelow(m);
                let y = rng.randbelow(m);
                let mut values = limbs_of(&x, w);
                values.extend(limbs_of(&y, w));
                values
            }
            "double" => {
                let m = self.spec.modulus.as_ref().unwrap();
                limbs_of(&rng.randbelow(m), w)
            }
            "neg" => {
                let m = self.spec.modulus.as_ref().unwrap();
                let upper = if self.spec.precondition.as_deref() == Some("n <= p") {
                    m.add(&BigInt::one())
                } else {
                    m.clone()
                };
                limbs_of(&rng.randbelow(&upper), w)
            }
            "mod" => (0..w).map(|_| rng.getrandbits64()).collect(),
            "optneg" => {
                let flag = rng.getrandbits64();
                let m = self.spec.modulus.as_ref().unwrap();
                let mut values = vec![flag];
                values.extend(limbs_of(&rng.randbelow(m), w));
                values
            }
            "mux" => {
                let flag = if rng.randbelow(&BigInt::from_i64(2)) == BigInt::zero() {
                    0u64
                } else {
                    rng.getrandbits64()
                };
                let mut values = vec![flag];
                for _ in 0..w {
                    values.push(rng.getrandbits64());
                }
                for _ in 0..w {
                    values.push(rng.getrandbits64());
                }
                values
            }
            "mul" => {
                let iw = self.in_width as usize;
                let mut values: Vec<u64> = (0..iw).map(|_| rng.getrandbits64()).collect();
                values.extend((0..iw).map(|_| rng.getrandbits64()));
                values
            }
            "sqr" => {
                let iw = self.in_width as usize;
                (0..iw).map(|_| rng.getrandbits64()).collect()
            }
            "demont" => {
                let m = self.spec.modulus.as_ref().unwrap();
                limbs_of(&rng.randbelow(m), w)
            }
            "sqrmod" | "half" => {
                let m = self.spec.modulus.as_ref().unwrap();
                limbs_of(&rng.randbelow(m), w)
            }
            _ => Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Statement mutation
// ---------------------------------------------------------------------------

fn find_statement_spans(statement_text: &str) -> Vec<(usize, usize)> {
    let Ok(regex) = Regex::new(r"ensures\s+(?:arm|x86)\b") else {
        return Vec::new();
    };
    let Some(found) = regex.find(statement_text) else {
        return Vec::new();
    };
    let binder_re = Regex::new(r"^\(\\s'?\.").ok();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut depth = 0i32;
    let mut span_start: Option<usize> = None;
    for (offset, ch) in statement_text[found.end..].char_indices() {
        let i = found.end + offset;
        if ch == '(' {
            if depth == 0 {
                if let Some(re) = &binder_re {
                    if re.find(&statement_text[i..]).is_some() {
                        span_start = Some(i);
                    }
                }
            }
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
            if depth < 0 {
                return Vec::new();
            }
            if depth == 0 {
                if let Some(start) = span_start {
                    spans.push((start, i + 1));
                    span_start = None;
                }
            }
        }
    }
    if depth != 0 {
        return Vec::new();
    }
    spans
}

pub struct GenericStatementMutant {
    pub id: String,
    pub operator: String,
    pub description: String,
    pub old_text: String,
    pub new_text: String,
    pub mutant_statement: String,
    pub mutant_statement_sha256: String,
    pub old_text_sha256: String,
}

pub fn generate_generic_statement_mutants(
    statement_text: &str,
) -> Result<Vec<GenericStatementMutant>, Refusal> {
    if statement_text.trim().is_empty() {
        return Err(Refusal::new("empty-statement", "statement text is empty"));
    }
    let spans = find_statement_spans(statement_text);
    if spans.len() != 2 {
        return Err(Refusal::new(
            "statement-layout-unrecognized",
            format!(
                "expected two top-level (\\s. ...) pre/postcondition spans after ensures, found {}",
                spans.len()
            ),
        ));
    }
    let (pre_start, pre_end) = spans[0];
    let (post_start, post_end) = spans[1];
    if post_start < pre_start {
        return Err(Refusal::new(
            "statement-layout-unrecognized",
            "postcondition precedes precondition",
        ));
    }
    let original_sha = sha256_text(statement_text);
    let binder_re = Regex::new(r"^\(\\s'?\.").ok();
    let mut mutants = Vec::new();
    for (ident, operator, description, start, end) in [
        (
            "S1",
            "weaken_conclusion",
            "replace the postcondition with the trivial postcondition (binder T): strongest conclusion weakening",
            post_start,
            post_end,
        ),
        (
            "S2",
            "loosen_precondition",
            "replace the precondition with the trivial precondition (binder T): assume nothing about the entry state",
            pre_start,
            pre_end,
        ),
    ] {
        let old_text = &statement_text[start..end];
        let binder = match &binder_re {
            Some(re) => match re.find(old_text) {
                Some(found) => old_text[1..found.end].to_string(),
                None => "\\s.".to_string(),
            },
            None => "\\s.".to_string(),
        };
        let new_text = format!("({binder} T)");
        let mutated = format!("{}{}{}", &statement_text[..start], new_text, &statement_text[end..]);
        if mutated == statement_text {
            return Err(Refusal::new("statement-no-change", operator));
        }
        let mutated_sha = sha256_text(&mutated);
        if mutated_sha == original_sha {
            return Err(Refusal::new("statement-no-change", operator));
        }
        mutants.push(GenericStatementMutant {
            id: ident.to_string(),
            operator: operator.to_string(),
            description: description.to_string(),
            old_text_sha256: sha256_text(old_text),
            old_text: old_text.to_string(),
            new_text,
            mutant_statement: mutated,
            mutant_statement_sha256: mutated_sha,
        });
    }
    Ok(mutants)
}

fn sanitize_task_name(task: &str) -> String {
    task.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

fn ref_string(value: Option<&J>) -> Option<String> {
    match value {
        Some(J::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

fn opt_display(value: Option<String>) -> String {
    value.unwrap_or_else(|| "None".to_string())
}

fn merge_object(base: J, additions: Vec<(&str, J)>) -> J {
    let mut out = base;
    for (key, value) in additions {
        out.insert(key, value);
    }
    out
}

// ---------------------------------------------------------------------------
// Instruction mutation with statement-derived concrete specification
// ---------------------------------------------------------------------------

pub fn summarize_result(result: &J) -> J {
    let coverage = match result.get("coverage") {
        Some(J::Obj(_)) => result.get("coverage").cloned().unwrap_or(J::Null),
        _ => J::obj(Vec::<(String, J)>::new()),
    };
    J::obj(vec![
        ("status", jval(result, "status")),
        ("routine_sha256", jval(result, "routine_sha256")),
        ("instruction_count", jval(result, "instruction_count")),
        ("cases_run", jval(result, "cases_run")),
        ("cases_planned", jval(result, "cases_planned")),
        ("budget_exhausted", jval(result, "budget_exhausted")),
        ("proves_correct", J::Bool(false)),
        ("bounded", J::Bool(true)),
        ("coverage_limited", J::Bool(true)),
        ("counterexample", mh::summarize_counterexample(result)),
        (
            "coverage",
            J::obj(vec![
                ("alias_modes", jval(&coverage, "alias_modes")),
                ("by_input_kind", jval(&coverage, "by_input_kind")),
                (
                    "non_disjoint_alias_cases",
                    jval(&coverage, "non_disjoint_alias_cases"),
                ),
            ]),
        ),
    ])
}

pub struct Preprocessed {
    pub text: String,
    pub meta: J,
}

pub fn preprocess_source(source_path: &Path) -> Result<Preprocessed, Refusal> {
    mh::check_path_allowed(source_path).map_err(from_mh)?;
    let root = root();
    let include_rel = relative_path(&root.join(S2N_INCLUDE_REL));
    let source_rel = relative_path(source_path);
    let cmd = vec![
        "cpp".to_string(),
        "-E".to_string(),
        format!("-I{include_rel}"),
        "-xassembler-with-cpp".to_string(),
        "-P".to_string(),
        source_rel,
    ];
    let output = Command::new("cpp")
        .args(&cmd[1..])
        .current_dir(&root)
        .output()
        .map_err(|e| Refusal::new("preprocess-failed", format!("cpp: {e}")))?;
    let rc = output.status.code().unwrap_or(-1) as i64;
    if rc != 0 {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let excerpt: String = stderr.chars().take(300).collect();
        return Err(Refusal::new(
            "preprocess-failed",
            format!("cpp rc={rc}: {excerpt}"),
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout).replace(';', "\n");
    let meta = J::obj(vec![
        ("command", J::str(cmd.join(" "))),
        ("rc", J::int(rc)),
        ("preprocessed_sha256", J::str(sha256_text(&text))),
    ]);
    Ok(Preprocessed { text, meta })
}

fn source_for_artifact(object_path: Option<&str>) -> Option<String> {
    let object_path = object_path?;
    let path = Path::new(object_path);
    match path.extension().and_then(|e| e.to_str()) {
        Some("o") | Some("obj") => Some(
            path.with_extension("S")
                .to_string_lossy()
                .replace('\\', "/"),
        ),
        _ => None,
    }
}

pub fn input_evidence(entry: &J, root: &Path) -> (J, Vec<J>) {
    let mut problems: Vec<J> = Vec::new();
    let mut inputs: Vec<(String, J)> = Vec::new();
    let task_answer_path = jstr(entry, "answer_path").unwrap_or_default();
    let answer_bytes = mh::read_bytes_allowed(&root.join(&task_answer_path));
    match answer_bytes {
        Ok(bytes) => {
            let answer_sha = sha256_bytes(&bytes);
            inputs.push(("answer_path".into(), J::str(task_answer_path.clone())));
            inputs.push(("answer_sha256".into(), J::str(answer_sha.clone())));
            inputs.push((
                "admission_answer_sha256".into(),
                jval(entry, "answer_sha256"),
            ));
            inputs.push(("answer_bytes".into(), J::int(bytes.len() as i64)));
            let ok = Some(answer_sha.clone()) == ref_string(entry.get("answer_sha256"));
            inputs.push(("answer_digest_ok".into(), J::Bool(ok)));
            if !ok {
                problems.push(J::obj(vec![
                    ("reason", J::str("answer-digest-mismatch")),
                    (
                        "detail",
                        J::str(format!(
                            "{answer_sha} != admission {}",
                            opt_display(ref_string(entry.get("answer_sha256")))
                        )),
                    ),
                ]));
            }
        }
        Err(error) => {
            inputs.push(("answer_path".into(), J::str(task_answer_path.clone())));
            inputs.push(("answer_digest_ok".into(), J::Bool(false)));
            problems.push(J::obj(vec![
                ("reason", J::str(error.reason.clone())),
                ("detail", J::str(format!("answer: {}", error.detail))),
            ]));
        }
    }
    let query_path = jstr(entry, "query_path").unwrap_or_default();
    let statement = mh::read_text_allowed(&root.join(&query_path));
    let (statement_text, statement_sha) = match &statement {
        Ok(text) => (Some(text.clone()), Some(sha256_text(text))),
        Err(error) => {
            problems.push(J::obj(vec![
                ("reason", J::str(error.reason.clone())),
                ("detail", J::str(format!("statement: {}", error.detail))),
            ]));
            (None, None)
        }
    };
    let _ = &statement_text;
    inputs.push(("statement_path".into(), J::str(query_path.clone())));
    inputs.push((
        "statement_sha256".into(),
        statement_sha
            .as_ref()
            .map(|s| J::str(s.clone()))
            .unwrap_or(J::Null),
    ));
    let obs_statement_sha = ref_string(entry.get("query_sha256"));
    inputs.push((
        "observation_statement_file_sha256".into(),
        jval(entry, "query_sha256"),
    ));
    let statement_digest_ok = statement_sha == obs_statement_sha;
    inputs.push(("statement_digest_ok".into(), J::Bool(statement_digest_ok)));
    let expected_conclusion = ref_string(entry.get("expected_conclusion_sha256"));
    let expected_row = ref_string(entry.get("expected_statement_row_sha256"));
    inputs.push((
        "expected_conclusion_sha256".into(),
        jval(entry, "expected_conclusion_sha256"),
    ));
    inputs.push((
        "expected_statement_row_sha256".into(),
        jval(entry, "expected_statement_row_sha256"),
    ));
    let expected_matches = expected_conclusion == expected_row;
    inputs.push((
        "expected_conclusion_matches_row".into(),
        J::Bool(expected_matches),
    ));
    if !statement_digest_ok {
        problems.push(J::obj(vec![
            ("reason", J::str("statement-digest-mismatch")),
            (
                "detail",
                J::str(format!(
                    "{} != observation {}",
                    opt_display(statement_sha.clone()),
                    opt_display(obs_statement_sha.clone())
                )),
            ),
        ]));
    }
    if !expected_matches {
        problems.push(J::obj(vec![
            ("reason", J::str("expected-conclusion-mismatch")),
            (
                "detail",
                J::str(format!(
                    "{} != expected-statements row {}",
                    opt_display(expected_conclusion.clone()),
                    opt_display(expected_row.clone())
                )),
            ),
        ]));
    }
    let object_path_rel = ref_string(entry.get("object_path"));
    let object_abs = object_path_rel.as_ref().map(|p| root.join(p));
    let mut object_present = false;
    let mut object_sha: Option<String> = None;
    if let Some(object_abs) = &object_abs {
        match mh::check_path_allowed(object_abs) {
            Ok(_) => object_present = object_abs.is_file(),
            Err(error) => problems.push(J::obj(vec![
                ("reason", J::str(error.reason.clone())),
                ("detail", J::str(format!("object: {}", error.detail))),
            ])),
        }
    }
    if object_present {
        if let Some(object_abs) = &object_abs {
            match path_sha256(object_abs) {
                Ok(sha) => object_sha = Some(sha),
                Err(error) => problems.push(J::obj(vec![
                    ("reason", J::str(error.reason.clone())),
                    ("detail", J::str(format!("object: {}", error.detail))),
                ])),
            }
        }
    }
    inputs.push((
        "object_path".into(),
        object_path_rel
            .as_ref()
            .map(|s| J::str(s.clone()))
            .unwrap_or(J::Null),
    ));
    inputs.push(("object_present".into(), J::Bool(object_present)));
    inputs.push((
        "object_sha256".into(),
        object_sha
            .as_ref()
            .map(|s| J::str(s.clone()))
            .unwrap_or(J::Null),
    ));
    let obs_object_sha = ref_string(entry.get("object_sha256"));
    inputs.push((
        "observation_object_sha256".into(),
        jval(entry, "object_sha256"),
    ));
    let object_digest_ok = if object_present {
        object_sha == obs_object_sha
    } else {
        false
    };
    inputs.push(("object_digest_ok".into(), J::Bool(object_digest_ok)));
    if !object_present {
        problems.push(J::obj(vec![
            ("reason", J::str("object-missing")),
            ("detail", J::str(opt_display(object_path_rel.clone()))),
        ]));
    } else if !object_digest_ok {
        problems.push(J::obj(vec![
            ("reason", J::str("object-digest-mismatch")),
            (
                "detail",
                J::str(format!(
                    "{} != observation {}",
                    opt_display(object_sha.clone()),
                    opt_display(obs_object_sha.clone())
                )),
            ),
        ]));
    }
    let source_path = source_for_artifact(object_path_rel.as_deref());
    let mut source_present = false;
    let mut source_sha: Option<String> = None;
    if let Some(source_rel) = &source_path {
        let source_abs = root.join(source_rel);
        match mh::check_path_allowed(&source_abs) {
            Ok(_) => source_present = source_abs.is_file(),
            Err(error) => problems.push(J::obj(vec![
                ("reason", J::str(error.reason.clone())),
                ("detail", J::str(format!("source: {}", error.detail))),
            ])),
        }
        if source_present {
            match path_sha256(&source_abs) {
                Ok(sha) => source_sha = Some(sha),
                Err(error) => problems.push(J::obj(vec![
                    ("reason", J::str(error.reason.clone())),
                    ("detail", J::str(format!("source: {}", error.detail))),
                ])),
            }
        }
    }
    inputs.push((
        "source_path".into(),
        source_path
            .as_ref()
            .map(|s| J::str(s.clone()))
            .unwrap_or(J::Null),
    ));
    inputs.push(("source_present".into(), J::Bool(source_present)));
    inputs.push((
        "source_sha256".into(),
        source_sha
            .as_ref()
            .map(|s| J::str(s.clone()))
            .unwrap_or(J::Null),
    ));
    let forbidden_present = problems
        .iter()
        .any(|p| jstr(p, "reason").as_deref() == Some("forbidden-proof-access"));
    if !source_present && !forbidden_present {
        problems.push(J::obj(vec![
            ("reason", J::str("source-missing")),
            ("detail", J::str(opt_display(source_path.clone()))),
        ]));
    }
    let allowed = [
        "answer-digest-mismatch",
        "statement-digest-mismatch",
        "expected-conclusion-mismatch",
        "object-missing",
        "object-digest-mismatch",
        "source-missing",
        "forbidden-proof-access",
        "unreadable-input",
    ];
    let filtered: Vec<J> = problems
        .into_iter()
        .filter(|p| {
            jstr(p, "reason")
                .map(|r| allowed.contains(&r.as_str()))
                .unwrap_or(false)
        })
        .collect();
    (J::Obj(inputs), filtered)
}

fn regex_is_match(pattern: &str, text: &str) -> bool {
    Regex::new(pattern)
        .ok()
        .and_then(|re| re.find(text).map(|_| ()))
        .is_some()
}

pub fn classify_survivor(
    entry: &J,
    mutant: &mh::Mutant,
    raw: &J,
    instructions: &[String],
) -> String {
    let coverage = raw.get("coverage").cloned().unwrap_or(J::Null);
    let alias_modes = jarr(&coverage, "alias_modes")
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect::<Vec<_>>()
        .join(",");
    let cases_run = jval(raw, "cases_run").py_str();
    let mut base = format!(
        "survivor: bounded concrete search found no counterexample after {cases_run} cases (alias modes={alias_modes}, seed={MUTATION_SEED}, random_cases={RANDOM_CASES}); equivalence is not proved by this bounded oracle; recorded as an explicit defect-ledger entry"
    );
    let original = &mutant.original;
    let mutated = &mutant.mutated;
    if mutant.operator == "swap" && original.len() == 2 {
        let first = &original[0];
        let second = &original[1];
        if regex_is_match(r"^(?:stp|str)\b", first) && regex_is_match(r"^(?:stp|str)\b", second) {
            return format!("{base}; equivalent (structural): the swapped stp/str stores write distinct output offsets and both execute with no intervening read, so their order is unobservable under the specification");
        }
        if jstr(entry, "op").as_deref() == Some("mod")
            && regex_is_match(r"^adcs\s+x\d+,\s*x\d+,\s*xzr$", first)
            && regex_is_match(r"^adcs\s+x\d+,\s*x\d+,\s*xzr$", second)
        {
            return format!("{base}; equivalent (structural, not machine-proved): the csel selects the computed chain only when the final carry is 1, which requires the high source limbs to be all-ones; under that condition both adcs orders produce identical limbs, and when the carry is 0 the csel keeps the original input");
        }
        return format!("{base}; swap survivor: the two instructions conflict syntactically but the reordering may be unobservable under the tested input class (candidate equivalence or missing input class)");
    }
    if mutant.operator == "flip" && original.len() == 1 && mutated.len() == 1 {
        let orig = &original[0];
        let mut_line = &mutated[0];
        if regex_is_match(r"^cmp\s+.*(?:xzr|#0)$", orig)
            && regex_is_match(r"^cmn\s+.*(?:xzr|#0)$", mut_line)
        {
            return format!("{base}; equivalent (structural): cmp and cmn against zero set the same Z and N flags; the downstream csel consumes only the eq/ne condition, so the C/V differences are unobservable");
        }
        if jstr(entry, "op").as_deref() == Some("optneg")
            && regex_is_match(r"^sbcs\s", orig)
            && regex_is_match(r"^subs\s", mut_line)
        {
            return format!("{base}; equivalent (structural, not machine-proved): the preceding subs subtracts from the all-ones constant register, so it never borrows; sbcs with guaranteed zero borrow-in equals subs on all inputs");
        }
    }
    if mutant.operator == "drop" {
        base.push_str("; drop survivor: the dropped write/flag may be dead or masked by later writes under the stated preconditions (candidate equivalence)");
    } else if mutant.operator == "flip" {
        base.push_str("; flip survivor: the flipped semantic effect is not observable through the specified postcondition on the tested inputs (candidate equivalence or fragile specification/constructor gap)");
    }
    let _ = instructions;
    base
}

pub fn evaluate_instruction_mutation(
    entry: &J,
    statement_text: Option<&str>,
    inputs: &J,
) -> Result<J, Refusal> {
    evaluate_instruction_mutation_with_profile(entry, statement_text, inputs, false)
}

/// Historical XCII.772 evaluation profile (legacy straight-line ARM subset).
pub fn evaluate_instruction_mutation_legacy(
    entry: &J,
    statement_text: Option<&str>,
    inputs: &J,
) -> Result<J, Refusal> {
    evaluate_instruction_mutation_with_profile(entry, statement_text, inputs, true)
}

fn evaluate_instruction_mutation_with_profile(
    entry: &J,
    statement_text: Option<&str>,
    inputs: &J,
    legacy: bool,
) -> Result<J, Refusal> {
    let task = jstr(entry, "task").unwrap_or_default();
    let arch = jstr(entry, "arch").unwrap_or_default();
    let input_fields = J::obj(vec![
        ("source_path", jval(inputs, "source_path")),
        ("source_present", jval(inputs, "source_present")),
        ("source_sha256", jval(inputs, "source_sha256")),
        ("object_path", jval(inputs, "object_path")),
        ("object_present", jval(inputs, "object_present")),
        ("object_sha256", jval(inputs, "object_sha256")),
    ]);
    let mut result = J::obj(vec![
        ("status", J::str("refused")),
        ("arch", J::str(arch.clone())),
        ("inputs", input_fields),
    ]);
    if arch != "arm" {
        result.insert(
            "refusal",
            J::obj(vec![
                ("reason", J::str("unsupported-arch-concrete-model")),
                (
                    "detail",
                    J::str(format!(
                        "concrete_counterexample models arm only; {arch} row is refused, not counted as killed"
                    )),
                ),
            ]),
        );
        return Ok(result);
    }
    let Some(statement_text) = statement_text else {
        result.insert(
            "refusal",
            J::obj(vec![
                ("reason", J::str("statement-missing")),
                (
                    "detail",
                    J::str(jstr(entry, "query_path").unwrap_or_default()),
                ),
            ]),
        );
        return Ok(result);
    };
    if jbool(inputs, "source_present") != Some(true) {
        result.insert(
            "refusal",
            J::obj(vec![
                ("reason", J::str("source-missing")),
                ("detail", J::str(jval(inputs, "source_path").py_str())),
            ]),
        );
        return Ok(result);
    }
    let source_path = root().join(jstr(inputs, "source_path").unwrap_or_default());
    let pre = match preprocess_source(&source_path) {
        Ok(pre) => pre,
        Err(error) => {
            result.insert("refusal", error.to_json());
            return Ok(result);
        }
    };
    result.insert("preprocess", pre.meta.clone());
    let (instructions, _indices) = match mh::extract_instructions(&pre.text) {
        Ok(value) => value,
        Err(error) => {
            result.insert(
                "refusal",
                J::obj(vec![
                    ("reason", J::str("parser-refusal")),
                    (
                        "detail",
                        J::str(format!("{}: {}", error.reason, error.detail)),
                    ),
                ]),
            );
            return Ok(result);
        }
    };
    let compiled_probe = if legacy {
        cc::compile_routine_legacy("probe", "arm", &instructions)
    } else {
        cc::compile_routine("probe", "arm", &instructions)
    };
    if let Err(error) = compiled_probe {
        result.insert(
            "refusal",
            J::obj(vec![
                ("reason", J::str("concrete-model-unsupported")),
                (
                    "detail",
                    J::str(format!("{}: {}", error.reason, error.detail)),
                ),
            ]),
        );
        return Ok(result);
    }
    let spec = match derive_spec(statement_text) {
        Ok(spec) => spec,
        Err(error) => {
            result.insert("refusal", error.to_json());
            return Ok(result);
        }
    };
    result.insert(
        "spec",
        J::obj(vec![
            ("kind", J::str(spec.kind.clone())),
            ("width", J::int(spec.width)),
            (
                "modulus_name",
                spec.modulus_name
                    .as_ref()
                    .map(|s| J::str(s.clone()))
                    .unwrap_or(J::Null),
            ),
            (
                "args",
                J::Arr(spec.args.iter().map(|s| J::str(s.clone())).collect()),
            ),
            (
                "concrete_oracle",
                J::str("tools/concrete_counterexample.py straight-line ARM subset"),
            ),
            ("proves_correct", J::Bool(false)),
        ]),
    );
    let baseline_task = match if legacy {
        ConcreteSpecTask::new_legacy(&spec, &instructions, &task)
    } else {
        ConcreteSpecTask::new(&spec, &instructions, &task)
    } {
        Ok(task) => task,
        Err(error) => {
            result.insert(
                "refusal",
                J::obj(vec![
                    ("reason", J::str("concrete-model-unsupported")),
                    (
                        "detail",
                        J::str(format!("{}: {}", error.reason, error.detail)),
                    ),
                ]),
            );
            return Ok(result);
        }
    };
    let config = SearchConfig {
        seed: MUTATION_SEED,
        random_cases: RANDOM_CASES,
        alias_modes: None,
        max_cases: None,
        minimize: false,
        max_minimize_trials: 512,
    };
    let baseline_raw =
        cc::search_counterexample_generic(&baseline_task, &config).map_err(from_cc)?;
    result.insert("baseline", summarize_result(&baseline_raw));
    if jstr(&baseline_raw, "status").as_deref() != Some("no_counterexample_found") {
        let mut refusal = J::obj(vec![
            ("reason", J::str("baseline-oracle-mismatch")),
            (
                "detail",
                J::str("baseline routine produced a bounded counterexample against the derived specification; mutants not evaluated"),
            ),
        ]);
        refusal.insert(
            "baseline_counterexample",
            mh::summarize_counterexample(&baseline_raw),
        );
        result.insert("refusal", refusal);
        return Ok(result);
    }
    let (mutants, excluded) = match mh::generate_mutants(&instructions, spec.width, true) {
        Ok(value) => value,
        Err(error) => {
            result.insert(
                "refusal",
                J::obj(vec![
                    ("reason", J::str("mutant-generation-refusal")),
                    (
                        "detail",
                        J::str(format!("{}: {}", error.reason, error.detail)),
                    ),
                ]),
            );
            return Ok(result);
        }
    };
    let mut mutant_results: Vec<J> = Vec::new();
    let mut killed = 0i64;
    let mut survived = 0i64;
    let mut blocked = 0i64;
    for mutant in &mutants {
        let base_entry = J::obj(vec![
            ("id", J::str(mutant.id.clone())),
            ("operator", J::str(mutant.operator.clone())),
            ("index", J::int(mutant.index as i64)),
            ("category", J::str(mutant.category.clone())),
            ("description", J::str(mutant.description.clone())),
            (
                "original",
                J::Arr(mutant.original.iter().map(|s| J::str(s.clone())).collect()),
            ),
            (
                "mutated",
                J::Arr(mutant.mutated.iter().map(|s| J::str(s.clone())).collect()),
            ),
            (
                "instructions_sha256",
                J::str(mutant.canonical_sha256.clone()),
            ),
        ]);
        let task_mutant = if legacy {
            ConcreteSpecTask::new_legacy(
                &spec,
                &mutant.instructions,
                &format!("{task}:{}", mutant.id),
            )
        } else {
            ConcreteSpecTask::new(
                &spec,
                &mutant.instructions,
                &format!("{task}:{}", mutant.id),
            )
        };
        let raw = match task_mutant {
            Ok(task_mutant) => cc::search_counterexample_generic(&task_mutant, &config),
            Err(error) => Err(error),
        };
        let raw = match raw {
            Ok(raw) => raw,
            Err(error) => {
                blocked += 1;
                let item = merge_object(
                    base_entry,
                    vec![
                        ("status", J::str("blocked")),
                        (
                            "refusal",
                            J::obj(vec![
                                ("reason", J::str(error.reason.clone())),
                                ("detail", J::str(error.detail.clone())),
                            ]),
                        ),
                    ],
                );
                mutant_results.push(item);
                continue;
            }
        };
        let mut item = base_entry;
        if let J::Obj(members) = summarize_result(&raw) {
            for (key, value) in members {
                item.insert(&key, value);
            }
        }
        let status = jstr(&raw, "status").unwrap_or_default();
        if status == "counterexample" {
            killed += 1;
            item.insert("status", J::str("killed"));
        } else if status == "no_counterexample_found" {
            survived += 1;
            item.insert("status", J::str("survived"));
            item.insert("defect_ledger_entry", J::Bool(true));
            let defect = classify_survivor(entry, mutant, &raw, &instructions);
            item.insert("defect", J::str(defect.clone()));
            item.insert("equivalence_reason", J::str(defect));
        } else {
            blocked += 1;
            item.insert("status", J::str("blocked"));
            item.insert(
                "refusal",
                J::obj(vec![
                    ("reason", J::str("ambiguous-concrete-status")),
                    ("detail", J::str(jval(&raw, "status").py_str())),
                ]),
            );
        }
        mutant_results.push(item);
    }
    let denominator = killed + survived;
    let instruction_sha = sha256_text(&format!("{}\n", instructions.join("\n")));
    result.insert("status", J::str("evaluated"));
    result.insert(
        "instructions",
        J::Arr(instructions.iter().map(|s| J::str(s.clone())).collect()),
    );
    result.insert("instruction_count", J::int(instructions.len() as i64));
    result.insert("instruction_sha256", J::str(instruction_sha));
    result.insert("excluded_instructions", J::Arr(excluded));
    result.insert("mutants_generated", J::int(mutants.len() as i64));
    result.insert("mutants", J::Arr(mutant_results));
    result.insert("killed", J::int(killed));
    result.insert("survived", J::int(survived));
    result.insert("blocked_evaluation", J::int(blocked));
    result.insert("score_denominator", J::int(denominator));
    result.insert(
        "mutation_score",
        J::str(if denominator > 0 {
            format!("{killed}/{denominator}")
        } else {
            "0/0".to_string()
        }),
    );
    result.insert(
        "config",
        J::obj(vec![
            ("concrete_seed", J::int(MUTATION_SEED)),
            ("random_cases", J::int(RANDOM_CASES)),
            ("minimize", J::Bool(false)),
            ("proves_correct", J::Bool(false)),
        ]),
    );
    Ok(result)
}

pub fn evaluate_statement_mutation(
    entry: &J,
    statement_text: Option<&str>,
    original_sha256: Option<&str>,
    binding_manifest: &Path,
    statements_dir: &Path,
) -> Result<J, Refusal> {
    let task = jstr(entry, "task").unwrap_or_default();
    let mut result = J::obj(vec![
        ("status", J::str("blocked")),
        ("statement_path", jval(entry, "query_path")),
        (
            "original_statement_sha256",
            original_sha256
                .map(|s| J::str(s.to_string()))
                .unwrap_or(J::Null),
        ),
        (
            "expected_conclusion_sha256",
            jval(entry, "expected_conclusion_sha256"),
        ),
    ]);
    let Some(statement_text) = statement_text else {
        result.insert(
            "refusal",
            J::obj(vec![
                ("reason", J::str("statement-missing")),
                (
                    "detail",
                    J::str(jstr(entry, "query_path").unwrap_or_default()),
                ),
            ]),
        );
        return Ok(result);
    };
    let Some(original_sha256) = original_sha256 else {
        result.insert(
            "refusal",
            J::obj(vec![
                ("reason", J::str("statement-missing")),
                (
                    "detail",
                    J::str(jstr(entry, "query_path").unwrap_or_default()),
                ),
            ]),
        );
        return Ok(result);
    };
    let mutants = match generate_generic_statement_mutants(statement_text) {
        Ok(mutants) => mutants,
        Err(error) => {
            result.insert("status", J::str("blocked"));
            result.insert("refusal", error.to_json());
            return Ok(result);
        }
    };
    fs::create_dir_all(statements_dir).map_err(|e| Refusal::new("io-error", e.to_string()))?;
    let safe_task = sanitize_task_name(&task);
    let mut records: Vec<J> = Vec::new();
    let mut refused = 0i64;
    let mut accepted = 0i64;
    for mutant in &mutants {
        let digest_refused = mutant.mutant_statement_sha256 != original_sha256;
        let query_path = statements_dir.join(format!("{}__{}.txt", safe_task, mutant.id));
        fs::write(&query_path, mutant.mutant_statement.as_bytes())
            .map_err(|e| Refusal::new("io-error", e.to_string()))?;
        let binding_script = root().join("tools/sealed_capture_binding.sh");
        let lookup = mh::run_binding_lookup(&binding_script, binding_manifest, &task, &query_path)
            .map_err(from_mh)?;
        let binding_refused = jbool(&lookup, "refused") == Some(true);
        let mut record = J::obj(vec![
            ("id", J::str(mutant.id.clone())),
            ("operator", J::str(mutant.operator.clone())),
            ("description", J::str(mutant.description.clone())),
            ("old_text_sha256", J::str(mutant.old_text_sha256.clone())),
            ("old_text", J::str(mutant.old_text.clone())),
            ("new_text", J::str(mutant.new_text.clone())),
            ("mutant_statement", J::str(mutant.mutant_statement.clone())),
            (
                "mutant_statement_sha256",
                J::str(mutant.mutant_statement_sha256.clone()),
            ),
            ("digest_refused", J::Bool(digest_refused)),
            (
                "binding_lookup",
                J::obj(vec![
                    ("rc", jval(&lookup, "rc")),
                    ("stdout", jval(&lookup, "stdout")),
                    ("stderr", jval(&lookup, "stderr")),
                    ("refused", J::Bool(binding_refused)),
                ]),
            ),
            ("refused_by_binding_checker", J::Bool(binding_refused)),
        ]);
        if digest_refused && binding_refused {
            refused += 1;
            record.insert("status", J::str("refused"));
        } else {
            accepted += 1;
            record.insert("status", J::str("accepted_defect"));
            record.insert(
                "defect",
                J::str("statement mutant was not refused by the digest/binding checker"),
            );
        }
        records.push(record);
    }
    let denominator = refused + accepted;
    result.insert("status", J::str("evaluated"));
    result.insert("mutants_generated", J::int(records.len() as i64));
    result.insert("refused", J::int(refused));
    result.insert("accepted_defects", J::int(accepted));
    result.insert("blocked_evaluation", J::int(0));
    result.insert("refusal_denominator", J::int(denominator));
    result.insert(
        "refusal_score",
        J::str(if denominator > 0 {
            format!("{refused}/{denominator}")
        } else {
            "0/0".to_string()
        }),
    );
    result.insert("mutants", J::Arr(records));
    Ok(result)
}

// ---------------------------------------------------------------------------
// Binding manifest and run/report assembly
// ---------------------------------------------------------------------------

pub fn build_binding_manifest(sample: &J, work_dir: &Path) -> Result<(PathBuf, J), Refusal> {
    let root = root();
    let mut tasks: Vec<J> = Vec::new();
    for entry in jarr(sample, "selected") {
        let query_path = jstr(&entry, "query_path").unwrap_or_default();
        let statement_path = root.join(&query_path);
        let statement_sha = path_sha256(&statement_path)?;
        let object_path = jstr(&entry, "object_path").unwrap_or_default();
        let object_abs = root.join(&object_path);
        let object_sha = if object_abs.is_file() {
            Some(path_sha256(&object_abs)?)
        } else {
            None
        };
        tasks.push(J::obj(vec![
            ("task", jval(&entry, "task")),
            ("arch", jval(&entry, "arch")),
            ("object_path", jval(&entry, "object_path")),
            ("object_sha256", object_sha.map(J::str).unwrap_or(J::Null)),
            ("statement_path", J::str(query_path)),
            ("statement_sha256", J::str(statement_sha)),
            (
                "expected_statement_sha256",
                jval(&entry, "expected_conclusion_sha256"),
            ),
        ]));
    }
    let manifest = J::obj(vec![
        ("schema", J::str(SCHEMA_BINDING)),
        (
            "source",
            J::str("committed observation/statement digests for the sampled rows"),
        ),
        ("tasks", J::Arr(tasks)),
    ]);
    fs::create_dir_all(work_dir).map_err(|e| Refusal::new("io-error", e.to_string()))?;
    let manifest_path = work_dir.join("binding-manifest.json");
    let text = canonical_json(&manifest);
    fs::write(&manifest_path, text.as_bytes())
        .map_err(|e| Refusal::new("io-error", e.to_string()))?;
    let entries = jarr(&manifest, "tasks").len() as i64;
    let meta = J::obj(vec![
        ("entries", J::int(entries)),
        ("sha256", J::str(sha256_text(&text))),
        (
            "scope",
            J::str("scratch manifest built from committed observation digests"),
        ),
    ]);
    Ok((manifest_path, meta))
}

pub fn aggregate_results(rows: &[J], blockers: &[J]) -> J {
    let mut instr_rows_evaluated = 0i64;
    let mut instr_rows_refused = 0i64;
    let mut instr_generated = 0i64;
    let mut instr_killed = 0i64;
    let mut instr_survived = 0i64;
    let mut instr_blocked_eval = 0i64;
    let mut stmt_rows_evaluated = 0i64;
    let mut stmt_rows_blocked = 0i64;
    let mut stmt_generated = 0i64;
    let mut stmt_refused = 0i64;
    let mut stmt_accepted = 0i64;
    let mut stmt_blocked_eval = 0i64;
    let mut instruction_refusal_classes: BTreeMap<String, i64> = BTreeMap::new();
    let mut statement_blocked_classes: BTreeMap<String, i64> = BTreeMap::new();
    for row in rows {
        let ins = jval(row, "instruction_mutation");
        if jstr(&ins, "status").as_deref() == Some("evaluated") {
            instr_rows_evaluated += 1;
            instr_generated += jint(&ins, "mutants_generated").unwrap_or(0);
            instr_killed += jint(&ins, "killed").unwrap_or(0);
            instr_survived += jint(&ins, "survived").unwrap_or(0);
            instr_blocked_eval += jint(&ins, "blocked_evaluation").unwrap_or(0);
        } else {
            instr_rows_refused += 1;
            let refusal = ins.get("refusal").cloned().unwrap_or(J::Null);
            let reason = jstr(&refusal, "reason").unwrap_or_else(|| "unknown".to_string());
            *instruction_refusal_classes.entry(reason).or_insert(0) += 1;
        }
        let st = jval(row, "statement_mutation");
        if jstr(&st, "status").as_deref() == Some("evaluated") {
            stmt_rows_evaluated += 1;
            stmt_generated += jint(&st, "mutants_generated").unwrap_or(0);
            stmt_refused += jint(&st, "refused").unwrap_or(0);
            stmt_accepted += jint(&st, "accepted_defects").unwrap_or(0);
            stmt_blocked_eval += jint(&st, "blocked_evaluation").unwrap_or(0);
        } else {
            stmt_rows_blocked += 1;
            let refusal = st.get("refusal").cloned().unwrap_or(J::Null);
            let reason = jstr(&refusal, "reason").unwrap_or_else(|| "unknown".to_string());
            *statement_blocked_classes.entry(reason).or_insert(0) += 1;
        }
    }
    let instr_denom = instr_killed + instr_survived;
    let stmt_denom = stmt_refused + stmt_accepted;
    let class_map = |map: &BTreeMap<String, i64>| -> J {
        J::obj(
            map.iter()
                .map(|(k, v)| (k.clone(), J::int(*v)))
                .collect::<Vec<_>>(),
        )
    };
    J::obj(vec![
        (
            "instruction",
            J::obj(vec![
                ("rows_evaluated", J::int(instr_rows_evaluated)),
                ("rows_refused_or_blocked", J::int(instr_rows_refused)),
                ("mutants_generated", J::int(instr_generated)),
                ("killed", J::int(instr_killed)),
                ("survived", J::int(instr_survived)),
                ("blocked_evaluation", J::int(instr_blocked_eval)),
                ("score_denominator", J::int(instr_denom)),
                (
                    "mutation_score",
                    J::str(if instr_denom > 0 {
                        format!("{instr_killed}/{instr_denom}")
                    } else {
                        "0/0".to_string()
                    }),
                ),
                ("refusal_classes", class_map(&instruction_refusal_classes)),
            ]),
        ),
        (
            "statement",
            J::obj(vec![
                ("rows_evaluated", J::int(stmt_rows_evaluated)),
                ("rows_blocked", J::int(stmt_rows_blocked)),
                ("mutants_generated", J::int(stmt_generated)),
                ("refused", J::int(stmt_refused)),
                ("accepted_defects", J::int(stmt_accepted)),
                ("blocked_evaluation", J::int(stmt_blocked_eval)),
                ("refusal_denominator", J::int(stmt_denom)),
                (
                    "refusal_score",
                    J::str(if stmt_denom > 0 {
                        format!("{stmt_refused}/{stmt_denom}")
                    } else {
                        "0/0".to_string()
                    }),
                ),
                ("blocked_classes", class_map(&statement_blocked_classes)),
            ]),
        ),
        ("blocker_entries", J::int(blockers.len() as i64)),
    ])
}

pub fn build_results(sample: &J, work_dir: &Path) -> Result<J, Refusal> {
    let root = root();
    let (binding_manifest, binding_meta) = build_binding_manifest(sample, work_dir)?;
    let statements_dir = work_dir.join("statements");
    let mut rows: Vec<J> = Vec::new();
    let mut survivors: Vec<J> = Vec::new();
    let mut statement_defects: Vec<J> = Vec::new();
    let mut blockers: Vec<J> = Vec::new();
    for entry in jarr(sample, "selected") {
        let query_path = jstr(&entry, "query_path").unwrap_or_default();
        let statement_text = mh::read_text_allowed(&root.join(&query_path)).ok();
        let original_sha = statement_text.as_ref().map(|t| sha256_text(t));
        let (inputs, input_problems) = input_evidence(&entry, &root);
        let statement_result = evaluate_statement_mutation(
            &entry,
            statement_text.as_deref(),
            original_sha.as_deref(),
            &binding_manifest,
            &statements_dir,
        )?;
        if jstr(&statement_result, "status").as_deref() != Some("evaluated") {
            let refusal = jval(&statement_result, "refusal");
            let mut base = J::obj(vec![
                ("task", jval(&entry, "task")),
                ("scope", J::str("statement")),
            ]);
            if let Some(members) = refusal.as_obj() {
                for (k, v) in members {
                    base.insert(k, v.clone());
                }
            }
            blockers.push(base);
        } else {
            for mutant in jarr(&statement_result, "mutants") {
                if jstr(&mutant, "status").as_deref() == Some("accepted_defect") {
                    statement_defects.push(J::obj(vec![
                        ("task", jval(&entry, "task")),
                        ("mutant_id", jval(&mutant, "id")),
                        ("operator", jval(&mutant, "operator")),
                        ("description", jval(&mutant, "description")),
                        (
                            "reason",
                            J::str(
                                mutant
                                    .get("defect")
                                    .and_then(J::as_str)
                                    .unwrap_or("")
                                    .to_string(),
                            ),
                        ),
                    ]));
                }
            }
        }
        let instruction_result =
            evaluate_instruction_mutation_legacy(&entry, statement_text.as_deref(), &inputs)?;
        if jstr(&instruction_result, "status").as_deref() != Some("evaluated") {
            let refusal = jval(&instruction_result, "refusal");
            blockers.push(J::obj(vec![
                ("task", jval(&entry, "task")),
                ("scope", J::str("instruction")),
                ("reason", refusal.get("reason").cloned().unwrap_or(J::Null)),
                ("detail", refusal.get("detail").cloned().unwrap_or(J::Null)),
            ]));
        } else {
            for mutant in jarr(&instruction_result, "mutants") {
                if jstr(&mutant, "status").as_deref() == Some("survived") {
                    survivors.push(J::obj(vec![
                        ("task", jval(&entry, "task")),
                        ("mutant_id", jval(&mutant, "id")),
                        ("operator", jval(&mutant, "operator")),
                        ("category", jval(&mutant, "category")),
                        ("description", jval(&mutant, "description")),
                        (
                            "reason",
                            J::str(
                                mutant
                                    .get("defect")
                                    .and_then(J::as_str)
                                    .unwrap_or("")
                                    .to_string(),
                            ),
                        ),
                    ]));
                }
            }
        }
        rows.push(J::obj(vec![
            ("task", jval(&entry, "task")),
            ("arch", jval(&entry, "arch")),
            ("op", jval(&entry, "op")),
            ("op_class", jval(&entry, "op_class")),
            ("family", jval(&entry, "family")),
            ("provenance", jval(&entry, "provenance")),
            ("construction", jval(&entry, "construction")),
            ("construction_kind", jval(&entry, "construction_kind")),
            ("stratum", jval(&entry, "stratum")),
            (
                "inclusion_probability",
                jval(&entry, "inclusion_probability"),
            ),
            ("inputs", inputs),
            ("input_problems", J::Arr(input_problems)),
            ("instruction_mutation", instruction_result),
            ("statement_mutation", statement_result),
        ]));
    }
    let aggregate = aggregate_results(&rows, &blockers);
    let sample_sha = sha256_text(&canonical_json(sample));
    let population_size = sample
        .get("population")
        .and_then(|p| p.get("eligible_self_contained_accepted"))
        .cloned()
        .unwrap_or(J::Null);
    Ok(J::obj(vec![
        ("schema", J::str(SCHEMA_RESULTS)),
        ("task", J::str(TASK)),
        ("seed", J::str(SEED)),
        ("sample_size", jval(sample, "sample_size")),
        ("population_size", population_size),
        ("sample_sha256", J::str(sample_sha)),
        (
            "config",
            J::obj(vec![
                ("mutation_seed", J::int(MUTATION_SEED)),
                ("random_cases", J::int(RANDOM_CASES)),
                ("minimize", J::Bool(false)),
                (
                    "concrete_model",
                    J::str("tools/concrete_counterexample.py straight-line ARM subset; proves_correct always false"),
                ),
                (
                    "statement_refusal",
                    J::str("SHA-256 digest mismatch against committed observation statement plus tools/sealed_capture_binding.sh lookup against a scratch manifest built from committed observation digests"),
                ),
                ("kernel_or_emission_run", J::Bool(false)),
            ]),
        ),
        ("binding_manifest", binding_meta),
        ("rows", J::Arr(rows)),
        ("aggregate", aggregate),
        ("survivors", J::Arr(survivors)),
        ("statement_defects", J::Arr(statement_defects)),
        ("blockers", J::Arr(blockers)),
    ]))
}

pub fn build_report_json(sample: &J, results: &J) -> J {
    let mut rows: Vec<J> = Vec::new();
    for row in jarr(results, "rows") {
        let ins = jval(&row, "instruction_mutation");
        let st = jval(&row, "statement_mutation");
        let ins_evaluated = jstr(&ins, "status").as_deref() == Some("evaluated");
        let st_evaluated = jstr(&st, "status").as_deref() == Some("evaluated");
        rows.push(J::obj(vec![
            ("task", jval(&row, "task")),
            ("arch", jval(&row, "arch")),
            ("op", jval(&row, "op")),
            ("op_class", jval(&row, "op_class")),
            ("family", jval(&row, "family")),
            ("provenance", jval(&row, "provenance")),
            ("construction_kind", jval(&row, "construction_kind")),
            ("stratum", jval(&row, "stratum")),
            ("inclusion_probability", jval(&row, "inclusion_probability")),
            ("instruction_status", jval(&ins, "status")),
            (
                "instruction_refusal_reason",
                if ins_evaluated {
                    J::Null
                } else {
                    ins.get("refusal")
                        .and_then(|r| r.get("reason"))
                        .cloned()
                        .unwrap_or(J::Null)
                },
            ),
            (
                "instruction_refusal_detail",
                if ins_evaluated {
                    J::Null
                } else {
                    ins.get("refusal")
                        .and_then(|r| r.get("detail"))
                        .cloned()
                        .unwrap_or(J::Null)
                },
            ),
            (
                "instruction_mutants",
                ins.get("mutants_generated").cloned().unwrap_or(J::int(0)),
            ),
            (
                "instruction_killed",
                ins.get("killed").cloned().unwrap_or(J::int(0)),
            ),
            (
                "instruction_survived",
                ins.get("survived").cloned().unwrap_or(J::int(0)),
            ),
            (
                "instruction_blocked_evaluation",
                ins.get("blocked_evaluation").cloned().unwrap_or(J::int(0)),
            ),
            (
                "instruction_score",
                if ins_evaluated {
                    ins.get("mutation_score").cloned().unwrap_or(J::str("0/0"))
                } else {
                    J::str("blocked")
                },
            ),
            ("statement_status", jval(&st, "status")),
            (
                "statement_mutants",
                st.get("mutants_generated").cloned().unwrap_or(J::int(0)),
            ),
            (
                "statement_refused",
                st.get("refused").cloned().unwrap_or(J::int(0)),
            ),
            (
                "statement_accepted_defects",
                st.get("accepted_defects").cloned().unwrap_or(J::int(0)),
            ),
            (
                "statement_refusal_score",
                if st_evaluated {
                    st.get("refusal_score").cloned().unwrap_or(J::str("0/0"))
                } else {
                    J::str("blocked")
                },
            ),
            (
                "statement_refusal_reason",
                if st_evaluated {
                    J::Null
                } else {
                    st.get("refusal")
                        .and_then(|r| r.get("reason"))
                        .cloned()
                        .unwrap_or(J::Null)
                },
            ),
        ]));
    }
    let strata: Vec<J> = jarr(sample, "strata")
        .iter()
        .map(|item| {
            J::obj(vec![
                ("stratum", jval(item, "stratum")),
                ("population", jval(item, "population")),
                ("sample", jval(item, "sample")),
                ("inclusion_probability", jval(item, "inclusion_probability")),
                ("selected", jval(item, "selected")),
            ])
        })
        .collect();
    J::obj(vec![
        ("schema", J::str(SCHEMA_REPORT)),
        ("task", J::str(TASK)),
        ("seed", jval(results, "seed")),
        ("population", jval(sample, "population")),
        ("sample_size", jval(sample, "sample_size")),
        ("stratum_count", jval(sample, "stratum_count")),
        ("strata", J::Arr(strata)),
        ("aggregate", jval(results, "aggregate")),
        ("rows", J::Arr(rows)),
        ("survivors", jval(results, "survivors")),
        ("statement_defects", jval(results, "statement_defects")),
        ("blockers", jval(results, "blockers")),
        (
            "limits",
            J::Arr(vec![
                J::str("Concrete counterexample search is a bounded development oracle, not a proof; proves_correct is always false."),
                J::str("x86 rows are refused for instruction mutation because tools/concrete_counterexample.py models ARM only."),
                J::str("Non-arm-supported or parser/model-unsupported ARM rows are refused with the exact reason and excluded from the instruction score denominator."),
                J::str("Statement mutants are refused by committed statement SHA-256 binding and tools/sealed_capture_binding.sh; they are not parsed by HOL in this run."),
                J::str("No kernel, sealed capture, or emission run was performed for this sample; no coverage, reserve, admission or soundness claim is made."),
                J::str("Survivors are kept as explicit defect-ledger entries; the bounded oracle does not prove equivalence."),
            ]),
        ),
    ])
}

pub fn render_report_md(report: &J) -> String {
    let agg = jval(report, "aggregate");
    let ins = jval(&agg, "instruction");
    let st = jval(&agg, "statement");
    let population = jval(report, "population");
    let mut lines: Vec<String> = vec![
        format!("# Sampled mutation report — {} (XCII.772)", jval(report, "task").py_str()),
        String::new(),
        format!("- Seed: `{}`", jval(report, "seed").py_str()),
        format!(
            "- Population: {} self-contained accepted rows (excluded pending-repair/unbound: {})",
            jval(&population, "eligible_self_contained_accepted").py_str(),
            jval(&population, "excluded_pending_repair_unbound").py_str()
        ),
        format!(
            "- Sample size: {} across {} strata",
            jval(report, "sample_size").py_str(),
            jval(report, "stratum_count").py_str()
        ),
        format!(
            "- Instruction mutants: killed {}, survived {}, blocked evaluations {}, denominator {}, score {}",
            jval(&ins, "killed").py_str(),
            jval(&ins, "survived").py_str(),
            jval(&ins, "blocked_evaluation").py_str(),
            jval(&ins, "score_denominator").py_str(),
            jval(&ins, "mutation_score").py_str()
        ),
        format!(
            "- Statement mutants: refused {}, accepted defects {}, blocked evaluations {}, denominator {}, refusal score {}",
            jval(&st, "refused").py_str(),
            jval(&st, "accepted_defects").py_str(),
            jval(&st, "blocked_evaluation").py_str(),
            jval(&st, "refusal_denominator").py_str(),
            jval(&st, "refusal_score").py_str()
        ),
        format!(
            "- Instruction rows evaluated: {}; rows refused/blocked: {}",
            jval(&ins, "rows_evaluated").py_str(),
            jval(&ins, "rows_refused_or_blocked").py_str()
        ),
        String::new(),
        "## Sample composition (strata)".to_string(),
        String::new(),
        "| stratum | population | sample | inclusion |".to_string(),
        "|---|---:|---:|---:|".to_string(),
    ];
    for item in jarr(report, "strata") {
        lines.push(format!(
            "| `{}` | {} | {} | {} |",
            jval(&item, "stratum").py_str(),
            jval(&item, "population").py_str(),
            jval(&item, "sample").py_str(),
            jval(&item, "inclusion_probability").py_str()
        ));
    }
    lines.extend([
        String::new(),
        "## Per-row results".to_string(),
        String::new(),
        "| task | arch | instruction | killed/survived/blocked | instruction score | statement refused/total | statement refusal | blocker/refusal |".to_string(),
        "|---|---|---|---:|---:|---:|---:|---|".to_string(),
    ]);
    for row in jarr(report, "rows") {
        let mut note = string_or_empty(row.get("instruction_refusal_reason"));
        if note.is_empty() {
            note = string_or_empty(row.get("statement_refusal_reason"));
        }
        if let Some(detail) = row.get("instruction_refusal_detail").and_then(J::as_str) {
            let mut detail = detail.to_string();
            if detail.chars().count() > 60 {
                detail = format!("{}...", detail.chars().take(57).collect::<String>());
            }
            note = if note.is_empty() {
                detail
            } else {
                format!("{note}: {detail}")
            };
        }
        lines.push(format!(
            "| `{}` | {} | {} | {}/{}/{} | {} | {}/{} | {} | {} |",
            jval(&row, "task").py_str(),
            jval(&row, "arch").py_str(),
            jval(&row, "instruction_status").py_str(),
            jval(&row, "instruction_killed").py_str(),
            jval(&row, "instruction_survived").py_str(),
            jval(&row, "instruction_blocked_evaluation").py_str(),
            jval(&row, "instruction_score").py_str(),
            jval(&row, "statement_refused").py_str(),
            jval(&row, "statement_mutants").py_str(),
            jval(&row, "statement_refusal_score").py_str(),
            note
        ));
    }
    lines.extend([
        String::new(),
        "## Refusal/blocker classes".to_string(),
        String::new(),
        "Instruction:".to_string(),
    ]);
    let ins_classes = jval(&ins, "refusal_classes");
    if let Some(members) = ins_classes.as_obj() {
        for (key, value) in members {
            lines.push(format!("- `{key}`: {}", value.py_str()));
        }
    }
    lines.push(String::new());
    lines.push("Statement:".to_string());
    let st_classes = jval(&st, "blocked_classes");
    if let Some(members) = st_classes.as_obj() {
        for (key, value) in members {
            lines.push(format!("- `{key}`: {}", value.py_str()));
        }
    }
    if members_empty(&st_classes) {
        lines.push("- none".to_string());
    }
    lines.extend([
        String::new(),
        "## Survivor / defect ledger".to_string(),
        String::new(),
    ]);
    let survivors = jarr(report, "survivors");
    if !survivors.is_empty() {
        lines.push("| task | mutant | operator | definition | reason |".to_string());
        lines.push("|---|---|---|---|---|".to_string());
        for item in survivors {
            lines.push(format!(
                "| `{}` | {} | {} | {} | {} |",
                jval(&item, "task").py_str(),
                jval(&item, "mutant_id").py_str(),
                jval(&item, "operator").py_str(),
                jval(&item, "description").py_str(),
                jval(&item, "reason").py_str()
            ));
        }
    } else {
        lines.push("- No instruction survivors.".to_string());
    }
    let statement_defects = jarr(report, "statement_defects");
    if !statement_defects.is_empty() {
        lines.push(String::new());
        lines.push("Statement defects:".to_string());
        for item in statement_defects {
            lines.push(format!(
                "- `{}` {} ({}): {}",
                jval(&item, "task").py_str(),
                jval(&item, "mutant_id").py_str(),
                jval(&item, "operator").py_str(),
                jval(&item, "reason").py_str()
            ));
        }
    } else {
        lines.push("- No accepted statement-mutant defects.".to_string());
    }
    lines.extend([String::new(), "## Limits".to_string(), String::new()]);
    for limit in jarr(report, "limits") {
        lines.push(format!("- {}", limit.py_str()));
    }
    lines.push(String::new());
    lines.join("\n")
}

fn string_or_empty(value: Option<&J>) -> String {
    match value {
        Some(J::Str(s)) => s.clone(),
        _ => String::new(),
    }
}

fn members_empty(value: &J) -> bool {
    value.as_obj().map(|m| m.is_empty()).unwrap_or(true)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn arg_error(message: &str) -> i32 {
    eprintln!("sampled_mutation.py: error: {message}");
    2
}

fn take_value(args: &[String], index: &mut usize, key: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("argument --{key}: expected one argument"))
}

fn parse_i64(value: &str, key: &str) -> Result<i64, String> {
    value
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("argument --{key}: invalid int value: {value:?}"))
}

fn check_file(path: &Path, expected_text: &str) -> (bool, String) {
    if !path.is_file() {
        return (false, format!("missing {}", relative_path(path)));
    }
    match fs::read_to_string(path) {
        Ok(actual) if actual == expected_text => (true, "ok".to_string()),
        Ok(_) => (false, format!("content differs: {}", relative_path(path))),
        Err(error) => (
            false,
            format!("unreadable {}: {error}", relative_path(path)),
        ),
    }
}

fn write_canonical(path: &Path, value: &J) -> Result<(), Refusal> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(path, canonical_json(value).as_bytes())
        .map_err(|e| Refusal::new("io-error", e.to_string()))
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.is_empty() || argv[0] == "-h" || argv[0] == "--help" {
        println!("usage: sampled_mutation.py [-h] {{sample,run}} ...");
        return if argv.is_empty() { 2 } else { 0 };
    }
    let command = argv[0].as_str();
    if command != "sample" && command != "run" {
        return arg_error(&format!(
            "argument command: invalid choice: {command:?} (choose from 'sample', 'run')"
        ));
    }
    let args = &argv[1..];
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage: sampled_mutation.py {{sample,run}} ...");
        return 0;
    }
    let mut out = String::new();
    let mut check = String::new();
    let mut out_dir = "research/experiments/xcii772".to_string();
    let mut work_dir = root()
        .join(".bench/xcii772/work")
        .to_string_lossy()
        .into_owned();
    let mut sample_size = DEFAULT_SAMPLE_SIZE;
    let mut seed = SEED.to_string();
    let mut run_check = false;
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        let Some(rest) = arg.strip_prefix("--") else {
            return arg_error(&format!("unrecognized arguments: {arg}"));
        };
        let (key, inline) = match rest.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (rest.to_string(), None),
        };
        if command == "run" && key == "check" {
            run_check = true;
            i += 1;
            continue;
        }
        let value = match inline {
            Some(v) => v,
            None => match take_value(args, &mut i, &key) {
                Ok(v) => v,
                Err(e) => return arg_error(&e),
            },
        };
        match key.as_str() {
            "out" if command == "sample" => out = value,
            "check" if command == "sample" => check = value,
            "out-dir" if command == "run" => out_dir = value,
            "work-dir" if command == "run" => work_dir = value,
            "sample-size" => match parse_i64(&value, "sample-size") {
                Ok(v) => sample_size = v,
                Err(e) => return arg_error(&e),
            },
            "seed" => seed = value,
            _ => return arg_error(&format!("unrecognized arguments: --{key}")),
        }
        i += 1;
    }
    if command == "sample" {
        let sample = match build_sample(sample_size, &seed) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("sampled_mutation: refused: {error}");
                return 2;
            }
        };
        let text = canonical_json(&sample);
        if !check.is_empty() {
            let path = Path::new(&check);
            let (ok, message) = check_file(path, &text);
            if !ok {
                eprintln!("sampled_mutation: sample check FAILED: {message}");
                return 1;
            }
            println!(
                "sampled_mutation: sample check OK rows={} population={} strata={}",
                jval(&sample, "sample_size").py_str(),
                jval(
                    &jval(&sample, "population"),
                    "eligible_self_contained_accepted"
                )
                .py_str(),
                jval(&sample, "stratum_count").py_str()
            );
            return 0;
        }
        if !out.is_empty() {
            let path = Path::new(&out);
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Err(error) = fs::write(path, text.as_bytes()) {
                eprintln!("sampled_mutation: refused: io-error: {error}");
                return 2;
            }
            eprintln!(
                "sampled_mutation: wrote {} rows={} strata={}",
                relative_path(path),
                jval(&sample, "sample_size").py_str(),
                jval(&sample, "stratum_count").py_str()
            );
        } else {
            print!("{text}");
        }
        return 0;
    }
    // run mode
    let root = root();
    let out_dir_path = if Path::new(&out_dir).is_absolute() {
        PathBuf::from(&out_dir)
    } else {
        root.join(&out_dir)
    };
    let work_dir_path = if Path::new(&work_dir).is_absolute() {
        PathBuf::from(&work_dir)
    } else {
        root.join(&work_dir)
    };
    let sample = match build_sample(sample_size, &seed) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("sampled_mutation: refused: {error}");
            return 2;
        }
    };
    let results = match build_results(&sample, &work_dir_path) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("sampled_mutation: refused: {error}");
            return 2;
        }
    };
    let report_json = build_report_json(&sample, &results);
    let report_md = render_report_md(&report_json);
    let outputs: Vec<(&str, String)> = vec![
        ("sample.json", canonical_json(&sample)),
        ("results.json", canonical_json(&results)),
        ("report.json", canonical_json(&report_json)),
        ("report.md", report_md),
    ];
    let agg = jval(&results, "aggregate");
    if run_check {
        let mut failures = Vec::new();
        for (name, text) in &outputs {
            let (ok, message) = check_file(&out_dir_path.join(name), text);
            if !ok {
                failures.push(message);
            }
        }
        if !failures.is_empty() {
            eprintln!(
                "sampled_mutation: run check FAILED: {}",
                failures.join("; ")
            );
            return 1;
        }
        println!(
            "sampled_mutation: run check OK sample={} instruction={} statement={}",
            jval(&sample, "sample_size").py_str(),
            jval(&jval(&agg, "instruction"), "mutation_score").py_str(),
            jval(&jval(&agg, "statement"), "refusal_score").py_str()
        );
        return 0;
    }
    let _ = fs::create_dir_all(&out_dir_path);
    for (name, text) in &outputs {
        if let Err(error) = fs::write(out_dir_path.join(name), text.as_bytes()) {
            eprintln!("sampled_mutation: refused: io-error: {error}");
            return 2;
        }
    }
    eprintln!(
        "sampled_mutation: wrote evidence sample={} instruction={} statement={}",
        jval(&sample, "sample_size").py_str(),
        jval(&jval(&agg, "instruction"), "mutation_score").py_str(),
        jval(&jval(&agg, "statement"), "refusal_score").py_str()
    );
    0
}
