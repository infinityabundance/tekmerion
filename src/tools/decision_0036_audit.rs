//! Decision 0036 compliance audit ledger checker (T11.136.14).
//! **Not on the verdict path.**
//!
//! Every module added under `src/tools/` by the T11.118–T11.128 commits must
//! appear in the ledger with a non-empty purpose, status, and either checked
//! production/shared-path wiring evidence or an exact blocker plus integration
//! plan. The checker validates the files on disk and, with `--git-check`,
//! re-derives the added-module universe from the recorded commits so an
//! unlisted relevant module fails closed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::json::{self, Json};

pub const SCHEMA: &str = "tekmerion.decision-0036-module-audit/1";
pub const TASK: &str = "T11.136.14";
pub const DEFAULT_JSON_REL: &str = "research/decision-0036-module-audit.json";
pub const DEFAULT_MD_REL: &str = "research/decision-0036-module-audit.md";
pub const DECISION_REL: &str = "research/decisions/0036-no-new-standalone-prototype-until-wired.md";
pub const VALID_STATUSES: [&str; 4] = [
    "wired_production_path",
    "wired_shared_path",
    "prototype_awaiting_integration",
    "diagnostic_tool",
];
pub const AUDITED_TASKS: [&str; 11] = [
    "T11.118", "T11.119", "T11.120", "T11.121", "T11.122", "T11.123", "T11.124", "T11.125",
    "T11.126", "T11.127", "T11.128",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSummary {
    pub total: usize,
    pub counts: BTreeMap<String, usize>,
}

impl AuditSummary {
    pub fn to_json(&self) -> Json {
        let mut map: BTreeMap<String, Json> = BTreeMap::new();
        map.insert("total".to_string(), Json::UInt(self.total as u64));
        for status in VALID_STATUSES {
            map.insert(
                status.to_string(),
                Json::UInt(*self.counts.get(status).unwrap_or(&0) as u64),
            );
        }
        Json::Obj(map)
    }

    pub fn line(&self) -> String {
        format!(
            "decision_0036_audit: OK modules={} wired_production={} wired_shared={} prototypes={} diagnostic={}",
            self.total,
            self.counts.get("wired_production_path").copied().unwrap_or(0),
            self.counts.get("wired_shared_path").copied().unwrap_or(0),
            self.counts
                .get("prototype_awaiting_integration")
                .copied()
                .unwrap_or(0),
            self.counts.get("diagnostic_tool").copied().unwrap_or(0),
        )
    }
}

fn require_obj<'a>(value: &'a Json, ctx: &str) -> Result<&'a BTreeMap<String, Json>, String> {
    value
        .as_obj()
        .ok_or_else(|| format!("{ctx}: expected object"))
}

fn require_str<'a>(
    obj: &'a BTreeMap<String, Json>,
    key: &str,
    ctx: &str,
) -> Result<&'a str, String> {
    obj.get(key)
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("{ctx}: missing or empty string field {key}"))
}

fn require_array<'a>(
    obj: &'a BTreeMap<String, Json>,
    key: &str,
    ctx: &str,
) -> Result<&'a [Json], String> {
    obj.get(key)
        .and_then(Json::as_array)
        .ok_or_else(|| format!("{ctx}: missing array field {key}"))
}

fn is_hex_commit(text: &str) -> bool {
    text.len() == 40
        && text
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

struct LedgerModel {
    commits: BTreeMap<String, String>,
    modules: Vec<ModuleModel>,
    summary: AuditSummary,
}

struct ModuleModel {
    path: String,
    task: String,
    introduced_by_commit: String,
    purpose: String,
    status: String,
    wiring_evidence: Vec<(String, String)>,
    blocker: String,
    integration_plan: String,
}

fn parse_and_validate(root: &Path, doc: &Json) -> Result<LedgerModel, String> {
    let obj = require_obj(doc, "$")?;
    match obj.get("schema").and_then(Json::as_str) {
        Some(SCHEMA) => {}
        other => return Err(format!("schema must be {SCHEMA:?}, got {other:?}")),
    }
    if require_str(obj, "task", "$")? != TASK {
        return Err(format!("task must be {TASK:?}"));
    }
    let decision = require_str(obj, "decision", "$")?;
    if decision != DECISION_REL {
        return Err(format!(
            "decision must be {DECISION_REL:?}, got {decision:?}"
        ));
    }
    if !root.join(DECISION_REL).is_file() {
        return Err(format!("decision record is missing: {DECISION_REL}"));
    }
    let _scope = require_str(obj, "scope", "$")?;
    let tasks = require_array(obj, "audited_tasks", "$")?;
    let task_set: BTreeSet<&str> = tasks.iter().filter_map(Json::as_str).collect();
    for required in AUDITED_TASKS {
        if !task_set.contains(required) {
            return Err(format!("audited_tasks is missing {required}"));
        }
    }
    let status_defs = require_obj(
        obj.get("status_definitions")
            .ok_or_else(|| "$: missing status_definitions".to_string())?,
        "$.status_definitions",
    )?;
    for status in VALID_STATUSES {
        let text = require_str(status_defs, status, "$.status_definitions")?;
        if text.is_empty() {
            return Err(format!("status definition {status} is empty"));
        }
    }
    let commit_values = require_array(obj, "audited_commits", "$")?;
    if commit_values.is_empty() {
        return Err("audited_commits must not be empty".to_string());
    }
    let mut commits: BTreeMap<String, String> = BTreeMap::new();
    for (index, item) in commit_values.iter().enumerate() {
        let ctx = format!("$.audited_commits[{index}]");
        let entry = require_obj(item, &ctx)?;
        let commit = require_str(entry, "commit", &ctx)?;
        if !is_hex_commit(commit) {
            return Err(format!("{ctx}: commit must be 40 lowercase hex characters"));
        }
        let task = require_str(entry, "task", &ctx)?;
        if commits
            .insert(commit.to_string(), task.to_string())
            .is_some()
        {
            return Err(format!("duplicate audited commit {commit}"));
        }
    }
    let module_values = require_array(obj, "modules", "$")?;
    if module_values.is_empty() {
        return Err("modules must not be empty".to_string());
    }
    let mut modules = Vec::with_capacity(module_values.len());
    let mut seen_paths: BTreeSet<String> = BTreeSet::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (index, item) in module_values.iter().enumerate() {
        let ctx = format!("$.modules[{index}]");
        let entry = require_obj(item, &ctx)?;
        let path = require_str(entry, "path", &ctx)?.to_string();
        if !path.starts_with("src/tools/") || !path.ends_with(".rs") {
            return Err(format!(
                "{ctx}: module path must be under src/tools/ and end with .rs: {path}"
            ));
        }
        if !seen_paths.insert(path.clone()) {
            return Err(format!("duplicate module path {path}"));
        }
        let module_file = root.join(&path);
        if !module_file.is_file() {
            return Err(format!("listed module does not exist: {path}"));
        }
        let task = require_str(entry, "task", &ctx)?.to_string();
        let introduced_by_commit = require_str(entry, "introduced_by_commit", &ctx)?.to_string();
        let Some(commit_task) = commits.get(&introduced_by_commit) else {
            return Err(format!(
                "{ctx}: introduced_by_commit {introduced_by_commit} is not in audited_commits"
            ));
        };
        if !(task == *commit_task
            || (task.starts_with(commit_task.as_str())
                && task.as_bytes().get(commit_task.len()) == Some(&b'.')))
        {
            return Err(format!(
                "{ctx}: module task {task} does not belong to commit task {commit_task}"
            ));
        }
        let purpose = require_str(entry, "purpose", &ctx)?.to_string();
        let status = require_str(entry, "status", &ctx)?.to_string();
        if !VALID_STATUSES.contains(&status.as_str()) {
            return Err(format!("{ctx}: unknown status {status:?}"));
        }
        let evidence_values = require_array(entry, "wiring_evidence", &ctx)?;
        let mut wiring_evidence = Vec::new();
        for (evidence_index, evidence) in evidence_values.iter().enumerate() {
            let ectx = format!("{ctx}.wiring_evidence[{evidence_index}]");
            let eobj = require_obj(evidence, &ectx)?;
            let evidence_path = require_str(eobj, "path", &ectx)?.to_string();
            let needle = require_str(eobj, "needle", &ectx)?.to_string();
            if !evidence_path.starts_with("src/") {
                return Err(format!("{ectx}: wiring evidence path must be under src/"));
            }
            if evidence_path == path {
                return Err(format!(
                    "{ectx}: wiring evidence must name an external caller, not the module itself"
                ));
            }
            let evidence_file = root.join(&evidence_path);
            let text = fs::read_to_string(&evidence_file).map_err(|error| {
                format!(
                    "{ectx}: cannot read wiring evidence {}: {error}",
                    evidence_path
                )
            })?;
            if !text.contains(&needle) {
                return Err(format!(
                    "{ectx}: needle {needle:?} not found in {evidence_path}"
                ));
            }
            wiring_evidence.push((evidence_path, needle));
        }
        let blocker = require_str(entry, "blocker", &ctx)?.to_string();
        let integration_plan = require_str(entry, "integration_plan", &ctx)?.to_string();
        let is_wired = status == "wired_production_path" || status == "wired_shared_path";
        if is_wired && wiring_evidence.is_empty() {
            return Err(format!(
                "{ctx}: wired status {status} requires checked wiring_evidence"
            ));
        }
        if !is_wired && !wiring_evidence.is_empty() {
            return Err(format!(
                "{ctx}: non-wired status {status} must not claim wiring_evidence"
            ));
        }
        *counts.entry(status.clone()).or_insert(0) += 1;
        modules.push(ModuleModel {
            path,
            task,
            introduced_by_commit,
            purpose,
            status,
            wiring_evidence,
            blocker,
            integration_plan,
        });
    }
    let summary = AuditSummary {
        total: modules.len(),
        counts,
    };
    let summary_obj = require_obj(
        obj.get("summary")
            .ok_or_else(|| "$: missing summary".to_string())?,
        "$.summary",
    )?;
    if summary_obj.get("total").and_then(Json::as_i64) != Some(summary.total as i64) {
        return Err(format!("$.summary.total must be {}", summary.total));
    }
    for status in VALID_STATUSES {
        let expected = *summary.counts.get(status).unwrap_or(&0) as i64;
        if summary_obj.get(status).and_then(Json::as_i64) != Some(expected) {
            return Err(format!("$.summary.{status} must be {expected}"));
        }
    }
    Ok(LedgerModel {
        commits,
        modules,
        summary,
    })
}

pub fn validate_ledger(root: &Path, doc: &Json) -> Result<AuditSummary, String> {
    parse_and_validate(root, doc).map(|model| model.summary)
}

/// Re-derive the added module universe from the recorded commits using git and
/// require an exact one-to-one attribution with the ledger.
pub fn validate_against_git(root: &Path, doc: &Json) -> Result<(), String> {
    let model = parse_and_validate(root, doc)?;
    let mut git_by_commit: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for commit in model.commits.keys() {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "show",
                "--pretty=format:",
                "--name-only",
                "--diff-filter=A",
                commit,
                "--",
                "src/tools",
            ])
            .output()
            .map_err(|error| format!("cannot run git for {commit}: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "git show failed for {commit}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut added = BTreeSet::new();
        for line in text.lines() {
            let path = line.trim();
            if path.starts_with("src/tools/") && path.ends_with(".rs") {
                added.insert(path.to_string());
            }
        }
        git_by_commit.insert(commit.clone(), added);
    }
    let ledger_paths: BTreeSet<String> = model
        .modules
        .iter()
        .map(|module| module.path.clone())
        .collect();
    let mut git_paths: BTreeSet<String> = BTreeSet::new();
    for (commit, paths) in &git_by_commit {
        let task = &model.commits[commit];
        for path in paths {
            git_paths.insert(path.clone());
            if !ledger_paths.contains(path) {
                return Err(format!(
                    "unlisted relevant module added by {task} ({commit}): {path}"
                ));
            }
            let listed = model
                .modules
                .iter()
                .find(|module| module.path == *path)
                .ok_or_else(|| format!("missing ledger entry for {path}"))?;
            if listed.introduced_by_commit != *commit {
                return Err(format!(
                    "module {path} attributed to {}, but git records it in {commit}",
                    listed.introduced_by_commit
                ));
            }
        }
    }
    for (commit, paths) in &git_by_commit {
        for path in paths {
            if !git_by_commit
                .get(commit)
                .map(|set| set.contains(path))
                .unwrap_or(false)
            {
                return Err(format!("internal git universe error for {path}"));
            }
        }
    }
    for module in &model.modules {
        if !git_paths.contains(&module.path) {
            return Err(format!(
                "listed module {} was not added by any audited commit",
                module.path
            ));
        }
        let commit_paths = git_by_commit
            .get(&module.introduced_by_commit)
            .ok_or_else(|| format!("missing commit {}", module.introduced_by_commit))?;
        if !commit_paths.contains(&module.path) {
            return Err(format!(
                "module {} is not in the added set of its recorded commit {}",
                module.path, module.introduced_by_commit
            ));
        }
    }
    Ok(())
}

fn md_cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

pub fn render_markdown(root: &Path, doc: &Json) -> Result<String, String> {
    let model = parse_and_validate(root, doc)?;
    let obj = require_obj(doc, "$")?;
    let mut out = String::new();
    out.push_str("# Decision 0036 compliance audit — T11.118–T11.128 standalone Rust modules\n\n");
    out.push_str(&format!("- schema: `{SCHEMA}`\n"));
    out.push_str(&format!("- task: `{TASK}`\n"));
    out.push_str(&format!("- decision: `{DECISION_REL}`\n"));
    out.push_str(&format!("- scope: {}\n", require_str(obj, "scope", "$")?));
    out.push_str(&format!(
        "- summary: total={} wired_production={} wired_shared={} prototype_awaiting_integration={} diagnostic_tool={}\n\n",
        model.summary.total,
        model.summary.counts.get("wired_production_path").copied().unwrap_or(0),
        model.summary.counts.get("wired_shared_path").copied().unwrap_or(0),
        model.summary.counts.get("prototype_awaiting_integration").copied().unwrap_or(0),
        model.summary.counts.get("diagnostic_tool").copied().unwrap_or(0),
    ));
    out.push_str("## Audited commits\n\n");
    out.push_str("| task | commit |\n|---|---|\n");
    for (commit, task) in &model.commits {
        out.push_str(&format!("| `{task}` | `{commit}` |\n"));
    }
    out.push_str("\n## Modules\n\n");
    out.push_str("| module | task | status | purpose | blocker | integration plan |\n|---|---|---|---|---|---|\n");
    for module in &model.modules {
        out.push_str(&format!(
            "| `{}` | `{}` | `{}` | {} | {} | {} |\n",
            md_cell(&module.path),
            md_cell(&module.task),
            md_cell(&module.status),
            md_cell(&module.purpose),
            md_cell(&module.blocker),
            md_cell(&module.integration_plan),
        ));
    }
    out.push_str("\n## Checked production/shared wiring evidence\n\n");
    let mut any = false;
    for module in &model.modules {
        if module.wiring_evidence.is_empty() {
            continue;
        }
        any = true;
        out.push_str(&format!(
            "- `{}` (`{}`): {}\n",
            module.path, module.status, module.blocker
        ));
        for (path, needle) in &module.wiring_evidence {
            out.push_str(&format!("  - evidence: `{path}` contains `{needle}`\n"));
        }
    }
    if !any {
        out.push_str("- none\n");
    }
    out.push_str("\n## Status definitions\n\n");
    let defs = require_obj(
        obj.get("status_definitions")
            .ok_or_else(|| "missing status_definitions".to_string())?,
        "$.status_definitions",
    )?;
    for status in VALID_STATUSES {
        out.push_str(&format!(
            "- `{status}`: {}\n",
            require_str(defs, status, "$.status_definitions")?
        ));
    }
    Ok(out)
}

fn load_json(path: &Path) -> Result<Json, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    json::parse(&bytes).map_err(|error| format!("{}: invalid JSON: {error}", path.display()))
}

fn usage() -> &'static str {
    "usage: decision_0036_audit --root DIR (--check | --write-md | --json) [--git-check]"
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(".");
    let mut check = false;
    let mut write_md = false;
    let mut as_json = false;
    let mut git_check = false;
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--root" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("decision_0036_audit: --root needs a directory");
                    return 2;
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--check" => {
                check = true;
                index += 1;
            }
            "--write-md" => {
                write_md = true;
                index += 1;
            }
            "--json" => {
                as_json = true;
                index += 1;
            }
            "--git-check" => {
                git_check = true;
                index += 1;
            }
            "-h" | "--help" => {
                println!("{}", usage());
                return 0;
            }
            other => {
                eprintln!("decision_0036_audit: unknown argument {other}\n{}", usage());
                return 2;
            }
        }
    }
    let modes = [check, write_md, as_json]
        .iter()
        .filter(|value| **value)
        .count();
    if modes != 1 {
        eprintln!(
            "decision_0036_audit: choose exactly one of --check, --write-md, --json\n{}",
            usage()
        );
        return 2;
    }
    let json_path = root.join(DEFAULT_JSON_REL);
    let md_path = root.join(DEFAULT_MD_REL);
    let doc = match load_json(&json_path) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("decision_0036_audit: REFUSED {error}");
            return 1;
        }
    };
    let summary = match validate_ledger(&root, &doc) {
        Ok(summary) => summary,
        Err(error) => {
            eprintln!("decision_0036_audit: REFUSED {error}");
            return 1;
        }
    };
    if git_check {
        if let Err(error) = validate_against_git(&root, &doc) {
            eprintln!("decision_0036_audit: REFUSED {error}");
            return 1;
        }
    }
    if as_json {
        println!("{}", json::encode(&summary.to_json()));
        return 0;
    }
    let markdown = match render_markdown(&root, &doc) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("decision_0036_audit: REFUSED {error}");
            return 1;
        }
    };
    if write_md {
        if let Some(parent) = md_path.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!(
                    "decision_0036_audit: cannot create {}: {error}",
                    parent.display()
                );
                return 1;
            }
        }
        if let Err(error) = fs::write(&md_path, markdown.as_bytes()) {
            eprintln!(
                "decision_0036_audit: cannot write {}: {error}",
                md_path.display()
            );
            return 1;
        }
        println!("decision_0036_audit: wrote {}", md_path.display());
        return 0;
    }
    let committed_md = match fs::read_to_string(&md_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!(
                "decision_0036_audit: cannot read {}: {error}",
                md_path.display()
            );
            return 1;
        }
    };
    if committed_md != markdown {
        eprintln!("decision_0036_audit: stale markdown {}", md_path.display());
        return 1;
    }
    println!("{}", summary.line());
    0
}
