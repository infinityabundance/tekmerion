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
}

impl Sample {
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
        Json::Obj(map)
    }

    pub fn from_json(value: &Json) -> Option<Self> {
        let obj = value.as_obj()?;
        Some(Sample {
            duration_ms: match obj.get("duration_ms") {
                Some(Json::Num(n)) => *n,
                _ => return None,
            },
            input_bytes: match obj.get("input_bytes") {
                Some(Json::Num(n)) => *n as u64,
                _ => 0,
            },
            success: matches!(obj.get("success"), Some(Json::Bool(true))),
            error_code: obj
                .get("error_code")
                .and_then(Json::as_str)
                .map(str::to_string),
            recorded_unix_ms: match obj.get("recorded_unix_ms") {
                Some(Json::Num(n)) => *n as u64,
                _ => 0,
            },
            predicted_ms: match obj.get("predicted_ms") {
                Some(Json::Num(n)) if n.is_finite() => Some(*n),
                _ => None,
            },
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
            if sample.success {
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
}
