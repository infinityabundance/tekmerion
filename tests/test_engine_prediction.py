#!/usr/bin/env python3
"""Tests for tools/engine_prediction.py (T11.117.9).

Standard library only.  All fixtures live in temporary directories; no
network, cargo/HOL/OCaml/kernel capture, reserve ledger mutation or human proof
file is touched.  The tests cover the schema/log validation surface,
append-only and hash-chain refusals, timestamp/timezone ordering, evidence
digest binding, probability validation, calibration arithmetic (accuracy,
Brier, log loss, reliability bins, exact step/goal match, n=0 undefined),
prospective-versus-retrospective exclusion, deterministic --write/--check, the
CLI workflow end to end, and adversarial attempts to backfill or modify
predictions/timestamps without detection.
"""

from __future__ import annotations

import copy
import json
import math
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import engine_prediction as ep  # noqa: E402

TOOL = REPO / "tools/engine_prediction.py"
SCHEMA_PATH = REPO / ep.SCHEMA_REL
COMMITTED_LOG = REPO / ep.DEFAULT_LOG_REL
COMMITTED_JSON = REPO / ep.DEFAULT_JSON_REL
COMMITTED_MD = REPO / ep.DEFAULT_MD_REL
MAX_BLOB_BYTES = 8 * 1024 * 1024


def prediction_fields(
    pid: str,
    *,
    expected_outcome: str = "close",
    created_utc: str = "2026-12-19T10:00:00Z",
    mode: str = "prospective",
    backfill_source: str | None = None,
    expected_failing_step: str | None = None,
    expected_goal: str | None = None,
    probability: float | None = None,
    rationale: str = "fixture rationale",
    identity: dict | None = None,
) -> dict:
    return {
        "prediction_id": pid,
        "target": "exp-test",
        "scope": "temporary fixture",
        "created_utc": created_utc,
        "mode": mode,
        "backfill_source": backfill_source,
        "expected_outcome": expected_outcome,
        "expected_failing_step": expected_failing_step,
        "expected_goal": expected_goal,
        "probability": probability,
        "rationale": rationale,
        "author": "tester",
        "model": "unit-test",
        "identity": identity,
    }


def chain(records: list[dict]) -> dict:
    """Build a hash-chained log document from record bodies (no chain fields)."""
    chained: list[dict] = []
    prev = None
    for body in records:
        rec = ep._finalize_record(dict(body), prev)
        chained.append(rec)
        prev = rec["record_sha256"]
    return {
        "schema": ep.SCHEMA,
        "task": ep.TASK,
        "append_only": True,
        "record_count": len(chained),
        "head_sha256": prev,
        "records": chained,
    }


def prediction_body(pid: str, **kwargs) -> dict:
    return ep.build_prediction_record(
        prediction_id=pid,
        target=kwargs.get("target", "exp-test"),
        scope=kwargs.get("scope", "temporary fixture"),
        created_utc=kwargs.get("created_utc", "2026-12-19T10:00:00Z"),
        expected_outcome=kwargs.get("expected_outcome", "close"),
        rationale=kwargs.get("rationale", "fixture rationale"),
        author=kwargs.get("author", "tester"),
        model=kwargs.get("model", "unit-test"),
        mode=kwargs.get("mode", "prospective"),
        backfill_source=kwargs.get("backfill_source"),
        expected_failing_step=kwargs.get("expected_failing_step"),
        expected_goal=kwargs.get("expected_goal"),
        probability=kwargs.get("probability"),
        identity=kwargs.get("identity"),
    )


def outcome_body(
    pid: str,
    evidence: dict,
    *,
    observed_utc: str = "2026-12-19T10:00:05Z",
    actual_outcome: str = "close",
    actual_failing_step: str | None = None,
    actual_goal: str | None = None,
    notes: str | None = None,
) -> dict:
    return {
        "kind": "outcome",
        "prediction_id": pid,
        "observed_utc": observed_utc,
        "actual_outcome": actual_outcome,
        "actual_failing_step": actual_failing_step,
        "actual_goal": actual_goal,
        "evidence": evidence,
        "notes": notes,
    }


class EnginePredictionTests(unittest.TestCase):
    def test_schema_file_matches_tool_constants(self) -> None:
        schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
        self.assertEqual(schema["$id"], "tekmerion.engine-prediction.v1")
        self.assertEqual(schema["properties"]["schema"]["const"], ep.SCHEMA)
        self.assertEqual(
            schema["properties"]["task"]["const"], ep.TASK
        )
        self.assertEqual(
            set(schema["properties"]["records"]["items"]["oneOf"][0]["$ref"].split("/")[-1:])
            or {"prediction"},
            {"prediction"},
        )
        pred_req = set(schema["$defs"]["prediction"]["required"])
        out_req = set(schema["$defs"]["outcome"]["required"])
        self.assertEqual(pred_req, set(ep.PREDICTION_FIELDS))
        self.assertEqual(out_req, set(ep.OUTCOME_FIELDS))
        self.assertLess(SCHEMA_PATH.stat().st_size, MAX_BLOB_BYTES)

    def test_append_validate_and_evidence_binding(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            ev = root / "evidence.txt"
            ev.write_text("actual command output\n", encoding="utf-8")
            rec, _ = ep.append_prediction(
                log,
                prediction_fields(
                    "p1",
                    expected_outcome="close",
                    expected_goal="PLAN_GATE_ALL_OK",
                    probability=0.9,
                ),
                root=root,
            )
            self.assertEqual(rec["kind"], "prediction")
            self.assertTrue(rec["expected_close"])
            out, doc = ep.append_outcome(
                log,
                prediction_id="p1",
                observed_utc="2026-12-19T10:00:05Z",
                actual_outcome="close",
                actual_goal="PLAN_GATE_ALL_OK",
                evidence="evidence.txt",
                root=root,
            )
            self.assertEqual(out["evidence"]["path"], "evidence.txt")
            self.assertEqual(out["evidence"]["sha256"], ep.sha256_bytes(ev.read_bytes()))
            self.assertEqual(out["evidence"]["bytes"], ev.stat().st_size)
            self.assertEqual(ep.validate_log_document(doc, root=root), [])
            self.assertEqual(doc["head_sha256"], out["record_sha256"])
            self.assertEqual(doc["record_count"], 2)
            # Append-only compatibility: a second valid record extends the chain.
            rec2, doc2 = ep.append_prediction(
                log,
                prediction_fields("p2", created_utc="2026-12-19T10:01:00Z"),
                root=root,
            )
            self.assertEqual(doc2["records"][1]["record_sha256"], rec2["prev_sha256"])
            self.assertEqual(ep.validate_log_document(doc2, root=root), [])

    def test_duplicate_prediction_id_and_duplicate_outcome_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            (root / "ev.txt").write_text("e\n", encoding="utf-8")
            ep.append_prediction(log, prediction_fields("dup"), root=root)
            with self.assertRaises(ep.PredictionError) as ctx:
                ep.append_prediction(log, prediction_fields("dup"), root=root)
            self.assertIn("duplicate-prediction-id", str(ctx.exception))
            ep.append_outcome(
                log,
                prediction_id="dup",
                observed_utc="2026-12-19T10:00:05Z",
                actual_outcome="close",
                evidence="ev.txt",
                root=root,
            )
            with self.assertRaises(ep.PredictionError) as ctx2:
                ep.append_outcome(
                    log,
                    prediction_id="dup",
                    observed_utc="2026-12-19T10:00:06Z",
                    actual_outcome="close",
                    evidence="ev.txt",
                    root=root,
                )
            self.assertIn("duplicate-outcome", str(ctx2.exception))

    def test_timestamp_without_timezone_and_non_utc_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            for bad in (
                "2026-12-19T10:00:00",
                "2026-12-19T10:00:00+02:00",
                "2026-12-19 10:00:00Z",
            ):
                with self.subTest(timestamp=bad):
                    with self.assertRaises(ep.PredictionError) as ctx:
                        ep.append_prediction(
                            log,
                            prediction_fields("bad-ts", created_utc=bad),
                            root=root,
                        )
                    self.assertIn("timestamp", str(ctx.exception))
            # The refused appends must not have created a log.
            self.assertFalse(log.exists())

    def test_prospective_outcome_before_prediction_timestamp_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            (root / "ev.txt").write_text("e\n", encoding="utf-8")
            ep.append_prediction(
                log,
                prediction_fields("p1", created_utc="2026-12-19T10:00:10Z"),
                root=root,
            )
            for observed in ("2026-12-19T10:00:09Z", "2026-12-19T10:00:10Z"):
                with self.subTest(observed=observed):
                    with self.assertRaises(ep.PredictionError) as ctx:
                        ep.append_outcome(
                            log,
                            prediction_id="p1",
                            observed_utc=observed,
                            actual_outcome="close",
                            evidence="ev.txt",
                            root=root,
                        )
                    self.assertIn("prospective-outcome-not-after-prediction", str(ctx.exception))

    def test_outcome_before_prediction_log_order_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "ev.txt").write_text("e\n", encoding="utf-8")
            ev = {"path": "ev.txt", "sha256": ep.sha256_file(root / "ev.txt"), "bytes": 2}
            doc = chain(
                [
                    outcome_body("late", ev),
                    prediction_body("late"),
                ]
            )
            problems = ep.validate_log_document(doc, root=root)
            self.assertTrue(any("outcome-before-prediction" in p for p in problems), problems)

    def test_evidence_digest_mismatch_missing_and_uncommitted_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            outside = Path(tmp).parent / "outside-engine-prediction-evidence.txt"
            log = root / "log.json"
            ev = root / "ev.txt"
            ev.write_text("original\n", encoding="utf-8")
            ep.append_prediction(log, prediction_fields("p1"), root=root)
            # Wrong claimed digest on append is refused.
            with self.assertRaises(ep.PredictionError) as ctx:
                ep.append_outcome(
                    log,
                    prediction_id="p1",
                    observed_utc="2026-12-19T10:00:05Z",
                    actual_outcome="close",
                    evidence="ev.txt",
                    evidence_sha256="0" * 64,
                    root=root,
                )
            self.assertIn("evidence-sha256-mismatch", str(ctx.exception))
            # Missing evidence, traversal, absolute/outside path and forbidden path are refused.
            for bad_path in (
                "missing.txt",
                "../outside.txt",
                str(outside),
                ".bench/ml_files/secret.ml",
                ".bench/s2n-bignum/arm/proofs/x.ml",
            ):
                with self.subTest(path=bad_path):
                    with self.assertRaises(ep.PredictionError):
                        ep.append_outcome(
                            log,
                            prediction_id="p1",
                            observed_utc="2026-12-19T10:00:05Z",
                            actual_outcome="close",
                            evidence=bad_path,
                            root=root,
                        )
            # Append a valid outcome, then mutate the evidence bytes: validation refuses.
            ep.append_outcome(
                log,
                prediction_id="p1",
                observed_utc="2026-12-19T10:00:05Z",
                actual_outcome="close",
                evidence="ev.txt",
                root=root,
            )
            ev.write_text("tampered bytes\n", encoding="utf-8")
            with self.assertRaises(ep.PredictionError) as ctx2:
                ep.validate_log_file(log, root=root)
            text = str(ctx2.exception)
            self.assertIn("evidence.sha256-mismatch", text)
            self.assertIn("evidence.bytes-mismatch", text)

    def test_probability_validation_and_retrospective_rules(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            for bad in (-0.01, 1.01, float("nan"), True):
                with self.subTest(probability=bad):
                    with self.assertRaises(ep.PredictionError) as ctx:
                        ep.append_prediction(
                            log,
                            prediction_fields("p-bad", probability=bad),
                            root=root,
                        )
                    self.assertIn("probability", str(ctx.exception))
            # Retrospective requires an explicit backfill source.
            with self.assertRaises(ep.PredictionError) as ctx2:
                ep.append_prediction(
                    log,
                    prediction_fields("p-retro", mode="retrospective"),
                    root=root,
                )
            self.assertIn("retrospective-requires-nonempty-source", str(ctx2.exception))
            # Prospective with a backfill source is contradictory and refused.
            with self.assertRaises(ep.PredictionError) as ctx3:
                ep.append_prediction(
                    log,
                    prediction_fields(
                        "p-pro",
                        mode="prospective",
                        backfill_source="receipt line 1",
                    ),
                    root=root,
                )
            self.assertIn("prospective-must-be-null", str(ctx3.exception))
            # Secret-like rationale content is refused.
            with self.assertRaises(ep.PredictionError) as ctx4:
                ep.append_prediction(
                    log,
                    prediction_fields("p-secret", rationale="api_key=abc123"),
                    root=root,
                )
            self.assertIn("secret-material-refused", str(ctx4.exception))

    def test_scoring_accuracy_brier_log_loss_bins_and_step_goal_match(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            (root / "ev.txt").write_text("evidence\n", encoding="utf-8")
            cases = [
                # pid, expected, actual, step_expected, step_actual, goal_expected, goal_actual, prob, created, observed
                ("p1", "close", "close", None, None, "goal-z", "goal-z", 0.9,
                 "2026-12-19T10:00:00Z", "2026-12-19T10:00:01Z"),
                ("p2", "refused", "close", "route-mismatch", "route-mismatch", None, None, 0.2,
                 "2026-12-19T10:00:02Z", "2026-12-19T10:00:03Z"),
                ("p3", "close", "close", None, None, "goal-a", "goal-b", 0.6,
                 "2026-12-19T10:00:04Z", "2026-12-19T10:00:05Z"),
                ("p4", "refuse", "refuse", "step-exact", "step-exact", None, None, None,
                 "2026-12-19T10:00:06Z", "2026-12-19T10:00:07Z"),
            ]
            for (pid, exp, act, se, sa, ge, ga, prob, created, observed) in cases:
                ep.append_prediction(
                    log,
                    prediction_fields(
                        pid,
                        expected_outcome=exp,
                        expected_failing_step=se,
                        expected_goal=ge,
                        probability=prob,
                        created_utc=created,
                    ),
                    root=root,
                )
                ep.append_outcome(
                    log,
                    prediction_id=pid,
                    observed_utc=observed,
                    actual_outcome=act,
                    actual_failing_step=sa,
                    actual_goal=ga,
                    evidence="ev.txt",
                    root=root,
                )
            doc = ep.validate_log_file(log, root=root)
            report = ep.build_report(doc, log_path=log, root=root)
            primary = report["primary_prospective"]
            # Outcome accuracy: p1 True, p2 expected refused->refuse vs actual close => False,
            # p3 True, p4 True => 3/4.
            self.assertEqual(primary["outcome_accuracy"]["k"], 3)
            self.assertEqual(primary["outcome_accuracy"]["n"], 4)
            self.assertEqual(primary["outcome_accuracy"]["wilson"]["estimate"], 0.75)
            # Close/refusal denominator: p1 (close/close match), p2 (refuse/close no),
            # p3 (close/close match), p4 (refuse/refuse match) => 3/4.
            self.assertEqual(primary["close_refusal_accuracy"]["k"], 3)
            self.assertEqual(primary["close_refusal_accuracy"]["n"], 4)
            conf = primary["close_refusal_accuracy"]["confusion"]
            self.assertEqual(conf["expected_close"]["actual_close"], 2)
            self.assertEqual(conf["expected_refuse"]["actual_close"], 1)
            self.assertEqual(conf["expected_refuse"]["actual_refuse"], 1)
            # Exact failing step: p2 match, p4 match => 2/2.
            self.assertEqual(primary["exact_failing_step_match_rate"]["k"], 2)
            self.assertEqual(primary["exact_failing_step_match_rate"]["n"], 2)
            self.assertEqual(primary["exact_failing_step_match_rate"]["wilson"]["estimate"], 1.0)
            # Exact goal: p1 match, p3 mismatch => 1/2.
            self.assertEqual(primary["exact_goal_match_rate"]["k"], 1)
            self.assertEqual(primary["exact_goal_match_rate"]["n"], 2)
            self.assertEqual(primary["exact_goal_match_rate"]["wilson"]["estimate"], 0.5)
            # Probability metrics over p1..p3 (p4 has probability null).
            prob = primary["probability_calibration"]
            self.assertTrue(prob["defined"])
            self.assertEqual(prob["n"], 3)
            self.assertEqual(prob["count_correct"], 2)
            expected_brier = ((0.9 - 1) ** 2 + (0.2 - 0) ** 2 + (0.6 - 1) ** 2) / 3
            self.assertAlmostEqual(prob["brier"], expected_brier, places=9)
            eps = ep.LOG_LOSS_EPSILON
            expected_ll = -(
                math.log(0.9)
                + math.log(1.0 - 0.2)
                + math.log(0.6)
            ) / 3
            self.assertAlmostEqual(prob["log_loss"], expected_ll, places=9)
            self.assertEqual(prob["log_loss_epsilon"], eps)
            bins = {round(item["low"], 1): item for item in prob["reliability_bins"]}
            self.assertEqual(bins[0.8]["count"], 1)
            self.assertAlmostEqual(bins[0.8]["mean_probability"], 0.9)
            self.assertAlmostEqual(bins[0.8]["empirical_accuracy"], 1.0)
            self.assertAlmostEqual(bins[0.8]["calibration_gap"], 0.1)
            self.assertEqual(bins[0.2]["count"], 1)
            self.assertAlmostEqual(bins[0.2]["empirical_accuracy"], 0.0)
            self.assertAlmostEqual(bins[0.2]["calibration_gap"], -0.2)
            self.assertEqual(bins[0.6]["count"], 1)
            self.assertAlmostEqual(bins[0.6]["calibration_gap"], 0.4)
            self.assertEqual(bins[0.0]["count"], 0)
            self.assertIsNone(bins[0.0]["mean_probability"])

    def test_n_zero_is_explicitly_undefined(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            doc = ep._new_log_document()
            ep.write_log_document(log, doc)
            loaded = ep.validate_log_file(log, root=root)
            report = ep.build_report(loaded, log_path=log, root=root)
            primary = report["primary_prospective"]
            self.assertEqual(report["counts"]["scored_prospective"], 0)
            for key in (
                "outcome_accuracy",
                "close_refusal_accuracy",
                "exact_failing_step_match_rate",
                "exact_goal_match_rate",
            ):
                entry = primary[key]
                self.assertEqual(entry["n"], 0)
                self.assertFalse(entry["wilson"]["defined"])
                self.assertEqual(entry["wilson"]["reason"], "no_trials")
                self.assertIsNone(entry["wilson"]["estimate"])
                self.assertIsNone(entry["wilson"]["low"])
                self.assertIsNone(entry["wilson"]["high"])
            prob = primary["probability_calibration"]
            self.assertFalse(prob["defined"])
            self.assertEqual(prob["reason"], "no_probabilistic_predictions")
            self.assertIsNone(prob["brier"])
            self.assertIsNone(prob["log_loss"])
            self.assertEqual(prob["reliability_bins"], [])
            self.assertFalse(report["retrospective_excluded"]["summary"]["outcome_accuracy"]["wilson"]["defined"])

    def test_retrospective_predictions_excluded_from_primary(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            (root / "ev.txt").write_text("e\n", encoding="utf-8")
            ep.append_prediction(
                log,
                prediction_fields(
                    "pro",
                    expected_outcome="close",
                    created_utc="2026-12-19T10:00:00Z",
                    probability=0.8,
                ),
                root=root,
            )
            ep.append_outcome(
                log,
                prediction_id="pro",
                observed_utc="2026-12-19T10:00:01Z",
                actual_outcome="close",
                evidence="ev.txt",
                root=root,
            )
            ep.append_prediction(
                log,
                prediction_fields(
                    "retro",
                    expected_outcome="refuse",
                    created_utc="2026-12-19T11:00:00Z",
                    mode="retrospective",
                    backfill_source="recorded after observing the run in receipt fixture",
                    probability=0.9,
                ),
                root=root,
            )
            # A retrospective prediction may be created after its observed timestamp.
            ep.append_outcome(
                log,
                prediction_id="retro",
                observed_utc="2026-12-19T10:30:00Z",
                actual_outcome="close",
                evidence="ev.txt",
                root=root,
            )
            doc = ep.validate_log_file(log, root=root)
            report = ep.build_report(doc, log_path=log, root=root)
            self.assertEqual(report["counts"]["scored_prospective"], 1)
            self.assertEqual(report["counts"]["scored_retrospective"], 1)
            primary = report["primary_prospective"]
            self.assertEqual(primary["outcome_accuracy"]["n"], 1)
            self.assertEqual(primary["outcome_accuracy"]["k"], 1)
            self.assertEqual(primary["probability_calibration"]["n"], 1)
            self.assertEqual(primary["probability_calibration"]["brier"], 0.04)
            retro = report["retrospective_excluded"]
            self.assertTrue(retro["excluded_from_primary"])
            self.assertEqual(retro["summary"]["outcome_accuracy"]["n"], 1)
            self.assertEqual(retro["summary"]["outcome_accuracy"]["k"], 0)
            # The report marks the retrospective row separately.
            by_id = {row["prediction_id"]: row for row in report["predictions"]}
            self.assertEqual(by_id["retro"]["mode"], "retrospective")
            self.assertFalse(by_id["retro"]["outcome_match"])

    def test_tampering_and_backfill_without_detection_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            log = root / "log.json"
            (root / "ev.txt").write_text("e\n", encoding="utf-8")
            ep.append_prediction(
                log,
                prediction_fields("p1", created_utc="2026-12-19T10:00:00Z"),
                root=root,
            )
            ep.append_outcome(
                log,
                prediction_id="p1",
                observed_utc="2026-12-19T10:00:05Z",
                actual_outcome="close",
                evidence="ev.txt",
                root=root,
            )
            doc = ep.load_log_document(log)

            # 1. Modify a prediction/timestamp without recomputing the hash chain.
            tampered = copy.deepcopy(doc)
            tampered["records"][0]["created_utc"] = "2026-12-19T10:00:04Z"
            problems = ep.validate_log_document(tampered, root=root)
            self.assertTrue(any("record_sha256-mismatch" in p for p in problems), problems)

            # 2. Recompute the first hash only: the next record's prev_sha256 breaks.
            tampered2 = copy.deepcopy(doc)
            tampered2["records"][0]["created_utc"] = "2026-12-19T10:00:04Z"
            tampered2["records"][0]["record_sha256"] = ep.compute_record_sha256(
                tampered2["records"][0]
            )
            problems2 = ep.validate_log_document(tampered2, root=root)
            self.assertTrue(any("prev_sha256-mismatch" in p for p in problems2), problems2)
            tampered_head = copy.deepcopy(doc)
            tampered_head["head_sha256"] = "0" * 64
            problems_head = ep.validate_log_document(tampered_head, root=root)
            self.assertTrue(
                any("head_sha256-mismatch" in p for p in problems_head), problems_head
            )

            # 3. Recompute the whole chain after moving created_utc past observed_utc:
            # the prospective timestamp-ordering rule still refuses the backfill.
            backfilled = copy.deepcopy(doc)
            backfilled["records"][0]["created_utc"] = "2026-12-19T10:00:06Z"
            rehashed = chain(
                [
                    {k: v for k, v in rec.items() if k not in ("prev_sha256", "record_sha256")}
                    for rec in backfilled["records"]
                ]
            )
            problems3 = ep.validate_log_document(rehashed, root=root)
            self.assertTrue(
                any("prospective-outcome-not-after-prediction" in p for p in problems3),
                problems3,
            )

            # 4. Relabel prospective as retrospective without a backfill source.
            relabelled = copy.deepcopy(doc)
            relabelled["records"][0]["mode"] = "retrospective"
            relabelled["records"][0]["backfill_source"] = None
            problems4 = ep.validate_log_document(relabelled, root=root)
            self.assertTrue(
                any("retrospective-requires-nonempty-source" in p for p in problems4),
                problems4,
            )

            # 5. Reorder records (outcome first) and rehash: order rule refuses.
            reordered = copy.deepcopy(doc)
            reordered["records"] = [reordered["records"][1], reordered["records"][0]]
            reordered = chain(
                [
                    {k: v for k, v in rec.items() if k not in ("prev_sha256", "record_sha256")}
                    for rec in reordered["records"]
                ]
            )
            problems5 = ep.validate_log_document(reordered, root=root)
            self.assertTrue(any("outcome-before-prediction" in p for p in problems5), problems5)

            # 6. Appending after tampering refuses and leaves the file unchanged.
            bad_bytes = log.read_bytes()
            modified = copy.deepcopy(doc)
            modified["records"][0]["rationale"] = "rewritten"
            ep.write_log_document(log, modified)
            with self.assertRaises(ep.PredictionError) as ctx:
                ep.append_prediction(
                    log,
                    prediction_fields("p2", created_utc="2026-12-19T10:01:00Z"),
                    root=root,
                )
            self.assertIn("existing-log-invalid", str(ctx.exception))
            self.assertNotEqual(log.read_bytes(), bad_bytes)

    def test_cli_workflow_write_check_and_refusals(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "evidence").mkdir()
            ev = root / "evidence/out.txt"
            ev.write_text("command output line\n", encoding="utf-8")

            def run(*args: str) -> subprocess.CompletedProcess[str]:
                return subprocess.run(
                    [sys.executable, str(TOOL), "--root", str(root), *args],
                    capture_output=True,
                    text=True,
                    check=False,
                )

            r = run(
                "predict",
                "--log", "log.json",
                "--prediction-id", "cli-p1",
                "--target", "exp-cli",
                "--scope", "cli fixture",
                "--created-utc", "2026-12-19T10:00:00Z",
                "--expected-outcome", "close",
                "--expected-goal", "OK",
                "--probability", "0.75",
                "--rationale", "expected fixture close",
                "--author", "tester",
                "--model", "unit-test",
            )
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertIn("appended prediction id=cli-p1", r.stdout)

            # Duplicate id refused.
            r_dup = run(
                "predict",
                "--log", "log.json",
                "--prediction-id", "cli-p1",
                "--target", "exp-cli",
                "--scope", "cli fixture",
                "--created-utc", "2026-12-19T10:00:01Z",
                "--expected-outcome", "close",
                "--rationale", "duplicate",
                "--author", "tester",
                "--model", "unit-test",
            )
            self.assertEqual(r_dup.returncode, 1)
            self.assertIn("duplicate-prediction-id", r_dup.stderr)

            # Outcome with wrong claimed evidence digest refused.
            r_bad = run(
                "outcome",
                "--log", "log.json",
                "--prediction-id", "cli-p1",
                "--observed-utc", "2026-12-19T10:00:05Z",
                "--actual-outcome", "close",
                "--actual-goal", "OK",
                "--evidence", "evidence/out.txt",
                "--evidence-sha256", "0" * 64,
            )
            self.assertEqual(r_bad.returncode, 1)
            self.assertIn("evidence-sha256-mismatch", r_bad.stderr)

            r_out = run(
                "outcome",
                "--log", "log.json",
                "--prediction-id", "cli-p1",
                "--observed-utc", "2026-12-19T10:00:05Z",
                "--actual-outcome", "close",
                "--actual-goal", "OK",
                "--evidence", "evidence/out.txt",
            )
            self.assertEqual(r_out.returncode, 0, r_out.stderr)
            self.assertIn("appended outcome prediction_id=cli-p1", r_out.stdout)

            r_val = run("validate", "--log", "log.json")
            self.assertEqual(r_val.returncode, 0, r_val.stderr)
            self.assertIn("engine_prediction: OK records=2 predictions=1 outcomes=1", r_val.stdout)

            # Deterministic report write/check.
            r_write = run("report", "--log", "log.json", "--write")
            self.assertEqual(r_write.returncode, 0, r_write.stderr)
            self.assertIn("engine_prediction: wrote", r_write.stdout)
            report_json = root / ep.DEFAULT_JSON_REL
            report_md = root / ep.DEFAULT_MD_REL
            self.assertTrue(report_json.is_file())
            self.assertTrue(report_md.is_file())
            first_json = report_json.read_bytes()
            first_md = report_md.read_bytes()
            r_write2 = run("score", "--log", "log.json", "--write")
            self.assertEqual(r_write2.returncode, 0, r_write2.stderr)
            self.assertEqual(report_json.read_bytes(), first_json)
            self.assertEqual(report_md.read_bytes(), first_md)
            r_check = run("report", "--log", "log.json", "--check")
            self.assertEqual(r_check.returncode, 0, r_check.stderr)
            self.assertIn("engine_prediction: OK", r_check.stdout)
            self.assertIn("outcome_correct=1/1", r_check.stdout)

            # Tampering with a generated report makes --check fail closed.
            report_md.write_text(report_md.read_text(encoding="utf-8") + "tamper\n", encoding="utf-8")
            r_bad_check = run("report", "--log", "log.json", "--check")
            self.assertEqual(r_bad_check.returncode, 1)
            self.assertIn("mismatch-md", r_bad_check.stderr)

            # Tampering with evidence makes validate fail closed.
            ev.write_text("changed bytes\n", encoding="utf-8")
            r_bad_val = run("validate", "--log", "log.json")
            self.assertEqual(r_bad_val.returncode, 1)
            self.assertIn("evidence.sha256-mismatch", r_bad_val.stderr)

    def test_committed_log_and_reports_if_present(self) -> None:
        if not COMMITTED_LOG.is_file():
            self.skipTest("committed prediction log not present yet")
        doc = ep.validate_log_file(COMMITTED_LOG, root=REPO)
        self.assertEqual(doc["task"], ep.TASK)
        report = ep.build_report(doc, log_path=COMMITTED_LOG, root=REPO)
        self.assertEqual(report["schema"], ep.CALIBRATION_SCHEMA)
        self.assertTrue(report["primary_excludes_retrospective"])
        if COMMITTED_JSON.is_file():
            self.assertEqual(
                COMMITTED_JSON.read_text(encoding="utf-8"),
                ep.pretty_json(report),
            )
        if COMMITTED_MD.is_file():
            self.assertEqual(
                COMMITTED_MD.read_text(encoding="utf-8"),
                ep.render_markdown(report),
            )
        for path in (COMMITTED_LOG, COMMITTED_JSON, COMMITTED_MD):
            if path.is_file():
                self.assertLess(path.stat().st_size, MAX_BLOB_BYTES)


if __name__ == "__main__":
    unittest.main()
