//! Public schema-contract conformance checker (T11.134.9). **Not on the verdict
//! path.**
//!
//! Validates every committed `schemas/*.json` file for strict JSON parsing,
//! identifier/version invariants, duplicate identifiers, required/enum
//! structure, capability-manifest consistency and additive-vs-breaking
//! evolution against a committed baseline manifest. The policy is documented in
//! `research/schema-compatibility-policy.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const BASELINE_SCHEMA: &str = "tekmerion.schema-baseline/1";
pub const CONFORMANCE_SCHEMA: &str = "tekmerion.schema-conformance/1";
pub const DEFAULT_BASELINE_PATH: &str = "tests/t11_134_8_support/schema_baseline.json";

/// Legacy `$id` forms grandfathered for existing external fixtures. New schemas
/// must use the canonical `tekmerion.<name>/<N>` form.
pub const LEGACY_ID_ALLOWLIST: &[(&str, &str)] = &[(
    "tekmerion.engine-prediction.v1.json",
    "tekmerion.engine-prediction.v1",
)];

#[derive(Clone, Debug)]
pub struct SchemaFile {
    pub filename: String,
    pub relative_path: String,
    pub bytes: usize,
    pub sha256: String,
    pub id: String,
    pub version: u64,
    pub legacy_id_form: bool,
    pub json: Json,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvolutionChange {
    /// `breaking` or `additive`.
    pub severity: String,
    pub pointer: String,
    pub detail: String,
}

impl EvolutionChange {
    fn breaking(pointer: impl Into<String>, detail: impl Into<String>) -> Self {
        EvolutionChange {
            severity: "breaking".to_string(),
            pointer: pointer.into(),
            detail: detail.into(),
        }
    }

    fn additive(pointer: impl Into<String>, detail: impl Into<String>) -> Self {
        EvolutionChange {
            severity: "additive".to_string(),
            pointer: pointer.into(),
            detail: detail.into(),
        }
    }

    pub fn is_breaking(&self) -> bool {
        self.severity == "breaking"
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("severity", Json::Str(self.severity.clone())),
            ("pointer", Json::Str(self.pointer.clone())),
            ("detail", Json::Str(self.detail.clone())),
        ])
    }
}

fn filename_version(filename: &str) -> Option<u64> {
    let stem = filename.strip_prefix("tekmerion.")?.strip_suffix(".json")?;
    let (_, version) = stem.rsplit_once(".v")?;
    if version.is_empty() || !version.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    version.parse::<u64>().ok()
}

fn parse_canonical_id(id: &str) -> Option<u64> {
    let rest = id.strip_prefix("tekmerion.")?;
    let (name, version) = rest.rsplit_once('/')?;
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '.'))
    {
        return None;
    }
    if version.is_empty() || !version.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    version.parse::<u64>().ok()
}

fn parse_legacy_id(id: &str) -> Option<u64> {
    let rest = id.strip_prefix("tekmerion.")?;
    let (name, version) = rest.rsplit_once(".v")?;
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '.'))
    {
        return None;
    }
    if version.is_empty() || !version.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    version.parse::<u64>().ok()
}

fn sorted_string_array(value: Option<&Json>) -> Vec<String> {
    let mut items: Vec<String> = value
        .and_then(Json::as_array)
        .map(|array| {
            array
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    items.sort();
    items
}

fn sorted_encoded_array(value: Option<&Json>) -> Vec<String> {
    let mut items: Vec<String> = value
        .and_then(Json::as_array)
        .map(|array| array.iter().map(json::encode).collect())
        .unwrap_or_default();
    items.sort();
    items
}

#[derive(Default)]
struct Constraints {
    required: BTreeMap<String, Vec<String>>,
    enums: BTreeMap<String, Vec<String>>,
    properties: BTreeMap<String, Vec<String>>,
    types: BTreeMap<String, String>,
}

fn collect_constraints(node: &Json, pointer: &str, out: &mut Constraints) {
    let Some(obj) = node.as_obj() else {
        return;
    };
    if let Some(required) = obj.get("required") {
        let mut names = sorted_string_array(Some(required));
        names.dedup();
        if !names.is_empty() {
            out.required.insert(pointer.to_string(), names);
        }
    }
    if let Some(enum_values) = obj.get("enum") {
        let values = sorted_encoded_array(Some(enum_values));
        if !values.is_empty() {
            out.enums.insert(pointer.to_string(), values);
        }
    }
    if let Some(ty) = obj.get("type") {
        out.types.insert(pointer.to_string(), json::encode(ty));
    }
    if let Some(props) = obj.get("properties").and_then(Json::as_obj) {
        let mut names: Vec<String> = props.keys().cloned().collect();
        names.sort();
        out.properties.insert(pointer.to_string(), names);
        for (name, child) in props {
            collect_constraints(child, &format!("{pointer}.properties.{name}"), out);
        }
    }
    if let Some(items) = obj.get("items") {
        collect_constraints(items, &format!("{pointer}.items"), out);
    }
    if let Some(defs) = obj.get("$defs").and_then(Json::as_obj) {
        for (name, child) in defs {
            collect_constraints(child, &format!("{pointer}.$defs.{name}"), out);
        }
    }
    for keyword in ["oneOf", "anyOf", "allOf"] {
        if let Some(branches) = obj.get(keyword).and_then(Json::as_array) {
            for (index, branch) in branches.iter().enumerate() {
                collect_constraints(branch, &format!("{pointer}.{keyword}[{index}]"), out);
            }
        }
    }
}

fn map_of_string_arrays(map: &BTreeMap<String, Vec<String>>) -> Json {
    let mut out = BTreeMap::new();
    for (key, values) in map {
        out.insert(
            key.clone(),
            Json::Arr(values.iter().cloned().map(Json::Str).collect()),
        );
    }
    Json::Obj(out)
}

/// Snapshot the compatibility-relevant constraints of a schema document.
pub fn snapshot_schema(schema: &Json) -> Json {
    let mut constraints = Constraints::default();
    collect_constraints(schema, "$", &mut constraints);
    let types = Json::Obj(
        constraints
            .types
            .into_iter()
            .map(|(key, value)| (key, Json::Str(value)))
            .collect(),
    );
    Json::object([
        ("required", map_of_string_arrays(&constraints.required)),
        ("enums", map_of_string_arrays(&constraints.enums)),
        ("properties", map_of_string_arrays(&constraints.properties)),
        ("types", types),
    ])
}

fn read_snapshot_map(snapshot: &Json, key: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    if let Some(Json::Obj(map)) = snapshot.get(key) {
        for (pointer, values) in map {
            let mut items: Vec<String> = match values {
                Json::Arr(array) => array
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect(),
                _ => Vec::new(),
            };
            items.sort();
            out.insert(pointer.clone(), items);
        }
    }
    out
}

fn read_snapshot_types(snapshot: &Json) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(Json::Obj(map)) = snapshot.get("types") {
        for (pointer, value) in map {
            if let Some(text) = value.as_str() {
                out.insert(pointer.clone(), text.to_string());
            }
        }
    }
    out
}

fn compare_snapshots(old: &Json, new: &Json) -> Vec<EvolutionChange> {
    let mut changes = Vec::new();
    let old_required = read_snapshot_map(old, "required");
    let new_required = read_snapshot_map(new, "required");
    let old_enums = read_snapshot_map(old, "enums");
    let new_enums = read_snapshot_map(new, "enums");
    let old_props = read_snapshot_map(old, "properties");
    let new_props = read_snapshot_map(new, "properties");
    let old_types = read_snapshot_types(old);
    let new_types = read_snapshot_types(new);

    for (pointer, old_list) in &old_required {
        let new_list = new_required.get(pointer).cloned().unwrap_or_default();
        for name in old_list {
            if !new_list.contains(name) {
                changes.push(EvolutionChange::breaking(
                    pointer.clone(),
                    format!("required property {name:?} was removed from required"),
                ));
            }
        }
        for name in &new_list {
            if !old_list.contains(name) {
                changes.push(EvolutionChange::breaking(
                    pointer.clone(),
                    format!("new required property {name:?} is a breaking change"),
                ));
            }
        }
    }
    for (pointer, new_list) in &new_required {
        if !old_required.contains_key(pointer) {
            for name in new_list {
                changes.push(EvolutionChange::breaking(
                    pointer.clone(),
                    format!("new required property {name:?} is a breaking change"),
                ));
            }
        }
    }
    for (pointer, old_values) in &old_enums {
        let new_values = new_enums.get(pointer).cloned().unwrap_or_default();
        for value in old_values {
            if !new_values.contains(value) {
                changes.push(EvolutionChange::breaking(
                    pointer.clone(),
                    format!("enum value {value} was removed"),
                ));
            }
        }
        for value in &new_values {
            if !old_values.contains(value) {
                changes.push(EvolutionChange::additive(
                    pointer.clone(),
                    format!("enum value {value} was added (additive minor change)"),
                ));
            }
        }
    }
    for (pointer, old_values) in &old_props {
        let new_values = new_props.get(pointer).cloned().unwrap_or_default();
        for name in old_values {
            if !new_values.contains(name) {
                changes.push(EvolutionChange::breaking(
                    pointer.clone(),
                    format!("property {name:?} was removed"),
                ));
            }
        }
        for name in &new_values {
            if !old_values.contains(name) {
                let required = new_required
                    .get(pointer)
                    .is_some_and(|list| list.contains(name));
                if required {
                    changes.push(EvolutionChange::breaking(
                        pointer.clone(),
                        format!("new required property {name:?} is a breaking change"),
                    ));
                } else {
                    changes.push(EvolutionChange::additive(
                        pointer.clone(),
                        format!("optional property {name:?} was added (additive minor change)"),
                    ));
                }
            }
        }
    }
    for (pointer, old_type) in &old_types {
        match new_types.get(pointer) {
            Some(new_type) if new_type == old_type => {}
            Some(new_type) => changes.push(EvolutionChange::breaking(
                pointer.clone(),
                format!("type changed from {old_type} to {new_type}"),
            )),
            None => changes.push(EvolutionChange::breaking(
                pointer.clone(),
                format!("type constraint {old_type} was removed"),
            )),
        }
    }
    if !old_types.is_empty() && new_types.is_empty() {
        changes.push(EvolutionChange::breaking(
            "$".to_string(),
            "all type constraints were removed".to_string(),
        ));
    }
    changes
}

/// Check schema evolution between two schema documents. The `$id` must be
/// unchanged for an in-place schema version; a new major version is a new
/// contract and is detected by the baseline filename/id comparison.
pub fn check_evolution(old_schema: &Json, new_schema: &Json) -> Vec<EvolutionChange> {
    let mut changes = compare_snapshots(&snapshot_schema(old_schema), &snapshot_schema(new_schema));
    let old_id = old_schema.get("$id").and_then(Json::as_str).unwrap_or("");
    let new_id = new_schema.get("$id").and_then(Json::as_str).unwrap_or("");
    if old_id != new_id {
        changes.push(EvolutionChange::breaking(
            "$.$id",
            format!("schema $id changed from {old_id:?} to {new_id:?}"),
        ));
    }
    changes
}

/// Parse and validate every committed `schemas/*.json` file.
pub fn load_schemas(repo_root: &Path) -> Result<Vec<SchemaFile>, Vec<String>> {
    let dir = repo_root.join("schemas");
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) => return Err(vec![format!("cannot read {}: {error}", dir.display())]),
    };
    let mut files: Vec<_> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext == "json")
        })
        .collect();
    files.sort();
    let mut errors: Vec<String> = Vec::new();
    let mut seen_ids: BTreeMap<String, String> = BTreeMap::new();
    let mut schemas: Vec<SchemaFile> = Vec::new();
    for path in files {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        let relative_path = format!("schemas/{filename}");
        let Some(file_version) = filename_version(&filename) else {
            errors.push(format!(
                "{relative_path}: filename must match tekmerion.<name>.v<N>.json"
            ));
            continue;
        };
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                errors.push(format!("{relative_path}: cannot read: {error}"));
                continue;
            }
        };
        let parsed = match json::parse(&bytes) {
            Ok(value) => value,
            Err(error) => {
                errors.push(format!(
                    "{relative_path}: strict JSON parse failed: {error}"
                ));
                continue;
            }
        };
        let Some(obj) = parsed.as_obj() else {
            errors.push(format!("{relative_path}: root must be a JSON object"));
            continue;
        };
        let id = match obj.get("$id").and_then(Json::as_str) {
            Some(id) if !id.trim().is_empty() => id.to_string(),
            _ => {
                errors.push(format!("{relative_path}: missing or malformed $id"));
                continue;
            }
        };
        let schema_dialect = obj.get("$schema").and_then(Json::as_str).unwrap_or("");
        if schema_dialect.is_empty() || !schema_dialect.contains("json-schema.org") {
            errors.push(format!(
                "{relative_path}: missing or unsupported $schema dialect {schema_dialect:?}"
            ));
        }
        let ty = obj.get("type").and_then(Json::as_str).unwrap_or("");
        if ty != "object" {
            errors.push(format!(
                "{relative_path}: top-level type must be \"object\" (got {ty:?})"
            ));
        }
        let version = match parse_canonical_id(&id) {
            Some(version) => (version, false),
            None => match parse_legacy_id(&id) {
                Some(version) => {
                    let allowlisted = LEGACY_ID_ALLOWLIST
                        .iter()
                        .any(|(file, legacy)| *file == filename && *legacy == id);
                    if !allowlisted {
                        errors.push(format!(
                            "{relative_path}: legacy $id form {id:?} is not allowlisted; use tekmerion.<name>/<N>"
                        ));
                    }
                    (version, true)
                }
                None => {
                    errors.push(format!(
                        "{relative_path}: malformed $id {id:?}; expected tekmerion.<name>/<N>"
                    ));
                    continue;
                }
            },
        };
        if version.0 != file_version {
            errors.push(format!(
                "{relative_path}: $id version {} does not match filename version .v{}",
                version.0, file_version
            ));
        }
        if let Some(previous) = seen_ids.get(&id) {
            errors.push(format!(
                "{relative_path}: duplicate $id {id:?} (already used by {previous})"
            ));
        } else {
            seen_ids.insert(id.clone(), relative_path.clone());
        }
        // Required arrays must be unique non-empty strings and declared in properties.
        if let Some(required) = obj.get("required") {
            if let Some(items) = required.as_array() {
                let properties = obj.get("properties").and_then(Json::as_obj);
                let mut seen: BTreeSet<&str> = BTreeSet::new();
                for item in items {
                    match item.as_str() {
                        Some(name) if !name.is_empty() => {
                            if !seen.insert(name) {
                                errors.push(format!(
                                    "{relative_path}: duplicate required property {name:?}"
                                ));
                            }
                            if let Some(properties) = properties {
                                if !properties.contains_key(name) {
                                    errors.push(format!(
                                        "{relative_path}: required property {name:?} is not declared in properties"
                                    ));
                                }
                            }
                        }
                        _ => errors.push(format!(
                            "{relative_path}: required contains a non-string or empty entry"
                        )),
                    }
                }
            } else {
                errors.push(format!("{relative_path}: required must be an array"));
            }
        }
        schemas.push(SchemaFile {
            filename,
            relative_path,
            bytes: bytes.len(),
            sha256: sha256::hex(&bytes),
            id,
            version: version.0,
            legacy_id_form: version.1,
            json: parsed,
        });
    }
    if errors.is_empty() {
        Ok(schemas)
    } else {
        Err(errors)
    }
}

/// Build a baseline manifest entry snapshot for a schema file.
pub fn baseline_entry(schema: &SchemaFile) -> Json {
    Json::object([
        ("id", Json::Str(schema.id.clone())),
        ("version", Json::Num(schema.version as f64)),
        ("legacy_id_form", Json::Bool(schema.legacy_id_form)),
        ("sha256", Json::Str(schema.sha256.clone())),
        ("snapshot", snapshot_schema(&schema.json)),
    ])
}

/// Build the complete baseline manifest for the repository.
pub fn build_baseline(repo_root: &Path) -> Result<Json, Vec<String>> {
    let schemas = load_schemas(repo_root)?;
    let mut entries = BTreeMap::new();
    for schema in &schemas {
        entries.insert(schema.filename.clone(), baseline_entry(schema));
    }
    Ok(Json::object([
        ("schema", Json::Str(BASELINE_SCHEMA.to_string())),
        (
            "note",
            Json::Str(
                "Committed compatibility baseline for public Tekmerion schemas. Additive optional properties/enum values are allowed; removing a required property, adding a new required property, removing a property or removing an enum value/type constraint is breaking. Regenerate only with an explicit major-version decision recorded in research/schema-compatibility-policy.md."
                    .to_string(),
            ),
        ),
        ("schema_count", Json::Num(schemas.len() as f64)),
        ("schemas", Json::Obj(entries)),
    ]))
}

/// Compare the current schemas against a baseline manifest. Returns breaking
/// findings only (additive changes are allowed but reported separately by
/// `check_baseline_details`).
pub fn check_baseline_details(repo_root: &Path, baseline: &Json) -> Vec<EvolutionChange> {
    let mut changes = Vec::new();
    let declared = baseline.get("schema").and_then(Json::as_str).unwrap_or("");
    if declared != BASELINE_SCHEMA {
        changes.push(EvolutionChange::breaking(
            "$.schema",
            format!("baseline schema is {declared:?}, expected {BASELINE_SCHEMA:?}"),
        ));
    }
    let schemas = match load_schemas(repo_root) {
        Ok(schemas) => schemas,
        Err(errors) => {
            for error in errors {
                changes.push(EvolutionChange::breaking("schemas", error));
            }
            return changes;
        }
    };
    let current: BTreeMap<String, &SchemaFile> = schemas
        .iter()
        .map(|schema| (schema.filename.clone(), schema))
        .collect();
    let entries = match baseline.get("schemas").and_then(Json::as_obj) {
        Some(entries) => entries,
        None => {
            changes.push(EvolutionChange::breaking(
                "$.schemas",
                "baseline manifest has no schemas object",
            ));
            return changes;
        }
    };
    for (filename, entry) in entries {
        let Some(schema) = current.get(filename) else {
            changes.push(EvolutionChange::breaking(
                filename.clone(),
                "baseline schema file is missing from schemas/",
            ));
            continue;
        };
        let baseline_id = entry.get("id").and_then(Json::as_str).unwrap_or("");
        if baseline_id != schema.id {
            changes.push(EvolutionChange::breaking(
                filename.clone(),
                format!("schema $id changed from {baseline_id:?} to {:?}", schema.id),
            ));
        }
        let baseline_snapshot = entry.get("snapshot").cloned().unwrap_or(Json::Null);
        let current_snapshot = snapshot_schema(&schema.json);
        for change in compare_snapshots(&baseline_snapshot, &current_snapshot) {
            let change = EvolutionChange {
                pointer: format!("{filename}:{}", change.pointer),
                ..change
            };
            changes.push(change);
        }
    }
    for filename in current.keys() {
        if !entries.contains_key(filename) {
            changes.push(EvolutionChange::breaking(
                filename.clone(),
                "new schema file is not recorded in the compatibility baseline",
            ));
        }
    }
    changes
}

/// Capability-manifest and schema-list consistency checks. Every schema id/path
/// referenced by capabilities must be present and canonical, every versioned
/// schema id in capabilities must resolve to a loaded schema, and `schema --json`
/// must parse and list all committed schema files.
pub fn capabilities_consistency(repo_root: &Path, schemas: &[SchemaFile]) -> Vec<String> {
    let mut errors = Vec::new();
    let ids: BTreeSet<String> = schemas.iter().map(|schema| schema.id.clone()).collect();
    let by_filename: BTreeMap<String, &SchemaFile> = schemas
        .iter()
        .map(|schema| (schema.filename.clone(), schema))
        .collect();
    let capabilities = crate::tools::cli_support::capabilities_json(repo_root);
    let Some(items) = capabilities.get("schemas").and_then(Json::as_array) else {
        errors.push("capabilities.schemas is missing or not an array".to_string());
        return errors;
    };
    if items.is_empty() {
        errors.push("capabilities.schemas is empty".to_string());
    }
    for item in items {
        let id = item.get("id").and_then(Json::as_str).unwrap_or("");
        let path = item.get("path").and_then(Json::as_str).unwrap_or("");
        if item.get("present").and_then(Json::as_bool) != Some(true) {
            errors.push(format!(
                "capability schema {id:?} ({path}) is not present/parseable"
            ));
        }
        if item.get("matches_canonical").and_then(Json::as_bool) != Some(true) {
            errors.push(format!(
                "capability schema {id:?} ({path}) does not match its canonical $id"
            ));
        }
        if !ids.contains(id) {
            errors.push(format!(
                "capability schema id {id:?} ({path}) is not present in schemas/*.json"
            ));
        }
        let filename = path.strip_prefix("schemas/").unwrap_or(path);
        match by_filename.get(filename) {
            Some(schema) if schema.id == id => {}
            Some(schema) => errors.push(format!(
                "capability schema {id:?} path {path} resolves to $id {:?}",
                schema.id
            )),
            None => errors.push(format!(
                "capability schema {id:?} path {path} does not exist in schemas/"
            )),
        }
        if !repo_root.join(path).is_file() {
            errors.push(format!("capability schema path {path} is missing on disk"));
        }
    }
    // Check versioned schema identifiers exposed in capabilities (top-level and
    // inside `interface.versions`).
    let mut version_maps: Vec<(&str, &BTreeMap<String, Json>)> = Vec::new();
    if let Some(versions) = capabilities.get("versions").and_then(Json::as_obj) {
        version_maps.push(("capabilities.versions", versions));
    }
    if let Some(versions) = capabilities
        .get("interface")
        .and_then(|interface| interface.get("versions"))
        .and_then(Json::as_obj)
    {
        version_maps.push(("capabilities.interface.versions", versions));
    }
    if version_maps.is_empty() {
        errors.push("capabilities exposes no versions map".to_string());
    }
    for (prefix, versions) in version_maps {
        for (key, value) in versions {
            if let Some(text) = value.as_str() {
                if text.starts_with("tekmerion.") && !ids.contains(text) {
                    errors.push(format!(
                        "{prefix}.{key} references unknown schema id {text:?}"
                    ));
                }
            }
        }
    }
    if let Some(authority) = capabilities.get("authority") {
        if let Some(id) = authority.get("capabilities_schema").and_then(Json::as_str) {
            if !ids.contains(id) {
                errors.push(format!(
                    "capabilities.authority.capabilities_schema references unknown id {id:?}"
                ));
            }
        }
        if let Some(path) = authority
            .get("capabilities_schema_path")
            .and_then(Json::as_str)
        {
            if !repo_root.join(path).is_file() {
                errors.push(format!("capability manifest schema path {path} is missing"));
            }
        }
    }
    // Schema-list command must agree with the directory contents and parse every
    // schema strictly (no hidden duplicate-key or malformed entries).
    match crate::tools::cli_discovery::schema_list_json(repo_root) {
        Ok(list) => {
            let count = list.get("count").and_then(Json::as_u64).unwrap_or(0) as usize;
            if count != schemas.len() {
                errors.push(format!(
                    "schema list count {count} does not match {} committed schema file(s)",
                    schemas.len()
                ));
            }
            if let Some(entries) = list.get("schemas").and_then(Json::as_array) {
                for entry in entries {
                    let filename = entry.get("filename").and_then(Json::as_str).unwrap_or("");
                    if entry.get("valid_json").and_then(Json::as_bool) != Some(true) {
                        errors.push(format!(
                            "schema list reports {filename} as invalid JSON: {:?}",
                            entry.get("parse_error")
                        ));
                    }
                    match by_filename.get(filename) {
                        Some(schema) => {
                            if entry.get("id").and_then(Json::as_str) != Some(schema.id.as_str()) {
                                errors.push(format!(
                                    "schema list id for {filename} does not match loaded $id {:?}",
                                    schema.id
                                ));
                            }
                        }
                        None => {
                            errors.push(format!("schema list reports unloaded file {filename}"))
                        }
                    }
                }
            }
        }
        Err(error) => errors.push(format!("schema list failed: {error:?}")),
    }
    errors
}

/// Run the full conformance check against the committed baseline path.
pub fn run_conformance(repo_root: &Path, baseline_path: Option<&Path>) -> Json {
    let baseline_path_buf = baseline_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| repo_root.join(DEFAULT_BASELINE_PATH));
    let mut errors: Vec<String> = Vec::new();
    let schemas = match load_schemas(repo_root) {
        Ok(schemas) => schemas,
        Err(load_errors) => {
            errors.extend(load_errors);
            Vec::new()
        }
    };
    if !schemas.is_empty() {
        errors.extend(capabilities_consistency(repo_root, &schemas));
    }
    let mut evolution: Vec<EvolutionChange> = Vec::new();
    let baseline_doc = match fs::read(&baseline_path_buf)
        .map_err(|error| {
            format!(
                "cannot read baseline {}: {error}",
                baseline_path_buf.display()
            )
        })
        .and_then(|bytes| {
            json::parse(&bytes).map_err(|error| format!("baseline is not JSON: {error}"))
        }) {
        Ok(doc) => Some(doc),
        Err(error) => {
            errors.push(error);
            None
        }
    };
    if let Some(baseline) = baseline_doc.as_ref() {
        evolution = check_baseline_details(repo_root, baseline);
        for change in &evolution {
            if change.is_breaking() {
                errors.push(format!(
                    "breaking change at {}: {}",
                    change.pointer, change.detail
                ));
            }
        }
    }
    let breaking = evolution
        .iter()
        .filter(|change| change.is_breaking())
        .count();
    let additive = evolution.len().saturating_sub(breaking);
    let ok = errors.is_empty();
    Json::object([
        ("schema", Json::Str(CONFORMANCE_SCHEMA.to_string())),
        ("ok", Json::Bool(ok)),
        ("schema_count", Json::Num(schemas.len() as f64)),
        (
            "baseline_path",
            Json::Str(baseline_path_buf.to_string_lossy().into_owned()),
        ),
        ("breaking_changes", Json::Num(breaking as f64)),
        ("additive_changes", Json::Num(additive as f64)),
        (
            "evolution",
            Json::Arr(evolution.iter().map(EvolutionChange::to_json).collect()),
        ),
        (
            "errors",
            Json::Arr(errors.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "schemas",
            Json::Arr(
                schemas
                    .iter()
                    .map(|schema| {
                        Json::object([
                            ("filename", Json::Str(schema.filename.clone())),
                            ("path", Json::Str(schema.relative_path.clone())),
                            ("id", Json::Str(schema.id.clone())),
                            ("version", Json::Num(schema.version as f64)),
                            ("legacy_id_form", Json::Bool(schema.legacy_id_form)),
                            ("bytes", Json::Num(schema.bytes as f64)),
                            ("sha256", Json::Str(schema.sha256.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}
