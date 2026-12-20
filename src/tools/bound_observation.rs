//! Forensic rebuild of a `bound-observation/v1` record from a sealed capture
//! (native port of `tools/bound_observation_from_capture.py`, T11.131.2a/b).
//! **Not on the verdict path.**
//!
//! This is a forensic evidence-binding tool: it never runs HOL and never
//! re-runs the capture. Every digest is hashed from a file and every `K` value
//! is computed by the shared native key helpers; Python is never invoked.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::tools::evidence_adjudication as adj;
use crate::tools::evidence_keys as keys;
use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::re_adjudicate as radj;
use crate::tools::sha256;

pub const EXPOSURE_VALUES: &[&str] = &["development-exposed", "clean-object", "unknown"];

pub const BOUND_OBSERVATION_SCHEMA: &str = "bound-observation/v1";

pub fn identity_by_exposure(exposure: &str) -> Option<&'static str> {
    Some(match exposure {
        "clean-object" => "sealed-capture-adjudication",
        "development-exposed" => "sealed-capture-adjudication/dev-exposed",
        "unknown" => "sealed-capture-adjudication/unknown",
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    Refused(String),
}

/// Read `manifest.txt` as the last `name=value` per key.
pub fn parse_manifest(workdir: &Path) -> Result<BTreeMap<String, String>, String> {
    let path = workdir.join("manifest.txt");
    let bytes = fs::read(&path)
        .map_err(|error| format!("refusing: cannot read {}: {error}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let mut values = BTreeMap::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some((name, value)) = line.split_once('=') {
            values.insert(name.to_string(), value.trim().to_string());
        }
    }
    Ok(values)
}

/// Extract the first `sha256=<64 hex>` token (first match on the line).
pub fn digest_of(value: &str) -> String {
    let bytes = value.as_bytes();
    let needle = b"sha256=";
    let mut index = 0usize;
    while index + needle.len() + 64 <= bytes.len() {
        if &bytes[index..index + needle.len()] == needle {
            let hex = &value[index + needle.len()..index + needle.len() + 64];
            if hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                let after = bytes.get(index + needle.len() + 64).copied();
                let word_boundary = after
                    .map(|b| !b.is_ascii_alphanumeric() && b != b'_')
                    .unwrap_or(true);
                if word_boundary {
                    return hex.to_string();
                }
            }
        }
        index += 1;
    }
    String::new()
}

pub fn assert_hash(path: &Path, expected: &str, label: &str) -> Result<String, String> {
    let actual =
        sha256::hex_file(path).map_err(|error| format!("refusing: {label} unreadable: {error}"))?;
    if !expected.is_empty() && actual != expected {
        return Err(format!(
            "refusing: {label} sha256 mismatch: expected={expected} actual={actual} path={}",
            path.display()
        ));
    }
    Ok(actual)
}

/// Findall for `PEAK_RE`:
/// `cap\.sh: group=\S+ rc=\S+ sampled_group_peak_rss_kb=(\d+) max_process_vmhwm_kb=(\d+)`
pub fn parse_peak_lines(text: &str) -> Vec<(i64, i64)> {
    let bytes = text.as_bytes();
    let prefix = b"cap.sh: group=";
    let mut peaks = Vec::new();
    let mut index = 0usize;
    while index + prefix.len() <= bytes.len() {
        if &bytes[index..index + prefix.len()] != prefix {
            index += 1;
            continue;
        }
        let mut cursor = index + prefix.len();
        let token = |cursor: &mut usize| -> Option<&str> {
            let start = *cursor;
            while *cursor < bytes.len() && !bytes[*cursor].is_ascii_whitespace() {
                *cursor += 1;
            }
            if *cursor == start {
                None
            } else {
                Some(&text[start..*cursor])
            }
        };
        let Some(_group) = token(&mut cursor) else {
            index += 1;
            continue;
        };
        let rest = &text[cursor..];
        if !rest.starts_with(" rc=") {
            index += 1;
            continue;
        }
        cursor += 4;
        if token(&mut cursor).is_none() {
            index += 1;
            continue;
        }
        let rest = &text[cursor..];
        let peak_prefix = " sampled_group_peak_rss_kb=";
        if !rest.starts_with(peak_prefix) {
            index += 1;
            continue;
        }
        cursor += peak_prefix.len();
        let digits_start = cursor;
        while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            cursor += 1;
        }
        if cursor == digits_start {
            index += 1;
            continue;
        }
        let Some(sampled) = text[digits_start..cursor].parse::<i64>().ok() else {
            index += 1;
            continue;
        };
        let rest = &text[cursor..];
        let hwm_prefix = " max_process_vmhwm_kb=";
        if !rest.starts_with(hwm_prefix) {
            index += 1;
            continue;
        }
        cursor += hwm_prefix.len();
        let hwm_start = cursor;
        while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            cursor += 1;
        }
        if cursor == hwm_start {
            index += 1;
            continue;
        }
        let Some(hwm) = text[hwm_start..cursor].parse::<i64>().ok() else {
            index += 1;
            continue;
        };
        peaks.push((sampled, hwm));
        index = cursor;
    }
    peaks
}

fn normalize_absolute(path: &Path) -> PathBuf {
    let mut out: Vec<Component<'_>> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.last(), Some(Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push(component);
                }
            }
            other => out.push(other),
        }
    }
    out.iter().collect()
}

fn absolute(raw: &str) -> PathBuf {
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        normalize_absolute(&path)
    } else {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        normalize_absolute(&cwd.join(path))
    }
}

#[derive(Debug, Clone)]
pub struct BuildRequest {
    pub task: String,
    pub capture_workdir: String,
    pub capture_log: String,
    pub capture_log_sha256: String,
    pub observation_dir: String,
    pub adjudicator: String,
    pub object: String,
    pub statement: String,
    pub answer: String,
    pub exposure: String,
    pub exposure_record: String,
    pub record_name: String,
    pub also_observation_json: bool,
    pub hol_dir: String,
    pub library_dir: String,
    pub semantics_root: String,
    pub target_manifest: String,
    pub frozen: String,
    pub cap: String,
    pub timeout: i64,
}

impl BuildRequest {
    fn arch(&self) -> &str {
        self.task.split('.').next().unwrap_or("")
    }

    pub fn defaults() -> Self {
        let root = radj::root_dir();
        BuildRequest {
            task: String::new(),
            capture_workdir: String::new(),
            capture_log: String::new(),
            capture_log_sha256: String::new(),
            observation_dir: String::new(),
            adjudicator: String::new(),
            object: String::new(),
            statement: String::new(),
            answer: String::new(),
            exposure: String::new(),
            exposure_record: String::new(),
            record_name: "bound-observation.json".into(),
            also_observation_json: false,
            hol_dir: root
                .join(".bench/hol-light-stamp3")
                .to_string_lossy()
                .into_owned(),
            library_dir: root
                .join(".bench/xcii34/gen")
                .to_string_lossy()
                .into_owned(),
            semantics_root: root
                .join(".bench/s2n-bignum")
                .to_string_lossy()
                .into_owned(),
            target_manifest: root
                .join("research/sealed/targets.json")
                .to_string_lossy()
                .into_owned(),
            frozen: root
                .join("research/sealed/frozen.json")
                .to_string_lossy()
                .into_owned(),
            cap: "16G".into(),
            timeout: 1800,
        }
    }
}

fn json_str_or_empty(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::Str(text)) => text.clone(),
        Some(other) => eu::py_str(other),
    }
}

fn json_lower_or_empty(value: Option<&Json>) -> String {
    json_str_or_empty(value).trim().to_ascii_lowercase()
}

/// Rebuild a `bound-observation/v1` document from an existing sealed capture.
///
/// Returns the document and the lines the Python tool prints on success.
pub fn build_document(request: &BuildRequest) -> Result<(Json, Vec<String>, Vec<PathBuf>), String> {
    if !EXPOSURE_VALUES.contains(&request.exposure.as_str()) {
        return Err(format!(
            "bound_observation: argument --exposure: invalid choice: {} (choose from {})",
            gov_util::py_repr(&request.exposure),
            EXPOSURE_VALUES.join(", ")
        ));
    }
    let root = radj::root_dir();
    let task = &request.task;
    let arch = request.arch().to_string();
    let workdir = absolute(&request.capture_workdir);
    let capture_log = absolute(&request.capture_log);
    let obs_dir = absolute(&request.observation_dir);
    let object_path = absolute(&request.object);
    let statement_path_src = absolute(&request.statement);
    let answer_path_src = absolute(&request.answer);
    let adjudicator_path = absolute(&request.adjudicator);
    fs::create_dir_all(&obs_dir)
        .map_err(|error| format!("refusing: cannot create {}: {error}", obs_dir.display()))?;

    let manifest = parse_manifest(&workdir)?;
    if manifest.get("task").map(String::as_str) != Some(task.as_str()) {
        return Err(format!(
            "refusing: manifest task={} is not {}",
            manifest
                .get("task")
                .map(|v| gov_util::py_repr(v))
                .unwrap_or_else(|| "None".into()),
            gov_util::py_repr(task)
        ));
    }
    if manifest.get("arch").map(String::as_str) != Some(arch.as_str()) {
        return Err(format!(
            "refusing: manifest arch={} is not {}",
            manifest
                .get("arch")
                .map(|v| gov_util::py_repr(v))
                .unwrap_or_else(|| "None".into()),
            gov_util::py_repr(&arch)
        ));
    }

    let raw = fs::read(&capture_log)
        .map_err(|error| format!("refusing: cannot read capture log: {error}"))?;
    if !request.capture_log_sha256.is_empty() {
        assert_hash(&capture_log, &request.capture_log_sha256, "capture log")?;
    }
    let text = String::from_utf8(raw.clone())
        .map_err(|_| "refusing: capture log is not clean UTF-8".to_string())?;
    if text.as_bytes() != raw.as_slice() {
        return Err("refusing: capture log does not round-trip through UTF-8".into());
    }
    let transcript_sha = sha256::hex(&raw);

    let manifest_get = |name: &str| manifest.get(name).map(String::as_str).unwrap_or("");
    let object_sha = assert_hash(&object_path, &digest_of(manifest_get("object")), "object")?;
    let statement_file_sha = assert_hash(
        &statement_path_src,
        &digest_of(manifest_get("statement")),
        "statement",
    )?;
    let answer_sha = assert_hash(
        &answer_path_src,
        &digest_of(manifest_get("answer_fed")),
        "answer.fed",
    )?;
    let adjudicator_sha = assert_hash(
        &adjudicator_path,
        &digest_of(manifest_get("adjudicator")),
        "adjudicator",
    )?;
    if answer_sha != digest_of(manifest_get("answer")) {
        return Err("refusing: answer.fed and answer= manifest digests disagree".into());
    }

    let expected_path = root.join("research/axis-a/expected-statements.csv");
    let expected_map = eu::load_csv_map(&expected_path, "task");
    let empty = BTreeMap::new();
    let expected = expected_map.get(task).unwrap_or(&empty);
    let expected_sha = expected
        .get("expected_statement_sha256")
        .map(|v| v.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !eu::is_hex64(Some(&expected_sha)) {
        return Err(format!("refusing: no expected-statement digest for {task}"));
    }
    if expected_sha
        != manifest_get("expected_statement_sha256")
            .trim()
            .to_ascii_lowercase()
    {
        return Err(
            "refusing: expected statement digest disagrees with the sealed manifest".into(),
        );
    }
    if object_sha
        != manifest_get("expected_object_sha256")
            .trim()
            .to_ascii_lowercase()
    {
        return Err("refusing: object digest disagrees with expected_object_sha256".into());
    }

    let artifact_path = object_path.clone();
    let artifact_source = manifest_get("object")
        .split(" sha256=")
        .next()
        .unwrap_or("")
        .to_string();
    let statement_path = obs_dir.join("statement.txt");
    let answer_path = obs_dir.join("answer.fed");
    fs::copy(&statement_path_src, &statement_path)
        .map_err(|error| format!("refusing: cannot copy statement: {error}"))?;
    fs::copy(&answer_path_src, &answer_path)
        .map_err(|error| format!("refusing: cannot copy answer: {error}"))?;
    if radj::sha256_file(&statement_path) != statement_file_sha {
        return Err("refusing: copied statement changed bytes".into());
    }
    if radj::sha256_file(&answer_path) != answer_sha {
        return Err("refusing: copied answer changed bytes".into());
    }

    let run_dir = obs_dir.join("run");
    fs::create_dir_all(&run_dir)
        .map_err(|error| format!("refusing: cannot create {}: {error}", run_dir.display()))?;
    for name in ["sealed.ml", "sealed.mli", "setup.stub", "manifest.txt"] {
        let source = workdir.join(name);
        if source.is_file() {
            let _ = fs::copy(&source, run_dir.join(name));
        }
    }

    let capture_log_gz = obs_dir.join("capture.log.gz");
    let compressed = eu::gzip_compress9(&raw)?;
    fs::write(&capture_log_gz, &compressed).map_err(|error| {
        format!(
            "refusing: cannot write {}: {error}",
            capture_log_gz.display()
        )
    })?;
    let restored = eu::gzip_decompress(&compressed)?;
    if sha256::hex(&restored) != transcript_sha {
        return Err("refusing: gzip round-trip changed the capture log".into());
    }

    // ---- engine -------------------------------------------------------------
    let hol = absolute(&request.hol_dir);
    let library_dir = absolute(&request.library_dir);
    let frozen_path = absolute(&request.frozen);
    let frozen_bytes = fs::read(&frozen_path)
        .map_err(|error| format!("refusing: cannot read frozen descriptor: {error}"))?;
    let frozen = json::parse(&frozen_bytes)
        .map_err(|error| format!("refusing: frozen descriptor is not JSON: {error}"))?;
    if !matches!(frozen, Json::Obj(_)) {
        return Err("refusing: frozen descriptor is not an object".into());
    }

    let sealed_exe = workdir.join("sealed.exe");
    let engine_binaries = vec![
        radj::entry(
            &adjudicator_path,
            &[
                ("name", Json::Str("adjudicate".into())),
                ("role", Json::Str("verdict-adjudicator".into())),
            ],
        )?,
        radj::entry(
            &hol.join("_opam/bin/ocamlc"),
            &[
                ("name", Json::Str("ocamlc".into())),
                ("role", Json::Str("unit-typechecker".into())),
            ],
        )?,
        radj::entry(
            &hol.join("_opam/bin/ocamlopt.byte"),
            &[
                ("name", Json::Str("ocamlopt.byte".into())),
                ("role", Json::Str("kernel-compiler".into())),
            ],
        )?,
        radj::entry(
            &hol.join("_opam/bin/ocamlfind"),
            &[
                ("name", Json::Str("ocamlfind".into())),
                ("role", Json::Str("linker-driver".into())),
            ],
        )?,
        radj::entry(
            &sealed_exe,
            &[
                ("name", Json::Str("sealed".into())),
                ("role", Json::Str("kernel-runner".into())),
            ],
        )?,
        radj::entry(
            &root.join("tools/cap.sh"),
            &[
                ("name", Json::Str("cap.sh".into())),
                ("role", Json::Str("resource-wrapper".into())),
            ],
        )?,
    ];
    let cargo_lock = radj::entry(&root.join("Cargo.lock"), &[])?;
    let frozen_closure_raw = frozen
        .get("dependency_closure")
        .cloned()
        .unwrap_or(Json::Null);
    let dependency_closure = if eu::py_truthy(Some(&frozen_closure_raw)) {
        frozen_closure_raw.clone()
    } else {
        Json::Arr(Vec::new())
    };
    let engine_doc = Json::object([
        ("engine_binaries", Json::Arr(engine_binaries.clone())),
        ("cargo_lock", cargo_lock.clone()),
        ("dependency_closure", dependency_closure.clone()),
    ]);
    let Some(engine_sha) = keys::engine_identity_from_doc(&engine_doc) else {
        return Err("refusing: engine identity unavailable".into());
    };
    if !eu::is_hex64(Some(&engine_sha)) {
        return Err("refusing: engine identity unavailable".into());
    }

    let capture_driver_path = root.join("tools/sealed_capture.sh");
    let mut driver = radj::entry(
        &capture_driver_path,
        &[
            ("name", Json::Str("sealed_capture".into())),
            ("role", Json::Str("capture-driver".into())),
            ("in_identity", Json::Bool(false)),
        ],
    )?;
    if let Some(map) = driver.as_obj_mut() {
        let digest = map.get("sha256").cloned().unwrap_or(Json::Null);
        map.insert("sha256_at_capture".into(), digest);
        map.insert(
            "sha256_current".into(),
            Json::Str(radj::sha256_file(&capture_driver_path)),
        );
        map.insert("recorded_in_capture_manifest".into(), Json::Bool(false));
    }

    // ---- kernel -------------------------------------------------------------
    let hol_entry = |path: PathBuf, name: &str| -> Result<Json, String> {
        radj::entry(&path, &[("name", Json::Str(name.to_string()))])
    };
    let library = vec![
        hol_entry(hol.join("hol_lib.cmxa"), "hol_lib.cmxa")?,
        radj::entry(
            &library_dir.join("x25_defs.cmx"),
            &[("name", Json::Str("x25_defs.cmx".into()))],
        )?,
        radj::entry(
            &library_dir.join("x25_defs.cmi"),
            &[("name", Json::Str("x25_defs.cmi".into()))],
        )?,
        radj::entry(
            &library_dir.join("x25_defs.ml"),
            &[("name", Json::Str("x25_defs.ml".into()))],
        )?,
        radj::entry(
            &library_dir.join(format!("x25_prelude_{arch}.cmx")),
            &[("name", Json::Str(format!("x25_prelude_{arch}.cmx")))],
        )?,
        radj::entry(
            &library_dir.join(format!("x25_prelude_{arch}.cmi")),
            &[("name", Json::Str(format!("x25_prelude_{arch}.cmi")))],
        )?,
        radj::entry(
            &library_dir.join(format!("x25_prelude_{arch}.ml")),
            &[("name", Json::Str(format!("x25_prelude_{arch}.ml")))],
        )?,
    ];
    let kernel_doc = Json::object([
        (
            "hol",
            Json::object([
                ("entry_point", hol_entry(hol.join("hol.sh"), "hol.sh")?),
                ("library", Json::Arr(library)),
            ]),
        ),
        (
            "kernel_library",
            Json::Arr(vec![
                radj::entry(
                    &root.join("tools/w1_hol_capture.ml"),
                    &[
                        ("name", Json::Str("w1_hol_capture.ml".into())),
                        (
                            "role",
                            Json::Str("structured-verdict-producer-source".into()),
                        ),
                    ],
                )?,
                radj::entry(
                    &run_dir.join("sealed.ml"),
                    &[
                        ("name", Json::Str("sealed.ml".into())),
                        ("role", Json::Str("run-script".into())),
                    ],
                )?,
                radj::entry(
                    &run_dir.join("sealed.mli"),
                    &[
                        ("name", Json::Str("sealed.mli".into())),
                        ("role", Json::Str("run-interface".into())),
                    ],
                )?,
                radj::entry(
                    &run_dir.join("setup.stub"),
                    &[
                        ("name", Json::Str("setup.stub".into())),
                        ("role", Json::Str("object-binding".into())),
                    ],
                )?,
            ]),
        ),
    ]);
    let Some(kernel_sha) = keys::kernel_identity_from_doc(&kernel_doc) else {
        return Err("refusing: kernel identity unavailable".into());
    };
    if !eu::is_hex64(Some(&kernel_sha)) {
        return Err("refusing: kernel identity unavailable".into());
    }

    let ctor_info = radj::load_exec_ctor(&workdir, &text, false)
        .map_err(|error| format!("refusing: {error}"))?;

    // ---- components ---------------------------------------------------------
    let semantics_rel = metrics::SEMANTICS_FILE
        .iter()
        .find(|(name, _)| *name == arch)
        .map(|(_, rel)| *rel)
        .ok_or_else(|| format!("refusing: unsupported arch {arch}"))?;
    let semantics_path = absolute(&request.semantics_root).join(semantics_rel);
    if !semantics_path.is_file() {
        return Err(format!(
            "refusing: semantics model missing: {}",
            semantics_path.display()
        ));
    }
    let semantics_sha = radj::sha256_file(&semantics_path);

    let targets_path = absolute(&request.target_manifest);
    let targets_sha = radj::sha256_file(&targets_path);
    let frozen_target = json_lower_or_empty(frozen.get("manifest_sha256"));
    if targets_sha != frozen_target {
        return Err(format!(
            "refusing: target manifest sha {targets_sha} != frozen {frozen_target}"
        ));
    }
    let frozen_lock = json_lower_or_empty(
        frozen
            .get("cargo_lock")
            .filter(|v| matches!(v, Json::Obj(_)))
            .and_then(|v| v.get("sha256")),
    );
    if json_str_or_empty(cargo_lock.get("sha256")) != frozen_lock {
        return Err("refusing: Cargo.lock digest disagrees with the freeze".into());
    }
    if dependency_closure != frozen_closure_raw {
        return Err("refusing: dependency closure disagrees with the freeze".into());
    }

    let dependency_sha = keys::foundational_dependency_digest();
    let components = Json::object([
        ("artifact", Json::Str(object_sha.clone())),
        ("statement", Json::Str(expected_sha.clone())),
        ("certificate", Json::Str(answer_sha.clone())),
        ("semantics", Json::Str(semantics_sha.clone())),
        ("dependencies", Json::Str(dependency_sha.clone())),
        ("target_manifest", Json::Str(targets_sha.clone())),
        ("engine", Json::Str(engine_sha.clone())),
        ("kernel", Json::Str(kernel_sha.clone())),
    ]);
    let (proof_key, _) = keys::compute_evidence_key(&components, None);

    let mask_json = Json::array(metrics::FOUNDATIONAL_MASK.iter().map(|v| Json::Int(*v)));
    let identity = identity_by_exposure(&request.exposure)
        .ok_or_else(|| "refusing: invalid exposure".to_string())?;
    let observation_fields = Json::object([
        ("task", Json::Str(task.clone())),
        ("status", Json::Str("checked".into())),
        ("answer_sha256", Json::Str(answer_sha.clone())),
        ("axiom_mask_ids", mask_json.clone()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("arch", Json::Str(arch.clone())),
        ("identity", Json::Str(identity.into())),
    ]);
    let observation_sha = keys::observation_identity(&observation_fields)
        .ok_or_else(|| "refusing: observation identity unavailable".to_string())?;
    let verdict_core = Json::object([
        ("status", Json::Str("checked".into())),
        ("axiom_mask_ids", mask_json.clone()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
    ]);
    let verdict_core_sha = keys::verdict_identity(&verdict_core)
        .ok_or_else(|| "refusing: verdict identity unavailable".to_string())?;
    let verdict_fields = Json::object([
        ("status", Json::Str("checked".into())),
        ("axiom_mask_ids", mask_json.clone()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("sha256", Json::Str(verdict_core_sha)),
    ]);

    let configuration_source = Json::object([
        ("arch", Json::Str(arch.clone())),
        ("emission_path", Json::Str(String::new())),
        ("engine", Json::object([("capture_driver", driver.clone())])),
        ("kernel", ctor_info.clone()),
    ]);
    let configuration_sha = keys::configuration_identity(&configuration_source)
        .filter(|value| eu::is_hex64(Some(&value.to_ascii_lowercase())))
        .ok_or_else(|| "refusing: configuration identity unavailable".to_string())?;
    let construction_components = Json::object([
        ("engine", Json::Str(engine_sha.clone())),
        ("configuration", Json::Str(configuration_sha.clone())),
    ]);
    let (construction_key, _) = keys::compute_construction_key(&construction_components, None);
    let verdict_sha_str = verdict_fields
        .get("sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let observation_components = Json::object([
        ("proof_key", Json::Str(proof_key.clone())),
        ("construction_key", Json::Str(construction_key.clone())),
        ("observation_sha256", Json::Str(observation_sha.clone())),
        ("transcript_sha256", Json::Str(transcript_sha.clone())),
        ("verdict", Json::Str(verdict_sha_str)),
    ]);
    let (observation_key, _) = keys::compute_observation_key(&observation_components, None);
    for (label, value) in [
        ("K_proof", &proof_key),
        ("K_construction", &construction_key),
        ("K_observation", &observation_key),
    ] {
        if !eu::is_hex64(Some(value)) {
            return Err(format!("refusing: {label} unavailable"));
        }
    }

    // ---- adjudication binding ----------------------------------------------
    let (adjudication_entry, adjudication_problems) = adj::adjudication_event_entry(
        &radj::rel(&capture_log_gz),
        &text,
        task,
        &answer_sha,
        &expected_sha,
        &object_sha,
        &statement_file_sha,
        &adjudicator_sha,
    );
    if !adjudication_problems.is_empty() {
        return Err(format!(
            "refusing: adjudication event mismatch: {}",
            adjudication_problems.join("; ")
        ));
    }
    let adjudication_entry =
        adjudication_entry.ok_or_else(|| "refusing: adjudication event unavailable".to_string())?;

    let verdict_line = adj::parse_verdict_line(&text)
        .ok_or_else(|| "refusing: capture log has no verdict line".to_string())?;

    let peaks = parse_peak_lines(&text);
    let peak_lines: Vec<Json> = peaks
        .iter()
        .map(|(sampled, vmhwm)| {
            Json::object([
                ("sampled_group_peak_rss_kb", Json::Int(*sampled)),
                ("max_process_vmhwm_kb", Json::Int(*vmhwm)),
            ])
        })
        .collect();

    let captured_mtime_secs = fs::metadata(&capture_log)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let captured_at = eu::utc_iso_from_unix(captured_mtime_secs);
    let built_at = eu::now_utc_iso();

    let audit_path = root.join("research/receipts/xcii329-accepted-identity-audit.json");
    let audit_row = fs::read(&audit_path)
        .ok()
        .and_then(|bytes| json::parse(&bytes).ok())
        .and_then(|doc| {
            doc.get("tasks").and_then(Json::as_array).and_then(|rows| {
                rows.iter()
                    .find(|row| row.get_str("task") == Some(task.as_str()))
                    .cloned()
            })
        })
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let audit_answer_sha = json_lower_or_empty(audit_row.get("answer_sha256"));

    let statement_source = expected
        .get("statement_source")
        .cloned()
        .unwrap_or_default();
    let exposure_record = {
        let trimmed = request.exposure_record.trim();
        if trimmed.is_empty() {
            Json::Null
        } else {
            Json::Str(trimmed.to_string())
        }
    };
    let audit_answer_or_none = if audit_answer_sha.is_empty() {
        Json::Null
    } else {
        Json::Str(audit_answer_sha.clone())
    };
    let audit_same = if audit_answer_sha.is_empty() {
        Json::Null
    } else {
        Json::Bool(audit_answer_sha == answer_sha)
    };
    let verdict_theorem = verdict_line.get("theorem").cloned().unwrap_or(Json::Null);
    let verdict_conclusion = json_lower_or_empty(verdict_line.get("conclusion_sha256"));
    let verdict_object = json_lower_or_empty(verdict_line.get("object_sha256"));

    let document = Json::object([
        ("schema", Json::Str(BOUND_OBSERVATION_SCHEMA.into())),
        ("task", Json::Str(task.clone())),
        ("arch", Json::Str(arch.clone())),
        ("exposure", Json::Str(request.exposure.clone())),
        ("exposure_record", exposure_record),
        ("adjudicated_at_utc", Json::Str(captured_at.clone())),
        (
            "command",
            Json::Str(
                "reconstructed-from-sealed-capture (no invocation line in the capture log)".into(),
            ),
        ),
        ("workdir", Json::Str(radj::rel(&workdir))),
        (
            "resource",
            Json::object([
                ("source", Json::Str("historical capture log".into())),
                ("cap", Json::Str(request.cap.clone())),
                ("timeout_s", Json::Int(request.timeout)),
                ("peak_lines", Json::Arr(peak_lines)),
            ]),
        ),
        (
            "artifact",
            radj::entry(
                &artifact_path,
                &[
                    ("role", Json::Str("compiled-object".into())),
                    ("source", Json::Str(artifact_source)),
                ],
            )?,
        ),
        (
            "statement",
            radj::entry(
                &statement_path,
                &[
                    ("role", Json::Str("specification-statement".into())),
                    ("file_sha256", Json::Str(statement_file_sha.clone())),
                    ("source", Json::Str(statement_source)),
                    ("capture_source", Json::Str(radj::rel(&statement_path_src))),
                    (
                        "expected_statement_sha256",
                        Json::Str(expected_sha.clone()),
                    ),
                ],
            )?,
        ),
        (
            "certificate",
            radj::entry(
                &answer_path,
                &[
                    ("role", Json::Str("answer-certificate".into())),
                    ("emission_path", Json::Str(String::new())),
                    ("audit_answer_sha256", Json::Str(audit_answer_sha.clone())),
                    ("origin", Json::Str("sealed-capture".into())),
                    (
                        "emitted",
                        radj::entry(
                            &answer_path,
                            &[
                                ("role", Json::Str("historical-emitter-answer".into())),
                                (
                                    "source",
                                    Json::Str(
                                        ".bench/xcii438/x86.emitter.answer (identical bytes)"
                                            .into(),
                                    ),
                                ),
                            ],
                        )?,
                    ),
                    (
                        "sealed_capture",
                        Json::object([
                            ("answer_fed", Json::Str(radj::rel(&answer_path_src))),
                            ("answer_fed_sha256", Json::Str(answer_sha.clone())),
                        ]),
                    ),
                ],
            )?,
        ),
        ("certificate_origin", Json::Str("sealed-capture".into())),
        (
            "semantics",
            radj::entry(
                &semantics_path,
                &[("role", Json::Str("isa-semantics-model".into()))],
            )?,
        ),
        (
            "dependencies",
            Json::object([
                ("axiom_mask_ids", mask_json.clone()),
                ("nhyps", Json::Int(0)),
                ("nfrees", Json::Int(0)),
                ("sha256", Json::Str(dependency_sha)),
            ]),
        ),
        (
            "target_manifest",
            radj::entry(
                &targets_path,
                &[("role", Json::Str("frozen-target-manifest".into()))],
            )?,
        ),
        (
            "engine",
            Json::object([
                ("identity_sha256", Json::Str(engine_sha.clone())),
                ("doc", engine_doc),
                ("capture_driver", driver.clone()),
            ]),
        ),
        (
            "kernel",
            {
                let mut kernel_map = BTreeMap::new();
                kernel_map.insert("identity_sha256".into(), Json::Str(kernel_sha.clone()));
                kernel_map.insert("doc".into(), kernel_doc);
                if let Some(ctor_map) = ctor_info.as_obj() {
                    for (key, value) in ctor_map {
                        kernel_map.insert(key.clone(), value.clone());
                    }
                }
                Json::Obj(kernel_map)
            },
        ),
        (
            "configuration",
            Json::object([
                ("sha256", Json::Str(configuration_sha.clone())),
                ("source", configuration_source),
            ]),
        ),
        (
            "transcript",
            Json::object([
                ("path", Json::Str(radj::rel(&capture_log_gz))),
                ("encoding", Json::Str("gzip".into())),
                ("bytes", Json::Int(raw.len() as i64)),
                ("sha256", Json::Str(transcript_sha.clone())),
                ("workdir_path", Json::Str(radj::rel(&capture_log))),
                ("verdict_line", verdict_line.clone()),
            ]),
        ),
        ("adjudication", adjudication_entry),
        (
            "construction_binaries",
            Json::object([
                (
                    "adjudicator",
                    engine_binaries
                        .first()
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                (
                    "emitter",
                    Json::object([
                        ("present", Json::Bool(false)),
                        ("name", Json::Str("emitter".into())),
                        ("role", Json::Str("answer-emitter".into())),
                        (
                            "note",
                            Json::Str(format!(
                                "the sealed capture did not record the emitter binary; the certificate is the sealed answer.fed (sha256 {answer_sha})"
                            )),
                        ),
                    ]),
                ),
                ("capture_driver", driver.clone()),
            ]),
        ),
        (
            "verdict",
            Json::object([
                ("status", Json::Str("checked".into())),
                ("theorem", verdict_theorem),
                ("conclusion_sha256", Json::Str(verdict_conclusion)),
                ("object_sha256", Json::Str(verdict_object)),
                ("axiom_mask_ids", mask_json.clone()),
                ("nhyps", Json::Int(0)),
                ("nfrees", Json::Int(0)),
                ("adjudicator_exit", Json::Int(0)),
                ("kernel_exit", Json::Int(0)),
                (
                    "sha256",
                    Json::Str(
                        verdict_fields
                            .get_str("sha256")
                            .unwrap_or("")
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "observation",
            {
                let mut obs_map = observation_fields
                    .as_obj()
                    .cloned()
                    .unwrap_or_default();
                obs_map.insert("sha256".into(), Json::Str(observation_sha.clone()));
                Json::Obj(obs_map)
            },
        ),
        (
            "keys",
            Json::object([
                ("K_proof", Json::Str(proof_key.clone())),
                ("K_construction", Json::Str(construction_key.clone())),
                ("K_observation", Json::Str(observation_key.clone())),
            ]),
        ),
        (
            "audit_identity_split",
            Json::object([
                (
                    "historical_audit_answer_sha256",
                    audit_answer_or_none.clone(),
                ),
                ("replay_answer_sha256", audit_answer_or_none),
                (
                    "sealed_capture_answer_sha256",
                    Json::Str(answer_sha.clone()),
                ),
                ("same", audit_same),
                (
                    "note",
                    Json::Str(
                        "The accepted-identity audit and the replay row name the historical harness answer; the sealed capture adjudicated the emitter-only answer. The certificate here binds the sealed capture's answer. A current-identity audit entry for the emitter-only answer must be produced by the shipped audit tool, not typed here."
                            .into(),
                    ),
                ),
            ]),
        ),
        (
            "reconstruction",
            Json::object([
                (
                    "schema",
                    Json::Str("bound-observation-reconstruction/1".into()),
                ),
                (
                    "method",
                    Json::Str("forensic reconstruction from an existing sealed capture".into()),
                ),
                ("no_new_capture", Json::Bool(true)),
                ("no_hol_run", Json::Bool(true)),
                (
                    "source_capture_log",
                    Json::Str(radj::rel(&capture_log)),
                ),
                (
                    "source_capture_log_sha256",
                    Json::Str(transcript_sha.clone()),
                ),
                (
                    "source_capture_workdir",
                    Json::Str(radj::rel(&workdir)),
                ),
                (
                    "historical_adjudicator",
                    Json::Str(radj::rel(&adjudicator_path)),
                ),
                (
                    "historical_adjudicator_sha256",
                    Json::Str(adjudicator_sha.clone()),
                ),
                ("captured_at_utc", Json::Str(captured_at)),
                ("built_at_utc", Json::Str(built_at)),
                (
                    "manifest_does_not_record",
                    Json::array(
                        [
                            "sealed.exe",
                            "ocamlc",
                            "ocamlopt.byte",
                            "ocamlfind",
                            "cap.sh",
                            "capture_driver",
                        ]
                        .iter()
                        .map(|s| Json::Str((*s).to_string()))
                        .collect::<Vec<_>>(),
                    ),
                ),
                (
                    "note",
                    Json::Str(
                        "Only the adjudicator identity is pinned by the sealed manifest. sealed.exe is the captured runner from the capture workdir; the OCaml tools, cap.sh and the capture driver are the bytes available at forensic build time, recorded as such and reported if they drift."
                            .into(),
                    ),
                ),
            ]),
        ),
    ]);

    let payload = format!("{}\n", gov_util::encode_pretty_sorted(&document, 1, true));
    let record_path = obs_dir.join(&request.record_name);
    fs::write(&record_path, &payload)
        .map_err(|error| format!("refusing: cannot write {}: {error}", record_path.display()))?;
    let mut written = vec![record_path.clone()];
    if request.also_observation_json {
        let canonical = obs_dir.join("observation.json");
        fs::write(&canonical, &payload)
            .map_err(|error| format!("refusing: cannot write {}: {error}", canonical.display()))?;
        written.push(canonical);
    }

    let mut lines = Vec::new();
    lines.push(format!("task {task}"));
    lines.push(format!("record {}", radj::rel(&record_path)));
    for path in &written[1..] {
        lines.push(format!("record {}", radj::rel(path)));
    }
    lines.push(format!("artifact {object_sha}"));
    lines.push(format!("statement_file {statement_file_sha}"));
    lines.push(format!("statement {expected_sha}"));
    lines.push(format!("certificate {answer_sha}"));
    lines.push(format!("semantics {semantics_sha}"));
    lines.push(format!("target_manifest {targets_sha}"));
    lines.push(format!("engine {engine_sha}"));
    lines.push(format!("kernel {kernel_sha}"));
    lines.push(format!("configuration {configuration_sha}"));
    lines.push(format!("transcript {transcript_sha} bytes={}", raw.len()));
    lines.push(format!("adjudicator {adjudicator_sha}"));
    lines.push(format!("K_proof {proof_key}"));
    lines.push(format!("K_construction {construction_key}"));
    lines.push(format!("K_observation {observation_key}"));
    lines.push(format!(
        "audit_answer {}",
        if audit_answer_sha.is_empty() {
            "-".to_string()
        } else {
            audit_answer_sha.clone()
        }
    ));
    lines.push(format!(
        "audit_identity_same {}",
        if audit_answer_sha == answer_sha {
            "True"
        } else {
            "False"
        }
    ));
    Ok((document, lines, written))
}

/// Build the record and print the tool's summary lines.
pub fn build(request: &BuildRequest) -> Result<(), BuildError> {
    let (_, lines, _) = build_document(request).map_err(BuildError::Refused)?;
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// CLI mirroring `tools/bound_observation_from_capture.py`.
pub fn run_cli(argv: &[String], _repo_root: &Path) -> i32 {
    let mut request = BuildRequest::defaults();
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    let mut index = 0;
    let value_flags = [
        "--task",
        "--capture-workdir",
        "--capture-log",
        "--capture-log-sha256",
        "--observation-dir",
        "--adjudicator",
        "--object",
        "--statement",
        "--answer",
        "--exposure",
        "--exposure-record",
        "--record-name",
        "--hol-dir",
        "--library-dir",
        "--semantics-root",
        "--target-manifest",
        "--frozen",
        "--cap",
        "--timeout",
    ];
    while index < argv.len() {
        let token = &argv[index];
        if token == "--also-observation-json" {
            request.also_observation_json = true;
        } else if value_flags.contains(&token.as_str()) {
            index += 1;
            if index >= argv.len() {
                eprintln!("bound_observation: error: argument {token}: expected one argument");
                return 2;
            }
            values.insert(token.clone(), argv[index].clone());
        } else {
            eprintln!("bound_observation: error: unrecognized argument {token}");
            return 2;
        }
        index += 1;
    }
    let required = [
        "--task",
        "--capture-workdir",
        "--capture-log",
        "--observation-dir",
        "--adjudicator",
        "--object",
        "--statement",
        "--answer",
        "--exposure",
    ];
    for flag in required {
        if !values.contains_key(flag) {
            eprintln!("bound_observation: error: the following arguments are required: {flag}");
            return 2;
        }
    }
    request.task = values["--task"].clone();
    request.capture_workdir = values["--capture-workdir"].clone();
    request.capture_log = values["--capture-log"].clone();
    request.capture_log_sha256 = values
        .get("--capture-log-sha256")
        .cloned()
        .unwrap_or_default();
    request.observation_dir = values["--observation-dir"].clone();
    request.adjudicator = values["--adjudicator"].clone();
    request.object = values["--object"].clone();
    request.statement = values["--statement"].clone();
    request.answer = values["--answer"].clone();
    request.exposure = values["--exposure"].clone();
    if !EXPOSURE_VALUES.contains(&request.exposure.as_str()) {
        eprintln!(
            "bound_observation: error: argument --exposure: invalid choice: {} (choose from {})",
            gov_util::py_repr(&request.exposure),
            EXPOSURE_VALUES.join(", ")
        );
        return 2;
    }
    if let Some(value) = values.get("--exposure-record") {
        request.exposure_record = value.clone();
    }
    if let Some(value) = values.get("--record-name") {
        request.record_name = value.clone();
    }
    if let Some(value) = values.get("--hol-dir") {
        request.hol_dir = value.clone();
    }
    if let Some(value) = values.get("--library-dir") {
        request.library_dir = value.clone();
    }
    if let Some(value) = values.get("--semantics-root") {
        request.semantics_root = value.clone();
    }
    if let Some(value) = values.get("--target-manifest") {
        request.target_manifest = value.clone();
    }
    if let Some(value) = values.get("--frozen") {
        request.frozen = value.clone();
    }
    if let Some(value) = values.get("--cap") {
        request.cap = value.clone();
    }
    if let Some(value) = values.get("--timeout") {
        match value.parse::<i64>() {
            Ok(parsed) => request.timeout = parsed,
            Err(_) => {
                eprintln!(
                    "bound_observation: error: argument --timeout: invalid int value: {}",
                    gov_util::py_repr(value)
                );
                return 2;
            }
        }
    }
    match build_document(&request) {
        Ok((_, lines, _)) => {
            for line in lines {
                println!("{line}");
            }
            0
        }
        Err(message) => {
            eprintln!("{message}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_digest_and_exposure_helpers() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-bound-obs-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.txt"),
            "task=x86.a.T\narch=x86\nobject=foo.o sha256=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nobject=final.o\n",
        )
        .unwrap();
        let manifest = parse_manifest(&dir).unwrap();
        assert_eq!(manifest.get("task").map(String::as_str), Some("x86.a.T"));
        assert_eq!(manifest.get("object").map(String::as_str), Some("final.o"));
        assert_eq!(
            digest_of(
                "foo sha256=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            ),
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        );
        assert_eq!(digest_of("no digest"), "");
        assert_eq!(
            identity_by_exposure("clean-object"),
            Some("sealed-capture-adjudication")
        );
        assert_eq!(
            identity_by_exposure("development-exposed"),
            Some("sealed-capture-adjudication/dev-exposed")
        );
        assert_eq!(identity_by_exposure("bogus"), None);
        let peaks = parse_peak_lines(
            "cap.sh: group=123 rc=0 sampled_group_peak_rss_kb=456 max_process_vmhwm_kb=789\n",
        );
        assert_eq!(peaks, vec![(456, 789)]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_refuses_before_writing_on_manifest_task_mismatch() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-bound-build-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("manifest.txt"), "task=x86.a.OTHER\narch=x86\n").unwrap();
        let log = dir.join("capture.log");
        fs::write(&log, "log").unwrap();
        let obs = dir.join("obs");
        let request = BuildRequest {
            task: "x86.a.T".into(),
            capture_workdir: dir.to_string_lossy().into_owned(),
            capture_log: log.to_string_lossy().into_owned(),
            observation_dir: obs.to_string_lossy().into_owned(),
            exposure: "unknown".into(),
            ..BuildRequest::defaults()
        };
        let error = build_document(&request).unwrap_err();
        assert!(error.contains("manifest task"), "{error}");
        assert!(!obs.join("bound-observation.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
