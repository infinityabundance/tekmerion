#!/usr/bin/env python3
"""Focused tests for the T11.123.2 mathematical memory ledger and T11.123.1 harness.

Run with:
    python3 -m unittest tests.test_memory_ledger -v
"""

from __future__ import annotations

import importlib.util
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "tools" / "memory_ledger.py"
DIAGNOSIS = ROOT / "tools" / "tomont_memory_diagnosis.py"
PROBE = ROOT / "tools" / "tomont_memory_probe.ml"
DECISION_0028 = ROOT / "research" / "decisions" / "0028-development-tomont-p384-memory-diagnosis-cap.md"
LIFECYCLE = ROOT / "research" / "axis-a" / "lifecycle-perf-receipt.json"


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


ML = load_module("memory_ledger", LEDGER)
TMD = load_module("tomont_memory_diagnosis", DIAGNOSIS)


def mk_marker(seq, label, **kw):
    base = {
        "seq": seq,
        "label": label,
        "wall_s": seq * 0.5,
        "gc_live_words": 1000 + seq * 100,
        "gc_live_bytes": (1000 + seq * 100) * 8,
        "gc_full": 1,
        "gc_full_live_words": 900 + seq * 80,
        "gc_full_live_bytes": (900 + seq * 80) * 8,
        "gc_full_ms": 5.0,
        "gc_heap_words": 2000 + seq * 150,
        "gc_heap_bytes": (2000 + seq * 150) * 8,
        "gc_alloc_bytes": seq * 1000000,
        "rss_kb": 1000 + seq * 10,
        "pss_kb": 900 + seq * 9,
        "vmsize_kb": 5000,
        "cg_current_bytes": 500000 + seq * 10000,
        "cg_peak_bytes": 500000 + seq * 10000,
        "asl_count": seq,
        "hyp_count": seq,
        "thm_count": seq,
        "unique_nodes": 100 + seq,
        "total_nodes": 200 + seq * 2,
        "unique_node_bytes": (100 + seq) * 32,
        "tree_node_bytes": (200 + seq * 2) * 32,
        "sharing_ratio": round((200 + seq * 2) / (100 + seq), 6),
        "byte_sharing_ratio": round((200 + seq * 2) / (100 + seq), 6),
        "max_term_depth": 10 + seq,
        "unaccounted_live_bytes": 10000 + seq * 100,
        "term_live_ratio": 0.001,
        "largest_asl_term_unique_bytes": 128 * seq,
        "thm_max_unique_bytes": 128 * seq,
        "asl_max_tree_bytes": 256 * seq,
        "asl_total_tree_bytes": 512 * seq,
        "goal_tree_bytes": 64 * seq,
        "tracked_object_count": 1,
        "tracked_unique_bytes": 32 * seq,
        "tracked_tree_bytes": 64 * seq,
    }
    base.update(kw)
    return base


def mk_object(seq, label, role, idx, h, unique_bytes=100, tree_bytes=200, depth=5):
    return {
        "seq": seq,
        "label": label,
        "role": role,
        "idx": idx,
        "hash": h,
        "tree_nodes": tree_bytes // 8,
        "tree_bytes": tree_bytes,
        "unique_nodes": unique_bytes // 8,
        "unique_bytes": unique_bytes,
        "depth": depth,
        "dep_edges": tree_bytes // 8,
    }


def mk_measurement(
    *,
    workload="toy",
    task="arm.toy.TOY_CORRECT",
    kind="dev",
    instruction_count=3,
    limb_width=2,
    markers=None,
    objects=None,
    rss_summary=None,
    cap_lines=None,
    options=None,
    pinned=None,
    component_sha=None,
):
    if markers is None:
        markers = [
            mk_marker(1, "phase:answer_start", gc_alloc_bytes=1000000),
            mk_marker(2, "phase:05_play", gc_alloc_bytes=2000000),
            mk_marker(3, "sim_step:1:0", gc_alloc_bytes=3000000, gc_live_bytes=2000000, gc_full_live_bytes=1800000),
            mk_marker(4, "bridge:decoded:entry", gc_alloc_bytes=4000000, gc_live_bytes=3000000, gc_full_live_bytes=2600000),
            mk_marker(5, "bridge:combined", gc_alloc_bytes=5000000, gc_live_bytes=3200000, gc_full_live_bytes=2800000),
            mk_marker(6, "phase:answer_end", gc_alloc_bytes=6000000, gc_live_bytes=1500000, gc_full_live_bytes=1400000),
        ]
    if objects is None:
        objects = [
            mk_object(1, "phase:answer_start", "goal", -1, "goala", 1000, 1500, 10),
            mk_object(2, "phase:05_play", "goal", -1, "goala", 1000, 1500, 10),
            mk_object(2, "phase:05_play", "assumption", 0, "as1", 500, 900, 4),
            mk_object(3, "sim_step:1:0", "goal", -1, "goalb", 1200, 1800, 12),
            mk_object(3, "sim_step:1:0", "assumption", 0, "as1", 500, 900, 4),
            mk_object(4, "bridge:decoded:entry", "goal", -1, "goalb", 1200, 1800, 12),
            mk_object(5, "bridge:combined", "goal", -1, "goalc", 2000, 3500, 20),
            mk_object(5, "bridge:combined", "assumption", 0, "as1", 500, 900, 4),
            mk_object(6, "phase:answer_end", "goal", -1, "goalc", 2000, 3500, 20),
        ]
    meta = {
        "schema": "tekmerion.tomont-memory-diagnosis/v1",
        "workload": workload,
        "task": task,
        "kind": kind,
        "arch": "arm",
        "op": "tomont",
        "emitter_sha256": component_sha or ("a" * 64),
        "object_sha256": "b" * 64,
        "query_sha256": "c" * 64,
        "statement_sha256": "d" * 64,
        "manifest_sha256": "e" * 64,
        "pinned_answer": pinned,
        "phase_answer": {
            "bytes": 430608,
            "sha256": "0a9689d0e8922bdefca4fc9bd3c2e12e87fe48aa60a724f9f3c6655442954538",
            "wall_s": 0.03,
            "child_peak_rss_kb": 113272,
        },
        "patched_answer": {
            "patch": {"replacements": [{"what": "simulation_step_wrapper", "count": 1, "last": instruction_count}]}
        },
        "probe": {"source_sha256": "f" * 64},
        "run": {"rc": 0, "wall_s": 10.0},
        "options": {
            "full_gc": "all",
            "objects": 8,
            "trace": False,
            "skip_decoded": False,
            "step_stride": 1,
            "policy": "legacy",
            "cap": "2G",
            "limb_width": limb_width,
        },
    }
    if options:
        meta["options"].update(options)
    if rss_summary is None:
        max_bytes = max(m.get("cg_current_bytes", 0) for m in markers)
        rss_summary = {
            "schema": "tekmerion.rss-sample-summary/v1",
            "n_samples": 10,
            "max_bytes": max_bytes,
            "max_peak_bytes": max_bytes,
            "tail_slope_mib_per_s": 0.1,
            "overall_slope_mib_per_s": 0.05,
        }
    if cap_lines is None:
        cap_lines = [{
            "source": "capture",
            "line": "cap_rss.sh: cgroup=/test rss_cap_bytes=2147483648 rss_cap=2G rc=0 "
                    "memory.max=2147483648 memory.swap.max=0 memory.peak_bytes=1000000 "
                    "memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 "
                    "decision=none rlimit_as=unlimited",
        }]
    return {
        "meta": meta,
        "parsed": {
            "markers": markers,
            "objects": objects,
            "rss_summary": rss_summary,
            "cap_lines": cap_lines,
            "checked": True,
            "verdict_line": "===VERDICT=== status=checked theorem=TOY_CORRECT",
            "transcript": "/tmp/nonexistent-transcript",
            "transcript_sha256": "1" * 64,
        },
    }


class MemoryLedgerTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, name, doc):
        p = self.dir / name
        p.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        return p

    def run_cli(self, args):
        return subprocess.run(
            [sys.executable, str(LEDGER)] + [str(a) for a in args],
            cwd=ROOT, text=True, capture_output=True,
        )

    def test_build_is_deterministic_and_accounts_objects_and_phases(self):
        m1 = self.write("m1.json", mk_measurement(workload="toy_a", instruction_count=3, limb_width=2))
        m2 = self.write("m2.json", mk_measurement(workload="toy_b", instruction_count=4, limb_width=3))
        out1 = self.dir / "ledger1.json"
        out1b = self.dir / "ledger1b.json"
        md1 = self.dir / "ledger1.md"
        r1 = self.run_cli(["build", "--measurement", m1, "--measurement", m2,
                           "--out-json", out1, "--out-md", md1,
                           "--lifecycle-receipt", "none"])
        self.assertEqual(r1.returncode, 0, r1.stderr)
        r1b = self.run_cli(["build", "--measurement", m2, "--measurement", m1,
                            "--out-json", out1b, "--lifecycle-receipt", "none"])
        self.assertEqual(r1b.returncode, 0, r1b.stderr)
        # Input order does not affect the deterministic ledger.
        self.assertEqual(out1.read_bytes(), out1b.read_bytes())
        self.assertEqual(out1.read_bytes(), out1b.read_bytes())
        self.assertIn("Mathematical memory ledger", md1.read_text(encoding="utf-8"))
        doc = json.loads(out1.read_text(encoding="utf-8"))
        self.assertEqual(doc["schema"], ML.SCHEMA)
        self.assertEqual(len(doc["workloads"]), 2)
        self.assertFalse(doc["provenance"]["protected_paths_read"])
        self.assertFalse(doc["provenance"]["answer_text_read"])
        self.assertEqual(doc["provenance"]["lifecycle_perf_receipt"]["present"], False)
        w = next(x for x in doc["workloads"] if x["workload"] == "toy_a")
        self.assertEqual(len(w["accounting"]), 6)
        phases = {p["phase"]: p for p in w["phase_accounting"]}
        self.assertIn("symbolic_simulation", phases)
        self.assertIn("bridge_arithmetic_normalisation", phases)
        self.assertIn("bridge_final_justification", phases)
        self.assertEqual(phases["symbolic_simulation"]["marker_count"], 2)  # phase:05_play + sim_step
        self.assertEqual(phases["symbolic_simulation"]["first_seq"], 2)
        ba = w["bytes_accounting"]
        self.assertEqual(ba["allocated_in_run_bytes"], 5000000)
        self.assertGreater(ba["retained_growth_bytes_sum"], 0)
        self.assertGreater(ba["released_bytes_sum"], 0)
        self.assertEqual(ba["peak_live_bytes"], 2800000)  # full-GC live preferred
        self.assertEqual(ba["peak_live_bytes_quick"], 3200000)
        self.assertEqual(w["scaling_hooks"]["instruction_count"], 3)
        self.assertEqual(w["scaling_hooks"]["limb_width"], 2)
        ol = w["object_ledger"]
        self.assertGreaterEqual(ol["tracked_object_count"], 4)
        self.assertGreater(ol["retained_at_end_count"], 0)
        self.assertGreater(ol["reclaimed_before_end_count"], 0)
        goal_a = next(o for o in ol["objects"] if o["hash"] == "goala")
        self.assertEqual(goal_a["creation_seq"], 1)
        self.assertEqual(goal_a["last_seen_seq"], 2)
        self.assertTrue(goal_a["retention"]["reclaimed_before_end"])
        self.assertFalse(goal_a["retention"]["retained_at_end"])
        as1 = next(o for o in ol["objects"] if o["hash"] == "as1")
        self.assertEqual(as1["creation_seq"], 2)
        self.assertEqual(as1["last_seen_seq"], 5)
        self.assertTrue(as1["retention"]["reclaimed_before_end"])
        # validation and check
        rv = self.run_cli(["validate", "--ledger", out1])
        self.assertEqual(rv.returncode, 0, rv.stderr)
        rc = self.run_cli(["check", "--ledger", out1, "--measurement", m1,
                           "--measurement", m2, "--lifecycle-receipt", "none"])
        self.assertEqual(rc.returncode, 0, rc.stderr)

    def test_ledger_integration_references_existing_lifecycle_receipt(self):
        self.assertTrue(LIFECYCLE.is_file())
        m1 = self.write("m1.json", mk_measurement())
        out = self.dir / "ledger.json"
        r = self.run_cli(["build", "--measurement", m1, "--out-json", out])
        self.assertEqual(r.returncode, 0, r.stderr)
        doc = json.loads(out.read_text(encoding="utf-8"))
        ref = doc["provenance"]["lifecycle_perf_receipt"]
        self.assertTrue(ref["present"])
        self.assertEqual(ref["path"], "research/axis-a/lifecycle-perf-receipt.json")
        self.assertEqual(ref["schema"], "tekmerion.lifecycle-perf-receipt/v1")
        self.assertEqual(len(ref["sha256"]), 64)
        self.assertFalse(ref["integration"]["modified_existing_receipt"])

    def test_adjudicate_rejects_tampered_ledger(self):
        m1 = self.write("m1.json", mk_measurement())
        out = self.dir / "ledger.json"
        r = self.run_cli(["build", "--measurement", m1, "--out-json", out,
                          "--lifecycle-receipt", "none"])
        self.assertEqual(r.returncode, 0, r.stderr)
        ra = self.run_cli(["adjudicate", "--ledger", out, "--measurement", m1,
                           "--lifecycle-receipt", "none"])
        self.assertEqual(ra.returncode, 0, ra.stderr)
        self.assertIn("adjudicate=ok", ra.stdout)
        doc = json.loads(out.read_text(encoding="utf-8"))
        doc["workloads"][0]["bytes_accounting"]["peak_live_bytes_quick"] += 1
        tampered = self.dir / "tampered.json"
        tampered.write_text(json.dumps(doc, separators=(",", ":"), sort_keys=True) + "\n")
        rt = self.run_cli(["adjudicate", "--ledger", tampered, "--measurement", m1,
                           "--lifecycle-receipt", "none"])
        self.assertNotEqual(rt.returncode, 0)
        self.assertIn("FAIL", rt.stderr)

    def test_hotspot_classification_mechanisms(self):
        # (c) one arithmetic call allocates gigabytes; trace marker + post-last growth.
        markers = [
            mk_marker(1, "phase:answer_start"),
            mk_marker(2, "bridge:force_atom:prove:entry:46", gc_live_bytes=1000000, cg_current_bytes=1000000),
        ]
        rss = {"max_bytes": 20_000_000_000, "max_peak_bytes": 24_000_000_000,
               "tail_slope_mib_per_s": 300.0, "n_samples": 10}
        caps = [{"source": "capture", "line": "cap_rss.sh: rss_cap_bytes=24696061952 memory.peak_bytes=24000000000 "
                                               "memory.events.oom=1 memory.events.oom_kill=1"}]
        m = self.write("c.json", mk_measurement(markers=markers, objects=[], rss_summary=rss, cap_lines=caps))
        out = self.dir / "c_ledger.json"
        r = self.run_cli(["build", "--measurement", m, "--out-json", out, "--lifecycle-receipt", "none"])
        self.assertEqual(r.returncode, 0, r.stderr)
        w = json.loads(out.read_text(encoding="utf-8"))["workloads"][0]
        self.assertEqual(w["hotspot"]["mechanism"], "one_arithmetic_call_allocates_gigabytes")
        self.assertTrue(w["hotspot"]["has_force_atom_prove_marker"])
        self.assertEqual(w["hotspot"]["cgroup_events_oom_kill"], 1)

        # (b) sharing ratio explosion at a rewrite.
        markers_b = [
            mk_marker(1, "phase:answer_start", sharing_ratio=1.0, byte_sharing_ratio=1.0),
            mk_marker(2, "phase:10_bridge", sharing_ratio=4.0, byte_sharing_ratio=4.0),
        ]
        m_b = self.write("b.json", mk_measurement(markers=markers_b, objects=[]))
        out_b = self.dir / "b_ledger.json"
        r = self.run_cli(["build", "--measurement", m_b, "--out-json", out_b, "--lifecycle-receipt", "none"])
        self.assertEqual(r.returncode, 0, r.stderr)
        wb = json.loads(out_b.read_text(encoding="utf-8"))["workloads"][0]
        self.assertEqual(wb["hotspot"]["mechanism"], "sharing_ratio_explosion_at_rewrite")

        # (a) smooth full-GC live growth from retained state.
        markers_a = [
            mk_marker(1, "phase:answer_start", gc_live_bytes=1_000_000, gc_full_live_bytes=1_000_000),
            mk_marker(2, "sim_step:1:0", gc_live_bytes=2_000_000, gc_full_live_bytes=2_000_020),
            mk_marker(3, "sim_step:2:0", gc_live_bytes=3_000_000, gc_full_live_bytes=3_000_040),
        ]
        m_a = self.write("a.json", mk_measurement(markers=markers_a, objects=[]))
        out_a = self.dir / "a_ledger.json"
        r = self.run_cli(["build", "--measurement", m_a, "--out-json", out_a, "--lifecycle-receipt", "none"])
        self.assertEqual(r.returncode, 0, r.stderr)
        wa = json.loads(out_a.read_text(encoding="utf-8"))["workloads"][0]
        self.assertEqual(wa["hotspot"]["mechanism"], "smooth_live_growth_from_retained_state")

    def test_regression_gate_and_gate_adjudication(self):
        base_markers = [
            mk_marker(1, "phase:answer_start", rss_kb=100000, gc_live_bytes=1_000_000, gc_full_live_bytes=1_000_000),
            mk_marker(2, "sim_step:1:0", rss_kb=200000, gc_live_bytes=2_000_000, gc_full_live_bytes=2_000_000,
                      sharing_ratio=3.0, byte_sharing_ratio=3.0),
        ]
        base = self.write("base.json", mk_measurement(markers=base_markers, objects=[], instruction_count=3))
        # matching instrumentation + workload, lower peaks -> pass
        better = self.write(
            "better.json",
            mk_measurement(
                markers=[
                    mk_marker(1, "phase:answer_start", rss_kb=90000, gc_live_bytes=900_000, gc_full_live_bytes=900_000),
                    mk_marker(2, "sim_step:1:0", rss_kb=180000, gc_live_bytes=1_800_000, gc_full_live_bytes=1_800_000,
                              sharing_ratio=3.1, byte_sharing_ratio=3.1),
                ],
                objects=[],
                instruction_count=3,
            ),
        )
        gate_json = self.dir / "gate.json"
        rg = self.run_cli(["gate", "--baseline-measurement", base, "--candidate-measurement", better,
                           "--out-json", gate_json])
        self.assertEqual(rg.returncode, 0, rg.stderr)
        gate = json.loads(gate_json.read_text(encoding="utf-8"))
        self.assertTrue(gate["comparable"])
        self.assertEqual(gate["overall"], "pass")
        self.assertTrue(all(m["status"] == "pass" for m in gate["metrics"]))
        radj = self.run_cli(["adjudicate", "--gate", gate_json])
        self.assertEqual(radj.returncode, 0, radj.stderr)
        self.assertIn("adjudicate=ok", radj.stdout)
        # tampered gate fails independent recomputation
        gate["metrics"][0]["baseline"] += 1
        bad_gate = self.dir / "bad_gate.json"
        bad_gate.write_text(ML.canonical_bytes(gate).decode("utf-8"))
        rbad = self.run_cli(["adjudicate", "--gate", bad_gate])
        self.assertNotEqual(rbad.returncode, 0)
        # candidate above factor -> fail
        worse = self.write(
            "worse.json",
            mk_measurement(
                markers=[
                    mk_marker(1, "phase:answer_start", rss_kb=200000, gc_live_bytes=2_000_000, gc_full_live_bytes=2_000_000),
                    mk_marker(2, "sim_step:1:0", rss_kb=300000, gc_live_bytes=4_000_000, gc_full_live_bytes=4_000_000),
                ],
                objects=[],
                instruction_count=3,
            ),
        )
        gate_fail = self.dir / "gate_fail.json"
        rf = self.run_cli(["gate", "--baseline-measurement", base, "--candidate-measurement", worse,
                           "--out-json", gate_fail])
        self.assertEqual(rf.returncode, 1)
        self.assertEqual(json.loads(gate_fail.read_text())["overall"], "fail")
        # unmatched workload refuses comparable by default
        other = self.write(
            "other.json",
            mk_measurement(workload="other", task="arm.other.OTHER_CORRECT", instruction_count=5, objects=[]),
        )
        gate_nc = self.dir / "gate_nc.json"
        rnc = self.run_cli(["gate", "--baseline-measurement", base, "--candidate-measurement", other,
                            "--out-json", gate_nc])
        self.assertEqual(rnc.returncode, 3)
        self.assertEqual(json.loads(gate_nc.read_text(encoding="utf-8"))["overall"], "not_comparable")
        # Older measurements before skip_decoded was always recorded normalize
        # the missing key to its default, so matched probe/patch runs compare.
        legacy_opt_doc = mk_measurement(
            markers=[
                mk_marker(1, "phase:answer_start", rss_kb=90000, gc_live_bytes=900_000, gc_full_live_bytes=900_000),
                mk_marker(2, "sim_step:1:0", rss_kb=180000, gc_live_bytes=1_800_000, gc_full_live_bytes=1_800_000,
                          sharing_ratio=3.1, byte_sharing_ratio=3.1),
            ],
            objects=[],
            instruction_count=3,
        )
        legacy_opt_doc["meta"]["options"].pop("skip_decoded")
        legacy_opt = self.write("legacy_opt.json", legacy_opt_doc)
        gate_legacy = self.dir / "gate_legacy.json"
        rlg = self.run_cli(["gate", "--baseline-measurement", base,
                            "--candidate-measurement", legacy_opt,
                            "--out-json", gate_legacy])
        self.assertEqual(rlg.returncode, 0, rlg.stderr)
        gl = json.loads(gate_legacy.read_text(encoding="utf-8"))
        self.assertTrue(gl["matched_instrumentation"])
        self.assertEqual(gl["overall"], "pass")
        # A different probe source is not matched instrumentation, even when
        # all options agree; the gate refuses to call it comparable.
        probe_diff_doc = mk_measurement(
            markers=[
                mk_marker(1, "phase:answer_start", rss_kb=90000, gc_live_bytes=900_000, gc_full_live_bytes=900_000),
                mk_marker(2, "sim_step:1:0", rss_kb=180000, gc_live_bytes=1_800_000, gc_full_live_bytes=1_800_000,
                          sharing_ratio=3.1, byte_sharing_ratio=3.1),
            ],
            objects=[],
            instruction_count=3,
        )
        probe_diff_doc["meta"]["probe"]["source_sha256"] = "e" * 64
        probe_diff = self.write("probe_diff.json", probe_diff_doc)
        gate_probe = self.dir / "gate_probe.json"
        rpd = self.run_cli(["gate", "--baseline-measurement", base,
                            "--candidate-measurement", probe_diff,
                            "--out-json", gate_probe])
        self.assertEqual(rpd.returncode, 3)
        gp = json.loads(gate_probe.read_text(encoding="utf-8"))
        self.assertFalse(gp["matched_instrumentation"])
        self.assertEqual(gp["overall"], "not_comparable")
        # A different marker-patch profile is likewise not matched.
        patch_diff_doc = mk_measurement(
            markers=[
                mk_marker(1, "phase:answer_start", rss_kb=90000, gc_live_bytes=900_000, gc_full_live_bytes=900_000),
                mk_marker(2, "sim_step:1:0", rss_kb=180000, gc_live_bytes=1_800_000, gc_full_live_bytes=1_800_000,
                          sharing_ratio=3.1, byte_sharing_ratio=3.1),
            ],
            objects=[],
            instruction_count=3,
        )
        patch_diff_doc["meta"]["patched_answer"]["patch"]["replacements"].append(
            {"what": "extra_marker", "count": 1}
        )
        patch_diff = self.write("patch_diff.json", patch_diff_doc)
        gate_patch = self.dir / "gate_patch.json"
        rpt = self.run_cli(["gate", "--baseline-measurement", base,
                            "--candidate-measurement", patch_diff,
                            "--out-json", gate_patch])
        self.assertEqual(rpt.returncode, 3)
        gpt = json.loads(gate_patch.read_text(encoding="utf-8"))
        self.assertFalse(gpt["matched_instrumentation"])
        self.assertEqual(gpt["overall"], "not_comparable")

    def test_pinned_pre_programme_dev_real_p384_baseline(self):
        entry = ML.PINNED_BASELINES["dev_real_p384"]
        pinned = ML.pinned_baseline_path(entry, ROOT)
        self.assertTrue(pinned.is_file())
        self.assertEqual(entry["expected_metrics"]["peak_cgroup_bytes"], 404_275_200)
        self.assertEqual(ML.sha256_file(pinned), entry["sha256"])
        pinned_doc = json.loads(pinned.read_text(encoding="utf-8"))
        pinned_analysis = ML.analyze_measurement(pinned_doc, "pinned")
        self.assertEqual(pinned_analysis["bytes_accounting"]["cgroup_peak_bytes"], 404_275_200)
        self.assertEqual(pinned_analysis["bytes_accounting"]["peak_live_bytes"], 105_262_376)
        self.assertIs(
            ML.verify_pinned_baseline("dev_real_p384", pinned, ROOT, analysis=pinned_analysis),
            entry,
        )
        # Post-programme witnesses must not re-baseline the gate.
        post = ROOT / "research/receipts/t11_123_9-measurements/dev_real_p384_final.json"
        post_analysis = ML.analyze_measurement(json.loads(post.read_text(encoding="utf-8")), "post")
        self.assertEqual(post_analysis["bytes_accounting"]["cgroup_peak_bytes"], 454_541_312)
        with self.assertRaises(ML.PinnedBaselineError):
            ML.verify_pinned_baseline("dev_real_p384", post, ROOT, analysis=post_analysis)
        # A copy of the pinned receipt whose measured peak drifts to 454 MB fails too.
        drifted_doc = json.loads(pinned.read_text(encoding="utf-8"))
        drifted_doc["parsed"]["rss_summary"]["max_peak_bytes"] = 454_541_312
        drifted = self.write("drifted_pinned.json", drifted_doc)
        with self.assertRaises(ML.PinnedBaselineError):
            ML.verify_pinned_baseline("dev_real_p384", drifted, ROOT)

    def test_gate_pins_dev_real_p384_baseline(self):
        entry = ML.PINNED_BASELINES["dev_real_p384"]
        pinned = ML.pinned_baseline_path(entry, ROOT)
        candidate = self.write("dev_real_p384_candidate.json", json.loads(pinned.read_text(encoding="utf-8")))
        out = self.dir / "gate_pinned.json"
        r = self.run_cli(["gate", "--candidate-measurement", candidate, "--out-json", out])
        self.assertEqual(r.returncode, 0, r.stderr)
        gate = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(gate["overall"], "pass")
        self.assertEqual(gate["inputs"]["baseline"]["path"], entry["path"])
        self.assertEqual(gate["inputs"]["baseline"]["sha256"], entry["sha256"])
        self.assertEqual(gate["baseline_pin"]["workload"], "dev_real_p384")
        self.assertEqual(
            gate["baseline_pin"]["expected_metrics"]["peak_cgroup_bytes"], 404_275_200
        )
        cgroup = [m for m in gate["metrics"] if m["metric"] == "peak_cgroup_bytes"][0]
        self.assertEqual(cgroup["baseline"], 404_275_200)
        self.assertNotEqual(cgroup["baseline"], 454_541_312)
        # An explicit matching pinned baseline keeps backward compatibility.
        out_explicit = self.dir / "gate_pinned_explicit.json"
        r_exp = self.run_cli([
            "gate", "--baseline-measurement", pinned,
            "--candidate-measurement", candidate, "--out-json", out_explicit,
        ])
        self.assertEqual(r_exp.returncode, 0, r_exp.stderr)
        # Passing a post-programme receipt as the baseline is refused at the root.
        post = ROOT / "research/receipts/t11_123_9-measurements/dev_real_p384_final.json"
        out_post = self.dir / "gate_post.json"
        r_post = self.run_cli([
            "gate", "--baseline-measurement", post,
            "--candidate-measurement", candidate, "--out-json", out_post,
        ])
        self.assertEqual(r_post.returncode, 2)
        self.assertIn("pinned baseline", r_post.stderr)
        self.assertFalse(out_post.exists())
        # Adjudication re-runs the pin check and refuses a gate built with it.
        gate["inputs"]["baseline"]["path"] = ML.rel_or_str(post, ROOT)
        gate["inputs"]["baseline"]["sha256"] = ML.sha256_file(post)
        bad_gate = self.write("gate_post_input.json", gate)
        r_adj = self.run_cli(["adjudicate", "--gate", bad_gate])
        self.assertNotEqual(r_adj.returncode, 0)
        self.assertIn("pinned baseline", r_adj.stderr)

    def test_probe_patch_is_measurement_only_and_handles_all_anchors(self):
        parts = [
            TMD.CSAT_MARK_OLD,
            TMD.CSAT_MARK_AT_OLD,
            TMD.CSAT_MARK_GOAL_OLD,
            TMD.DECODED_OLD,
            TMD.PROPAGATE_OLD,
            TMD.PROVE_BOUND_OLD,
        ]
        parts.extend(old for _, old, _ in TMD.BRIDGE_STAGE_PATCHES)
        parts.extend(old for _, old, _ in TMD.SOLVE_TRACE_PATCHES)
        parts.append("ARM_ACCSTEPS_TAC execth [`SP`] (1--3)")
        synthetic = "\n".join(parts)
        patched, meta = TMD.patch_phase_answer(synthetic)
        self.assertIn("Tek_mem_probe.wrap_tactic", patched)
        self.assertIn("Tek_mem_probe.mark_tac", patched)
        self.assertIn("Tek_mem_probe.trace_stage", patched)
        self.assertIn("Tek_mem_probe.step_mark", patched)
        self.assertEqual(meta["answer_bytes"], len(patched.encode("utf-8")))
        self.assertEqual(meta["answer_sha256"], TMD.sha256_bytes(patched.encode("utf-8")))
        whats = [r["what"] for r in meta["replacements"]]
        self.assertIn("trace_unit_elim", whats)
        self.assertIn("simulation_step_wrapper", whats)
        self.assertTrue(all(r["count"] == 1 for r in meta["replacements"]))
        # Metadata contains counts and digests only; not the synthetic marker text.
        meta_text = json.dumps(meta, sort_keys=True)
        self.assertNotIn("ARM_ACCSTEPS_TAC", meta_text)
        self.assertNotIn("BRIDGE_FWD_MONT_DECODED_TAC", meta_text)

    def test_patch_compat_preserves_legacy_code_path(self):
        parts = [
            TMD.CSAT_MARK_OLD,
            TMD.CSAT_MARK_AT_OLD,
            TMD.CSAT_MARK_GOAL_OLD,
            TMD.DECODED_OLD,
            TMD.PROPAGATE_OLD,
            TMD.LEGACY_ANCHORS["trace_prove_bound"][0],
        ]
        for what, old, _new in TMD.SOLVE_TRACE_PATCHES:
            if what in TMD.LEGACY_ANCHORS:
                parts.append(TMD.LEGACY_ANCHORS[what][0])
            else:
                parts.append(old)
        for what, anchor, _replacement in TMD.BRIDGE_STAGE_PATCHES:
            if what in TMD.LEGACY_ANCHORS:
                parts.append(TMD.LEGACY_ANCHORS[what][0])
            else:
                parts.append(anchor)
        parts.append("ARM_ACCSTEPS_TAC execth [`SP`] (1--3)")
        legacy = "\n".join(parts)
        patched, meta = TMD.patch_phase_answer(legacy)
        # The marker profile is identical to the current-instrumentation one.
        current_parts = [
            TMD.CSAT_MARK_OLD,
            TMD.CSAT_MARK_AT_OLD,
            TMD.CSAT_MARK_GOAL_OLD,
            TMD.DECODED_OLD,
            TMD.PROPAGATE_OLD,
            TMD.PROVE_BOUND_OLD,
        ]
        current_parts.extend(old for _, old, _ in TMD.SOLVE_TRACE_PATCHES)
        current_parts.extend(a for _, a, _ in TMD.BRIDGE_STAGE_PATCHES)
        current_parts.append("ARM_ACCSTEPS_TAC execth [`SP`] (1--3)")
        _patched_cur, meta_cur = TMD.patch_phase_answer("\n".join(current_parts))
        prof = lambda m: [(r["what"], r["count"]) for r in m["replacements"]]
        self.assertEqual(prof(meta), prof(meta_cur))
        # Legacy baseline code must remain on `prove(... INT_ARITH_TAC)`, not be
        # rewritten to the new bounded dispatcher.
        self.assertIn("let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in", patched)
        self.assertNotIn("fwd_prove_imps \"fwd_try_force_atom\"", patched)

    def test_compile_memory_policy_adds_linscan_without_clobbering_ocamlparam(self):
        self.assertEqual(TMD.COMPILE_OCAMLPARAM, "_,linscan=1")
        env = {}
        self.assertEqual(TMD.apply_compile_memory_policy(env)["OCAMLPARAM"], "_,linscan=1")
        existing = {"OCAMLPARAM": "_,verbose=1"}
        merged = TMD.apply_compile_memory_policy(existing)["OCAMLPARAM"]
        self.assertEqual(merged, "_,verbose=1,_,linscan=1")

    def test_parse_objects_and_rss_summary(self):
        transcript = self.dir / "verdict.transcript"
        transcript.write_text(
            "TEK_MEM label=phase:answer_start seq=1 gc_live_bytes=1000\n"
            "TEK_OBJ seq=1 label=phase:answer_start role=goal idx=-1 hash=abcd tree_nodes=5 tree_bytes=40 unique_nodes=4 unique_bytes=32 depth=3 dep_edges=5\n"
            "irrelevant line\n",
            encoding="utf-8",
        )
        mem = TMD.parse_mem_lines(transcript)
        objs = TMD.parse_obj_lines(transcript)
        self.assertEqual(len(mem), 1)
        self.assertEqual(mem[0]["gc_live_bytes"], 1000)
        self.assertEqual(len(objs), 1)
        self.assertEqual(objs[0]["role"], "goal")
        self.assertEqual(objs[0]["hash"], "abcd")
        rss = self.dir / "rss.jsonl"
        rss.write_text(
            json.dumps({"elapsed_s": 0.0, "epoch_s": 1.0, "memory_current_bytes": 100, "memory_peak_bytes": 100, "sample_index": 0}) + "\n"
            + json.dumps({"elapsed_s": 1.0, "epoch_s": 2.0, "memory_current_bytes": 300, "memory_peak_bytes": 300, "sample_index": 1}) + "\n",
            encoding="utf-8",
        )
        summary = TMD.summarize_rss_log(rss)
        self.assertEqual(summary["max_bytes"], 300)
        self.assertEqual(summary["n_samples"], 2)

    def test_probe_source_has_required_accounting_fields(self):
        text = PROBE.read_text(encoding="utf-8")
        for token in (
            "Gc.stat ()", "gc_full_live_bytes", "gc_live_bytes", "gc_alloc_bytes",
            "unique_node_bytes", "tree_node_bytes", "byte_sharing_ratio",
            "goal_unique_bytes", "largest_asl_term_unique_bytes",
            "thm_max_unique_bytes", "hyps_total_tree_bytes",
            "TEK_OBJ", "TEK_MEM", "read_file_opt \"/proc/self/smaps_rollup\"",
            "memory.current", "TEK_MEMPROF", "Gc.Memprof", "TEK_MEM_PROBE_TRACE",
        ):
            self.assertIn(token, text, token)

    def test_decision_0028_scope_and_authorization(self):
        text = DECISION_0028.read_text(encoding="utf-8")
        self.assertRegex(text, r"(?m)^authorized-max-gb:\s*23\s*$")
        self.assertNotRegex(text, r"(?m)^authorized-hard-max-gb:")
        normalized = " ".join(text.lower().split())
        for phrase in (
            "development diagnosis only",
            "not a sealed attempt",
            "no sealed claim",
            "cgroup-only",
            "reserve",
            "swap",
            "competitor",
            "never bypassed",
        ):
            self.assertIn(phrase, normalized)

    def test_proof_consultations_log_stays_empty(self):
        p = ROOT / "research" / "axis-a" / "proof-consultations.jsonl"
        self.assertTrue(p.is_file())
        self.assertEqual(p.read_text(encoding="utf-8"), "")

    def test_committed_ledger_if_present_is_fresh_and_valid(self):
        ledger = ROOT / "research" / "axis-a" / "mathematical-memory-ledger.json"
        if not ledger.is_file():
            self.skipTest("committed ledger not yet generated in this worktree")
        doc = json.loads(ledger.read_text(encoding="utf-8"))
        self.assertEqual(ML.validate_ledger(doc), [])
        # Rebuild from stored input paths via adjudicate (without --measurement).
        r = self.run_cli(["adjudicate", "--ledger", ledger])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("adjudicate=ok", r.stdout)


if __name__ == "__main__":
    unittest.main()
