//! Adaptive runtime estimation with persisted local execution profiles
//! (T11.130.3). **Not on the verdict path.**
//!
//! The estimator never invents a duration. With no history it returns
//! `unavailable` and null bounds; with one or two samples it returns `learning`;
//! intervals are the observed quantiles (bounded, widened for tiny samples) and
//! confidence rises only as samples accumulate and the spread stays bounded.
//! Profiles are bounded to `MAX_SAMPLES` per operation/target class so state
//! cannot grow without limit.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::execution_event::Confidence;
use crate::tools::json::{self, Json};

pub const PROFILE_SCHEMA: &str = "tekmerion.run-profiles/1";
pub const ESTIMATE_SCHEMA: &str = "tekmerion.runtime-estimate/1";
pub const MAX_SAMPLES: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub duration_ms: f64,
    pub input_bytes: u64,
    pub success: bool,
    pub error_code: Option<String>,
    pub recorded_unix_ms: u64,
    pub predicted_ms: Option<f64>,
    /// Measured process peak RSS for this run, when the platform exposed it.
    /// Absent (None) on old profile records and when /proc was unreadable.
    pub peak_memory_bytes: Option<u64>,
    /// Real per-phase elapsed measurements recorded from checker stages/roles.
    /// Empty when the run recorded no per-phase timing.
    pub phase_durations_ms: BTreeMap<String, f64>,
    /// Real cache reuse counters for this run, when the operation has a cache.
    pub cache_hits: Option<u64>,
    pub cache_misses: Option<u64>,
}

impl Sample {
    pub fn outcome_class(&self) -> &'static str {
        if self.success {
            return "success";
        }
        let code = self.error_code.as_deref().unwrap_or("");
        if code.starts_with("resource-exhausted") {
            "resource_exhausted"
        } else if matches!(code, "paused" | "interrupted" | "terminated") {
            "interrupted"
        } else {
            "failure"
        }
    }

    pub fn is_paused(&self) -> bool {
        self.error_code.as_deref() == Some("paused")
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("duration_ms".into(), Json::Num(self.duration_ms));
        map.insert("input_bytes".into(), Json::Num(self.input_bytes as f64));
        map.insert("success".into(), Json::Bool(self.success));
        map.insert(
            "error_code".into(),
            self.error_code.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert(
            "recorded_unix_ms".into(),
            Json::Num(self.recorded_unix_ms as f64),
        );
        map.insert(
            "predicted_ms".into(),
            self.predicted_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "peak_memory_bytes".into(),
            self.peak_memory_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        let mut phases = BTreeMap::new();
        for (phase, ms) in &self.phase_durations_ms {
            phases.insert(phase.clone(), Json::Num(*ms));
        }
        map.insert("phase_durations_ms".into(), Json::Obj(phases));
        map.insert(
            "cache_hits".into(),
            self.cache_hits
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "cache_misses".into(),
            self.cache_misses
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        Json::Obj(map)
    }

    pub fn from_json(value: &Json) -> Option<Self> {
        let obj = value.as_obj()?;
        let mut phase_durations_ms = BTreeMap::new();
        if let Some(Json::Obj(phases)) = obj.get("phase_durations_ms") {
            for (phase, ms) in phases {
                if let Some(number) = ms.as_f64() {
                    if number.is_finite() && number >= 0.0 {
                        phase_durations_ms.insert(phase.clone(), number);
                    }
                }
            }
        }
        Some(Sample {
            duration_ms: match obj.get("duration_ms") {
                Some(Json::Num(n)) => *n,
                Some(other) => other.as_f64()?,
                None => return None,
            },
            input_bytes: obj.get("input_bytes").and_then(Json::as_u64).unwrap_or(0),
            success: matches!(obj.get("success"), Some(Json::Bool(true))),
            error_code: obj
                .get("error_code")
                .and_then(Json::as_str)
                .map(str::to_string),
            recorded_unix_ms: obj
                .get("recorded_unix_ms")
                .and_then(Json::as_u64)
                .unwrap_or(0),
            predicted_ms: match obj.get("predicted_ms") {
                Some(Json::Num(n)) if n.is_finite() => Some(*n),
                Some(other) => other.as_f64().filter(|n| n.is_finite()),
                _ => None,
            },
            peak_memory_bytes: obj.get("peak_memory_bytes").and_then(Json::as_u64),
            phase_durations_ms,
            cache_hits: obj.get("cache_hits").and_then(Json::as_u64),
            cache_misses: obj.get("cache_misses").and_then(Json::as_u64),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Calibration {
    /// Exponential moving average of `actual / predicted` ratios observed on
    /// prior-based predictions. 1.0 means "no evidence of bias yet".
    pub factor: f64,
    pub observations: u64,
    /// Mean absolute relative error of recorded predictions, if any.
    pub mean_abs_relative_error: Option<f64>,
    sum_abs_relative_error: f64,
}

impl Calibration {
    fn new() -> Self {
        Calibration {
            factor: 1.0,
            observations: 0,
            mean_abs_relative_error: None,
            sum_abs_relative_error: 0.0,
        }
    }

    fn observe(&mut self, predicted_ms: f64, actual_ms: f64) {
        if !predicted_ms.is_finite()
            || predicted_ms <= 0.0
            || !actual_ms.is_finite()
            || actual_ms <= 0.0
        {
            return;
        }
        let ratio = (actual_ms / predicted_ms).clamp(0.25, 4.0);
        // Multiplicative correction: the observation's prediction already
        // carries the current factor, so factor *= actual/predicted yields the
        // corrected factor for the underlying model (a correct prediction,
        // ratio 1, leaves the factor unchanged).
        if self.observations == 0 {
            self.factor = ratio;
        } else {
            self.factor = (self.factor * ratio).clamp(0.25, 4.0);
        }
        self.observations += 1;
        self.sum_abs_relative_error += ((actual_ms - predicted_ms) / predicted_ms).abs();
        self.mean_abs_relative_error = Some(self.sum_abs_relative_error / self.observations as f64);
    }

    fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("factor".into(), Json::Num(self.factor));
        map.insert("observations".into(), Json::Num(self.observations as f64));
        map.insert(
            "mean_abs_relative_error".into(),
            self.mean_abs_relative_error
                .map(Json::Num)
                .unwrap_or(Json::Null),
        );
        Json::Obj(map)
    }

    fn from_json(value: &Json) -> Self {
        let mut calibration = Calibration::new();
        if let Some(obj) = value.as_obj() {
            if let Some(Json::Num(factor)) = obj.get("factor") {
                calibration.factor = factor.clamp(0.25, 4.0);
            }
            if let Some(Json::Num(observations)) = obj.get("observations") {
                calibration.observations = *observations as u64;
            }
            if let Some(Json::Num(error)) = obj.get("mean_abs_relative_error") {
                calibration.mean_abs_relative_error = Some(error.max(0.0));
                calibration.sum_abs_relative_error =
                    error.max(0.0) * calibration.observations as f64;
            }
        }
        calibration
    }
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub operation: String,
    pub target_class: String,
    pub samples: Vec<Sample>,
    pub successes: u64,
    pub failures: u64,
    pub error_counts: BTreeMap<String, u64>,
    pub calibration: Calibration,
}

impl Profile {
    fn new(operation: &str, target_class: &str) -> Self {
        Profile {
            operation: operation.to_string(),
            target_class: target_class.to_string(),
            samples: Vec::new(),
            successes: 0,
            failures: 0,
            error_counts: BTreeMap::new(),
            calibration: Calibration::new(),
        }
    }

    fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("operation".into(), Json::Str(self.operation.clone()));
        map.insert("target_class".into(), Json::Str(self.target_class.clone()));
        map.insert(
            "samples".into(),
            Json::Arr(self.samples.iter().map(Sample::to_json).collect()),
        );
        map.insert("successes".into(), Json::Num(self.successes as f64));
        map.insert("failures".into(), Json::Num(self.failures as f64));
        let mut errors = BTreeMap::new();
        for (code, count) in &self.error_counts {
            errors.insert(code.clone(), Json::Num(*count as f64));
        }
        map.insert("error_counts".into(), Json::Obj(errors));
        map.insert("calibration".into(), self.calibration.to_json());
        Json::Obj(map)
    }

    fn from_json(value: &Json) -> Option<Self> {
        let obj = value.as_obj()?;
        let operation = obj.get("operation")?.as_str()?.to_string();
        let target_class = obj.get("target_class")?.as_str()?.to_string();
        let mut samples = Vec::new();
        if let Some(Json::Arr(items)) = obj.get("samples") {
            for item in items {
                if let Some(sample) = Sample::from_json(item) {
                    samples.push(sample);
                }
            }
        }
        let mut error_counts = BTreeMap::new();
        if let Some(Json::Obj(errors)) = obj.get("error_counts") {
            for (code, count) in errors {
                if let Json::Num(n) = count {
                    error_counts.insert(code.clone(), *n as u64);
                }
            }
        }
        Some(Profile {
            operation,
            target_class,
            samples,
            successes: match obj.get("successes") {
                Some(Json::Num(n)) => *n as u64,
                _ => 0,
            },
            failures: match obj.get("failures") {
                Some(Json::Num(n)) => *n as u64,
                _ => 0,
            },
            error_counts,
            calibration: obj
                .get("calibration")
                .map(Calibration::from_json)
                .unwrap_or_else(Calibration::new),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Estimate {
    pub operation: String,
    pub target_class: String,
    pub input_bytes: u64,
    pub sample_count: usize,
    pub lower_ms: Option<f64>,
    pub upper_ms: Option<f64>,
    pub point_ms: Option<f64>,
    pub confidence: Confidence,
    pub calibration_factor: f64,
    pub calibration_observations: u64,
    pub basis: String,
    pub note: Option<String>,
    /// Total profile history including failures, interruptions and resource
    /// exhaustion (the duration interval uses successful samples when present).
    pub history_samples: usize,
    pub successes: u64,
    pub failures: u64,
    pub interrupted: u64,
    pub resource_exhausted: u64,
    pub resource_exhausted_rate: Option<f64>,
    /// Predicted peak RSS from recorded peak-memory samples, if any.
    pub peak_memory_bytes: Option<u64>,
    pub peak_memory_confidence: Confidence,
    pub peak_memory_basis: String,
}

impl Estimate {
    pub fn unavailable(operation: &str, target_class: &str, input_bytes: u64, note: &str) -> Self {
        Estimate {
            operation: operation.to_string(),
            target_class: target_class.to_string(),
            input_bytes,
            sample_count: 0,
            lower_ms: None,
            upper_ms: None,
            point_ms: None,
            confidence: Confidence::Unavailable,
            calibration_factor: 1.0,
            calibration_observations: 0,
            basis: "none".to_string(),
            note: Some(note.to_string()),
            history_samples: 0,
            successes: 0,
            failures: 0,
            interrupted: 0,
            resource_exhausted: 0,
            resource_exhausted_rate: None,
            peak_memory_bytes: None,
            peak_memory_confidence: Confidence::Unavailable,
            peak_memory_basis: "none".to_string(),
        }
    }

    pub fn to_event_eta(&self) -> crate::tools::execution_event::Eta {
        crate::tools::execution_event::Eta {
            lower_ms: self.lower_ms,
            upper_ms: self.upper_ms,
            point_ms: self.point_ms,
            confidence: self.confidence,
            basis: self.basis.clone(),
        }
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("schema".into(), Json::Str(ESTIMATE_SCHEMA.to_string()));
        map.insert("operation".into(), Json::Str(self.operation.clone()));
        map.insert("target_class".into(), Json::Str(self.target_class.clone()));
        map.insert("input_bytes".into(), Json::Num(self.input_bytes as f64));
        map.insert("sample_count".into(), Json::Num(self.sample_count as f64));
        map.insert(
            "lower_ms".into(),
            self.lower_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "upper_ms".into(),
            self.upper_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "point_ms".into(),
            self.point_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "confidence".into(),
            Json::Str(self.confidence.as_str().to_string()),
        );
        map.insert(
            "calibration_factor".into(),
            Json::Num(self.calibration_factor),
        );
        map.insert(
            "calibration_observations".into(),
            Json::Num(self.calibration_observations as f64),
        );
        map.insert("basis".into(), Json::Str(self.basis.clone()));
        map.insert(
            "note".into(),
            self.note.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert(
            "history_samples".into(),
            Json::Num(self.history_samples as f64),
        );
        map.insert("successes".into(), Json::Num(self.successes as f64));
        map.insert("failures".into(), Json::Num(self.failures as f64));
        map.insert("interrupted".into(), Json::Num(self.interrupted as f64));
        map.insert(
            "resource_exhausted".into(),
            Json::Num(self.resource_exhausted as f64),
        );
        map.insert(
            "resource_exhausted_rate".into(),
            self.resource_exhausted_rate
                .map(Json::Num)
                .unwrap_or(Json::Null),
        );
        map.insert(
            "peak_memory_bytes".into(),
            self.peak_memory_bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "peak_memory_confidence".into(),
            Json::Str(self.peak_memory_confidence.as_str().to_string()),
        );
        map.insert(
            "peak_memory_basis".into(),
            Json::Str(self.peak_memory_basis.clone()),
        );
        Json::Obj(map)
    }
}

#[derive(Clone, Debug)]
pub struct PlanEstimate {
    pub steps: Vec<Estimate>,
    pub total_lower_ms: Option<f64>,
    pub total_upper_ms: Option<f64>,
    pub confidence: Confidence,
    pub note: String,
}

impl PlanEstimate {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "schema".into(),
            Json::Str("tekmerion.plan-estimate/1".to_string()),
        );
        map.insert(
            "steps".into(),
            Json::Arr(self.steps.iter().map(Estimate::to_json).collect()),
        );
        map.insert(
            "total_lower_ms".into(),
            self.total_lower_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "total_upper_ms".into(),
            self.total_upper_ms.map(Json::Num).unwrap_or(Json::Null),
        );
        map.insert(
            "confidence".into(),
            Json::Str(self.confidence.as_str().to_string()),
        );
        map.insert("note".into(), Json::Str(self.note.clone()));
        Json::Obj(map)
    }
}

#[derive(Clone, Debug)]
pub struct ProfileStore {
    pub profiles: BTreeMap<String, Profile>,
    pub max_samples: usize,
}

impl Default for ProfileStore {
    fn default() -> Self {
        ProfileStore {
            profiles: BTreeMap::new(),
            max_samples: MAX_SAMPLES,
        }
    }
}

impl ProfileStore {
    fn key(operation: &str, target_class: &str) -> String {
        format!("{operation}|{target_class}")
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let bytes = fs::read(path)
            .map_err(|error| format!("cannot read profile store {}: {error}", path.display()))?;
        let value = json::parse(&bytes)
            .map_err(|error| format!("profile store {} is not JSON: {error}", path.display()))?;
        Self::from_json(&value)
    }

    pub fn from_json(value: &Json) -> Result<Self, String> {
        let obj = value
            .as_obj()
            .ok_or_else(|| "profile store is not an object".to_string())?;
        if let Some(schema) = obj.get("schema").and_then(Json::as_str) {
            if schema != PROFILE_SCHEMA {
                return Err(format!("unexpected profile schema {schema:?}"));
            }
        }
        let max_samples = match obj.get("max_samples") {
            Some(Json::Num(n)) if *n >= 1.0 => (*n as usize).min(1024),
            _ => MAX_SAMPLES,
        };
        let mut profiles = BTreeMap::new();
        if let Some(Json::Obj(map)) = obj.get("profiles") {
            for (key, value) in map {
                if let Some(profile) = Profile::from_json(value) {
                    profiles.insert(key.clone(), profile);
                }
            }
        }
        Ok(ProfileStore {
            profiles,
            max_samples,
        })
    }

    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("schema".into(), Json::Str(PROFILE_SCHEMA.to_string()));
        map.insert("max_samples".into(), Json::Num(self.max_samples as f64));
        let mut profiles = BTreeMap::new();
        for (key, profile) in &self.profiles {
            profiles.insert(key.clone(), profile.to_json());
        }
        map.insert("profiles".into(), Json::Obj(profiles));
        Json::Obj(map)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        crate::tools::execution_event::write_json_atomic(path, &self.to_json())
    }

    pub fn profile(&self, operation: &str, target_class: &str) -> Option<&Profile> {
        self.profiles.get(&Self::key(operation, target_class))
    }

    /// Record a completed run. The profile history is trimmed to
    /// `max_samples`, so persisted state stays bounded.
    pub fn record_outcome(&mut self, operation: &str, target_class: &str, sample: Sample) {
        let key = Self::key(operation, target_class);
        let max_samples = self.max_samples;
        let profile = self
            .profiles
            .entry(key)
            .or_insert_with(|| Profile::new(operation, target_class));
        if sample.success {
            profile.successes = profile.successes.saturating_add(1);
        } else {
            profile.failures = profile.failures.saturating_add(1);
            if let Some(code) = &sample.error_code {
                *profile.error_counts.entry(code.clone()).or_insert(0) += 1;
            }
        }
        if let Some(predicted) = sample.predicted_ms {
            // Calibrate from every completed attempt, including interrupted and
            // resource-exhausted runs (paused runs stop by request, not by
            // outcome, and are excluded). The interval estimator still prefers
            // successful samples when they exist; the outcome counters below
            // make failed/interrupted history visible instead of discarding it.
            if !sample.is_paused() {
                profile.calibration.observe(predicted, sample.duration_ms);
            }
        }
        profile.samples.push(sample);
        if profile.samples.len() > max_samples {
            let excess = profile.samples.len() - max_samples;
            profile.samples.drain(0..excess);
        }
    }

    pub fn estimate(&self, operation: &str, target_class: &str, input_bytes: u64) -> Estimate {
        let Some(profile) = self.profile(operation, target_class) else {
            return Estimate::unavailable(
                operation,
                target_class,
                input_bytes,
                "no historical profile for this operation/target class; ETA withheld",
            );
        };
        if profile.samples.is_empty() {
            return Estimate::unavailable(
                operation,
                target_class,
                input_bytes,
                "profile exists but has no recorded durations; ETA withheld",
            );
        }

        // Prefer samples whose input size is comparable (within a factor of 2
        // either way). Fall back to the whole history when there are fewer
        // than two comparable samples; the basis string says which was used.
        let matched: Vec<&Sample> = if input_bytes > 0 {
            profile
                .samples
                .iter()
                .filter(|sample| {
                    sample.input_bytes > 0
                        && ratio_within(sample.input_bytes as f64, input_bytes as f64, 2.0)
                })
                .collect()
        } else {
            Vec::new()
        };
        let (selected, basis): (Vec<&Sample>, String) = if matched.len() >= 2 {
            let len = matched.len();
            (
                matched,
                format!("history:size-matched({len} of {})", profile.samples.len()),
            )
        } else {
            (
                profile.samples.iter().collect(),
                format!("history:all({})", profile.samples.len()),
            )
        };

        let successful: Vec<f64> = selected
            .iter()
            .filter(|sample| {
                sample.success && sample.duration_ms.is_finite() && sample.duration_ms >= 0.0
            })
            .map(|sample| sample.duration_ms)
            .collect();
        let all: Vec<f64> = selected
            .iter()
            .filter(|sample| sample.duration_ms.is_finite() && sample.duration_ms >= 0.0)
            .map(|sample| sample.duration_ms)
            .collect();
        let (mut durations, used_failures) = if !successful.is_empty() {
            (successful, false)
        } else {
            (all, true)
        };
        if durations.is_empty() {
            return Estimate::unavailable(
                operation,
                target_class,
                input_bytes,
                "recorded samples contain no finite durations; ETA withheld",
            );
        }
        durations.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = durations.len();
        let median = quantile(&durations, 0.5);
        let (lower, upper) = if n == 1 {
            // A single observation has no spread information; state a wide
            // interval explicitly and label the confidence `learning`.
            ((median * 0.5), (median * 2.0))
        } else {
            let q_low = quantile(&durations, 0.1);
            let q_high = quantile(&durations, 0.9);
            if (q_high - q_low).abs() < 1e-9 {
                ((median * 0.75), (median * 1.25))
            } else {
                (q_low, q_high)
            }
        };
        let spread = if durations[0] > 0.0 {
            durations[n - 1] / durations[0]
        } else if durations[n - 1] > 0.0 {
            f64::INFINITY
        } else {
            1.0
        };
        let confidence = if n >= 2 && spread > 8.0 {
            Confidence::Indeterminate
        } else {
            match n {
                0 => Confidence::Unavailable,
                1..=2 => Confidence::Learning,
                3..=5 => Confidence::Low,
                6..=12 => Confidence::Moderate,
                _ => {
                    if spread <= 4.0 {
                        Confidence::High
                    } else {
                        Confidence::Moderate
                    }
                }
            }
        };
        let mut note_parts = Vec::new();
        if used_failures {
            note_parts.push("no successful samples; historical failure durations used".to_string());
        }
        if confidence == Confidence::Indeterminate {
            note_parts.push(format!(
                "observed spread ratio {spread:.2} exceeds 8; confidence indeterminate"
            ));
        }
        let factor = profile.calibration.factor.clamp(0.25, 4.0);
        let history = outcome_counts(profile);
        let (peak_memory_bytes, peak_memory_confidence, peak_memory_basis) =
            predict_peak_memory(profile, input_bytes);
        Estimate {
            operation: operation.to_string(),
            target_class: target_class.to_string(),
            input_bytes,
            sample_count: n,
            lower_ms: Some(round3((lower * factor).max(0.0))),
            upper_ms: Some(round3((upper * factor).max(lower * factor).max(0.0))),
            point_ms: Some(round3((median * factor).max(0.0))),
            confidence,
            calibration_factor: factor,
            calibration_observations: profile.calibration.observations,
            basis,
            note: if note_parts.is_empty() {
                None
            } else {
                Some(note_parts.join("; "))
            },
            history_samples: history.total as usize,
            successes: history.successes,
            failures: history.failures,
            interrupted: history.interrupted,
            resource_exhausted: history.resource_exhausted,
            resource_exhausted_rate: history.resource_exhausted_rate(),
            peak_memory_bytes,
            peak_memory_confidence,
            peak_memory_basis,
        }
    }

    /// Estimate from an explicit prior (for example a structural model or
    /// dependency critical-path sum). The persisted calibration factor is
    /// applied to the prior so repeated observations correct systematic bias.
    pub fn estimate_from_prior(
        &self,
        operation: &str,
        target_class: &str,
        input_bytes: u64,
        prior_ms: f64,
    ) -> Estimate {
        let (factor, observations, spread_note) = self
            .profile(operation, target_class)
            .map(|profile| {
                (
                    profile.calibration.factor,
                    profile.calibration.observations,
                    profile.calibration.mean_abs_relative_error,
                )
            })
            .unwrap_or((1.0, 0, None));
        if !prior_ms.is_finite() || prior_ms < 0.0 {
            return Estimate::unavailable(
                operation,
                target_class,
                input_bytes,
                "prior is not a finite non-negative duration",
            );
        }
        let point = round3(prior_ms * factor);
        let confidence = match observations {
            0 => Confidence::Learning,
            1..=2 => Confidence::Low,
            3..=9 => Confidence::Moderate,
            _ => Confidence::High,
        };
        let (history, peak_memory_bytes, peak_memory_confidence, peak_memory_basis) = match self
            .profile(operation, target_class)
        {
            Some(profile) => {
                let history = outcome_counts(profile);
                let (bytes, memory_confidence, basis) = predict_peak_memory(profile, input_bytes);
                (history, bytes, memory_confidence, basis)
            }
            None => (
                OutcomeCounts::default(),
                None,
                Confidence::Unavailable,
                "none".to_string(),
            ),
        };
        Estimate {
            operation: operation.to_string(),
            target_class: target_class.to_string(),
            input_bytes,
            sample_count: observations as usize,
            lower_ms: Some(round3(prior_ms * 0.5 * factor)),
            upper_ms: Some(round3(prior_ms * 2.0 * factor)),
            point_ms: Some(point),
            confidence,
            calibration_factor: factor,
            calibration_observations: observations,
            basis: format!("prior:{prior_ms:.1}ms*calibration:{factor:.3}"),
            note: spread_note
                .map(|error| format!("calibration mean_abs_relative_error={error:.4}")),
            history_samples: history.total as usize,
            successes: history.successes,
            failures: history.failures,
            interrupted: history.interrupted,
            resource_exhausted: history.resource_exhausted,
            resource_exhausted_rate: history.resource_exhausted_rate(),
            peak_memory_bytes,
            peak_memory_confidence,
            peak_memory_basis,
        }
    }

    /// Sum per-phase estimates. A total is reported only when every step has
    /// an interval; otherwise the total is null and the reason is stated.
    pub fn estimate_plan(&self, steps: &[(&str, &str, u64)]) -> PlanEstimate {
        let estimates: Vec<Estimate> = steps
            .iter()
            .map(|(operation, class, bytes)| self.estimate(operation, class, *bytes))
            .collect();
        let all_bounded = estimates
            .iter()
            .all(|estimate| estimate.lower_ms.is_some() && estimate.upper_ms.is_some());
        let (lower, upper) = if all_bounded && !estimates.is_empty() {
            (
                Some(round3(
                    estimates.iter().filter_map(|e| e.lower_ms).sum::<f64>(),
                )),
                Some(round3(
                    estimates.iter().filter_map(|e| e.upper_ms).sum::<f64>(),
                )),
            )
        } else {
            (None, None)
        };
        let confidence = estimates
            .iter()
            .map(|estimate| estimate.confidence)
            .min_by_key(|confidence| confidence.rank())
            .unwrap_or(Confidence::Unavailable);
        let note = if all_bounded && !estimates.is_empty() {
            format!(
                "sum of {} phase estimates; each phase interval is from its own history",
                estimates.len()
            )
        } else {
            "total withheld: at least one phase has no historical estimate".to_string()
        };
        PlanEstimate {
            steps: estimates,
            total_lower_ms: lower,
            total_upper_ms: upper,
            confidence,
            note,
        }
    }

    /// Predict peak memory, budget-exceed likelihood, cache benefit and
    /// per-phase costs for a pre-execution plan. Every value is derived from
    /// recorded profile data or is explicitly unavailable (`available=false`,
    /// null) with a reason; nothing is invented from a fixed percentage.
    pub fn predict_plan(
        &self,
        operation: &str,
        target_class: &str,
        input_bytes: u64,
        expected_phases: &[&str],
        timeout_ms: Option<u64>,
        memory_limit_bytes: Option<u64>,
        cpu_limit_ms: Option<u64>,
    ) -> PlanPrediction {
        let estimate = self.estimate(operation, target_class, input_bytes);
        let peak_memory = self.predict_memory(operation, target_class, input_bytes);
        let budget_exceed = self.predict_budget_likelihood(
            operation,
            target_class,
            timeout_ms,
            memory_limit_bytes,
            cpu_limit_ms,
        );
        let cache_benefit = self.predict_cache_benefit(operation, target_class, estimate.point_ms);
        let phase_costs =
            self.predict_phase_costs(operation, target_class, input_bytes, expected_phases);
        // A pre-execution plan has completed zero phases, so remaining equals
        // the predicted total. This is explicit rather than silently omitted.
        let remaining_ms = estimate.point_ms;
        PlanPrediction {
            estimate,
            remaining_ms,
            peak_memory,
            budget_exceed,
            cache_benefit,
            phase_costs,
        }
    }

    pub fn predict_memory(
        &self,
        operation: &str,
        target_class: &str,
        input_bytes: u64,
    ) -> MemoryEstimate {
        let Some(profile) = self.profile(operation, target_class) else {
            return MemoryEstimate::unavailable(
                "no historical profile for this operation/target class; peak memory withheld",
            );
        };
        let selected = select_size_matched(&profile.samples, input_bytes);
        let mut values: Vec<f64> = selected
            .iter()
            .filter(|sample| sample.success)
            .filter_map(|sample| sample.peak_memory_bytes)
            .map(|bytes| bytes as f64)
            .collect();
        let basis_prefix = if values.is_empty() {
            values = profile
                .samples
                .iter()
                .filter_map(|sample| sample.peak_memory_bytes)
                .map(|bytes| bytes as f64)
                .collect();
            "history:all-peak-memory"
        } else {
            "history:successful-peak-memory"
        };
        if values.is_empty() {
            return MemoryEstimate::unavailable(
                "profile has no recorded peak_memory_bytes samples; peak memory withheld",
            );
        }
        values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = values.len();
        let median = quantile(&values, 0.5);
        let (lower, upper) = if n == 1 {
            (median * 0.5, median * 2.0)
        } else {
            let low = quantile(&values, 0.1);
            let high = quantile(&values, 0.9);
            if (high - low).abs() < 1e-9 {
                (median * 0.75, median * 1.25)
            } else {
                (low, high)
            }
        };
        let spread = if values[0] > 0.0 {
            values[n - 1] / values[0]
        } else if values[n - 1] > 0.0 {
            f64::INFINITY
        } else {
            1.0
        };
        let confidence = confidence_for(n, spread);
        MemoryEstimate {
            available: true,
            bytes: Some(median.round().max(0.0) as u64),
            lower_bytes: Some(lower.round().max(0.0) as u64),
            upper_bytes: Some(upper.round().max(median).max(0.0) as u64),
            confidence,
            sample_count: n,
            basis: format!("{basis_prefix}({n} sample(s), median {:.0} bytes)", median),
            note: (confidence == Confidence::Indeterminate)
                .then(|| format!("observed peak-memory spread ratio {spread:.2} exceeds 8; confidence indeterminate")),
        }
    }

    pub fn predict_budget_likelihood(
        &self,
        operation: &str,
        target_class: &str,
        timeout_ms: Option<u64>,
        memory_limit_bytes: Option<u64>,
        cpu_limit_ms: Option<u64>,
    ) -> BudgetLikelihood {
        let empty_risk = |configured: Option<u64>, label: &str| BudgetRisk {
            configured: configured.is_some(),
            configured_value: configured,
            available: false,
            exceed_likelihood: None,
            confidence: Confidence::Unavailable,
            basis: match configured {
                Some(value) => format!("configured --{label} budget {value}; no usable history"),
                None => format!("no configured --{label} budget"),
            },
            note: configured
                .map(|_| "no historical profile samples; likelihood withheld".to_string()),
        };
        let Some(profile) = self.profile(operation, target_class) else {
            let risks_all =
                timeout_ms.is_none() && memory_limit_bytes.is_none() && cpu_limit_ms.is_none();
            let note = if risks_all {
                "no budget configured; budget-exceed likelihood is not applicable".to_string()
            } else {
                "no historical profile for this operation/target class; budget-exceed likelihood withheld"
                    .to_string()
            };
            return BudgetLikelihood {
                available: false,
                probability: None,
                confidence: Confidence::Unavailable,
                method: "empirical outcome frequency over bounded profile history".to_string(),
                sample_count: 0,
                timeout: empty_risk(timeout_ms, "timeout"),
                memory: empty_risk(memory_limit_bytes, "memory-limit"),
                cpu: empty_risk(cpu_limit_ms, "cpu-limit"),
                note: Some(note),
            };
        };
        let samples = &profile.samples;
        let n = samples.len();
        if n == 0 {
            return BudgetLikelihood {
                available: false,
                probability: None,
                confidence: Confidence::Unavailable,
                method: "empirical outcome frequency over bounded profile history".to_string(),
                sample_count: 0,
                timeout: empty_risk(timeout_ms, "timeout"),
                memory: empty_risk(memory_limit_bytes, "memory-limit"),
                cpu: empty_risk(cpu_limit_ms, "cpu-limit"),
                note: Some("profile has no recorded samples; likelihood withheld".to_string()),
            };
        }
        let count_confidence = confidence_for(n, 1.0);
        let timeout = match timeout_ms {
            None => empty_risk(None, "timeout"),
            Some(limit) => {
                let exceeded = samples
                    .iter()
                    .filter(|sample| {
                        sample.error_code.as_deref() == Some("resource-exhausted-timeout")
                            || isfinite_nonneg(sample.duration_ms)
                                && sample.duration_ms > limit as f64
                    })
                    .count() as u64;
                BudgetRisk {
                    configured: true,
                    configured_value: Some(limit),
                    available: true,
                    exceed_likelihood: Some(round4(exceeded as f64 / n as f64)),
                    confidence: count_confidence,
                    basis: format!(
                        "profile history ({n} sample(s)): {exceeded} sample(s) exceeded or timed out at {limit} ms"
                    ),
                    note: (n < 3)
                        .then(|| "fewer than 3 samples; empirical likelihood has high uncertainty".to_string()),
                }
            }
        };
        let memory = match memory_limit_bytes {
            None => empty_risk(None, "memory-limit"),
            Some(limit) => {
                let memory_errors = samples
                    .iter()
                    .filter(|sample| {
                        sample.error_code.as_deref() == Some("resource-exhausted-memory")
                    })
                    .count();
                let peak_measured = samples
                    .iter()
                    .any(|sample| sample.peak_memory_bytes.is_some());
                let exceeded = samples
                    .iter()
                    .filter(|sample| {
                        sample.error_code.as_deref() == Some("resource-exhausted-memory")
                            || sample.peak_memory_bytes.is_some_and(|peak| peak > limit)
                    })
                    .count();
                let note = if peak_measured {
                    (n < 3).then(|| {
                        "fewer than 3 samples; empirical likelihood has high uncertainty"
                            .to_string()
                    })
                } else {
                    Some(format!(
                        "profile has no peak_memory_bytes samples; rate uses {memory_errors} recorded resource-exhausted-memory outcome(s) out of {n}"
                    ))
                };
                BudgetRisk {
                    configured: true,
                    configured_value: Some(limit),
                    available: true,
                    exceed_likelihood: Some(round4(exceeded as f64 / n as f64)),
                    confidence: count_confidence,
                    basis: format!(
                        "profile history ({n} sample(s)): {exceeded} sample(s) exceeded the {limit}-byte memory budget or were memory-exhausted"
                    ),
                    note,
                }
            }
        };
        let cpu = match cpu_limit_ms {
            None => empty_risk(None, "cpu-limit"),
            Some(limit) => {
                let exceeded = samples
                    .iter()
                    .filter(|sample| sample.error_code.as_deref() == Some("resource-exhausted-cpu"))
                    .count();
                BudgetRisk {
                    configured: true,
                    configured_value: Some(limit),
                    available: true,
                    exceed_likelihood: Some(round4(exceeded as f64 / n as f64)),
                    confidence: count_confidence,
                    basis: format!(
                        "profile history ({n} sample(s)): {exceeded} sample(s) were resource-exhausted-cpu at {limit} ms"
                    ),
                    note: Some("CPU time is not stored per sample; the rate uses recorded resource-exhausted-cpu outcomes"
                        .to_string()),
                }
            }
        };
        let mut risks: Vec<&BudgetRisk> = Vec::new();
        if timeout.configured {
            risks.push(&timeout);
        }
        if memory.configured {
            risks.push(&memory);
        }
        if cpu.configured {
            risks.push(&cpu);
        }
        if risks.is_empty() {
            return BudgetLikelihood {
                available: false,
                probability: None,
                confidence: Confidence::Unavailable,
                method: "empirical outcome frequency over bounded profile history".to_string(),
                sample_count: n,
                timeout,
                memory,
                cpu,
                note: Some(
                    "no budget configured; budget-exceed likelihood is not applicable".to_string(),
                ),
            };
        }
        let available_risks: Vec<&&BudgetRisk> =
            risks.iter().filter(|risk| risk.available).collect();
        if available_risks.is_empty() {
            return BudgetLikelihood {
                available: false,
                probability: None,
                confidence: Confidence::Unavailable,
                method: "empirical outcome frequency over bounded profile history".to_string(),
                sample_count: n,
                timeout,
                memory,
                cpu,
                note: Some("configured budgets have no usable profile evidence".to_string()),
            };
        }
        let no_exceed = available_risks
            .iter()
            .map(|risk| 1.0 - risk.exceed_likelihood.unwrap_or(0.0))
            .product::<f64>();
        let probability = round4((1.0 - no_exceed).clamp(0.0, 1.0));
        let confidence = available_risks
            .iter()
            .map(|risk| risk.confidence)
            .min_by_key(|confidence| confidence.rank())
            .unwrap_or(Confidence::Unavailable);
        BudgetLikelihood {
            available: true,
            probability: Some(probability),
            confidence,
            method: "per-budget empirical exceed frequency over profile samples; combined as independent union"
                .to_string(),
            sample_count: n,
            timeout,
            memory,
            cpu,
            note: (n < 3)
                .then(|| "fewer than 3 samples; empirical likelihood has high uncertainty".to_string()),
        }
    }

    pub fn predict_cache_benefit(
        &self,
        operation: &str,
        target_class: &str,
        duration_point_ms: Option<f64>,
    ) -> CacheBenefit {
        if let Some(profile) = self.profile(operation, target_class) {
            let mut hits = 0u64;
            let mut misses = 0u64;
            let mut observed = 0usize;
            for sample in &profile.samples {
                if let (Some(h), Some(m)) = (sample.cache_hits, sample.cache_misses) {
                    hits += h;
                    misses += m;
                    observed += 1;
                }
            }
            if observed > 0 && hits + misses > 0 {
                let hit_rate = round4(hits as f64 / (hits + misses) as f64);
                let saved = duration_point_ms.map(|ms| round3(ms * hit_rate));
                return CacheBenefit {
                    available: true,
                    expected_hit_rate: Some(hit_rate),
                    expected_saved_ms: saved,
                    confidence: confidence_for(observed, 1.0),
                    sample_count: observed,
                    basis: format!(
                        "profile cache observations: {hits} hit(s), {misses} miss(es) across {observed} run(s)"
                    ),
                    note: None,
                };
            }
        }
        match target_class {
            "certificate" => CacheBenefit {
                available: true,
                expected_hit_rate: Some(0.0),
                expected_saved_ms: Some(0.0),
                confidence: Confidence::Moderate,
                sample_count: 0,
                basis: "engine policy: certificate verification is a single native checker pass; no partial verdict or stage cache is reused"
                    .to_string(),
                note: Some("derived from the native engine cache policy, not from a profile sample".to_string()),
            },
            "task" | "evidence-bundle" => CacheBenefit {
                available: true,
                expected_hit_rate: Some(0.0),
                expected_saved_ms: Some(0.0),
                confidence: Confidence::Moderate,
                sample_count: 0,
                basis: format!(
                    "engine policy: {target_class} verification reads committed files directly; no cache lookup"
                ),
                note: Some("derived from the native engine cache policy, not from a profile sample".to_string()),
            },
            "claim" => CacheBenefit {
                available: true,
                expected_hit_rate: Some(0.0),
                expected_saved_ms: Some(0.0),
                confidence: Confidence::Low,
                sample_count: 0,
                basis: "engine policy: a fresh claim run has no cached role results; only resuming a paused run reuses validated roles"
                    .to_string(),
                note: Some("profile has no recorded cache observations for this operation/target class".to_string()),
            },
            _ => CacheBenefit {
                available: false,
                expected_hit_rate: None,
                expected_saved_ms: None,
                confidence: Confidence::Unavailable,
                sample_count: 0,
                basis: "none".to_string(),
                note: Some("no cache policy or profile cache observations for this target class".to_string()),
            },
        }
    }

    pub fn predict_phase_costs(
        &self,
        operation: &str,
        target_class: &str,
        input_bytes: u64,
        expected_phases: &[&str],
    ) -> Vec<PhaseCost> {
        let Some(profile) = self.profile(operation, target_class) else {
            return expected_phases
                .iter()
                .map(|phase| {
                    PhaseCost::unavailable(
                        phase,
                        "no historical profile for this operation/target class",
                    )
                })
                .collect();
        };
        let selected = select_size_matched(&profile.samples, input_bytes);
        let mut costs: Vec<PhaseCost> = expected_phases
            .iter()
            .map(|phase| {
                let mut values: Vec<f64> = selected
                    .iter()
                    .filter(|sample| sample.success)
                    .filter_map(|sample| sample.phase_durations_ms.get(*phase).copied())
                    .collect();
                let basis_prefix = if values.is_empty() {
                    values = profile
                        .samples
                        .iter()
                        .filter_map(|sample| sample.phase_durations_ms.get(*phase).copied())
                        .collect();
                    "history:all-phase-durations"
                } else {
                    "history:successful-phase-durations"
                };
                if values.is_empty() {
                    return PhaseCost::unavailable(
                        phase,
                        "no historical timing recorded for this phase",
                    );
                }
                values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let n = values.len();
                let median = quantile(&values, 0.5);
                let (lower, upper) = if n == 1 {
                    (median * 0.5, median * 2.0)
                } else {
                    let low = quantile(&values, 0.1);
                    let high = quantile(&values, 0.9);
                    if (high - low).abs() < 1e-9 {
                        (median * 0.75, median * 1.25)
                    } else {
                        (low, high)
                    }
                };
                let spread = if values[0] > 0.0 {
                    values[n - 1] / values[0]
                } else if values[n - 1] > 0.0 {
                    f64::INFINITY
                } else {
                    1.0
                };
                PhaseCost {
                    phase: (*phase).to_string(),
                    available: true,
                    ms: Some(round3(median)),
                    lower_ms: Some(round3(lower)),
                    upper_ms: Some(round3(upper)),
                    confidence: confidence_for(n, spread),
                    sample_count: n,
                    share: None,
                    basis: format!("{basis_prefix}({n} sample(s), median {:.3} ms)", median),
                    note: None,
                }
            })
            .collect();
        let total: f64 = costs.iter().filter_map(|cost| cost.ms).sum();
        if total > 0.0 {
            for cost in &mut costs {
                if let Some(ms) = cost.ms {
                    cost.share = Some(round4(ms / total));
                }
            }
        }
        costs
    }

    pub fn profile_outcomes_json(&self, operation: &str, target_class: &str) -> Json {
        let Some(profile) = self.profile(operation, target_class) else {
            return Json::object([
                ("available", Json::Bool(false)),
                (
                    "reason",
                    Json::Str("no historical profile for this operation/target class".to_string()),
                ),
            ]);
        };
        let counts = outcome_counts(profile);
        Json::object([
            ("available", Json::Bool(true)),
            ("total", Json::Num(counts.total as f64)),
            ("successes", Json::Num(counts.successes as f64)),
            ("failures", Json::Num(counts.failures as f64)),
            ("interrupted", Json::Num(counts.interrupted as f64)),
            (
                "resource_exhausted",
                Json::Num(counts.resource_exhausted as f64),
            ),
            ("other_failures", Json::Num(counts.other_failures as f64)),
            (
                "resource_exhausted_rate",
                counts
                    .resource_exhausted_rate()
                    .map(Json::Num)
                    .unwrap_or(Json::Null),
            ),
            (
                "error_counts",
                Json::Obj(
                    profile
                        .error_counts
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::Num(*v as f64)))
                        .collect(),
                ),
            ),
        ])
    }

    pub fn schedule_summary(&self) -> Vec<Json> {
        self.profiles
            .iter()
            .map(|(key, profile)| {
                let mut map = BTreeMap::new();
                map.insert("key".into(), Json::Str(key.clone()));
                map.insert("operation".into(), Json::Str(profile.operation.clone()));
                map.insert(
                    "target_class".into(),
                    Json::Str(profile.target_class.clone()),
                );
                map.insert("samples".into(), Json::Num(profile.samples.len() as f64));
                map.insert("successes".into(), Json::Num(profile.successes as f64));
                map.insert("failures".into(), Json::Num(profile.failures as f64));
                map.insert(
                    "calibration_factor".into(),
                    Json::Num(profile.calibration.factor),
                );
                map.insert(
                    "calibration_observations".into(),
                    Json::Num(profile.calibration.observations as f64),
                );
                Json::Obj(map)
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OutcomeCounts {
    pub total: u64,
    pub successes: u64,
    pub failures: u64,
    pub interrupted: u64,
    pub resource_exhausted: u64,
    pub other_failures: u64,
}

impl OutcomeCounts {
    pub fn resource_exhausted_rate(&self) -> Option<f64> {
        if self.total == 0 {
            None
        } else {
            Some(round4(self.resource_exhausted as f64 / self.total as f64))
        }
    }
}

fn outcome_counts(profile: &Profile) -> OutcomeCounts {
    let mut successes = profile.successes;
    let mut failures = profile.failures;
    if successes + failures == 0 {
        for sample in &profile.samples {
            if sample.success {
                successes += 1;
            } else {
                failures += 1;
            }
        }
    }
    let interrupted: u64 = ["paused", "interrupted", "terminated"]
        .iter()
        .filter_map(|code| profile.error_counts.get(*code).copied())
        .sum();
    let resource_exhausted: u64 = profile
        .error_counts
        .iter()
        .filter(|(code, _)| code.starts_with("resource-exhausted"))
        .map(|(_, count)| *count)
        .sum();
    OutcomeCounts {
        total: successes + failures,
        successes,
        failures,
        interrupted,
        resource_exhausted,
        other_failures: failures.saturating_sub(interrupted + resource_exhausted),
    }
}

fn confidence_for(n: usize, spread: f64) -> Confidence {
    if n >= 2 && spread > 8.0 {
        Confidence::Indeterminate
    } else {
        match n {
            0 => Confidence::Unavailable,
            1..=2 => Confidence::Learning,
            3..=5 => Confidence::Low,
            6..=12 => Confidence::Moderate,
            _ => {
                if spread <= 4.0 {
                    Confidence::High
                } else {
                    Confidence::Moderate
                }
            }
        }
    }
}

fn select_size_matched(samples: &[Sample], input_bytes: u64) -> Vec<&Sample> {
    let matched: Vec<&Sample> = if input_bytes > 0 {
        samples
            .iter()
            .filter(|sample| {
                sample.input_bytes > 0
                    && ratio_within(sample.input_bytes as f64, input_bytes as f64, 2.0)
            })
            .collect()
    } else {
        Vec::new()
    };
    if matched.len() >= 2 {
        matched
    } else {
        samples.iter().collect()
    }
}

fn predict_peak_memory(profile: &Profile, input_bytes: u64) -> (Option<u64>, Confidence, String) {
    let selected = select_size_matched(&profile.samples, input_bytes);
    let mut values: Vec<f64> = selected
        .iter()
        .filter(|sample| sample.success)
        .filter_map(|sample| sample.peak_memory_bytes)
        .map(|bytes| bytes as f64)
        .collect();
    let basis_prefix = if values.is_empty() {
        values = profile
            .samples
            .iter()
            .filter_map(|sample| sample.peak_memory_bytes)
            .map(|bytes| bytes as f64)
            .collect();
        "history:all-peak-memory"
    } else {
        "history:successful-peak-memory"
    };
    if values.is_empty() {
        return (None, Confidence::Unavailable, "none".to_string());
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = values.len();
    let median = quantile(&values, 0.5);
    let spread = if values[0] > 0.0 {
        values[n - 1] / values[0]
    } else if values[n - 1] > 0.0 {
        f64::INFINITY
    } else {
        1.0
    };
    (
        Some(median.round().max(0.0) as u64),
        confidence_for(n, spread),
        format!("{basis_prefix}({n} sample(s), median {:.0} bytes)", median),
    )
}

fn isfinite_nonneg(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

#[derive(Clone, Debug)]
pub struct MemoryEstimate {
    pub available: bool,
    pub bytes: Option<u64>,
    pub lower_bytes: Option<u64>,
    pub upper_bytes: Option<u64>,
    pub confidence: Confidence,
    pub sample_count: usize,
    pub basis: String,
    pub note: Option<String>,
}

impl MemoryEstimate {
    pub fn unavailable(note: &str) -> Self {
        MemoryEstimate {
            available: false,
            bytes: None,
            lower_bytes: None,
            upper_bytes: None,
            confidence: Confidence::Unavailable,
            sample_count: 0,
            basis: "none".to_string(),
            note: Some(note.to_string()),
        }
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("available", Json::Bool(self.available)),
            (
                "bytes",
                self.bytes
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
            ),
            (
                "lower_bytes",
                self.lower_bytes
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
            ),
            (
                "upper_bytes",
                self.upper_bytes
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
            ),
            (
                "confidence",
                Json::Str(self.confidence.as_str().to_string()),
            ),
            ("sample_count", Json::Num(self.sample_count as f64)),
            ("basis", Json::Str(self.basis.clone())),
            (
                "note",
                self.note.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
        ])
    }
}

#[derive(Clone, Debug)]
pub struct PhaseCost {
    pub phase: String,
    pub available: bool,
    pub ms: Option<f64>,
    pub lower_ms: Option<f64>,
    pub upper_ms: Option<f64>,
    pub confidence: Confidence,
    pub sample_count: usize,
    pub share: Option<f64>,
    pub basis: String,
    pub note: Option<String>,
}

impl PhaseCost {
    pub fn unavailable(phase: &str, reason: &str) -> Self {
        PhaseCost {
            phase: phase.to_string(),
            available: false,
            ms: None,
            lower_ms: None,
            upper_ms: None,
            confidence: Confidence::Unavailable,
            sample_count: 0,
            share: None,
            basis: "none".to_string(),
            note: Some(reason.to_string()),
        }
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("phase", Json::Str(self.phase.clone())),
            ("available", Json::Bool(self.available)),
            ("ms", self.ms.map(Json::Num).unwrap_or(Json::Null)),
            (
                "lower_ms",
                self.lower_ms.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "upper_ms",
                self.upper_ms.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "confidence",
                Json::Str(self.confidence.as_str().to_string()),
            ),
            ("sample_count", Json::Num(self.sample_count as f64)),
            ("share", self.share.map(Json::Num).unwrap_or(Json::Null)),
            ("basis", Json::Str(self.basis.clone())),
            (
                "note",
                self.note.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
        ])
    }
}

#[derive(Clone, Debug)]
pub struct CacheBenefit {
    pub available: bool,
    pub expected_hit_rate: Option<f64>,
    pub expected_saved_ms: Option<f64>,
    pub confidence: Confidence,
    pub sample_count: usize,
    pub basis: String,
    pub note: Option<String>,
}

impl CacheBenefit {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("available", Json::Bool(self.available)),
            (
                "expected_hit_rate",
                self.expected_hit_rate.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "expected_saved_ms",
                self.expected_saved_ms.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "confidence",
                Json::Str(self.confidence.as_str().to_string()),
            ),
            ("sample_count", Json::Num(self.sample_count as f64)),
            ("basis", Json::Str(self.basis.clone())),
            (
                "note",
                self.note.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
        ])
    }
}

#[derive(Clone, Debug)]
pub struct BudgetRisk {
    pub configured: bool,
    pub configured_value: Option<u64>,
    pub available: bool,
    pub exceed_likelihood: Option<f64>,
    pub confidence: Confidence,
    pub basis: String,
    pub note: Option<String>,
}

impl BudgetRisk {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("configured", Json::Bool(self.configured)),
            (
                "configured_value",
                self.configured_value
                    .map(|n| Json::Num(n as f64))
                    .unwrap_or(Json::Null),
            ),
            ("available", Json::Bool(self.available)),
            (
                "exceed_likelihood",
                self.exceed_likelihood.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "confidence",
                Json::Str(self.confidence.as_str().to_string()),
            ),
            ("basis", Json::Str(self.basis.clone())),
            (
                "note",
                self.note.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
        ])
    }
}

#[derive(Clone, Debug)]
pub struct BudgetLikelihood {
    pub available: bool,
    pub probability: Option<f64>,
    pub confidence: Confidence,
    pub method: String,
    pub sample_count: usize,
    pub timeout: BudgetRisk,
    pub memory: BudgetRisk,
    pub cpu: BudgetRisk,
    pub note: Option<String>,
}

impl BudgetLikelihood {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("available", Json::Bool(self.available)),
            (
                "probability",
                self.probability.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "confidence",
                Json::Str(self.confidence.as_str().to_string()),
            ),
            ("method", Json::Str(self.method.clone())),
            ("sample_count", Json::Num(self.sample_count as f64)),
            ("timeout", self.timeout.to_json()),
            ("memory", self.memory.to_json()),
            ("cpu", self.cpu.to_json()),
            (
                "note",
                self.note.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
        ])
    }
}

#[derive(Clone, Debug)]
pub struct PlanPrediction {
    pub estimate: Estimate,
    pub remaining_ms: Option<f64>,
    pub peak_memory: MemoryEstimate,
    pub budget_exceed: BudgetLikelihood,
    pub cache_benefit: CacheBenefit,
    pub phase_costs: Vec<PhaseCost>,
}

/// Deterministic held-out evaluation over the supplied profile store.
///
/// Each profile's samples are ordered by (recorded_unix_ms, duration_ms,
/// success, error_code, input_bytes) and every third sample (plus the last of a
/// two-sample profile) is held out. A fresh training store records the
/// remaining samples, including failures, interrupted runs and
/// resource-exhausted runs; the estimator predicts each held-out sample. No
/// wall-clock time or randomness enters the split or the metrics.
pub fn evaluate_heldout(store: &ProfileStore) -> Json {
    let mut profiles_count = 0usize;
    let mut total_samples = 0usize;
    let mut train_samples = 0usize;
    let mut holdout_samples = 0usize;
    let mut outcome_counts_total: BTreeMap<String, u64> = BTreeMap::new();
    let mut outcome_counts_holdout: BTreeMap<String, u64> = BTreeMap::new();
    let mut duration_eval = 0usize;
    let mut duration_abs_errors: Vec<f64> = Vec::new();
    let mut duration_rel_errors: Vec<f64> = Vec::new();
    let mut duration_by_outcome: BTreeMap<String, (usize, f64, f64)> = BTreeMap::new();
    let mut interval_eval = 0usize;
    let mut interval_hits = 0usize;
    let mut memory_eval = 0usize;
    let mut memory_abs_errors: Vec<f64> = Vec::new();
    let mut memory_rel_errors: Vec<f64> = Vec::new();
    let mut budget_eval = 0usize;
    let mut brier_sum = 0.0f64;
    let mut resource_actual = 0usize;
    for profile in store.profiles.values() {
        profiles_count += 1;
        let mut samples = profile.samples.clone();
        samples.sort_by(|a, b| {
            a.recorded_unix_ms
                .cmp(&b.recorded_unix_ms)
                .then_with(|| {
                    a.duration_ms
                        .partial_cmp(&b.duration_ms)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.success.cmp(&b.success))
                .then_with(|| a.error_code.cmp(&b.error_code))
                .then_with(|| a.input_bytes.cmp(&b.input_bytes))
        });
        let len = samples.len();
        let mut training = ProfileStore::default();
        training.max_samples = len.max(store.max_samples).max(1);
        let mut heldout: Vec<Sample> = Vec::new();
        for (index, sample) in samples.iter().enumerate() {
            total_samples += 1;
            *outcome_counts_total
                .entry(sample.outcome_class().to_string())
                .or_insert(0) += 1;
            let is_holdout = len >= 2 && (index % 3 == 2 || (len == 2 && index == 1));
            if is_holdout {
                holdout_samples += 1;
                *outcome_counts_holdout
                    .entry(sample.outcome_class().to_string())
                    .or_insert(0) += 1;
                heldout.push(sample.clone());
            } else {
                training.record_outcome(&profile.operation, &profile.target_class, sample.clone());
                train_samples += 1;
            }
        }
        for sample in &heldout {
            let estimate = training.estimate(
                &profile.operation,
                &profile.target_class,
                sample.input_bytes,
            );
            if let Some(point) = estimate.point_ms {
                if sample.duration_ms.is_finite() && sample.duration_ms >= 0.0 {
                    duration_eval += 1;
                    let abs = (point - sample.duration_ms).abs();
                    let rel = if sample.duration_ms > 0.0 {
                        abs / sample.duration_ms
                    } else {
                        0.0
                    };
                    duration_abs_errors.push(abs);
                    duration_rel_errors.push(rel);
                    let entry = duration_by_outcome
                        .entry(sample.outcome_class().to_string())
                        .or_insert((0, 0.0, 0.0));
                    entry.0 += 1;
                    entry.1 += abs;
                    entry.2 += rel;
                    if let (Some(lower), Some(upper)) = (estimate.lower_ms, estimate.upper_ms) {
                        interval_eval += 1;
                        if sample.duration_ms >= lower && sample.duration_ms <= upper {
                            interval_hits += 1;
                        }
                    }
                }
            }
            if let Some(actual_memory) = sample.peak_memory_bytes {
                let predicted = training.predict_memory(
                    &profile.operation,
                    &profile.target_class,
                    sample.input_bytes,
                );
                if let Some(predicted_bytes) = predicted.bytes {
                    memory_eval += 1;
                    let abs = (predicted_bytes as f64 - actual_memory as f64).abs();
                    let rel = if actual_memory > 0 {
                        abs / actual_memory as f64
                    } else {
                        0.0
                    };
                    memory_abs_errors.push(abs);
                    memory_rel_errors.push(rel);
                }
            }
            if let Some(predicted_rate) = estimate.resource_exhausted_rate {
                budget_eval += 1;
                let actual = if sample.outcome_class() == "resource_exhausted" {
                    resource_actual += 1;
                    1.0
                } else {
                    0.0
                };
                brier_sum += (predicted_rate - actual) * (predicted_rate - actual);
            }
        }
    }
    let mean = |values: &[f64]| -> Option<f64> {
        if values.is_empty() {
            None
        } else {
            Some(round4(values.iter().sum::<f64>() / values.len() as f64))
        }
    };
    let mut by_outcome_json = BTreeMap::new();
    for (class, (count, abs_sum, rel_sum)) in &duration_by_outcome {
        by_outcome_json.insert(
            class.clone(),
            Json::object([
                ("evaluated", Json::Num(*count as f64)),
                ("mae_ms", Json::Num(round4(abs_sum / *count as f64))),
                (
                    "mean_abs_relative_error",
                    Json::Num(round4(rel_sum / *count as f64)),
                ),
            ]),
        );
    }
    let counts_json = |map: &BTreeMap<String, u64>| -> Json {
        let get = |key: &str| Json::Num(map.get(key).copied().unwrap_or(0) as f64);
        Json::object([
            ("success", get("success")),
            ("failure", get("failure")),
            ("interrupted", get("interrupted")),
            ("resource_exhausted", get("resource_exhausted")),
        ])
    };
    let note = if holdout_samples == 0 {
        "no held-out samples: at least two samples per profile are required for a deterministic split"
            .to_string()
    } else if holdout_samples < 10 {
        format!(
            "held-out sample count is {holdout_samples} (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty"
        )
    } else {
        format!(
            "measured on {holdout_samples} deterministic held-out sample(s) drawn from the supplied profile store"
        )
    };
    Json::object([
        (
            "schema",
            Json::Str("tekmerion.calibration-eval/1".to_string()),
        ),
        ("profiles", Json::Num(profiles_count as f64)),
        ("total_samples", Json::Num(total_samples as f64)),
        ("train_samples", Json::Num(train_samples as f64)),
        ("holdout_samples", Json::Num(holdout_samples as f64)),
        ("outcome_counts", counts_json(&outcome_counts_total)),
        ("holdout_outcomes", counts_json(&outcome_counts_holdout)),
        (
            "duration",
            Json::object([
                ("available", Json::Bool(duration_eval > 0)),
                ("evaluated", Json::Num(duration_eval as f64)),
                (
                    "mae_ms",
                    mean(&duration_abs_errors)
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "mean_abs_relative_error",
                    mean(&duration_rel_errors)
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "interval_coverage",
                    if interval_eval > 0 {
                        Json::Num(round4(interval_hits as f64 / interval_eval as f64))
                    } else {
                        Json::Null
                    },
                ),
                ("interval_evaluated", Json::Num(interval_eval as f64)),
                ("by_outcome", Json::Obj(by_outcome_json)),
            ]),
        ),
        (
            "peak_memory",
            Json::object([
                ("available", Json::Bool(memory_eval > 0)),
                ("evaluated", Json::Num(memory_eval as f64)),
                (
                    "mae_bytes",
                    mean(&memory_abs_errors)
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "mean_abs_relative_error",
                    mean(&memory_rel_errors)
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
            ]),
        ),
        (
            "resource_exhaustion",
            Json::object([
                ("available", Json::Bool(budget_eval > 0)),
                ("evaluated", Json::Num(budget_eval as f64)),
                (
                    "actual_resource_exhausted",
                    Json::Num(resource_actual as f64),
                ),
                (
                    "brier_score",
                    if budget_eval > 0 {
                        Json::Num(round4(brier_sum / budget_eval as f64))
                    } else {
                        Json::Null
                    },
                ),
            ]),
        ),
        ("note", Json::Str(note)),
    ])
}

fn ratio_within(a: f64, b: f64, factor: f64) -> bool {
    if a <= 0.0 || b <= 0.0 {
        return false;
    }
    let ratio = if a >= b { a / b } else { b / a };
    ratio <= factor
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let position = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let low = position.floor() as usize;
    let high = position.ceil() as usize;
    if low == high {
        sorted[low]
    } else {
        let fraction = position - low as f64;
        sorted[low] * (1.0 - fraction) + sorted[high] * fraction
    }
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(duration_ms: f64, input_bytes: u64, success: bool) -> Sample {
        Sample {
            duration_ms,
            input_bytes,
            success,
            error_code: if success {
                None
            } else {
                Some("refused".to_string())
            },
            recorded_unix_ms: 1,
            predicted_ms: None,
            peak_memory_bytes: None,
            phase_durations_ms: BTreeMap::new(),
            cache_hits: None,
            cache_misses: None,
        }
    }

    #[test]
    fn cold_start_is_unavailable_without_fabricated_bounds() {
        let store = ProfileStore::default();
        let estimate = store.estimate("verify", "certificate", 1024);
        assert_eq!(estimate.confidence, Confidence::Unavailable);
        assert!(estimate.lower_ms.is_none());
        assert!(estimate.upper_ms.is_none());
        assert!(estimate.point_ms.is_none());
        assert_eq!(estimate.sample_count, 0);
    }

    #[test]
    fn confidence_rises_and_interval_stays_bounded() {
        let mut store = ProfileStore::default();
        store.record_outcome("verify", "certificate", sample(100.0, 1024, true));
        let one = store.estimate("verify", "certificate", 1024);
        assert_eq!(one.confidence, Confidence::Learning);
        assert_eq!(one.sample_count, 1);
        assert_eq!(one.lower_ms, Some(50.0));
        assert_eq!(one.upper_ms, Some(200.0));

        for duration in [104.0, 98.0, 101.0, 99.0] {
            store.record_outcome("verify", "certificate", sample(duration, 1024, true));
        }
        let five = store.estimate("verify", "certificate", 1024);
        assert_eq!(five.confidence, Confidence::Low);
        assert!(five.lower_ms.unwrap() >= 90.0);
        assert!(five.upper_ms.unwrap() <= 110.0);

        for _ in 0..8 {
            store.record_outcome("verify", "certificate", sample(100.0, 1024, true));
        }
        let thirteen = store.estimate("verify", "certificate", 1024);
        assert_eq!(thirteen.confidence, Confidence::High);
        assert!(thirteen.upper_ms.unwrap() - thirteen.lower_ms.unwrap() <= 10.0);
    }

    #[test]
    fn high_spread_is_indeterminate() {
        let mut store = ProfileStore::default();
        for duration in [10.0, 500.0, 20.0] {
            store.record_outcome("verify", "certificate", sample(duration, 100, true));
        }
        let estimate = store.estimate("verify", "certificate", 100);
        assert_eq!(estimate.confidence, Confidence::Indeterminate);
        assert!(estimate.note.as_deref().unwrap_or("").contains("spread"));
    }

    #[test]
    fn calibration_moves_prior_estimates_toward_observed_scale() {
        let mut store = ProfileStore::default();
        let first = store.estimate_from_prior("verify", "certificate", 0, 100.0);
        assert_eq!(first.point_ms, Some(100.0));
        assert_eq!(first.confidence, Confidence::Learning);

        let mut observed = sample(200.0, 0, true);
        observed.predicted_ms = Some(100.0);
        store.record_outcome("verify", "certificate", observed);
        let second = store.estimate_from_prior("verify", "certificate", 0, 100.0);
        assert_eq!(second.calibration_factor, 2.0);
        assert_eq!(second.point_ms, Some(200.0));
        assert_eq!(second.confidence, Confidence::Low);

        let mut observed2 = sample(200.0, 0, true);
        observed2.predicted_ms = Some(second.point_ms.unwrap());
        store.record_outcome("verify", "certificate", observed2);
        let third = store.estimate_from_prior("verify", "certificate", 0, 100.0);
        assert_eq!(third.confidence, Confidence::Low);
        assert!((third.calibration_factor - 2.0).abs() < 1e-9);
        let profile = store.profile("verify", "certificate").unwrap();
        // The first observation had 100% relative error; the second was exact.
        // The mean keeps that history (0.5), while the factor is now correctly
        // calibrated so subsequent predictions are exact.
        assert_eq!(profile.calibration.observations, 2);
        assert!((profile.calibration.mean_abs_relative_error.unwrap() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn history_is_bounded_and_success_error_counts_persist() {
        let mut store = ProfileStore::default();
        store.max_samples = 4;
        for index in 0..10 {
            let mut item = sample(10.0 + index as f64, 100, index != 9);
            if index == 9 {
                item.error_code = Some("resource-exhausted".to_string());
            }
            store.record_outcome("verify", "claim", item);
        }
        let profile = store.profile("verify", "claim").unwrap();
        assert_eq!(profile.samples.len(), 4);
        assert_eq!(profile.successes, 9);
        assert_eq!(profile.failures, 1);
        assert_eq!(profile.error_counts.get("resource-exhausted"), Some(&1));

        let dir = std::env::temp_dir().join(format!(
            "tekmerion-profile-test-{}-{}",
            std::process::id(),
            crate::tools::proc::now_unix_ms()
        ));
        let path = dir.join("profiles.json");
        store.save(&path).expect("save profile store");
        let loaded = ProfileStore::load(&path).expect("load profile store");
        assert_eq!(loaded.profiles.len(), 1);
        assert_eq!(loaded.profile("verify", "claim").unwrap().samples.len(), 4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_total_requires_every_step_estimate() {
        let mut store = ProfileStore::default();
        store.record_outcome("step", "a", sample(100.0, 10, true));
        let plan = store.estimate_plan(&[("step", "a", 10), ("step", "b", 10)]);
        assert!(plan.total_lower_ms.is_none());
        assert!(plan.total_upper_ms.is_none());
        assert_eq!(plan.confidence, Confidence::Unavailable);
        assert_eq!(plan.steps.len(), 2);
    }

    fn rich_sample(
        duration_ms: f64,
        success: bool,
        error_code: Option<&str>,
        peak_memory: Option<u64>,
        phases: &[(&str, f64)],
        recorded: u64,
    ) -> Sample {
        let mut phase_durations_ms = BTreeMap::new();
        for (phase, ms) in phases {
            phase_durations_ms.insert((*phase).to_string(), *ms);
        }
        Sample {
            duration_ms,
            input_bytes: 1024,
            success,
            error_code: error_code.map(str::to_string),
            recorded_unix_ms: recorded,
            predicted_ms: None,
            peak_memory_bytes: peak_memory,
            phase_durations_ms,
            cache_hits: None,
            cache_misses: None,
        }
    }

    #[test]
    fn learns_from_interrupted_and_resource_exhausted_profiles() {
        let mut store = ProfileStore::default();
        store.record_outcome(
            "verify",
            "certificate",
            rich_sample(
                100.0,
                false,
                Some("resource-exhausted-timeout"),
                Some(8_000_000),
                &[("load_semantics", 60.0)],
                1,
            ),
        );
        store.record_outcome(
            "verify",
            "certificate",
            rich_sample(
                80.0,
                false,
                Some("interrupted"),
                Some(6_000_000),
                &[("load_semantics", 50.0)],
                2,
            ),
        );
        let estimate = store.estimate("verify", "certificate", 1024);
        assert!(
            estimate.point_ms.is_some(),
            "failure history yields a duration"
        );
        assert_eq!(estimate.history_samples, 2);
        assert_eq!(estimate.failures, 2);
        assert_eq!(estimate.interrupted, 1);
        assert_eq!(estimate.resource_exhausted, 1);
        assert_eq!(estimate.resource_exhausted_rate, Some(0.5));
        assert_eq!(estimate.peak_memory_bytes, Some(7_000_000));

        let prediction = store.predict_plan(
            "verify",
            "certificate",
            1024,
            &["load_semantics", "discharge_obligations"],
            Some(50),
            Some(4_000_000),
            None,
        );
        assert!(prediction.budget_exceed.available);
        let timeout = &prediction.budget_exceed.timeout;
        assert_eq!(timeout.exceed_likelihood, Some(1.0));
        let memory = &prediction.budget_exceed.memory;
        assert_eq!(memory.exceed_likelihood, Some(1.0));
        let phase0 = &prediction.phase_costs[0];
        assert!(phase0.available);
        assert_eq!(phase0.ms, Some(55.0));
        let phase1 = &prediction.phase_costs[1];
        assert!(!phase1.available);
        assert_eq!(phase1.ms, None);
    }

    #[test]
    fn heldout_evaluation_is_deterministic_and_counts_outcomes() {
        let mut store = ProfileStore::default();
        for index in 0..9u64 {
            let success = index % 3 != 2;
            let code = if success {
                None
            } else if index == 5 {
                Some("resource-exhausted-timeout")
            } else if index == 8 {
                Some("interrupted")
            } else {
                Some("claim-unresolved")
            };
            store.record_outcome(
                "verify",
                "certificate",
                rich_sample(
                    100.0 + index as f64,
                    success,
                    code,
                    Some(4_000_000 + index * 1000),
                    &[("load_semantics", 40.0 + index as f64)],
                    index + 1,
                ),
            );
        }
        let first = evaluate_heldout(&store);
        let second = evaluate_heldout(&store);
        assert_eq!(json::encode(&first), json::encode(&second));
        assert_eq!(first.get("total_samples").and_then(Json::as_u64), Some(9));
        assert_eq!(first.get("holdout_samples").and_then(Json::as_u64), Some(3));
        let holdout_outcomes = first.get("holdout_outcomes").unwrap();
        let interrupted = holdout_outcomes
            .get("interrupted")
            .and_then(Json::as_u64)
            .unwrap_or(0);
        let resource = holdout_outcomes
            .get("resource_exhausted")
            .and_then(Json::as_u64)
            .unwrap_or(0);
        assert!(
            interrupted + resource > 0,
            "holdout must include failed outcomes"
        );
        assert!(first
            .get("duration")
            .and_then(|d| d.get("evaluated"))
            .and_then(Json::as_u64)
            .is_some_and(|n| n > 0));
    }
}
