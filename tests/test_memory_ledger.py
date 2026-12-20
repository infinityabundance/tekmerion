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
DECISION_0029 = ROOT / "research" / "decisions" / "0029-runtime-stage-cgroup-gate.md"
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


def add_rss_stage(
    doc,
    *,
    runtime_stage_max_current_bytes,
    compile_stage_samples=2,
    runtime_stage_samples=8,
    boundary_epoch_s=1000.0,
    stage_input="/tmp/rss-samples.jsonl",
    **overrides,
):
    overall = doc["parsed"].get("rss_summary", {}).get("max_peak_bytes") or 0
    stage = {
        "schema": ML.RUNTIME_STAGE_ATTRIBUTION_SCHEMA,
        "input": stage_input,
        "boundary_epoch_s": boundary_epoch_s,
        "boundary_source": "capture/sealed.exe mtime (link completion, before kernel launch)",
        "compile_stage_samples": compile_stage_samples,
        "compile_stage_max_current_bytes": 50_000_000,
        "compile_stage_peak_bytes": 50_000_000,
        "runtime_stage_samples": runtime_stage_samples,
        "runtime_stage_max_current_bytes": runtime_stage_max_current_bytes,
        "runtime_stage_cumulative_peak_bytes": overall,
        "first_runtime_sample_peak_bytes": overall,
        "peak_through_first_runtime_sample_bytes": overall,
        "peak_stage": "compile",
        "note": "test fixture",
    }
    stage.update(overrides)
    doc["parsed"]["rss_stage_attribution"] = stage
    rs = doc["parsed"].setdefault("rss_summary", {})
    rs["n_samples"] = stage["compile_stage_samples"] + stage["runtime_stage_samples"]
    rs["path"] = stage_input
    rs["input"] = stage_input
    return doc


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
        self.assertEqual(
            TMD.COMPILE_OCAMLPARAM,
            "_,linscan=1,nodynlink=1,compact=1",
        )
        env = {}
        self.assertEqual(
            TMD.apply_compile_memory_policy(env)["OCAMLPARAM"],
            "_,linscan=1,nodynlink=1,compact=1",
        )
        existing = {"OCAMLPARAM": "_,verbose=1"}
        merged = TMD.apply_compile_memory_policy(existing)["OCAMLPARAM"]
        self.assertEqual(merged, "_,verbose=1,_,linscan=1,nodynlink=1,compact=1")

    def test_measurement_taxonomy_report_and_honest_unavailable(self):
        required = {
            "peak_rss_kb", "peak_pss_kb", "cgroup_memory_peak_bytes",
            "runtime_stage_cgroup_peak_bytes",
            "live_ocaml_heap_bytes", "reserved_ocaml_heap_bytes",
            "cumulative_allocations_bytes", "post_failure_live_heap_bytes",
            "post_failure_rss_kb", "mathematical_node_count",
        }
        self.assertTrue(required.issubset(set(ML.TAXONOMY_FIELD_ORDER)))
        for field in required:
            spec = ML.TAXONOMY_FIELDS[field]
            for key in ("unit", "definition", "semantics", "source_kind",
                        "comparable_across_runs", "comparability_requirements"):
                self.assertIn(key, spec, field)
        m = self.write("m.json", mk_measurement())
        out_json = self.dir / "taxonomy.json"
        out_md = self.dir / "taxonomy.md"
        failure_probe = ROOT / "research/receipts/t11_124_3-measurements/failed_proof_heap_probe_single.out"
        args = ["taxonomy", "--measurement", m, "--out-json", out_json, "--out-md", out_md]
        if failure_probe.is_file():
            args.extend(["--failure-probe", failure_probe])
        r = self.run_cli(args)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("taxonomy=ok", r.stdout)
        doc = json.loads(out_json.read_text(encoding="utf-8"))
        self.assertEqual(doc["schema"], ML.TAXONOMY_SCHEMA)
        self.assertEqual(ML.validate_taxonomy_report(doc), [])
        self.assertFalse(doc["provenance"]["protected_paths_read"])
        self.assertFalse(doc["provenance"]["answer_text_read"])
        w = doc["workloads"][0]
        self.assertEqual(w["validation"], {"ok": True, "problems": []})
        fields = w["fields"]
        self.assertEqual(set(fields), required)
        self.assertEqual(fields["peak_rss_kb"]["value"], 1060)
        self.assertEqual(fields["peak_rss_kb"]["source_kind"], "marker")
        self.assertEqual(fields["peak_pss_kb"]["value"], 954)
        self.assertEqual(fields["cgroup_memory_peak_bytes"]["value"], 1_000_000)
        self.assertEqual(fields["cgroup_memory_peak_bytes"]["source_kind"], "cgroup")
        rt = fields["runtime_stage_cgroup_peak_bytes"]
        self.assertFalse(rt["available"])
        self.assertEqual(rt["status"], "unavailable")
        self.assertIsNone(rt["value"])
        self.assertIn("rss_stage_attribution", rt["reason"])
        self.assertEqual(rt["source_kind"], "cgroup")
        self.assertEqual(fields["live_ocaml_heap_bytes"]["value"], 2_800_000)
        self.assertEqual(fields["live_ocaml_heap_bytes"]["details"]["preferred_live_source"], "full_gc")
        self.assertEqual(fields["reserved_ocaml_heap_bytes"]["value"], 23_200)
        self.assertEqual(fields["cumulative_allocations_bytes"]["value"], 5_000_000)
        self.assertEqual(fields["cumulative_allocations_bytes"]["source_kind"], "aggregate")
        node = fields["mathematical_node_count"]["value"]
        self.assertEqual(node["unique_nodes"], 106)
        self.assertEqual(node["total_nodes"], 212)
        self.assertEqual(node["sharing_ratio"], 2.0)
        self.assertTrue(fields["mathematical_node_count"]["details"]["not_inferred_from_rss"])
        # Honest unavailable fields: value null, status unavailable, explicit reason.
        for name in ("post_failure_live_heap_bytes", "post_failure_rss_kb"):
            f = fields[name]
            self.assertFalse(f["available"])
            self.assertEqual(f["status"], "unavailable")
            self.assertIsNone(f["value"])
            self.assertTrue(f["reason"])
        md = out_md.read_text(encoding="utf-8")
        self.assertIn("Measurement taxonomy", md)
        self.assertIn("unavailable", md)
        if failure_probe.is_file():
            aux = doc["auxiliary_failure_probe"]
            self.assertTrue(all("outcome" in c["raw"] for c in aux["cases"]))
            self.assertTrue(any(c["raw"].get("nvars") == 5 and c["raw"].get("nassms") == 30
                                for c in aux["cases"]))
            self.assertIn("post_failure_rss_kb is unavailable", aux["parser_note"])

        # Validation refuses missing/mismatched fields and fabricated unavailable values.
        bad = json.loads(out_json.read_text(encoding="utf-8"))
        del bad["workloads"][0]["fields"]["peak_pss_kb"]
        self.assertTrue(ML.validate_taxonomy_report(bad))
        bad = json.loads(out_json.read_text(encoding="utf-8"))
        bad["workloads"][0]["fields"]["post_failure_rss_kb"]["value"] = 123
        self.assertTrue(ML.validate_taxonomy_report(bad))
        bad = json.loads(out_json.read_text(encoding="utf-8"))
        bad["workloads"][0]["fields"]["peak_rss_kb"]["unit"] = "bytes"
        self.assertTrue(ML.validate_taxonomy_report(bad))

        # Mathematical node count is not inferred from RSS/cgroup when absent.
        markers = [mk_marker(1, "phase:answer_start", unique_nodes=0, total_nodes=0,
                             sharing_ratio=0.0, rss_kb=999999, cg_current_bytes=999999999)]
        no_nodes = self.write("no_nodes.json", mk_measurement(
            markers=markers, objects=[],
            rss_summary={"max_bytes": 999999999, "max_peak_bytes": 999999999, "n_samples": 1},
        ))
        out_nodes = self.dir / "taxonomy_no_nodes.json"
        rn = self.run_cli(["taxonomy", "--measurement", no_nodes, "--out-json", out_nodes])
        self.assertEqual(rn.returncode, 0, rn.stderr)
        doc_node = json.loads(out_nodes.read_text(encoding="utf-8"))
        wf = doc_node["workloads"][0]["fields"]
        self.assertEqual(wf["peak_rss_kb"]["status"], "measured")
        self.assertFalse(wf["mathematical_node_count"]["available"])
        self.assertIsNone(wf["mathematical_node_count"]["value"])
        self.assertIn("unique_nodes", wf["mathematical_node_count"]["reason"])

        # A structured post-failure record is reported as measured, separately from RSS.
        pf_doc = mk_measurement()
        pf_doc["meta"]["post_failure"] = {
            "live_heap_bytes": 123456,
            "reserved_heap_bytes": 789012,
            "rss_kb": 4321,
            "source": "synthetic-failure-probe",
            "phase": "post_failure",
        }
        pf_tax = ML.extract_measurement_taxonomy(pf_doc)
        self.assertTrue(pf_tax["fields"]["post_failure_live_heap_bytes"]["available"])
        self.assertEqual(pf_tax["fields"]["post_failure_live_heap_bytes"]["value"], 123456)
        self.assertEqual(pf_tax["fields"]["post_failure_rss_kb"]["value"], 4321)
        self.assertEqual(pf_tax["fields"]["post_failure_rss_kb"]["unit"], "kB")
        self.assertEqual(pf_tax["validation"]["problems"], [])

        # Valid stage attribution exposes the sampled runtime-stage cgroup metric
        # with explicit provenance, separate from the whole-run cgroup peak.
        staged_doc = mk_measurement()
        staged_doc["parsed"]["rss_summary"]["max_peak_bytes"] = 500_000_000
        staged_doc["parsed"]["rss_summary"]["max_bytes"] = 100_000_000
        add_rss_stage(staged_doc, runtime_stage_max_current_bytes=100_000_000)
        staged_tax = ML.extract_measurement_taxonomy(staged_doc)
        sf = staged_tax["fields"]["runtime_stage_cgroup_peak_bytes"]
        self.assertTrue(sf["available"])
        self.assertEqual(sf["status"], "measured")
        self.assertEqual(sf["value"], 100_000_000)
        self.assertEqual(sf["source_kind"], "cgroup")
        self.assertEqual(sf["provenance"]["source_field"], ML.RUNTIME_STAGE_SOURCE_FIELD)
        self.assertTrue(sf["details"]["excludes_compile_stage"])
        self.assertEqual(staged_tax["validation"]["problems"], [])

    def test_gate_compile_policy_and_taxonomy_classification(self):
        base_doc = mk_measurement(workload="toy_cfg")
        base = self.write("base_cfg.json", base_doc)
        linscan_doc = mk_measurement(workload="toy_cfg")
        linscan_doc["meta"]["compile_memory_policy"] = {
            "ocamlparam": "_,linscan=1",
            "scope": "measurement harness compile only",
        }
        linscan = self.write("linscan_cfg.json", linscan_doc)
        out = self.dir / "gate_cfg.json"
        r = self.run_cli(["gate", "--baseline-measurement", base,
                          "--candidate-measurement", linscan, "--out-json", out])
        self.assertEqual(r.returncode, 3, r.stderr)
        gate = json.loads(out.read_text(encoding="utf-8"))
        self.assertFalse(gate["comparable"])
        self.assertFalse(gate["matched_instrumentation"])
        self.assertEqual(gate["overall"], "not_comparable")
        cp = gate["instrumentation"]["compile_memory_policy"]
        self.assertFalse(cp["matched"])
        self.assertEqual(cp["classification"], "mismatch_recorded_vs_unrecorded")
        self.assertTrue(any("compile_memory_policy_mismatch" in x
                            for x in gate["comparability_reasons"]))
        self.assertTrue(gate["taxonomy"]["schema_ok"])
        self.assertIn("post_failure_rss_kb", gate["taxonomy"]["both_unavailable_fields"])
        self.assertIn("peak_rss_kb", gate["taxonomy"]["measured_in_both_fields"])

        # Both record the same explicit policy -> matched.
        base_linscan_doc = json.loads(json.dumps(base_doc))
        base_linscan_doc["meta"]["compile_memory_policy"] = {
            "ocamlparam": "_,linscan=1",
            "scope": "measurement harness compile only",
        }
        base_linscan = self.write("base_linscan.json", base_linscan_doc)
        out2 = self.dir / "gate_cfg_same.json"
        r2 = self.run_cli(["gate", "--baseline-measurement", base_linscan,
                           "--candidate-measurement", linscan, "--out-json", out2])
        self.assertEqual(r2.returncode, 0, r2.stderr)
        g2 = json.loads(out2.read_text(encoding="utf-8"))
        self.assertTrue(g2["matched_instrumentation"])
        self.assertTrue(g2["comparable"])
        self.assertEqual(g2["overall"], "pass")
        self.assertEqual(g2["instrumentation"]["compile_memory_policy"]["classification"], "matched")

        # Two different recorded policies are not matched.
        other_doc = mk_measurement(workload="toy_cfg")
        other_doc["meta"]["compile_memory_policy"] = {"ocamlparam": "_,compact=1"}
        other = self.write("other_cfg.json", other_doc)
        out3 = self.dir / "gate_cfg_other.json"
        r3 = self.run_cli(["gate", "--baseline-measurement", base_linscan,
                           "--candidate-measurement", other, "--out-json", out3])
        self.assertEqual(r3.returncode, 3, r3.stderr)
        g3 = json.loads(out3.read_text(encoding="utf-8"))
        self.assertFalse(g3["matched_instrumentation"])
        self.assertEqual(g3["instrumentation"]["compile_memory_policy"]["classification"], "mismatch")

    def test_pinned_pin_preserved_and_matched_policy_pair(self):
        entry = ML.PINNED_BASELINES["dev_real_p384"]
        pinned = ML.pinned_baseline_path(entry, ROOT)
        pinned_doc = json.loads(pinned.read_text(encoding="utf-8"))
        # Pinned baseline vs linscan candidate is not matched, pin unchanged.
        cand_doc = json.loads(json.dumps(pinned_doc))
        cand_doc["meta"]["compile_memory_policy"] = {"ocamlparam": "_,linscan=1"}
        cand = self.write("pinned_candidate_linscan.json", cand_doc)
        out = self.dir / "gate_pin_policy.json"
        r = self.run_cli(["gate", "--candidate-measurement", cand, "--out-json", out])
        self.assertEqual(r.returncode, 3, r.stderr)
        gate = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(gate["overall"], "not_comparable")
        self.assertFalse(gate["matched_instrumentation"])
        self.assertEqual(gate["instrumentation"]["compile_memory_policy"]["classification"],
                         "mismatch_recorded_vs_unrecorded")
        self.assertEqual(gate["baseline_pin"]["expected_metrics"]["peak_cgroup_bytes"], 404_275_200)
        self.assertEqual(gate["permanent_pin"]["expected_metrics"]["peak_cgroup_bytes"], 404_275_200)
        self.assertEqual(ML.PINNED_BASELINES["dev_real_p384"]["expected_metrics"]["peak_cgroup_bytes"],
                         404_275_200)
        self.assertEqual(ML.sha256_file(pinned), entry["sha256"])

        # Existing post-policy witness receipt classifies as not comparable to the pin.
        witness = ROOT / "research/receipts/t11_126_3-measurements/dev_real_p384.json"
        if witness.is_file():
            out_w = self.dir / "gate_witness_class.json"
            rw = self.run_cli(["gate", "--candidate-measurement", witness, "--out-json", out_w])
            self.assertEqual(rw.returncode, 3, rw.stderr)
            gw = json.loads(out_w.read_text(encoding="utf-8"))
            self.assertEqual(gw["overall"], "not_comparable")
            self.assertEqual(gw["instrumentation"]["compile_memory_policy"]["classification"],
                             "mismatch_recorded_vs_unrecorded")
            self.assertEqual(gw["permanent_pin"]["expected_metrics"]["peak_cgroup_bytes"], 404_275_200)

        # Supplemental matched-policy comparison uses a non-pin baseline only
        # with the explicit flag, keeps the pin recorded, and is adjudicable.
        base_doc = json.loads(json.dumps(pinned_doc))
        base_doc["meta"]["compile_memory_policy"] = {"ocamlparam": "_,linscan=1"}
        matched_base = self.write("matched_policy_base.json", base_doc)
        matched_base_sha = ML.sha256_file(matched_base)
        self.assertNotEqual(matched_base_sha, entry["sha256"])
        # Default gate still refuses this non-pin baseline for the pinned workload.
        out_refuse = self.dir / "gate_refuse_nonpin.json"
        rr = self.run_cli(["gate", "--baseline-measurement", matched_base,
                           "--candidate-measurement", cand, "--out-json", out_refuse])
        self.assertEqual(rr.returncode, 2)
        self.assertIn("pinned baseline", rr.stderr)
        self.assertFalse(out_refuse.exists())
        # Explicit matched-policy comparison succeeds and records the permanent pin.
        out_pair = self.dir / "gate_matched_pair.json"
        rp = self.run_cli(["gate", "--baseline-measurement", matched_base,
                           "--candidate-measurement", cand, "--out-json", out_pair,
                           "--matched-policy-comparison"])
        self.assertEqual(rp.returncode, 0, rp.stderr)
        gp = json.loads(out_pair.read_text(encoding="utf-8"))
        self.assertEqual(gp["comparison_mode"], "matched_policy_pair")
        self.assertTrue(gp["comparable"])
        self.assertTrue(gp["matched_instrumentation"])
        self.assertTrue(gp["matched_workload"])
        self.assertEqual(gp["overall"], "pass")
        self.assertFalse(gp["baseline_is_permanent_pin"])
        self.assertIsNone(gp["baseline_pin"])
        self.assertEqual(gp["permanent_pin"]["expected_metrics"]["peak_cgroup_bytes"], 404_275_200)
        self.assertTrue(gp["permanent_pin_verified"])
        rpa = self.run_cli(["adjudicate", "--gate", out_pair])
        self.assertEqual(rpa.returncode, 0, rpa.stderr)
        self.assertIn("adjudicate=ok", rpa.stdout)
        # matched-policy mode refuses an unrecorded baseline or candidate policy.
        unrecorded = self.write("unrecorded_candidate.json", pinned_doc)
        out_bad = self.dir / "gate_matched_bad.json"
        rb = self.run_cli(["gate", "--baseline-measurement", matched_base,
                           "--candidate-measurement", unrecorded, "--out-json", out_bad,
                           "--matched-policy-comparison"])
        self.assertEqual(rb.returncode, 2)
        self.assertIn("matched policy comparison", rb.stderr)
        self.assertFalse(out_bad.exists())
        # The flag never replaces an omitted baseline (which resolves to the pin).
        out_nb = self.dir / "gate_matched_no_baseline.json"
        rnb = self.run_cli(["gate", "--candidate-measurement", cand,
                            "--out-json", out_nb, "--matched-policy-comparison"])
        self.assertEqual(rnb.returncode, 2)
        self.assertIn("requires an explicit --baseline-measurement", rnb.stderr)
        self.assertFalse(out_nb.exists())

    def test_gate_runtime_stage_scope_supplemental_and_overall_honest(self):
        entry = ML.PINNED_BASELINES["dev_real_p384"]
        pinned = ML.pinned_baseline_path(entry, ROOT)
        self.assertEqual(entry["expected_metrics"]["peak_cgroup_bytes"], 404_275_200)
        self.assertEqual(ML.sha256_file(pinned), entry["sha256"])

        policy = "_,linscan=1,nodynlink=1,compact=1"
        base_doc = mk_measurement(workload="toy_stage")
        base_doc["meta"]["compile_memory_policy"] = {"ocamlparam": policy}
        base_doc["parsed"]["rss_summary"]["max_peak_bytes"] = 500_000_000
        base_doc["parsed"]["rss_summary"]["max_bytes"] = 100_000_000
        add_rss_stage(base_doc, runtime_stage_max_current_bytes=100_000_000)
        base = self.write("stage_base.json", base_doc)

        cand_doc = mk_measurement(workload="toy_stage")
        cand_doc["meta"]["compile_memory_policy"] = {"ocamlparam": policy}
        cand_doc["parsed"]["rss_summary"]["max_peak_bytes"] = 600_000_000
        cand_doc["parsed"]["rss_summary"]["max_bytes"] = 101_000_000
        add_rss_stage(cand_doc, runtime_stage_max_current_bytes=101_000_000)
        cand = self.write("stage_cand.json", cand_doc)

        out_overall = self.dir / "gate_overall.json"
        r = self.run_cli([
            "gate", "--baseline-measurement", base, "--candidate-measurement", cand,
            "--matched-policy-comparison", "--out-json", out_overall,
        ])
        self.assertEqual(r.returncode, 1, r.stderr)
        go = json.loads(out_overall.read_text(encoding="utf-8"))
        self.assertEqual(go["gate_scope"], "overall")
        self.assertFalse(go["gate_scope_info"]["supplemental"])
        self.assertEqual(go["overall"], "fail")
        cg = [m for m in go["metrics"] if m["metric"] == "peak_cgroup_bytes"][0]
        self.assertEqual(cg["baseline"], 500_000_000)
        self.assertEqual(cg["candidate"], 600_000_000)
        self.assertEqual(cg["status"], "fail")
        self.assertEqual(go["thresholds"]["peak_cgroup_factor"], 1.10)

        out_stage = self.dir / "gate_runtime_stage.json"
        rs = self.run_cli([
            "gate", "--baseline-measurement", base, "--candidate-measurement", cand,
            "--matched-policy-comparison", "--gate-scope", "runtime_stage",
            "--out-json", out_stage,
        ])
        self.assertEqual(rs.returncode, 0, rs.stderr)
        gs = json.loads(out_stage.read_text(encoding="utf-8"))
        self.assertEqual(gs["gate_scope"], "runtime_stage")
        self.assertTrue(gs["gate_scope_info"]["supplemental"])
        self.assertEqual(gs["gate_scope_info"]["cgroup_metric"], ML.RUNTIME_STAGE_METRIC)
        self.assertEqual(gs["comparison_mode"], "matched_policy_pair")
        self.assertEqual(gs["overall"], "pass")
        stage_metric = [m for m in gs["metrics"] if m["metric"] == ML.RUNTIME_STAGE_METRIC][0]
        self.assertEqual(stage_metric["baseline"], 100_000_000)
        self.assertEqual(stage_metric["candidate"], 101_000_000)
        self.assertEqual(stage_metric["status"], "pass")
        self.assertEqual(stage_metric["ratio"], 1.01)
        self.assertFalse(any(m["metric"] == "peak_cgroup_bytes" for m in gs["metrics"]))
        self.assertTrue(gs["cgroup_stage_attribution"]["baseline"]["available"])
        self.assertTrue(gs["cgroup_stage_attribution"]["candidate"]["available"])
        ref = gs["reference_metrics"][0]
        self.assertEqual(ref["metric"], "peak_cgroup_bytes")
        self.assertFalse(ref["gating"])
        self.assertEqual(ref["baseline"], 500_000_000)
        self.assertEqual(ref["candidate"], 600_000_000)
        self.assertEqual(ref["ratio"], 1.2)
        self.assertEqual(ref["status"], "informational_excluded_from_runtime_stage_scope")

        # Runtime-stage scope fails when its own metric exceeds the unchanged 1.10 factor.
        worse_doc = json.loads(json.dumps(cand_doc))
        worse_doc["parsed"]["rss_stage_attribution"]["runtime_stage_max_current_bytes"] = 111_000_000
        worse_doc["parsed"]["rss_summary"]["max_bytes"] = 111_000_000
        worse = self.write("stage_worse.json", worse_doc)
        out_worse = self.dir / "gate_runtime_stage_worse.json"
        rw = self.run_cli([
            "gate", "--baseline-measurement", base, "--candidate-measurement", worse,
            "--matched-policy-comparison", "--gate-scope", "runtime_stage",
            "--out-json", out_worse,
        ])
        self.assertEqual(rw.returncode, 1, rw.stderr)
        gw = json.loads(out_worse.read_text(encoding="utf-8"))
        self.assertEqual(gw["overall"], "fail")
        wm = [m for m in gw["metrics"] if m["metric"] == ML.RUNTIME_STAGE_METRIC][0]
        self.assertEqual(wm["status"], "fail")

        for gate_path in (out_overall, out_stage, out_worse):
            ra = self.run_cli(["adjudicate", "--gate", gate_path])
            self.assertEqual(ra.returncode, 0, ra.stderr)
            self.assertIn("adjudicate=ok", ra.stdout)

    def test_gate_runtime_stage_missing_or_stale_fails_closed(self):
        policy = "_,linscan=1"
        base_doc = mk_measurement(workload="toy_stage_missing")
        base_doc["meta"]["compile_memory_policy"] = {"ocamlparam": policy}
        # Historical-style baseline deliberately lacks rss_stage_attribution.
        cand_doc = mk_measurement(workload="toy_stage_missing")
        cand_doc["meta"]["compile_memory_policy"] = {"ocamlparam": policy}
        cand_doc["parsed"]["rss_summary"]["max_peak_bytes"] = 500_000_000
        cand_doc["parsed"]["rss_summary"]["max_bytes"] = 100_000_000
        add_rss_stage(cand_doc, runtime_stage_max_current_bytes=100_000_000)
        base = self.write("missing_stage_base.json", base_doc)
        cand = self.write("missing_stage_cand.json", cand_doc)
        out = self.dir / "gate_missing_stage.json"
        r = self.run_cli([
            "gate", "--baseline-measurement", base, "--candidate-measurement", cand,
            "--matched-policy-comparison", "--gate-scope", "runtime_stage",
            "--out-json", out,
        ])
        self.assertEqual(r.returncode, 3, r.stderr)
        g = json.loads(out.read_text(encoding="utf-8"))
        self.assertFalse(g["comparable"])
        self.assertEqual(g["overall"], "not_comparable")
        self.assertTrue(any(
            "runtime_stage_attribution_unavailable: baseline" in x
            for x in g["comparability_reasons"]
        ))
        m = [x for x in g["metrics"] if x["metric"] == ML.RUNTIME_STAGE_METRIC][0]
        self.assertEqual(m["status"], "not_comparable")
        self.assertIsNone(m["pass"])
        self.assertIsNone(m["baseline"])
        self.assertFalse(g["cgroup_stage_attribution"]["baseline"]["available"])
        self.assertIn(
            "missing parsed.rss_stage_attribution",
            g["cgroup_stage_attribution"]["baseline"]["reasons"],
        )
        ra = self.run_cli(["adjudicate", "--gate", out])
        self.assertEqual(ra.returncode, 0, ra.stderr)
        self.assertIn("adjudicate=ok", ra.stdout)

        valid_base_doc = mk_measurement(workload="toy_stage_stale")
        valid_base_doc["meta"]["compile_memory_policy"] = {"ocamlparam": policy}
        valid_base_doc["parsed"]["rss_summary"]["max_peak_bytes"] = 500_000_000
        valid_base_doc["parsed"]["rss_summary"]["max_bytes"] = 100_000_000
        add_rss_stage(valid_base_doc, runtime_stage_max_current_bytes=100_000_000)
        valid_base = self.write("stale_base.json", valid_base_doc)
        valid_cand_doc = mk_measurement(workload="toy_stage_stale")
        valid_cand_doc["meta"]["compile_memory_policy"] = {"ocamlparam": policy}
        valid_cand_doc["parsed"]["rss_summary"]["max_peak_bytes"] = 600_000_000
        valid_cand_doc["parsed"]["rss_summary"]["max_bytes"] = 101_000_000
        add_rss_stage(valid_cand_doc, runtime_stage_max_current_bytes=101_000_000)
        variants = [
            ("wrong_schema", {"schema": "tekmerion.rss-stage-summary/v0"}, "schema"),
            ("stage_error", {"error": "OSError: unreadable rss log"}, "rss_stage_attribution error"),
            ("zero_runtime_samples", {"runtime_stage_samples": 0}, "runtime_stage_samples"),
            ("sample_count_mismatch", {"compile_stage_samples": 99}, "stage sample count"),
            ("exceeds_overall", {"runtime_stage_max_current_bytes": 700_000_000}, "exceeds overall cgroup_peak_bytes"),
            ("missing_metric", {"runtime_stage_max_current_bytes": None}, "runtime_stage_max_current_bytes"),
            ("bad_boundary", {"boundary_epoch_s": -1}, "boundary_epoch_s"),
        ]
        for name, mutation, expected_reason in variants:
            vdoc = json.loads(json.dumps(valid_cand_doc))
            vdoc["parsed"]["rss_stage_attribution"].update(mutation)
            if name == "exceeds_overall":
                vdoc["parsed"]["rss_summary"]["max_bytes"] = 700_000_000
            vpath = self.write(f"stale_{name}.json", vdoc)
            vout = self.dir / f"gate_stale_{name}.json"
            rv = self.run_cli([
                "gate", "--baseline-measurement", valid_base, "--candidate-measurement", vpath,
                "--matched-policy-comparison", "--gate-scope", "runtime_stage",
                "--out-json", vout,
            ])
            self.assertEqual(rv.returncode, 3, f"{name}: {rv.stderr}")
            gv = json.loads(vout.read_text(encoding="utf-8"))
            self.assertFalse(gv["comparable"], name)
            self.assertEqual(gv["overall"], "not_comparable", name)
            self.assertFalse(gv["cgroup_stage_attribution"]["candidate"]["available"], name)
            self.assertTrue(
                any(
                    expected_reason in x
                    for x in gv["cgroup_stage_attribution"]["candidate"]["reasons"]
                ),
                f"{name}: {gv['cgroup_stage_attribution']['candidate']['reasons']}",
            )
            vm = [x for x in gv["metrics"] if x["metric"] == ML.RUNTIME_STAGE_METRIC][0]
            self.assertEqual(vm["status"], "not_comparable", name)
            self.assertIsNone(vm["pass"], name)

        # Mismatched compile policy remains a refusal in matched-policy mode.
        mismatch_doc = json.loads(json.dumps(valid_cand_doc))
        mismatch_doc["meta"]["compile_memory_policy"] = {"ocamlparam": "_,compact=1"}
        mismatch = self.write("stage_mismatch_policy.json", mismatch_doc)
        out_mismatch = self.dir / "gate_stage_mismatch_policy.json"
        rm = self.run_cli([
            "gate", "--baseline-measurement", valid_base, "--candidate-measurement", mismatch,
            "--matched-policy-comparison", "--gate-scope", "runtime_stage",
            "--out-json", out_mismatch,
        ])
        self.assertEqual(rm.returncode, 2, rm.stderr)
        self.assertIn("matched policy comparison", rm.stderr)
        self.assertFalse(out_mismatch.exists())

    def test_runtime_stage_scope_historical_pin_missing_stage_not_comparable(self):
        entry = ML.PINNED_BASELINES["dev_real_p384"]
        pinned = ML.pinned_baseline_path(entry, ROOT)
        pinned_doc = json.loads(pinned.read_text(encoding="utf-8"))
        self.assertNotIn("rss_stage_attribution", pinned_doc.get("parsed", {}))
        cand_doc = json.loads(json.dumps(pinned_doc))
        cand_doc["meta"]["compile_memory_policy"] = {
            "ocamlparam": "_,linscan=1,nodynlink=1,compact=1"
        }
        add_rss_stage(
            cand_doc,
            runtime_stage_max_current_bytes=355_246_080,
            compile_stage_samples=4,
            runtime_stage_samples=168,
            stage_input=pinned_doc["parsed"]["rss_summary"].get("path") or "/tmp/rss-samples.jsonl",
        )
        cand = self.write("pinned_with_stage_candidate.json", cand_doc)
        out = self.dir / "gate_pin_runtime_stage.json"
        r = self.run_cli([
            "gate", "--candidate-measurement", cand,
            "--gate-scope", "runtime_stage", "--out-json", out,
        ])
        self.assertEqual(r.returncode, 3, r.stderr)
        g = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(g["comparison_mode"], "permanent_pin")
        self.assertEqual(g["gate_scope"], "runtime_stage")
        self.assertEqual(g["overall"], "not_comparable")
        self.assertFalse(g["matched_instrumentation"])
        self.assertEqual(
            g["instrumentation"]["compile_memory_policy"]["classification"],
            "mismatch_recorded_vs_unrecorded",
        )
        reasons = " ".join(g["comparability_reasons"])
        self.assertIn("compile_memory_policy_mismatch", reasons)
        self.assertIn("runtime_stage_attribution_unavailable: baseline", reasons)
        self.assertIn("missing parsed.rss_stage_attribution", reasons)
        self.assertEqual(
            g["permanent_pin"]["expected_metrics"]["peak_cgroup_bytes"], 404_275_200
        )
        self.assertTrue(g["permanent_pin_verified"])
        self.assertEqual(g["thresholds"]["peak_cgroup_factor"], 1.10)
        self.assertFalse(g["cgroup_stage_attribution"]["baseline"]["available"])
        self.assertTrue(g["cgroup_stage_attribution"]["candidate"]["available"])
        self.assertEqual(
            ML.PINNED_BASELINES["dev_real_p384"]["expected_metrics"]["peak_cgroup_bytes"],
            404_275_200,
        )
        self.assertEqual(ML.sha256_file(pinned), entry["sha256"])

        # The default overall gate stays honest and keeps the permanent pin.
        out_overall = self.dir / "gate_pin_overall.json"
        ro = self.run_cli([
            "gate", "--candidate-measurement", cand, "--out-json", out_overall,
        ])
        self.assertEqual(ro.returncode, 3, ro.stderr)
        go = json.loads(out_overall.read_text(encoding="utf-8"))
        self.assertEqual(go["gate_scope"], "overall")
        self.assertEqual(go["overall"], "not_comparable")
        self.assertTrue(go["permanent_pin_verified"])
        self.assertEqual(
            go["permanent_pin"]["expected_metrics"]["peak_cgroup_bytes"], 404_275_200
        )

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

    def test_decision_0029_runtime_stage_gate_scope(self):
        text = DECISION_0029.read_text(encoding="utf-8")
        normalized = " ".join(text.lower().split())
        for phrase in (
            "404,275,200",
            "supplemental",
            "runtime_stage",
            "not_comparable",
            "fail closed",
            "never inferred",
            "unchanged",
            "waiver",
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
