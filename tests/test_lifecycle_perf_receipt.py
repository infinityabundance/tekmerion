#!/usr/bin/env python3
"""Tests for tools/lifecycle_perf_receipt.py and the lifecycle probe receipt
(T11.116.15 / XCII.739).

Standard library only.  No network, no HOL, no proof file access and no new
benchmark run: the tests verify schema consistency, byte-deterministic
regeneration from committed inputs, refusal on missing/invalid data, honest
N/A/unmeasured labels and that the measured sample values match the committed
capture/probe data.

Run with:
    python3 -m unittest tests.test_lifecycle_perf_receipt -v
"""

from __future__ import annotations

import copy
import hashlib
import importlib.util
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "lifecycle_perf_receipt.py"
COMMITTED_JSON = REPO_ROOT / "research/axis-a/lifecycle-perf-receipt.json"
COMMITTED_MD = REPO_ROOT / "research/axis-a/lifecycle-perf-receipt.md"
CAPTURE = REPO_ROOT / "research/receipts/xcii739-lifecycle-perf-capture.json"
SCHEMA = REPO_ROOT / "research/axis-a/lifecycle-perf-receipt.schema.json"
PROBE_SOURCE = REPO_ROOT / "tools/lifecycle_perf_probe.rs"


def load_tool():
    spec = importlib.util.spec_from_file_location("lifecycle_perf_receipt", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    spec.loader.exec_module(module)
    return module


class LifecyclePerfReceiptTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tool = load_tool()
        cls.document, cls.markdown = cls.tool.build_document(REPO_ROOT)
        cls.capture = json.loads(CAPTURE.read_text(encoding="utf-8"))
        cls.schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
        cls.runs = {run["id"]: run for run in cls.document["runs"]}

    def test_schema_file_matches_tool_constants(self) -> None:
        schema_stages = [
            item["const"]
            for item in self.schema["properties"]["lifecycle_stages"]["prefixItems"]
        ]
        self.assertEqual(schema_stages, self.tool.STAGES)
        self.assertEqual(len(self.tool.STAGES), 10)
        self.assertEqual(
            set(self.schema["properties"]["stage_definitions"]["required"]),
            set(self.tool.STAGES),
        )
        self.assertEqual(self.schema["properties"]["schema"]["const"], self.tool.SCHEMA)
        self.assertTrue(PROBE_SOURCE.is_file())

    def test_receipt_regenerates_byte_for_byte(self) -> None:
        self.assertEqual(
            COMMITTED_JSON.read_text(encoding="utf-8"),
            json.dumps(self.document, indent=2, sort_keys=True) + "\n",
        )
        self.assertEqual(COMMITTED_MD.read_text(encoding="utf-8"), self.markdown)

    def test_determinism_repeated_builds_and_no_generation_timestamp(self) -> None:
        again, again_md = self.tool.build_document(REPO_ROOT)
        self.assertEqual(
            json.dumps(self.document, indent=2, sort_keys=True),
            json.dumps(again, indent=2, sort_keys=True),
        )
        self.assertEqual(self.markdown, again_md)
        for forbidden in ("generated_at", "timestamp", "created_at"):
            self.assertNotIn(forbidden, self.document)

    def test_check_cli_passes_on_committed_outputs(self) -> None:
        completed = subprocess.run(
            [sys.executable, str(TOOL), "--check"],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("check=ok", completed.stdout)

    def test_check_cli_fails_on_drift(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            bad_json = Path(tmpdir) / "bad.json"
            bad_md = Path(tmpdir) / "bad.md"
            bad_json.write_text("{}\n", encoding="utf-8")
            bad_md.write_text("drift\n", encoding="utf-8")
            completed = subprocess.run(
                [
                    sys.executable,
                    str(TOOL),
                    "--check",
                    "--out-json",
                    str(bad_json),
                    "--out-md",
                    str(bad_md),
                ],
                cwd=str(REPO_ROOT),
                capture_output=True,
                text=True,
            )
            self.assertEqual(completed.returncode, 1)
            self.assertIn("drift", completed.stderr)

    def test_validate_cli_accepts_committed_and_refuses_mutated(self) -> None:
        completed = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "--validate",
                str(COMMITTED_JSON.relative_to(REPO_ROOT)),
            ],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("validate=ok", completed.stdout)

        with tempfile.TemporaryDirectory() as tmpdir:
            mutated = copy.deepcopy(self.document)
            mutated["runs"][0]["stages"] = mutated["runs"][0]["stages"][:-1]
            path = Path(tmpdir) / "mutated.json"
            path.write_text(json.dumps(mutated), encoding="utf-8")
            completed = subprocess.run(
                [sys.executable, str(TOOL), "--validate", str(path)],
                cwd=str(REPO_ROOT),
                capture_output=True,
                text=True,
            )
            self.assertEqual(completed.returncode, 1)
            self.assertIn("REFUSED", completed.stderr)

    def test_validate_refuses_missing_and_invalid_documents(self) -> None:
        invalid_cases = []

        invalid_cases.append(("missing-schema", {}))

        doc = copy.deepcopy(self.document)
        doc["runs"][0]["stages"] = doc["runs"][0]["stages"][:-1]
        invalid_cases.append(("missing-stage", doc))

        doc = copy.deepcopy(self.document)
        doc["runs"][0]["stages"][0]["stage"] = "unknown_stage"
        invalid_cases.append(("unknown-stage", doc))

        doc = copy.deepcopy(self.document)
        doc["runs"][1]["stages"][0]["wall_s"] = None
        invalid_cases.append(("measured-null-wall", doc))

        doc = copy.deepcopy(self.document)
        doc["runs"][0]["stages"][5]["wall_s"] = 1.0  # not_applicable with value
        invalid_cases.append(("not-applicable-numeric", doc))

        doc = copy.deepcopy(self.document)
        doc["runs"][1]["metrics"][0]["value"] = None
        invalid_cases.append(("measured-metric-null", doc))

        doc = copy.deepcopy(self.document)
        doc["runs"][1]["metrics"][-1]["value"] = 5  # unmeasured cache_misses with value
        invalid_cases.append(("unmeasured-metric-value", doc))

        doc = copy.deepcopy(self.document)
        doc["runs"][1]["metrics"][0]["status"] = "guessed"
        invalid_cases.append(("bad-metric-status", doc))

        doc = copy.deepcopy(self.document)
        doc["tool_availability"] = [
            entry for entry in doc["tool_availability"] if entry["tool"] != "perf"
        ]
        invalid_cases.append(("missing-required-tool", doc))

        doc = copy.deepcopy(self.document)
        doc["tool_availability"][0]["available"] = "no"
        invalid_cases.append(("non-bool-availability", doc))

        doc = copy.deepcopy(self.document)
        doc["tool_availability"][0]["detail"] = ""
        invalid_cases.append(("empty-tool-detail", doc))

        doc = copy.deepcopy(self.document)
        doc["runs"][0]["stages"].reverse()
        invalid_cases.append(("stage-order", doc))

        doc = copy.deepcopy(self.document)
        doc["runs"][0]["metrics"][0]["metric"] = doc["runs"][0]["metrics"][1]["metric"]
        invalid_cases.append(("duplicate-metric", doc))

        doc = copy.deepcopy(self.document)
        doc["provenance"][0]["sha256"] = "not-a-sha"
        invalid_cases.append(("bad-provenance-sha", doc))

        doc = copy.deepcopy(self.document)
        doc["integration"]["proof_exposure_log"]["lines"] = -1
        invalid_cases.append(("negative-exposure-lines", doc))

        doc = copy.deepcopy(self.document)
        doc["required_metric_coverage"] = [
            item for item in doc["required_metric_coverage"] if item["metric"] != "cache_misses"
        ]
        invalid_cases.append(("missing-coverage-entry", doc))

        for name, document in invalid_cases:
            with self.subTest(case=name):
                with self.assertRaises(self.tool.LifecyclePerfError):
                    self.tool.validate_document(document)

    def test_build_refuses_missing_inputs(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            with self.assertRaises(self.tool.LifecyclePerfError):
                self.tool.build_document(Path(tmpdir))

    def test_capture_refuses_invalid_mutations(self) -> None:
        cases = []

        bad = copy.deepcopy(self.capture)
        bad["schema"] = "wrong"
        cases.append(("schema", bad))

        bad = copy.deepcopy(self.capture)
        bad["runs"][0]["rc"] = 1
        cases.append(("run-rc", bad))

        bad = copy.deepcopy(self.capture)
        bad["tool"]["probe_source_sha256"] = "0" * 64
        cases.append(("probe-hash", bad))

        bad = copy.deepcopy(self.capture)
        bad["runs"] = list(reversed(bad["runs"]))
        cases.append(("run-order", bad))

        bad = copy.deepcopy(self.capture)
        bad["runs"][0]["probe"]["stages"] = bad["runs"][0]["probe"]["stages"][:9]
        # build_probe_run refuses stage mismatch
        with self.assertRaises(self.tool.LifecyclePerfError):
            self.tool.build_probe_run(
                REPO_ROOT,
                self.tool.DEFAULT_CAPTURE_REL,
                0,
                bad["runs"][0],
            )
        cases.pop()  # handled separately above

        bad = copy.deepcopy(self.capture)
        bad["tool_availability"] = [
            entry
            for entry in bad["tool_availability"]
            if entry["tool"] != "heaptrack"
        ]
        cases.append(("availability", bad))

        for name, capture in cases:
            with self.subTest(case=name):
                with self.assertRaises(self.tool.LifecyclePerfError):
                    self.tool.validate_capture(
                        REPO_ROOT, capture, self.tool.DEFAULT_CAPTURE_REL
                    )

    def test_probe_build_refuses_bad_stage_status_and_input_hash(self) -> None:
        bad_run = copy.deepcopy(self.capture["runs"][0])
        bad_run["probe"]["stages"][0]["status"] = "invented"
        with self.assertRaises(self.tool.LifecyclePerfError):
            self.tool.build_probe_run(
                REPO_ROOT, self.tool.DEFAULT_CAPTURE_REL, 0, bad_run
            )

        bad_run = copy.deepcopy(self.capture["runs"][0])
        bad_run["inputs"][0]["sha256"] = "0" * 64
        with self.assertRaises(self.tool.LifecyclePerfError):
            self.tool.build_probe_run(
                REPO_ROOT, self.tool.DEFAULT_CAPTURE_REL, 0, bad_run
            )

        bad_run = copy.deepcopy(self.capture["runs"][0])
        bad_run["probe"]["metrics"][0]["status"] = "maybe"
        with self.assertRaises(self.tool.LifecyclePerfError):
            self.tool.build_probe_run(
                REPO_ROOT, self.tool.DEFAULT_CAPTURE_REL, 0, bad_run
            )

    def test_every_run_has_all_stages_with_honest_status(self) -> None:
        allowed = {"measured", "partial", "not_applicable", "unmeasured"}
        for run in self.document["runs"]:
            self.assertEqual(
                [stage["stage"] for stage in run["stages"]],
                self.tool.STAGES,
            )
            for stage in run["stages"]:
                self.assertIn(stage["status"], allowed)
                if stage["status"] in ("not_applicable", "unmeasured"):
                    for field in self.tool.STAGE_NUMERIC_FLOATS + self.tool.STAGE_NUMERIC_INTS:
                        self.assertIsNone(stage[field])
                    self.assertTrue(stage["reason"])
                elif stage["status"] == "measured":
                    for field in self.tool.STAGE_NUMERIC_FLOATS + self.tool.STAGE_NUMERIC_INTS:
                        self.assertIsNotNone(stage[field])
                    self.assertTrue(stage["sources"])
                else:
                    self.assertIsNotNone(stage["wall_s"])
                    self.assertTrue(stage["unmeasured"])
                    listed = {entry["field"] for entry in stage["unmeasured"]}
                    for field in self.tool.STAGE_NUMERIC_FLOATS + self.tool.STAGE_NUMERIC_INTS:
                        if stage[field] is None:
                            self.assertIn(field, listed)

    def test_xcii721_profile_reuse_stage_mapping(self) -> None:
        run = self.runs["xcii721_sealed_check_profile_reuse"]
        self.assertEqual(run["kind"], "reused_committed_profile")
        stages = {stage["stage"]: stage for stage in run["stages"]}
        self.assertEqual(stages["environment_init"]["status"], "partial")
        self.assertAlmostEqual(
            stages["environment_init"]["wall_s"], 639.579773903, places=6
        )
        for name in (
            "relationships_construct_canonicalise",
            "certificate_eliminate_reconstruct",
            "obstruction_discovery_search",
        ):
            self.assertEqual(stages[name]["status"], "not_applicable")
            self.assertTrue(stages[name]["reason"])
        self.assertEqual(stages["proof_emit"]["status"], "partial")
        self.assertGreater(stages["proof_emit"]["wall_s"], 13.0)
        # per-stage CPU/RSS is explicitly unmeasured for reused profile
        self.assertIsNone(stages["decode"]["cpu_user_s"])
        self.assertIn("decode", stages)

    def test_probe_runs_measured_values_match_capture_and_known_metrics(self) -> None:
        sparse = self.runs["fold4_sparse_linear_cert"]
        incremental = self.runs["fold4_missing_terminal_incremental_dsfb"]
        for run in (sparse, incremental):
            self.assertEqual(run["kind"], "measured_probe_run")
            self.assertEqual(run["returncode"], 0)
            measured = [
                stage for stage in run["stages"] if stage["status"] == "measured"
            ]
            self.assertGreaterEqual(len(measured), 8)
            for stage in measured:
                self.assertGreaterEqual(stage["wall_s"], 0.0)
                self.assertGreaterEqual(stage["peak_rss_kb"], 0)
                self.assertGreaterEqual(stage["allocations"], 0)
            self.assertGreater(run["resource"]["peak_rss_kb"], 0)
            metrics = {metric["metric"]: metric for metric in run["metrics"]}
            self.assertIsNone(metrics["cache_misses"]["value"])
            self.assertEqual(metrics["cache_misses"]["status"], "unmeasured")
            self.assertTrue(metrics["cache_misses"]["reason"])
            self.assertEqual(metrics["certificate_coefficient_bit_length_max"]["value"], 449)
            self.assertEqual(metrics["certificate_bytes"]["value"], 2843)
            self.assertEqual(
                metrics["certificate_digest"]["value"],
                "7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9",
            )
            self.assertTrue(metrics["certificate_verified"]["value"])

        sparse_metrics = {m["metric"]: m for m in sparse["metrics"]}
        self.assertEqual(sparse_metrics["matrix_rows"]["value"], 26)
        self.assertEqual(sparse_metrics["matrix_cols"]["value"], 11)
        self.assertEqual(sparse_metrics["matrix_nnz"]["value"], 43)
        self.assertAlmostEqual(
            sparse_metrics["matrix_density"]["value"], 43 / (26 * 11), places=12
        )
        self.assertEqual(sparse_metrics["fill_ins"]["value"], 0)
        self.assertEqual(sparse_metrics["eliminations"]["value"], 0)
        self.assertEqual(sparse_metrics["solver"]["value"], "auto:markowitz")
        sparse_stages = {stage["stage"]: stage for stage in sparse["stages"]}
        self.assertEqual(
            sparse_stages["obstruction_discovery_search"]["status"],
            "not_applicable",
        )
        self.assertEqual(
            sparse_stages["certificate_eliminate_reconstruct"]["status"], "measured"
        )

        inc_metrics = {m["metric"]: m for m in incremental["metrics"]}
        self.assertEqual(inc_metrics["candidates_accepted"]["value"], 1)
        self.assertEqual(inc_metrics["candidates_rejected_irrelevant"]["value"], 3)
        self.assertEqual(inc_metrics["ops_total_terms"]["value"], 220)
        self.assertTrue(inc_metrics["independent_verifier_digest_match"]["value"])
        self.assertEqual(inc_metrics["evidence_json_bytes"]["value"], 2562)
        inc_stages = {stage["stage"]: stage for stage in incremental["stages"]}
        self.assertEqual(
            inc_stages["obstruction_discovery_search"]["status"], "measured"
        )
        self.assertEqual(
            inc_stages["certificate_eliminate_reconstruct"]["status"],
            "not_applicable",
        )

    def test_tool_availability_records_absence_honestly(self) -> None:
        availability = {entry["tool"]: entry for entry in self.document["tool_availability"]}
        for tool in self.tool.REQUIRED_TOOLS:
            self.assertIn(tool, availability)
            entry = availability[tool]
            self.assertIsInstance(entry["available"], bool)
            self.assertTrue(entry["probe"])
            self.assertTrue(entry["detail"])
            if not entry["available"]:
                self.assertTrue(
                    any(
                        word in entry["detail"].lower()
                        for word in ("absent", "failed", "error", "probe failed")
                    ),
                    entry,
                )
        # Committed capture host recorded these as unavailable.
        for tool in (
            "perf",
            "flamegraph",
            "dhat",
            "heaptrack",
            "valgrind_cachegrind",
            "criterion",
            "tracing",
        ):
            self.assertFalse(availability[tool]["available"], tool)
        self.assertIn("rc=132", availability["valgrind_cachegrind"]["detail"])
        self.assertTrue(availability["rustc"]["available"])
        self.assertTrue(availability["cap_sh"]["available"])

    def test_required_metric_coverage_and_unmeasured_claims(self) -> None:
        coverage = {
            entry["metric"]: entry
            for entry in self.document["required_metric_coverage"]
        }
        for required in (
            "allocation_counts",
            "cache_misses",
            "coefficient_bit_lengths",
            "matrix_density",
            "elimination_fill_in",
            "certificate_sizes",
        ):
            self.assertIn(required, coverage)
        self.assertEqual(coverage["cache_misses"]["status"], "unmeasured")
        for key in (
            "allocation_counts",
            "coefficient_bit_lengths",
            "matrix_density",
            "elimination_fill_in",
            "certificate_sizes",
        ):
            self.assertEqual(coverage[key]["status"], "measured")
            self.assertTrue(coverage[key]["where"])
        for run in self.document["runs"]:
            for metric in run["metrics"]:
                if metric["status"] != "measured":
                    self.assertIsNone(metric["value"])
                    self.assertTrue(metric["reason"])

    def test_provenance_matches_committed_files_and_exposure_zero(self) -> None:
        paths = set()
        for item in self.document["provenance"]:
            path = REPO_ROOT / item["path"]
            self.assertTrue(path.is_file(), item["path"])
            data = path.read_bytes()
            self.assertEqual(item["sha256"], hashlib.sha256(data).hexdigest(), item["path"])
            self.assertEqual(item["bytes"], len(data), item["path"])
            paths.add(item["path"])
        for required in (
            "TODO.md",
            "research/receipts/xcii721-sealed-check-profile.json",
            "research/receipts/xcii721-sealed-check-profiling.md",
            "research/receipts/xcii739-lifecycle-perf-capture.json",
            "research/axis-a/marginal-cost.json",
            "research/axis-a/lifecycle-perf-receipt.schema.json",
            "research/axis-a/proof-consultations.jsonl",
            "tools/lifecycle_perf_probe.rs",
            "tools/sparse_linear_cert.rs",
            "tools/incremental_dsfb.rs",
            "tools/native_arith_check.rs",
            "research/fixtures/sparse-linear/fold4.system",
            "research/fixtures/incremental-dsfb/fold4_missing_terminal.system",
            "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates",
        ):
            self.assertIn(required, paths)
        self.assertEqual(self.document["integration"]["proof_exposure_log"]["lines"], 0)
        self.assertTrue(
            self.document["integration"]["sealed_mode"]["standalone_tools_only"]
        )

    def test_probe_capture_inputs_are_fixtures_and_no_src_modification_claim(self) -> None:
        for run in self.capture["runs"]:
            self.assertEqual(run["rc"], 0)
            self.assertEqual(run["probe"]["schema"], self.tool.PROBE_SCHEMA)
            self.assertEqual(
                [stage["stage"] for stage in run["probe"]["stages"]],
                self.tool.STAGES,
            )
            for inp in run["inputs"]:
                self.assertTrue(inp["path"].startswith("research/fixtures/"))
        self.assertEqual(
            self.capture["tool"]["probe_source"], "tools/lifecycle_perf_probe.rs"
        )
        included = {item["path"] for item in self.capture["tool"]["included_sources"]}
        for required in (
            "src/tools/arith_derive/exact_int.rs",
            "src/tools/arith_derive/linear_certificate.rs",
        ):
            self.assertIn(required, included)
        # The sample receipt must not embed generation-time timestamps.
        self.assertIsNone(re.search(r'"generated_at"', COMMITTED_JSON.read_text(encoding="utf-8")))


if __name__ == "__main__":
    unittest.main()
