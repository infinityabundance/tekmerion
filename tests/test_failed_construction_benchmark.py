#!/usr/bin/env python3
"""Focused tests for tools/failed_construction_benchmark.py (T11.126.6).

Run:
    python3 -m unittest tests.test_failed_construction_benchmark -v

No HOL Light, no kernel build, no answer text and no protected path is opened.
The tests exercise the benchmark's parser (including the HOL toplevel prompt
prefix), scaling regression, failure classification, gate pass/fail logic,
legitimate-growth vs abandoned-state separation, and the script assembly /
structural contract with the real FWD_CERT_STANDALONE block.
"""

from __future__ import annotations

import contextlib
import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "failed_construction_benchmark.py"
DRIVER = ROOT / "tests" / "failed_construction_benchmark_driver.ml"
BRIDGE = ROOT / "tools" / "bridge_fwd_mont.ml"


def load_tool():
    spec = importlib.util.spec_from_file_location("failed_construction_benchmark_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    sys.modules["failed_construction_benchmark_tool"] = module
    spec.loader.exec_module(module)
    return module


fcb = load_tool()


def make_step(
    *,
    case: str,
    kind: str,
    n: int,
    step: int,
    feature: str,
    baseline: int,
    post: int,
    post_full: int | None = None,
    peak: int | None = None,
    prefix: str = "-",
    msg_len: int = 0,
    success_checked: int = 0,
    verified: int = 0,
    retained: int = 0,
    knowledge_thms: int = 0,
    elapsed: float = 0.001,
    rss_kb: int = 130000,
    hwm_kb: int = 130000,
) -> str:
    if post_full is None:
        post_full = post
    if peak is None:
        peak = max(baseline, post, post_full if post_full >= 0 else baseline)
    return (
        f"FCB_STEP case={case} kind={kind} n={n} step={step} feature={feature} "
        f"baseline_live_bytes={baseline} post_live_bytes={post} "
        f"post_full_live_bytes={post_full} peak_live_bytes={peak} "
        f"post_rss_kb={rss_kb} post_hwm_kb={hwm_kb} heap_bytes={baseline + 4096} "
        f"top_heap_bytes={baseline + 65536} alloc_bytes={1000000 + step} "
        f"step_alloc_bytes=1000 elapsed_s={elapsed:.6f} fail_msg_len={msg_len} "
        f"fail_prefix={prefix} success_checked={success_checked} verified={verified} "
        f"retained={retained} reclaimed=0 knowledge_thms={knowledge_thms} "
        f"construction_nodes=60 full_gc=1 major_collections={step}"
    )


def add_case(
    lines: list[str],
    *,
    case: str,
    kind: str,
    n: int,
    steps: list[str],
    begin_live: int,
    end_live: int,
    fail_count: int = 0,
    success_count: int = 0,
    restore_count: int = 0,
    retained_thms: int = 0,
    snapshot_verified: int = 0,
    probe_nodes: tuple[int, int] = (11, 11),
    elapsed: float = 0.1,
) -> None:
    lines.append(
        f"#   TEK_MEM label=fcb:{case}:begin seq=1 wall_s=0.1 gc_live_bytes={begin_live} "
        f"gc_full_live_bytes={begin_live} gc_heap_words=11324481 "
        f"gc_top_heap_words=13830388 gc_alloc_bytes=1000000 gc_major_collections=10 "
        f"rss_kb=130000 vmhwm_kb=130000 unique_nodes={probe_nodes[0]} "
        f"total_nodes={probe_nodes[1]} unique_node_bytes={probe_nodes[0] * 24} "
        f"tree_node_bytes={probe_nodes[1] * 24} sharing_ratio=1.0 max_term_depth=5 truncated=0"
    )
    lines.append(
        f"FCB_CASE_BEGIN case={case} kind={kind} n={n} workload=hyps=9;vars=1 "
        f"baseline_live_bytes={begin_live} baseline_heap_bytes={begin_live + 4096} "
        f"baseline_top_heap_bytes={begin_live + 65536} baseline_rss_kb=130000 "
        f"baseline_hwm_kb=130000 baseline_alloc_bytes=1000000"
    )
    lines.extend(steps)
    lines.append(
        f"TEK_MEM label=fcb:{case}:end seq=2 wall_s=0.2 gc_live_bytes={end_live} "
        f"gc_full_live_bytes={end_live} gc_heap_words=11324481 "
        f"gc_top_heap_words=13830388 gc_alloc_bytes=2000000 gc_major_collections=20 "
        f"rss_kb=130000 vmhwm_kb=130000 unique_nodes={probe_nodes[0]} "
        f"total_nodes={probe_nodes[1]} unique_node_bytes={probe_nodes[0] * 24} "
        f"tree_node_bytes={probe_nodes[1] * 24} sharing_ratio=1.0 max_term_depth=5 truncated=0"
    )
    lines.append(
        f"FCB_CASE_END case={case} kind={kind} n={n} steps={len(steps)} "
        f"fail_count={fail_count} success_count={success_count} "
        f"restore_count={restore_count} fail_class_bad=0 success_bad=0 "
        f"retained_thms={retained_thms} end_live_bytes={end_live} "
        f"end_heap_bytes={end_live + 4096} end_top_heap_bytes={end_live + 65536} "
        f"end_rss_kb=130000 end_hwm_kb=130000 end_alloc_bytes=5000000 "
        f"case_alloc_bytes=4000000 elapsed_s={elapsed:.6f} reclaim_count=0 "
        f"snapshot_verified={snapshot_verified}"
    )


def build_log(
    *,
    fail_live_deltas: dict[int, int] | None = None,
    mixed_retain_delta: int = 100000,
    mixed_drop_delta: int = 100,
    mixed_n: int = 100,
    restore_count: int = 3,
    restore_abs_delta: int = 128,
    fail_prefix: str = "FWD_CERT_NOMATCH",
    fail_msg_len: int = 77,
    bad_success: bool = False,
    snapshot_verified: int = 1,
    kernel_fp_unchanged: int = 1,
    errors: int = 0,
) -> str:
    if fail_live_deltas is None:
        fail_live_deltas = {1: 0, 10: 32, 100: 64}
    lines = [
        "cap.sh: preflight memory available_gb=16 requested_cap_kb=4194304 "
        "required_available_kb=12582912 safety_factor=3 verdict=allow override=0",
        "#   FCB_BEGIN schema=1 kernel_constants=303 kernel_axioms=3 "
        "kernel_definitions=263 kernel_fp=c=303,a=3,d=263,cd=x,dd=y "
        f"n_list={','.join(str(n) for n in sorted(fail_live_deltas))} "
        f"mixed_n_list={mixed_n} restore_iterations={restore_count} "
        "fail_hyps=9 success_hyps=9 vars=1",
    ]
    base = 50_000_000
    for n, delta in sorted(fail_live_deltas.items()):
        case = f"fail_{n}"
        steps = [
            make_step(
                case=case, kind="fail", n=n, step=i, feature="failed_construction",
                baseline=base, post=base + 1024, post_full=base, peak=base + 1024,
                prefix=fail_prefix, msg_len=fail_msg_len,
            )
            for i in range(1, n + 1)
        ]
        add_case(
            lines, case=case, kind="fail", n=n, steps=steps,
            begin_live=base, end_live=base + delta, fail_count=n,
        )
    retain_case = f"mixed_retain_{mixed_n}"
    retain_steps = []
    successes = 0
    for i in range(1, mixed_n + 1):
        if i % 2 == 0:
            successes += 1
            retain_steps.append(
                make_step(
                    case=retain_case, kind="mixed", n=mixed_n, step=i,
                    feature="success", baseline=base, post=base + 1024,
                    post_full=base, success_checked=0 if bad_success else 1,
                    retained=1, knowledge_thms=successes,
                )
            )
        else:
            retain_steps.append(
                make_step(
                    case=retain_case, kind="mixed", n=mixed_n, step=i,
                    feature="failed_construction", baseline=base,
                    post=base + 1024, post_full=base, prefix=fail_prefix,
                    msg_len=fail_msg_len, knowledge_thms=successes,
                )
            )
    add_case(
        lines, case=retain_case, kind="mixed_retain", n=mixed_n,
        steps=retain_steps, begin_live=base, end_live=base + mixed_retain_delta,
        fail_count=mixed_n // 2, success_count=successes,
        retained_thms=successes if not bad_success else max(0, successes - 1),
        probe_nodes=(300 + successes * 10, 400 + successes * 20),
    )
    drop_case = f"mixed_drop_{mixed_n}"
    drop_steps = []
    for i in range(1, mixed_n + 1):
        if i % 2 == 0:
            drop_steps.append(
                make_step(
                    case=drop_case, kind="mixed", n=mixed_n, step=i,
                    feature="success", baseline=base, post=base + 1024,
                    post_full=base, success_checked=0 if bad_success else 1,
                    retained=0, knowledge_thms=0,
                )
            )
        else:
            drop_steps.append(
                make_step(
                    case=drop_case, kind="mixed", n=mixed_n, step=i,
                    feature="failed_construction", baseline=base,
                    post=base + 1024, post_full=base, prefix=fail_prefix,
                    msg_len=fail_msg_len, knowledge_thms=0,
                )
            )
    add_case(
        lines, case=drop_case, kind="mixed_drop", n=mixed_n,
        steps=drop_steps, begin_live=base, end_live=base + mixed_drop_delta,
        fail_count=mixed_n // 2, success_count=mixed_n // 2,
        retained_thms=0, probe_nodes=(11, 11),
    )
    restore_case = f"restore_{restore_count}"
    restore_steps = []
    for cycle in range(1, restore_count + 1):
        restore_steps.append(
            make_step(
                case=restore_case, kind="restore", n=restore_count, step=cycle,
                feature="failed_construction", baseline=base,
                post=base + 1024, post_full=base, prefix=fail_prefix,
                msg_len=fail_msg_len, knowledge_thms=1,
            )
        )
        restore_steps.append(
            make_step(
                case=restore_case, kind="restore", n=restore_count, step=cycle,
                feature="success", baseline=base, post=base + 2048,
                post_full=base, success_checked=0 if bad_success else 1,
                retained=1, knowledge_thms=2,
            )
        )
        restore_steps.append(
            make_step(
                case=restore_case, kind="restore", n=restore_count, step=cycle,
                feature="snapshot_restore", baseline=base + 2048,
                post=base + restore_abs_delta, post_full=base + restore_abs_delta,
                verified=1, knowledge_thms=1,
            )
        )
    add_case(
        lines, case=restore_case, kind="restore", n=restore_count,
        steps=restore_steps, begin_live=base, end_live=base,
        fail_count=restore_count, success_count=restore_count,
        restore_count=restore_count, retained_thms=1,
        snapshot_verified=snapshot_verified,
    )
    lines.append(
        f"FCB_RESTORE_VERIFIED case={restore_case} verified={restore_count} "
        f"total={restore_count}"
    )
    lines.append(
        f"FCB_DONE errors={errors} kernel_fp_unchanged={kernel_fp_unchanged} "
        "kernel_fp=c=303,a=3,d=263,cd=x,dd=y"
    )
    lines.append(
        "cap.sh: group=123 rc=0 sampled_group_peak_rss_kb=138184 "
        "max_process_vmhwm_kb=132140 elapsed_s=42.000"
    )
    return "\n".join(lines)


class FailedConstructionBenchmarkTests(unittest.TestCase):
    def test_kv_parser(self):
        rec = fcb.parse_kv_line(
            "FCB_STEP case=fail_10 kind=fail n=10 step=1 feature=failed_construction "
            "post_live_bytes=52725464 elapsed_s=0.002858 fail_prefix=FWD_CERT_NOMATCH",
            "FCB_STEP ",
        )
        self.assertEqual(rec["case"], "fail_10")
        self.assertEqual(rec["n"], 10)
        self.assertEqual(rec["post_live_bytes"], 52725464)
        self.assertAlmostEqual(rec["elapsed_s"], 0.002858)
        self.assertEqual(rec["fail_prefix"], "FWD_CERT_NOMATCH")

    def test_parser_handles_hol_prompt_and_cap_lines(self):
        parsed = fcb.parse_log_text(build_log())
        self.assertIsNotNone(parsed["begin"])
        self.assertEqual(parsed["begin"]["n_list"], "1,10,100")
        self.assertEqual(parsed["done"]["kernel_fp_unchanged"], 1)
        self.assertIn("fail_1", parsed["case_begins"])
        self.assertIn("fail_100", parsed["case_ends"])
        self.assertTrue(parsed["steps"])
        self.assertIn("fcb:fail_1:begin", parsed["probe"])
        self.assertEqual(parsed["cap_preflight"]["verdict"], "allow")
        self.assertIsNotNone(parsed["cap_summary"])
        self.assertEqual(parsed["cap_summary"]["rc"], 0)

    def test_linear_regression_and_bounded_slope(self):
        reg = fcb.linear_regression([0.0, 1.0, 2.0], [1.0, 3.0, 5.0])
        self.assertAlmostEqual(reg["slope"], 2.0)
        self.assertAlmostEqual(reg["intercept"], 1.0)
        self.assertAlmostEqual(reg["r2"], 1.0)
        reg0 = fcb.linear_regression([1.0, 2.0, 3.0], [5.0, 5.0, 5.0])
        self.assertAlmostEqual(reg0["slope"], 0.0)
        self.assertEqual(reg0["r2"], 1.0)

    def test_analyze_and_gate_pass_bounded(self):
        parsed = fcb.parse_log_text(build_log())
        report = fcb.analyze_log(parsed)
        self.assertTrue(report["gate"]["passed"], report["gate"]["failures"])
        scaling = report["scaling"]["failed_construction"]
        self.assertLessEqual(scaling["slope_bytes_per_failure"]["slope"], 1.0)
        pair = report["scaling"]["abandoned_vs_legitimate"][0]
        self.assertEqual(pair["retained_thms"], 50)
        self.assertGreater(pair["legit_growth_bytes"], 0)
        self.assertGreater(pair["legit_bytes_per_retained_theorem"], 0)
        rest = report["cases"]["restore_3"]["restoration"]
        self.assertEqual(rest["verified_count"], 3)
        self.assertEqual(rest["max_abs_delta_bytes"], 128)

    def test_gate_rejects_unbounded_abandoned_growth(self):
        parsed = fcb.parse_log_text(
            build_log(fail_live_deltas={1: 0, 10: 100000, 100: 10_000_000})
        )
        report = fcb.analyze_log(parsed)
        self.assertFalse(report["gate"]["passed"])
        self.assertTrue(
            any("retained live delta" in f for f in report["gate"]["failures"])
            or any("live slope" in f for f in report["gate"]["failures"])
        )
        parsed_drop = fcb.parse_log_text(build_log(mixed_drop_delta=10_000_000))
        report_drop = fcb.analyze_log(parsed_drop)
        self.assertFalse(report_drop["gate"]["passed"])
        self.assertTrue(
            any("mixed-drop" in f for f in report_drop["gate"]["failures"])
        )

    def test_gate_rejects_failure_unbounded_or_wrong_class(self):
        parsed = fcb.parse_log_text(build_log(fail_prefix="NOFAIL"))
        report = fcb.analyze_log(parsed)
        self.assertFalse(report["gate"]["passed"])
        self.assertFalse(report["cases"]["fail_1"]["failure_steps_classified"])
        parsed_long = fcb.parse_log_text(build_log(fail_msg_len=2000))
        report_long = fcb.analyze_log(parsed_long)
        self.assertFalse(report_long["gate"]["passed"])
        parsed_guard = fcb.parse_log_text(build_log(fail_prefix="FWD_ARITH_GUARD"))
        report_guard = fcb.analyze_log(parsed_guard)
        self.assertFalse(report_guard["gate"]["passed"])
        self.assertTrue(
            any("FWD_CERT_NOMATCH" in f for f in report_guard["gate"]["failures"])
        )

    def test_gate_rejects_missing_success_verification_and_restore(self):
        report = fcb.analyze_log(fcb.parse_log_text(build_log(bad_success=True)))
        self.assertFalse(report["gate"]["passed"])
        self.assertTrue(
            any("successes" in f or "retained" in f for f in report["gate"]["failures"])
        )
        report_restore = fcb.analyze_log(
            fcb.parse_log_text(build_log(restore_abs_delta=50_000_000))
        )
        self.assertFalse(report_restore["gate"]["passed"])
        self.assertTrue(
            any("post-restore" in f for f in report_restore["gate"]["failures"])
        )
        report_snap = fcb.analyze_log(
            fcb.parse_log_text(build_log(snapshot_verified=0))
        )
        self.assertFalse(report_snap["gate"]["passed"])
        self.assertTrue(
            any("snapshot verification" in f for f in report_snap["gate"]["failures"])
        )

    def test_gate_rejects_kernel_fingerprint_change_and_errors(self):
        report_fp = fcb.analyze_log(
            fcb.parse_log_text(build_log(kernel_fp_unchanged=0))
        )
        self.assertFalse(report_fp["gate"]["passed"])
        self.assertTrue(
            any("kernel fingerprint" in f for f in report_fp["gate"]["failures"])
        )
        report_err = fcb.analyze_log(fcb.parse_log_text(build_log(errors=1)))
        self.assertFalse(report_err["gate"]["passed"])

    def test_legitimate_growth_is_reported_not_failed(self):
        report = fcb.analyze_log(
            fcb.parse_log_text(
                build_log(mixed_retain_delta=500_000, mixed_drop_delta=100)
            )
        )
        self.assertTrue(report["gate"]["passed"], report["gate"]["failures"])
        pair = report["scaling"]["abandoned_vs_legitimate"][0]
        self.assertEqual(pair["legit_growth_bytes"], 499_900)
        self.assertAlmostEqual(pair["abandoned_delta_bytes"], 100)
        self.assertGreater(pair["legit_bytes_per_retained_theorem"], 0)

    def test_script_assembly_uses_real_block_probe_and_driver(self):
        script = fcb.build_script(
            n_list=[1, 10],
            mixed_n_list=[10],
            mixed_include_drop=True,
            restore_iterations=2,
            restore_seed_successes=1,
            restore_fail_per_cycle=1,
            restore_success_per_cycle=1,
            restore_full_gc=True,
            fail_hyps=9,
            success_hyps=9,
            vars_=1,
        )
        for token in (
            '#load "unix.cma";;',
            "module Tek_mem_probe = struct",
            "open Hol_lib",
            "let fcb_n_list = [1; 10];;",
            "let fcb_mixed_n_list = [10];;",
            "let fcb_restore_iterations = 2;;",
            "fwd_prove_imps",
            "fwd_reclaim_after_failure",
            "fcb_restore_snapshot",
            "FCB_STEP",
            "FCB_DONE",
            "stage_terms",
        ):
            self.assertIn(token, script, token)
        driver_text = DRIVER.read_text(encoding="utf-8")
        for token in (
            "fwd_prove_imps",
            "fcb_check_theorem",
            "hyp th = []",
            "aconv (concl th) (bridge_mk_imps ths goal)",
            "stamp_of th",
            "MP acc h",
            "fcb_restore_snapshot",
            "fcb_kernel_fp",
            "Gc.full_major",
            "FCB_STEP",
            "FCB_CASE_END",
            "FCB_DONE",
        ):
            self.assertIn(token, driver_text, token)
        # The failure path must be the shipped bounded dispatcher, not a no-op.
        self.assertIn('fcb_attempt_fail', driver_text)
        self.assertIn('"fcb_fail"', driver_text)
        bridge_text = BRIDGE.read_text(encoding="utf-8")
        block = fcb.extract_named_block(bridge_text, "FWD_CERT_STANDALONE")
        self.assertIn("fwd_prove_imps", block)
        self.assertIn("fwd_reclaim_after_failure", block)
        self.assertIn("FWD_CERT_NOMATCH", block)
        self.assertIn("fwd_truncate_failure_message", block)

    def test_extract_named_block_refuses_missing_or_duplicate(self):
        with self.assertRaises(ValueError):
            fcb.extract_named_block("(* BEGIN X *)a(* END Y *)", "X")
        with self.assertRaises(ValueError):
            fcb.extract_named_block(
                "(* BEGIN X *)(* END X *)(* BEGIN X *)(* END X *)", "X"
            )

    def test_declared_tolerances_and_failure_prefix(self):
        self.assertGreater(fcb.TOLERANCES["max_live_bytes_per_failure"], 0)
        self.assertGreater(fcb.TOLERANCES["max_total_live_bytes"], 0)
        self.assertGreaterEqual(fcb.TOLERANCES["max_fail_message_bytes"], 512)
        self.assertEqual(fcb.EXPECTED_FAIL_PREFIX, "FWD_CERT_NOMATCH")
        self.assertIn(fcb.EXPECTED_FAIL_PREFIX, fcb.ALLOWED_FAIL_PREFIXES)

    def test_summarize_report_contains_table_and_gate(self):
        report = fcb.analyze_log(fcb.parse_log_text(build_log()))
        text = fcb.summarize_report(report)
        self.assertIn("fail_1", text)
        self.assertIn("mixed_retain_100", text)
        self.assertIn("restoration restore_3", text)
        self.assertIn("gate: PASS", text)

    def test_probe_roots_are_bounded_in_driver(self):
        driver_text = DRIVER.read_text(encoding="utf-8")
        self.assertIn("fcb_probe_roots !knowledge 64", driver_text)
        self.assertEqual(driver_text.count("fcb_probe_roots !knowledge 64"), 4)
        self.assertIn("knowledge_nodes", driver_text)

    def test_cli_parse_only_gate_exit_codes(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            good = tmp_path / "good.log"
            good.write_text(build_log(), encoding="utf-8")
            out_good = tmp_path / "good.json"
            with contextlib.redirect_stdout(io.StringIO()):
                rc_good = fcb.main(
                    ["--parse-only", str(good), "--out", str(out_good)]
                )
            self.assertEqual(rc_good, 0)
            self.assertTrue(out_good.is_file())
            bad = tmp_path / "bad.log"
            bad.write_text(
                build_log(fail_live_deltas={1: 0, 10: 100000, 100: 10_000_000}),
                encoding="utf-8",
            )
            out_bad = tmp_path / "bad.json"
            captured = io.StringIO()
            with contextlib.redirect_stdout(captured):
                rc_bad = fcb.main(
                    ["--parse-only", str(bad), "--out", str(out_bad)]
                )
            self.assertEqual(rc_bad, 3)
            self.assertIn("gate: FAIL", captured.getvalue())
            self.assertFalse(__import__("json").loads(out_bad.read_text(encoding="utf-8"))["gate"]["passed"])


if __name__ == "__main__":
    unittest.main()
