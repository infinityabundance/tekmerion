#!/usr/bin/env python3
"""Tests for tools/sealed_report.py.

Run from the repository root:

    python3 -m unittest tests.test_sealed_report
"""

from __future__ import annotations

import csv
import hashlib
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "sealed_report.py"
REPORT_JSON = REPO / "research/axis-a/sealed-report.json"
REPORT_MD = REPO / "research/axis-a/sealed-report.md"
PLAN_JSON = REPO / "research/sealed/population3-plan.json"

_SPEC = importlib.util.spec_from_file_location("sealed_report_under_test", TOOL)
sealed_report = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(sealed_report)

INPUTS = (
    "research/axis-a/sealed-results.csv",
    "research/axis-a/sealed-results-population2.csv",
    "research/axis-a/sealed-results-population2-sealedguard2.csv",
    "research/axis-a/sealed-refusals.json",
    "research/sealed/population2/sealed-refusals-sealedguard2.json",
    "research/receipts/xcii481-sealed-pilot.md",
    "research/receipts/xcii486-sealed-refusals.md",
    "research/receipts/xcii527-sealed-population2-run.md",
    "research/receipts/xcii529-guard-grammar.md",
    "research/sealed/population2/harness-manifest.json",
    "research/axis-a/coverage.csv",
)

POPULATION_RESULTS = {
    "pilot": "research/axis-a/sealed-results.csv",
    "population2": "research/axis-a/sealed-results-population2-sealedguard2.csv",
}

STAGES = ("parse", "registry", "structure", "close", "unknown")


def run_report(root: Path, json_out: Path, md_out: Path) -> subprocess.CompletedProcess:
    return subprocess.run(
        [
            sys.executable,
            str(TOOL),
            "--root",
            str(root),
            "--json-out",
            str(json_out),
            "--md-out",
            str(md_out),
        ],
        capture_output=True,
        text=True,
    )


class SealedReportTests(unittest.TestCase):
    def test_legacy_proved_is_an_alias_for_emitted(self) -> None:
        self.assertEqual(sealed_report.canonical_outcome("proved"), "emitted")
        self.assertEqual(sealed_report.canonical_outcome("emitted"), "emitted")
        self.assertEqual(sealed_report.canonical_outcome("refused"), "refused")
        self.assertEqual(sealed_report.canonical_outcome("crashed"), "crashed")

    def test_determinism(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            first_json, first_md = tmp / "first.json", tmp / "first.md"
            second_json, second_md = tmp / "second.json", tmp / "second.md"
            r1 = run_report(REPO, first_json, first_md)
            r2 = run_report(REPO, second_json, second_md)
            self.assertEqual(r1.returncode, 0, r1.stderr)
            self.assertEqual(r2.returncode, 0, r2.stderr)
            self.assertEqual(first_json.read_bytes(), second_json.read_bytes())
            self.assertEqual(first_md.read_bytes(), second_md.read_bytes())
            data = json.loads(first_json.read_text(encoding="utf-8"))
            self.assertEqual(data["data_errors"], [])

    def test_emitted_without_answer_is_a_data_error(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "repo"
            for rel in INPUTS:
                dest = root / rel
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(REPO / rel, dest)

            pilot = root / "research/axis-a/sealed-results.csv"
            with pilot.open("r", encoding="utf-8", newline="") as fh:
                rows = list(csv.DictReader(fh))
                fieldnames = list(rows[0].keys())
            target = "arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT"
            mutated = next(row for row in rows if row["task"] == target)
            mutated["observed_outcome"] = "emitted"
            mutated["correct"] = "true"
            mutated["answer_sha256"] = ""
            with pilot.open("w", encoding="utf-8", newline="") as fh:
                writer = csv.DictWriter(fh, fieldnames=fieldnames)
                writer.writeheader()
                writer.writerows(rows)

            out_json, out_md = root / "report.json", root / "report.md"
            result = run_report(root, out_json, out_md)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("DATA_ERROR", result.stderr)
            self.assertIn(target, result.stderr)
            self.assertIn("answer_sha256 is empty", result.stderr)
            self.assertFalse(out_json.exists(), "a refused report must not be written")
            self.assertFalse(out_md.exists(), "a refused report must not be written")

    def test_totals_reconcile_with_input_csvs(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            out_json, out_md = tmp / "report.json", tmp / "report.md"
            result = run_report(REPO, out_json, out_md)
            self.assertEqual(result.returncode, 0, result.stderr)
            data = json.loads(out_json.read_text(encoding="utf-8"))

            for name, rel in POPULATION_RESULTS.items():
                pop = data["populations"][name]
                with (REPO / rel).open("r", encoding="utf-8", newline="") as fh:
                    rows = list(csv.DictReader(fh))

                self.assertEqual(pop["targets"], len(rows), name)
                self.assertEqual(pop["emitted"] + pop["refused"] + pop["crashed"], len(rows), name)
                self.assertEqual(
                    pop["expectation_correct"],
                    sum(row["correct"] == "true" for row in rows),
                    name,
                )
                self.assertEqual(
                    sum(pop["refusal_classes_by_stage"].values()),
                    pop["refused"],
                    f"{name}: stage classes must sum to the refused row count",
                )
                self.assertEqual(
                    sum(item["count"] for item in pop["refusal_reasons"]),
                    pop["refused"],
                    f"{name}: verbatim reason counts must sum to the refused row count",
                )
                self.assertEqual(
                    sum(item["count"] for item in pop["refusal_reason_classes"]),
                    pop["refused"],
                    f"{name}: normalised reason classes must sum to the refused row count",
                )
                self.assertEqual(pop["answer_bearing_targets"], 0, name)
                self.assertEqual(pop["answer_bytes_total"], 0, name)

            total = data["total"]
            names = list(POPULATION_RESULTS)
            for key in (
                "targets",
                "emitted",
                "refused",
                "crashed",
                "expectation_correct",
                "single_attempt_success",
                "answer_bearing_targets",
                "answer_bytes_total",
            ):
                self.assertEqual(
                    total[key],
                    sum(data["populations"][name][key] for name in names),
                    f"total {key}",
                )
            for stage in STAGES:
                self.assertEqual(
                    total["refusal_classes_by_stage"][stage],
                    sum(data["populations"][name]["refusal_classes_by_stage"][stage] for name in names),
                    f"total stage {stage}",
                )
            self.assertEqual(sum(total["refusal_classes_by_stage"].values()), total["refused"])
            self.assertEqual(
                sum(item["count"] for item in total["refusal_reason_classes"]),
                total["refused"],
            )

            # The digest is a function of the source hashes only.
            for src in data["sources"]:
                actual = hashlib.sha256((REPO / src["path"]).read_bytes()).hexdigest()
                self.assertEqual(src["sha256"], actual, src["path"])
            payload = "".join(f"{s['path']}:{s['sha256']}\n" for s in data["sources"])
            self.assertEqual(
                data["generated_from"],
                hashlib.sha256(payload.encode("utf-8")).hexdigest(),
            )

            for name in names:
                for field in (
                    "independent_synthesis",
                    "strict_blind_population",
                    "checked_theorem",
                    "route_selection_independence",
                ):
                    self.assertFalse(data["populations"][name]["independence"][field])

    def test_published_report_is_current(self) -> None:
        self.assertTrue(REPORT_JSON.is_file(), "run tools/sealed_report.py first")
        self.assertTrue(REPORT_MD.is_file(), "run tools/sealed_report.py first")
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            out_json, out_md = tmp / "report.json", tmp / "report.md"
            result = run_report(REPO, out_json, out_md)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(REPORT_JSON.read_bytes(), out_json.read_bytes())
            self.assertEqual(REPORT_MD.read_bytes(), out_md.read_bytes())


def read_tasks(rel: str) -> list[str]:
    with (REPO / rel).open("r", encoding="utf-8", newline="") as fh:
        return [row["task"] for row in csv.DictReader(fh)]


class PopulationStatusTests(unittest.TestCase):
    def test_population_status_is_present_and_deterministic(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            first_json, first_md = tmp / "first.json", tmp / "first.md"
            second_json, second_md = tmp / "second.json", tmp / "second.md"
            r1 = run_report(REPO, first_json, first_md)
            r2 = run_report(REPO, second_json, second_md)
            self.assertEqual(r1.returncode, 0, r1.stderr)
            self.assertEqual(r2.returncode, 0, r2.stderr)
            first = json.loads(first_json.read_text(encoding="utf-8"))
            second = json.loads(second_json.read_text(encoding="utf-8"))

            self.assertIn("population_status", first)
            self.assertEqual(first["population_status"], second["population_status"])
            status = first["population_status"]
            expected_targets = sum(len(read_tasks(rel)) for rel in POPULATION_RESULTS.values())
            self.assertEqual(status["target_count"], expected_targets)
            self.assertEqual(status["population_count"], len(POPULATION_RESULTS))
            for name, rel in POPULATION_RESULTS.items():
                entry = status["populations"][name]
                self.assertEqual(entry["status"], "development-fixture")
                self.assertFalse(entry["blind"])
                self.assertFalse(entry["counts_as_independent_synthesis"])
                self.assertEqual(entry["targets"], len(read_tasks(rel)))
                self.assertEqual(entry["targets"], first["populations"][name]["targets"])
                self.assertIn("no longer be blind", entry["reason"])
                self.assertIn(rel, entry["reason"])
            self.assertIn("independent synthesis", status["statement"])
            self.assertIn("## Population status", first_md.read_text(encoding="utf-8"))


class Population3PreregistrationTests(unittest.TestCase):
    def setUp(self) -> None:
        self.plan = json.loads(PLAN_JSON.read_text(encoding="utf-8"))
        self.pilot = read_tasks(POPULATION_RESULTS["pilot"])
        self.pop2 = read_tasks(POPULATION_RESULTS["population2"])

    def test_exclusions_cover_all_population_one_and_two_tasks(self) -> None:
        self.assertEqual(len(self.pilot), 12)
        self.assertEqual(len(self.pop2), 35)
        exclusions = self.plan["exclusions"]
        self.assertEqual(exclusions["population1_pilot"], self.pilot)
        self.assertEqual(exclusions["population2"], self.pop2)
        union = sorted(set(self.pilot) | set(self.pop2))
        self.assertEqual(exclusions["all_task_ids"], union)
        self.assertEqual(len(exclusions["all_task_ids"]), 47)
        self.assertEqual(exclusions["task_count"], 47)
        # The plan is valid when nothing is selected yet.
        sealed_report.validate_population3_plan(self.plan)

    def test_plan_declares_the_required_selection_rules(self) -> None:
        selection = self.plan["selection"]
        self.assertEqual(selection["ledger"], "research/sealed/coverage-at-freeze.csv")
        self.assertEqual(selection["touched_source"], "freeze-epoch")
        self.assertEqual(selection["query_source"], "problems.json#query")
        self.assertTrue(selection["frozen_before_receipts"])
        self.assertTrue(self.plan["receipt_rule"]["written_after_run"])

    def test_validator_refuses_a_selected_task_that_is_excluded(self) -> None:
        exposed = self.pilot[0]
        with self.assertRaises(sealed_report.PlanValidationError):
            sealed_report.validate_population3_plan(self.plan, selected_tasks=[exposed])

    def test_validator_refuses_a_duplicate_exclusion(self) -> None:
        broken = json.loads(json.dumps(self.plan))
        broken["exclusions"]["population2"].append(self.pop2[0])
        with self.assertRaises(sealed_report.PlanValidationError):
            sealed_report.validate_population3_plan(broken)

    def test_validator_refuses_a_wrong_query_source(self) -> None:
        broken = json.loads(json.dumps(self.plan))
        broken["selection"]["query_source"] = ".ml proof"
        with self.assertRaises(sealed_report.PlanValidationError):
            sealed_report.validate_population3_plan(broken)


if __name__ == "__main__":
    unittest.main()
