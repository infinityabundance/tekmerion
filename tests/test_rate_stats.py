#!/usr/bin/env python3
"""Tests for tools/rate_stats.py (T11.117.11).

Standard library only.  No network, HOL, kernel build or human proof file is
opened.  The tests cover published-reference Wilson interval values, symmetry
and clamping, k=0/k=n edge cases, n=0 explicit undefined handling, invalid
inputs, every sequential stopping-rule decision path, fail-closed adversarial
plans/observations, checkpoint Wilson intervals, the committed protocol
template, and deterministic CLI output.

Reference formula: Wilson score interval (E. B. Wilson, "Probable Inference,
the Law of Succession, and Statistical Inference", Journal of the American
Statistical Association 22(158):209-212, 1927; see also R. G. Newcombe,
"Interval estimation for a binomial proportion", Statistical Science
13(2):101-133, 1998).  At 95% confidence z = Phi^{-1}(0.975) =
1.959963984540054:

    k=5, n=10: centre = 0.5, half = 0.263406909487
               -> (0.236593, 0.763407)
    k=0, n=10: high = z^2 / (n + z^2) = 3.841458820694 / 13.841458820694
               = 0.277532799863 -> (0.0, 0.277533)
    k=10, n=10: low = 1 - 0.277532799863 = 0.722467200137 -> (0.722467, 1.0)
    k=20, n=20: low = 0.838874841947 -> (0.838875, 1.0)
    k=91, n=100: -> (0.837738, 0.951927)

Run:
    python3 -m pytest tests/test_rate_stats.py -q
    python3 -m unittest tests.test_rate_stats -v
"""

from __future__ import annotations

import copy
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "rate_stats.py"
PROTOCOL = REPO / "research" / "sealed" / "sequential-stopping-rule.json"


def load_tool():
    spec = importlib.util.spec_from_file_location("rate_stats_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    sys.modules["rate_stats_tool"] = module
    spec.loader.exec_module(module)
    return module


rs = load_tool()


def base_rule():
    return {
        "schema": rs.RULE_SCHEMA,
        "rule_id": "test-plan-v1",
        "target_mode": "fixed_ordered_list",
        "targets": ["T1", "T2", "T3"],
        "per_target_attempt_budget": 1,
        "checkpoints": [
            {"after_targets": 2, "stop_success_if_successes_at_least": 2,
             "stop_refusal_if_failures_at_least": 2},
            {"after_targets": 3, "stop_success_if_successes_at_least": 2,
             "stop_refusal_if_failures_at_least": 2},
        ],
        "stopping_policy": dict(rs.STOPPING_POLICY_KEYS),
        "confidence_level": 0.95,
    }


def obs(target, outcome, attempt=1):
    return {"target": target, "attempt": attempt, "outcome": outcome}


class WilsonReferenceTests(unittest.TestCase):
    def test_reference_five_of_ten(self):
        # Wilson score, z=1.959963984540054: centre 0.5, half 0.263406909487.
        r = rs.wilson_interval(5, 10)
        self.assertEqual(r["k"], 5)
        self.assertEqual(r["n"], 10)
        self.assertEqual(r["estimate"], 0.5)
        self.assertAlmostEqual(r["z"], 1.959963984540054, places=11)
        self.assertAlmostEqual(r["low"], 0.236593, places=6)
        self.assertAlmostEqual(r["high"], 0.763407, places=6)
        self.assertTrue(r["defined"])
        self.assertIsNone(r["reason"])

    def test_reference_zero_successes(self):
        # high = z^2/(n+z^2) = 3.841458820694/13.841458820694 = 0.277532799863.
        r = rs.wilson_interval(0, 10)
        self.assertEqual(r["estimate"], 0.0)
        self.assertEqual(r["low"], 0.0)
        self.assertAlmostEqual(r["high"], 0.277532799863, places=9)
        self.assertGreater(r["high"], 0.0)  # not degenerate at 0

    def test_reference_all_successes(self):
        # mirror of k=0: 1 - 0.277532799863 = 0.722467200137.
        r = rs.wilson_interval(10, 10)
        self.assertEqual(r["estimate"], 1.0)
        self.assertAlmostEqual(r["low"], 0.722467200137, places=9)
        self.assertEqual(r["high"], 1.0)
        self.assertLess(r["low"], 1.0)  # not degenerate at 1

    def test_reference_twenty_of_twenty(self):
        r = rs.wilson_interval(20, 20)
        self.assertAlmostEqual(r["low"], 0.838875, places=6)
        self.assertEqual(r["high"], 1.0)

    def test_reference_91_of_100(self):
        r = rs.wilson_interval(91, 100)
        self.assertEqual(r["estimate"], 0.91)
        self.assertAlmostEqual(r["low"], 0.837738, places=6)
        self.assertAlmostEqual(r["high"], 0.951927, places=6)

    def test_reference_246_of_279(self):
        r = rs.wilson_interval(246, 279)
        self.assertAlmostEqual(r["estimate"], 0.881720430108, places=12)
        self.assertAlmostEqual(r["low"], 0.838545194689, places=12)
        self.assertAlmostEqual(r["high"], 0.914526865143, places=12)

    def test_confidence_levels_widen_with_confidence(self):
        r90 = rs.wilson_interval(5, 10, 0.90)
        r95 = rs.wilson_interval(5, 10, 0.95)
        r99 = rs.wilson_interval(5, 10, 0.99)
        self.assertLess(r95["low"], r90["low"])
        self.assertGreater(r95["high"], r90["high"])
        self.assertLess(r99["low"], r90["low"])
        self.assertGreater(r99["high"], r90["high"])

    def test_explicit_z_and_default_agree(self):
        z = rs.normal_quantile(0.95)
        a = rs.wilson_interval(91, 100)
        b = rs.wilson_interval(91, 100, z=z)
        self.assertEqual(a["low"], b["low"])
        self.assertEqual(a["high"], b["high"])
        self.assertEqual(a["estimate"], b["estimate"])


class WilsonPropertiesTests(unittest.TestCase):
    def test_symmetry_k_and_n_minus_k(self):
        for k, n in [(0, 10), (1, 10), (5, 10), (9, 10), (10, 10), (246, 279), (91, 100)]:
            lo = rs.wilson_interval(k, n)
            hi = rs.wilson_interval(n - k, n)
            self.assertAlmostEqual(lo["low"], round(1.0 - hi["high"], rs.ROUND_DIGITS), places=10)
            self.assertAlmostEqual(lo["high"], round(1.0 - hi["low"], rs.ROUND_DIGITS), places=10)

    def test_interval_contains_estimate_and_is_clamped(self):
        for k, n in [(0, 1), (0, 100), (1, 100), (279, 898), (246, 279), (20, 20), (100, 100)]:
            for conf in (0.5, 0.8, 0.95, 0.999999):
                r = rs.wilson_interval(k, n, conf)
                self.assertGreaterEqual(r["low"], 0.0)
                self.assertLessEqual(r["high"], 1.0)
                self.assertLessEqual(r["low"], r["estimate"])
                self.assertLessEqual(r["estimate"], r["high"])

    def test_huge_z_still_clamped(self):
        r = rs.wilson_interval(1, 2, z=1e6)
        self.assertGreaterEqual(r["low"], 0.0)
        self.assertLessEqual(r["high"], 1.0)

    def test_deterministic_output(self):
        self.assertEqual(rs.wilson_interval(91, 100), rs.wilson_interval(91, 100))

    def test_zero_trials_is_explicitly_undefined(self):
        r = rs.wilson_interval(0, 0)
        self.assertFalse(r["defined"])
        self.assertEqual(r["reason"], "no_trials")
        self.assertIsNone(r["estimate"])
        self.assertIsNone(r["low"])
        self.assertIsNone(r["high"])


class WilsonInvalidInputTests(unittest.TestCase):
    def assert_invalid(self, *args, **kwargs):
        with self.assertRaises(rs.InvalidInput):
            rs.wilson_interval(*args, **kwargs)

    def test_negative_n(self):
        self.assert_invalid(0, -1)

    def test_negative_k(self):
        self.assert_invalid(-1, 10)

    def test_k_greater_than_n(self):
        self.assert_invalid(11, 10)
        self.assert_invalid(1, 0)

    def test_non_integer_and_bool_counts(self):
        self.assert_invalid(1.0, 10)
        self.assert_invalid(True, 1)
        self.assert_invalid(0, False)

    def test_confidence_outside_open_unit_interval(self):
        for conf in (0, 0.0, 1, 1.0, -0.1, 1.1, float("nan"), float("inf")):
            self.assert_invalid(1, 2, conf)

    def test_confidence_bool_rejected(self):
        self.assert_invalid(1, 2, True)

    def test_non_finite_or_negative_z_rejected(self):
        for z in (float("nan"), float("inf"), float("-inf"), -1.0, True):
            self.assert_invalid(1, 2, z=z)

    def test_zero_z_allowed_and_degenerate_but_valid(self):
        r = rs.wilson_interval(1, 2, z=0.0)
        self.assertTrue(r["defined"])
        self.assertEqual(r["low"], 0.5)
        self.assertEqual(r["high"], 0.5)


class SequentialDecisionTests(unittest.TestCase):
    def test_continue_with_no_observations(self):
        out = rs.evaluate(base_rule(), [])
        self.assertEqual(out["decision"], "continue")
        self.assertEqual(out["reason"], "no-observations-yet")
        self.assertEqual(out["completed_targets"], 0)
        self.assertFalse(out["completed_target_rate"]["defined"])

    def test_continue_below_checkpoint_criteria(self):
        out = rs.evaluate(base_rule(), [obs("T1", "success")])
        self.assertEqual(out["decision"], "continue")
        self.assertEqual(out["completed_targets"], 1)
        self.assertTrue(out["completed_target_rate"]["defined"])
        self.assertAlmostEqual(out["completed_target_rate"]["low"], 0.206549314377, places=9)

    def test_continue_mixed_first_two_then_third_decides(self):
        out = rs.evaluate(base_rule(), [obs("T1", "success"), obs("T2", "failure")])
        self.assertEqual(out["decision"], "continue")
        self.assertEqual(out["completed_successes"], 1)
        self.assertEqual(out["completed_failures"], 1)
        stopped = rs.evaluate(
            base_rule(),
            [obs("T1", "success"), obs("T2", "failure"), obs("T3", "success")],
        )
        self.assertEqual(stopped["decision"], "stop-success-with-preregistered-evidence")
        self.assertEqual(stopped["checkpoint"], 3)

    def test_stop_success_at_preregistered_checkpoint(self):
        out = rs.evaluate(base_rule(), [obs("T1", "success"), obs("T2", "success")])
        self.assertEqual(out["decision"], "stop-success-with-preregistered-evidence")
        self.assertEqual(out["reason"], "checkpoint-success-criterion-met")
        self.assertEqual(out["checkpoint"], 2)
        self.assertEqual(out["checkpoint_rate"]["k"], 2)
        self.assertEqual(out["checkpoint_rate"]["n"], 2)
        self.assertLess(out["checkpoint_rate"]["low"], 1.0)

    def test_stop_refusal_at_preregistered_checkpoint(self):
        out = rs.evaluate(base_rule(), [obs("T1", "failure"), obs("T2", "failure")])
        self.assertEqual(out["decision"], "stop-refusal")
        self.assertEqual(out["reason"], "checkpoint-refusal-criterion-met")
        self.assertEqual(out["checkpoint"], 2)
        self.assertEqual(out["completed_failures"], 2)

    def test_stop_exhausted_without_trigger(self):
        rule = base_rule()
        rule["checkpoints"] = [
            {"after_targets": 3, "stop_success_if_successes_at_least": 3,
             "stop_refusal_if_failures_at_least": 3}
        ]
        out = rs.evaluate(
            rule,
            [obs("T1", "success"), obs("T2", "failure"), obs("T3", "success")],
        )
        self.assertEqual(out["decision"], "stop-exhausted")
        self.assertEqual(out["reason"], "target-budget-exhausted")
        self.assertEqual(out["completed_targets"], 3)
        self.assertIsNone(out["checkpoint"])

    def test_multi_attempt_budget_continue_then_complete(self):
        rule = base_rule()
        rule["per_target_attempt_budget"] = 2
        rule["checkpoints"] = [
            {"after_targets": 3, "stop_success_if_successes_at_least": 1}
        ]
        out = rs.evaluate(rule, [obs("T1", "failure", attempt=1)])
        self.assertEqual(out["decision"], "continue")
        self.assertEqual(out["reason"], "target-attempts-remaining")
        out2 = rs.evaluate(
            rule, [obs("T1", "failure", attempt=1), obs("T1", "success", attempt=2)]
        )
        self.assertEqual(out2["decision"], "continue")
        self.assertEqual(out2["completed_targets"], 1)
        self.assertEqual(out2["observed_attempts"], 2)

    def test_multi_attempt_exhausted_target_counts_failure(self):
        rule = base_rule()
        rule["per_target_attempt_budget"] = 2
        rule["checkpoints"] = [
            {"after_targets": 3, "stop_refusal_if_failures_at_least": 1}
        ]
        out = rs.evaluate(
            rule, [obs("T1", "failure", attempt=1), obs("T1", "failure", attempt=2)]
        )
        self.assertEqual(out["decision"], "continue")  # checkpoint at 3 not reached
        self.assertEqual(out["completed_failures"], 1)

    def test_fixed_target_budget_mode(self):
        rule = {
            "schema": rs.RULE_SCHEMA,
            "rule_id": "budget-plan-v1",
            "target_mode": "fixed_target_budget",
            "target_pool": ["A", "B", "C", "D"],
            "target_budget": 2,
            "per_target_attempt_budget": 1,
            "checkpoints": [
                {"after_targets": 2, "stop_success_if_successes_at_least": 2}
            ],
            "stopping_policy": dict(rs.STOPPING_POLICY_KEYS),
        }
        out = rs.evaluate(rule, [obs("A", "success"), obs("B", "success")])
        self.assertEqual(out["decision"], "stop-success-with-preregistered-evidence")
        self.assertEqual(out["target_budget"], 2)


class SequentialAdversarialTests(unittest.TestCase):
    def assert_violation(self, code, rule, observations, **kwargs):
        with self.assertRaises(rs.StoppingRuleViolation) as ctx:
            rs.evaluate(rule, observations, **kwargs)
        self.assertEqual(ctx.exception.code, code, ctx.exception)

    def test_extension_beyond_fixed_list_refused(self):
        rule = base_rule()
        rule["checkpoints"] = [
            {"after_targets": 3, "stop_success_if_successes_at_least": 3}
        ]
        observations = [obs("T1", "success"), obs("T2", "failure"), obs("T3", "failure"), obs("T4", "success")]
        self.assert_violation("plan-extension", rule, observations)

    def test_extension_beyond_target_budget_refused(self):
        rule = {
            "schema": rs.RULE_SCHEMA,
            "rule_id": "budget-plan-v1",
            "target_mode": "fixed_target_budget",
            "target_pool": ["A", "B", "C", "D"],
            "target_budget": 2,
            "per_target_attempt_budget": 1,
            "checkpoints": [
                {"after_targets": 2, "stop_refusal_if_failures_at_least": 2}
            ],
            "stopping_policy": dict(rs.STOPPING_POLICY_KEYS),
        }
        self.assert_violation("plan-extension", rule, [obs("A", "success"), obs("B", "failure"), obs("C", "success")])

    def test_target_selected_after_results_refused(self):
        self.assert_violation(
            "target-not-preregistered",
            base_rule(),
            [obs("T1", "success"), obs("Z9", "success")],
        )

    def test_target_reordering_refused(self):
        self.assert_violation("target-reorder", base_rule(), [obs("T2", "success")])
        self.assert_violation("target-reorder", base_rule(), [obs("T2", "success"), obs("T1", "success")])

    def test_attempt_after_target_completed_refused(self):
        rule = base_rule()
        rule["per_target_attempt_budget"] = 2
        self.assert_violation(
            "attempt-after-target-completed",
            rule,
            [obs("T1", "success"), obs("T1", "success")],
        )

    def test_per_target_attempt_budget_exceeded_refused(self):
        rule = base_rule()
        rule["per_target_attempt_budget"] = 1
        self.assert_violation(
            "per-target-attempt-budget-exceeded",
            rule,
            [obs("T1", "failure", attempt=1), obs("T1", "failure", attempt=2)],
        )
        # also a second attempt after the target already succeeded
        self.assert_violation(
            "per-target-attempt-budget-exceeded",
            rule,
            [obs("T1", "success", attempt=1), obs("T1", "success", attempt=2)],
        )

    def test_attempt_sequence_must_be_sequential(self):
        rule = base_rule()
        rule["per_target_attempt_budget"] = 3
        self.assert_violation(
            "attempt-sequence-invalid",
            rule,
            [obs("T1", "failure", attempt=2)],
        )

    def test_continue_after_deterministic_stop_refused(self):
        observations = [
            obs("T1", "success"),
            obs("T2", "success"),
            obs("T3", "success"),
        ]
        self.assert_violation("continued-after-stop", base_rule(), observations)

    def test_stop_at_unpreregistered_checkpoint_refused(self):
        self.assert_violation(
            "checkpoint-not-preregistered",
            base_rule(),
            [obs("T1", "success")],
            requested_stop_checkpoint=1,
        )
        self.assert_violation(
            "checkpoint-not-preregistered",
            base_rule(),
            [obs("T1", "success"), obs("T2", "success")],
            requested_stop_checkpoint=1,
        )

    def test_requested_stop_checkpoint_not_reached_or_not_met(self):
        self.assert_violation(
            "checkpoint-not-reached",
            base_rule(),
            [obs("T1", "success")],
            requested_stop_checkpoint=2,
        )
        rule = base_rule()
        rule["checkpoints"] = [
            {"after_targets": 2, "stop_success_if_successes_at_least": 2,
             "stop_refusal_if_failures_at_least": 2}
        ]
        self.assert_violation(
            "stop-criterion-not-met",
            rule,
            [obs("T1", "success"), obs("T2", "failure")],
            requested_stop_checkpoint=2,
        )

    def test_requested_stop_checkpoint_in_plan_and_met_allowed(self):
        out = rs.evaluate(
            base_rule(),
            [obs("T1", "success"), obs("T2", "success")],
            requested_stop_checkpoint=2,
        )
        self.assertEqual(out["decision"], "stop-success-with-preregistered-evidence")
        self.assertEqual(out["requested_stop_checkpoint"], 2)
        self.assertEqual(out["checkpoint"], 2)

    def test_invalid_observation_shapes_refused(self):
        self.assert_violation("attempt-sequence-invalid", base_rule(), [{"target": "T1"}])
        self.assert_violation("invalid-observation", base_rule(), [obs("T1", "maybe")])
        self.assert_violation("invalid-observation", base_rule(), [{"target": "T1", "attempt": 1, "outcome": "success", "extra": 1}])
        self.assert_violation("attempt-sequence-invalid", base_rule(), [obs("T1", "success", attempt=0)])
        self.assert_violation("attempt-sequence-invalid", base_rule(), [obs("T1", "success", attempt=True)])


class PlanValidationTests(unittest.TestCase):
    def assert_plan_code(self, code, rule):
        with self.assertRaises(rs.StoppingRuleViolation) as ctx:
            rs.validate_rule(rule)
        self.assertEqual(ctx.exception.code, code, ctx.exception)

    def test_base_rule_valid(self):
        norm = rs.validate_rule(base_rule())
        self.assertEqual(norm["target_budget"], 3)
        self.assertEqual(norm["allowed_targets"], ["T1", "T2", "T3"])

    def test_post_hoc_extension_policy_refused(self):
        for key, code in [
            ("allow_extension_beyond_budget", "plan-allows-extension"),
            ("allow_target_reordering", "plan-allows-reordering"),
            ("allow_post_hoc_checkpoint", "plan-allows-post-hoc-checkpoint"),
            ("allow_target_selection_after_results", "plan-allows-post-result-selection"),
            ("stop_on_first_preregistered_trigger", "plan-allows-continuation-after-trigger"),
        ]:
            rule = base_rule()
            rule["stopping_policy"][key] = not rule["stopping_policy"][key]
            self.assert_plan_code(code, rule)

    def test_missing_or_unknown_policy_field_refused(self):
        rule = base_rule()
        del rule["stopping_policy"]["allow_extension_beyond_budget"]
        self.assert_plan_code("invalid-plan", rule)
        rule = base_rule()
        rule["stopping_policy"]["extra"] = False
        self.assert_plan_code("invalid-plan", rule)

    def test_bad_target_lists_refused(self):
        for targets in ([], ["T1", "T1"], [""], "T1"):
            rule = base_rule()
            rule["targets"] = targets
            self.assert_plan_code("invalid-plan", rule)

    def test_conflicting_modes_refused(self):
        rule = base_rule()
        rule["target_budget"] = 3
        self.assert_plan_code("invalid-plan", rule)
        rule2 = {
            "schema": rs.RULE_SCHEMA,
            "rule_id": "x",
            "target_mode": "fixed_target_budget",
            "target_pool": ["A", "B"],
            "target_budget": 3,
            "per_target_attempt_budget": 1,
            "checkpoints": [{"after_targets": 2, "stop_success_if_successes_at_least": 2}],
            "stopping_policy": dict(rs.STOPPING_POLICY_KEYS),
        }
        self.assert_plan_code("invalid-plan", rule2)

    def test_bad_checkpoints_refused(self):
        cases = [
            [],
            [{"after_targets": 0, "stop_success_if_successes_at_least": 1}],
            [{"after_targets": 4, "stop_success_if_successes_at_least": 1}],
            [{"after_targets": 2, "stop_success_if_successes_at_least": 1},
             {"after_targets": 2, "stop_success_if_successes_at_least": 2}],
            [{"after_targets": 2}],
            [{"after_targets": 2, "stop_success_if_successes_at_least": 3}],
        ]
        for cps in cases:
            rule = base_rule()
            rule["checkpoints"] = cps
            self.assert_plan_code("invalid-plan", rule)

    def test_ambiguous_checkpoint_refused(self):
        rule = base_rule()
        rule["checkpoints"] = [
            {"after_targets": 2, "stop_success_if_successes_at_least": 1,
             "stop_refusal_if_failures_at_least": 1}
        ]
        self.assert_plan_code("invalid-plan-ambiguous-checkpoint", rule)

    def test_bad_schema_and_attempt_budget_refused(self):
        rule = base_rule()
        rule["schema"] = "wrong"
        self.assert_plan_code("invalid-plan", rule)
        rule = base_rule()
        rule["per_target_attempt_budget"] = 0
        self.assert_plan_code("invalid-plan", rule)
        rule = base_rule()
        rule["per_target_attempt_budget"] = True
        self.assert_plan_code("invalid-plan", rule)


class CheckpointIntervalTests(unittest.TestCase):
    def test_preregistered_checkpoint_interval(self):
        out = rs.checkpoint_wilson(base_rule(), 2, 1, 2)
        self.assertTrue(out["preregistered_checkpoint"])
        self.assertEqual(out["checkpoint"], 2)
        self.assertEqual(out["interval"]["k"], 1)
        self.assertEqual(out["interval"]["n"], 2)
        self.assertTrue(out["interval"]["defined"])

    def test_default_n_is_checkpoint(self):
        out = rs.checkpoint_wilson(base_rule(), 3, 2)
        self.assertEqual(out["interval"]["n"], 3)
        self.assertLess(out["interval"]["high"], 1.0)

    def test_unpreregistered_checkpoint_refused(self):
        for cp in (0, 1, 4):
            with self.assertRaises(rs.StoppingRuleViolation) as ctx:
                rs.checkpoint_wilson(base_rule(), cp, 1, 2)
            self.assertEqual(ctx.exception.code, "checkpoint-not-preregistered")

    def test_checkpoint_interval_zero_trials_explicit(self):
        out = rs.checkpoint_wilson(base_rule(), 2, 0, 0)
        self.assertFalse(out["interval"]["defined"])
        self.assertIsNone(out["interval"]["low"])


class ProtocolTests(unittest.TestCase):
    def test_committed_protocol_exists_and_validates(self):
        self.assertTrue(PROTOCOL.exists())
        protocol = rs.load_protocol(PROTOCOL)
        norm = rs.validate_protocol(protocol)
        self.assertEqual(norm["schema"], rs.PROTOCOL_SCHEMA)
        self.assertFalse(norm["retroactive"])
        self.assertEqual(norm["per_target_attempt_budget"], 1)
        self.assertLessEqual(norm["max_targets_per_sequence"], 3)
        self.assertEqual(norm["confidence_level"], 0.95)

    def test_protocol_instantiation_and_extension_refusal(self):
        protocol = rs.load_protocol(PROTOCOL)
        max_targets = protocol["max_targets_per_sequence"]
        targets = [f"T{i}" for i in range(1, max_targets + 1)]
        rule = rs.protocol_to_rule(protocol, targets)
        norm = rs.validate_rule(rule)
        self.assertEqual(norm["target_budget"], max_targets)
        self.assertEqual(norm["per_target_attempt_budget"], 1)
        with self.assertRaises(rs.StoppingRuleViolation) as ctx:
            rs.protocol_to_rule(protocol, targets + ["T-extra"])
        self.assertEqual(ctx.exception.code, "plan-extension")

    def test_protocol_rejects_retroactivity_and_missing_interval_requirement(self):
        protocol = copy.deepcopy(rs.load_protocol(PROTOCOL))
        protocol["retroactive"] = True
        with self.assertRaises(rs.StoppingRuleViolation):
            rs.validate_protocol(protocol)
        protocol = copy.deepcopy(rs.load_protocol(PROTOCOL))
        protocol["rate_reporting"]["require_interval_on_every_rate"] = False
        with self.assertRaises(rs.StoppingRuleViolation):
            rs.validate_protocol(protocol)
        protocol = copy.deepcopy(rs.load_protocol(PROTOCOL))
        protocol["target_selection"]["post_result_selection_allowed"] = True
        with self.assertRaises(rs.StoppingRuleViolation):
            rs.validate_protocol(protocol)


class CliTests(unittest.TestCase):
    def run_cli(self, *args):
        return subprocess.run(
            [sys.executable, str(TOOL), *args],
            cwd=str(REPO),
            text=True,
            capture_output=True,
            check=False,
        )

    def test_wilson_cli_deterministic(self):
        a = self.run_cli("wilson", "91", "100")
        b = self.run_cli("wilson", "91", "100")
        self.assertEqual(a.returncode, 0, a.stderr)
        self.assertEqual(a.stdout, b.stdout)
        data = json.loads(a.stdout)
        self.assertEqual(data["k"], 91)
        self.assertEqual(data["n"], 100)
        self.assertTrue(data["defined"])

    def test_wilson_cli_invalid_input_nonzero(self):
        r = self.run_cli("wilson", "11", "10")
        self.assertEqual(r.returncode, 2)
        data = json.loads(r.stdout)
        self.assertFalse(data["ok"])
        self.assertEqual(data["error"]["code"], "invalid-input")

    def test_evaluate_and_validate_protocol_cli(self):
        with tempfile.TemporaryDirectory(prefix="rate-stats-cli-") as td:
            plan = Path(td) / "plan.json"
            observations = Path(td) / "obs.json"
            plan.write_text(json.dumps(base_rule()), encoding="utf-8")
            observations.write_text(
                json.dumps([obs("T1", "success"), obs("T2", "success")]),
                encoding="utf-8",
            )
            r1 = self.run_cli("evaluate", "--rule", str(plan), "--observations", str(observations))
            r2 = self.run_cli("evaluate", "--rule", str(plan), "--observations", str(observations))
            self.assertEqual(r1.returncode, 0, r1.stdout + r1.stderr)
            self.assertEqual(r1.stdout, r2.stdout)
            data = json.loads(r1.stdout)
            self.assertTrue(data["ok"])
            self.assertEqual(data["decision"], "stop-success-with-preregistered-evidence")

            # Fail-closed CLI output for an unpreregistered checkpoint stop.
            bad = self.run_cli(
                "evaluate", "--rule", str(plan), "--observations", str(observations),
                "--requested-stop", "1",
            )
            self.assertEqual(bad.returncode, 2)
            bad_data = json.loads(bad.stdout)
            self.assertFalse(bad_data["ok"])
            self.assertEqual(bad_data["error"]["code"], "checkpoint-not-preregistered")

        proto = self.run_cli("validate-protocol", "--protocol", str(PROTOCOL))
        self.assertEqual(proto.returncode, 0, proto.stdout + proto.stderr)
        pdata = json.loads(proto.stdout)
        self.assertTrue(pdata["ok"])


if __name__ == "__main__":  # pragma: no cover
    unittest.main()
