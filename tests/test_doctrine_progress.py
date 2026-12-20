#!/usr/bin/env python3
"""Focused tests for docs/doctrine progress tracker (T11.126.8).

Run with:
    python3 -m unittest tests.test_doctrine_progress -v

Standard library only; no network, HOL Light, kernel, answer text or protected
proof path is read.  The fixture tests copy only the declared small/read-only
inputs into a temporary root and create placeholders for referenced mechanism
and evidence paths so the real repository is never modified.
"""

from __future__ import annotations

import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "doctrine_progress.py"


def load_module():
    spec = importlib.util.spec_from_file_location("doctrine_progress_tool", TOOL)
    mod = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


dp = load_module()


def run_cli(root: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), "--root", str(root), *args],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        check=False,
    )


def make_fixture(tmp: Path) -> Path:
    for rel in dp.SOURCE_PATHS:
        src = ROOT / rel
        dst = tmp / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
    referenced: set[str] = set()
    for item in dp.INVARIANTS + dp.MULTIPLIERS:
        referenced.update(item["mechanisms"])
        referenced.update(item["evidence"])
    for rel in sorted(referenced):
        path = tmp / rel
        if not path.exists():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("fixture placeholder\n", encoding="utf-8")
    return tmp


def fixture_hashes(root: Path) -> dict[str, str]:
    return {
        rel: dp.sha256_file(root / rel)
        for rel in dp.SOURCE_PATHS
    }


class DoctrineProgressTests(unittest.TestCase):
    def test_real_repo_check_is_green_and_compact(self):
        proc = run_cli(ROOT, "--check")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("doctrine_progress: OK", proc.stdout)
        self.assertIn("accepted=279/898", proc.stdout)
        self.assertIn("unsupported=619", proc.stdout)
        self.assertIn("ladder_any_met=False", proc.stdout)
        json_path = ROOT / dp.JSON_REL
        md_path = ROOT / dp.MD_REL
        self.assertTrue(json_path.is_file())
        self.assertTrue(md_path.is_file())
        self.assertLess(json_path.stat().st_size, 8 * 1024 * 1024)
        self.assertLess(md_path.stat().st_size, 8 * 1024 * 1024)
        doc = json.loads(json_path.read_text(encoding="utf-8"))
        dp.validate_document(doc, ROOT)
        self.assertEqual(len(doc["invariants"]), 7)
        self.assertEqual(len(doc["multipliers"]), 9)

    def test_fixture_write_values_and_read_only_inputs(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            before = fixture_hashes(tmp)
            proc = run_cli(tmp)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertIn("doctrine_progress: wrote", proc.stdout)
            self.assertEqual(before, fixture_hashes(tmp))
            self.assertEqual(
                sorted(p.name for p in (tmp / "research").glob("doctrine-progress.*")),
                ["doctrine-progress.json", "doctrine-progress.md"],
            )
            doc = json.loads((tmp / dp.JSON_REL).read_text(encoding="utf-8"))
            dp.validate_document(doc, tmp)

            cov = doc["coverage"]
            self.assertEqual(cov["total"], 898)
            self.assertEqual(cov["official_accepted"], 279)
            self.assertEqual(cov["unsupported"], 619)
            self.assertEqual(round(cov["accepted_fraction_percent"], 2), 31.07)
            self.assertEqual(cov["strict_admission"]["self_contained_accepted"], 246)
            self.assertEqual(cov["strict_admission"]["pending_repair_unbound"], 33)
            self.assertEqual(cov["clean_provenance"]["count"], 1)
            self.assertEqual(cov["proof_consultation_log_lines"], 0)

            mem = doc["memory_ladder"]
            self.assertEqual(mem["anchor"]["peak_cgroup_bytes"], 404275200)
            self.assertTrue(mem["anchor"]["sha256_verified"])
            self.assertEqual(mem["best_completed_whole_capture_bytes"], 333594624)
            self.assertFalse(mem["any_rung_met"])
            self.assertEqual([r["multiple"] for r in mem["ladder"]], [5, 10, 25, 50, 100])
            self.assertTrue(all(not r["met"] for r in mem["ladder"]))
            self.assertFalse(mem["gate_verified_pinned_reduction"])

            fc = doc["failed_construction"]
            self.assertTrue(fc["gate_passed"])
            self.assertEqual(fc["scaling"]["slope_bytes_per_failure"]["slope"], 0.0)
            self.assertEqual(fc["restore"]["verified"], 100)
            self.assertEqual(fc["restore"]["total"], 100)
            self.assertEqual(fc["restore"]["max_abs_delta_bytes"], 352)

            tx = doc["transactions"]
            self.assertEqual(tx["failure_rollback"]["live_byte_slope"], 0.0)
            self.assertEqual(tx["failure_rollback"]["live_node_slope"], 0.0)
            self.assertEqual(tx["restore"]["verified"], 100)
            self.assertTrue(tx["snapshot_isolation"]["snapshot_survived_rollback"])
            self.assertTrue(tx["commit_rejection"]["committed_unchanged"])
            self.assertEqual(tx["real_report_ingest"]["failure_events_represented"], 22321)
            self.assertEqual(tx["real_report_ingest"]["max_abandoned_live_delta_bytes"], 336)

            ce = doc["compact_evidence"]
            self.assertAlmostEqual(ce["receipts"]["overall_ratio"], 21.0078157, places=5)
            self.assertAlmostEqual(ce["huge"]["overall_ratio"], 45.9429787, places=5)
            self.assertTrue(ce["receipts"]["within_commit_limit"])
            self.assertTrue(ce["huge"]["within_commit_limit"])

            gates = doc["gates_and_decisions"]["gates"]
            self.assertEqual(
                gates["gate_old_fix_vs_current_witness_fix_overall"]["overall"], "fail"
            )
            self.assertEqual(
                gates["gate_old_fix_vs_current_witness_fix_runtime_stage"]["overall"],
                "pass",
            )
            rt = gates["gate_old_fix_vs_current_witness_fix_runtime_stage"]["metrics"][
                "runtime_stage_cgroup_peak_bytes"
            ]
            self.assertEqual(rt["ratio"], 1.017844)
            self.assertEqual(
                gates["gate_pinned_vs_current_witness_fix"]["overall"], "not_comparable"
            )
            self.assertTrue(
                doc["gates_and_decisions"]["pinned_baseline"]["sha256_verified"]
            )
            self.assertIn(
                "Accepted",
                next(
                    d["status"]
                    for d in doc["gates_and_decisions"]["decisions"]
                    if d["path"] == dp.DECISION_0029_REL
                ),
            )

            blockers = {b["id"]: b for b in doc["open_blockers"]}
            branch = blockers["fwd_mont_branch_19_residual_binary_atoms"]
            self.assertEqual(branch["bridge_entry"], 19)
            self.assertEqual(branch["bridge_done"], 18)
            self.assertEqual(branch["residual_binary_atoms"], 12)
            self.assertEqual(branch["split_limit"], 4)
            self.assertFalse(branch["checked"])
            sub = blockers["sub_gigabyte_completed_proof_target"]
            self.assertFalse(sub["met"])
            self.assertGreater(sub["observed_peak_cgroup_bytes"], sub["threshold_bytes"])

            self.assertEqual([i["id"] for i in doc["invariants"]], [f"I{i}" for i in range(1, 8)])
            self.assertEqual([m["id"] for m in doc["multipliers"]], [f"M{i}" for i in range(1, 10)])
            self.assertEqual(
                [m["name"] for m in doc["multipliers"]],
                [
                    "snapshots",
                    "canonicalisation",
                    "generalisation",
                    "hash-consing",
                    "liveness",
                    "incremental computation",
                    "DSFB",
                    "dependency-directed invalidation",
                    "memory-aware planning",
                ],
            )
            for item in doc["invariants"] + doc["multipliers"]:
                self.assertIn(item["status"], dp.ALLOWED_STATUS)

    def test_check_detects_stale_missing_and_invalid_reports(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            self.assertEqual(run_cli(tmp).returncode, 0)
            self.assertEqual(run_cli(tmp, "--check").returncode, 0)

            # Stale input -> both reports drift.
            stats_path = tmp / dp.T7_RECEIPTS_REL
            stats = json.loads(stats_path.read_text(encoding="utf-8"))
            stats["overall_ratio"] = stats["overall_ratio"] + 1.0
            stats_path.write_text(json.dumps(stats), encoding="utf-8")
            proc = run_cli(tmp, "--check")
            self.assertEqual(proc.returncode, 1)
            self.assertIn("DRIFT: stale report", proc.stderr)

            # Regenerate, then remove the Markdown report.
            self.assertEqual(run_cli(tmp).returncode, 0)
            (tmp / dp.MD_REL).unlink()
            proc = run_cli(tmp, "--check")
            self.assertEqual(proc.returncode, 1)
            self.assertIn("missing report", proc.stderr)

            # Regenerate, then drop a required invariant from committed JSON.
            self.assertEqual(run_cli(tmp).returncode, 0)
            doc = json.loads((tmp / dp.JSON_REL).read_text(encoding="utf-8"))
            doc["invariants"] = doc["invariants"][:6]
            (tmp / dp.JSON_REL).write_text(json.dumps(doc), encoding="utf-8")
            proc = run_cli(tmp, "--check")
            self.assertEqual(proc.returncode, 1)
            self.assertIn("invalid report", proc.stderr)

    def test_missing_input_and_nonzero_proof_log_fail_closed(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            (tmp / dp.COVERAGE_REL).unlink()
            proc = run_cli(tmp)
            self.assertEqual(proc.returncode, 2)
            self.assertIn("REFUSED", proc.stderr)
            self.assertFalse((tmp / dp.JSON_REL).exists())

        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            (tmp / dp.PROOF_LOG_REL).write_text("consulted\n", encoding="utf-8")
            proc = run_cli(tmp)
            self.assertEqual(proc.returncode, 2)
            self.assertIn("zero-proof-consultation", proc.stderr)
            self.assertFalse((tmp / dp.JSON_REL).exists())

    def test_validate_rejects_missing_fields_and_tampered_ladder(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            doc = dp.build_document(tmp)
            dp.validate_document(doc, tmp)
            import copy

            broken = copy.deepcopy(doc)
            del broken["strict_admissions"]
            with self.assertRaises(dp.DoctrineError):
                dp.validate_document(broken, tmp)

            bad_ladder = copy.deepcopy(doc)
            bad_ladder["memory_ladder"]["ladder"][0]["met"] = True
            with self.assertRaises(dp.DoctrineError):
                dp.validate_document(bad_ladder, tmp)

            bad_mult = copy.deepcopy(doc)
            bad_mult["multipliers"] = bad_mult["multipliers"][:8]
            with self.assertRaises(dp.DoctrineError):
                dp.validate_document(bad_mult, tmp)


if __name__ == "__main__":
    unittest.main()
