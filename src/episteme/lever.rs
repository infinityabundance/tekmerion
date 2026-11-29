//! EPI.06 — sealed expected-lever contracts.
//!
//! `tests/ix89/lever_report.sh` *reports* levers. This module makes a task's
//! levers **enforceable**: a contract states, per mechanism, how many times it
//! must fire, how many times it may fire, and which skip reasons are acceptable.
//!
//! It exists because the reporting gate accepted too much:
//!
//! * a missing `borrow` or `modular-projection` event became `not-used no-event`;
//! * a missing skip reason was replaced with a synthetic `no-reason`;
//! * an unrecognised certificate result was classified as an ordinary skip.
//!
//! Here a missing required lever, a fire count outside its interval, an
//! undeclared skip reason, or a skip with no reason at all are failures. The
//! contract is a separate, hashed artifact (`research/protocols/`), so a green
//! run without a contract is not evidence that the mechanism fired.
//!
//! The checker reads the explicit `LEVER …` events the tactics print. It never
//! infers a lever from a diagnostic marker. Report lines (`… skipped= …`) are
//! ignored, so passing the rendered report instead of the log cannot
//! accidentally pass.

use std::collections::BTreeMap;
use std::fmt;

use crate::episteme::evidence::SchemaError;
use crate::episteme::evidence::{array_field, field, json_object, optional_field, string_field};
use crate::tools::json::Json;

/// What a lever must do on one task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeverExpectation {
    /// The lever name, exactly as it appears after `LEVER ` in the event.
    pub lever: String,
    /// The minimum number of fires.
    pub min_fires: u32,
    /// The maximum number of fires, when one is imposed.
    pub max_fires: Option<u32>,
    /// The skip reasons that are acceptable for this lever.
    pub allowed_skip_reasons: Vec<String>,
}

impl LeverExpectation {
    /// Build an expectation.
    pub fn new(
        lever: impl Into<String>,
        min_fires: u32,
        max_fires: Option<u32>,
        allowed_skip_reasons: Vec<String>,
    ) -> Result<Self, SchemaError> {
        let expectation = Self {
            lever: lever.into(),
            min_fires,
            max_fires,
            allowed_skip_reasons,
        };
        expectation.validate()?;
        Ok(expectation)
    }

    /// Re-check the invariants.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.lever.trim().is_empty() {
            return Err(SchemaError::EmptyField("lever name"));
        }
        if let Some(max) = self.max_fires {
            if max < self.min_fires {
                return Err(SchemaError::BadDerivation {
                    operation: "lever expectation",
                    detail: format!(
                        "max_fires {max} is below min_fires {} for {:?}",
                        self.min_fires, self.lever
                    ),
                });
            }
        }
        if self
            .allowed_skip_reasons
            .iter()
            .any(|reason| reason.trim().is_empty())
        {
            return Err(SchemaError::EmptyField("allowed skip reason"));
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("lever", Json::Str(self.lever.clone())),
            ("min_fires", Json::Num(f64::from(self.min_fires))),
            (
                "max_fires",
                match self.max_fires {
                    Some(max) => Json::Num(f64::from(max)),
                    None => Json::Null,
                },
            ),
            (
                "allowed_skip_reasons",
                Json::Arr(
                    self.allowed_skip_reasons
                        .iter()
                        .map(|reason| Json::Str(reason.clone()))
                        .collect(),
                ),
            ),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let lever = string_field(value, "lever")?;
        let min_fires = json_u32(field(value, "min_fires")?, "min_fires")?;
        let max_fires = match optional_field(value, "max_fires") {
            Some(node) => Some(json_u32(node, "max_fires")?),
            None => None,
        };
        let allowed_skip_reasons = array_field(value, "allowed_skip_reasons")?
            .iter()
            .map(|reason| {
                reason
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| SchemaError::BadJson("a skip reason must be a string".into()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(lever, min_fires, max_fires, allowed_skip_reasons)
    }
}

/// A sealed contract for one task: what its levers must do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeverContract {
    /// The task the contract is sealed for.
    pub task: String,
    /// Where the expectations come from (a receipt path, for example).
    pub basis: String,
    /// The expectations, one per lever.
    pub expectations: Vec<LeverExpectation>,
}

impl LeverContract {
    /// Build a contract.
    pub fn new(
        task: impl Into<String>,
        basis: impl Into<String>,
        expectations: Vec<LeverExpectation>,
    ) -> Result<Self, SchemaError> {
        let contract = Self {
            task: task.into(),
            basis: basis.into(),
            expectations,
        };
        contract.validate()?;
        Ok(contract)
    }

    /// Re-check the invariants.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.task.trim().is_empty() {
            return Err(SchemaError::EmptyField("contract task"));
        }
        if self.basis.trim().is_empty() {
            return Err(SchemaError::EmptyField("contract basis"));
        }
        if self.expectations.is_empty() {
            return Err(SchemaError::EmptyField("contract expectations"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for expectation in &self.expectations {
            expectation.validate()?;
            if !seen.insert(expectation.lever.as_str()) {
                return Err(SchemaError::BadJson(format!(
                    "lever {:?} is declared twice",
                    expectation.lever
                )));
            }
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("task", Json::Str(self.task.clone())),
            ("basis", Json::Str(self.basis.clone())),
            (
                "expectations",
                Json::Arr(
                    self.expectations
                        .iter()
                        .map(LeverExpectation::to_json)
                        .collect(),
                ),
            ),
        ])
    }

    /// Decode from a JSON object, re-checking the invariants.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let task = string_field(value, "task")?;
        let basis = string_field(value, "basis")?;
        let expectations = array_field(value, "expectations")?
            .iter()
            .map(LeverExpectation::from_json)
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(task, basis, expectations)
    }
}

/// Why a contract was not met.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeverViolation {
    /// A lever the contract requires never appeared.
    Missing {
        /// The lever.
        lever: String,
    },
    /// Fewer fires than the contract requires.
    BelowMinimum {
        /// The lever.
        lever: String,
        /// The required minimum.
        expected: u32,
        /// What was seen.
        found: u32,
    },
    /// More fires than the contract allows.
    AboveMaximum {
        /// The lever.
        lever: String,
        /// The allowed maximum.
        expected: u32,
        /// What was seen.
        found: u32,
    },
    /// A skip whose reason the contract does not allow.
    UndeclaredSkip {
        /// The lever.
        lever: String,
        /// The reason the event declared.
        reason: String,
    },
    /// A skip with no reason at all.
    EmptyReason {
        /// The lever.
        lever: String,
        /// The event line, for inspection.
        line: String,
    },
    /// An event line the checker could not classify.
    Unrecognised {
        /// The lever, when one could be read.
        lever: String,
        /// The event line.
        line: String,
    },
}

impl fmt::Display for LeverViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LeverViolation::Missing { lever } => write!(f, "{lever}:missing"),
            LeverViolation::BelowMinimum {
                lever,
                expected,
                found,
            } => write!(f, "{lever}:below-minimum({found}<{expected})"),
            LeverViolation::AboveMaximum {
                lever,
                expected,
                found,
            } => write!(f, "{lever}:above-maximum({found}>{expected})"),
            LeverViolation::UndeclaredSkip { lever, reason } => {
                write!(f, "{lever}:undeclared-skip({reason})")
            }
            LeverViolation::EmptyReason { lever, .. } => write!(f, "{lever}:empty-reason"),
            LeverViolation::Unrecognised { lever, .. } => write!(f, "{lever}:unrecognised"),
        }
    }
}

/// How one lever behaved in the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeverTally {
    /// The lever.
    pub lever: String,
    /// How many times it fired.
    pub fires: u32,
    /// The skip reasons it declared, in order.
    pub skip_reasons: Vec<String>,
}

/// The result of checking one contract against one log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeverReport {
    /// One tally per lever seen in the log.
    pub tallies: BTreeMap<String, LeverTally>,
    /// Levers that fired but are not named by the contract.
    pub undeclared: Vec<String>,
    /// Event lines the parser could not classify: `(lever, line)`.
    pub unrecognised: Vec<(String, String)>,
}

impl LeverReport {
    /// The tally for a lever, if the log mentions it.
    pub fn tally(&self, lever: &str) -> Option<&LeverTally> {
        self.tallies.get(lever)
    }
}

enum Event {
    Fire,
    FireCount(u32),
    FireStep(u32),
    Skip(Option<String>),
    Unrecognised,
}

fn token<'a>(tokens: &'a [&str], prefix: &str) -> Option<&'a str> {
    tokens.iter().find_map(|token| token.strip_prefix(prefix))
}

fn classify(tokens: &[&str]) -> Event {
    if tokens.contains(&"on=0") {
        return Event::Skip(token(tokens, "reason=").map(str::to_string));
    }
    if tokens.contains(&"on=1") {
        return Event::Fire;
    }
    if let Some(fired) = token(tokens, "fired=").and_then(|value| value.parse().ok()) {
        return Event::FireCount(fired);
    }
    if let Some(result) = token(tokens, "result=") {
        return match result {
            "checked" | "hit" => Event::Fire,
            // `result=skipped` says only *that* it was skipped; the reason must be
            // stated separately or it is missing.
            "skipped" => Event::Skip(token(tokens, "reason=").map(str::to_string)),
            _ => Event::Skip(Some(token(tokens, "reason=").unwrap_or(result).to_string())),
        };
    }
    if let Some(step) = token(tokens, "step=").and_then(|value| value.parse().ok()) {
        return Event::FireStep(step);
    }
    Event::Unrecognised
}

/// Parse the explicit events from a `.correct` log into per-lever tallies.
pub fn parse_events(log: &str) -> LeverReport {
    let mut report = LeverReport::default();
    let mut steps: BTreeMap<String, std::collections::BTreeSet<u32>> = BTreeMap::new();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut ordinary: BTreeMap<String, u32> = BTreeMap::new();

    for line in log.lines() {
        let line = line.trim();
        // The rendered report is not evidence; only event lines are.
        if line.contains(" skipped=") || line.contains(" reasons=") {
            continue;
        }
        let Some(rest) = line.strip_prefix("LEVER ") else {
            continue;
        };
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let Some(name) = tokens.first().copied() else {
            continue;
        };
        let tally = report
            .tallies
            .entry(name.to_string())
            .or_insert_with(|| LeverTally {
                lever: name.to_string(),
                fires: 0,
                skip_reasons: Vec::new(),
            });
        match classify(&tokens) {
            Event::Fire => {
                *ordinary.entry(name.to_string()).or_insert(0) += 1;
            }
            Event::FireCount(count) => {
                let entry = counts.entry(name.to_string()).or_insert(0);
                *entry = (*entry).max(count);
            }
            Event::FireStep(step) => {
                steps.entry(name.to_string()).or_default().insert(step);
            }
            Event::Skip(reason) => match reason {
                Some(reason) => tally.skip_reasons.push(reason),
                None => tally.skip_reasons.push(String::new()),
            },
            Event::Unrecognised => report
                .unrecognised
                .push((name.to_string(), line.to_string())),
        }
    }

    for (name, tally) in report.tallies.iter_mut() {
        // A cumulative summary supersedes the per-step events it summarises.
        let fires = if let Some(count) = counts.get(name) {
            *count
        } else if let Some(step_set) = steps.get(name) {
            step_set.len() as u32 + ordinary.get(name).copied().unwrap_or(0)
        } else {
            ordinary.get(name).copied().unwrap_or(0)
        };
        tally.fires = fires;
    }
    report
}

/// Check a contract against a log.
///
/// Returns the tallies on success, or every violation found. It does not stop at
/// the first failure: a run should report all the levers that misbehaved.
pub fn check_contract(
    contract: &LeverContract,
    log: &str,
) -> Result<LeverReport, Vec<LeverViolation>> {
    let report = parse_events(log);
    let mut violations = Vec::new();

    for expectation in &contract.expectations {
        match report.tally(&expectation.lever) {
            None => {
                if expectation.min_fires > 0 {
                    violations.push(LeverViolation::Missing {
                        lever: expectation.lever.clone(),
                    });
                }
            }
            Some(tally) => {
                if tally.fires < expectation.min_fires {
                    violations.push(LeverViolation::BelowMinimum {
                        lever: expectation.lever.clone(),
                        expected: expectation.min_fires,
                        found: tally.fires,
                    });
                }
                if let Some(max) = expectation.max_fires {
                    if tally.fires > max {
                        violations.push(LeverViolation::AboveMaximum {
                            lever: expectation.lever.clone(),
                            expected: max,
                            found: tally.fires,
                        });
                    }
                }
                for reason in &tally.skip_reasons {
                    if reason.is_empty() || reason == "no-reason" {
                        violations.push(LeverViolation::EmptyReason {
                            lever: expectation.lever.clone(),
                            line: format!("LEVER {}", expectation.lever),
                        });
                    } else if !expectation.allowed_skip_reasons.contains(reason) {
                        violations.push(LeverViolation::UndeclaredSkip {
                            lever: expectation.lever.clone(),
                            reason: reason.clone(),
                        });
                    }
                }
            }
        }
    }

    let mut report = report;
    let declared: std::collections::BTreeSet<&str> = contract
        .expectations
        .iter()
        .map(|expectation| expectation.lever.as_str())
        .collect();

    for (lever, line) in &report.unrecognised {
        if declared.contains(lever.as_str()) {
            violations.push(LeverViolation::Unrecognised {
                lever: lever.clone(),
                line: line.clone(),
            });
        }
    }

    report.undeclared = report
        .tallies
        .values()
        .filter(|tally| !declared.contains(tally.lever.as_str()))
        .map(|tally| tally.lever.clone())
        .collect();

    if violations.is_empty() {
        Ok(report)
    } else {
        Err(violations)
    }
}

fn json_u32(value: &Json, field_name: &str) -> Result<u32, SchemaError> {
    match value {
        Json::Num(number)
            if number.is_finite()
                && *number >= 0.0
                && *number <= f64::from(u32::MAX)
                && number.fract() == 0.0 =>
        {
            Ok(*number as u32)
        }
        _ => Err(SchemaError::BadJson(format!(
            "field {field_name:?} must be a non-negative integer"
        ))),
    }
}
