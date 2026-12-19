#!/usr/bin/env python3
"""tools/rate_stats.py — Wilson intervals and a sequential stopping rule (T11.117.11).

Standard library only (no scipy/numpy, no network, no HOL, no proof file).
The module has three parts:

1. Exact Wilson score interval for a binomial proportion ``k`` successes out of
   ``n`` trials.  For confidence level ``1 - alpha`` and standard normal
   quantile ``z = Phi^{-1}(1 - alpha/2)``, with ``p = k / n``:

       centre = (p + z^2 / (2n)) / (1 + z^2 / n)
       half   = z / (1 + z^2 / n) * sqrt(p(1-p)/n + z^2 / (4n^2))
       low    = max(0, centre - half)
       high   = min(1, centre + half)

   This is the Wilson (1927) score interval (E. B. Wilson, "Probable Inference,
   the Law of Succession, and Statistical Inference", Journal of the American
   Statistical Association 22(158):209-212, 1927; see also R. G. Newcombe,
   "Interval estimation for a binomial proportion", Statistical Science
   13(2):101-133, 1998).  At ``k = 0`` the interval is not degenerate at 0 and
   at ``k = n`` it is not degenerate at 1.  ``n = 0`` is explicitly undefined
   (``estimate``, ``low`` and ``high`` are ``None``), never a fabricated
   interval.  Invalid inputs (``n < 0``, ``k < 0``, ``k > n``, non-integer or
   boolean counts, non-finite ``z``, ``confidence`` outside ``(0, 1)``) are
   refused with ``InvalidInput``.

2. A JSON-loadable sequential stopping rule (``validate_rule``, ``load_rule``)
   and a deterministic evaluator (``evaluate``).  A plan fixes in advance either
   an ordered target list (``fixed_ordered_list``) or a fixed total target
   budget with an ordered target pool (``fixed_target_budget``), a per-target
   attempt budget, preregistered checkpoints and an explicit stopping policy
   that forbids post-hoc extension, target reordering, post-hoc checkpoints and
   target selection after results.  Every violation is rejected fail-closed by
   raising ``StoppingRuleViolation`` with a machine-readable code.

3. A protocol template (``validate_protocol``, ``protocol_to_rule``) for future
   reserve-spend preregistrations and a helper (``checkpoint_wilson``) that
   returns the Wilson interval for any preregistered checkpoint, so reported
   rates always carry intervals.

CLI examples (deterministic canonical JSON on stdout):

    python3 tools/rate_stats.py wilson 91 100
    python3 tools/rate_stats.py evaluate --rule PLAN.json --observations OBS.json
    python3 tools/rate_stats.py checkpoint --rule PLAN.json --checkpoint 2 --k 1 --n 2
    python3 tools/rate_stats.py validate-protocol --protocol PROTOCOL.json
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path
from statistics import NormalDist
from typing import Any, Mapping, Sequence

DEFAULT_CONFIDENCE = 0.95
ROUND_DIGITS = 12
FORMULA_ID = "wilson-score"
INTERVAL_SCHEMA = "tekmerion.wilson-interval/v1"
DECISION_SCHEMA = "tekmerion.sequential-stopping-decision/v1"
RULE_SCHEMA = "tekmerion.sequential-stopping-rule/v1"
PROTOCOL_SCHEMA = "tekmerion.sequential-stopping-rule-protocol/v1"

DECISION_CONTINUE = "continue"
DECISION_STOP_SUCCESS = "stop-success-with-preregistered-evidence"
DECISION_STOP_REFUSAL = "stop-refusal"
DECISION_STOP_EXHAUSTED = "stop-exhausted"

VALID_OUTCOMES = ("success", "failure")
VALID_TARGET_MODES = ("fixed_ordered_list", "fixed_target_budget")

STOPPING_POLICY_KEYS = {
    "allow_extension_beyond_budget": False,
    "allow_target_reordering": False,
    "allow_post_hoc_checkpoint": False,
    "allow_target_selection_after_results": False,
    "stop_on_first_preregistered_trigger": True,
}


class RateStatsError(ValueError):
    """Base error for rate/stopping-rule failures."""


class InvalidInput(RateStatsError):
    """Invalid count, confidence, z or plan input."""


class StoppingRuleViolation(RateStatsError):
    """Fail-closed refusal of a plan or observation sequence.

    ``code`` is a stable machine-readable reason; ``message`` is human text.
    """

    def __init__(self, code: str, message: str):
        super().__init__(f"{code}: {message}")
        self.code = code
        self.message = message

    def as_dict(self) -> dict[str, Any]:
        return {"code": self.code, "message": self.message}


# ---------------------------------------------------------------------------
# Wilson score interval
# ---------------------------------------------------------------------------


def _require_int(value: Any, name: str, minimum: int | None = None) -> int:
    if isinstance(value, bool) or not isinstance(value, int):
        raise InvalidInput(f"{name} must be an integer, got {value!r}")
    if minimum is not None and value < minimum:
        raise InvalidInput(f"{name} must be >= {minimum}, got {value}")
    return value


def _require_confidence(confidence: Any) -> float:
    if isinstance(confidence, bool) or not isinstance(confidence, (int, float)):
        raise InvalidInput(f"confidence must be a number in (0, 1), got {confidence!r}")
    c = float(confidence)
    if not math.isfinite(c):
        raise InvalidInput(f"confidence must be finite, got {confidence!r}")
    if not (0.0 < c < 1.0):
        raise InvalidInput(f"confidence must be in (0, 1), got {confidence!r}")
    return c


def _require_z(z: Any) -> float:
    if isinstance(z, bool) or not isinstance(z, (int, float)):
        raise InvalidInput(f"z must be a finite nonnegative number, got {z!r}")
    zf = float(z)
    if not math.isfinite(zf):
        raise InvalidInput(f"z must be finite, got {z!r}")
    if zf < 0.0:
        raise InvalidInput(f"z must be nonnegative, got {z!r}")
    return zf


def normal_quantile(confidence: Any = DEFAULT_CONFIDENCE) -> float:
    """Return the two-sided standard normal quantile for ``confidence``."""
    c = _require_confidence(confidence)
    z = NormalDist().inv_cdf((1.0 + c) / 2.0)
    return _require_z(z)


def wilson_interval(
    k: Any,
    n: Any,
    confidence: Any = DEFAULT_CONFIDENCE,
    *,
    z: Any = None,
) -> dict[str, Any]:
    """Return the Wilson score interval for ``k`` successes in ``n`` trials.

    The returned dict is JSON-serialisable.  ``z`` may be supplied explicitly
    (for reproducibility tests); it must be finite and nonnegative.  ``n == 0``
    returns ``defined: false`` with ``estimate/low/high = None`` and reason
    ``no_trials``.
    """
    ki = _require_int(k, "k", minimum=0)
    ni = _require_int(n, "n", minimum=0)
    if ki > ni:
        raise InvalidInput(f"k must be <= n, got k={ki} n={ni}")

    confidence_out = _require_confidence(confidence)
    if z is None:
        zf = normal_quantile(confidence_out)
    else:
        zf = _require_z(z)

    base: dict[str, Any] = {
        "schema": INTERVAL_SCHEMA,
        "method": FORMULA_ID,
        "k": ki,
        "n": ni,
        "confidence": round(confidence_out, ROUND_DIGITS),
        "z": round(zf, ROUND_DIGITS),
    }
    if ni == 0:
        base.update(
            {
                "defined": False,
                "reason": "no_trials",
                "estimate": None,
                "low": None,
                "high": None,
            }
        )
        return base

    p = ki / ni
    z2 = zf * zf
    denom = 1.0 + z2 / ni
    centre = (p + z2 / (2.0 * ni)) / denom
    radicand = p * (1.0 - p) / ni + z2 / (4.0 * ni * ni)
    half = (zf / denom) * math.sqrt(max(0.0, radicand))
    low = min(1.0, max(0.0, centre - half))
    high = min(1.0, max(0.0, centre + half))

    if not all(math.isfinite(v) for v in (p, centre, half, low, high)):
        raise InvalidInput("non-finite Wilson interval result")
    if low > p + 1e-12 or high < p - 1e-12:
        raise InvalidInput(
            f"Wilson interval does not contain the point estimate: p={p} low={low} high={high}"
        )

    low_r = round(low, ROUND_DIGITS)
    high_r = round(high, ROUND_DIGITS)
    est_r = round(p, ROUND_DIGITS)
    if low_r > est_r:
        low_r = est_r
    if high_r < est_r:
        high_r = est_r
    if not (0.0 <= low_r <= est_r <= high_r <= 1.0):
        raise InvalidInput(
            f"invalid Wilson interval bounds: low={low_r} estimate={est_r} high={high_r}"
        )

    base.update(
        {
            "defined": True,
            "reason": None,
            "estimate": est_r,
            "low": low_r,
            "high": high_r,
            "centre": round(centre, ROUND_DIGITS),
            "half_width": round(half, ROUND_DIGITS),
        }
    )
    return base


# ---------------------------------------------------------------------------
# Sequential stopping rule: validation, evaluation, checkpoint intervals
# ---------------------------------------------------------------------------


def _is_nonempty_str(value: Any) -> bool:
    return isinstance(value, str) and bool(value.strip())


def _validate_unique_str_list(value: Any, name: str, *, allow_empty: bool = False) -> list[str]:
    if not isinstance(value, list) or (not value and not allow_empty):
        raise StoppingRuleViolation("invalid-plan", f"{name} must be a nonempty list of strings")
    out: list[str] = []
    seen: set[str] = set()
    for item in value:
        if not _is_nonempty_str(item):
            raise StoppingRuleViolation("invalid-plan", f"{name} entries must be nonempty strings")
        if item in seen:
            raise StoppingRuleViolation("invalid-plan", f"{name} contains duplicate id {item!r}")
        seen.add(item)
        out.append(item)
    return out


def _validate_stopping_policy(policy: Any) -> dict[str, bool]:
    if not isinstance(policy, dict):
        raise StoppingRuleViolation("invalid-plan", "stopping_policy must be an object")
    extra = set(policy) - set(STOPPING_POLICY_KEYS)
    if extra:
        raise StoppingRuleViolation(
            "invalid-plan", f"unknown stopping_policy field(s): {sorted(extra)}"
        )
    for key, required in STOPPING_POLICY_KEYS.items():
        if key not in policy:
            raise StoppingRuleViolation("invalid-plan", f"stopping_policy missing {key!r}")
        if not isinstance(policy[key], bool):
            raise StoppingRuleViolation("invalid-plan", f"stopping_policy.{key} must be boolean")
        if policy[key] is not required:
            code = {
                "allow_extension_beyond_budget": "plan-allows-extension",
                "allow_target_reordering": "plan-allows-reordering",
                "allow_post_hoc_checkpoint": "plan-allows-post-hoc-checkpoint",
                "allow_target_selection_after_results": "plan-allows-post-result-selection",
                "stop_on_first_preregistered_trigger": "plan-allows-continuation-after-trigger",
            }[key]
            raise StoppingRuleViolation(
                code, f"stopping_policy.{key} must be {required!r} for a fail-closed rule"
            )
    return {k: bool(policy[k]) for k in STOPPING_POLICY_KEYS}


def _validate_checkpoints(
    checkpoints: Any, max_targets: int, *, required: bool = True
) -> list[dict[str, Any]]:
    if not isinstance(checkpoints, list) or (required and not checkpoints):
        raise StoppingRuleViolation(
            "invalid-plan", "checkpoints must be a nonempty list of preregistered checkpoints"
        )
    out: list[dict[str, Any]] = []
    last = 0
    for idx, cp in enumerate(checkpoints):
        if not isinstance(cp, dict):
            raise StoppingRuleViolation("invalid-plan", f"checkpoint[{idx}] must be an object")
        allowed_keys = {
            "after_targets",
            "stop_success_if_successes_at_least",
            "stop_refusal_if_failures_at_least",
        }
        extra = set(cp) - allowed_keys
        if extra:
            raise StoppingRuleViolation(
                "invalid-plan", f"checkpoint[{idx}] has unknown field(s): {sorted(extra)}"
            )
        after = cp.get("after_targets")
        if isinstance(after, bool) or not isinstance(after, int):
            raise StoppingRuleViolation("invalid-plan", f"checkpoint[{idx}].after_targets must be int")
        if after < 1 or after > max_targets:
            raise StoppingRuleViolation(
                "invalid-plan",
                f"checkpoint[{idx}].after_targets={after} outside 1..{max_targets}",
            )
        if after <= last:
            raise StoppingRuleViolation(
                "invalid-plan", "checkpoints must be strictly increasing in after_targets"
            )
        last = after
        success = cp.get("stop_success_if_successes_at_least")
        refusal = cp.get("stop_refusal_if_failures_at_least")
        for name, val in (
            ("stop_success_if_successes_at_least", success),
            ("stop_refusal_if_failures_at_least", refusal),
        ):
            if val is None:
                continue
            if isinstance(val, bool) or not isinstance(val, int) or val < 1:
                raise StoppingRuleViolation(
                    "invalid-plan", f"checkpoint[{idx}].{name} must be a positive integer or null"
                )
            if val > after:
                raise StoppingRuleViolation(
                    "invalid-plan",
                    f"checkpoint[{idx}].{name}={val} cannot trigger after {after} target(s)",
                )
        if success is None and refusal is None:
            raise StoppingRuleViolation(
                "invalid-plan", f"checkpoint[{idx}] must define at least one stopping criterion"
            )
        if (
            success is not None
            and refusal is not None
            and success + refusal <= after
        ):
            raise StoppingRuleViolation(
                "invalid-plan-ambiguous-checkpoint",
                f"checkpoint[{idx}] can satisfy success and refusal simultaneously",
            )
        out.append(
            {
                "after_targets": after,
                "stop_success_if_successes_at_least": success,
                "stop_refusal_if_failures_at_least": refusal,
            }
        )
    return out


def validate_rule(rule: Any) -> dict[str, Any]:
    """Validate a concrete sequential stopping rule, fail-closed.

    Returns a normalised copy with resolved ``allowed_targets`` (the ordered
    targets the plan may observe) and ``target_budget``.
    """
    if not isinstance(rule, dict):
        raise StoppingRuleViolation("invalid-plan", "rule must be a JSON object")
    if rule.get("schema") != RULE_SCHEMA:
        raise StoppingRuleViolation(
            "invalid-plan", f"rule schema must be {RULE_SCHEMA!r}, got {rule.get('schema')!r}"
        )
    rule_id = rule.get("rule_id")
    if not _is_nonempty_str(rule_id):
        raise StoppingRuleViolation("invalid-plan", "rule_id must be a nonempty string")
    mode = rule.get("target_mode")
    if mode not in VALID_TARGET_MODES:
        raise StoppingRuleViolation("invalid-plan", f"target_mode must be one of {VALID_TARGET_MODES}")

    if mode == "fixed_ordered_list":
        if "target_budget" in rule or "target_pool" in rule:
            raise StoppingRuleViolation(
                "invalid-plan",
                "fixed_ordered_list must not also define target_budget or target_pool",
            )
        targets = _validate_unique_str_list(rule.get("targets"), "targets")
        allowed_targets = targets
        target_budget = len(targets)
    else:
        if "targets" in rule:
            raise StoppingRuleViolation(
                "invalid-plan", "fixed_target_budget must not also define targets"
            )
        budget = rule.get("target_budget")
        if isinstance(budget, bool) or not isinstance(budget, int) or budget < 1:
            raise StoppingRuleViolation("invalid-plan", "target_budget must be a positive integer")
        pool = _validate_unique_str_list(rule.get("target_pool"), "target_pool")
        if budget > len(pool):
            raise StoppingRuleViolation(
                "invalid-plan",
                f"target_budget={budget} exceeds target_pool length {len(pool)}",
            )
        allowed_targets = pool[:budget]
        target_budget = budget

    attempt_budget = rule.get("per_target_attempt_budget")
    if isinstance(attempt_budget, bool) or not isinstance(attempt_budget, int) or attempt_budget < 1:
        raise StoppingRuleViolation(
            "invalid-plan", "per_target_attempt_budget must be a positive integer"
        )

    checkpoints = _validate_checkpoints(rule.get("checkpoints"), target_budget)
    policy = _validate_stopping_policy(rule.get("stopping_policy"))
    confidence = _require_confidence(rule.get("confidence_level", DEFAULT_CONFIDENCE))

    return {
        "schema": RULE_SCHEMA,
        "rule_id": rule_id,
        "target_mode": mode,
        "allowed_targets": list(allowed_targets),
        "target_budget": target_budget,
        "per_target_attempt_budget": attempt_budget,
        "checkpoints": checkpoints,
        "stopping_policy": policy,
        "confidence_level": confidence,
    }


def load_rule(path: str | Path) -> dict[str, Any]:
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise StoppingRuleViolation("invalid-plan", f"cannot read rule JSON: {exc}") from exc
    return data


def _checkpoint_by_after(rule_norm: Mapping[str, Any], after_targets: int) -> dict[str, Any]:
    for cp in rule_norm["checkpoints"]:
        if cp["after_targets"] == after_targets:
            return cp
    raise StoppingRuleViolation(
        "checkpoint-not-preregistered",
        f"checkpoint after {after_targets} target(s) is not in the preregistered plan",
    )


def evaluate(
    rule: Any,
    observations: Any,
    *,
    requested_stop_checkpoint: int | None = None,
) -> dict[str, Any]:
    """Evaluate a preregistered plan against an ordered observation sequence.

    Each observation is an object ``{"target": str, "attempt": int,
    "outcome": "success"|"failure"}``.  Attempts for a target are numbered from
    1, targets are completed in the preregistered order, and a target is
    complete on a success outcome or when its attempts reach
    ``per_target_attempt_budget`` with no success.

    Decisions are deterministic:

    * ``stop-success-with-preregistered-evidence`` — a preregistered checkpoint
      success threshold is met;
    * ``stop-refusal`` — a preregistered checkpoint refusal threshold is met;
    * ``stop-exhausted`` — the preregistered target budget is fully consumed;
    * ``continue`` — more preregistered attempts/targets remain and no threshold
      has triggered.

    Any violation (post-result target choice, reordering, extension, exceeding
    the attempt budget, an unpreregistered checkpoint, or continuing after a
    deterministic stop) raises ``StoppingRuleViolation``.
    """
    norm = validate_rule(rule)
    allowed = norm["allowed_targets"]
    max_targets = norm["target_budget"]
    attempt_budget = norm["per_target_attempt_budget"]
    checkpoints_by_after = {cp["after_targets"]: cp for cp in norm["checkpoints"]}

    if requested_stop_checkpoint is not None:
        if (
            isinstance(requested_stop_checkpoint, bool)
            or not isinstance(requested_stop_checkpoint, int)
        ):
            raise StoppingRuleViolation(
                "checkpoint-not-preregistered",
                f"requested stop checkpoint must be an integer, got {requested_stop_checkpoint!r}",
            )
        if requested_stop_checkpoint not in checkpoints_by_after:
            raise StoppingRuleViolation(
                "checkpoint-not-preregistered",
                f"requested stop checkpoint {requested_stop_checkpoint} is not preregistered",
            )

    if not isinstance(observations, list):
        raise StoppingRuleViolation("invalid-observation", "observations must be a list")

    per_target: dict[str, list[str]] = {}
    target_status: dict[str, str] = {}  # "success" | "failure" | "pending"
    completed_order: list[str] = []
    completed_successes = 0
    completed_failures = 0
    observed_attempts = 0
    current_index = 0
    stopped_decision: dict[str, Any] | None = None

    def checkpoint_decision(completed: int) -> dict[str, Any] | None:
        cp = checkpoints_by_after.get(completed)
        if cp is None:
            return None
        if (
            cp["stop_success_if_successes_at_least"] is not None
            and completed_successes >= cp["stop_success_if_successes_at_least"]
        ):
            return {
                "decision": DECISION_STOP_SUCCESS,
                "reason": "checkpoint-success-criterion-met",
                "checkpoint": cp["after_targets"],
            }
        if (
            cp["stop_refusal_if_failures_at_least"] is not None
            and completed_failures >= cp["stop_refusal_if_failures_at_least"]
        ):
            return {
                "decision": DECISION_STOP_REFUSAL,
                "reason": "checkpoint-refusal-criterion-met",
                "checkpoint": cp["after_targets"],
            }
        return None

    for idx, obs in enumerate(observations):
        if stopped_decision is not None:
            raise StoppingRuleViolation(
                "continued-after-stop",
                f"observation[{idx}] continues after deterministic decision {stopped_decision['decision']}",
            )
        if not isinstance(obs, dict):
            raise StoppingRuleViolation("invalid-observation", f"observation[{idx}] must be an object")
        extra = set(obs) - {"target", "attempt", "outcome"}
        if extra:
            raise StoppingRuleViolation(
                "invalid-observation", f"observation[{idx}] has unknown field(s): {sorted(extra)}"
            )
        target = obs.get("target")
        if not _is_nonempty_str(target):
            raise StoppingRuleViolation(
                "invalid-observation", f"observation[{idx}].target must be a nonempty string"
            )
        attempt = obs.get("attempt")
        if isinstance(attempt, bool) or not isinstance(attempt, int) or attempt < 1:
            raise StoppingRuleViolation(
                "attempt-sequence-invalid", f"observation[{idx}].attempt must be an int >= 1"
            )
        outcome = obs.get("outcome")
        if outcome not in VALID_OUTCOMES:
            raise StoppingRuleViolation(
                "invalid-observation",
                f"observation[{idx}].outcome must be one of {VALID_OUTCOMES}",
            )

        if target not in allowed:
            all_declared = (
                rule.get("targets")
                if norm["target_mode"] == "fixed_ordered_list"
                else rule.get("target_pool")
            )
            if (
                norm["target_mode"] == "fixed_target_budget"
                and isinstance(all_declared, list)
                and target in all_declared
            ) or len(completed_order) >= max_targets:
                raise StoppingRuleViolation(
                    "plan-extension",
                    f"target {target!r} is beyond the preregistered target budget ({max_targets})",
                )
            raise StoppingRuleViolation(
                "target-not-preregistered",
                f"target {target!r} was not selected in the preregistered plan",
            )

        attempts = per_target.setdefault(target, [])
        if len(attempts) >= attempt_budget or attempt > attempt_budget:
            raise StoppingRuleViolation(
                "per-target-attempt-budget-exceeded",
                f"target {target!r} exceeds per_target_attempt_budget={attempt_budget}",
            )
        if target in completed_order:
            raise StoppingRuleViolation(
                "attempt-after-target-completed",
                f"target {target!r} is already completed in the preregistered sequence",
            )

        expected_target = allowed[current_index] if current_index < max_targets else None
        if target != expected_target:
            if target in allowed:
                raise StoppingRuleViolation(
                    "target-reorder",
                    f"observed target {target!r} but next preregistered target is {expected_target!r}",
                )
            raise StoppingRuleViolation(
                "target-not-preregistered", f"target {target!r} is not preregistered"
            )

        if attempt != len(attempts) + 1:
            raise StoppingRuleViolation(
                "attempt-sequence-invalid",
                f"target {target!r} attempt {attempt} is out of sequence (expected {len(attempts) + 1})",
            )
        attempts.append(outcome)
        observed_attempts += 1

        if outcome == "success":
            target_status[target] = "success"
            completed_order.append(target)
            completed_successes += 1
            current_index += 1
        elif len(attempts) >= attempt_budget:
            target_status[target] = "failure"
            completed_order.append(target)
            completed_failures += 1
            current_index += 1

        if len(completed_order) > max_targets:
            raise StoppingRuleViolation(
                "plan-extension",
                f"completed targets {len(completed_order)} exceed target budget {max_targets}",
            )

        if target_status.get(target) in ("success", "failure"):
            decision = checkpoint_decision(len(completed_order))
            if decision is not None:
                stopped_decision = decision
                # A caller-requested stop must be the preregistered checkpoint
                # that actually triggered, never an arbitrary later/earlier one.
                if (
                    requested_stop_checkpoint is not None
                    and requested_stop_checkpoint != decision["checkpoint"]
                ):
                    raise StoppingRuleViolation(
                        "checkpoint-not-preregistered",
                        f"requested stop checkpoint {requested_stop_checkpoint} does not match "
                        f"triggered preregistered checkpoint {decision['checkpoint']}",
                    )

    if stopped_decision is not None:
        decision = stopped_decision["decision"]
        reason = stopped_decision["reason"]
        checkpoint = stopped_decision["checkpoint"]
    elif requested_stop_checkpoint is not None:
        if requested_stop_checkpoint > len(completed_order):
            raise StoppingRuleViolation(
                "checkpoint-not-reached",
                f"requested stop checkpoint {requested_stop_checkpoint} has not been reached "
                f"(completed targets={len(completed_order)})",
            )
        if requested_stop_checkpoint != len(completed_order):
            raise StoppingRuleViolation(
                "stop-criterion-not-met",
                f"requested stop checkpoint {requested_stop_checkpoint} does not match current "
                f"completed target count {len(completed_order)}",
            )
        raise StoppingRuleViolation(
            "stop-criterion-not-met",
            f"requested stop at preregistered checkpoint {requested_stop_checkpoint} "
            "has no met success/refusal criterion",
        )
    elif len(completed_order) >= max_targets:
        decision = DECISION_STOP_EXHAUSTED
        reason = "target-budget-exhausted"
        checkpoint = None
    else:
        decision = DECISION_CONTINUE
        if len(completed_order) == 0 and not observations:
            reason = "no-observations-yet"
        elif current_index < max_targets and per_target.get(allowed[current_index]):
            reason = "target-attempts-remaining"
        elif len(completed_order) > 0:
            reason = "below-preregistered-checkpoint-criteria"
        else:
            reason = "targets-remaining"
        checkpoint = None

    confidence = norm["confidence_level"]
    completed_rate = wilson_interval(completed_successes, len(completed_order), confidence)
    result: dict[str, Any] = {
        "schema": DECISION_SCHEMA,
        "rule_id": norm["rule_id"],
        "decision": decision,
        "reason": reason,
        "completed_targets": len(completed_order),
        "completed_successes": completed_successes,
        "completed_failures": completed_failures,
        "observed_attempts": observed_attempts,
        "target_budget": max_targets,
        "per_target_attempt_budget": attempt_budget,
        "completed_target_rate": completed_rate,
        "checkpoint": checkpoint,
        "requested_stop_checkpoint": requested_stop_checkpoint,
    }
    if checkpoint is not None:
        result["checkpoint_rate"] = wilson_interval(
            completed_successes, len(completed_order), confidence
        )
    return result


def checkpoint_wilson(
    rule: Any,
    checkpoint: Any,
    k: Any,
    n: Any = None,
    confidence: Any = None,
) -> dict[str, Any]:
    """Return the Wilson interval for a rate at a preregistered checkpoint.

    ``checkpoint`` is the number of completed targets and must appear in the
    plan's preregistered checkpoints.  ``n`` defaults to ``checkpoint`` (the
    denominator is completed targets), but an explicit ``n`` may be given only
    when it is positive and consistent with the checkpoint; ``n=0`` remains the
    explicit ``no_trials`` undefined result.  This helper makes it impossible to
    report a rate ``k/n`` at a checkpoint that was not preregistered.
    """
    norm = validate_rule(rule)
    if isinstance(checkpoint, bool) or not isinstance(checkpoint, int):
        raise StoppingRuleViolation(
            "checkpoint-not-preregistered", f"checkpoint must be an integer, got {checkpoint!r}"
        )
    _checkpoint_by_after(norm, checkpoint)
    trials = checkpoint if n is None else n
    conf = norm["confidence_level"] if confidence is None else confidence
    interval = wilson_interval(k, trials, conf)
    return {
        "schema": "tekmerion.checkpoint-wilson-interval/v1",
        "rule_id": norm["rule_id"],
        "preregistered_checkpoint": True,
        "checkpoint": checkpoint,
        "interval": interval,
    }


# ---------------------------------------------------------------------------
# Protocol template for future reserve-spend preregistrations
# ---------------------------------------------------------------------------


def validate_protocol(protocol: Any) -> dict[str, Any]:
    """Validate the machine-readable sequential-stopping protocol template."""
    if not isinstance(protocol, dict):
        raise StoppingRuleViolation("invalid-protocol", "protocol must be a JSON object")
    if protocol.get("schema") != PROTOCOL_SCHEMA:
        raise StoppingRuleViolation(
            "invalid-protocol",
            f"protocol schema must be {PROTOCOL_SCHEMA!r}, got {protocol.get('schema')!r}",
        )
    if not _is_nonempty_str(protocol.get("rule_id")):
        raise StoppingRuleViolation("invalid-protocol", "rule_id must be a nonempty string")
    if not _is_nonempty_str(protocol.get("governs")):
        raise StoppingRuleViolation("invalid-protocol", "governs must be a nonempty string")
    if protocol.get("retroactive") is not False:
        raise StoppingRuleViolation(
            "invalid-protocol", "retroactive must be false; the protocol does not change anchored attempts"
        )

    max_targets = protocol.get("max_targets_per_sequence")
    if isinstance(max_targets, bool) or not isinstance(max_targets, int) or max_targets < 1:
        raise StoppingRuleViolation(
            "invalid-protocol", "max_targets_per_sequence must be a positive integer"
        )
    attempt_budget = protocol.get("per_target_attempt_budget")
    if (
        isinstance(attempt_budget, bool)
        or not isinstance(attempt_budget, int)
        or attempt_budget < 1
    ):
        raise StoppingRuleViolation(
            "invalid-protocol", "per_target_attempt_budget must be a positive integer"
        )

    selection = protocol.get("target_selection")
    if not isinstance(selection, dict):
        raise StoppingRuleViolation("invalid-protocol", "target_selection must be an object")
    required_selection = {
        "must_be_fixed_in_advance": True,
        "reordering_allowed": False,
        "post_result_selection_allowed": False,
        "fixed_target_budget_requires_fixed_order_pool": True,
    }
    for key, required in required_selection.items():
        if selection.get(key) is not required:
            raise StoppingRuleViolation(
                "invalid-protocol", f"target_selection.{key} must be {required!r}"
            )
    modes = selection.get("allowed_modes")
    if not isinstance(modes, list) or not modes or any(m not in VALID_TARGET_MODES for m in modes):
        raise StoppingRuleViolation(
            "invalid-protocol",
            f"target_selection.allowed_modes must be a nonempty subset of {VALID_TARGET_MODES}",
        )

    checkpoints = _validate_checkpoints(protocol.get("checkpoints"), max_targets)
    policy = _validate_stopping_policy(protocol.get("stopping_policy"))

    reporting = protocol.get("rate_reporting")
    if not isinstance(reporting, dict):
        raise StoppingRuleViolation("invalid-protocol", "rate_reporting must be an object")
    if reporting.get("method") != FORMULA_ID:
        raise StoppingRuleViolation(
            "invalid-protocol", f"rate_reporting.method must be {FORMULA_ID!r}"
        )
    confidence = _require_confidence(reporting.get("confidence_level", DEFAULT_CONFIDENCE))
    if reporting.get("require_interval_on_every_rate") is not True:
        raise StoppingRuleViolation(
            "invalid-protocol", "rate_reporting.require_interval_on_every_rate must be true"
        )
    if reporting.get("zero_trials_policy") != "explicit-undefined-no-interval":
        raise StoppingRuleViolation(
            "invalid-protocol",
            "rate_reporting.zero_trials_policy must be 'explicit-undefined-no-interval'",
        )

    return {
        "schema": PROTOCOL_SCHEMA,
        "rule_id": protocol["rule_id"],
        "governs": protocol["governs"],
        "retroactive": False,
        "max_targets_per_sequence": max_targets,
        "per_target_attempt_budget": attempt_budget,
        "allowed_modes": list(modes),
        "checkpoints": checkpoints,
        "stopping_policy": policy,
        "confidence_level": confidence,
    }


def load_protocol(path: str | Path) -> dict[str, Any]:
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise StoppingRuleViolation("invalid-protocol", f"cannot read protocol JSON: {exc}") from exc
    return data


def protocol_to_rule(protocol: Any, targets: Any) -> dict[str, Any]:
    """Instantiate a concrete ``fixed_ordered_list`` plan from the protocol.

    The target list is fixed here, before any observations.  It must not exceed
    ``max_targets_per_sequence``; attempts, checkpoints and stopping policy come
    from the protocol, so a future preregistration cannot extend or loosen them.
    """
    norm = validate_protocol(protocol)
    target_list = _validate_unique_str_list(targets, "targets")
    if len(target_list) > norm["max_targets_per_sequence"]:
        raise StoppingRuleViolation(
            "plan-extension",
            f"target list length {len(target_list)} exceeds protocol "
            f"max_targets_per_sequence={norm['max_targets_per_sequence']}",
        )
    checkpoints = [cp for cp in norm["checkpoints"] if cp["after_targets"] <= len(target_list)]
    if not checkpoints:
        raise StoppingRuleViolation(
            "invalid-plan",
            f"no protocol checkpoint is reachable with {len(target_list)} target(s)",
        )
    rule = {
        "schema": RULE_SCHEMA,
        "rule_id": f"{norm['rule_id']}:{len(target_list)}-targets",
        "target_mode": "fixed_ordered_list",
        "targets": target_list,
        "per_target_attempt_budget": norm["per_target_attempt_budget"],
        "checkpoints": [dict(cp) for cp in checkpoints],
        "stopping_policy": dict(norm["stopping_policy"]),
        "confidence_level": norm["confidence_level"],
    }
    validate_rule(rule)
    return rule


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _canonical_json(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False)


def _read_json(path: str) -> Any:
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Wilson intervals and sequential stopping rule")
    sub = parser.add_subparsers(dest="command", required=True)

    p_w = sub.add_parser("wilson", help="compute a Wilson interval for k/n")
    p_w.add_argument("k", type=int)
    p_w.add_argument("n", type=int)
    p_w.add_argument("--confidence", type=float, default=DEFAULT_CONFIDENCE)
    p_w.add_argument("--z", type=float, default=None)
    p_w.add_argument("--pretty", action="store_true", help="indent output (still sorted)")

    p_e = sub.add_parser("evaluate", help="evaluate observations against a preregistered plan")
    p_e.add_argument("--rule", required=True)
    p_e.add_argument("--observations", required=True)
    p_e.add_argument("--requested-stop", type=int, default=None)
    p_e.add_argument("--pretty", action="store_true")

    p_c = sub.add_parser("checkpoint", help="Wilson interval for a preregistered checkpoint")
    p_c.add_argument("--rule", required=True)
    p_c.add_argument("--checkpoint", type=int, required=True)
    p_c.add_argument("--k", type=int, required=True)
    p_c.add_argument("--n", type=int, default=None)
    p_c.add_argument("--confidence", type=float, default=None)
    p_c.add_argument("--pretty", action="store_true")

    p_p = sub.add_parser("validate-protocol", help="validate a protocol template and summarize it")
    p_p.add_argument("--protocol", required=True)
    p_p.add_argument("--pretty", action="store_true")

    args = parser.parse_args(argv)

    def emit(obj: Any, pretty: bool) -> None:
        if pretty:
            print(json.dumps(obj, sort_keys=True, indent=2, ensure_ascii=True, allow_nan=False))
        else:
            print(_canonical_json(obj))

    try:
        if args.command == "wilson":
            emit(wilson_interval(args.k, args.n, args.confidence, z=args.z), args.pretty)
            return 0
        if args.command == "evaluate":
            rule = load_rule(args.rule)
            observations = _read_json(args.observations)
            decision = evaluate(
                rule, observations, requested_stop_checkpoint=args.requested_stop
            )
            emit({"ok": True, **decision}, args.pretty)
            return 0
        if args.command == "checkpoint":
            rule = load_rule(args.rule)
            out = checkpoint_wilson(
                rule,
                args.checkpoint,
                args.k,
                args.n,
                args.confidence,
            )
            emit(out, args.pretty)
            return 0
        if args.command == "validate-protocol":
            protocol = load_protocol(args.protocol)
            norm = validate_protocol(protocol)
            emit(
                {
                    "ok": True,
                    "schema": norm["schema"],
                    "rule_id": norm["rule_id"],
                    "max_targets_per_sequence": norm["max_targets_per_sequence"],
                    "per_target_attempt_budget": norm["per_target_attempt_budget"],
                    "confidence_level": norm["confidence_level"],
                    "checkpoints": norm["checkpoints"],
                },
                args.pretty,
            )
            return 0
    except StoppingRuleViolation as exc:
        emit({"ok": False, "error": exc.as_dict()}, getattr(args, "pretty", False))
        return 2
    except RateStatsError as exc:
        emit({"ok": False, "error": {"code": "invalid-input", "message": str(exc)}}, getattr(args, "pretty", False))
        return 2
    return 1


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
