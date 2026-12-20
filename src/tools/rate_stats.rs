//! Native port of `tools/rate_stats.py` (T11.131.7b).
//!
//! Wilson score intervals, a fail-closed sequential stopping rule and the
//! stopping-rule protocol template. Standard library only; no Python runtime.
//! **Not on the verdict path.**

use std::fs;
use std::path::Path;

use crate::tools::gov_util;
use crate::tools::measurement_util::{py_float_repr, py_round, PValue};

pub const DEFAULT_CONFIDENCE: f64 = 0.95;
pub const ROUND_DIGITS: i32 = 12;
pub const FORMULA_ID: &str = "wilson-score";
pub const INTERVAL_SCHEMA: &str = "tekmerion.wilson-interval/v1";
pub const DECISION_SCHEMA: &str = "tekmerion.sequential-stopping-decision/v1";
pub const RULE_SCHEMA: &str = "tekmerion.sequential-stopping-rule/v1";
pub const PROTOCOL_SCHEMA: &str = "tekmerion.sequential-stopping-rule-protocol/v1";

pub const DECISION_CONTINUE: &str = "continue";
pub const DECISION_STOP_SUCCESS: &str = "stop-success-with-preregistered-evidence";
pub const DECISION_STOP_REFUSAL: &str = "stop-refusal";
pub const DECISION_STOP_EXHAUSTED: &str = "stop-exhausted";

pub const VALID_OUTCOMES: &[&str] = &["success", "failure"];
pub const VALID_TARGET_MODES: &[&str] = &["fixed_ordered_list", "fixed_target_budget"];

const STOPPING_POLICY_KEYS: &[(&str, bool)] = &[
    ("allow_extension_beyond_budget", false),
    ("allow_target_reordering", false),
    ("allow_post_hoc_checkpoint", false),
    ("allow_target_selection_after_results", false),
    ("stop_on_first_preregistered_trigger", true),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RateError {
    InvalidInput(String),
    Violation { code: String, message: String },
}

impl RateError {
    fn invalid(message: impl Into<String>) -> Self {
        RateError::InvalidInput(message.into())
    }

    fn violation(code: &str, message: impl Into<String>) -> Self {
        RateError::Violation {
            code: code.to_string(),
            message: message.into(),
        }
    }

    pub fn code(&self) -> &str {
        match self {
            RateError::InvalidInput(_) => "invalid-input",
            RateError::Violation { code, .. } => code,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            RateError::InvalidInput(message) => message,
            RateError::Violation { message, .. } => message,
        }
    }
}

// ---------------------------------------------------------------------------
// Python-compatible value helpers
// ---------------------------------------------------------------------------

fn py_repr_value(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(number) => number.to_string(),
        PValue::UInt(number) => number.to_string(),
        PValue::Float(number) => py_float_repr(*number),
        PValue::Str(text) => gov_util::py_repr(text),
        PValue::Arr(items) => {
            let parts: Vec<String> = items.iter().map(py_repr_value).collect();
            format!("[{}]", parts.join(", "))
        }
        PValue::Obj(members) => {
            let parts: Vec<String> = members
                .iter()
                .map(|(key, value)| format!("{}: {}", gov_util::py_repr(key), py_repr_value(value)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn py_repr_sorted_list(values: &[String]) -> String {
    let mut sorted = values.to_vec();
    sorted.sort();
    let parts: Vec<String> = sorted
        .iter()
        .map(|value| gov_util::py_repr(value))
        .collect();
    format!("[{}]", parts.join(", "))
}

fn is_int_like(value: &PValue) -> bool {
    matches!(value, PValue::Int(_) | PValue::UInt(_))
}

fn int_value(value: &PValue) -> Option<i64> {
    match value {
        PValue::Int(number) => Some(*number),
        PValue::UInt(number) => i64::try_from(*number).ok(),
        _ => None,
    }
}

fn py_float_message(value: f64) -> String {
    if value.is_nan() {
        "nan".to_string()
    } else if value == f64::INFINITY {
        "inf".to_string()
    } else if value == f64::NEG_INFINITY {
        "-inf".to_string()
    } else {
        py_float_repr(value)
    }
}

fn require_confidence(value: &PValue) -> Result<f64, RateError> {
    let number = match value {
        PValue::Int(number) => *number as f64,
        PValue::UInt(number) => *number as f64,
        PValue::Float(number) => *number,
        _ => {
            return Err(RateError::invalid(format!(
                "confidence must be a number in (0, 1), got {}",
                py_repr_value(value)
            )))
        }
    };
    if !number.is_finite() {
        return Err(RateError::invalid(format!(
            "confidence must be finite, got {}",
            py_float_message(number)
        )));
    }
    if !(0.0 < number && number < 1.0) {
        return Err(RateError::invalid(format!(
            "confidence must be in (0, 1), got {}",
            py_float_message(number)
        )));
    }
    Ok(number)
}

// ---------------------------------------------------------------------------
// Wilson score interval
// ---------------------------------------------------------------------------

/// Wichura Algorithm AS241, matching `statistics.NormalDist.inv_cdf` used by
/// the Python prototype (`_normal_dist_inv_cdf`).
pub fn normal_quantile_checked(confidence: f64) -> Result<f64, RateError> {
    if !confidence.is_finite() {
        return Err(RateError::invalid(format!(
            "confidence must be finite, got {}",
            py_float_message(confidence)
        )));
    }
    if !(0.0 < confidence && confidence < 1.0) {
        return Err(RateError::invalid(format!(
            "confidence must be in (0, 1), got {}",
            py_float_message(confidence)
        )));
    }
    let p = (1.0 + confidence) / 2.0;
    let z = normal_inv_cdf(p);
    if !z.is_finite() {
        return Err(RateError::invalid(format!(
            "z must be finite, got {}",
            py_float_message(z)
        )));
    }
    if z < 0.0 {
        return Err(RateError::invalid(format!(
            "z must be nonnegative, got {}",
            py_float_message(z)
        )));
    }
    Ok(z)
}

fn horner(coefficients: &[f64], x: f64) -> f64 {
    let mut acc = 0.0_f64;
    for coefficient in coefficients {
        acc = acc * x + coefficient;
    }
    acc
}

fn normal_inv_cdf(p: f64) -> f64 {
    let q = p - 0.5;
    if q.abs() <= 0.425 {
        let r = 0.180625 - q * q;
        let num = horner(
            &[
                2.50908_09287_30122_6727e+3,
                3.34305_75583_58812_8105e+4,
                6.72657_70927_00870_0853e+4,
                4.59219_53931_54987_1457e+4,
                1.37316_93765_50946_1125e+4,
                1.97159_09503_06551_4427e+3,
                1.33141_66789_17843_7745e+2,
                3.38713_28727_96366_6080e+0,
            ],
            r,
        ) * q;
        let den = horner(
            &[
                5.22649_52788_52854_5610e+3,
                2.87290_85735_72194_2674e+4,
                3.93078_95800_09271_0610e+4,
                2.12137_94301_58659_5867e+4,
                5.39419_60214_24751_1077e+3,
                6.87187_00749_20579_0830e+2,
                4.23133_30701_60091_1252e+1,
                1.0,
            ],
            r,
        );
        return num / den;
    }
    let mut r = if q <= 0.0 { p } else { 1.0 - p };
    r = (-r.ln()).sqrt();
    let num;
    let den;
    if r <= 5.0 {
        r -= 1.6;
        num = horner(
            &[
                7.74545_01427_83414_07640e-4,
                2.27238_44989_26918_45833e-2,
                2.41780_72517_74506_11770e-1,
                1.27045_82524_52368_38258e+0,
                3.64784_83247_63204_60504e+0,
                5.76949_72214_60691_40550e+0,
                4.63033_78461_56545_29590e+0,
                1.42343_71107_49683_57734e+0,
            ],
            r,
        );
        den = horner(
            &[
                1.05075_00716_44416_84324e-9,
                5.47593_80849_95344_94600e-4,
                1.51986_66563_61645_71966e-2,
                1.48103_97642_74800_74590e-1,
                6.89767_33498_51000_04550e-1,
                1.67638_48301_83803_84940e+0,
                2.05319_16266_37758_82187e+0,
                1.0,
            ],
            r,
        );
    } else {
        r -= 5.0;
        num = horner(
            &[
                2.01033_43992_92288_13265e-7,
                2.71155_55687_43487_57815e-5,
                1.24266_09473_88078_43860e-3,
                2.65321_89526_57612_30930e-2,
                2.96560_57182_85048_91230e-1,
                1.78482_65399_17291_33580e+0,
                5.46378_49111_64114_36990e+0,
                6.65790_46435_01103_77720e+0,
            ],
            r,
        );
        den = horner(
            &[
                2.04426_31033_89939_78564e-15,
                1.42151_17583_16445_88870e-7,
                1.84631_83175_10054_68180e-5,
                7.86869_13114_56132_59100e-4,
                1.48753_61290_85061_48525e-2,
                1.36929_88092_27358_05310e-1,
                5.99832_20655_58879_37690e-1,
                1.0,
            ],
            r,
        );
    }
    let mut x = num / den;
    if q < 0.0 {
        x = -x;
    }
    x
}

pub fn wilson_interval_checked(
    k: i64,
    n: i64,
    confidence: f64,
    z: Option<f64>,
) -> Result<PValue, RateError> {
    if k < 0 {
        return Err(RateError::invalid(format!("k must be >= 0, got {k}")));
    }
    if n < 0 {
        return Err(RateError::invalid(format!("n must be >= 0, got {n}")));
    }
    if k > n {
        return Err(RateError::invalid(format!(
            "k must be <= n, got k={k} n={n}"
        )));
    }
    if !confidence.is_finite() {
        return Err(RateError::invalid(format!(
            "confidence must be finite, got {}",
            py_float_message(confidence)
        )));
    }
    if !(0.0 < confidence && confidence < 1.0) {
        return Err(RateError::invalid(format!(
            "confidence must be in (0, 1), got {}",
            py_float_message(confidence)
        )));
    }
    let zf = match z {
        None => normal_quantile_checked(confidence)?,
        Some(value) => {
            if !value.is_finite() {
                return Err(RateError::invalid(format!(
                    "z must be finite, got {}",
                    py_float_message(value)
                )));
            }
            if value < 0.0 {
                return Err(RateError::invalid(format!(
                    "z must be nonnegative, got {}",
                    py_float_message(value)
                )));
            }
            value
        }
    };
    let mut base: Vec<(String, PValue)> = vec![
        ("schema".into(), PValue::str(INTERVAL_SCHEMA)),
        ("method".into(), PValue::str(FORMULA_ID)),
        ("k".into(), PValue::Int(k)),
        ("n".into(), PValue::Int(n)),
        (
            "confidence".into(),
            PValue::Float(py_round(confidence, ROUND_DIGITS)),
        ),
        ("z".into(), PValue::Float(py_round(zf, ROUND_DIGITS))),
    ];
    if n == 0 {
        base.push(("defined".into(), PValue::Bool(false)));
        base.push(("reason".into(), PValue::str("no_trials")));
        base.push(("estimate".into(), PValue::Null));
        base.push(("low".into(), PValue::Null));
        base.push(("high".into(), PValue::Null));
        return Ok(PValue::Obj(base));
    }
    let kf = k as f64;
    let nf = n as f64;
    let p = kf / nf;
    let z2 = zf * zf;
    let denom = 1.0 + z2 / nf;
    let centre = (p + z2 / (2.0 * nf)) / denom;
    let radicand = p * (1.0 - p) / nf + z2 / (4.0 * nf * nf);
    let half = (zf / denom) * radicand.max(0.0).sqrt();
    let low = 1.0_f64.min(0.0_f64.max(centre - half));
    let high = 1.0_f64.min(0.0_f64.max(centre + half));
    if !(p.is_finite()
        && centre.is_finite()
        && half.is_finite()
        && low.is_finite()
        && high.is_finite())
    {
        return Err(RateError::invalid("non-finite Wilson interval result"));
    }
    if low > p + 1e-12 || high < p - 1e-12 {
        return Err(RateError::invalid(format!(
            "Wilson interval does not contain the point estimate: p={p} low={low} high={high}"
        )));
    }
    let mut low_r = py_round(low, ROUND_DIGITS);
    let mut high_r = py_round(high, ROUND_DIGITS);
    let est_r = py_round(p, ROUND_DIGITS);
    if low_r > est_r {
        low_r = est_r;
    }
    if high_r < est_r {
        high_r = est_r;
    }
    if !(0.0 <= low_r && low_r <= est_r && est_r <= high_r && high_r <= 1.0) {
        return Err(RateError::invalid(format!(
            "invalid Wilson interval bounds: low={low_r} estimate={est_r} high={high_r}"
        )));
    }
    base.extend([
        ("defined".into(), PValue::Bool(true)),
        ("reason".into(), PValue::Null),
        ("estimate".into(), PValue::Float(est_r)),
        ("low".into(), PValue::Float(low_r)),
        ("high".into(), PValue::Float(high_r)),
        (
            "centre".into(),
            PValue::Float(py_round(centre, ROUND_DIGITS)),
        ),
        (
            "half_width".into(),
            PValue::Float(py_round(half, ROUND_DIGITS)),
        ),
    ]);
    Ok(PValue::Obj(base))
}

pub fn wilson_interval(k: i64, n: i64, confidence: f64) -> Result<PValue, RateError> {
    wilson_interval_checked(k, n, confidence, None)
}

// ---------------------------------------------------------------------------
// Sequential stopping rule
// ---------------------------------------------------------------------------

fn is_nonempty_str(value: Option<&PValue>) -> bool {
    matches!(value, Some(PValue::Str(text)) if !text.trim().is_empty())
}

fn validate_unique_str_list(
    value: Option<&PValue>,
    name: &str,
    allow_empty: bool,
) -> Result<Vec<String>, RateError> {
    let Some(PValue::Arr(items)) = value else {
        return Err(RateError::violation(
            "invalid-plan",
            format!("{name} must be a nonempty list of strings"),
        ));
    };
    if items.is_empty() && !allow_empty {
        return Err(RateError::violation(
            "invalid-plan",
            format!("{name} must be a nonempty list of strings"),
        ));
    }
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for item in items {
        let Some(text) = item.as_str() else {
            return Err(RateError::violation(
                "invalid-plan",
                format!("{name} entries must be nonempty strings"),
            ));
        };
        if text.trim().is_empty() {
            return Err(RateError::violation(
                "invalid-plan",
                format!("{name} entries must be nonempty strings"),
            ));
        }
        if seen.iter().any(|existing| existing == text) {
            return Err(RateError::violation(
                "invalid-plan",
                format!("{name} contains duplicate id {}", gov_util::py_repr(text)),
            ));
        }
        seen.push(text.to_string());
        out.push(text.to_string());
    }
    Ok(out)
}

fn validate_stopping_policy(policy: Option<&PValue>) -> Result<Vec<(String, PValue)>, RateError> {
    let Some(PValue::Obj(members)) = policy else {
        return Err(RateError::violation(
            "invalid-plan",
            "stopping_policy must be an object",
        ));
    };
    let known: Vec<&str> = STOPPING_POLICY_KEYS.iter().map(|(key, _)| *key).collect();
    let extra: Vec<String> = members
        .iter()
        .filter(|(key, _)| !known.contains(&key.as_str()))
        .map(|(key, _)| key.clone())
        .collect();
    if !extra.is_empty() {
        return Err(RateError::violation(
            "invalid-plan",
            format!(
                "unknown stopping_policy field(s): {}",
                py_repr_sorted_list(&extra)
            ),
        ));
    }
    let mut out = Vec::new();
    for (key, required) in STOPPING_POLICY_KEYS {
        let Some((_, value)) = members.iter().find(|(name, _)| name == key) else {
            return Err(RateError::violation(
                "invalid-plan",
                format!("stopping_policy missing {}", gov_util::py_repr(key)),
            ));
        };
        let Some(flag) = value.as_bool() else {
            return Err(RateError::violation(
                "invalid-plan",
                format!("stopping_policy.{key} must be boolean"),
            ));
        };
        if flag != *required {
            let code = match *key {
                "allow_extension_beyond_budget" => "plan-allows-extension",
                "allow_target_reordering" => "plan-allows-reordering",
                "allow_post_hoc_checkpoint" => "plan-allows-post-hoc-checkpoint",
                "allow_target_selection_after_results" => "plan-allows-post-result-selection",
                "stop_on_first_preregistered_trigger" => "plan-allows-continuation-after-trigger",
                _ => "invalid-plan",
            };
            return Err(RateError::violation(
                code,
                format!(
                    "stopping_policy.{key} must be {} for a fail-closed rule",
                    py_repr_bool(*required)
                ),
            ));
        }
        out.push((key.to_string(), PValue::Bool(flag)));
    }
    Ok(out)
}

fn py_repr_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

#[derive(Debug, Clone)]
struct Checkpoint {
    after_targets: i64,
    stop_success_if_successes_at_least: Option<i64>,
    stop_refusal_if_failures_at_least: Option<i64>,
}

impl Checkpoint {
    fn to_pvalue(&self) -> PValue {
        PValue::Obj(vec![
            ("after_targets".into(), PValue::Int(self.after_targets)),
            (
                "stop_success_if_successes_at_least".into(),
                self.stop_success_if_successes_at_least
                    .map(PValue::Int)
                    .unwrap_or(PValue::Null),
            ),
            (
                "stop_refusal_if_failures_at_least".into(),
                self.stop_refusal_if_failures_at_least
                    .map(PValue::Int)
                    .unwrap_or(PValue::Null),
            ),
        ])
    }
}

fn validate_checkpoints(
    checkpoints: Option<&PValue>,
    max_targets: i64,
    required: bool,
) -> Result<Vec<Checkpoint>, RateError> {
    let Some(PValue::Arr(items)) = checkpoints else {
        return Err(RateError::violation(
            "invalid-plan",
            "checkpoints must be a nonempty list of preregistered checkpoints",
        ));
    };
    if required && items.is_empty() {
        return Err(RateError::violation(
            "invalid-plan",
            "checkpoints must be a nonempty list of preregistered checkpoints",
        ));
    }
    let allowed_keys = [
        "after_targets",
        "stop_success_if_successes_at_least",
        "stop_refusal_if_failures_at_least",
    ];
    let mut out = Vec::new();
    let mut last = 0i64;
    for (idx, cp) in items.iter().enumerate() {
        let Some(members) = cp.as_obj() else {
            return Err(RateError::violation(
                "invalid-plan",
                format!("checkpoint[{idx}] must be an object"),
            ));
        };
        let extra: Vec<String> = members
            .iter()
            .filter(|(key, _)| !allowed_keys.contains(&key.as_str()))
            .map(|(key, _)| key.clone())
            .collect();
        if !extra.is_empty() {
            return Err(RateError::violation(
                "invalid-plan",
                format!(
                    "checkpoint[{idx}] has unknown field(s): {}",
                    py_repr_sorted_list(&extra)
                ),
            ));
        }
        let after_val = members
            .iter()
            .find(|(key, _)| key == "after_targets")
            .map(|(_, value)| value)
            .unwrap_or(&PValue::Null);
        let after = match after_val {
            value if is_int_like(value) => match int_value(value) {
                Some(number) => number,
                None => {
                    return Err(RateError::violation(
                        "invalid-plan",
                        format!("checkpoint[{idx}].after_targets must be int"),
                    ))
                }
            },
            _ => {
                return Err(RateError::violation(
                    "invalid-plan",
                    format!("checkpoint[{idx}].after_targets must be int"),
                ))
            }
        };
        if after < 1 || after > max_targets {
            return Err(RateError::violation(
                "invalid-plan",
                format!("checkpoint[{idx}].after_targets={after} outside 1..{max_targets}"),
            ));
        }
        if after <= last {
            return Err(RateError::violation(
                "invalid-plan",
                "checkpoints must be strictly increasing in after_targets",
            ));
        }
        last = after;
        let success_val = members
            .iter()
            .find(|(key, _)| key == "stop_success_if_successes_at_least")
            .map(|(_, value)| value);
        let refusal_val = members
            .iter()
            .find(|(key, _)| key == "stop_refusal_if_failures_at_least")
            .map(|(_, value)| value);
        let mut parsed = [None, None];
        for (slot, (name, value)) in [
            ("stop_success_if_successes_at_least", success_val),
            ("stop_refusal_if_failures_at_least", refusal_val),
        ]
        .into_iter()
        .enumerate()
        {
            let Some(value) = value else { continue };
            if value.is_null() {
                continue;
            }
            if !is_int_like(value) {
                return Err(RateError::violation(
                    "invalid-plan",
                    format!("checkpoint[{idx}].{name} must be a positive integer or null"),
                ));
            }
            let Some(number) = int_value(value) else {
                return Err(RateError::violation(
                    "invalid-plan",
                    format!("checkpoint[{idx}].{name} must be a positive integer or null"),
                ));
            };
            if number < 1 {
                return Err(RateError::violation(
                    "invalid-plan",
                    format!("checkpoint[{idx}].{name} must be a positive integer or null"),
                ));
            }
            if number > after {
                return Err(RateError::violation(
                    "invalid-plan",
                    format!(
                        "checkpoint[{idx}].{name}={number} cannot trigger after {after} target(s)"
                    ),
                ));
            }
            parsed[slot] = Some(number);
        }
        let (success, refusal) = (parsed[0], parsed[1]);
        if success.is_none() && refusal.is_none() {
            return Err(RateError::violation(
                "invalid-plan",
                format!("checkpoint[{idx}] must define at least one stopping criterion"),
            ));
        }
        if let (Some(s), Some(r)) = (success, refusal) {
            if s + r <= after {
                return Err(RateError::violation(
                    "invalid-plan-ambiguous-checkpoint",
                    format!("checkpoint[{idx}] can satisfy success and refusal simultaneously"),
                ));
            }
        }
        out.push(Checkpoint {
            after_targets: after,
            stop_success_if_successes_at_least: success,
            stop_refusal_if_failures_at_least: refusal,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct NormalizedRule {
    pub rule_id: String,
    pub target_mode: String,
    pub allowed_targets: Vec<String>,
    pub target_budget: i64,
    pub per_target_attempt_budget: i64,
    pub checkpoints: Vec<Checkpoint>,
    pub stopping_policy: Vec<(String, PValue)>,
    pub confidence_level: f64,
}

pub fn validate_rule(rule: &PValue) -> Result<NormalizedRule, RateError> {
    let Some(members) = rule.as_obj() else {
        return Err(RateError::violation(
            "invalid-plan",
            "rule must be a JSON object",
        ));
    };
    let get = |key: &str| {
        members
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    };
    let has = |key: &str| members.iter().any(|(name, _)| name == key);
    let schema = get("schema");
    if schema.and_then(PValue::as_str) != Some(RULE_SCHEMA) {
        return Err(RateError::violation(
            "invalid-plan",
            format!(
                "rule schema must be {}, got {}",
                gov_util::py_repr(RULE_SCHEMA),
                schema.map(py_repr_value).unwrap_or_else(|| "None".into())
            ),
        ));
    }
    let rule_id = get("rule_id");
    if !is_nonempty_str(rule_id) {
        return Err(RateError::violation(
            "invalid-plan",
            "rule_id must be a nonempty string",
        ));
    }
    let rule_id = rule_id.and_then(PValue::as_str).unwrap_or("").to_string();
    let mode = get("target_mode").and_then(PValue::as_str).unwrap_or("");
    if !VALID_TARGET_MODES.contains(&mode) {
        let modes: Vec<String> = VALID_TARGET_MODES
            .iter()
            .map(|mode| gov_util::py_repr(mode))
            .collect();
        return Err(RateError::violation(
            "invalid-plan",
            format!("target_mode must be one of ({})", modes.join(", ")),
        ));
    }
    let (allowed_targets, target_budget) = if mode == "fixed_ordered_list" {
        if has("target_budget") || has("target_pool") {
            return Err(RateError::violation(
                "invalid-plan",
                "fixed_ordered_list must not also define target_budget or target_pool",
            ));
        }
        let targets = validate_unique_str_list(get("targets"), "targets", false)?;
        let budget = targets.len() as i64;
        (targets, budget)
    } else {
        if has("targets") {
            return Err(RateError::violation(
                "invalid-plan",
                "fixed_target_budget must not also define targets",
            ));
        }
        let budget_val = get("target_budget").unwrap_or(&PValue::Null);
        let budget = match budget_val {
            value if is_int_like(value) => match int_value(value) {
                Some(number) if number >= 1 => number,
                _ => {
                    return Err(RateError::violation(
                        "invalid-plan",
                        "target_budget must be a positive integer",
                    ))
                }
            },
            _ => {
                return Err(RateError::violation(
                    "invalid-plan",
                    "target_budget must be a positive integer",
                ))
            }
        };
        let pool = validate_unique_str_list(get("target_pool"), "target_pool", false)?;
        if budget > pool.len() as i64 {
            return Err(RateError::violation(
                "invalid-plan",
                format!(
                    "target_budget={budget} exceeds target_pool length {}",
                    pool.len()
                ),
            ));
        }
        let allowed = pool[..budget as usize].to_vec();
        (allowed, budget)
    };
    let attempt_budget_val = get("per_target_attempt_budget").unwrap_or(&PValue::Null);
    let attempt_budget = match attempt_budget_val {
        value if is_int_like(value) => match int_value(value) {
            Some(number) if number >= 1 => number,
            _ => {
                return Err(RateError::violation(
                    "invalid-plan",
                    "per_target_attempt_budget must be a positive integer",
                ))
            }
        },
        _ => {
            return Err(RateError::violation(
                "invalid-plan",
                "per_target_attempt_budget must be a positive integer",
            ))
        }
    };
    let checkpoints = validate_checkpoints(get("checkpoints"), target_budget, true)?;
    let policy = validate_stopping_policy(get("stopping_policy"))?;
    let confidence = match get("confidence_level") {
        Some(value) => require_confidence(value)?,
        None => DEFAULT_CONFIDENCE,
    };
    Ok(NormalizedRule {
        rule_id,
        target_mode: mode.to_string(),
        allowed_targets,
        target_budget,
        per_target_attempt_budget: attempt_budget,
        checkpoints,
        stopping_policy: policy,
        confidence_level: confidence,
    })
}

pub fn load_rule(path: &Path) -> Result<PValue, RateError> {
    let text = fs::read_to_string(path).map_err(|error| {
        RateError::violation("invalid-plan", format!("cannot read rule JSON: {error}"))
    })?;
    crate::tools::measurement_util::read_json_str_py(&text).map_err(|error| {
        RateError::violation("invalid-plan", format!("cannot read rule JSON: {error}"))
    })
}

fn checkpoint_by_after(
    rule: &NormalizedRule,
    after_targets: i64,
) -> Result<&Checkpoint, RateError> {
    rule.checkpoints
        .iter()
        .find(|cp| cp.after_targets == after_targets)
        .ok_or_else(|| {
            RateError::violation(
                "checkpoint-not-preregistered",
                format!(
                    "checkpoint after {after_targets} target(s) is not in the preregistered plan"
                ),
            )
        })
}

pub fn evaluate(
    rule: &PValue,
    observations: &PValue,
    requested_stop_checkpoint: Option<i64>,
) -> Result<PValue, RateError> {
    let norm = validate_rule(rule)?;
    let allowed = &norm.allowed_targets;
    let max_targets = norm.target_budget;
    let attempt_budget = norm.per_target_attempt_budget;
    if let Some(requested) = requested_stop_checkpoint {
        if !norm
            .checkpoints
            .iter()
            .any(|cp| cp.after_targets == requested)
        {
            return Err(RateError::violation(
                "checkpoint-not-preregistered",
                format!("requested stop checkpoint {requested} is not preregistered"),
            ));
        }
    }
    let Some(obs_items) = observations.as_arr() else {
        return Err(RateError::violation(
            "invalid-observation",
            "observations must be a list",
        ));
    };

    let mut per_target: Vec<(String, Vec<String>)> = Vec::new();
    let mut target_status: Vec<(String, String)> = Vec::new();
    let mut completed_order: Vec<String> = Vec::new();
    let mut completed_successes = 0i64;
    let mut completed_failures = 0i64;
    let mut observed_attempts = 0i64;
    let mut current_index = 0i64;
    let mut stopped_decision: Option<(String, String, i64)> = None;

    let rule_members = rule.as_obj().unwrap_or(&[]);
    let all_declared: Option<&PValue> = rule_members
        .iter()
        .find(|(key, _)| {
            key == if norm.target_mode == "fixed_ordered_list" {
                "targets"
            } else {
                "target_pool"
            }
        })
        .map(|(_, value)| value);

    let checkpoint_decision =
        |completed: i64, successes: i64, failures: i64| -> Option<(String, String, i64)> {
            let cp = norm
                .checkpoints
                .iter()
                .find(|cp| cp.after_targets == completed)?;
            if let Some(threshold) = cp.stop_success_if_successes_at_least {
                if successes >= threshold {
                    return Some((
                        DECISION_STOP_SUCCESS.to_string(),
                        "checkpoint-success-criterion-met".to_string(),
                        cp.after_targets,
                    ));
                }
            }
            if let Some(threshold) = cp.stop_refusal_if_failures_at_least {
                if failures >= threshold {
                    return Some((
                        DECISION_STOP_REFUSAL.to_string(),
                        "checkpoint-refusal-criterion-met".to_string(),
                        cp.after_targets,
                    ));
                }
            }
            None
        };

    for (idx, obs) in obs_items.iter().enumerate() {
        if let Some((decision, _, _)) = &stopped_decision {
            return Err(RateError::violation(
                "continued-after-stop",
                format!("observation[{idx}] continues after deterministic decision {decision}"),
            ));
        }
        let Some(members) = obs.as_obj() else {
            return Err(RateError::violation(
                "invalid-observation",
                format!("observation[{idx}] must be an object"),
            ));
        };
        let extra: Vec<String> = members
            .iter()
            .filter(|(key, _)| !["target", "attempt", "outcome"].contains(&key.as_str()))
            .map(|(key, _)| key.clone())
            .collect();
        if !extra.is_empty() {
            return Err(RateError::violation(
                "invalid-observation",
                format!(
                    "observation[{idx}] has unknown field(s): {}",
                    py_repr_sorted_list(&extra)
                ),
            ));
        }
        let get = |key: &str| {
            members
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value)
        };
        let target_val = get("target");
        if !is_nonempty_str(target_val) {
            return Err(RateError::violation(
                "invalid-observation",
                format!("observation[{idx}].target must be a nonempty string"),
            ));
        }
        let target = target_val
            .and_then(PValue::as_str)
            .unwrap_or("")
            .to_string();
        let attempt_val = get("attempt").unwrap_or(&PValue::Null);
        let attempt = if is_int_like(attempt_val) {
            match int_value(attempt_val) {
                Some(number) if number >= 1 => number,
                _ => {
                    return Err(RateError::violation(
                        "attempt-sequence-invalid",
                        format!("observation[{idx}].attempt must be an int >= 1"),
                    ))
                }
            }
        } else {
            return Err(RateError::violation(
                "attempt-sequence-invalid",
                format!("observation[{idx}].attempt must be an int >= 1"),
            ));
        };
        let outcome_val = get("outcome");
        let outcome = outcome_val.and_then(PValue::as_str).unwrap_or("");
        if !VALID_OUTCOMES.contains(&outcome) {
            let outcomes: Vec<String> = VALID_OUTCOMES
                .iter()
                .map(|value| gov_util::py_repr(value))
                .collect();
            return Err(RateError::violation(
                "invalid-observation",
                format!(
                    "observation[{idx}].outcome must be one of ({})",
                    outcomes.join(", ")
                ),
            ));
        }
        if !allowed.iter().any(|item| item == &target) {
            let declared_contains = norm.target_mode == "fixed_target_budget"
                && all_declared
                    .and_then(PValue::as_arr)
                    .map(|items| items.iter().any(|item| item.as_str() == Some(&target)))
                    .unwrap_or(false);
            if declared_contains || completed_order.len() as i64 >= max_targets {
                return Err(RateError::violation(
                    "plan-extension",
                    format!(
                        "target {} is beyond the preregistered target budget ({max_targets})",
                        gov_util::py_repr(&target)
                    ),
                ));
            }
            return Err(RateError::violation(
                "target-not-preregistered",
                format!(
                    "target {} was not selected in the preregistered plan",
                    gov_util::py_repr(&target)
                ),
            ));
        }
        let attempts =
            if let Some((_, attempts)) = per_target.iter().find(|(name, _)| name == &target) {
                attempts.clone()
            } else {
                per_target.push((target.clone(), Vec::new()));
                Vec::new()
            };
        let attempts_len = per_target
            .iter()
            .find(|(name, _)| name == &target)
            .map(|(_, attempts)| attempts.len() as i64)
            .unwrap_or(0);
        let _ = attempts;
        if attempts_len >= attempt_budget || attempt > attempt_budget {
            return Err(RateError::violation(
                "per-target-attempt-budget-exceeded",
                format!(
                    "target {} exceeds per_target_attempt_budget={attempt_budget}",
                    gov_util::py_repr(&target)
                ),
            ));
        }
        if completed_order.iter().any(|name| name == &target) {
            return Err(RateError::violation(
                "attempt-after-target-completed",
                format!(
                    "target {} is already completed in the preregistered sequence",
                    gov_util::py_repr(&target)
                ),
            ));
        }
        let expected_target = if current_index < max_targets {
            allowed.get(current_index as usize).map(String::as_str)
        } else {
            None
        };
        if Some(target.as_str()) != expected_target {
            if allowed.iter().any(|item| item == &target) {
                return Err(RateError::violation(
                    "target-reorder",
                    format!(
                        "observed target {} but next preregistered target is {}",
                        gov_util::py_repr(&target),
                        expected_target
                            .map(gov_util::py_repr)
                            .unwrap_or_else(|| "None".into())
                    ),
                ));
            }
            return Err(RateError::violation(
                "target-not-preregistered",
                format!("target {} is not preregistered", gov_util::py_repr(&target)),
            ));
        }
        if attempt != attempts_len + 1 {
            return Err(RateError::violation(
                "attempt-sequence-invalid",
                format!(
                    "target {} attempt {attempt} is out of sequence (expected {})",
                    gov_util::py_repr(&target),
                    attempts_len + 1
                ),
            ));
        }
        if let Some((_, attempts)) = per_target.iter_mut().find(|(name, _)| name == &target) {
            attempts.push(outcome.to_string());
        }
        observed_attempts += 1;

        let attempts_len = per_target
            .iter()
            .find(|(name, _)| name == &target)
            .map(|(_, attempts)| attempts.len() as i64)
            .unwrap_or(0);
        if outcome == "success" {
            if let Some((_, status)) = target_status.iter_mut().find(|(name, _)| name == &target) {
                *status = "success".into();
            } else {
                target_status.push((target.clone(), "success".into()));
            }
            completed_order.push(target.clone());
            completed_successes += 1;
            current_index += 1;
        } else if attempts_len >= attempt_budget {
            if let Some((_, status)) = target_status.iter_mut().find(|(name, _)| name == &target) {
                *status = "failure".into();
            } else {
                target_status.push((target.clone(), "failure".into()));
            }
            completed_order.push(target.clone());
            completed_failures += 1;
            current_index += 1;
        }
        if completed_order.len() as i64 > max_targets {
            return Err(RateError::violation(
                "plan-extension",
                format!(
                    "completed targets {} exceed target budget {max_targets}",
                    completed_order.len()
                ),
            ));
        }
        let target_completed = target_status
            .iter()
            .find(|(name, _)| name == &target)
            .map(|(_, status)| status == "success" || status == "failure")
            .unwrap_or(false);
        if target_completed {
            if let Some(decision) = checkpoint_decision(
                completed_order.len() as i64,
                completed_successes,
                completed_failures,
            ) {
                if let Some(requested) = requested_stop_checkpoint {
                    if requested != decision.2 {
                        return Err(RateError::violation(
                            "checkpoint-not-preregistered",
                            format!(
                                "requested stop checkpoint {requested} does not match triggered preregistered checkpoint {}",
                                decision.2
                            ),
                        ));
                    }
                }
                stopped_decision = Some(decision);
            }
        }
    }

    let (decision, reason, checkpoint) = if let Some((decision, reason, checkpoint)) =
        stopped_decision
    {
        (decision, reason, Some(checkpoint))
    } else if let Some(requested) = requested_stop_checkpoint {
        let completed = completed_order.len() as i64;
        if requested > completed {
            return Err(RateError::violation(
                "checkpoint-not-reached",
                format!(
                    "requested stop checkpoint {requested} has not been reached (completed targets={completed})"
                ),
            ));
        }
        if requested != completed {
            return Err(RateError::violation(
                "stop-criterion-not-met",
                format!(
                    "requested stop checkpoint {requested} does not match current completed target count {completed}"
                ),
            ));
        }
        return Err(RateError::violation(
            "stop-criterion-not-met",
            format!(
                "requested stop at preregistered checkpoint {requested} has no met success/refusal criterion"
            ),
        ));
    } else if completed_order.len() as i64 >= max_targets {
        (
            DECISION_STOP_EXHAUSTED.to_string(),
            "target-budget-exhausted".to_string(),
            None,
        )
    } else {
        let reason = if completed_order.is_empty() && obs_items.is_empty() {
            "no-observations-yet"
        } else if current_index < max_targets
            && per_target
                .iter()
                .find(|(name, _)| {
                    Some(name.as_str()) == allowed.get(current_index as usize).map(String::as_str)
                })
                .map(|(_, attempts)| !attempts.is_empty())
                .unwrap_or(false)
        {
            "target-attempts-remaining"
        } else if !completed_order.is_empty() {
            "below-preregistered-checkpoint-criteria"
        } else {
            "targets-remaining"
        };
        (DECISION_CONTINUE.to_string(), reason.to_string(), None)
    };

    let confidence = norm.confidence_level;
    let completed_rate = wilson_interval_checked(
        completed_successes,
        completed_order.len() as i64,
        confidence,
        None,
    )?;
    let mut result: Vec<(String, PValue)> = vec![
        ("schema".into(), PValue::str(DECISION_SCHEMA)),
        ("rule_id".into(), PValue::str(&norm.rule_id)),
        ("decision".into(), PValue::str(&decision)),
        ("reason".into(), PValue::str(&reason)),
        (
            "completed_targets".into(),
            PValue::Int(completed_order.len() as i64),
        ),
        (
            "completed_successes".into(),
            PValue::Int(completed_successes),
        ),
        ("completed_failures".into(), PValue::Int(completed_failures)),
        ("observed_attempts".into(), PValue::Int(observed_attempts)),
        ("target_budget".into(), PValue::Int(max_targets)),
        (
            "per_target_attempt_budget".into(),
            PValue::Int(attempt_budget),
        ),
        ("completed_target_rate".into(), completed_rate),
        (
            "checkpoint".into(),
            checkpoint.map(PValue::Int).unwrap_or(PValue::Null),
        ),
        (
            "requested_stop_checkpoint".into(),
            requested_stop_checkpoint
                .map(PValue::Int)
                .unwrap_or(PValue::Null),
        ),
    ];
    if checkpoint.is_some() {
        result.push((
            "checkpoint_rate".into(),
            wilson_interval_checked(
                completed_successes,
                completed_order.len() as i64,
                confidence,
                None,
            )?,
        ));
    }
    Ok(PValue::Obj(result))
}

pub fn checkpoint_wilson(
    rule: &PValue,
    checkpoint: i64,
    k: i64,
    n: Option<i64>,
    confidence: Option<f64>,
) -> Result<PValue, RateError> {
    let norm = validate_rule(rule)?;
    checkpoint_by_after(&norm, checkpoint)?;
    let trials = n.unwrap_or(checkpoint);
    let conf = confidence.unwrap_or(norm.confidence_level);
    let interval = wilson_interval_checked(k, trials, conf, None)?;
    Ok(PValue::Obj(vec![
        (
            "schema".into(),
            PValue::str("tekmerion.checkpoint-wilson-interval/v1"),
        ),
        ("rule_id".into(), PValue::str(&norm.rule_id)),
        ("preregistered_checkpoint".into(), PValue::Bool(true)),
        ("checkpoint".into(), PValue::Int(checkpoint)),
        ("interval".into(), interval),
    ]))
}

// ---------------------------------------------------------------------------
// Protocol template
// ---------------------------------------------------------------------------

pub fn validate_protocol(protocol: &PValue) -> Result<PValue, RateError> {
    let Some(members) = protocol.as_obj() else {
        return Err(RateError::violation(
            "invalid-protocol",
            "protocol must be a JSON object",
        ));
    };
    let get = |key: &str| {
        members
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    };
    let schema = get("schema");
    if schema.and_then(PValue::as_str) != Some(PROTOCOL_SCHEMA) {
        return Err(RateError::violation(
            "invalid-protocol",
            format!(
                "protocol schema must be {}, got {}",
                gov_util::py_repr(PROTOCOL_SCHEMA),
                schema.map(py_repr_value).unwrap_or_else(|| "None".into())
            ),
        ));
    }
    if !is_nonempty_str(get("rule_id")) {
        return Err(RateError::violation(
            "invalid-protocol",
            "rule_id must be a nonempty string",
        ));
    }
    if !is_nonempty_str(get("governs")) {
        return Err(RateError::violation(
            "invalid-protocol",
            "governs must be a nonempty string",
        ));
    }
    if get("retroactive") != Some(&PValue::Bool(false)) {
        return Err(RateError::violation(
            "invalid-protocol",
            "retroactive must be false; the protocol does not change anchored attempts",
        ));
    }
    let max_targets_val = get("max_targets_per_sequence").unwrap_or(&PValue::Null);
    let max_targets = match max_targets_val {
        value if is_int_like(value) => match int_value(value) {
            Some(number) if number >= 1 => number,
            _ => {
                return Err(RateError::violation(
                    "invalid-protocol",
                    "max_targets_per_sequence must be a positive integer",
                ))
            }
        },
        _ => {
            return Err(RateError::violation(
                "invalid-protocol",
                "max_targets_per_sequence must be a positive integer",
            ))
        }
    };
    let attempt_val = get("per_target_attempt_budget").unwrap_or(&PValue::Null);
    let attempt_budget = match attempt_val {
        value if is_int_like(value) => match int_value(value) {
            Some(number) if number >= 1 => number,
            _ => {
                return Err(RateError::violation(
                    "invalid-protocol",
                    "per_target_attempt_budget must be a positive integer",
                ))
            }
        },
        _ => {
            return Err(RateError::violation(
                "invalid-protocol",
                "per_target_attempt_budget must be a positive integer",
            ))
        }
    };
    let Some(selection) = get("target_selection").and_then(PValue::as_obj) else {
        return Err(RateError::violation(
            "invalid-protocol",
            "target_selection must be an object",
        ));
    };
    for (key, required) in [
        ("must_be_fixed_in_advance", true),
        ("reordering_allowed", false),
        ("post_result_selection_allowed", false),
        ("fixed_target_budget_requires_fixed_order_pool", true),
    ] {
        let value = selection
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value);
        if value != Some(&PValue::Bool(required)) {
            return Err(RateError::violation(
                "invalid-protocol",
                format!("target_selection.{key} must be {}", py_repr_bool(required)),
            ));
        }
    }
    let modes = selection
        .iter()
        .find(|(name, _)| name == "allowed_modes")
        .map(|(_, value)| value);
    let Some(PValue::Arr(mode_items)) = modes else {
        return Err(RateError::violation(
            "invalid-protocol",
            format!(
                "target_selection.allowed_modes must be a nonempty subset of ({})",
                VALID_TARGET_MODES
                    .iter()
                    .map(|mode| gov_util::py_repr(mode))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    };
    if mode_items.is_empty()
        || mode_items.iter().any(|item| {
            !item
                .as_str()
                .map(|m| VALID_TARGET_MODES.contains(&m))
                .unwrap_or(false)
        })
    {
        return Err(RateError::violation(
            "invalid-protocol",
            format!(
                "target_selection.allowed_modes must be a nonempty subset of ({})",
                VALID_TARGET_MODES
                    .iter()
                    .map(|mode| gov_util::py_repr(mode))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    let checkpoints = validate_checkpoints(get("checkpoints"), max_targets, true)?;
    let policy = validate_stopping_policy(get("stopping_policy"))?;
    let Some(reporting) = get("rate_reporting").and_then(PValue::as_obj) else {
        return Err(RateError::violation(
            "invalid-protocol",
            "rate_reporting must be an object",
        ));
    };
    if reporting
        .iter()
        .find(|(key, _)| key == "method")
        .map(|(_, value)| value.as_str())
        != Some(Some(FORMULA_ID))
    {
        return Err(RateError::violation(
            "invalid-protocol",
            format!(
                "rate_reporting.method must be {}",
                gov_util::py_repr(FORMULA_ID)
            ),
        ));
    }
    let confidence = match reporting
        .iter()
        .find(|(key, _)| key == "confidence_level")
        .map(|(_, value)| value)
    {
        Some(value) => require_confidence(value)?,
        None => DEFAULT_CONFIDENCE,
    };
    if reporting
        .iter()
        .find(|(key, _)| key == "require_interval_on_every_rate")
        .map(|(_, value)| value)
        != Some(&PValue::Bool(true))
    {
        return Err(RateError::violation(
            "invalid-protocol",
            "rate_reporting.require_interval_on_every_rate must be true",
        ));
    }
    if reporting
        .iter()
        .find(|(key, _)| key == "zero_trials_policy")
        .map(|(_, value)| value.as_str())
        != Some(Some("explicit-undefined-no-interval"))
    {
        return Err(RateError::violation(
            "invalid-protocol",
            "rate_reporting.zero_trials_policy must be 'explicit-undefined-no-interval'",
        ));
    }
    Ok(PValue::Obj(vec![
        ("schema".into(), PValue::str(PROTOCOL_SCHEMA)),
        (
            "rule_id".into(),
            PValue::str(get("rule_id").and_then(PValue::as_str).unwrap_or("")),
        ),
        (
            "governs".into(),
            PValue::str(get("governs").and_then(PValue::as_str).unwrap_or("")),
        ),
        ("retroactive".into(), PValue::Bool(false)),
        ("max_targets_per_sequence".into(), PValue::Int(max_targets)),
        (
            "per_target_attempt_budget".into(),
            PValue::Int(attempt_budget),
        ),
        (
            "allowed_modes".into(),
            PValue::Arr(
                mode_items
                    .iter()
                    .filter_map(|item| item.as_str().map(PValue::str))
                    .collect(),
            ),
        ),
        (
            "checkpoints".into(),
            PValue::Arr(checkpoints.iter().map(Checkpoint::to_pvalue).collect()),
        ),
        ("stopping_policy".into(), PValue::Obj(policy)),
        ("confidence_level".into(), PValue::Float(confidence)),
    ]))
}

pub fn load_protocol(path: &Path) -> Result<PValue, RateError> {
    let text = fs::read_to_string(path).map_err(|error| {
        RateError::violation(
            "invalid-protocol",
            format!("cannot read protocol JSON: {error}"),
        )
    })?;
    crate::tools::measurement_util::read_json_str_py(&text).map_err(|error| {
        RateError::violation(
            "invalid-protocol",
            format!("cannot read protocol JSON: {error}"),
        )
    })
}

pub fn protocol_to_rule(protocol: &PValue, targets: &PValue) -> Result<PValue, RateError> {
    let norm = validate_protocol(protocol)?;
    let target_list = validate_unique_str_list(Some(targets), "targets", false)?;
    let norm_obj = norm.as_obj().unwrap_or(&[]);
    let norm_get = |key: &str| {
        norm_obj
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    };
    let max_targets = norm_get("max_targets_per_sequence")
        .and_then(PValue::as_i64)
        .unwrap_or(0);
    if target_list.len() as i64 > max_targets {
        return Err(RateError::violation(
            "plan-extension",
            format!(
                "target list length {} exceeds protocol max_targets_per_sequence={max_targets}",
                target_list.len()
            ),
        ));
    }
    let checkpoints = norm_get("checkpoints")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter(|cp| cp.get_i64("after_targets").unwrap_or(0) <= target_list.len() as i64)
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if checkpoints.is_empty() {
        return Err(RateError::violation(
            "invalid-plan",
            format!(
                "no protocol checkpoint is reachable with {} target(s)",
                target_list.len()
            ),
        ));
    }
    let rule_id = norm_get("rule_id").and_then(PValue::as_str).unwrap_or("");
    let rule = PValue::Obj(vec![
        ("schema".into(), PValue::str(RULE_SCHEMA)),
        (
            "rule_id".into(),
            PValue::str(format!("{rule_id}:{}-targets", target_list.len())),
        ),
        ("target_mode".into(), PValue::str("fixed_ordered_list")),
        (
            "targets".into(),
            PValue::Arr(target_list.iter().map(|item| PValue::str(item)).collect()),
        ),
        (
            "per_target_attempt_budget".into(),
            norm_get("per_target_attempt_budget")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        ("checkpoints".into(), PValue::Arr(checkpoints)),
        (
            "stopping_policy".into(),
            norm_get("stopping_policy").cloned().unwrap_or(PValue::Null),
        ),
        (
            "confidence_level".into(),
            norm_get("confidence_level")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
    ]);
    let _ = validate_rule(&rule)?;
    Ok(rule)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn emit(value: &PValue, pretty: bool) {
    if pretty {
        println!("{}", value.dumps_pretty(2, true, true));
    } else {
        println!("{}", value.dumps_canonical(true));
    }
}

fn emit_error(error: &RateError, pretty: bool) {
    emit(
        &PValue::Obj(vec![
            ("ok".into(), PValue::Bool(false)),
            (
                "error".into(),
                PValue::Obj(vec![
                    ("code".into(), PValue::str(error.code())),
                    ("message".into(), PValue::str(error.message())),
                ]),
            ),
        ]),
        pretty,
    );
}

struct SubArgs {
    positionals: Vec<String>,
    values: Vec<(String, String)>,
    flags: Vec<String>,
}

impl SubArgs {
    fn value(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|flag| flag == name)
    }
}

fn parse_sub_args(
    program: &str,
    sub: &str,
    args: &[String],
    value_opts: &[&str],
    flag_opts: &[&str],
    positional_count: usize,
    required_opts: &[&str],
) -> Result<SubArgs, String> {
    let mut out = SubArgs {
        positionals: Vec::new(),
        values: Vec::new(),
        flags: Vec::new(),
    };
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if let Some((name, value)) = arg.strip_prefix("--").and_then(|rest| rest.split_once('=')) {
            if value_opts.contains(&name) {
                out.values.push((name.to_string(), value.to_string()));
                i += 1;
                continue;
            }
            return Err(format!(
                "{program} {sub}: error: unrecognized argument --{name}={value}"
            ));
        }
        if let Some(name) = arg.strip_prefix("--") {
            if value_opts.contains(&name) {
                let Some(value) = args.get(i + 1) else {
                    return Err(format!(
                        "{program} {sub}: error: argument --{name}: expected one argument"
                    ));
                };
                out.values.push((name.to_string(), value.clone()));
                i += 2;
                continue;
            }
            if flag_opts.contains(&name) {
                out.flags.push(name.to_string());
                i += 1;
                continue;
            }
            return Err(format!(
                "{program} {sub}: error: unrecognized argument --{name}"
            ));
        }
        if arg.starts_with('-') && arg.len() > 1 && !arg[1..].chars().all(|ch| ch.is_ascii_digit())
        {
            return Err(format!(
                "{program} {sub}: error: unrecognized argument {arg}"
            ));
        }
        out.positionals.push(arg.clone());
        i += 1;
    }
    if out.positionals.len() < positional_count {
        return Err(format!(
            "{program} {sub}: error: the following arguments are required: positional"
        ));
    }
    if out.positionals.len() > positional_count {
        return Err(format!(
            "{program} {sub}: error: unrecognized arguments: {}",
            out.positionals[positional_count..].join(" ")
        ));
    }
    for required in required_opts {
        if out.value(required).is_none() {
            return Err(format!(
                "{program} {sub}: error: the following arguments are required: --{required}"
            ));
        }
    }
    Ok(out)
}

fn parse_i64_arg(value: &str) -> Result<i64, String> {
    value
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("invalid int value: {value:?}"))
}

fn parse_f64_arg(value: &str) -> Result<f64, String> {
    value
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("invalid float value: {value:?}"))
}

fn usage() -> &'static str {
    "usage: rate_stats {wilson,evaluate,checkpoint,validate-protocol} ..."
}

pub fn run_cli(argv: &[String]) -> i32 {
    let Some((command, rest)) = argv.split_first() else {
        eprintln!("{}", usage());
        return 2;
    };
    let program = "rate_stats";
    match command.as_str() {
        "wilson" => {
            let parsed = match parse_sub_args(
                program,
                "wilson",
                rest,
                &["confidence", "z"],
                &["pretty"],
                2,
                &[],
            ) {
                Ok(parsed) => parsed,
                Err(error) => {
                    eprintln!("{error}");
                    return 2;
                }
            };
            let pretty = parsed.flag("pretty");
            let k = match parse_i64_arg(&parsed.positionals[0]) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("{program} wilson: error: argument k: {error}");
                    return 2;
                }
            };
            let n = match parse_i64_arg(&parsed.positionals[1]) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("{program} wilson: error: argument n: {error}");
                    return 2;
                }
            };
            let confidence = match parsed.value("confidence") {
                Some(text) => match parse_f64_arg(text) {
                    Ok(value) => value,
                    Err(error) => {
                        eprintln!("{program} wilson: error: argument --confidence: {error}");
                        return 2;
                    }
                },
                None => DEFAULT_CONFIDENCE,
            };
            let z = match parsed.value("z") {
                Some(text) => match parse_f64_arg(text) {
                    Ok(value) => Some(value),
                    Err(error) => {
                        eprintln!("{program} wilson: error: argument --z: {error}");
                        return 2;
                    }
                },
                None => None,
            };
            match wilson_interval_checked(k, n, confidence, z) {
                Ok(result) => {
                    emit(&result, pretty);
                    0
                }
                Err(error) => {
                    emit_error(&error, pretty);
                    2
                }
            }
        }
        "evaluate" => {
            let parsed = match parse_sub_args(
                program,
                "evaluate",
                rest,
                &["rule", "observations", "requested-stop"],
                &["pretty"],
                0,
                &["rule", "observations"],
            ) {
                Ok(parsed) => parsed,
                Err(error) => {
                    eprintln!("{error}");
                    return 2;
                }
            };
            let pretty = parsed.flag("pretty");
            let requested = match parsed.value("requested-stop") {
                Some(text) => match parse_i64_arg(text) {
                    Ok(value) => Some(value),
                    Err(error) => {
                        eprintln!("{program} evaluate: error: argument --requested-stop: {error}");
                        return 2;
                    }
                },
                None => None,
            };
            let rule_path = parsed.value("rule").unwrap_or("");
            let obs_path = parsed.value("observations").unwrap_or("");
            let rule = match load_rule(Path::new(rule_path)) {
                Ok(rule) => rule,
                Err(error) => {
                    emit_error(&error, pretty);
                    return 2;
                }
            };
            let obs_text = match fs::read_to_string(obs_path) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("{program} evaluate: cannot read {obs_path}: {error}");
                    return 1;
                }
            };
            let observations = match crate::tools::measurement_util::read_json_str_py(&obs_text) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("{program} evaluate: cannot decode {obs_path}: {error}");
                    return 1;
                }
            };
            match evaluate(&rule, &observations, requested) {
                Ok(decision) => {
                    let mut members = vec![("ok".to_string(), PValue::Bool(true))];
                    if let PValue::Obj(items) = decision {
                        members.extend(items);
                    }
                    emit(&PValue::Obj(members), pretty);
                    0
                }
                Err(error) => {
                    emit_error(&error, pretty);
                    2
                }
            }
        }
        "checkpoint" => {
            let parsed = match parse_sub_args(
                program,
                "checkpoint",
                rest,
                &["rule", "checkpoint", "k", "n", "confidence"],
                &["pretty"],
                0,
                &["rule", "checkpoint", "k"],
            ) {
                Ok(parsed) => parsed,
                Err(error) => {
                    eprintln!("{error}");
                    return 2;
                }
            };
            let pretty = parsed.flag("pretty");
            let checkpoint = match parse_i64_arg(parsed.value("checkpoint").unwrap_or("")) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("{program} checkpoint: error: argument --checkpoint: {error}");
                    return 2;
                }
            };
            let k = match parse_i64_arg(parsed.value("k").unwrap_or("")) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("{program} checkpoint: error: argument --k: {error}");
                    return 2;
                }
            };
            let n = match parsed.value("n") {
                Some(text) => match parse_i64_arg(text) {
                    Ok(value) => Some(value),
                    Err(error) => {
                        eprintln!("{program} checkpoint: error: argument --n: {error}");
                        return 2;
                    }
                },
                None => None,
            };
            let confidence = match parsed.value("confidence") {
                Some(text) => match parse_f64_arg(text) {
                    Ok(value) => Some(value),
                    Err(error) => {
                        eprintln!("{program} checkpoint: error: argument --confidence: {error}");
                        return 2;
                    }
                },
                None => None,
            };
            let rule = match load_rule(Path::new(parsed.value("rule").unwrap_or(""))) {
                Ok(rule) => rule,
                Err(error) => {
                    emit_error(&error, pretty);
                    return 2;
                }
            };
            match checkpoint_wilson(&rule, checkpoint, k, n, confidence) {
                Ok(result) => {
                    emit(&result, pretty);
                    0
                }
                Err(error) => {
                    emit_error(&error, pretty);
                    2
                }
            }
        }
        "validate-protocol" => {
            let parsed = match parse_sub_args(
                program,
                "validate-protocol",
                rest,
                &["protocol"],
                &["pretty"],
                0,
                &["protocol"],
            ) {
                Ok(parsed) => parsed,
                Err(error) => {
                    eprintln!("{error}");
                    return 2;
                }
            };
            let pretty = parsed.flag("pretty");
            let protocol = match load_protocol(Path::new(parsed.value("protocol").unwrap_or(""))) {
                Ok(protocol) => protocol,
                Err(error) => {
                    emit_error(&error, pretty);
                    return 2;
                }
            };
            match validate_protocol(&protocol) {
                Ok(norm) => {
                    let get = |key: &str| norm.get(key).cloned().unwrap_or(PValue::Null);
                    emit(
                        &PValue::Obj(vec![
                            ("ok".into(), PValue::Bool(true)),
                            ("schema".into(), get("schema")),
                            ("rule_id".into(), get("rule_id")),
                            (
                                "max_targets_per_sequence".into(),
                                get("max_targets_per_sequence"),
                            ),
                            (
                                "per_target_attempt_budget".into(),
                                get("per_target_attempt_budget"),
                            ),
                            ("confidence_level".into(), get("confidence_level")),
                            ("checkpoints".into(), get("checkpoints")),
                        ]),
                        pretty,
                    );
                    0
                }
                Err(error) => {
                    emit_error(&error, pretty);
                    2
                }
            }
        }
        other => {
            eprintln!(
                "{}: error: argument command: invalid choice: {:?}",
                usage(),
                other
            );
            2
        }
    }
}
