//! Read-only coverage dashboard and analytics over the committed Axis A
//! census (T11.130.8). Uses real rows from `research/axis-a/coverage.csv` and
//! the committed summary/portfolio/frontier JSON. **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const COVERAGE_SCHEMA: &str = "tekmerion.coverage-dashboard/1";
pub const COVERAGE_CSV: &str = "research/axis-a/coverage.csv";
pub const COVERAGE_SUMMARY: &str = "research/axis-a/coverage-summary.json";
pub const CAPABILITY_PORTFOLIO: &str = "research/axis-a/capability-portfolio.json";
pub const COVERAGE_FRONTIER: &str = "research/axis-a/coverage-frontier.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverageRow {
    pub task: String,
    pub arch: String,
    pub op: String,
    pub family: String,
    pub status: String,
    pub solver: String,
    pub provenance: String,
    pub construction: String,
}

impl CoverageRow {
    pub fn field(&self, name: &str) -> &str {
        match name {
            "task" => &self.task,
            "arch" => &self.arch,
            "op" => &self.op,
            "family" => &self.family,
            "status" => &self.status,
            "solver" => &self.solver,
            "provenance" => &self.provenance,
            "construction" => &self.construction,
            _ => "",
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("task".into(), Json::Str(self.task.clone()));
        map.insert("arch".into(), Json::Str(self.arch.clone()));
        map.insert("op".into(), Json::Str(self.op.clone()));
        map.insert("family".into(), Json::Str(self.family.clone()));
        map.insert("status".into(), Json::Str(self.status.clone()));
        map.insert("solver".into(), Json::Str(self.solver.clone()));
        map.insert("provenance".into(), Json::Str(self.provenance.clone()));
        map.insert("construction".into(), Json::Str(self.construction.clone()));
        Json::Obj(map)
    }
}

#[derive(Clone, Debug, Default)]
pub struct CoverageFilters {
    pub arch: Option<String>,
    pub family: Option<String>,
    pub op: Option<String>,
    pub status: Option<String>,
    pub solver: Option<String>,
    pub provenance: Option<String>,
    pub construction: Option<String>,
    pub search: Option<String>,
}

impl CoverageFilters {
    pub fn matches(&self, row: &CoverageRow) -> bool {
        let check = |filter: &Option<String>, value: &str| match filter {
            Some(expected) => value.eq_ignore_ascii_case(expected.trim()),
            None => true,
        };
        check(&self.arch, &row.arch)
            && check(&self.family, &row.family)
            && check(&self.op, &row.op)
            && check(&self.status, &row.status)
            && check(&self.solver, &row.solver)
            && check(&self.provenance, &row.provenance)
            && check(&self.construction, &row.construction)
            && match &self.search {
                Some(needle) if !needle.trim().is_empty() => {
                    let needle = needle.trim().to_ascii_lowercase();
                    row.task.to_ascii_lowercase().contains(&needle)
                        || row.op.to_ascii_lowercase().contains(&needle)
                        || row.family.to_ascii_lowercase().contains(&needle)
                }
                _ => true,
            }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        for (key, value) in [
            ("arch", &self.arch),
            ("family", &self.family),
            ("op", &self.op),
            ("status", &self.status),
            ("solver", &self.solver),
            ("provenance", &self.provenance),
            ("construction", &self.construction),
            ("search", &self.search),
        ] {
            map.insert(
                key.to_string(),
                value.clone().map(Json::Str).unwrap_or(Json::Null),
            );
        }
        Json::Obj(map)
    }

    pub fn is_empty(&self) -> bool {
        self.arch.is_none()
            && self.family.is_none()
            && self.op.is_none()
            && self.status.is_none()
            && self.solver.is_none()
            && self.provenance.is_none()
            && self.construction.is_none()
            && self.search.is_none()
    }
}

/// RFC 4180-style CSV parser (quoted fields, doubled quotes, CRLF tolerated).
/// Returns rows including the header row.
pub fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    let mut saw_any = false;
    while let Some(ch) = chars.next() {
        saw_any = true;
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                    saw_any = false;
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                    saw_any = false;
                }
                other => field.push(other),
            }
        }
    }
    if in_quotes {
        return Err("unterminated quoted CSV field".to_string());
    }
    if saw_any || !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

pub fn load_rows(repo: &Path) -> Result<Vec<CoverageRow>, String> {
    let path = repo.join(COVERAGE_CSV);
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_rows(&text)
}

pub fn parse_rows(text: &str) -> Result<Vec<CoverageRow>, String> {
    let table = parse_csv(text)?;
    let Some(header) = table.first() else {
        return Err("coverage csv is empty".to_string());
    };
    let index_of = |name: &str| -> Result<usize, String> {
        header
            .iter()
            .position(|cell| cell == name)
            .ok_or_else(|| format!("coverage csv missing column {name:?}"))
    };
    let task = index_of("task")?;
    let arch = index_of("arch")?;
    let op = index_of("op")?;
    let family = index_of("family")?;
    let status = index_of("status")?;
    let solver = index_of("solver")?;
    let provenance = index_of("provenance")?;
    let construction = index_of("construction")?;
    let get = |row: &[String], index: usize| row.get(index).cloned().unwrap_or_default();
    let mut rows = Vec::new();
    for row in table.iter().skip(1) {
        if row.len() == 1 && row[0].trim().is_empty() {
            continue;
        }
        rows.push(CoverageRow {
            task: get(row, task),
            arch: get(row, arch),
            op: get(row, op),
            family: get(row, family),
            status: get(row, status),
            solver: get(row, solver),
            provenance: get(row, provenance),
            construction: get(row, construction),
        });
    }
    Ok(rows)
}

pub fn build_dashboard(
    repo: &Path,
    filters: &CoverageFilters,
    include_rows: bool,
    include_leverage: bool,
    capability_deps: Option<&str>,
) -> Result<Json, String> {
    build_dashboard_ext(
        repo,
        filters,
        include_rows,
        include_leverage,
        capability_deps,
        None,
        false,
    )
}

pub fn build_dashboard_ext(
    repo: &Path,
    filters: &CoverageFilters,
    include_rows: bool,
    include_leverage: bool,
    capability_deps: Option<&str>,
    group_by: Option<&str>,
    include_opportunities: bool,
) -> Result<Json, String> {
    let rows = load_rows(repo)?;
    let summary_path = repo.join(COVERAGE_SUMMARY);
    let summary_bytes = fs::read(&summary_path)
        .map_err(|error| format!("cannot read {}: {error}", summary_path.display()))?;
    let summary = json::parse(&summary_bytes)
        .map_err(|error| format!("{} is not JSON: {error}", summary_path.display()))?;
    let csv_path = repo.join(COVERAGE_CSV);
    let csv_bytes = fs::read(&csv_path).map_err(|error| format!("cannot read csv: {error}"))?;

    let matched: Vec<&CoverageRow> = rows.iter().filter(|row| filters.matches(row)).collect();
    let mut by_status: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_arch: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_op: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_family: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_solver: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_provenance: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_construction: BTreeMap<String, u64> = BTreeMap::new();
    for row in &matched {
        *by_status
            .entry(label_or_unassigned(&row.status))
            .or_insert(0) += 1;
        *by_arch.entry(label_or_unassigned(&row.arch)).or_insert(0) += 1;
        *by_op.entry(label_or_unassigned(&row.op)).or_insert(0) += 1;
        *by_family
            .entry(label_or_unassigned(&row.family))
            .or_insert(0) += 1;
        *by_solver
            .entry(label_or_unassigned(&row.solver))
            .or_insert(0) += 1;
        *by_provenance
            .entry(label_or_unassigned(&row.provenance))
            .or_insert(0) += 1;
        *by_construction
            .entry(label_or_unassigned(&row.construction))
            .or_insert(0) += 1;
    }

    let summary_total = json_u64(&summary, "total");
    let summary_accepted = json_u64(&summary, "official_accepted");
    let summary_unsupported = json_u64(&summary, "unsupported");
    let row_total = rows.len() as u64;
    let row_accepted = rows
        .iter()
        .filter(|row| row.status == "official_accepted")
        .count() as u64;
    let row_unsupported = rows
        .iter()
        .filter(|row| row.status == "unsupported")
        .count() as u64;

    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(COVERAGE_SCHEMA.to_string()));
    map.insert(
        "baseline".into(),
        Json::Str(format!(
            "{}/{} official_accepted from research/axis-a/coverage-summary.json",
            summary_accepted.unwrap_or(row_accepted),
            summary_total.unwrap_or(row_total)
        )),
    );
    let mut inputs = BTreeMap::new();
    inputs.insert("coverage_csv".into(), file_identity(&csv_path, &csv_bytes));
    inputs.insert(
        "coverage_summary".into(),
        file_identity(&summary_path, &summary_bytes),
    );
    map.insert("inputs".into(), Json::Obj(inputs));
    map.insert("filters".into(), filters.to_json());
    map.insert("total".into(), Json::Num(row_total as f64));
    map.insert("matched".into(), Json::Num(matched.len() as f64));
    map.insert("progress".into(), {
        let mut progress = BTreeMap::new();
        progress.insert(
            "total".into(),
            summary_total
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        progress.insert(
            "accepted".into(),
            summary_accepted
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        progress.insert(
            "unsupported".into(),
            summary_unsupported
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        progress.insert(
            "fraction_accepted".into(),
            match (summary_total, summary_accepted) {
                (Some(total), Some(accepted)) if total > 0 => {
                    Json::Num(((accepted as f64 / total as f64) * 10000.0).round() / 10000.0)
                }
                _ => Json::Null,
            },
        );
        progress.insert(
            "baseline_matches_current".into(),
            Json::Bool(
                summary_total == Some(row_total)
                    && summary_accepted == Some(row_accepted)
                    && summary_unsupported == Some(row_unsupported),
            ),
        );
        progress.insert("csv_counts".into(), {
            let mut counts = BTreeMap::new();
            counts.insert("total".into(), Json::Num(row_total as f64));
            counts.insert("official_accepted".into(), Json::Num(row_accepted as f64));
            counts.insert("unsupported".into(), Json::Num(row_unsupported as f64));
            Json::Obj(counts)
        });
        Json::Obj(progress)
    });
    map.insert("summary".into(), summary.clone());
    map.insert("by_status".into(), map_to_json(&by_status));
    map.insert("by_arch".into(), map_to_json(&by_arch));
    map.insert("by_solver".into(), map_to_json(&by_solver));
    map.insert("by_provenance".into(), map_to_json(&by_provenance));
    map.insert("by_construction".into(), map_to_json(&by_construction));
    map.insert("top_ops".into(), top_counts(&by_op, 15));
    map.insert("top_families".into(), top_counts(&by_family, 15));

    let unavailable = Json::Arr(vec![
        facet_unavailable("obstruction_class", "not present in research/axis-a/coverage.csv or coverage-summary.json; obstruction analysis lives in tools/tekmerion_api.py / dev/failure_store (port pending T11.131)"),
        facet_unavailable("proof_method", "not present in coverage.csv columns (task,arch,op,family,status,solver,provenance,construction); construction/provenance are reported instead"),
        facet_unavailable("certificate_status", "not present in coverage.csv; certificate rows are in evidence-dimensions.csv / evidence bundles (port pending T11.131)"),
    ]);
    map.insert("facets_unavailable".into(), unavailable);

    if include_leverage {
        let frontier_path = repo.join(COVERAGE_FRONTIER);
        match fs::read(&frontier_path)
            .map_err(|error| format!("coverage-frontier unavailable: {error}"))
            .and_then(|bytes| {
                let doc = json::parse(&bytes)
                    .map_err(|error| format!("coverage-frontier invalid JSON: {error}"))?;
                Ok((bytes, doc))
            }) {
            Ok((bytes, frontier)) => {
                let mut leverage = BTreeMap::new();
                if let Some(obj) = frontier.get("leverage").and_then(Json::as_obj) {
                    for key in [
                        "formula",
                        "heuristic_only",
                        "not_a_guarantee",
                        "entries",
                        "top_shared_blockers",
                    ] {
                        if let Some(value) = obj.get(key) {
                            leverage.insert(key.to_string(), value.clone());
                        }
                    }
                } else {
                    leverage.insert(
                        "unavailable".into(),
                        Json::Str("coverage-frontier.json has no leverage section".to_string()),
                    );
                }
                map.insert("leverage".into(), Json::Obj(leverage));
                map.insert(
                    "coverage_frontier_file".into(),
                    file_identity(&frontier_path, &bytes),
                );
            }
            Err(reason) => {
                map.insert("leverage".into(), {
                    let mut item = BTreeMap::new();
                    item.insert("available".into(), Json::Bool(false));
                    item.insert("reason".into(), Json::Str(reason));
                    Json::Obj(item)
                });
            }
        }
        // Capability portfolio summaries (65 KB committed file).
        let portfolio_path = repo.join(CAPABILITY_PORTFOLIO);
        match fs::read(&portfolio_path)
            .map_err(|error| format!("capability-portfolio unavailable: {error}"))
            .and_then(|bytes| {
                let doc = json::parse(&bytes)
                    .map_err(|error| format!("capability-portfolio invalid JSON: {error}"))?;
                Ok((bytes, doc))
            }) {
            Ok((bytes, portfolio)) => {
                let mut summary = BTreeMap::new();
                if let Some(portfolios) = portfolio.get("portfolios").and_then(Json::as_array) {
                    let items: Vec<Json> = portfolios
                        .iter()
                        .map(|entry| {
                            let mut item = BTreeMap::new();
                            for key in [
                                "budget",
                                "selected_items",
                                "unlocked_obligations",
                                "unlocked_fraction",
                                "total_cost",
                                "selection_basis",
                                "credit_label",
                            ] {
                                if let Some(value) = entry.get(key) {
                                    item.insert(key.to_string(), value.clone());
                                }
                            }
                            Json::Obj(item)
                        })
                        .collect();
                    summary.insert("portfolios".into(), Json::Arr(items));
                }
                if let Some(definitions) = portfolio.get("definitions") {
                    if let Some(items) = definitions.get("selectable_items") {
                        summary.insert("selectable_items".into(), items.clone());
                    }
                }
                if let Some(hypergraph) = portfolio.get("hypergraph") {
                    if let Some(counts) = hypergraph.get("counts") {
                        summary.insert("hypergraph_counts".into(), counts.clone());
                    }
                }
                if let Some(limitations) = portfolio.get("limitations") {
                    summary.insert("limitations".into(), limitations.clone());
                }
                map.insert("capability_portfolio".into(), Json::Obj(summary));
                map.insert(
                    "capability_portfolio_file".into(),
                    file_identity(&portfolio_path, &bytes),
                );
            }
            Err(reason) => {
                let mut item = BTreeMap::new();
                item.insert("available".into(), Json::Bool(false));
                item.insert("reason".into(), Json::Str(reason));
                map.insert("capability_portfolio".into(), Json::Obj(item));
            }
        }
    }

    if let Some(capability) = capability_deps {
        let frontier_path = repo.join(COVERAGE_FRONTIER);
        let bytes = fs::read(&frontier_path)
            .map_err(|error| format!("coverage-frontier unavailable: {error}"))?;
        let frontier = json::parse(&bytes)
            .map_err(|error| format!("coverage-frontier invalid JSON: {error}"))?;
        let deps = dependency_exploration(&frontier, capability);
        map.insert("dependency_exploration".into(), deps);
    }

    if let Some(group_by) = group_by {
        crate::tools::coverage_intelligence::attach_grouping(repo, &matched, group_by, &mut map);
    }

    if include_opportunities {
        map.insert(
            "opportunities".into(),
            crate::tools::coverage_intelligence::build_opportunities(repo),
        );
    }

    if include_rows {
        map.insert(
            "rows".into(),
            Json::Arr(matched.iter().map(|row| row.to_json()).collect()),
        );
    }
    Ok(Json::Obj(map))
}

fn facet_unavailable(name: &str, reason: &str) -> Json {
    let mut map = BTreeMap::new();
    map.insert("facet".into(), Json::Str(name.to_string()));
    map.insert("available".into(), Json::Bool(false));
    map.insert("reason".into(), Json::Str(reason.to_string()));
    Json::Obj(map)
}

fn file_identity(path: &Path, bytes: &[u8]) -> Json {
    let mut map = BTreeMap::new();
    map.insert(
        "path".into(),
        Json::Str(path.to_string_lossy().into_owned()),
    );
    map.insert("bytes".into(), Json::Num(bytes.len() as f64));
    map.insert("sha256".into(), Json::Str(sha256::hex(bytes)));
    Json::Obj(map)
}

fn json_u64(value: &Json, key: &str) -> Option<u64> {
    match value.get(key) {
        Some(Json::Num(n)) => Some(*n as u64),
        _ => None,
    }
}

fn label_or_unassigned(value: &str) -> String {
    if value.trim().is_empty() {
        "(unassigned)".to_string()
    } else {
        value.trim().to_string()
    }
}

fn map_to_json(map: &BTreeMap<String, u64>) -> Json {
    let mut obj = BTreeMap::new();
    for (key, value) in map {
        obj.insert(key.clone(), Json::Num(*value as f64));
    }
    Json::Obj(obj)
}

fn top_counts(map: &BTreeMap<String, u64>, limit: usize) -> Json {
    let mut items: Vec<(&String, &u64)> = map.iter().collect();
    items.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    items.truncate(limit);
    Json::Arr(
        items
            .into_iter()
            .map(|(key, count)| {
                let mut map = BTreeMap::new();
                map.insert("name".into(), Json::Str(key.clone()));
                map.insert("count".into(), Json::Num(*count as f64));
                Json::Obj(map)
            })
            .collect(),
    )
}

pub fn dependency_exploration(frontier: &Json, capability: &str) -> Json {
    let Some(graph) = frontier
        .get("capability_dependency_graph")
        .and_then(Json::as_obj)
    else {
        let mut map = BTreeMap::new();
        map.insert("available".into(), Json::Bool(false));
        map.insert(
            "reason".into(),
            Json::Str("coverage-frontier.json has no capability_dependency_graph".to_string()),
        );
        return Json::Obj(map);
    };
    let wanted = capability.trim().to_ascii_lowercase();
    let mut node: Option<Json> = None;
    let mut prerequisites: Vec<String> = Vec::new();
    if let Some(Json::Arr(nodes)) = graph.get("capability_nodes") {
        for item in nodes {
            if let Some(id) = item.get("id").and_then(Json::as_str) {
                if id.eq_ignore_ascii_case(&wanted) {
                    node = Some(item.clone());
                    if let Some(Json::Arr(pre)) = item.get("prerequisites") {
                        prerequisites = pre
                            .iter()
                            .filter_map(Json::as_str)
                            .map(str::to_string)
                            .collect();
                    }
                }
            }
        }
    }
    // Include transitive prerequisites from the node table.
    let mut closure: Vec<String> = prerequisites.clone();
    let mut index = 0;
    while index < closure.len() {
        let current = closure[index].clone();
        if let Some(Json::Arr(nodes)) = graph.get("capability_nodes") {
            for item in nodes {
                if item.get("id").and_then(Json::as_str) == Some(current.as_str()) {
                    if let Some(Json::Arr(pre)) = item.get("prerequisites") {
                        for p in pre.iter().filter_map(Json::as_str) {
                            if !closure.iter().any(|existing| existing == p) && p != current {
                                closure.push(p.to_string());
                            }
                        }
                    }
                }
            }
        }
        index += 1;
    }
    let mut dependents: Vec<Json> = Vec::new();
    if let Some(Json::Arr(edges)) = graph.get("edges") {
        for edge in edges {
            let from = edge.get("from").and_then(Json::as_str).unwrap_or("");
            let to = edge.get("to").and_then(Json::as_str).unwrap_or("");
            if from.eq_ignore_ascii_case(&wanted) || to.eq_ignore_ascii_case(&wanted) {
                dependents.push(edge.clone());
            }
        }
    }
    let mut map = BTreeMap::new();
    map.insert("available".into(), Json::Bool(true));
    map.insert("capability".into(), Json::Str(capability.to_string()));
    map.insert(
        "node".into(),
        node.unwrap_or_else(|| {
            let mut missing = BTreeMap::new();
            missing.insert("found".into(), Json::Bool(false));
            missing.insert(
                "known_capabilities".into(),
                Json::Arr(
                    graph
                        .get("capability_nodes")
                        .and_then(Json::as_array)
                        .map(|nodes| {
                            nodes
                                .iter()
                                .filter_map(|node| node.get("id").and_then(Json::as_str))
                                .map(|id| Json::Str(id.to_string()))
                                .collect()
                        })
                        .unwrap_or_default(),
                ),
            );
            Json::Obj(missing)
        }),
    );
    map.insert(
        "prerequisite_closure".into(),
        Json::Arr(closure.into_iter().map(Json::Str).collect()),
    );
    map.insert("edges_touching".into(), Json::Arr(dependents));
    map.insert(
        "counts".into(),
        graph.get("counts").cloned().unwrap_or(Json::Null),
    );
    Json::Obj(map)
}

pub fn render_dashboard_human(dashboard: &Json, verbose: bool) -> String {
    let mut out = String::new();
    let progress = dashboard.get("progress");
    let total = progress
        .and_then(|p| p.get("total"))
        .map(json_display)
        .unwrap_or_else(|| "unavailable".to_string());
    let accepted = progress
        .and_then(|p| p.get("accepted"))
        .map(json_display)
        .unwrap_or_else(|| "unavailable".to_string());
    let unsupported = progress
        .and_then(|p| p.get("unsupported"))
        .map(json_display)
        .unwrap_or_else(|| "unavailable".to_string());
    let fraction = progress
        .and_then(|p| p.get("fraction_accepted"))
        .and_then(|value| match value {
            Json::Num(n) => Some(*n),
            _ => None,
        })
        .map(|n| format!("{:.2}%", n * 100.0))
        .unwrap_or_else(|| "unavailable".to_string());
    out.push_str(&format!(
        "coverage: {accepted}/{total} official_accepted ({fraction}); unsupported {unsupported}\n"
    ));
    if let Some(matched) = dashboard.get("matched").and_then(|value| match value {
        Json::Num(n) => Some(*n as u64),
        _ => None,
    }) {
        out.push_str(&format!("matched rows: {matched}\n"));
    }
    if let Some(filters) = dashboard.get("filters") {
        let mut active = Vec::new();
        if let Some(obj) = filters.as_obj() {
            for (key, value) in obj {
                if let Some(text) = value.as_str() {
                    active.push(format!("{key}={text}"));
                }
            }
        }
        out.push_str(&format!(
            "filters: {}\n",
            if active.is_empty() {
                "none".to_string()
            } else {
                active.join(" ")
            }
        ));
    }
    for key in [
        "by_status",
        "by_arch",
        "by_solver",
        "by_provenance",
        "by_construction",
    ] {
        if let Some(obj) = dashboard.get(key).and_then(Json::as_obj) {
            let parts: Vec<String> = obj
                .iter()
                .map(|(name, value)| format!("{name}={}", json_display(value)))
                .collect();
            out.push_str(&format!("{key}: {}\n", parts.join(" ")));
        }
    }
    for key in ["top_ops", "top_families"] {
        if let Some(items) = dashboard.get(key).and_then(Json::as_array) {
            let parts: Vec<String> = items
                .iter()
                .take(if verbose { 15 } else { 8 })
                .map(|item| {
                    format!(
                        "{}={}",
                        item.get("name").and_then(Json::as_str).unwrap_or("?"),
                        item.get("count")
                            .map(json_display)
                            .unwrap_or_else(|| "?".to_string())
                    )
                })
                .collect();
            out.push_str(&format!("{key}: {}\n", parts.join(" ")));
        }
    }
    if dashboard.get("grouping").is_some() {
        out.push_str(&crate::tools::coverage_intelligence::render_groups_human(
            dashboard,
        ));
    }
    if let Some(opportunities) = dashboard.get("opportunities") {
        out.push_str(
            &crate::tools::coverage_intelligence::render_opportunities_human(opportunities),
        );
    }
    if let Some(leverage) = dashboard.get("leverage").and_then(Json::as_obj) {
        if let Some(Json::Arr(entries)) = leverage.get("entries") {
            out.push_str("top leverage (heuristic, see coverage-frontier labels):\n");
            for entry in entries.iter().take(if verbose { 10 } else { 5 }) {
                out.push_str(&format!(
                    "  #{} {} score={} direct_blocked={} cost={} [{}]\n",
                    entry.get("rank").map(json_display).unwrap_or_default(),
                    entry
                        .get("capability")
                        .and_then(Json::as_str)
                        .unwrap_or("?"),
                    entry
                        .get("leverage_score")
                        .map(json_display)
                        .unwrap_or_default(),
                    entry
                        .get("direct_blocked_obligations")
                        .map(json_display)
                        .unwrap_or_default(),
                    entry
                        .get("estimated_cost")
                        .map(json_display)
                        .unwrap_or_default(),
                    entry
                        .get("labels")
                        .and_then(|labels| labels.get("leverage_score"))
                        .and_then(Json::as_str)
                        .unwrap_or("unlabelled")
                ));
            }
        } else if let Some(reason) = leverage.get("reason").and_then(Json::as_str) {
            out.push_str(&format!("leverage unavailable: {reason}\n"));
        }
    }
    if let Some(portfolio) = dashboard.get("capability_portfolio").and_then(Json::as_obj) {
        if let Some(Json::Arr(portfolios)) = portfolio.get("portfolios") {
            if let Some(first) = portfolios.last() {
                out.push_str(&format!(
                    "capability portfolio (largest budget): selected={} unlocked={} cost={} basis={}\n",
                    compact_json(first.get("selected_items").unwrap_or(&Json::Null)),
                    first
                        .get("unlocked_obligations")
                        .map(json_display)
                        .unwrap_or_default(),
                    first.get("total_cost").map(json_display).unwrap_or_default(),
                    first
                        .get("selection_basis")
                        .and_then(Json::as_str)
                        .unwrap_or("?")
                ));
            }
        }
    }
    if let Some(Json::Arr(facets)) = dashboard.get("facets_unavailable") {
        out.push_str("facets unavailable:\n");
        for facet in facets {
            out.push_str(&format!(
                "  {}: {}\n",
                facet.get("facet").and_then(Json::as_str).unwrap_or("?"),
                facet.get("reason").and_then(Json::as_str).unwrap_or("?")
            ));
        }
    }
    if let Some(deps) = dashboard.get("dependency_exploration") {
        out.push_str(&format!("dependency exploration: {}\n", compact_json(deps)));
    }
    if let Some(rows) = dashboard.get("rows").and_then(Json::as_array) {
        out.push_str(&format!("rows ({}):\n", rows.len()));
        for row in rows.iter().take(if verbose { 50 } else { 10 }) {
            out.push_str(&format!(
                "  {} arch={} op={} family={} status={} solver={} provenance={} construction={}\n",
                row.get("task").and_then(Json::as_str).unwrap_or("?"),
                row.get("arch").and_then(Json::as_str).unwrap_or(""),
                row.get("op").and_then(Json::as_str).unwrap_or(""),
                row.get("family").and_then(Json::as_str).unwrap_or(""),
                row.get("status").and_then(Json::as_str).unwrap_or(""),
                row.get("solver").and_then(Json::as_str).unwrap_or(""),
                row.get("provenance").and_then(Json::as_str).unwrap_or(""),
                row.get("construction").and_then(Json::as_str).unwrap_or("")
            ));
        }
        if rows.len() > if verbose { 50 } else { 10 } {
            out.push_str("  ... (use --rows --format json for the full matched set)\n");
        }
    }
    out
}

pub fn json_display(value: &Json) -> String {
    match value {
        Json::Null => "null".to_string(),
        Json::Bool(b) => b.to_string(),
        Json::Num(n) => {
            if n.fract() == 0.0 {
                format!("{}", *n as i64)
            } else {
                format!("{n}")
            }
        }
        Json::Str(s) => s.clone(),
        other => compact_json(other),
    }
}

pub fn compact_json(value: &Json) -> String {
    json::encode(value)
}

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// Self-contained HTML export: no external assets/network. Includes a small
/// client-side row filter over the embedded matched rows.
pub fn render_html(dashboard: &Json, title: &str) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\n");
    out.push_str(&format!("<title>{}</title>\n", html_escape(title)));
    out.push_str("<style>body{font-family:system-ui,sans-serif;margin:2rem;color:#222;background:#fafafa}table{border-collapse:collapse;margin:1rem 0}th,td{border:1px solid #ccc;padding:.25rem .5rem;font-size:.85rem;text-align:left}th{background:#eee}code,pre{font-size:.8rem}pre{background:#f2f2f2;padding:1rem;overflow:auto}input{padding:.35rem;width:24rem}.muted{color:#666}</style>\n");
    out.push_str("</head><body>\n");
    out.push_str(&format!("<h1>{}</h1>\n", html_escape(title)));
    out.push_str("<p class=\"muted\">Generated by <code>tekmerion coverage</code> from committed repository data. Read-only; no network resources.</p>\n");
    let progress = dashboard.get("progress");
    out.push_str("<h2>Progress</h2>\n<table>\n");
    if let Some(progress) = progress {
        if let Some(obj) = progress.as_obj() {
            for (key, value) in obj {
                out.push_str(&format!(
                    "<tr><th>{}</th><td>{}</td></tr>\n",
                    html_escape(key),
                    html_escape(&json_display(value))
                ));
            }
        }
    }
    out.push_str("</table>\n");
    if let Some(leverage) = dashboard
        .get("leverage")
        .and_then(|l| l.get("entries"))
        .and_then(Json::as_array)
    {
        out.push_str("<h2>Top capability leverage</h2>\n<table><tr><th>rank</th><th>capability</th><th>leverage_score</th><th>direct_blocked_obligations</th><th>estimated_cost</th><th>labels</th></tr>\n");
        for entry in leverage {
            out.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                html_escape(&json_display(entry.get("rank").unwrap_or(&Json::Null))),
                html_escape(
                    entry
                        .get("capability")
                        .and_then(Json::as_str)
                        .unwrap_or("?")
                ),
                html_escape(&json_display(
                    entry.get("leverage_score").unwrap_or(&Json::Null)
                )),
                html_escape(&json_display(
                    entry
                        .get("direct_blocked_obligations")
                        .unwrap_or(&Json::Null)
                )),
                html_escape(&json_display(
                    entry.get("estimated_cost").unwrap_or(&Json::Null)
                )),
                html_escape(&compact_json(entry.get("labels").unwrap_or(&Json::Null)))
            ));
        }
        out.push_str("</table>\n");
    }
    if let Some(rows) = dashboard.get("rows").and_then(Json::as_array) {
        out.push_str("<h2>Matched rows</h2>\n");
        out.push_str("<p><label>Filter: <input id=\"q\" oninput=\"filt()\" placeholder=\"task, op, family, status...\"></label> <span id=\"count\" class=\"muted\"></span></p>\n");
        out.push_str("<table id=\"rows\"><thead><tr><th>task</th><th>arch</th><th>op</th><th>family</th><th>status</th><th>solver</th><th>provenance</th><th>construction</th></tr></thead><tbody>\n");
        for row in rows {
            out.push_str("<tr>");
            for key in [
                "task",
                "arch",
                "op",
                "family",
                "status",
                "solver",
                "provenance",
                "construction",
            ] {
                out.push_str(&format!(
                    "<td>{}</td>",
                    html_escape(row.get(key).and_then(Json::as_str).unwrap_or(""))
                ));
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</tbody></table>\n");
        out.push_str("<script>\nfunction filt(){var q=document.getElementById('q').value.toLowerCase();var rows=document.querySelectorAll('#rows tbody tr');var n=0;rows.forEach(function(r){var ok=r.textContent.toLowerCase().indexOf(q)>=0;r.style.display=ok?'':'none';if(ok)n++;});document.getElementById('count').textContent=n+' row(s)';}\nfilt();\n</script>\n");
    }
    if let Some(facets) = dashboard.get("facets_unavailable") {
        out.push_str("<h2>Unavailable facets</h2>\n<pre>");
        out.push_str(&html_escape(&compact_json(facets)));
        out.push_str("</pre>\n");
    }
    out.push_str("</body></html>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_parser_handles_quotes_and_newlines() {
        let rows = parse_csv("a,b\n\"x, y\",\"he said \"\"hi\"\"\"\n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][0], "x, y");
        assert_eq!(rows[1][1], "he said \"hi\"");
    }

    #[test]
    fn repo_dashboard_matches_current_baseline_of_898() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dashboard = build_dashboard(repo, &CoverageFilters::default(), false, true, None)
            .expect("dashboard");
        assert_eq!(
            dashboard.get("total").and_then(|v| match v {
                Json::Num(n) => Some(*n as u64),
                _ => None,
            }),
            Some(898)
        );
        assert_eq!(
            dashboard
                .get("progress")
                .and_then(|p| p.get("baseline_matches_current"))
                .and_then(|v| match v {
                    Json::Bool(b) => Some(*b),
                    _ => None,
                }),
            Some(true)
        );
        assert!(dashboard.get("leverage").is_some());
        let unsupported = dashboard
            .get("facets_unavailable")
            .and_then(Json::as_array)
            .unwrap()
            .len();
        assert_eq!(unsupported, 3);
    }

    #[test]
    fn filters_narrow_rows_by_arch_and_status() {
        let mut filters = CoverageFilters::default();
        filters.arch = Some("x86".to_string());
        filters.status = Some("official_accepted".to_string());
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        // Live official coverage authority: the committed summary JSON, not a
        // literal duplicated here (the ledger moves only through admission).
        let summary =
            json::parse(&fs::read(repo.join(COVERAGE_SUMMARY)).expect("coverage-summary.json"))
                .expect("coverage-summary.json parses");
        let expected = summary
            .get("by_arch")
            .and_then(|by_arch| by_arch.get("x86"))
            .and_then(|x86| x86.get("accepted"))
            .and_then(|v| match v {
                Json::Num(n) => Some(*n as u64),
                _ => None,
            })
            .expect("coverage-summary.json by_arch.x86.accepted");
        let dashboard = build_dashboard(repo, &filters, true, false, None).unwrap();
        let matched = dashboard
            .get("matched")
            .and_then(|v| match v {
                Json::Num(n) => Some(*n as u64),
                _ => None,
            })
            .unwrap();
        assert_eq!(matched, expected);
        let rows = dashboard.get("rows").and_then(Json::as_array).unwrap();
        assert_eq!(rows.len() as u64, expected);
        assert!(rows
            .iter()
            .all(|row| row.get("arch").and_then(Json::as_str) == Some("x86")));
    }

    #[test]
    fn html_export_escapes_and_embeds_rows() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dashboard =
            build_dashboard(repo, &CoverageFilters::default(), true, false, None).unwrap();
        let html = render_html(&dashboard, "coverage test");
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("arm.bignum_add.BIGNUM_ADD_CORRECT"));
        assert!(!html.contains("http://"));
        assert!(!html.contains("https://"));
    }
}
