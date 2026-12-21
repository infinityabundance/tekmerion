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
    /// Real per-dependency elapsed measurements recorded from dependency/role
    /// steps where the run exposed them (for example claim roles or task steps).
    /// Empty when no per-dependency timing was recorded.
    pub dependency_durations_ms: BTreeMap<String, f64>,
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
        let mut dependencies = BTreeMap::new();
        for (dependency, ms) in &self.dependency_durations_ms {
            dependencies.insert(dependency.clone(), Json::Num(*ms));
        }
        map.insert("dependency_durations_ms".into(), Json::Obj(dependencies));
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
        let mut dependency_durations_ms = BTreeMap::new();
        if let Some(Json::Obj(dependencies)) = obj.get("dependency_durations_ms") {
            for (dependency, ms) in dependencies {
                if let Some(number) = ms.as_f64() {
                    if number.is_finite() && number >= 0.0 {
                        dependency_durations_ms.insert(dependency.clone(), number);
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
            dependency_durations_ms,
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
    pub total_point_ms: Option<f64>,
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
        let available =
            !self.steps.is_empty() && self.steps.iter().all(|step| step.point_ms.is_some());
        map.insert("available".into(), Json::Bool(available));
        map.insert("step_count".into(), Json::Num(self.steps.len() as f64));
        map.insert(
            "steps".into(),
            Json::Arr(self.steps.iter().map(Estimate::to_json).collect()),
        );
        map.insert(
            "total_point_ms".into(),
            self.total_point_ms.map(Json::Num).unwrap_or(Json::Null),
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

/// Shared summation rule for `estimate_plan` and phase-plan estimates: report
/// a total only when every step has an interval; otherwise withhold it and say
/// why. No partial or imputed total is produced.
pub fn plan_estimate_from_estimates(estimates: Vec<Estimate>) -> PlanEstimate {
    let all_bounded = !estimates.is_empty()
        && estimates
            .iter()
            .all(|estimate| estimate.lower_ms.is_some() && estimate.upper_ms.is_some());
    let (point, lower, upper) = if all_bounded {
        (
            estimates
                .iter()
                .all(|estimate| estimate.point_ms.is_some())
                .then(|| {
                    round3(
                        estimates
                            .iter()
                            .filter_map(|estimate| estimate.point_ms)
                            .sum::<f64>(),
                    )
                }),
            Some(round3(
                estimates
                    .iter()
                    .filter_map(|estimate| estimate.lower_ms)
                    .sum::<f64>(),
            )),
            Some(round3(
                estimates
                    .iter()
                    .filter_map(|estimate| estimate.upper_ms)
                    .sum::<f64>(),
            )),
        )
    } else {
        (None, None, None)
    };
    let confidence = estimates
        .iter()
        .map(|estimate| estimate.confidence)
        .min_by_key(|confidence| confidence.rank())
        .unwrap_or(Confidence::Unavailable);
    let note = if estimates.is_empty() {
        "total withheld: no step estimates were supplied".to_string()
    } else if all_bounded {
        format!(
            "sum of {} step estimates; each step interval is from its own recorded history",
            estimates.len()
        )
    } else {
        "total withheld: at least one step has no historical estimate".to_string()
    };
    PlanEstimate {
        steps: estimates,
        total_point_ms: point,
        total_lower_ms: lower,
        total_upper_ms: upper,
        confidence,
        note,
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
        plan_estimate_from_estimates(estimates)
    }

    /// Build a multi-phase plan estimate from recorded per-phase timing
    /// history. Each step is one ordered phase; the total uses the same
    /// summation rule as `estimate_plan` (a total is reported only when every
    /// phase has an interval, and the confidence is the weakest step). The
    /// profile calibration factor is applied to each phase point/bound and
    /// stated in `basis`.
    pub fn estimate_phase_plan(
        &self,
        operation: &str,
        target_class: &str,
        input_bytes: u64,
        phase_costs: &[PhaseCost],
    ) -> PlanEstimate {
        let profile = self.profile(operation, target_class);
        let factor = profile
            .map(|profile| profile.calibration.factor.clamp(0.25, 4.0))
            .unwrap_or(1.0);
        let observations = profile
            .map(|profile| profile.calibration.observations)
            .unwrap_or(0);
        let counts = profile.map(outcome_counts).unwrap_or_default();
        let (peak_memory_bytes, peak_memory_confidence, peak_memory_basis) = match profile {
            Some(profile) => predict_peak_memory(profile, input_bytes),
            None => (None, Confidence::Unavailable, "none".to_string()),
        };
        let estimates: Vec<Estimate> = phase_costs
            .iter()
            .map(|cost| {
                let step_operation = format!("{operation}:phase:{}", cost.phase);
                let bounded = cost.available
                    && cost.ms.is_some()
                    && cost.lower_ms.is_some()
                    && cost.upper_ms.is_some();
                if !bounded {
                    let reason = cost.note.clone().unwrap_or_else(|| {
                        "no historical timing recorded for this phase".to_string()
                    });
                    let mut estimate =
                        Estimate::unavailable(&step_operation, target_class, input_bytes, &reason);
                    estimate.basis = cost.basis.clone();
                    estimate.calibration_factor = factor;
                    estimate.calibration_observations = observations;
                    return estimate;
                }
                let ms = cost.ms.unwrap_or(0.0);
                let lower = cost.lower_ms.unwrap_or(ms);
                let upper = cost.upper_ms.unwrap_or(ms).max(ms);
                Estimate {
                    operation: step_operation,
                    target_class: target_class.to_string(),
                    input_bytes,
                    sample_count: cost.sample_count,
                    lower_ms: Some(round3((lower * factor).max(0.0))),
                    upper_ms: Some(round3((upper * factor).max(lower * factor).max(0.0))),
                    point_ms: Some(round3((ms * factor).max(0.0))),
                    confidence: cost.confidence,
                    calibration_factor: factor,
                    calibration_observations: observations,
                    basis: format!("phase_history:{} * calibration:{factor:.3}", cost.basis),
                    note: cost.note.clone(),
                    history_samples: counts.total as usize,
                    successes: counts.successes,
                    failures: counts.failures,
                    interrupted: counts.interrupted,
                    resource_exhausted: counts.resource_exhausted,
                    resource_exhausted_rate: counts.resource_exhausted_rate(),
                    peak_memory_bytes,
                    peak_memory_confidence,
                    peak_memory_basis: peak_memory_basis.clone(),
                }
            })
            .collect();
        plan_estimate_from_estimates(estimates)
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
            method: MEMORY_FORECAST_METHOD.to_string(),
            context_available: false,
            context_reason: MEMORY_CONTEXT_REASON.to_string(),
            quantile_low: 0.1,
            quantile_high: 0.9,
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

    /// Whether any selected profile sample carries a recorded duration for every
    /// requested dependency key.
    pub fn has_dependency_history(
        &self,
        operation: &str,
        target_class: &str,
        dependency_keys: &[&str],
    ) -> bool {
        if dependency_keys.is_empty() {
            return false;
        }
        let Some(profile) = self.profile(operation, target_class) else {
            return false;
        };
        let selected = select_size_matched(&profile.samples, 0);
        dependency_keys.iter().all(|key| {
            selected
                .iter()
                .any(|sample| sample.dependency_durations_ms.contains_key(*key))
        })
    }

    /// Combine critical-path dependency or phase durations, bounded
    /// parallelism and propagated empirical uncertainty into a duration
    /// forecast. Every value comes from persisted profile history; missing
    /// segments make the forecast explicitly unavailable rather than partial.
    pub fn predict_critical_path(
        &self,
        operation: &str,
        target_class: &str,
        input_bytes: u64,
        path: &[PathSegmentSpec],
        parallelism: u64,
        permitted_jobs: u64,
    ) -> CriticalPathEstimate {
        let parallelism = parallelism.max(1);
        let permitted_jobs = permitted_jobs.max(1);
        let parallelism_basis = if permitted_jobs <= 1 {
            "native verification is single-worker; --jobs values other than 1 are refused, so available parallelism=1".to_string()
        } else {
            format!(
                "caller permits {permitted_jobs} job(s); the critical-path dependency chain is serial, so no concurrency speedup is applied"
            )
        };
        let base = |available: bool,
                    reason: Option<String>,
                    segments: Vec<PathSegmentEstimate>,
                    point_ms: Option<f64>,
                    lower_ms: Option<f64>,
                    upper_ms: Option<f64>,
                    serial_sum_ms: Option<f64>,
                    confidence: Confidence,
                    calibration_factor: f64,
                    basis: String| CriticalPathEstimate {
            available,
            reason,
            method: CRITICAL_PATH_ETA_METHOD.to_string(),
            parallelism,
            permitted_jobs,
            parallelism_basis: parallelism_basis.clone(),
            segments,
            point_ms,
            lower_ms,
            upper_ms,
            serial_sum_ms,
            confidence,
            calibration_factor,
            quantile_low: 0.1,
            quantile_high: 0.9,
            uncertainty_method: CRITICAL_PATH_UNCERTAINTY_METHOD.to_string(),
            basis,
            note: None,
        };
        if path.is_empty() {
            return base(
                false,
                Some("no critical-path phases or dependencies were supplied; no path duration invented".to_string()),
                Vec::new(),
                None,
                None,
                None,
                None,
                Confidence::Unavailable,
                1.0,
                "none".to_string(),
            );
        }
        let Some(profile) = self.profile(operation, target_class) else {
            let segments = path
                .iter()
                .map(|spec| {
                    PathSegmentEstimate::unavailable(
                        spec,
                        "no historical profile for this operation/target class",
                    )
                })
                .collect();
            return base(
                false,
                Some(format!(
                    "no historical profile for {operation}/{target_class}; critical-path duration withheld"
                )),
                segments,
                None,
                None,
                None,
                None,
                Confidence::Unavailable,
                1.0,
                "none".to_string(),
            );
        };
        let factor = profile.calibration.factor.clamp(0.25, 4.0);
        let mut segments: Vec<PathSegmentEstimate> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        for spec in path {
            let (mut values, source) = segment_history_values(profile, input_bytes, spec);
            if values.is_empty() {
                missing.push(spec.id.clone());
                let reason = match (&spec.dependency, &spec.phase) {
                    (Some(dependency), Some(phase)) => format!(
                        "no historical dependency_durations_ms for {dependency} or phase_durations_ms for {phase}"
                    ),
                    (Some(dependency), None) => {
                        format!("no historical dependency_durations_ms for {dependency}")
                    }
                    (None, Some(phase)) => {
                        format!("no historical phase_durations_ms for {phase}")
                    }
                    (None, None) => "no historical timing key was supplied".to_string(),
                };
                segments.push(PathSegmentEstimate::unavailable(spec, &reason));
                continue;
            }
            values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let n = values.len();
            let (point, lower, upper) = empirical_interval(&values);
            let spread = spread_ratio(&values);
            let confidence = confidence_for(n, spread);
            let median = quantile(&values, 0.5);
            segments.push(PathSegmentEstimate {
                id: spec.id.clone(),
                available: true,
                source: source.to_string(),
                sample_count: n,
                point_ms: Some(round3(point)),
                lower_ms: Some(round3(lower)),
                upper_ms: Some(round3(upper.max(point))),
                confidence,
                basis: format!(
                    "{source}({n} sample(s), median {:.3} ms, 10th/90th quantiles {:.3}/{:.3} ms)",
                    median, lower, upper
                ),
                reason: None,
            });
        }
        if !missing.is_empty() {
            return base(
                false,
                Some(format!(
                    "no historical phase or dependency duration recorded for path segment(s): {}",
                    missing.join(", ")
                )),
                segments,
                None,
                None,
                None,
                None,
                Confidence::Unavailable,
                factor,
                "none".to_string(),
            );
        }
        let serial_point: f64 = segments.iter().filter_map(|segment| segment.point_ms).sum();
        let serial_lower: f64 = segments.iter().filter_map(|segment| segment.lower_ms).sum();
        let serial_upper: f64 = segments.iter().filter_map(|segment| segment.upper_ms).sum();
        let confidence = segments
            .iter()
            .map(|segment| segment.confidence)
            .min_by_key(|confidence| confidence.rank())
            .unwrap_or(Confidence::Unavailable);
        let point_ms = round3((serial_point * factor).max(0.0));
        let lower_ms = round3((serial_lower * factor).max(0.0));
        let upper_ms = round3((serial_upper * factor).max(serial_lower * factor).max(0.0));
        base(
            true,
            None,
            segments,
            Some(point_ms),
            Some(lower_ms),
            Some(upper_ms),
            Some(round3(serial_point.max(0.0))),
            confidence,
            factor,
            format!(
                "serial critical-path sum over {} segment(s) from persisted profile phase/dependency history; parallelism={parallelism} (permitted_jobs={permitted_jobs}); calibration factor {factor:.3}",
                path.len()
            ),
        )
    }

    /// Deterministically select the dominant remaining dependency from detected
    /// remaining dependencies (evidence: dependency duration history when
    /// present, otherwise recorded bytes) or, when no dependency remains, the
    /// largest segment on the available critical path. Ties break by path/id
    /// ascending then role ascending.
    pub fn dominant_remaining_dependency_json(
        &self,
        operation: &str,
        target_class: &str,
        input_bytes: u64,
        remaining: &[RemainingDependency],
        critical_path: &CriticalPathEstimate,
    ) -> Json {
        let selection_rule = if remaining.is_empty() {
            "largest median segment on the serial critical path"
        } else {
            "estimated dependency duration desc (from profile dependency history), then processed bytes desc, then path asc, then role asc"
        };
        let tie_break = if remaining.is_empty() {
            "point_ms desc, id asc"
        } else {
            "estimated_duration_ms desc, bytes desc, path asc, role asc"
        };
        let factor = self
            .profile(operation, target_class)
            .map(|profile| profile.calibration.factor.clamp(0.25, 4.0))
            .unwrap_or(1.0);
        if !remaining.is_empty() {
            let mut scored: Vec<(
                Option<f64>,
                Option<u64>,
                String,
                String,
                usize,
                Option<f64>,
                Option<f64>,
                Json,
            )> = Vec::new();
            for dependency in remaining {
                let (estimate, n, lower, upper) = self.dependency_estimate(
                    operation,
                    target_class,
                    input_bytes,
                    &[dependency.path.as_str(), dependency.role.as_str()],
                    factor,
                );
                let evidence = Json::object([
                    ("path", Json::Str(dependency.path.clone())),
                    ("role", Json::Str(dependency.role.clone())),
                    ("exists", Json::Bool(dependency.exists)),
                    (
                        "bytes",
                        dependency
                            .bytes
                            .map(|n| Json::Num(n as f64))
                            .unwrap_or(Json::Null),
                    ),
                    ("reason", Json::Str(dependency.reason.clone())),
                    (
                        "estimated_duration_ms",
                        estimate.map(Json::Num).unwrap_or(Json::Null),
                    ),
                    (
                        "duration_lower_ms",
                        lower.map(Json::Num).unwrap_or(Json::Null),
                    ),
                    (
                        "duration_upper_ms",
                        upper.map(Json::Num).unwrap_or(Json::Null),
                    ),
                    ("duration_sample_count", Json::Num(n as f64)),
                    (
                        "duration_source",
                        Json::Str(if n > 0 {
                            "profile:dependency_durations_ms".to_string()
                        } else {
                            "none (dependency duration history unavailable)".to_string()
                        }),
                    ),
                    (
                        "selection_basis",
                        Json::Str(if estimate.is_some() {
                            "recorded per-dependency duration history".to_string()
                        } else {
                            "recorded dependency bytes (no duration history)".to_string()
                        }),
                    ),
                ]);
                scored.push((
                    estimate,
                    dependency.bytes,
                    dependency.path.clone(),
                    dependency.role.clone(),
                    n,
                    lower,
                    upper,
                    evidence,
                ));
            }
            scored.sort_by(|a, b| {
                compare_option_f64_desc(a.0, b.0)
                    .then_with(|| compare_option_u64_desc(a.1, b.1))
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| a.3.cmp(&b.3))
            });
            let selected = scored
                .first()
                .expect("remaining dependency list is non-empty");
            let candidate_items: Vec<Json> =
                scored.iter().take(16).map(|item| item.7.clone()).collect();
            return Json::object([
                ("available", Json::Bool(true)),
                ("kind", Json::Str("remaining-dependency".to_string())),
                ("id", Json::Str(format!("{}:{}", selected.3, selected.2))),
                ("path", Json::Str(selected.2.clone())),
                ("role", Json::Str(selected.3.clone())),
                ("evidence", selected.7.clone()),
                ("selection_rule", Json::Str(selection_rule.to_string())),
                ("tie_break", Json::Str(tie_break.to_string())),
                ("candidate_count", Json::Num(scored.len() as f64)),
                ("candidates", Json::Arr(candidate_items)),
                ("reason", Json::Null),
                (
                    "basis",
                    Json::Str(format!(
                        "selected deterministically from {} remaining dependency candidate(s)",
                        scored.len()
                    )),
                ),
            ]);
        }
        if critical_path.available {
            if let Some(segment) = critical_path
                .segments
                .iter()
                .filter(|segment| segment.available && segment.point_ms.is_some())
                .max_by(|a, b| {
                    a.point_ms
                        .unwrap_or(0.0)
                        .partial_cmp(&b.point_ms.unwrap_or(0.0))
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| b.id.cmp(&a.id))
                })
            {
                return Json::object([
                    ("available", Json::Bool(true)),
                    ("kind", Json::Str("critical-path-segment".to_string())),
                    ("id", Json::Str(segment.id.clone())),
                    ("path", Json::Null),
                    ("role", Json::Null),
                    (
                        "evidence",
                        Json::object([
                            ("segment_id", Json::Str(segment.id.clone())),
                            ("source", Json::Str(segment.source.clone())),
                            ("sample_count", Json::Num(segment.sample_count as f64)),
                            (
                                "point_ms",
                                segment.point_ms.map(Json::Num).unwrap_or(Json::Null),
                            ),
                            (
                                "lower_ms",
                                segment.lower_ms.map(Json::Num).unwrap_or(Json::Null),
                            ),
                            (
                                "upper_ms",
                                segment.upper_ms.map(Json::Num).unwrap_or(Json::Null),
                            ),
                            (
                                "confidence",
                                Json::Str(segment.confidence.as_str().to_string()),
                            ),
                            ("basis", Json::Str(segment.basis.clone())),
                        ]),
                    ),
                    ("selection_rule", Json::Str(selection_rule.to_string())),
                    ("tie_break", Json::Str(tie_break.to_string())),
                    (
                        "candidate_count",
                        Json::Num(
                            critical_path
                                .segments
                                .iter()
                                .filter(|segment| segment.available)
                                .count() as f64,
                        ),
                    ),
                    (
                        "candidates",
                        Json::Arr(vec![Json::object([
                            ("segment_id", Json::Str(segment.id.clone())),
                            (
                                "point_ms",
                                segment.point_ms.map(Json::Num).unwrap_or(Json::Null),
                            ),
                        ])]),
                    ),
                    ("reason", Json::Null),
                    (
                        "basis",
                        Json::Str(
                            "no remaining missing/stale dependency; dominant critical-path segment reported from persisted phase/dependency history"
                                .to_string(),
                        ),
                    ),
                ]);
            }
        }
        Json::object([
            ("available", Json::Bool(false)),
            ("kind", Json::Null),
            ("id", Json::Null),
            ("path", Json::Null),
            ("role", Json::Null),
            ("evidence", Json::Null),
            ("selection_rule", Json::Str(selection_rule.to_string())),
            ("tie_break", Json::Str(tie_break.to_string())),
            ("candidate_count", Json::Num(0.0)),
            ("candidates", Json::Arr(Vec::new())),
            (
                "reason",
                Json::Str(
                    critical_path
                        .reason
                        .clone()
                        .unwrap_or_else(|| {
                            "no remaining missing/stale dependency and no available critical-path duration history"
                                .to_string()
                        }),
                ),
            ),
            (
                "basis",
                Json::Str("no dominant remaining dependency evidence available".to_string()),
            ),
        ])
    }

    fn dependency_estimate(
        &self,
        operation: &str,
        target_class: &str,
        input_bytes: u64,
        keys: &[&str],
        factor: f64,
    ) -> (Option<f64>, usize, Option<f64>, Option<f64>) {
        let Some(profile) = self.profile(operation, target_class) else {
            return (None, 0, None, None);
        };
        let selected = select_size_matched(&profile.samples, input_bytes);
        let mut values: Vec<f64> = Vec::new();
        for pass_success in [true, false] {
            let source: Vec<&Sample> = if pass_success {
                selected
                    .iter()
                    .copied()
                    .filter(|sample| sample.success)
                    .collect()
            } else {
                selected.clone()
            };
            for key in keys {
                for sample in &source {
                    if let Some(ms) = sample.dependency_durations_ms.get(*key) {
                        if ms.is_finite() && *ms >= 0.0 {
                            values.push(*ms);
                        }
                    }
                }
            }
            if !values.is_empty() {
                break;
            }
        }
        if values.is_empty() {
            return (None, 0, None, None);
        }
        values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let (point, lower, upper) = empirical_interval(&values);
        (
            Some(round3((point * factor).max(0.0))),
            values.len(),
            Some(round3((lower * factor).max(0.0))),
            Some(round3((upper * factor).max(lower * factor).max(0.0))),
        )
    }

    /// Build a deterministic snapshot of the ETA inputs for change explanation.
    pub fn eta_snapshot(
        &self,
        operation: &str,
        target_class: &str,
        prediction: &PlanPrediction,
        critical_path: &CriticalPathEstimate,
        parallelism: u64,
        permitted_jobs: u64,
        timeout_ms: Option<u64>,
        memory_limit_bytes: Option<u64>,
        cpu_limit_ms: Option<u64>,
        source: &str,
    ) -> EtaSnapshot {
        let profile = self.profile(operation, target_class);
        let outcomes = profile.map(outcome_counts).unwrap_or_default();
        let calibration_factor = profile.map(|p| p.calibration.factor);
        let calibration_observations = profile.map(|p| p.calibration.observations);
        let mut outcome_mix = BTreeMap::new();
        if let Some(profile) = profile {
            for sample in &profile.samples {
                *outcome_mix
                    .entry(sample.outcome_class().to_string())
                    .or_insert(0u64) += 1;
            }
        }
        let mut phase_medians_ms = BTreeMap::new();
        for cost in &prediction.phase_costs {
            if let Some(ms) = cost.ms {
                phase_medians_ms.insert(cost.phase.clone(), ms);
            }
        }
        let mut critical_path_segment_ms = BTreeMap::new();
        for segment in &critical_path.segments {
            if let Some(ms) = segment.point_ms {
                critical_path_segment_ms.insert(segment.id.clone(), ms);
            }
        }
        let (cache_hit_rate, cache_observations) = profile
            .map(|profile| {
                let mut hits = 0u64;
                let mut misses = 0u64;
                let mut observed = 0usize;
                for sample in &profile.samples {
                    if let (Some(h), Some(m)) = (sample.cache_hits, sample.cache_misses) {
                        if h + m > 0 {
                            hits += h;
                            misses += m;
                            observed += 1;
                        }
                    }
                }
                if observed > 0 && hits + misses > 0 {
                    (Some(round4(hits as f64 / (hits + misses) as f64)), observed)
                } else {
                    (None, 0)
                }
            })
            .unwrap_or((None, 0));
        EtaSnapshot {
            source: source.to_string(),
            point_ms: prediction.estimate.point_ms,
            lower_ms: prediction.estimate.lower_ms,
            upper_ms: prediction.estimate.upper_ms,
            confidence: prediction.estimate.confidence,
            sample_count: prediction.estimate.sample_count,
            history_samples: prediction.estimate.history_samples,
            successes: outcomes.successes,
            failures: outcomes.failures,
            interrupted: outcomes.interrupted,
            resource_exhausted: outcomes.resource_exhausted,
            calibration_factor,
            calibration_observations,
            parallelism: parallelism.max(1),
            permitted_jobs: permitted_jobs.max(1),
            critical_path_available: critical_path.available,
            critical_path_ids: critical_path
                .segments
                .iter()
                .map(|segment| segment.id.clone())
                .collect(),
            phase_medians_ms,
            critical_path_segment_ms,
            cache_hit_rate,
            cache_observations,
            timeout_ms,
            memory_limit_bytes,
            cpu_limit_ms,
            peak_memory_bytes: prediction.peak_memory.bytes,
            peak_memory_upper_bytes: prediction.peak_memory.upper_bytes,
            resource_exhausted_rate: prediction.estimate.resource_exhausted_rate,
            budget_exceed_probability: prediction.budget_exceed.probability,
            outcome_mix,
        }
    }

    /// Rebuild the profile history deterministically without the latest
    /// sample (ordered by recorded time, duration, outcome and input size) so
    /// the current estimate can be compared with the immediately prior state.
    pub fn prior_store_without_latest(
        &self,
        operation: &str,
        target_class: &str,
    ) -> Option<ProfileStore> {
        let profile = self.profile(operation, target_class)?;
        if profile.samples.len() < 2 {
            return None;
        }
        let mut indices: Vec<usize> = (0..profile.samples.len()).collect();
        indices.sort_by(|&a, &b| {
            compare_sample_order(&profile.samples[a], &profile.samples[b]).then(a.cmp(&b))
        });
        let drop_index = *indices.last()?;
        let mut prior = ProfileStore::default();
        prior.max_samples = self.max_samples.max(profile.samples.len());
        for (index, sample) in profile.samples.iter().enumerate() {
            if index == drop_index {
                continue;
            }
            prior.record_outcome(operation, target_class, sample.clone());
        }
        Some(prior)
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

pub const MEMORY_FORECAST_METHOD: &str = "empirical median of recorded per-run peak_memory_bytes samples; lower/upper bytes are the 10th/90th empirical quantiles (single sample widened 0.5x..2x; zero-spread widened 0.75x..1.25x); no per-phase or critical-path peak-memory history exists so whole-run peak is used";
pub const MEMORY_CONTEXT_REASON: &str = "profile samples record per-run peak_memory_bytes and phase elapsed durations, not per-phase or per-dependency peak memory";

#[derive(Clone, Debug)]
pub struct MemoryEstimate {
    pub available: bool,
    pub bytes: Option<u64>,
    pub lower_bytes: Option<u64>,
    pub upper_bytes: Option<u64>,
    pub confidence: Confidence,
    pub sample_count: usize,
    pub basis: String,
    pub method: String,
    pub context_available: bool,
    pub context_reason: String,
    pub quantile_low: f64,
    pub quantile_high: f64,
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
            method: "none".to_string(),
            context_available: false,
            context_reason: MEMORY_CONTEXT_REASON.to_string(),
            quantile_low: 0.1,
            quantile_high: 0.9,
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
            ("method", Json::Str(self.method.clone())),
            (
                "quantiles",
                Json::object([
                    ("low", Json::Num(self.quantile_low)),
                    ("high", Json::Num(self.quantile_high)),
                ]),
            ),
            (
                "context",
                Json::object([
                    ("available", Json::Bool(self.context_available)),
                    ("phase_memory_available", Json::Bool(false)),
                    ("critical_path_memory_available", Json::Bool(false)),
                    ("reason", Json::Str(self.context_reason.clone())),
                ]),
            ),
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

pub const CRITICAL_PATH_ETA_METHOD: &str = "serial critical-path quantile sum: per-segment median point, interval = sum of per-segment empirical 10th/90th quantiles scaled by the profile calibration factor; parallelism is bounded at the permitted single worker and no concurrency speedup is invented";
pub const CRITICAL_PATH_UNCERTAINTY_METHOD: &str = "propagate each segment's empirical 10th/90th quantile interval along the serial critical path by summation; a single-sample segment is widened to 0.5x..2x its median and a zero-spread segment to 0.75x..1.25x; no interval shrinkage across segments";

#[derive(Clone, Debug)]
pub struct PathSegmentSpec {
    pub id: String,
    pub phase: Option<String>,
    pub dependency: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PathSegmentEstimate {
    pub id: String,
    pub available: bool,
    pub source: String,
    pub sample_count: usize,
    pub point_ms: Option<f64>,
    pub lower_ms: Option<f64>,
    pub upper_ms: Option<f64>,
    pub confidence: Confidence,
    pub basis: String,
    pub reason: Option<String>,
}

impl PathSegmentEstimate {
    pub fn unavailable(spec: &PathSegmentSpec, reason: &str) -> Self {
        PathSegmentEstimate {
            id: spec.id.clone(),
            available: false,
            source: "none".to_string(),
            sample_count: 0,
            point_ms: None,
            lower_ms: None,
            upper_ms: None,
            confidence: Confidence::Unavailable,
            basis: "none".to_string(),
            reason: Some(reason.to_string()),
        }
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::Str(self.id.clone())),
            ("available", Json::Bool(self.available)),
            ("source", Json::Str(self.source.clone())),
            ("sample_count", Json::Num(self.sample_count as f64)),
            (
                "point_ms",
                self.point_ms.map(Json::Num).unwrap_or(Json::Null),
            ),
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
            ("basis", Json::Str(self.basis.clone())),
            (
                "reason",
                self.reason.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
        ])
    }
}

#[derive(Clone, Debug)]
pub struct CriticalPathEstimate {
    pub available: bool,
    pub reason: Option<String>,
    pub method: String,
    pub parallelism: u64,
    pub permitted_jobs: u64,
    pub parallelism_basis: String,
    pub segments: Vec<PathSegmentEstimate>,
    pub point_ms: Option<f64>,
    pub lower_ms: Option<f64>,
    pub upper_ms: Option<f64>,
    pub serial_sum_ms: Option<f64>,
    pub confidence: Confidence,
    pub calibration_factor: f64,
    pub quantile_low: f64,
    pub quantile_high: f64,
    pub uncertainty_method: String,
    pub basis: String,
    pub note: Option<String>,
}

impl CriticalPathEstimate {
    pub fn parallelism_json(&self) -> Json {
        Json::object([
            ("workers", Json::Num(self.parallelism as f64)),
            ("permitted_jobs", Json::Num(self.permitted_jobs as f64)),
            ("bounded", Json::Bool(true)),
            ("basis", Json::Str(self.parallelism_basis.clone())),
        ])
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("available", Json::Bool(self.available)),
            ("method", Json::Str(self.method.clone())),
            (
                "reason",
                self.reason.clone().map(Json::Str).unwrap_or(Json::Null),
            ),
            ("parallelism", self.parallelism_json()),
            (
                "segments",
                Json::Arr(
                    self.segments
                        .iter()
                        .map(PathSegmentEstimate::to_json)
                        .collect(),
                ),
            ),
            (
                "point_ms",
                self.point_ms.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "lower_ms",
                self.lower_ms.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "upper_ms",
                self.upper_ms.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "serial_sum_ms",
                self.serial_sum_ms.map(Json::Num).unwrap_or(Json::Null),
            ),
            (
                "confidence",
                Json::Str(self.confidence.as_str().to_string()),
            ),
            ("calibration_factor", Json::Num(self.calibration_factor)),
            (
                "quantiles",
                Json::object([
                    ("low", Json::Num(self.quantile_low)),
                    ("high", Json::Num(self.quantile_high)),
                    (
                        "small_sample_widening",
                        Json::Str(
                            "one sample: 0.5x..2x median; zero spread: 0.75x..1.25x median"
                                .to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "uncertainty_method",
                Json::Str(self.uncertainty_method.clone()),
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
pub struct RemainingDependency {
    pub path: String,
    pub role: String,
    pub exists: bool,
    pub bytes: Option<u64>,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct EtaSnapshot {
    pub source: String,
    pub point_ms: Option<f64>,
    pub lower_ms: Option<f64>,
    pub upper_ms: Option<f64>,
    pub confidence: Confidence,
    pub sample_count: usize,
    pub history_samples: usize,
    pub successes: u64,
    pub failures: u64,
    pub interrupted: u64,
    pub resource_exhausted: u64,
    pub calibration_factor: Option<f64>,
    pub calibration_observations: Option<u64>,
    pub parallelism: u64,
    pub permitted_jobs: u64,
    pub critical_path_available: bool,
    pub critical_path_ids: Vec<String>,
    pub phase_medians_ms: BTreeMap<String, f64>,
    pub critical_path_segment_ms: BTreeMap<String, f64>,
    pub cache_hit_rate: Option<f64>,
    pub cache_observations: usize,
    pub timeout_ms: Option<u64>,
    pub memory_limit_bytes: Option<u64>,
    pub cpu_limit_ms: Option<u64>,
    pub peak_memory_bytes: Option<u64>,
    pub peak_memory_upper_bytes: Option<u64>,
    pub resource_exhausted_rate: Option<f64>,
    pub budget_exceed_probability: Option<f64>,
    pub outcome_mix: BTreeMap<String, u64>,
}

impl EtaSnapshot {
    pub fn summary_json(&self) -> Json {
        let opt_num = |value: Option<f64>| value.map(Json::Num).unwrap_or(Json::Null);
        let opt_u64 = |value: Option<u64>| value.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null);
        Json::object([
            ("source", Json::Str(self.source.clone())),
            ("point_ms", opt_num(self.point_ms)),
            ("lower_ms", opt_num(self.lower_ms)),
            ("upper_ms", opt_num(self.upper_ms)),
            (
                "confidence",
                Json::Str(self.confidence.as_str().to_string()),
            ),
            ("sample_count", Json::Num(self.sample_count as f64)),
            ("history_samples", Json::Num(self.history_samples as f64)),
            ("successes", Json::Num(self.successes as f64)),
            ("failures", Json::Num(self.failures as f64)),
            ("interrupted", Json::Num(self.interrupted as f64)),
            (
                "resource_exhausted",
                Json::Num(self.resource_exhausted as f64),
            ),
            ("calibration_factor", opt_num(self.calibration_factor)),
            (
                "calibration_observations",
                opt_u64(self.calibration_observations),
            ),
            ("parallelism", Json::Num(self.parallelism as f64)),
            ("permitted_jobs", Json::Num(self.permitted_jobs as f64)),
            (
                "critical_path_available",
                Json::Bool(self.critical_path_available),
            ),
            (
                "critical_path_ids",
                Json::Arr(
                    self.critical_path_ids
                        .iter()
                        .map(|id| Json::Str(id.clone()))
                        .collect(),
                ),
            ),
            (
                "phase_medians_ms",
                Json::Obj(
                    self.phase_medians_ms
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::Num(*v)))
                        .collect(),
                ),
            ),
            (
                "critical_path_segment_ms",
                Json::Obj(
                    self.critical_path_segment_ms
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::Num(*v)))
                        .collect(),
                ),
            ),
            ("cache_hit_rate", opt_num(self.cache_hit_rate)),
            (
                "cache_observations",
                Json::Num(self.cache_observations as f64),
            ),
            ("timeout_ms", opt_u64(self.timeout_ms)),
            ("memory_limit_bytes", opt_u64(self.memory_limit_bytes)),
            ("cpu_limit_ms", opt_u64(self.cpu_limit_ms)),
            ("peak_memory_bytes", opt_u64(self.peak_memory_bytes)),
            (
                "peak_memory_upper_bytes",
                opt_u64(self.peak_memory_upper_bytes),
            ),
            (
                "resource_exhausted_rate",
                opt_num(self.resource_exhausted_rate),
            ),
            (
                "budget_exceed_probability",
                opt_num(self.budget_exceed_probability),
            ),
            (
                "outcome_mix",
                Json::Obj(
                    self.outcome_mix
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::Num(*v as f64)))
                        .collect(),
                ),
            ),
        ])
    }
}

/// Deterministically explain why the estimated duration changed between a
/// prior snapshot (estimate/plan/run state) and the current snapshot. Only
/// causes with an actual numeric/evidence difference are reported; when no
/// prior estimate exists the explanation is unavailable and no percentage is
/// invented.
pub fn explain_eta_change(prior: Option<&EtaSnapshot>, current: &EtaSnapshot) -> Json {
    let current_json = current.summary_json();
    let prior_json = prior.map(EtaSnapshot::summary_json).unwrap_or(Json::Null);
    let Some(prior) = prior else {
        return Json::object([
            ("available", Json::Bool(false)),
            (
                "reason",
                Json::Str(
                    "no prior estimate, plan or run history is available for this operation/target class; ETA change cannot be explained"
                        .to_string(),
                ),
            ),
            ("prior", Json::Null),
            ("current", current_json),
            ("delta_ms", Json::Null),
            ("delta_percent", Json::Null),
            ("unchanged", Json::Bool(false)),
            ("causes", Json::Arr(Vec::new())),
            ("cause_codes", Json::Arr(Vec::new())),
            ("method", Json::Str(ETA_CHANGE_METHOD.to_string())),
        ]);
    };
    let (Some(prior_point), Some(current_point)) = (prior.point_ms, current.point_ms) else {
        return Json::object([
            ("available", Json::Bool(false)),
            (
                "reason",
                Json::Str(
                    "prior or current duration point is unavailable; ETA change cannot be explained"
                        .to_string(),
                ),
            ),
            ("prior", prior_json),
            ("current", current_json),
            ("delta_ms", Json::Null),
            ("delta_percent", Json::Null),
            ("unchanged", Json::Bool(false)),
            ("causes", Json::Arr(Vec::new())),
            ("cause_codes", Json::Arr(Vec::new())),
            ("method", Json::Str(ETA_CHANGE_METHOD.to_string())),
        ]);
    };
    let delta_ms = round3(current_point - prior_point);
    let delta_percent = if prior_point > 0.0 {
        Some(round3((current_point - prior_point) / prior_point * 100.0))
    } else {
        None
    };
    let mut causes: Vec<Json> = Vec::new();
    if prior.critical_path_available != current.critical_path_available
        || prior.critical_path_ids != current.critical_path_ids
    {
        let added: Vec<String> = current
            .critical_path_ids
            .iter()
            .filter(|id| !prior.critical_path_ids.contains(id))
            .cloned()
            .collect();
        let removed: Vec<String> = prior
            .critical_path_ids
            .iter()
            .filter(|id| !current.critical_path_ids.contains(id))
            .cloned()
            .collect();
        push_eta_cause(
            &mut causes,
            "critical_path_changed",
            "critical_path",
            Json::object([
                ("available", Json::Bool(prior.critical_path_available)),
                (
                    "ids",
                    Json::Arr(prior.critical_path_ids.iter().cloned().map(Json::Str).collect()),
                ),
            ]),
            Json::object([
                ("available", Json::Bool(current.critical_path_available)),
                (
                    "ids",
                    Json::Arr(
                        current
                            .critical_path_ids
                            .iter()
                            .cloned()
                            .map(Json::Str)
                            .collect(),
                    ),
                ),
            ]),
            format!(
                "critical-path set/availability changed: added [{}], removed [{}], available {} -> {}",
                added.join(", "),
                removed.join(", "),
                prior.critical_path_available,
                current.critical_path_available
            ),
        );
    }
    let mut phase_changes = Vec::new();
    let keys: std::collections::BTreeSet<&String> = prior
        .phase_medians_ms
        .keys()
        .chain(prior.critical_path_segment_ms.keys())
        .chain(current.phase_medians_ms.keys())
        .chain(current.critical_path_segment_ms.keys())
        .collect();
    for key in keys {
        let prior_value = prior
            .critical_path_segment_ms
            .get(key)
            .copied()
            .or_else(|| prior.phase_medians_ms.get(key).copied());
        let current_value = current
            .critical_path_segment_ms
            .get(key)
            .copied()
            .or_else(|| current.phase_medians_ms.get(key).copied());
        if !option_f64_close(prior_value, current_value, 1e-9) {
            phase_changes.push(Json::object([
                ("phase", Json::Str(key.clone())),
                ("prior_ms", prior_value.map(Json::Num).unwrap_or(Json::Null)),
                (
                    "current_ms",
                    current_value.map(Json::Num).unwrap_or(Json::Null),
                ),
            ]));
        }
    }
    if !phase_changes.is_empty() {
        push_eta_cause(
            &mut causes,
            "historical_phase_durations_changed",
            "phase_durations_ms",
            prior_json.clone(),
            current_json.clone(),
            format!(
                "historical phase/dependency median durations changed for {} phase/segment(s)",
                phase_changes.len()
            ),
        );
        if let Some(map) = causes.last_mut().and_then(Json::as_obj_mut) {
            map.insert("changes".into(), Json::Arr(phase_changes));
        }
    }
    if prior.history_samples != current.history_samples
        || prior.sample_count != current.sample_count
    {
        push_eta_cause(
            &mut causes,
            "sample_count_changed",
            "sample_count",
            Json::object([
                ("history_samples", Json::Num(prior.history_samples as f64)),
                ("sample_count", Json::Num(prior.sample_count as f64)),
            ]),
            Json::object([
                ("history_samples", Json::Num(current.history_samples as f64)),
                ("sample_count", Json::Num(current.sample_count as f64)),
            ]),
            format!(
                "historical sample count changed: history {} -> {}, interval sample_count {} -> {}",
                prior.history_samples,
                current.history_samples,
                prior.sample_count,
                current.sample_count
            ),
        );
    }
    if prior.parallelism != current.parallelism || prior.permitted_jobs != current.permitted_jobs {
        push_eta_cause(
            &mut causes,
            "parallelism_changed",
            "parallelism",
            Json::object([
                ("workers", Json::Num(prior.parallelism as f64)),
                ("permitted_jobs", Json::Num(prior.permitted_jobs as f64)),
            ]),
            Json::object([
                ("workers", Json::Num(current.parallelism as f64)),
                ("permitted_jobs", Json::Num(current.permitted_jobs as f64)),
            ]),
            format!(
                "assumed parallelism changed: workers {} -> {}, permitted jobs {} -> {}",
                prior.parallelism,
                current.parallelism,
                prior.permitted_jobs,
                current.permitted_jobs
            ),
        );
    }
    if !option_f64_close(prior.cache_hit_rate, current.cache_hit_rate, 1e-9)
        || prior.cache_observations != current.cache_observations
    {
        push_eta_cause(
            &mut causes,
            "cache_reuse_changed",
            "cache_hit_rate",
            Json::object([
                (
                    "hit_rate",
                    prior.cache_hit_rate.map(Json::Num).unwrap_or(Json::Null),
                ),
                (
                    "observations",
                    Json::Num(prior.cache_observations as f64),
                ),
            ]),
            Json::object([
                (
                    "hit_rate",
                    current.cache_hit_rate.map(Json::Num).unwrap_or(Json::Null),
                ),
                (
                    "observations",
                    Json::Num(current.cache_observations as f64),
                ),
            ]),
            format!(
                "observed cache reuse changed: hit rate {:?} -> {:?} over {} -> {} observed sample(s)",
                prior.cache_hit_rate, current.cache_hit_rate, prior.cache_observations, current.cache_observations
            ),
        );
    }
    if prior.timeout_ms != current.timeout_ms
        || prior.memory_limit_bytes != current.memory_limit_bytes
        || prior.cpu_limit_ms != current.cpu_limit_ms
    {
        push_eta_cause(
            &mut causes,
            "resource_budget_changed",
            "resource_budget",
            Json::object([
                ("timeout_ms", prior.timeout_ms.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
                ("memory_limit_bytes", prior.memory_limit_bytes.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
                ("cpu_limit_ms", prior.cpu_limit_ms.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
            ]),
            Json::object([
                ("timeout_ms", current.timeout_ms.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
                ("memory_limit_bytes", current.memory_limit_bytes.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
                ("cpu_limit_ms", current.cpu_limit_ms.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
            ]),
            format!(
                "resource budget changed: timeout {} -> {}, memory limit {} -> {}, cpu limit {} -> {}",
                fmt_opt_u64(prior.timeout_ms),
                fmt_opt_u64(current.timeout_ms),
                fmt_opt_u64(prior.memory_limit_bytes),
                fmt_opt_u64(current.memory_limit_bytes),
                fmt_opt_u64(prior.cpu_limit_ms),
                fmt_opt_u64(current.cpu_limit_ms)
            ),
        );
    }
    if prior.peak_memory_bytes != current.peak_memory_bytes
        || prior.peak_memory_upper_bytes != current.peak_memory_upper_bytes
        || !option_f64_close(
            prior.budget_exceed_probability,
            current.budget_exceed_probability,
            1e-4,
        )
    {
        push_eta_cause(
            &mut causes,
            "memory_pressure_changed",
            "memory_pressure",
            Json::object([
                ("peak_memory_bytes", prior.peak_memory_bytes.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
                ("peak_memory_upper_bytes", prior.peak_memory_upper_bytes.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
                ("resource_exhausted_rate", prior.resource_exhausted_rate.map(Json::Num).unwrap_or(Json::Null)),
                ("budget_exceed_probability", prior.budget_exceed_probability.map(Json::Num).unwrap_or(Json::Null)),
            ]),
            Json::object([
                ("peak_memory_bytes", current.peak_memory_bytes.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
                ("peak_memory_upper_bytes", current.peak_memory_upper_bytes.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null)),
                ("resource_exhausted_rate", current.resource_exhausted_rate.map(Json::Num).unwrap_or(Json::Null)),
                ("budget_exceed_probability", current.budget_exceed_probability.map(Json::Num).unwrap_or(Json::Null)),
            ]),
            format!(
                "memory pressure/risk changed: peak {} -> {} bytes, resource-exhausted rate {:?} -> {:?}, budget-exceed probability {:?} -> {:?}",
                fmt_opt_u64(prior.peak_memory_bytes),
                fmt_opt_u64(current.peak_memory_bytes),
                prior.resource_exhausted_rate,
                current.resource_exhausted_rate,
                prior.budget_exceed_probability,
                current.budget_exceed_probability
            ),
        );
    }
    if !option_f64_close(prior.calibration_factor, current.calibration_factor, 1e-9)
        || prior.calibration_observations != current.calibration_observations
    {
        push_eta_cause(
            &mut causes,
            "calibration_changed",
            "calibration",
            Json::object([
                (
                    "factor",
                    prior
                        .calibration_factor
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "observations",
                    prior
                        .calibration_observations
                        .map(|n| Json::Num(n as f64))
                        .unwrap_or(Json::Null),
                ),
            ]),
            Json::object([
                (
                    "factor",
                    current
                        .calibration_factor
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "observations",
                    current
                        .calibration_observations
                        .map(|n| Json::Num(n as f64))
                        .unwrap_or(Json::Null),
                ),
            ]),
            format!(
                "calibration changed: factor {:?} -> {:?}, observations {:?} -> {:?}",
                prior.calibration_factor,
                current.calibration_factor,
                prior.calibration_observations,
                current.calibration_observations
            ),
        );
    }
    if prior.successes != current.successes
        || prior.failures != current.failures
        || prior.interrupted != current.interrupted
        || prior.resource_exhausted != current.resource_exhausted
        || prior.outcome_mix != current.outcome_mix
    {
        push_eta_cause(
            &mut causes,
            "outcome_mix_changed",
            "outcome_mix",
            Json::object([
                ("successes", Json::Num(prior.successes as f64)),
                ("failures", Json::Num(prior.failures as f64)),
                ("interrupted", Json::Num(prior.interrupted as f64)),
                ("resource_exhausted", Json::Num(prior.resource_exhausted as f64)),
                ("outcome_mix", Json::Obj(prior.outcome_mix.iter().map(|(k, v)| (k.clone(), Json::Num(*v as f64))).collect())),
            ]),
            Json::object([
                ("successes", Json::Num(current.successes as f64)),
                ("failures", Json::Num(current.failures as f64)),
                ("interrupted", Json::Num(current.interrupted as f64)),
                ("resource_exhausted", Json::Num(current.resource_exhausted as f64)),
                ("outcome_mix", Json::Obj(current.outcome_mix.iter().map(|(k, v)| (k.clone(), Json::Num(*v as f64))).collect())),
            ]),
            format!(
                "outcome mix changed: success/failure/interrupted/resource-exhausted {} / {} / {} / {} -> {} / {} / {} / {}",
                prior.successes, prior.failures, prior.interrupted, prior.resource_exhausted,
                current.successes, current.failures, current.interrupted, current.resource_exhausted
            ),
        );
    }
    if prior.confidence != current.confidence {
        push_eta_cause(
            &mut causes,
            "confidence_changed",
            "confidence",
            Json::Str(prior.confidence.as_str().to_string()),
            Json::Str(current.confidence.as_str().to_string()),
            format!(
                "estimate confidence changed: {} -> {}",
                prior.confidence.as_str(),
                current.confidence.as_str()
            ),
        );
    }
    if causes.is_empty() && delta_ms.abs() > 1e-9 {
        push_eta_cause(
            &mut causes,
            "estimate_changed",
            "point_ms",
            Json::Num(prior_point),
            Json::Num(current_point),
            format!(
                "duration point changed by {delta_ms:.3} ms without a tracked input difference"
            ),
        );
    }
    let cause_codes: Vec<Json> = causes
        .iter()
        .filter_map(|cause| cause.get("code").and_then(Json::as_str))
        .map(|code| Json::Str(code.to_string()))
        .collect();
    let unchanged = causes.is_empty() && delta_ms.abs() <= 1e-9;
    Json::object([
        ("available", Json::Bool(true)),
        ("reason", Json::Null),
        ("prior", prior_json),
        ("current", current_json),
        ("delta_ms", Json::Num(delta_ms)),
        (
            "delta_percent",
            delta_percent.map(Json::Num).unwrap_or(Json::Null),
        ),
        ("unchanged", Json::Bool(unchanged)),
        ("causes", Json::Arr(causes)),
        ("cause_codes", Json::Arr(cause_codes)),
        ("method", Json::Str(ETA_CHANGE_METHOD.to_string())),
        (
            "note",
            Json::Str(
                "ranges and causes are derived only from the supplied prior/current snapshot fields; no fixed percentage estimate is used"
                    .to_string(),
            ),
        ),
    ])
}

pub const ETA_CHANGE_METHOD: &str = "deterministic field-by-field comparison of prior and current ETA inputs (critical path, phase medians, sample count, parallelism, cache reuse, resource budget/memory pressure, calibration, outcome mix); causes are emitted only when the corresponding recorded values differ";

fn push_eta_cause(
    causes: &mut Vec<Json>,
    code: &str,
    field: &str,
    prior_value: Json,
    current_value: Json,
    description: String,
) {
    causes.push(Json::object([
        ("code", Json::Str(code.to_string())),
        ("field", Json::Str(field.to_string())),
        ("prior", prior_value),
        ("current", current_value),
        ("description", Json::Str(description)),
    ]));
}

fn fmt_opt_u64(value: Option<u64>) -> String {
    value
        .map(|n| n.to_string())
        .unwrap_or_else(|| "none".to_string())
}

fn option_f64_close(a: Option<f64>, b: Option<f64>, epsilon: f64) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => (x - y).abs() <= epsilon,
        _ => false,
    }
}

fn compare_option_f64_desc(a: Option<f64>, b: Option<f64>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => y.partial_cmp(&x).unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn compare_option_u64_desc(a: Option<u64>, b: Option<u64>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => y.cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn compare_sample_order(a: &Sample, b: &Sample) -> std::cmp::Ordering {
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
}

fn empirical_interval(sorted: &[f64]) -> (f64, f64, f64) {
    let n = sorted.len();
    if n == 0 {
        return (0.0, 0.0, 0.0);
    }
    let median = quantile(sorted, 0.5);
    if n == 1 {
        return (median, median * 0.5, median * 2.0);
    }
    let low = quantile(sorted, 0.1);
    let high = quantile(sorted, 0.9);
    if (high - low).abs() < 1e-9 {
        (median, median * 0.75, median * 1.25)
    } else {
        (median, low, high)
    }
}

fn spread_ratio(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 1.0;
    }
    if values[0] > 0.0 {
        values[values.len() - 1] / values[0]
    } else if values[values.len() - 1] > 0.0 {
        f64::INFINITY
    } else {
        1.0
    }
}

fn segment_history_values(
    profile: &Profile,
    input_bytes: u64,
    spec: &PathSegmentSpec,
) -> (Vec<f64>, &'static str) {
    let selected = select_size_matched(&profile.samples, input_bytes);
    if let Some(dependency) = &spec.dependency {
        // Prefer successful size-matched samples for this dependency, then all
        // samples; fall back to the phase key when no dependency timing exists.
        for source in [
            selected
                .iter()
                .copied()
                .filter(|sample| sample.success)
                .collect::<Vec<&Sample>>(),
            selected.clone(),
        ] {
            let mut values = Vec::new();
            let _ = dependency;
            for sample in &source {
                if let Some(ms) = sample.dependency_durations_ms.get(dependency.as_str()) {
                    if ms.is_finite() && *ms >= 0.0 {
                        values.push(*ms);
                    }
                }
            }
            if !values.is_empty() {
                return (values, "profile:dependency_durations_ms");
            }
        }
    }
    if let Some(phase) = &spec.phase {
        for source in [
            selected
                .iter()
                .copied()
                .filter(|sample| sample.success)
                .collect::<Vec<&Sample>>(),
            profile.samples.iter().collect::<Vec<&Sample>>(),
        ] {
            let mut values = Vec::new();
            for sample in source {
                if let Some(ms) = sample.phase_durations_ms.get(phase.as_str()) {
                    if ms.is_finite() && *ms >= 0.0 {
                        values.push(*ms);
                    }
                }
            }
            if !values.is_empty() {
                return (values, "profile:phase_durations_ms");
            }
        }
    }
    (Vec::new(), "none")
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
    let mut duration_by_outcome: BTreeMap<String, (usize, f64, f64, usize, usize)> =
        BTreeMap::new();
    let mut interval_eval = 0usize;
    let mut interval_hits = 0usize;
    let mut memory_eval = 0usize;
    let mut memory_abs_errors: Vec<f64> = Vec::new();
    let mut memory_rel_errors: Vec<f64> = Vec::new();
    let mut memory_interval_eval = 0usize;
    let mut memory_interval_hits = 0usize;
    let mut memory_by_outcome: BTreeMap<String, (usize, f64, f64, usize, usize)> = BTreeMap::new();
    let mut budget_eval = 0usize;
    let mut brier_sum = 0.0f64;
    let mut resource_actual = 0usize;
    let mut exhaustion_by_outcome: BTreeMap<String, (usize, usize, f64, f64)> = BTreeMap::new();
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
                    let class = sample.outcome_class().to_string();
                    let entry = duration_by_outcome
                        .entry(class)
                        .or_insert((0, 0.0, 0.0, 0, 0));
                    entry.0 += 1;
                    entry.1 += abs;
                    entry.2 += rel;
                    if let (Some(lower), Some(upper)) = (estimate.lower_ms, estimate.upper_ms) {
                        interval_eval += 1;
                        let hit = sample.duration_ms >= lower && sample.duration_ms <= upper;
                        if hit {
                            interval_hits += 1;
                        }
                        entry.3 += 1;
                        if hit {
                            entry.4 += 1;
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
                    let class = sample.outcome_class().to_string();
                    let entry = memory_by_outcome
                        .entry(class)
                        .or_insert((0, 0.0, 0.0, 0, 0));
                    entry.0 += 1;
                    entry.1 += abs;
                    entry.2 += rel;
                    if let (Some(lower), Some(upper)) =
                        (predicted.lower_bytes, predicted.upper_bytes)
                    {
                        memory_interval_eval += 1;
                        let hit = actual_memory >= lower && actual_memory <= upper;
                        if hit {
                            memory_interval_hits += 1;
                        }
                        entry.3 += 1;
                        if hit {
                            entry.4 += 1;
                        }
                    }
                }
            }
            if let Some(predicted_rate) = estimate.resource_exhausted_rate {
                budget_eval += 1;
                let class = sample.outcome_class().to_string();
                let is_exhausted = class == "resource_exhausted";
                let actual = if is_exhausted {
                    resource_actual += 1;
                    1.0
                } else {
                    0.0
                };
                let squared = (predicted_rate - actual) * (predicted_rate - actual);
                brier_sum += squared;
                let entry = exhaustion_by_outcome
                    .entry(class)
                    .or_insert((0, 0, 0.0, 0.0));
                entry.0 += 1;
                if is_exhausted {
                    entry.1 += 1;
                }
                entry.2 += squared;
                entry.3 += predicted_rate;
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
    let coverage_json = |hits: usize, evaluated: usize| -> Json {
        if evaluated > 0 {
            Json::Num(round4(hits as f64 / evaluated as f64))
        } else {
            Json::Null
        }
    };
    let mut by_outcome_json = BTreeMap::new();
    for (class, (count, abs_sum, rel_sum, int_eval, int_hits)) in &duration_by_outcome {
        by_outcome_json.insert(
            class.clone(),
            Json::object([
                ("evaluated", Json::Num(*count as f64)),
                ("mae_ms", Json::Num(round4(abs_sum / *count as f64))),
                (
                    "mean_abs_relative_error",
                    Json::Num(round4(rel_sum / *count as f64)),
                ),
                ("interval_evaluated", Json::Num(*int_eval as f64)),
                ("interval_coverage", coverage_json(*int_hits, *int_eval)),
            ]),
        );
    }
    let mut memory_by_outcome_json = BTreeMap::new();
    for (class, (count, abs_sum, rel_sum, int_eval, int_hits)) in &memory_by_outcome {
        memory_by_outcome_json.insert(
            class.clone(),
            Json::object([
                ("evaluated", Json::Num(*count as f64)),
                ("mae_bytes", Json::Num(round4(abs_sum / *count as f64))),
                (
                    "mean_abs_relative_error",
                    Json::Num(round4(rel_sum / *count as f64)),
                ),
                ("interval_evaluated", Json::Num(*int_eval as f64)),
                ("interval_coverage", coverage_json(*int_hits, *int_eval)),
            ]),
        );
    }
    let mut exhaustion_by_outcome_json = BTreeMap::new();
    for (class, (count, actual_count, brier, pred_sum)) in &exhaustion_by_outcome {
        exhaustion_by_outcome_json.insert(
            class.clone(),
            Json::object([
                ("evaluated", Json::Num(*count as f64)),
                ("actual_resource_exhausted", Json::Num(*actual_count as f64)),
                ("brier_score", Json::Num(round4(brier / *count as f64))),
                (
                    "mean_predicted_probability",
                    Json::Num(round4(pred_sum / *count as f64)),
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
    let small_sample_limitation = if holdout_samples > 0 && holdout_samples < 10 {
        Json::Str(format!(
            "held-out sample count is {holdout_samples} (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty"
        ))
    } else {
        Json::Null
    };
    Json::object([
        (
            "schema",
            Json::Str("tekmerion.calibration-eval/1".to_string()),
        ),
        (
            "split",
            Json::object([
                ("deterministic", Json::Bool(true)),
                (
                    "method",
                    Json::Str("every-third holdout after deterministic ordering; last sample held out for two-sample profiles".to_string()),
                ),
                (
                    "order",
                    Json::Arr(vec![
                        Json::Str("recorded_unix_ms".to_string()),
                        Json::Str("duration_ms".to_string()),
                        Json::Str("success".to_string()),
                        Json::Str("error_code".to_string()),
                        Json::Str("input_bytes".to_string()),
                    ]),
                ),
                (
                    "holdout_rule",
                    Json::Str("index % 3 == 2, plus the last sample of a two-sample profile".to_string()),
                ),
                (
                    "outcomes_included",
                    Json::Arr(vec![
                        Json::Str("success".to_string()),
                        Json::Str("failure".to_string()),
                        Json::Str("interrupted".to_string()),
                        Json::Str("resource_exhausted".to_string()),
                    ]),
                ),
                ("wall_clock_used", Json::Bool(false)),
                ("randomness_used", Json::Bool(false)),
            ]),
        ),
        ("profiles", Json::Num(profiles_count as f64)),
        ("total_samples", Json::Num(total_samples as f64)),
        ("train_samples", Json::Num(train_samples as f64)),
        ("holdout_samples", Json::Num(holdout_samples as f64)),
        ("outcome_counts", counts_json(&outcome_counts_total)),
        ("holdout_outcomes", counts_json(&outcome_counts_holdout)),
        ("small_sample_limitation", small_sample_limitation),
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
                ("interval_coverage", coverage_json(interval_hits, interval_eval)),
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
                (
                    "interval_coverage",
                    coverage_json(memory_interval_hits, memory_interval_eval),
                ),
                (
                    "interval_evaluated",
                    Json::Num(memory_interval_eval as f64),
                ),
                ("by_outcome", Json::Obj(memory_by_outcome_json)),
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
                ("by_outcome", Json::Obj(exhaustion_by_outcome_json)),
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
            dependency_durations_ms: BTreeMap::new(),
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
            dependency_durations_ms: BTreeMap::new(),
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
