//! Native Rust port of `tools/evidence_dimensions.py` (T11.131.2b).
//! **Not on the verdict path; no Python runtime dependency.**
//!
//! Subsystems live in the cohesive `evidence_*.rs` modules: bundle validation,
//! construction-record validation/recomputation, withholding, ordered
//! lifecycle replay, bound-observation admission, dimension/evidence-key
//! metrics, policy preservation and the self-test.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::current_evidence;
use crate::tools::evidence_bound as bound;
use crate::tools::evidence_bundle as bundle;
use crate::tools::evidence_construction as construction;
use crate::tools::evidence_lifecycle as lifecycle;
use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_policy as policy;
use crate::tools::evidence_recompute as recompute;
use crate::tools::evidence_util as eu;
use crate::tools::evidence_withholding as withholding;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const VERDICT_RECEIPTS: &[&str] = &[
    "xcii1-official-eval-48.csv",
    "xcii2-official-eval-triple.csv",
    "xcii2-official-eval-half.csv",
    "xcii2-official-eval-heldout.csv",
    "xcii2-official-eval-dualc.csv",
    "xcii2-official-eval-p521.csv",
    "xcii4-official-eval-sqr48alt.csv",
    "xcii5-official-eval-armschoolbook.csv",
    "xcii7-official-eval-x86-schoolbook.csv",
    "xcii9-official-eval-p521-triple.csv",
    "xcii12-official-eval-karatsuba.csv",
    "xcii13-official-eval-karatsuba-mul.csv",
    "xcii14-official-eval-karatsuba-3limb.csv",
    "xcii15-official-eval-x86-fastmul.csv",
    "xcii16-official-eval-modp.csv",
    "xcii564-official-eval-demont.csv",
    "xcii569-official-eval-demont-p521.csv",
    "xcii571-official-eval-x86-demont.csv",
    "xcii584-official-eval-demont-p256k1.csv",
    "xcii592-official-eval-demont-sm2.csv",
    "xcii592-official-eval-mod-sm2-4.csv",
    "xcii592-official-eval-optneg-sm2.csv",
    "xcii592-official-eval-optneg-p25519.csv",
    "xcii593-official-eval-optneg-sm2.csv",
    "xcii594-official-eval-arm-m25519-4.csv",
    "xcii594-official-eval-arm-n256k1-4.csv",
    "xcii594-official-eval-arm-nsm2-4.csv",
    "xcii594-official-eval-x86-m25519-4.csv",
    "xcii594-official-eval-x86-n256k1-4.csv",
    "xcii594-official-eval-x86-nsm2-4.csv",
    "xcii636-official-eval-cmadd.csv",
    "xcii649-official-eval-demont-p256.csv",
    "xcii668-official-eval-demont-p384.csv",
    "xcii682-official-eval-demont-reserve2.csv",
    "xcii17-official-eval-montgomery.csv",
    "xcii18-official-eval-amontmul.csv",
    "xcii19-official-eval-x86-montgomery.csv",
    "xcii20-official-eval-x86-montgomery2.csv",
    "xcii31-official-eval-mod-condsub.csv",
    "xcii32-official-eval-mod-condsub.csv",
    "xcii33-official-eval-byte-order.csv",
    "xcii35-official-eval-word.csv",
    "xcii36-official-eval-fixed-width.csv",
    "xcii41-official-eval-short-loop.csv",
    "xcii42-official-eval-loop-ext.csv",
    "xcii43-official-eval-copy.csv",
    "xcii46-official-eval-comparisons.csv",
    "xcii48-official-eval-optadd.csv",
    "xcii50-official-eval-optsub.csv",
    "xcii52-official-eval-pow2.csv",
    "xcii53-official-eval-modular-loops.csv",
    "xcii55-official-eval-scan.csv",
    "xcii58-official-eval-madd-shifts.csv",
    "xcii85-official-eval-add.csv",
    "xcii89-official-eval-sub.csv",
    "xcii96-official-eval-x86add.csv",
    "xcii98-official-eval-x86sub.csv",
    "xcii100-official-eval-windows.csv",
    "xcii321-official-eval-muladd.csv",
];

pub fn coverage_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/axis-a/coverage.csv")
}
pub fn audit_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root
        .join("research/receipts/xcii329-accepted-identity-audit.json")
}
pub fn replay_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root
        .join("research/receipts/xcii25-dependency-closed-replay.json")
}
pub fn events_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/receipts/supersession-events.json")
}
pub fn artifacts_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/axis-a/artifact-bindings.csv")
}
pub fn current_emission_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/axis-a/current-emission.csv")
}
pub fn withholding_protocol_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/protocols/withholding.json")
}
pub fn construction_records_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/axis-a/construction-records")
}
pub fn out_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/axis-a/evidence-dimensions.csv")
}
pub fn evidence_keys_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/axis-a/evidence-keys.csv")
}
pub fn observations_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root.join("research/axis-a/observations")
}
pub fn current_artifact_supersession_path(ctx: &eu::EvidenceContext) -> PathBuf {
    ctx.root
        .join("research/axis-a/current-artifact-supersession.json")
}

pub fn inventory_policy_declared(policy: Option<&str>) -> bool {
    matches!(policy, Some(value) if value.trim() == metrics::INVENTORY_POLICY)
}

#[derive(Debug, Clone)]
pub struct Options {
    pub out: String,
    pub audit: String,
    pub artifacts: String,
    pub evidence_keys_out: String,
    pub frozen: String,
    pub expected_statements: String,
    pub semantics_root: String,
    pub check_admission: Option<String>,
    pub admit_strict: Option<String>,
    pub recompute_records: Option<String>,
    pub inventory_policy: Option<String>,
    pub require_inventory_policy: bool,
    pub check_emission: Option<String>,
    pub refresh_emission: Option<String>,
    pub check_withholding: Option<String>,
    pub verify_authenticity: Option<String>,
    pub admit_observation: Option<String>,
    pub bound_observations: Option<String>,
    pub update_task: Option<String>,
    pub check_dimensions: Option<String>,
    pub authoritative_dimensions: String,
    pub construction_records: String,
    pub check_construction_record: Option<String>,
    pub check_bundle: Option<(String, String)>,
    pub recompute_construction_record: Option<String>,
    pub attach_evidence: Option<(String, String)>,
    pub retire_evidence: Option<String>,
    pub replacement: Option<String>,
    pub reason: Option<String>,
    pub verdict: Option<String>,
    pub answer: Option<String>,
    pub classification: Option<String>,
    pub evidence_dimensions_out: Option<String>,
    pub hand_choices_out: Option<String>,
    pub replay_events: Option<String>,
    pub self_test: bool,
    pub require_resolver: bool,
}

impl Options {
    pub fn defaults(ctx: &eu::EvidenceContext) -> Self {
        Options {
            out: out_path(ctx).to_string_lossy().to_string(),
            audit: audit_path(ctx).to_string_lossy().to_string(),
            artifacts: artifacts_path(ctx).to_string_lossy().to_string(),
            evidence_keys_out: evidence_keys_path(ctx).to_string_lossy().to_string(),
            frozen: ctx.frozen.to_string_lossy().to_string(),
            expected_statements: ctx.expected_statements.to_string_lossy().to_string(),
            semantics_root: ctx.semantics_root.to_string_lossy().to_string(),
            check_admission: None,
            admit_strict: None,
            recompute_records: None,
            inventory_policy: None,
            require_inventory_policy: false,
            check_emission: None,
            refresh_emission: None,
            check_withholding: None,
            verify_authenticity: None,
            admit_observation: None,
            bound_observations: None,
            update_task: None,
            check_dimensions: None,
            authoritative_dimensions: out_path(ctx).to_string_lossy().to_string(),
            construction_records: construction_records_path(ctx).to_string_lossy().to_string(),
            check_construction_record: None,
            check_bundle: None,
            recompute_construction_record: None,
            attach_evidence: None,
            retire_evidence: None,
            replacement: None,
            reason: None,
            verdict: None,
            answer: None,
            classification: None,
            evidence_dimensions_out: None,
            hand_choices_out: None,
            replay_events: None,
            self_test: false,
            require_resolver: true,
        }
    }
}

pub fn parse_args(ctx: &eu::EvidenceContext, argv: &[String]) -> Result<Options, String> {
    let mut opts = Options::defaults(ctx);
    let mut i = 0usize;
    let take = |index: usize, argv: &[String]| -> Result<String, String> {
        argv.get(index + 1)
            .cloned()
            .ok_or_else(|| format!("missing value for {}", argv[index]))
    };
    while i < argv.len() {
        let key = argv[i].as_str();
        match key {
            "--out" => {
                opts.out = take(i, argv)?;
                i += 2;
            }
            "--audit" => {
                opts.audit = take(i, argv)?;
                i += 2;
            }
            "--artifact-bindings" => {
                opts.artifacts = take(i, argv)?;
                i += 2;
            }
            "--evidence-keys-out" => {
                opts.evidence_keys_out = take(i, argv)?;
                i += 2;
            }
            "--frozen" => {
                opts.frozen = take(i, argv)?;
                i += 2;
            }
            "--expected-statements" => {
                opts.expected_statements = take(i, argv)?;
                i += 2;
            }
            "--semantics-root" => {
                opts.semantics_root = take(i, argv)?;
                i += 2;
            }
            "--check-admission" => {
                opts.check_admission = Some(take(i, argv)?);
                i += 2;
            }
            "--admit-strict" => {
                opts.admit_strict = Some(take(i, argv)?);
                i += 2;
            }
            "--recompute-records" => {
                opts.recompute_records = Some(take(i, argv)?);
                i += 2;
            }
            "--inventory-policy" => {
                opts.inventory_policy = Some(take(i, argv)?);
                i += 2;
            }
            "--require-inventory-policy" => {
                opts.require_inventory_policy = true;
                i += 1;
            }
            "--check-emission" => {
                opts.check_emission = Some(take(i, argv)?);
                i += 2;
            }
            "--refresh-emission" => {
                opts.refresh_emission = Some(take(i, argv)?);
                i += 2;
            }
            "--check-withholding" => {
                opts.check_withholding = Some(take(i, argv)?);
                i += 2;
            }
            "--verify-authenticity" => {
                opts.verify_authenticity = Some(take(i, argv)?);
                i += 2;
            }
            "--admit-observation" => {
                opts.admit_observation = Some(take(i, argv)?);
                i += 2;
            }
            "--bound-observations" => {
                opts.bound_observations = Some(take(i, argv)?);
                i += 2;
            }
            "--update-task" => {
                opts.update_task = Some(take(i, argv)?);
                i += 2;
            }
            "--check-dimensions" => {
                opts.check_dimensions = Some(take(i, argv)?);
                i += 2;
            }
            "--construction-records" => {
                opts.construction_records = take(i, argv)?;
                i += 2;
            }
            "--check-construction-record" => {
                opts.check_construction_record = Some(take(i, argv)?);
                i += 2;
            }
            "--check-bundle" => {
                if i + 2 >= argv.len() {
                    return Err("--check-bundle requires DIR and MANIFEST".to_string());
                }
                opts.check_bundle = Some((argv[i + 1].clone(), argv[i + 2].clone()));
                i += 3;
            }
            "--recompute-construction-record" => {
                opts.recompute_construction_record = Some(take(i, argv)?);
                i += 2;
            }
            "--attach-evidence" => {
                if i + 2 >= argv.len() {
                    return Err("--attach-evidence requires DIR and MANIFEST".to_string());
                }
                opts.attach_evidence = Some((argv[i + 1].clone(), argv[i + 2].clone()));
                i += 3;
            }
            "--retire-evidence" => {
                opts.retire_evidence = Some(take(i, argv)?);
                i += 2;
            }
            "--replacement" => {
                opts.replacement = Some(take(i, argv)?);
                i += 2;
            }
            "--reason" => {
                opts.reason = Some(take(i, argv)?);
                i += 2;
            }
            "--verdict" => {
                opts.verdict = Some(take(i, argv)?);
                i += 2;
            }
            "--answer" => {
                opts.answer = Some(take(i, argv)?);
                i += 2;
            }
            "--classification" => {
                opts.classification = Some(take(i, argv)?);
                i += 2;
            }
            "--evidence-dimensions-out" => {
                opts.evidence_dimensions_out = Some(take(i, argv)?);
                i += 2;
            }
            "--hand-choices-out" => {
                opts.hand_choices_out = Some(take(i, argv)?);
                i += 2;
            }
            "--authoritative-dimensions" => {
                opts.authoritative_dimensions = take(i, argv)?;
                i += 2;
            }
            "--replay-events" => {
                opts.replay_events = Some(take(i, argv)?);
                i += 2;
            }
            "--self-test" => {
                opts.self_test = true;
                i += 1;
            }
            "--require-resolver" => {
                opts.require_resolver = true;
                i += 1;
            }
            "--historical-audit" => {
                opts.require_resolver = false;
                i += 1;
            }
            other => {
                return Err(format!("unknown argument {}", gov_util::py_repr(other)));
            }
        }
    }
    Ok(opts)
}

pub fn official_ok_rows(ctx: &eu::EvidenceContext) -> BTreeSet<String> {
    let mut ok = BTreeSet::new();
    for name in VERDICT_RECEIPTS {
        let path = ctx.root.join("research/receipts").join(name);
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        for line in gov_util::splitlines_py(&text) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let fields: Vec<String> = line
                .split(',')
                .map(|f| f.trim().trim_matches('"').to_string())
                .collect();
            if fields.len() == 2 && fields[1] == "OK" {
                ok.insert(fields[0].clone());
            }
        }
    }
    ok
}

pub fn emitter_cache_for(
    ctx: &eu::EvidenceContext,
    tasks: &BTreeSet<String>,
) -> BTreeMap<String, Option<String>> {
    let mut cache = BTreeMap::new();
    for task in tasks {
        let arch = metrics::arch_of(task).to_string();
        if !cache.contains_key(&arch) {
            cache.insert(arch, metrics::emitter_digest(ctx, task));
        }
    }
    cache
}

pub fn read_csv_rows(path: &Path) -> Result<Vec<Json>, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    crate::tools::reuse_guard::refuse_text(
        &format!("evidence_dimensions csv {}", path.display()),
        &text,
    )?;
    let rows = eu::csv_rows(path)?;
    Ok(rows
        .into_iter()
        .map(|row| Json::Obj(row.into_iter().map(|(k, v)| (k, Json::Str(v))).collect()))
        .collect())
}

fn guard_construction_records_dir(directory: &str) -> Result<(), String> {
    if directory.is_empty() {
        return Ok(());
    }
    let dir = Path::new(directory);
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    for name in names {
        if !name.ends_with(".json") || name == "schema.json" {
            continue;
        }
        let path = dir.join(&name);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        crate::tools::reuse_guard::refuse_text(
            &format!("evidence_dimensions construction record {name}"),
            &text,
        )?;
    }
    Ok(())
}

fn read_csv_map_json(path: &Path) -> BTreeMap<String, Json> {
    let mut out = BTreeMap::new();
    if let Ok(rows) = read_csv_rows(path) {
        for row in rows {
            if let Some(task) = row.get("task").and_then(Json::as_str) {
                out.insert(task.to_string(), row);
            }
        }
    }
    out
}

fn print_admission_result(
    rows_len: usize,
    admitted: &[String],
    refusals: &[(String, String)],
) -> i32 {
    println!("observations {rows_len}");
    println!("admitted {}", admitted.len());
    for task in admitted {
        println!("  admit {task}");
    }
    println!("refused {}", refusals.len());
    for (task, reason) in refusals {
        println!("  refuse {task}: {reason}");
    }
    if refusals.is_empty() {
        0
    } else {
        1
    }
}

pub fn check_admission(ctx: &eu::EvidenceContext, path: &str) -> i32 {
    let rows = match read_csv_rows(Path::new(path)) {
        Ok(rows) => rows,
        Err(error) => {
            eprintln!("refusing: {error}");
            return 1;
        }
    };
    println!("admission_mode consistency (partial/historical schemas allowed; not a strict proof identity)");
    let (admitted, refusals) = metrics::check_consistency(&rows);
    print_admission_result(rows.len(), &admitted, &refusals)
}

pub fn check_admission_strict(ctx: &eu::EvidenceContext, path: &str) -> i32 {
    let path_obj = Path::new(path);
    if path_obj.is_dir()
        || path_obj.file_name().and_then(|s| s.to_str()) == Some("observation.json")
    {
        return bound::check_bound_observations_strict(ctx, path);
    }
    println!(
        "admission_mode strict (every mandatory component present, recomputed, bytes verified)"
    );
    let rows = match read_csv_rows(path_obj) {
        Ok(rows) => rows,
        Err(error) => {
            eprintln!("refusing: {error}");
            return 1;
        }
    };
    let (admitted, refusals) = metrics::admit_strict(ctx, &rows);
    print_admission_result(rows.len(), &admitted, &refusals)
}

pub fn check_emission(ctx: &eu::EvidenceContext, path: &str) -> i32 {
    let rows = match read_csv_rows(Path::new(path)) {
        Ok(rows) => rows,
        Err(error) => {
            eprintln!("refusing: {error}");
            return 1;
        }
    };
    let mut tasks = BTreeSet::new();
    for row in &rows {
        tasks.insert(
            row.get("task")
                .map(eu::json_or_empty_str)
                .unwrap_or_default(),
        );
    }
    let cache = emitter_cache_for(ctx, &tasks);
    let source_identity = metrics::emitter_source_identity(ctx);
    let mut not_reproducible = 0i64;
    for row in &rows {
        let task = row
            .get("task")
            .map(eu::json_or_empty_str)
            .unwrap_or_default();
        let mut emission = BTreeMap::new();
        let mut csv_row = BTreeMap::new();
        if let Some(Json::Obj(map)) = Some(row) {
            for (k, v) in map {
                csv_row.insert(k.clone(), v.as_str().unwrap_or("").to_string());
            }
        }
        emission.insert(task.clone(), csv_row);
        let (value, reason) = metrics::current_emission_dimension(
            ctx,
            &task,
            None,
            &emission,
            &cache,
            None,
            Some(&source_identity),
        );
        if value != "yes" {
            not_reproducible += 1;
            println!("  {task}: currently_reproducible={value} reason={reason}");
        }
    }
    println!("emitter_source_sha256 {source_identity}");
    for (arch, value) in &cache {
        println!(
            "emitter_binary_sha256 {arch}={}",
            value.as_deref().unwrap_or("missing")
        );
    }
    println!("rows {}", rows.len());
    println!(
        "currently_reproducible_yes {}",
        rows.len() as i64 - not_reproducible
    );
    println!("currently_reproducible_not_yes {not_reproducible}");
    if not_reproducible == 0 {
        0
    } else {
        1
    }
}

pub fn refresh_emission(
    ctx: &eu::EvidenceContext,
    path: &str,
    construction_records_dir: &str,
) -> i32 {
    let path_obj = Path::new(path);
    let raw = match fs::read(path_obj) {
        Ok(raw) => raw,
        Err(error) => {
            eprintln!("refusing: {path} unreadable: {error}");
            return 2;
        }
    };
    let terminator = if raw.windows(2).any(|w| w == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let text = match String::from_utf8(raw) {
        Ok(text) => text,
        Err(_) => {
            eprintln!("refusing: {path} is not UTF-8");
            return 2;
        }
    };
    if let Err(error) =
        crate::tools::reuse_guard::refuse_text("evidence_dimensions emission", &text)
    {
        eprintln!("refusing: {error}");
        return 2;
    }
    let mut lines: Vec<String> = text.split(terminator).map(|s| s.to_string()).collect();
    if lines.is_empty() || lines[0].trim().is_empty() {
        eprintln!("refusing: {path} has no header");
        return 2;
    }
    let header = crate::tools::csv::parse(&lines[0])
        .ok()
        .and_then(|mut rows| rows.drain(..).next())
        .unwrap_or_default();
    for name in [
        "task",
        "currently_reproducible",
        "currently_reproducible_reason",
    ] {
        if !header.iter().any(|h| h == name) {
            eprintln!("refusing: {path} has no {} column", gov_util::py_repr(name));
            return 2;
        }
    }
    let task_index = header.iter().position(|h| h == "task").unwrap_or(0);
    let value_index = header
        .iter()
        .position(|h| h == "currently_reproducible")
        .unwrap_or(0);
    let reason_index = header
        .iter()
        .position(|h| h == "currently_reproducible_reason")
        .unwrap_or(0);
    let emission = eu::load_csv_map(&current_emission_path(ctx), "task");
    let audit_doc = if audit_path(ctx).exists() {
        eu::read_json(&audit_path(ctx)).unwrap_or(Json::object([("tasks", Json::Arr(Vec::new()))]))
    } else {
        Json::object([("tasks", Json::Arr(Vec::new()))])
    };
    let audit: BTreeMap<String, Json> = eu::json_array(audit_doc.get("tasks"))
        .into_iter()
        .filter(|item| matches!(item, Json::Obj(_)))
        .filter_map(|item| item.get("task").map(eu::py_str).map(|t| (t, item.clone())))
        .collect();
    if let Err(error) = guard_construction_records_dir(construction_records_dir) {
        eprintln!("refusing: {error}");
        return 2;
    }
    let (construction_records, construction_problems) =
        construction::load_construction_records(ctx, construction_records_dir);
    for (name, problem) in &construction_problems {
        println!("  construction-record {name}: {problem}");
    }
    let mut parsed: Vec<Option<Vec<String>>> = Vec::new();
    let mut tasks = BTreeSet::new();
    for index in 1..lines.len() {
        if lines[index].is_empty() {
            parsed.push(None);
            continue;
        }
        let fields = crate::tools::csv::parse(&lines[index])
            .ok()
            .and_then(|mut rows| rows.drain(..).next())
            .unwrap_or_default();
        if fields.len() <= task_index {
            parsed.push(None);
            continue;
        }
        tasks.insert(fields[task_index].clone());
        parsed.push(Some(fields));
    }
    let cache = emitter_cache_for(ctx, &tasks);
    let source_identity = metrics::emitter_source_identity(ctx);
    let mut changed = 0i64;
    for (offset, row) in parsed.iter().enumerate() {
        let Some(fields) = row else {
            continue;
        };
        let mut fields = fields.clone();
        let max_index = value_index.max(reason_index);
        while fields.len() <= max_index {
            fields.push(String::new());
        }
        let task = fields[task_index].clone();
        let (value, reason) = metrics::current_emission_dimension(
            ctx,
            &task,
            audit.get(&task),
            &emission,
            &cache,
            construction_records.get(&task),
            Some(&source_identity),
        );
        if fields[value_index] == value && fields[reason_index] == reason {
            continue;
        }
        fields[value_index] = value;
        fields[reason_index] = reason;
        let escaped: Vec<String> = fields
            .iter()
            .map(|field| crate::tools::csv::escape_field(field))
            .collect();
        lines[offset + 1] = escaped.join(",");
        changed += 1;
    }
    if eu::atomic_write_text(path_obj, &lines.join(terminator)).is_err() {
        eprintln!("refusing: cannot write {path}");
        return 2;
    }
    println!("refreshed {}", eu::repo_relative(&ctx.root, path_obj));
    println!("  rows {}", tasks.len());
    println!("  changed {changed}");
    println!("  emitter_source_sha256 {source_identity}");
    0
}

pub fn check_authenticity(
    ctx: &eu::EvidenceContext,
    path: &str,
    policy_name: Option<&str>,
    require_policy: bool,
) -> i32 {
    if path.to_ascii_lowercase().ends_with(".json") {
        if require_policy && !inventory_policy_declared(policy_name) {
            println!(
                "refusing: the dependency-inventory policy is undeclared; pass --inventory-policy {} to authenticate a recorded inventory (it is not exhaustive closure)",
                metrics::INVENTORY_POLICY
            );
            return 2;
        }
        if let Ok(raw_text) = fs::read_to_string(path) {
            if let Err(error) = crate::tools::reuse_guard::refuse_text(
                "evidence_dimensions authenticity",
                &raw_text,
            ) {
                println!("authenticity: {error}");
                return 2;
            }
        }
        let doc = match current_evidence::load_frozen_document(Path::new(path)) {
            Ok(doc) => doc,
            Err(error) => {
                println!("authenticity: {error}");
                return 2;
            }
        };
        if let Err(error) =
            current_evidence::validate_frozen_descriptor(&doc, Some(&ctx.root), true, false)
        {
            println!("authenticity: {error}");
            return 2;
        }
        let (value, _reason) = current_evidence::frozen_authenticity(&doc, &ctx.root);
        let artifacts = current_evidence::frozen_artifact_results(&doc, &ctx.root);
        let mut counts = BTreeMap::new();
        counts.insert("yes", 0i64);
        counts.insert("no", 0i64);
        counts.insert("unknown", 0i64);
        for (kind, artifact, status, reason) in &artifacts {
            *counts.entry(status.as_str()).or_insert(0) += 1;
            if status != "yes" {
                let artifact_display = artifact.clone().unwrap_or_else(|| "None".to_string());
                println!("  {kind} {artifact_display}: {status} {reason}");
            }
        }
        println!(
            "frozen_authenticity yes={} no={} unknown={} overall={value}",
            counts.get("yes").copied().unwrap_or(0),
            counts.get("no").copied().unwrap_or(0),
            counts.get("unknown").copied().unwrap_or(0)
        );
        let declared = if inventory_policy_declared(policy_name) {
            policy_name.unwrap_or("")
        } else {
            "undeclared"
        };
        println!("inventory_policy {declared}");
        if inventory_policy_declared(policy_name) {
            println!("inventory_scope {}", metrics::INVENTORY_POLICY_REASON);
        } else {
            println!(
                "inventory_scope no policy declared: validating the recorded artifacts is not proof that the inventory is complete"
            );
        }
        if value == "yes" {
            return 0;
        }
        return 1;
    }
    let rows = match read_csv_rows(Path::new(path)) {
        Ok(rows) => rows,
        Err(error) => {
            println!("authenticity: {error}");
            return 2;
        }
    };
    let bindings = eu::load_csv_map(&artifacts_path(ctx), "task");
    let expected = eu::load_csv_map(&ctx.expected_statements, "task");
    let emission = eu::load_csv_map(&current_emission_path(ctx), "task");
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut component_counts: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
    for name in ["artifact", "statement", "certificate"] {
        let mut map = BTreeMap::new();
        for status in ["yes", "no", "unknown"] {
            map.insert(status.to_string(), 0i64);
        }
        component_counts.insert(name.to_string(), map);
    }
    for row in &rows {
        let task = row
            .get("task")
            .map(eu::json_or_empty_str)
            .unwrap_or_default();
        let result = metrics::authenticity_result(ctx, &task, row, &bindings, &expected, &emission);
        let overall = result.get_str("overall").unwrap_or("unknown").to_string();
        *counts.entry(overall).or_insert(0) += 1;
        if let Some(Json::Obj(components)) = result.get("components") {
            for name in ["artifact", "statement", "certificate"] {
                if let Some(Json::Arr(pair)) = components.get(name) {
                    let value = pair.first().and_then(Json::as_str).unwrap_or("unknown");
                    let reason = pair.get(1).and_then(Json::as_str).unwrap_or("");
                    if let Some(map) = component_counts.get_mut(name) {
                        *map.entry(value.to_string()).or_insert(0) += 1;
                    }
                    if value != "yes" {
                        println!("  {task} {name}: {value} {reason}");
                    }
                }
            }
        }
    }
    println!("rows {}", rows.len());
    for name in ["artifact", "statement", "certificate"] {
        let c = component_counts.get(name).cloned().unwrap_or_default();
        println!(
            "authenticity_{name}: yes={} no={} unknown={}",
            c.get("yes").copied().unwrap_or(0),
            c.get("no").copied().unwrap_or(0),
            c.get("unknown").copied().unwrap_or(0)
        );
    }
    println!(
        "authenticity: yes={} no={} unknown={}",
        counts.get("yes").copied().unwrap_or(0),
        counts.get("no").copied().unwrap_or(0),
        counts.get("unknown").copied().unwrap_or(0)
    );
    if counts.get("yes").copied().unwrap_or(0) == rows.len() as i64 {
        0
    } else {
        1
    }
}

fn project_row(
    generated_header: &[String],
    row: &[String],
    committed_header: &[String],
) -> Vec<String> {
    let mut record = BTreeMap::new();
    for (key, value) in generated_header.iter().zip(row.iter()) {
        record.insert(key.clone(), value.clone());
    }
    committed_header
        .iter()
        .map(|name| record.get(name).cloned().unwrap_or_default())
        .collect()
}

fn csv_row_no_terminator(row: &[String]) -> String {
    row.iter()
        .map(|field| crate::tools::csv::escape_field(field))
        .collect::<Vec<_>>()
        .join(",")
}

fn repr_string_map(map: &BTreeMap<String, String>, key: &str) -> String {
    map.get(key)
        .map(|value| gov_util::py_repr(value))
        .unwrap_or_else(|| "None".to_string())
}

pub fn apply_update_task(
    ctx: &eu::EvidenceContext,
    opts: &Options,
    task: &str,
    generated_header: &[String],
    out_row: &[String],
    key_record: &Json,
) -> i32 {
    let path = Path::new(&opts.out);
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(error) => {
            eprintln!("refusing: cannot read {}: {error}", opts.out);
            return 2;
        }
    };
    let terminator = if raw.windows(2).any(|w| w == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let text = String::from_utf8_lossy(&raw).to_string();
    let mut lines: Vec<String> = text.split(terminator).map(|s| s.to_string()).collect();
    if lines.is_empty() || lines[0].trim().is_empty() {
        eprintln!("refusing: {} has no header", opts.out);
        return 2;
    }
    let committed_header = crate::tools::csv::parse(&lines[0])
        .ok()
        .and_then(|mut rows| rows.drain(..).next())
        .unwrap_or_default();
    let Some(task_index) = committed_header.iter().position(|name| name == "task") else {
        eprintln!("refusing: {} has no task column", opts.out);
        return 2;
    };
    let mut target_index: Option<usize> = None;
    for (index, line) in lines.iter().enumerate() {
        if index == 0 || line.is_empty() {
            continue;
        }
        let fields = crate::tools::csv::parse(line)
            .ok()
            .and_then(|mut rows| rows.drain(..).next())
            .unwrap_or_default();
        if fields.len() > task_index && fields[task_index] == task {
            target_index = Some(index);
            break;
        }
    }
    let Some(target_index) = target_index else {
        eprintln!("refusing: {task} is not a row in {}", opts.out);
        return 2;
    };
    let before_fields = crate::tools::csv::parse(&lines[target_index])
        .ok()
        .and_then(|mut rows| rows.drain(..).next())
        .unwrap_or_default();
    let before: BTreeMap<String, String> = committed_header
        .iter()
        .cloned()
        .zip(before_fields.into_iter())
        .collect();
    let projected = project_row(generated_header, out_row, &committed_header);
    lines[target_index] = csv_row_no_terminator(&projected);
    if eu::atomic_write_text(path, &lines.join(terminator)).is_err() {
        eprintln!("refusing: cannot write {}", opts.out);
        return 2;
    }
    let after: BTreeMap<String, String> = committed_header
        .iter()
        .cloned()
        .zip(projected.into_iter())
        .collect();
    if key_record
        .get("certificate_superseded")
        .and_then(Json::as_bool)
        == Some(true)
    {
        if let Some(supersedes) = key_record
            .get("supersedes")
            .filter(|v| matches!(v, Json::Obj(_)))
        {
            let historical = supersedes
                .get("historical_audit_answer_sha256")
                .map(eu::json_or_empty_str)
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let current = supersedes
                .get("current_emission_sha256")
                .map(eu::json_or_empty_str)
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let certificate = key_record
                .get("components")
                .and_then(|c| c.get("certificate"))
                .cloned()
                .unwrap_or(Json::Null);
            if eu::is_hex64(Some(&historical)) && eu::is_hex64(Some(&current)) {
                let document = Json::object([
                    (
                        "schema",
                        Json::Str("tekmerion.current-artifact-supersession/1".into()),
                    ),
                    (
                        "generated_by",
                        Json::Str("tools/evidence_dimensions.py --update-task".into()),
                    ),
                    (
                        "current_artifact_supersession",
                        Json::object([
                            (
                                "claim",
                                Json::Str(
                                    supersedes
                                        .get("claim")
                                        .and_then(Json::as_str)
                                        .filter(|s| !s.is_empty())
                                        .unwrap_or("E11.60.1-current-artifact")
                                        .to_string(),
                                ),
                            ),
                            ("task", Json::Str(task.to_string())),
                            (
                                "historical_audit_answer_sha256",
                                Json::Str(historical),
                            ),
                            ("current_emission_sha256", Json::Str(current)),
                            (
                                "emission_row_matches",
                                supersedes
                                    .get("emission_row_matches")
                                    .filter(|v| eu::py_truthy(Some(v)))
                                    .cloned()
                                    .unwrap_or_else(|| Json::Str("no".into())),
                            ),
                            (
                                "observation",
                                key_record.get("observation_path").cloned().unwrap_or(Json::Null),
                            ),
                            (
                                "observation_sha256",
                                key_record
                                    .get("observation_sha256")
                                    .cloned()
                                    .unwrap_or(Json::Null),
                            ),
                            ("admitted_certificate_sha256", certificate),
                            (
                                "proof_key",
                                key_record.get("proof_key").cloned().unwrap_or(Json::Null),
                            ),
                            (
                                "currently_reproducible",
                                key_record.get("reproducible").cloned().unwrap_or(Json::Null),
                            ),
                            (
                                "currently_reproducible_reason",
                                key_record
                                    .get("reproducible_reason")
                                    .cloned()
                                    .unwrap_or(Json::Null),
                            ),
                            (
                                "reason",
                                supersedes.get("reason").cloned().unwrap_or(Json::Null),
                            ),
                        ]),
                    ),
                    (
                        "note",
                        Json::Str("Current-artifact supersession only: the historical audited answer remains the audited capture-time identity, while the current emission was re-adjudicated against the same approved statement and object. Coverage is unchanged and no benchmark row is added.".into()),
                    ),
                ]);
                let supersession_path = current_artifact_supersession_path(ctx);
                if eu::atomic_write_json(&supersession_path, &document).is_ok() {
                    println!("wrote {}", eu::repo_relative(&ctx.root, &supersession_path));
                }
            }
        }
    }
    println!("updated {}", eu::repo_relative(&ctx.root, path));
    println!("  task {task}");
    for name in [
        "evidence_key",
        "currently_reproducible",
        "currently_admissible",
        "independently_constructed",
    ] {
        println!(
            "  {name}: {} -> {}",
            repr_string_map(&before, name),
            repr_string_map(&after, name)
        );
    }
    let components = key_record
        .get("components")
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    println!("  evidence-key components:");
    for name in metrics::PROOF_KEY_COMPONENTS {
        let value = components
            .get(name)
            .map(|v| {
                let text = eu::py_or_empty_str(Some(v));
                if text.is_empty() {
                    "unavailable".to_string()
                } else {
                    text
                }
            })
            .unwrap_or_else(|| "unavailable".to_string());
        println!("    {name}={value}");
    }
    println!(
        "    proof_key={}",
        key_record
            .get("proof_key")
            .map(eu::py_str)
            .unwrap_or_else(|| "None".into())
    );
    println!(
        "    construction_key={}",
        key_record
            .get("construction_key")
            .map(eu::py_str)
            .unwrap_or_else(|| "None".into())
    );
    println!(
        "    observation_key={}",
        key_record
            .get("observation_key")
            .map(eu::py_str)
            .unwrap_or_else(|| "None".into())
    );
    0
}

fn opt_json<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key).filter(|v| !v.is_null())
}

fn set_obj(value: &mut Json, key: &str, item: Json) {
    eu::json_obj_mut_set(value, key, item);
}

pub fn run_main(ctx: &eu::EvidenceContext, opts: &Options) -> i32 {
    if opts.require_inventory_policy && !inventory_policy_declared(opts.inventory_policy.as_deref())
    {
        eprintln!(
            "refusing: the dependency-inventory policy is undeclared; pass --inventory-policy {}",
            metrics::INVENTORY_POLICY
        );
        return 2;
    }
    let coverage_rows = match eu::csv_rows(&coverage_path(ctx)) {
        Ok(rows) => rows,
        Err(error) => {
            eprintln!("refusing: cannot read coverage ledger: {error}");
            return 2;
        }
    };
    let header_set: BTreeSet<String> = coverage_rows
        .first()
        .map(|row| row.keys().cloned().collect())
        .unwrap_or_default();
    let required = ["task", "status", "arch"];
    let missing_header: Vec<&str> = required
        .iter()
        .copied()
        .filter(|name| !header_set.contains(*name))
        .collect();
    if !missing_header.is_empty() {
        eprintln!(
            "refusing: coverage schema missing {}",
            missing_header.join(", ")
        );
        return 2;
    }
    let mut accepted: Vec<BTreeMap<String, String>> = coverage_rows
        .into_iter()
        .filter(|row| row.get("status").map(String::as_str) == Some("official_accepted"))
        .collect();
    accepted.sort_by(|a, b| {
        a.get("task")
            .cloned()
            .unwrap_or_default()
            .cmp(&b.get("task").cloned().unwrap_or_default())
    });
    if accepted.is_empty() {
        eprintln!("refusing: no official_accepted rows");
        return 2;
    }
    if let Some(target) = &opts.update_task {
        let committed = eu::load_csv_map(Path::new(&opts.out), "task");
        if !committed.contains_key(target) {
            eprintln!("refusing: {target} is not a row in {}", opts.out);
            return 2;
        }
        accepted.retain(|row| row.get("task").map(String::as_str) == Some(target.as_str()));
        if accepted.is_empty() {
            eprintln!("refusing: {target} is not an official_accepted task");
            return 2;
        }
    }
    let frozen_doc = match current_evidence::load_frozen_document(&ctx.frozen) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("refusing: {error}");
            return 2;
        }
    };
    let identities = match current_evidence::frozen_identities_from_doc(
        &frozen_doc,
        Some(&ctx.root),
        true,
        false,
    ) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("refusing: {error}");
            return 2;
        }
    };
    let (freeze_authenticity, _freeze_reason) =
        current_evidence::frozen_authenticity(&frozen_doc, &ctx.root);
    let freeze_artifacts = current_evidence::frozen_artifact_results(&frozen_doc, &ctx.root);
    let audit_doc = match eu::read_json(Path::new(&opts.audit)) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("refusing: cannot read audit: {error}");
            return 2;
        }
    };
    let audit: BTreeMap<String, Json> = eu::json_array(audit_doc.get("tasks"))
        .into_iter()
        .filter(|entry| matches!(entry, Json::Obj(_)))
        .filter_map(|entry| entry.get("task").map(eu::py_str).map(|task| (task, entry)))
        .collect();
    let replay_file = replay_path(ctx);
    let (replay_base, replay_digest) = match current_evidence::load_with_digest(&replay_file) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("refusing: {error}");
            return 2;
        }
    };
    let replay: BTreeMap<String, Json> = if opts.update_task.is_some() {
        eu::json_array(replay_base.get("rows"))
            .into_iter()
            .filter_map(|row| {
                let task = row
                    .get("task")
                    .and_then(Json::as_str)
                    .map(|s| s.to_string())?;
                Some((task, row))
            })
            .collect()
    } else if !opts.require_resolver {
        if gov_util::abspath(Path::new(&opts.out)) == gov_util::abspath(&out_path(ctx))
            || gov_util::abspath(Path::new(&opts.evidence_keys_out))
                == gov_util::abspath(&evidence_keys_path(ctx))
        {
            eprintln!(
                "refusing: historical mode cannot write the production evidence files; pass explicit --out and --evidence-keys-out"
            );
            return 2;
        }
        eu::json_array(replay_base.get("rows"))
            .into_iter()
            .filter_map(|row| {
                let task = row
                    .get("task")
                    .and_then(Json::as_str)
                    .map(|s| s.to_string())?;
                Some((task, row))
            })
            .collect()
    } else {
        let recorded_replay = audit_doc
            .get("replay_sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if recorded_replay.is_empty() {
            eprintln!(
                "refusing: the audit records no replay_sha256; regenerate it with tools/current_evidence.py --out"
            );
            return 2;
        }
        if recorded_replay != replay_digest {
            eprintln!(
                "refusing: audit replay_sha256={recorded_replay} is stale (current {replay_digest})"
            );
            return 2;
        }
        let checks: Vec<(&str, (bool, String), &str)> = vec![
            (
                "engine",
                current_evidence::audit_engine_matches(
                    &audit_doc,
                    identities
                        .get("engine_sha256")
                        .map(String::as_str)
                        .unwrap_or(""),
                ),
                identities
                    .get("engine_sha256")
                    .map(String::as_str)
                    .unwrap_or(""),
            ),
            (
                "kernel",
                current_evidence::audit_kernel_matches(
                    &audit_doc,
                    identities
                        .get("kernel_environment_sha256")
                        .map(String::as_str)
                        .unwrap_or(""),
                ),
                identities
                    .get("kernel_environment_sha256")
                    .map(String::as_str)
                    .unwrap_or(""),
            ),
            (
                "target manifest",
                current_evidence::audit_target_manifest_matches(
                    &audit_doc,
                    identities
                        .get("target_manifest_sha256")
                        .map(String::as_str)
                        .unwrap_or(""),
                ),
                identities
                    .get("target_manifest_sha256")
                    .map(String::as_str)
                    .unwrap_or(""),
            ),
        ];
        for (label, (fresh, reason), _expected) in checks {
            if !fresh {
                eprintln!("refusing: {label} binding is not fresh: {reason}");
                return 2;
            }
        }
        let (resolved, _events, rejections) = current_evidence::resolve(&replay_base);
        if !rejections.is_empty() {
            eprintln!(
                "refusing: current-evidence resolver rejected {}",
                rejections
                    .iter()
                    .take(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            return 2;
        }
        for row in &accepted {
            let task = row.get("task").map(String::as_str).unwrap_or("");
            let want = audit
                .get(task)
                .and_then(|entry| entry.get("answer_sha256"))
                .cloned();
            let got = resolved
                .get(task)
                .and_then(|entry| entry.get("answer_sha256"))
                .cloned();
            if want.is_none() || got.is_none() || want != got {
                let want_text = want
                    .as_ref()
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into());
                let got_text = got
                    .as_ref()
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into());
                eprintln!(
                    "refusing: audit identity for {task} does not match the resolver (audit={want_text}, resolver={got_text})"
                );
                return 2;
            }
        }
        resolved
    };
    let events_doc = match eu::read_json(&events_path(ctx)) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("refusing: cannot read supersession events: {error}");
            return 2;
        }
    };
    let (lifecycle_states, lifecycle_problems) = lifecycle::replay_lifecycle_events(
        ctx,
        &events_doc,
        &events_path(ctx),
        true,
        Path::new(&opts.artifacts),
    );
    if !lifecycle_problems.is_empty() {
        eprintln!(
            "refusing: the supersession event stream is invalid: {}",
            lifecycle_problems
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        );
        return 1;
    }
    let artifact_bindings = eu::load_csv_map(Path::new(&opts.artifacts), "task");
    let emission = eu::load_csv_map(&current_emission_path(ctx), "task");
    let expected = eu::load_csv_map(&ctx.expected_statements, "task");
    let protocol_path = withholding_protocol_path(ctx);
    let protocol = if protocol_path.exists() {
        eu::read_json(&protocol_path).unwrap_or(Json::object(Vec::<(String, Json)>::new()))
    } else {
        Json::object(Vec::<(String, Json)>::new())
    };
    let authoritative = eu::load_csv_map(Path::new(&opts.authoritative_dimensions), "task");
    if let Err(error) = guard_construction_records_dir(&opts.construction_records) {
        eprintln!("refusing: {error}");
        return 2;
    }
    let (construction_records, mut construction_problems) =
        construction::load_construction_records(ctx, &opts.construction_records);
    let mut event_tasks: BTreeSet<String> = BTreeSet::new();
    for ((task, _artifact), state) in &lifecycle_states {
        if state == "superseded" {
            event_tasks.insert(task.clone());
        }
    }
    let accepted_tasks: Vec<String> = accepted
        .iter()
        .map(|row| row.get("task").cloned().unwrap_or_default())
        .collect();
    let accepted_set: BTreeSet<String> = accepted_tasks.iter().cloned().collect();
    if accepted_set.len() != accepted_tasks.len() {
        eprintln!("refusing: duplicate accepted task");
        return 1;
    }
    if event_tasks.intersection(&accepted_set).next().is_some() {
        eprintln!("refusing: a superseded task is also marked accepted");
        return 1;
    }
    let ok_rows = official_ok_rows(ctx);
    let emitters = emitter_cache_for(ctx, &accepted_set);
    let source_identity = metrics::emitter_source_identity(ctx);
    let mut bound_dir = opts.bound_observations.clone();
    if bound_dir.is_none() && opts.update_task.is_some() {
        bound_dir = Some(observations_path(ctx).to_string_lossy().to_string());
    }
    let (bound_observations, mut bound_unavailable) =
        bound::load_bound_observations(ctx, bound_dir.as_deref());
    let mut bound_used = 0i64;
    let mut bound_superseded = 0i64;
    let mut out_rows: Vec<Vec<String>> = Vec::new();
    let mut key_records: Vec<Json> = Vec::new();
    let mut key_observations: Vec<Json> = Vec::new();
    let mut counts: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
    for name in metrics::DIMENSIONS {
        let mut map = BTreeMap::new();
        for status in ["yes", "no", "unknown"] {
            map.insert(status.to_string(), 0i64);
        }
        counts.insert((*name).to_string(), map);
    }
    let mut key_available = 0i64;
    let mut key_unavailable = 0i64;
    let mut emitted_rows: BTreeSet<String> = BTreeSet::new();
    let mut policy_rows = 0i64;
    let mut policy_regressions = 0i64;
    let mut promotion_problems: Vec<String> = Vec::new();
    for row in &accepted {
        let task = row.get("task").cloned().unwrap_or_default();
        if emission.contains_key(&task) {
            emitted_rows.insert(task.clone());
        }
        let historically = if ok_rows.contains(&task) { "yes" } else { "no" };
        let hist_reason = if historically == "yes" {
            String::new()
        } else {
            "no-OK-row-in-frozen-verdict-receipts".to_string()
        };
        let mut construction_entry = construction_records.get(&task).cloned();
        if let Some(entry) = &construction_entry {
            let binding_problem = construction::construction_record_binding_problem(
                entry,
                &artifact_bindings,
                &expected,
            );
            if !binding_problem.is_empty() {
                construction_problems.push((entry.path.clone(), binding_problem));
                construction_entry = None;
            }
        }
        let (reproducible, repro_reason) = metrics::current_emission_dimension(
            ctx,
            &task,
            audit.get(&task),
            &emission,
            &emitters,
            construction_entry.as_ref(),
            Some(&source_identity),
        );
        let (certificate_sha, certificate_reason) =
            metrics::certificate_evidence(audit.get(&task), emission.get(&task));
        let (dependency, dep_reason) = metrics::dependency_dimension(&task, &replay);
        let (artifact, artifact_reason) = metrics::artifact_binding(ctx, &task, &artifact_bindings);
        let coverage_row_json = Json::Obj(
            row.iter()
                .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                .collect(),
        );
        let (independent, indep_reason) = withholding::independence_dimension(
            ctx,
            &task,
            &coverage_row_json,
            &protocol,
            &protocol_path,
            construction_entry.as_ref(),
        );
        let (statement, statement_reason) = metrics::statement_dimension(&task, &expected);
        let revoked_bool = event_tasks.contains(&task);
        let revoked = if revoked_bool { "yes" } else { "no" };
        let revoked_reason = if revoked_bool {
            "replayed-lifecycle-state=superseded".to_string()
        } else {
            String::new()
        };
        let replay_row = replay.get(&task);
        let row_status = row.get("status").map(String::as_str).unwrap_or("");
        let proof_ok = row_status == "official_accepted"
            && replay_row
                .and_then(|r| r.get("status"))
                .and_then(Json::as_str)
                == Some("PASS");
        let valid_proof = if proof_ok { "yes" } else { "no" };
        let proof_reason = if proof_ok {
            String::new()
        } else if row_status != "official_accepted" {
            "not-official_accepted".to_string()
        } else if replay_row.is_none() {
            "no-dependency-closed-replay-row".to_string()
        } else {
            let value = replay_row
                .and_then(|r| r.get("status"))
                .cloned()
                .unwrap_or(Json::Null);
            format!("replay-status={}", eu::py_repr_value(&value))
        };
        let historical_conjuncts = vec![
            ("valid_proof", valid_proof),
            ("artifact_bound", artifact.as_str()),
            ("statement_bound", statement.as_str()),
            ("dependencies_valid", dependency.as_str()),
            ("not_revoked", if revoked_bool { "no" } else { "yes" }),
        ];
        let historical_admissible = metrics::and3(&historical_conjuncts);
        let mut conjuncts = historical_conjuncts.clone();
        if construction_entry.is_some() {
            conjuncts.push((
                "construction_record_bound",
                if bound_observations.contains_key(&task) {
                    "yes"
                } else {
                    "no"
                },
            ));
        }
        let admissible = metrics::and3(&conjuncts);
        let mut admissible_reason = String::new();
        if admissible != "yes" {
            let parts: Vec<String> = conjuncts
                .iter()
                .filter(|(_, value)| *value != "yes")
                .map(|(name, value)| format!("{name}={value}"))
                .collect();
            admissible_reason = parts.join(";");
            if let Some(entry) = &construction_entry {
                if !bound_observations.contains_key(&task) {
                    admissible_reason.push_str(&format!(
                        ";construction-record-not-bound-by-observation:{}",
                        entry.path
                    ));
                }
            }
        }
        let (mut components, mut component_reasons) = metrics::evidence_components(
            ctx,
            &task,
            &artifact_bindings,
            &artifact,
            &expected,
            &statement,
            audit.get(&task),
            &reproducible,
            certificate_sha.as_deref(),
            &certificate_reason,
            &replay,
            &dependency,
            &replay_digest,
            identities
                .get("target_manifest_sha256")
                .map(String::as_str)
                .unwrap_or(""),
            &ctx.root,
        );
        let bound_value = bound_observations.get(&task).cloned();
        let mut certificate_superseded = false;
        if let Some(bound_entry) = &bound_value {
            let bound_components = bound_entry
                .get("components")
                .cloned()
                .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
            let shared = [
                "artifact",
                "statement",
                "certificate",
                "semantics",
                "dependencies",
                "target_manifest",
            ];
            let mut mismatch: Vec<&str> = Vec::new();
            for name in shared {
                if name == "certificate" {
                    continue;
                }
                let left = opt_json(&bound_components, name);
                let right = opt_json(&components, name);
                if left != right {
                    mismatch.push(name);
                }
            }
            let bound_certificate = opt_json(&bound_components, "certificate").cloned();
            let current_certificate = opt_json(&components, "certificate").cloned();
            if bound_certificate != current_certificate {
                let record = bound_entry.get("record").cloned().unwrap_or(Json::Null);
                if bound::current_artifact_supersession(
                    &record,
                    &task,
                    &components,
                    &emission,
                    audit.get(&task),
                ) {
                    set_obj(
                        &mut components,
                        "certificate",
                        bound_certificate.clone().unwrap_or(Json::Null),
                    );
                    set_obj(
                        &mut component_reasons,
                        "certificate",
                        Json::Str(
                            "current-artifact-certificate-supersedes-unreproduced-audit".into(),
                        ),
                    );
                    certificate_superseded = true;
                    bound_superseded += 1;
                } else {
                    mismatch.push("certificate");
                }
            }
            if !mismatch.is_empty() {
                bound_unavailable.push((
                    task.clone(),
                    format!("components-disagree:{}", mismatch.join(",")),
                ));
            } else {
                for name in ["engine", "kernel", "configuration"] {
                    set_obj(
                        &mut components,
                        name,
                        bound_components.get(name).cloned().unwrap_or(Json::Null),
                    );
                    set_obj(&mut component_reasons, name, Json::Str(String::new()));
                }
                for name in ["observation_sha256", "transcript_sha256", "verdict"] {
                    set_obj(
                        &mut components,
                        name,
                        bound_components.get(name).cloned().unwrap_or(Json::Null),
                    );
                    set_obj(&mut component_reasons, name, Json::Str(String::new()));
                }
                bound_used += 1;
            }
        }
        let (proof_key, mut key_reason) =
            metrics::compute_evidence_key(&components, Some(&component_reasons));
        if certificate_superseded && eu::is_hex64(Some(&proof_key)) {
            key_reason = format!(
                "certificate-superseded-by-current-artifact-observation:{}",
                components
                    .get("certificate")
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default()
            );
        }
        set_obj(
            &mut components,
            "proof_key",
            if eu::is_hex64(Some(&proof_key)) {
                Json::Str(proof_key.clone())
            } else {
                Json::Null
            },
        );
        let (construction_key, construction_key_reason) =
            metrics::compute_construction_key(&components, Some(&component_reasons));
        set_obj(
            &mut components,
            "construction_key",
            if eu::is_hex64(Some(&construction_key)) {
                Json::Str(construction_key.clone())
            } else {
                Json::Null
            },
        );
        let (observation_key, observation_key_reason) =
            metrics::compute_observation_key(&components, Some(&component_reasons));
        let mut key_observation = Json::object([
            ("task", Json::Str(task.clone())),
            ("evidence_key", Json::Str(proof_key.clone())),
        ]);
        for name in metrics::PROOF_KEY_COMPONENTS {
            set_obj(
                &mut key_observation,
                name,
                components.get(name).cloned().unwrap_or(Json::Null),
            );
        }
        key_observations.push(key_observation);
        let values: BTreeMap<String, String> = [
            ("historically_accepted", historically.to_string()),
            ("valid_proof", valid_proof.to_string()),
            ("currently_reproducible", reproducible.clone()),
            ("dependency_closed", dependency.clone()),
            ("artifact_bound", artifact.clone()),
            ("independently_constructed", independent.clone()),
            ("statement_bound", statement.clone()),
            ("revoked", revoked.to_string()),
            ("currently_admissible", admissible.clone()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let reasons: BTreeMap<String, String> = [
            ("historically_accepted", hist_reason),
            ("valid_proof", proof_reason),
            ("currently_reproducible", repro_reason.clone()),
            ("dependency_closed", dep_reason),
            ("artifact_bound", artifact_reason),
            ("independently_constructed", indep_reason),
            ("statement_bound", statement_reason),
            ("revoked", revoked_reason),
            ("currently_admissible", admissible_reason),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        for name in metrics::DIMENSIONS {
            let value = values.get(*name).map(String::as_str).unwrap_or("");
            if !matches!(value, "yes" | "no" | "unknown") {
                eprintln!("refusing: {task} {name}={}", gov_util::py_repr(value));
                return 1;
            }
            if let Some(map) = counts.get_mut(*name) {
                *map.entry(value.to_string()).or_insert(0) += 1;
            }
        }
        let mut evidence_by_dimension: BTreeMap<String, Json> = BTreeMap::new();
        if let Some(observation_record) = bound_observations.get(&task) {
            evidence_by_dimension.insert(
                "currently_admissible".to_string(),
                Json::object([
                    ("kind", Json::Str("observation-record".into())),
                    (
                        "path",
                        Json::Str(
                            observation_record
                                .get("path")
                                .map(eu::json_or_empty_str)
                                .unwrap_or_default(),
                        ),
                    ),
                    (
                        "sha256",
                        Json::Str(
                            observation_record
                                .get("sha256")
                                .map(eu::json_or_empty_str)
                                .unwrap_or_default(),
                        ),
                    ),
                ]),
            );
        }
        if let Some(emission_row) = emission.get(&task) {
            let emitted = emission_row
                .get("emitted_sha256")
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let audited = emission_row
                .get("audit_sha256")
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            if emission_row
                .get("matches")
                .map(|s| s.trim().to_ascii_lowercase())
                .as_deref()
                == Some("yes")
                && eu::is_hex64(Some(&emitted))
                && emitted == audited
            {
                let current_emission = current_emission_path(ctx);
                evidence_by_dimension.insert(
                    "currently_reproducible".to_string(),
                    Json::object([
                        ("kind", Json::Str("emission-record".into())),
                        (
                            "path",
                            Json::Str(eu::repo_relative(&ctx.root, &current_emission)),
                        ),
                        (
                            "sha256",
                            Json::Str(eu::file_sha256(&current_emission).unwrap_or_default()),
                        ),
                    ]),
                );
            }
        }
        if let Some(entry) = &construction_entry {
            evidence_by_dimension.insert(
                "independently_constructed".to_string(),
                Json::object([
                    ("kind", Json::Str("construction-record".into())),
                    ("path", Json::Str(entry.path.clone())),
                    ("sha256", Json::Str(entry.sha256.clone())),
                ]),
            );
        }
        let policy_differences = policy::policy_differences_for_row(
            &values,
            &reasons,
            authoritative.get(&task),
            &evidence_by_dimension,
        );
        for entry in &policy_differences {
            let dimension = entry.get_str("dimension").unwrap_or("");
            let (valid, why) = policy::validate_policy_transition(
                ctx,
                &task,
                dimension,
                entry.get_str("committed").unwrap_or(""),
                entry.get_str("regenerated").unwrap_or(""),
                entry,
            );
            if !valid {
                promotion_problems.push(format!(
                    "{task}:{dimension}:{}->{}:{why}",
                    entry.get_str("committed").unwrap_or(""),
                    entry.get_str("regenerated").unwrap_or("")
                ));
            }
        }
        if !policy_differences.is_empty() {
            policy_rows += 1;
            policy_regressions += policy_differences
                .iter()
                .filter(|entry| eu::py_truthy(entry.get("regression")))
                .count() as i64;
        }
        let historical_evidence = vec![
            Json::object([
                ("kind", Json::Str("official-eval".into())),
                ("verdict", Json::Str(historically.to_string())),
            ]),
            Json::object([
                ("kind", Json::Str("dependency-replay".into())),
                ("verdict", Json::Str(dependency.clone())),
            ]),
            Json::object([
                ("kind", Json::Str("artifact-binding".into())),
                ("verdict", Json::Str(artifact.clone())),
            ]),
            Json::object([
                ("kind", Json::Str("expected-statement".into())),
                ("verdict", Json::Str(statement.clone())),
            ]),
            Json::object([
                ("kind", Json::Str("lifecycle-replay".into())),
                (
                    "verdict",
                    Json::Str(if revoked_bool {
                        "revoked".into()
                    } else {
                        "not-revoked".into()
                    }),
                ),
            ]),
        ];
        let mut strict_evidence = historical_evidence.clone();
        if let Some(entry) = &construction_entry {
            strict_evidence.push(Json::object([
                ("kind", Json::Str("construction-record".into())),
                ("path", Json::Str(entry.path.clone())),
                ("sha256", Json::Str(entry.sha256.clone())),
            ]));
        }
        if let Some(observation_record) = bound_observations.get(&task) {
            strict_evidence.push(Json::object([
                ("kind", Json::Str("bound-observation".into())),
                (
                    "path",
                    Json::Str(
                        observation_record
                            .get("path")
                            .map(eu::json_or_empty_str)
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "sha256",
                    Json::Str(
                        observation_record
                            .get("sha256")
                            .map(eu::json_or_empty_str)
                            .unwrap_or_default(),
                    ),
                ),
            ]));
        }
        let assessments = Json::object([
            (
                "historical",
                Json::object([
                    ("subject", Json::Str(task.clone())),
                    ("policy", Json::Str("historical".into())),
                    ("verdict", Json::Str(historical_admissible)),
                    ("evidence", Json::Arr(historical_evidence)),
                ]),
            ),
            (
                "strict",
                Json::object([
                    ("subject", Json::Str(task.clone())),
                    ("policy", Json::Str("strict".into())),
                    ("verdict", Json::Str(admissible.clone())),
                    ("evidence", Json::Arr(strict_evidence)),
                ]),
            ),
        ]);
        let engine_freeze_value = bound_value
            .as_ref()
            .and_then(|b| b.get("engine_freeze_match"))
            .and_then(|f| f.get_str("value"))
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown")
            .to_string();
        let mut out_row = vec![task.clone(), proof_key.clone(), key_reason.clone()];
        for name in metrics::DIMENSIONS {
            out_row.push(values.get(*name).cloned().unwrap_or_default());
        }
        for name in metrics::DIMENSIONS {
            out_row.push(reasons.get(*name).cloned().unwrap_or_default());
        }
        out_row.push(metrics::dimension_policy("independently_constructed").to_string());
        out_row.push(metrics::dimension_policy("currently_admissible").to_string());
        out_row.push(metrics::dimension_policy("currently_reproducible").to_string());
        out_row.push(if policy_differences.is_empty() {
            String::new()
        } else {
            json::encode_canonical(&Json::Arr(policy_differences.clone()))
        });
        out_row.push(json::encode_canonical(&assessments));
        out_row.push(engine_freeze_value);
        out_rows.push(out_row);
        if eu::is_hex64(Some(&proof_key)) {
            key_available += 1;
        } else {
            key_unavailable += 1;
        }
        let supersedes = bound_value
            .as_ref()
            .and_then(|b| b.get("record"))
            .and_then(|r| r.get("certificate_supersedes"))
            .cloned()
            .unwrap_or(Json::Null);
        key_records.push(Json::object([
            ("task", Json::Str(task.clone())),
            ("components", components.clone()),
            ("proof_key", Json::Str(proof_key.clone())),
            ("proof_reason", Json::Str(key_reason)),
            ("construction_key", Json::Str(construction_key)),
            (
                "construction_key_reason",
                Json::Str(construction_key_reason),
            ),
            ("observation_key", Json::Str(observation_key)),
            ("observation_key_reason", Json::Str(observation_key_reason)),
            ("certificate_superseded", Json::Bool(certificate_superseded)),
            ("supersedes", supersedes),
            (
                "observation_path",
                bound_value
                    .as_ref()
                    .and_then(|b| b.get("path"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "observation_sha256",
                bound_value
                    .as_ref()
                    .and_then(|b| b.get("sha256"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            ("reproducible", Json::Str(reproducible)),
            ("reproducible_reason", Json::Str(repro_reason)),
        ]));
    }
    if !promotion_problems.is_empty() {
        eprintln!("refusing: a negative->positive promotion cites no valid evidence:");
        for problem in promotion_problems.iter().take(20) {
            eprintln!("  refuse {problem}");
        }
        return 1;
    }
    key_records.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    let observation_keys_for_collection: Vec<String> = key_records
        .iter()
        .map(|record| {
            record
                .get_str("observation_key")
                .unwrap_or("unknown")
                .to_string()
        })
        .collect();
    let (collection_key, collection_reason) =
        metrics::collection_identity(&observation_keys_for_collection);
    let mut key_rows: Vec<Vec<String>> = Vec::new();
    for record in &key_records {
        let components = record
            .get("components")
            .cloned()
            .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
        let mut row = vec![record.get_str("task").unwrap_or("").to_string()];
        for name in metrics::CENSUS_COMPONENTS {
            let value = components
                .get(name)
                .map(eu::json_or_empty_str)
                .unwrap_or_default();
            row.push(if value.is_empty() {
                "unknown".to_string()
            } else {
                value
            });
        }
        let proof_key = record.get_str("proof_key").unwrap_or("unknown").to_string();
        let construction_key = record
            .get_str("construction_key")
            .unwrap_or("unknown")
            .to_string();
        let observation_key = record
            .get_str("observation_key")
            .unwrap_or("unknown")
            .to_string();
        row.push(proof_key.clone());
        row.push(construction_key);
        row.push(observation_key);
        row.push(collection_key.clone());
        row.push(proof_key);
        row.push(record.get_str("proof_reason").unwrap_or("").to_string());
        row.push(
            record
                .get_str("construction_key_reason")
                .unwrap_or("")
                .to_string(),
        );
        row.push(
            record
                .get_str("observation_key_reason")
                .unwrap_or("")
                .to_string(),
        );
        key_rows.push(row);
    }
    let observation_available = key_records
        .iter()
        .filter(|record| {
            record
                .get_str("observation_key")
                .map(|value| eu::is_hex64(Some(value)))
                .unwrap_or(false)
        })
        .count() as i64;
    let header: Vec<String> = {
        let mut header = vec![
            "task".to_string(),
            "evidence_key".to_string(),
            "evidence_key_reason".to_string(),
        ];
        for name in metrics::DIMENSIONS {
            header.push((*name).to_string());
        }
        for name in metrics::DIMENSIONS {
            header.push(format!("{name}_reason"));
        }
        for name in [
            "construction_policy",
            "admission_policy",
            "reproducibility_policy",
            "policy_differences",
            "assessments",
            "engine_freeze_match",
        ] {
            header.push(name.to_string());
        }
        header
    };
    if let Some(target) = &opts.update_task {
        if out_rows.is_empty() || key_records.is_empty() {
            eprintln!("refusing: the fold produced no row for {target}");
            return 1;
        }
        if out_rows.len() != 1 {
            eprintln!(
                "refusing: the fold produced {} rows for {target}; a targeted update writes exactly one",
                out_rows.len()
            );
            return 1;
        }
        return apply_update_task(ctx, opts, target, &header, &out_rows[0], &key_records[0]);
    }
    let mut out_all = Vec::with_capacity(out_rows.len() + 1);
    out_all.push(header.clone());
    out_all.extend(out_rows.iter().cloned());
    if let Err(error) = eu::atomic_write_text(Path::new(&opts.out), &eu::write_csv_crlf(&out_all)) {
        eprintln!("refusing: cannot write {}: {error}", opts.out);
        return 2;
    }
    let key_header: Vec<String> = {
        let mut header = vec!["task".to_string()];
        for name in metrics::CENSUS_COMPONENTS {
            header.push((*name).to_string());
        }
        for name in [
            "proof_key",
            "construction_key",
            "observation_key",
            "collection_key",
            "evidence_key",
            "evidence_key_reason",
            "construction_key_reason",
            "observation_key_reason",
        ] {
            header.push(name.to_string());
        }
        header
    };
    let mut key_all = Vec::with_capacity(key_rows.len() + 1);
    key_all.push(key_header.clone());
    key_all.extend(key_rows.iter().cloned());
    if let Err(error) = eu::atomic_write_text(
        Path::new(&opts.evidence_keys_out),
        &eu::write_csv_crlf(&key_all),
    ) {
        eprintln!("refusing: cannot write {}: {error}", opts.evidence_keys_out);
        return 2;
    }
    let (admitted, refusals) = metrics::check_consistency(&key_observations);
    let mut binding_counts: BTreeMap<String, i64> = BTreeMap::new();
    for name in metrics::CENSUS_COMPONENTS {
        binding_counts.insert((*name).to_string(), 0);
    }
    for key_row in &key_rows {
        for (index, name) in metrics::CENSUS_COMPONENTS.iter().enumerate() {
            if key_row
                .get(1 + index)
                .map(|value| eu::is_hex64(Some(value)))
                .unwrap_or(false)
            {
                *binding_counts.entry((*name).to_string()).or_insert(0) += 1;
            }
        }
    }
    let total = key_rows.len() as i64;
    let census_pairs = [
        ("statement", "statement"),
        ("executable", "artifact"),
        ("certificate", "certificate"),
        ("semantics", "semantics"),
        ("dependencies", "dependencies"),
        ("target_manifest", "target_manifest"),
        ("kernel", "kernel"),
        ("engine", "engine"),
        ("configuration", "configuration"),
        ("ledger", "ledger"),
        ("observation", "observation_sha256"),
        ("transcript", "transcript_sha256"),
        ("verdict", "verdict"),
    ];
    let construction_available = key_records
        .iter()
        .filter(|record| {
            record
                .get_str("construction_key")
                .map(|value| eu::is_hex64(Some(value)))
                .unwrap_or(false)
        })
        .count() as i64;
    let statement_unknown: Vec<String> = key_records
        .iter()
        .filter(|record| {
            record
                .get("components")
                .and_then(|c| c.get("statement"))
                .and_then(Json::as_str)
                .map(|value| !eu::is_hex64(Some(value)))
                .unwrap_or(true)
        })
        .filter_map(|record| record.get_str("task").map(|t| t.to_string()))
        .collect();
    let certificate_unknown: Vec<String> = key_records
        .iter()
        .filter(|record| {
            record
                .get("components")
                .and_then(|c| c.get("certificate"))
                .and_then(Json::as_str)
                .map(|value| !eu::is_hex64(Some(value)))
                .unwrap_or(true)
        })
        .filter_map(|record| record.get_str("task").map(|t| t.to_string()))
        .collect();
    let transplanted: BTreeSet<String> = accepted
        .iter()
        .filter(|row| {
            row.get("construction")
                .map(|s| s.trim().starts_with("transplanted:"))
                .unwrap_or(false)
        })
        .filter_map(|row| row.get("task").cloned())
        .collect();
    println!("wrote {}", opts.out);
    println!("wrote {}", opts.evidence_keys_out);
    println!("rows {}", out_rows.len());
    let benchmark_set: BTreeSet<String> = accepted
        .iter()
        .filter_map(|row| row.get("task").cloned())
        .collect();
    let denominator = metrics::observation_denominator(
        &observations_path(ctx).to_string_lossy(),
        Some(&benchmark_set),
    );
    println!(
        "observation_denominator {}",
        metrics::denominator_line(denominator.as_ref())
    );
    println!("current_emission_rows {}", emitted_rows.len());
    println!("policy_differences {policy_rows} rows {policy_regressions} negative-preservation");
    println!(
        "construction_records {} invalid {}",
        construction_records.len(),
        construction_problems.len()
    );
    for (name, why) in &construction_problems {
        println!("  refuse construction-record {name}: {why}");
    }
    for name in metrics::DIMENSIONS {
        let c = counts.get(*name).cloned().unwrap_or_default();
        println!(
            "{name}: yes={} no={} unknown={}",
            c.get("yes").copied().unwrap_or(0),
            c.get("no").copied().unwrap_or(0),
            c.get("unknown").copied().unwrap_or(0)
        );
    }
    println!("evidence_key: available={key_available} unavailable={key_unavailable}");
    println!("proof_key: available={key_available} unavailable={key_unavailable}");
    println!(
        "construction_key: available={construction_available} unavailable={}",
        key_records.len() as i64 - construction_available
    );
    println!(
        "observation_key: available={observation_available} unavailable={}",
        key_records.len() as i64 - observation_available
    );
    println!(
        "collection_key: {collection_key} reason={} n={} type=ordered-log",
        if collection_reason.is_empty() {
            "-"
        } else {
            &collection_reason
        },
        key_records.len()
    );
    println!(
        "evidence_key_admitted {} refused {}",
        admitted.len(),
        refusals.len()
    );
    println!(
        "inventory_policy {}",
        if inventory_policy_declared(opts.inventory_policy.as_deref()) {
            opts.inventory_policy.as_deref().unwrap_or("")
        } else {
            "undeclared"
        }
    );
    println!(
        "statement_unknown {}: {}",
        statement_unknown.len(),
        if statement_unknown.is_empty() {
            "-".to_string()
        } else {
            statement_unknown.join(",")
        }
    );
    let cert_set: BTreeSet<String> = certificate_unknown.iter().cloned().collect();
    println!(
        "certificate_unavailable {} transplanted {} sets_equal={} subset_of_transplanted={}",
        certificate_unknown.len(),
        transplanted.len(),
        if cert_set == transplanted {
            "True"
        } else {
            "False"
        },
        if cert_set.is_subset(&transplanted) {
            "True"
        } else {
            "False"
        }
    );
    println!(
        "bound_observations: used={bound_used} unavailable={} current_artifact_superseded={bound_superseded}",
        bound_unavailable.len()
    );
    for (task, reason) in bound_unavailable.iter().take(20) {
        eprintln!("  bound-observation unavailable {task}: {reason}");
    }
    println!("freeze_authenticity: {freeze_authenticity}");
    for (kind, artifact, status, reason) in &freeze_artifacts {
        if status != "yes" {
            let display = artifact.clone().unwrap_or_else(|| "None".to_string());
            eprintln!("  freeze {kind} {display}: {status} {reason}");
        }
    }
    let bindings_line: Vec<String> = census_pairs
        .iter()
        .map(|(label, component)| {
            format!(
                "{label}={}/{}",
                binding_counts.get(*component).copied().unwrap_or(0),
                total
            )
        })
        .collect();
    println!("bindings: {}", bindings_line.join(" "));
    0
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut ctx = eu::EvidenceContext::default_root();
    let opts = match parse_args(&ctx, argv) {
        Ok(opts) => opts,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    ctx.frozen = PathBuf::from(&opts.frozen);
    ctx.expected_statements = PathBuf::from(&opts.expected_statements);
    ctx.semantics_root = PathBuf::from(&opts.semantics_root);
    if opts.self_test {
        return crate::tools::evidence_selftest::self_test(&ctx);
    }
    if let Some(path) = &opts.check_admission {
        return check_admission(&ctx, path);
    }
    if let Some(path) = &opts.admit_strict {
        return check_admission_strict(&ctx, path);
    }
    if let Some(directory) = &opts.recompute_records {
        return bound::recompute_records(&ctx, directory);
    }
    if let Some(path) = &opts.check_emission {
        return check_emission(&ctx, path);
    }
    if let Some(path) = &opts.refresh_emission {
        return refresh_emission(&ctx, path, &opts.construction_records);
    }
    if let Some(path) = &opts.check_withholding {
        return withholding::check_withholding(&ctx, path);
    }
    if let Some(path) = &opts.verify_authenticity {
        return check_authenticity(
            &ctx,
            path,
            opts.inventory_policy.as_deref(),
            opts.require_inventory_policy,
        );
    }
    if let Some(path) = &opts.admit_observation {
        return bound::check_bound_observation(&ctx, path);
    }
    if let Some(path) = &opts.check_dimensions {
        return policy::check_dimension_preservation(&ctx, &opts.authoritative_dimensions, path);
    }
    if let Some(path) = &opts.check_construction_record {
        let protocol_path = withholding_protocol_path(&ctx);
        return construction::check_construction_record(&ctx, path, &protocol_path);
    }
    if let Some((bundle_dir, manifest_path)) = &opts.check_bundle {
        return bundle::check_bundle(&ctx, bundle_dir, manifest_path);
    }
    if let Some(path) = &opts.recompute_construction_record {
        let Some(verdict) = &opts.verdict else {
            eprintln!("refusing: --recompute-construction-record requires --verdict FILE");
            return 2;
        };
        let Some(answer) = &opts.answer else {
            eprintln!("refusing: --recompute-construction-record requires --answer FILE");
            return 2;
        };
        let retire = if let Some(retire_path) = &opts.retire_evidence {
            let (Some(replacement), Some(reason)) = (&opts.replacement, &opts.reason) else {
                eprintln!(
                    "refusing: --retire-evidence requires --replacement PATH and --reason TEXT"
                );
                return 2;
            };
            Some((retire_path.as_str(), replacement.as_str(), reason.as_str()))
        } else {
            None
        };
        let attach = opts
            .attach_evidence
            .as_ref()
            .map(|(dir, manifest)| (dir.as_str(), manifest.as_str()));
        return recompute::recompute_construction_record(
            &ctx,
            path,
            verdict,
            answer,
            opts.classification.as_deref(),
            opts.evidence_dimensions_out.as_deref(),
            opts.hand_choices_out.as_deref(),
            attach,
            retire,
        );
    }
    if let Some(path) = &opts.replay_events {
        return lifecycle::check_lifecycle(&ctx, path, Path::new(&opts.artifacts));
    }
    run_main(&ctx, &opts)
}
