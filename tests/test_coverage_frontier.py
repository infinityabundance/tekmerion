#!/usr/bin/env python3
"""Tests for tools/coverage_frontier.py (T11.116.25).

Standard library only.  No network, cargo, HOL, kernel, emitter or human-proof
file is opened.  Temporary trees are created under tempfile and never commit
or modify the Tekmerion repository.

Run:
    python3 -m unittest tests.test_coverage_frontier -v
"""

from __future__ import annotations

import collections
import csv
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "coverage_frontier.py"
COMMITTED_JSON = REPO_ROOT / "research/axis-a/coverage-frontier.json"
COMMITTED_MD = REPO_ROOT / "research/axis-a/coverage-frontier.md"
COMMITTED_GRAPH = REPO_ROOT / "research/axis-a/capability-dependency-graph.json"


def load_tool():
    spec = importlib.util.spec_from_file_location("coverage_frontier_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def run_tool(*args: str, cwd: Path = REPO_ROOT) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), *args],
        capture_output=True,
        text=True,
        cwd=str(cwd),
    )


def copy_inputs(root: Path) -> None:
    tool = load_tool()
    for rel in tool.INPUT_FILES:
        source = REPO_ROOT / rel
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)


class CoverageFrontierTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tool = load_tool()
        cls.report = json.loads(COMMITTED_JSON.read_text(encoding="utf-8"))
        cls.graph = json.loads(COMMITTED_GRAPH.read_text(encoding="utf-8"))

    def test_committed_files_exist_and_check_passes(self) -> None:
        for path in (COMMITTED_JSON, COMMITTED_MD, COMMITTED_GRAPH):
            self.assertTrue(path.is_file(), path)
        result = run_tool("--check")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("coverage_frontier: OK", result.stdout)
        self.assertIn("unsupported=619", result.stdout)

    def test_counts_reconcile_current_ledger(self) -> None:
        c = self.report["counts"]
        self.assertEqual(c["coverage_total"], 898)
        self.assertEqual(c["accepted"], 279)
        self.assertEqual(c["unsupported"], 619)
        self.assertEqual(c["obligations_classified"], 619)
        self.assertEqual(c["unclassified"], 0)
        self.assertEqual(c["by_arch"], {"arm": 335, "x86": 284})
        self.assertEqual(
            sum(c["by_arch"].values()), c["unsupported"]
        )
        self.assertEqual(sum(c["by_op"].values()), c["unsupported"])
        self.assertEqual(
            sum(e["obligations"] for e in c["by_family"].values()),
            c["unsupported"],
        )
        self.assertGreater(c["capability_membership_incidences"], c["unsupported"])

    def test_every_obligation_is_classified_once(self) -> None:
        with (REPO_ROOT / "research/axis-a/coverage.csv").open(encoding="utf-8") as handle:
            rows = list(csv.DictReader(handle))
        unsupported = {r["task"]: r for r in rows if r["status"] == "unsupported"}
        obligations = {o["task"]: o for o in self.report["obligations"]}
        self.assertEqual(set(obligations), set(unsupported))
        self.assertEqual(len(self.report["obligations"]), 619)
        vocab = set(self.tool.CAPABILITIES)
        for task, item in obligations.items():
            self.assertTrue(item["missing_capabilities"], task)
            self.assertIsInstance(item["missing_capabilities"], list, task)
            self.assertEqual(
                item["missing_capabilities"],
                sorted(item["missing_capabilities"], key=self.tool.CAPABILITY_ORDER.index),
            )
            self.assertEqual(len(item["missing_capabilities"]), len(set(item["missing_capabilities"])))
            self.assertTrue(set(item["missing_capabilities"]).issubset(vocab), task)
            self.assertIn(task, unsupported)
            self.assertEqual(item["arch"], unsupported[task]["arch"])
            self.assertEqual(item["op"], unsupported[task]["op"])
            self.assertEqual(item["family"], unsupported[task]["family"])
            expected_share = round(1.0 / len(item["missing_capabilities"]), 6)
            self.assertAlmostEqual(item["heuristic_probability_share"], expected_share, places=6)

    def test_counts_match_obligations_and_graph(self) -> None:
        obligations = self.report["obligations"]
        by_cap = collections.Counter()
        by_arch_cap = collections.defaultdict(collections.Counter)
        by_family_cap = collections.defaultdict(collections.Counter)
        for item in obligations:
            for cap in item["missing_capabilities"]:
                by_cap[cap] += 1
                by_arch_cap[cap][item["arch"]] += 1
                family = item["family"] or "(unassigned)"
                by_family_cap[cap][family] += 1
        for cap in self.tool.CAPABILITY_ORDER:
            entry = self.report["counts"]["by_capability"][cap]
            self.assertEqual(entry["obligations"], by_cap[cap], cap)
            for arch in ("arm", "x86"):
                self.assertEqual(entry["by_arch"][arch], by_arch_cap[cap][arch], (cap, arch))
            self.assertEqual(entry["distinct_families"], len(by_family_cap[cap]), cap)
        graph = self.report["capability_dependency_graph"]
        self.assertEqual(graph, self.graph)
        self.assertEqual(graph["schema"], self.tool.GRAPH_SCHEMA)
        self.assertEqual(len(graph["capability_nodes"]), len(self.tool.CAPABILITY_ORDER))
        node_ids = {node["id"] for node in graph["capability_nodes"]}
        self.assertEqual(node_ids, set(self.tool.CAPABILITIES))
        for edge in graph["edges"]:
            self.assertIn(edge["from"], node_ids)
            self.assertIn(edge["to"], node_ids)
            self.assertEqual(edge["kind"], "declared_prerequisite")
            self.assertFalse(edge["measured"])
        self.assertEqual(
            graph["capability_to_obligations"],
            {
                cap: sorted(item["task"] for item in obligations if cap in item["missing_capabilities"])
                for cap in self.tool.CAPABILITY_ORDER
            },
        )
        self.assertEqual(
            graph["counts"]["capability_obligation_edges"],
            sum(len(v) for v in graph["capability_to_obligations"].values()),
        )

    def test_leverage_recomputes_from_formula_and_labels(self) -> None:
        entries = {e["capability"]: e for e in self.report["leverage"]["entries"]}
        for cap in self.tool.CAPABILITY_ORDER:
            entry = entries[cap]
            reach = sum(
                1.0 / len(item["missing_capabilities"])
                for item in self.report["obligations"]
                if cap in item["missing_capabilities"]
            )
            self.assertAlmostEqual(entry["weighted_reach"], round(reach, 6), places=6)
            self.assertAlmostEqual(
                entry["leverage_score"],
                round(reach / entry["estimated_cost"], 6),
                places=6,
            )
            self.assertEqual(entry["estimated_cost"], self.tool.CAPABILITIES[cap]["heuristic_cost"])
            self.assertEqual(entry["labels"]["weighted_reach"], "heuristic_not_measured")
            self.assertEqual(entry["labels"]["leverage_score"], "heuristic_not_measured")
        ranks = [e["rank"] for e in self.report["leverage"]["entries"]]
        self.assertEqual(ranks, list(range(1, len(ranks) + 1)))
        scores = [e["leverage_score"] for e in self.report["leverage"]["entries"]]
        self.assertEqual(scores, sorted(scores, reverse=True))
        self.assertIn("heuristic_equal_share_not_measured", json.dumps(self.report["definitions"]))
        self.assertTrue(self.report["leverage"]["heuristic_only"])
        self.assertTrue(self.report["leverage"]["not_a_guarantee"])

    def test_refusal_overlay_and_auxiliary_metadata(self) -> None:
        c = self.report["counts"]
        self.assertEqual(c["refusal_overlay_rows"], 56)
        self.assertEqual(
            c["refusal_overlay_by_stage"],
            {"close": 35, "parse": 2, "registry": 12, "structure": 7},
        )
        overlay_rows = [o for o in self.report["obligations"] if o["refusal_overlay"]]
        self.assertEqual(len(overlay_rows), 56)
        for item in overlay_rows:
            self.assertIn(item["refusal_overlay"]["stage"], {"close", "parse", "registry", "structure"})
            self.assertTrue(item["refusal_overlay"]["source"].startswith("research/"))
            self.assertTrue(item["refusal_overlay"]["capabilities"])
        aux = self.report["auxiliary_metadata"]["auxiliary_blockers"]
        self.assertEqual(aux["evidence_refusals"]["rows"], 33)
        self.assertEqual(
            aux["evidence_refusals"]["class_counts"], {"forbidden/target-local": 33}
        )
        self.assertEqual(aux["evidence_record_completeness"]["rows"], 279)
        self.assertEqual(aux["evidence_record_completeness"]["gap_rows"], 33)
        self.assertEqual(aux["evidence_record_completeness"]["gaps"], 246)
        aux_counts = aux["auxiliary_blockers_by_capability"]
        self.assertEqual(aux_counts["evidence_admission"], 231)
        self.assertEqual(aux_counts["kernel_closure"], 33)
        self.assertEqual(aux_counts["certificate_construction"], 15)

    def test_protected_population_is_aggregate_only(self) -> None:
        protected = self.report["protected_population_isolation"]
        self.assertTrue(protected["aggregate_only"])
        self.assertFalse(protected["used_for_capability_assignment"])
        self.assertFalse(protected["used_for_leverage_weights_or_costs"])
        self.assertFalse(protected["used_for_ranking_priority"])
        self.assertFalse(protected["per_target_protected_ids_emitted_in_leverage"])
        meta = self.report["auxiliary_metadata"]["evidence_and_population_metadata"]
        # No protected target-id list is emitted in the aggregate metadata section.
        for path, entry in meta.items():
            summary = entry.get("summary") or {}
            self.assertNotIn("v4_eligible_ids_sorted", summary, path)
            self.assertNotIn("tasks", summary, path)
            self.assertNotIsInstance(summary.get("rows"), list, path)
        # The full report keeps generated-by, digest and caveat provenance.
        self.assertEqual(self.report["scope"], "public_committed_metadata_only")
        self.assertTrue(any("Protected targets" in caveat for caveat in self.report["caveats"]))
        self.assertTrue(any("heuristic" in caveat.lower() for caveat in self.report["caveats"]))

    def test_proof_exposure_zero_and_no_forbidden_inputs(self) -> None:
        exposure = self.report["proof_exposure"]
        self.assertEqual(exposure["human_proof_files_opened"], 0)
        self.assertFalse(exposure["human_proof_access"])
        self.assertEqual(exposure["proof_consultations_log_lines"], 0)
        for path in self.report["inputs"]["files"]:
            normalized = path.replace("\\", "/")
            self.assertFalse(normalized.endswith(".ml"), path)
            self.assertNotIn("/proofs/", normalized, path)
            self.assertNotIn(".bench/", normalized, path)
            for marker in self.tool.FORBIDDEN_PROOF_MARKERS:
                self.assertNotIn(marker, normalized, path)

    def test_proof_guard_fails_closed(self) -> None:
        code = (
            "import importlib.util, pathlib, sys, tempfile\n"
            f"spec=importlib.util.spec_from_file_location('cf', {str(TOOL)!r})\n"
            "m=importlib.util.module_from_spec(spec); spec.loader.exec_module(m)\n"
            "p=pathlib.Path(tempfile.mkdtemp())/'x.ml'; p.write_text('x')\n"
            "m.install_proof_open_guard()\n"
            "try:\n"
            "    p.open('r')\n"
            "except PermissionError:\n"
            "    print('GUARDED'); sys.exit(0)\n"
            "print('OPENED'); sys.exit(1)\n"
        )
        result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("GUARDED", result.stdout)

    def test_rebuild_is_byte_identical_on_temp_tree(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            tmp = Path(directory)
            copy_inputs(tmp)
            first = run_tool("--root", str(tmp), "--expect-unsupported", "619")
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            paths = [
                tmp / "research/axis-a/coverage-frontier.json",
                tmp / "research/axis-a/coverage-frontier.md",
                tmp / "research/axis-a/capability-dependency-graph.json",
            ]
            first_bytes = [p.read_bytes() for p in paths]
            second = run_tool("--root", str(tmp), "--expect-unsupported", "619")
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            second_bytes = [p.read_bytes() for p in paths]
            self.assertEqual(first_bytes, second_bytes)
            self.assertEqual(
                first_bytes[0], COMMITTED_JSON.read_bytes()
            )
            self.assertEqual(
                first_bytes[1], COMMITTED_MD.read_bytes()
            )
            self.assertEqual(
                first_bytes[2], COMMITTED_GRAPH.read_bytes()
            )
            checked = run_tool("--root", str(tmp), "--check")
            self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
            # Drift in any generated output is detected.
            paths[0].write_text(paths[0].read_text(encoding="utf-8") + "\n", encoding="utf-8")
            drifted = run_tool("--root", str(tmp), "--check")
            self.assertEqual(drifted.returncode, 1)
            self.assertIn("stale output", drifted.stderr)

    def test_mismatched_expectation_is_refused(self) -> None:
        result = run_tool("--expect-unsupported", "620")
        self.assertEqual(result.returncode, 2)
        self.assertIn("coverage_frontier: refused:", result.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
