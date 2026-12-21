//! Project-local CLI config and named profiles (T11.130.4/.9).
//! JSON format (`.tekmerion/config.json`, schema `tekmerion.config/1`); no
//! external config crate. **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::observability::OutputFormat;

pub const CONFIG_SCHEMA: &str = "tekmerion.config/1";
pub const CONFIG_PATH: &str = ".tekmerion/config.json";
pub const CONFIG_ENV: &str = "TEKMERION_CONFIG";
pub const PROFILE_ENV: &str = "TEKMERION_PROFILE";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

impl ColorChoice {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(ColorChoice::Auto),
            "always" | "on" | "yes" => Some(ColorChoice::Always),
            "never" | "off" | "no" => Some(ColorChoice::Never),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ColorChoice::Auto => "auto",
            ColorChoice::Always => "always",
            ColorChoice::Never => "never",
        }
    }

    pub fn override_bool(self) -> Option<bool> {
        match self {
            ColorChoice::Auto => None,
            ColorChoice::Always => Some(true),
            ColorChoice::Never => Some(false),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProfileSettings {
    pub format: Option<OutputFormat>,
    pub verbose: Option<bool>,
    pub quiet: Option<bool>,
    pub color: Option<ColorChoice>,
    pub ascii: Option<bool>,
    pub reduced_motion: Option<bool>,
    pub state_dir: Option<String>,
    pub timeout_ms: Option<u64>,
    pub memory_limit_bytes: Option<u64>,
    pub stall_ms: Option<u64>,
    pub notify: Option<bool>,
    pub profile_name: Option<String>,
}

impl ProfileSettings {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "format".into(),
            self.format
                .map(|f| Json::Str(f.as_str().to_string()))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "verbose".into(),
            self.verbose.map(Json::Bool).unwrap_or(Json::Null),
        );
        map.insert(
            "quiet".into(),
            self.quiet.map(Json::Bool).unwrap_or(Json::Null),
        );
        map.insert(
            "color".into(),
            self.color
                .map(|c| Json::Str(c.as_str().to_string()))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "ascii".into(),
            self.ascii.map(Json::Bool).unwrap_or(Json::Null),
        );
        map.insert(
            "reduced_motion".into(),
            self.reduced_motion.map(Json::Bool).unwrap_or(Json::Null),
        );
        map.insert(
            "state_dir".into(),
            self.state_dir.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert(
            "timeout_ms".into(),
            self.timeout_ms
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "memory_limit_bytes".into(),
            self.memory_limit_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "stall_ms".into(),
            self.stall_ms
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "notify".into(),
            self.notify.map(Json::Bool).unwrap_or(Json::Null),
        );
        Json::Obj(map)
    }
}

#[derive(Clone, Debug)]
pub struct LoadedConfig {
    pub path: Option<PathBuf>,
    pub schema: Option<String>,
    pub default_profile: Option<String>,
    pub profiles: BTreeMap<String, ProfileSettings>,
}

impl LoadedConfig {
    pub fn empty() -> Self {
        LoadedConfig {
            path: None,
            schema: None,
            default_profile: None,
            profiles: BTreeMap::new(),
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "path".into(),
            self.path
                .as_ref()
                .map(|p| Json::Str(p.to_string_lossy().into_owned()))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "schema".into(),
            self.schema.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert(
            "default_profile".into(),
            self.default_profile
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        let mut profiles = BTreeMap::new();
        for (name, settings) in &self.profiles {
            profiles.insert(name.clone(), settings.to_json());
        }
        map.insert("profiles".into(), Json::Obj(profiles));
        Json::Obj(map)
    }
}

pub fn resolve_config_path(
    repo_root: &Path,
    explicit: Option<&str>,
) -> Result<Option<PathBuf>, String> {
    if let Some(path) = explicit {
        let path = PathBuf::from(path);
        let resolved = if path.is_absolute() {
            path
        } else {
            repo_root.join(path)
        };
        if !resolved.is_file() {
            return Err(format!("config file not found: {}", resolved.display()));
        }
        return Ok(Some(resolved));
    }
    if let Ok(value) = std::env::var(CONFIG_ENV) {
        if !value.trim().is_empty() {
            let path = PathBuf::from(value);
            let resolved = if path.is_absolute() {
                path
            } else {
                repo_root.join(path)
            };
            if !resolved.is_file() {
                return Err(format!(
                    "config file from {CONFIG_ENV} not found: {}",
                    resolved.display()
                ));
            }
            return Ok(Some(resolved));
        }
    }
    let default_path = repo_root.join(CONFIG_PATH);
    if default_path.is_file() {
        return Ok(Some(default_path));
    }
    Ok(None)
}

pub fn load_config(repo_root: &Path, explicit: Option<&str>) -> Result<LoadedConfig, String> {
    let Some(path) = resolve_config_path(repo_root, explicit)? else {
        return Ok(LoadedConfig::empty());
    };
    let bytes = fs::read(&path)
        .map_err(|error| format!("cannot read config {}: {error}", path.display()))?;
    let value = json::parse(&bytes)
        .map_err(|error| format!("config {} is not valid JSON: {error}", path.display()))?;
    let obj = value
        .as_obj()
        .ok_or_else(|| format!("config {} must be a JSON object", path.display()))?;
    let schema = obj.get("schema").and_then(Json::as_str).map(str::to_string);
    if let Some(schema) = &schema {
        if schema != CONFIG_SCHEMA {
            return Err(format!(
                "config schema must be {CONFIG_SCHEMA:?}, got {schema:?}"
            ));
        }
    }
    let default_profile = obj
        .get("default_profile")
        .and_then(Json::as_str)
        .map(str::to_string);
    let mut profiles = BTreeMap::new();
    if let Some(Json::Obj(entries)) = obj.get("profiles") {
        for (name, value) in entries {
            profiles.insert(name.clone(), parse_profile(name, value)?);
        }
    }
    if let Some(default) = &default_profile {
        if !profiles.contains_key(default) {
            return Err(format!(
                "default_profile {default:?} is not declared in profiles ({})",
                profiles.keys().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
    }
    Ok(LoadedConfig {
        path: Some(path),
        schema,
        default_profile,
        profiles,
    })
}

fn parse_profile(name: &str, value: &Json) -> Result<ProfileSettings, String> {
    let obj = value
        .as_obj()
        .ok_or_else(|| format!("profile {name:?} must be an object"))?;
    let mut settings = ProfileSettings::default();
    settings.profile_name = Some(name.to_string());
    if let Some(value) = obj.get("format") {
        let text = value
            .as_str()
            .ok_or_else(|| format!("profile {name:?}.format must be a string"))?;
        settings.format = Some(
            OutputFormat::parse(text)
                .ok_or_else(|| format!("profile {name:?}.format must be human|json|ndjson"))?,
        );
    }
    for (field, slot) in [
        ("verbose", &mut settings.verbose),
        ("quiet", &mut settings.quiet),
        ("ascii", &mut settings.ascii),
        ("reduced_motion", &mut settings.reduced_motion),
        ("notify", &mut settings.notify),
    ] {
        if let Some(value) = obj.get(field) {
            let flag = match value {
                Json::Bool(flag) => *flag,
                _ => return Err(format!("profile {name:?}.{field} must be a boolean")),
            };
            *slot = Some(flag);
        }
    }
    if let Some(value) = obj.get("color") {
        let text = value
            .as_str()
            .ok_or_else(|| format!("profile {name:?}.color must be a string"))?;
        settings.color = Some(
            ColorChoice::parse(text)
                .ok_or_else(|| format!("profile {name:?}.color must be auto|always|never"))?,
        );
    }
    if let Some(value) = obj.get("state_dir") {
        if let Some(text) = value.as_str() {
            if !text.is_empty() {
                settings.state_dir = Some(text.to_string());
            }
        } else if !matches!(value, Json::Null) {
            return Err(format!("profile {name:?}.state_dir must be a string"));
        }
    }
    for (field, slot) in [
        ("timeout_ms", &mut settings.timeout_ms),
        ("memory_limit_bytes", &mut settings.memory_limit_bytes),
        ("stall_ms", &mut settings.stall_ms),
    ] {
        if let Some(value) = obj.get(field) {
            match value {
                Json::Null => {}
                Json::Num(n) if *n >= 0.0 && n.fract() == 0.0 => *slot = Some(*n as u64),
                Json::Int(n) if *n >= 0 => *slot = Some(*n as u64),
                Json::UInt(n) => *slot = Some(*n),
                _ => {
                    return Err(format!(
                        "profile {name:?}.{field} must be a non-negative integer or null"
                    ))
                }
            }
        }
    }
    Ok(settings)
}

pub fn select_profile(
    config: &LoadedConfig,
    explicit_profile: Option<&str>,
) -> Result<(String, ProfileSettings), String> {
    let requested = explicit_profile
        .map(str::to_string)
        .or_else(|| {
            std::env::var(PROFILE_ENV)
                .ok()
                .filter(|v| !v.trim().is_empty())
        })
        .or_else(|| config.default_profile.clone())
        .unwrap_or_else(|| "default".to_string());
    if let Some(settings) = config.profiles.get(&requested) {
        return Ok((requested, settings.clone()));
    }
    if explicit_profile.is_some() || std::env::var(PROFILE_ENV).is_ok() {
        let available: Vec<String> = config.profiles.keys().cloned().collect();
        return Err(format!(
            "profile {requested:?} is not declared in {} (available: {})",
            config
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "config".to_string()),
            if available.is_empty() {
                "none".to_string()
            } else {
                available.join(", ")
            }
        ));
    }
    Ok((requested, ProfileSettings::default()))
}

pub fn env_diagnostics() -> Json {
    let names = [
        "TEKMERION_STATE_DIR",
        "TEKMERION_CONFIG",
        "TEKMERION_PROFILE",
        "TEKMERION_ASCII",
        "TEKMERION_THEME",
        "TEKMERION_REDUCED_MOTION",
        "TEKMERION_CANCEL_GRACE_MS",
        "TEKMERION_TEST_PHASE_DELAY_MS",
        "TEKMERION_REFCHECK",
        "TEKMERION_ADJUDICATE",
        "TEKMERION_CEGIS",
        "TEKMERION_OBLIGATIONS",
        "NO_COLOR",
        "CI",
        "COLUMNS",
    ];
    let mut map = BTreeMap::new();
    for name in names {
        map.insert(
            name.to_string(),
            match std::env::var(name) {
                Ok(value) => Json::Str(value),
                Err(_) => Json::Null,
            },
        );
    }
    Json::Obj(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_named_profile_and_rejects_unknown_profile() {
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-config-test-{}-{}",
            std::process::id(),
            crate::tools::proc::now_unix_ms()
        ));
        fs::create_dir_all(dir.join(".tekmerion")).unwrap();
        fs::write(
            dir.join(CONFIG_PATH),
            r#"{"schema":"tekmerion.config/1","default_profile":"quiet","profiles":{"quiet":{"format":"json","quiet":true,"color":"never","timeout_ms":1500},"ascii":{"ascii":true,"reduced_motion":true}}}"#,
        )
        .unwrap();
        let config = load_config(&dir, None).unwrap();
        assert_eq!(config.default_profile.as_deref(), Some("quiet"));
        let (name, settings) = select_profile(&config, None).unwrap();
        assert_eq!(name, "quiet");
        assert_eq!(settings.format, Some(OutputFormat::Json));
        assert_eq!(settings.quiet, Some(true));
        assert_eq!(settings.timeout_ms, Some(1500));
        assert_eq!(settings.color, Some(ColorChoice::Never));
        let (name, settings) = select_profile(&config, Some("ascii")).unwrap();
        assert_eq!(name, "ascii");
        assert_eq!(settings.ascii, Some(true));
        assert!(select_profile(&config, Some("missing")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
