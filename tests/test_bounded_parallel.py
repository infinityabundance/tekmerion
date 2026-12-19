#!/usr/bin/env python3
"""Deterministic tests for bounded internal parallelism (T11.116.14 / XCII.738).

Compiles `tools/bounded_parallel.rs` with `rustc` in a temporary directory,
runs its built-in Rust unit tests, and exercises the CLI on the committed
sparse-linear and incremental-DSFB fixtures, a deterministic synthetic
multi-block system, deterministic reverse-stagger completion reordering,
worker/memory plan bounds/refusals, malformed inputs and deterministic
timing/digest benchmark subcommands.  No HOL Light is run and no human proof
path is read.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "bounded_parallel.rs"
SPARSE = REPO / "research" / "fixtures" / "sparse-linear"
DSFB = REPO / "research" / "fixtures" / "incremental-dsfb"
MONTMUL_CERT = REPO / "research" / "fixtures" / "native-arith" / "montmul_n4.cert"

EXPECTED_INCREMENTAL = {
    "fold4_missing_terminal": {
        "digest": "7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9",
        "accepted": [2],
        "ops_total_terms": 220,
    },
    "montmul_n4_missing_net_top": {
        "digest": "a45084a0dc14cafbcf14da7d988795f1bd092afd8d46b634beee93edd8053199",
        "accepted": [1, 7, 8, 6, 5, 2, 4],
        "ops_total_terms": 3617,
    },
    "montmul_n4_missing_net_top12": {
        "digest": "c450187c5eadbd53cafd1a0e2c5f760e6f9aa0c14f3ab2363cef5aa79c38ea5d",
        "accepted": [1, 5, 2, 3, 4, 11, 12, 10, 9, 6, 7, 8],
        "ops_total_terms": 3715,
    },
}


def write_system(path: Path, blocks: int) -> None:
    facts = []
    target_parts = []
    atoms = set()
    for block in range(blocks):
        a = f"a{block}_0"
        b = f"a{block}_1"
        atoms.add(a)
        atoms.add(b)
        facts.append(f"fact=f{len(facts)} 0/1 {a}=2/1 {b}=1/1")
        facts.append(f"fact=f{len(facts)} 0/1 {a}=1/1 {b}=3/1")
        target_parts.append((a, 3))
        target_parts.append((b, -1))
    target_parts.sort()
    target = "0/1 " + " ".join(f"{atom}={coeff}/1" for atom, coeff in target_parts)
    lines = [
        "tekmerion-sparse-system/v1",
        "claim=A-transpose-lambda-e",
        f"dims={len(facts)}x{len(atoms)}",
        f"target {target}",
        *facts,
    ]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


class BoundedParallelTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        rustc = shutil.which("rustc")
        if rustc is None:
            raise unittest.SkipTest("rustc is not available")
        cls._tmp = tempfile.TemporaryDirectory(prefix="t1111614_")
        tmp = Path(cls._tmp.name)
        cls.tmpdir = tmp
        cls.binary = tmp / "bounded_parallel"
        cls.test_binary = tmp / "bounded_parallel_test"
        subprocess.run(
            [rustc, "--edition=2021", "-O", str(TOOL), "-o", str(cls.binary)],
            check=True,
            capture_output=True,
            text=True,
            timeout=300,
        )
        subprocess.run(
            [
                rustc,
                "--edition=2021",
                "--test",
                "-O",
                str(TOOL),
                "-o",
                str(cls.test_binary),
            ],
            check=True,
            capture_output=True,
            text=True,
            timeout=300,
        )
        cls.montmul_digest = MONTMUL_CERT.read_text(encoding="utf-8").strip().splitlines()[-1].split(
            "digest=sha256:"
        )[1]

    @classmethod
    def tearDownClass(cls) -> None:
        cls._tmp.cleanup()

    def run_tool(self, *args: str, timeout: int = 180) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [str(self.binary), *args],
            cwd=str(REPO),
            capture_output=True,
            text=True,
            timeout=timeout,
        )

    def run_json(self, *args: str) -> dict:
        result = self.run_tool(*args)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertTrue(result.stdout.strip(), result.stderr)
        return json.loads(result.stdout)

    def assert_refused(self, result: subprocess.CompletedProcess[str]) -> None:
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("REFUSED", result.stderr, result.stdout + result.stderr)

    # -- Rust tests / selftest ---------------------------------------------

    def test_rust_unit_tests_pass(self) -> None:
        result = subprocess.run(
            [str(self.test_binary)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("test result: ok.", result.stdout)
        self.assertIn("0 failed", result.stdout)

    def test_selftest_all_checks_and_determinism(self) -> None:
        first = self.run_tool("selftest", "--json")
        second = self.run_tool("selftest", "--json")
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(first.stdout, second.stdout)
        data = json.loads(first.stdout)
        self.assertEqual(data["schema"], "tekmerion.bounded-parallel-selftest/1")
        self.assertTrue(data["ok"])
        self.assertGreaterEqual(data["checks"], 11)
        for item in data["results"]:
            self.assertTrue(item["ok"], item)
        names = {item["name"] for item in data["results"]}
        self.assertIn("pool_deterministic_under_out_of_order_completion", names)
        self.assertIn("pool_task_local_state_no_cross_worker_leak", names)
        self.assertIn("pool_memory_reservation_within_budget", names)
        self.assertIn("sparse_modular_parallel_equals_serial", names)
        self.assertIn("sparse_multi_block_parallel_equals_serial", names)
        self.assertIn("incremental_candidate_parallel_equals_serial", names)
        self.assertIn("strategy_portfolio_ordered_equals_serial", names)

    # -- Plan bounds --------------------------------------------------------

    def test_plan_bounds_clamp_and_fail_closed(self) -> None:
        for workers, expected in ((1, 1), (2, 2), (4, 4), (99, 4)):
            plan = self.run_json(
                "plan",
                "--workers",
                str(workers),
                "--available-memory-mb",
                str(43 * 1024),
                "--memory-budget-mb",
                "4096",
                "--per-worker-memory-mb",
                "1024",
                "--heavy-cap-mb",
                "4096",
                "--json",
            )
            self.assertEqual(plan["max_workers"], expected)
            self.assertEqual(plan["clamped"], workers > 4)
            self.assertLessEqual(
                plan["max_workers"] * plan["per_worker_memory_mb"],
                plan["memory_budget_mb"],
            )
        over = self.run_tool(
            "plan", "--workers", "4", "--memory-budget-mb", "16385", "--json"
        )
        self.assert_refused(over)
        over_heavy = self.run_tool(
            "plan", "--workers", "4", "--heavy-cap-mb", "16385", "--json"
        )
        self.assert_refused(over_heavy)
        low_mem = self.run_tool(
            "plan",
            "--workers",
            "4",
            "--available-memory-mb",
            "12287",
            "--memory-budget-mb",
            "4096",
            "--heavy-cap-mb",
            "4096",
            "--json",
        )
        self.assert_refused(low_mem)
        bad_per = self.run_tool(
            "plan",
            "--workers",
            "4",
            "--per-worker-memory-mb",
            "8192",
            "--memory-budget-mb",
            "4096",
            "--json",
        )
        self.assert_refused(bad_per)
        zero_workers = self.run_tool("plan", "--workers", "0", "--json")
        self.assert_refused(zero_workers)

    # -- Sparse committed fixtures -----------------------------------------

    def test_sparse_committed_fixtures_parallel_serial_equivalence(self) -> None:
        for name, expected_digest in (
            ("fold4.system", "7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9"),
            ("montmul_n4.system", self.montmul_digest),
        ):
            system = str(SPARSE / name)
            for mode in ("modular-parallel", "blocks-parallel"):
                for workers in (1, 2, 4):
                    with self.subTest(fixture=name, mode=mode, workers=workers):
                        data = self.run_json(
                            "solve",
                            system,
                            "--mode",
                            mode,
                            "--workers",
                            str(workers),
                            "--memory-budget-mb",
                            "4096",
                            "--per-worker-memory-mb",
                            "1024",
                            "--heavy-cap-mb",
                            "4096",
                            "--json",
                        )
                        self.assertEqual(data["schema"], "tekmerion.bounded-parallel-sparse/1")
                        self.assertEqual(data["digest"], expected_digest)
                        self.assertEqual(data["serial_auto_digest"], expected_digest)
                        self.assertTrue(data["digests_equal_auto"])
                        self.assertTrue(data["evidence_equal_auto"])
                        self.assertTrue(data["digests_equal_modular"])
                        self.assertTrue(data["evidence_equal_modular"])
                        self.assertEqual(data["blocks"], 1)
                        self.assertLessEqual(data["pool"]["max_active"], workers)
                        self.assertLessEqual(data["pool"]["spawned_workers"], workers)
                        self.assertLessEqual(
                            data["pool"]["reserved_worker_memory_mb"],
                            data["pool"]["memory_budget_mb"],
                        )
                        if mode == "modular-parallel":
                            self.assertEqual(data["primes_used"], 8)
                            self.assertEqual(data["primes_evaluated"], 8)
                        reachable = int(data["workers_effective"]) <= workers
                        self.assertTrue(reachable)

    def test_sparse_multi_block_parallel_and_stagger_determinism(self) -> None:
        path = self.tmpdir / "blocks4.system"
        write_system(path, 4)
        digests = set()
        for workers in (1, 2, 4):
            extra = ["--stagger-test", "2000"] if workers >= 2 else []
            data = self.run_json(
                "solve",
                str(path),
                "--mode",
                "blocks-parallel",
                "--workers",
                str(workers),
                *extra,
                "--json",
            )
            self.assertTrue(data["digests_equal_auto"])
            self.assertTrue(data["evidence_equal_auto"])
            self.assertEqual(data["blocks"], 4)
            self.assertLessEqual(data["pool"]["max_active"], workers)
            self.assertLessEqual(data["pool"]["spawned_workers"], workers)
            if workers >= 2:
                self.assertGreaterEqual(data["pool"]["max_active"], 2)
            digests.add(data["digest"])
        self.assertEqual(len(digests), 1)
        staggered = self.run_json(
            "solve",
            str(path),
            "--mode",
            "blocks-parallel",
            "--workers",
            "4",
            "--stagger-test",
            "300",
            "--json",
        )
        self.assertTrue(staggered["digests_equal_auto"])
        self.assertIn(staggered["digest"], digests)
        self.assertNotEqual(
            staggered["pool"]["completion_order"], sorted(staggered["pool"]["completion_order"])
        )

    def test_worker_clamp_and_memory_refusal_in_solve(self) -> None:
        system = str(SPARSE / "fold4.system")
        clamped = self.run_json(
            "solve",
            system,
            "--mode",
            "modular-parallel",
            "--workers",
            "99",
            "--available-memory-mb",
            str(43 * 1024),
            "--memory-budget-mb",
            "4096",
            "--per-worker-memory-mb",
            "1024",
            "--heavy-cap-mb",
            "4096",
            "--json",
        )
        self.assertEqual(clamped["workers_requested"], 99)
        self.assertEqual(clamped["workers_effective"], 4)
        self.assertLessEqual(clamped["pool"]["spawned_workers"], 4)
        over = self.run_tool(
            "solve", system, "--mode", "modular-parallel", "--workers", "4", "--memory-budget-mb", "16385", "--json"
        )
        self.assert_refused(over)
        low = self.run_tool(
            "solve",
            system,
            "--mode",
            "modular-parallel",
            "--workers",
            "4",
            "--available-memory-mb",
            "1000",
            "--json",
        )
        self.assert_refused(low)

    # -- Incremental fixtures ----------------------------------------------

    def test_incremental_committed_fixtures_parallel_serial_equivalence(self) -> None:
        for stem, expected in EXPECTED_INCREMENTAL.items():
            system = str(DSFB / f"{stem}.system")
            candidates = str(DSFB / f"{stem}.candidates")
            for workers in (1, 2, 4):
                with self.subTest(fixture=stem, workers=workers):
                    data = self.run_json(
                        "incremental",
                        system,
                        "--candidates",
                        candidates,
                        "--schedule",
                        "cost",
                        "--workers",
                        str(workers),
                        "--memory-budget-mb",
                        "4096",
                        "--per-worker-memory-mb",
                        "1024",
                        "--heavy-cap-mb",
                        "4096",
                        "--json",
                    )
                    self.assertEqual(data["schema"], "tekmerion.bounded-parallel-incremental/1")
                    self.assertEqual(data["digest"], expected["digest"])
                    self.assertEqual(data["reference_digest"], expected["digest"])
                    self.assertTrue(data["digests_equal"])
                    self.assertTrue(data["evidence_equal"])
                    self.assertTrue(data["verified"])
                    self.assertEqual(data["accepted"], expected["accepted"])
                    self.assertEqual(data["ops_total_terms"], expected["ops_total_terms"])
                    self.assertLessEqual(data["pool"]["max_active"], workers)
                    self.assertLessEqual(data["pool"]["spawned_workers"], workers)
                    self.assertLessEqual(
                        data["pool"]["reserved_worker_memory_mb"],
                        data["pool"]["memory_budget_mb"],
                    )

    def test_incremental_stagger_completion_order_does_not_change_evidence(self) -> None:
        system = str(DSFB / "montmul_n4_missing_net_top12.system")
        candidates = str(DSFB / "montmul_n4_missing_net_top12.candidates")
        normal = self.run_json(
            "incremental",
            system,
            "--candidates",
            candidates,
            "--schedule",
            "cost",
            "--workers",
            "4",
            "--json",
        )
        staggered = self.run_json(
            "incremental",
            system,
            "--candidates",
            candidates,
            "--schedule",
            "cost",
            "--workers",
            "4",
            "--stagger-test",
            "300",
            "--json",
        )
        self.assertEqual(normal["digest"], staggered["digest"])
        self.assertEqual(normal["evidence_digest"], staggered["evidence_digest"])
        self.assertEqual(normal["accepted"], staggered["accepted"])
        self.assertTrue(staggered["evidence_equal"])
        self.assertNotEqual(
            staggered["pool"]["completion_order"], sorted(staggered["pool"]["completion_order"])
        )

    def test_incremental_repeated_runs_are_byte_deterministic(self) -> None:
        system = str(DSFB / "montmul_n4_missing_net_top.system")
        candidates = str(DSFB / "montmul_n4_missing_net_top.candidates")
        args = (
            "incremental",
            system,
            "--candidates",
            candidates,
            "--schedule",
            "cost",
            "--workers",
            "4",
            "--json",
        )
        first = self.run_tool(*args)
        second = self.run_tool(*args)
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(first.returncode, second.returncode)
        a = json.loads(first.stdout)
        b = json.loads(second.stdout)
        for key in ("digest", "evidence_digest", "accepted", "ops_total_terms", "steps"):
            self.assertEqual(a[key], b[key], key)

    # -- Candidate strategy portfolio --------------------------------------

    def test_strategy_portfolio_parallel_deterministic_and_ordered(self) -> None:
        system = str(DSFB / "montmul_n4_missing_net_top12.system")
        candidates = str(DSFB / "montmul_n4_missing_net_top12.candidates")
        expected_schedules = ["input", "cost", "effect", "ratio"]
        for workers in (1, 2, 4):
            data = self.run_json(
                "strategies",
                system,
                "--candidates",
                candidates,
                "--workers",
                str(workers),
                "--json",
            )
            self.assertEqual(data["schema"], "tekmerion.bounded-parallel-strategies/1")
            self.assertTrue(data["all_equal"])
            self.assertEqual([item["schedule"] for item in data["results"]], expected_schedules)
            for item in data["results"]:
                self.assertTrue(item["digests_equal"])
                self.assertTrue(item["evidence_equal"])
                self.assertTrue(item["verified"])
                self.assertEqual(
                    item["digest"],
                    EXPECTED_INCREMENTAL["montmul_n4_missing_net_top12"]["digest"],
                )
            self.assertLessEqual(data["pool"]["max_active"], workers)
            self.assertLessEqual(data["pool"]["spawned_workers"], workers)
        staggered = self.run_json(
            "strategies",
            system,
            "--candidates",
            candidates,
            "--workers",
            "4",
            "--stagger-test",
            "300",
            "--json",
        )
        self.assertTrue(staggered["all_equal"])
        self.assertEqual(
            [item["schedule"] for item in staggered["results"]], expected_schedules
        )
        self.assertNotEqual(
            staggered["pool"]["completion_order"],
            sorted(staggered["pool"]["completion_order"]),
        )

    # -- Bench subcommands --------------------------------------------------

    def test_bench_subcommands_digests_timings_bounds_and_rss(self) -> None:
        fold4 = str(SPARSE / "fold4.system")
        sparse = self.run_json(
            "bench-sparse",
            fold4,
            "--mode",
            "modular-parallel",
            "--workers",
            "2",
            "--iterations",
            "2",
            "--warmup",
            "1",
            "--json",
        )
        self.assertEqual(sparse["schema"], "tekmerion.bounded-parallel-sparse-bench/1")
        self.assertTrue(sparse["digests_equal"])
        self.assertTrue(sparse["verified"])
        self.assertGreater(sparse["process_peak_rss_kb"], 0)
        for key in ("min_ms", "median_ms", "mean_ms", "p95_ms", "max_ms"):
            self.assertGreaterEqual(sparse["timing"][key], 0.0)
        self.assertLessEqual(sparse["pool"]["max_active"], 2)
        self.assertLessEqual(sparse["pool"]["spawned_workers"], 2)
        self.assertLessEqual(
            sparse["pool"]["reserved_worker_memory_mb"], sparse["pool"]["memory_budget_mb"]
        )

        base = str(DSFB / "fold4_missing_terminal.system")
        candidates = str(DSFB / "fold4_missing_terminal.candidates")
        inc = self.run_json(
            "bench-incremental",
            base,
            "--candidates",
            candidates,
            "--schedule",
            "cost",
            "--workers",
            "2",
            "--iterations",
            "2",
            "--warmup",
            "1",
            "--json",
        )
        self.assertEqual(
            inc["schema"], "tekmerion.bounded-parallel-incremental-bench/1"
        )
        self.assertTrue(inc["digests_equal"])
        self.assertTrue(inc["evidence_equal"])
        self.assertEqual(inc["digest"], EXPECTED_INCREMENTAL["fold4_missing_terminal"]["digest"])
        self.assertTrue(inc["verified"])
        self.assertLessEqual(inc["max_active_overall"], 2)
        self.assertLessEqual(inc["spawned_workers_max"], 2)
        self.assertGreater(inc["process_peak_rss_kb"], 0)

        strat = self.run_json(
            "bench-strategies",
            base,
            "--candidates",
            candidates,
            "--workers",
            "2",
            "--iterations",
            "2",
            "--warmup",
            "1",
            "--json",
        )
        self.assertEqual(
            strat["schema"], "tekmerion.bounded-parallel-strategies-bench/1"
        )
        self.assertEqual(len(strat["results"]), 4)
        self.assertLessEqual(strat["max_active_overall"], 2)
        self.assertLessEqual(strat["spawned_workers_max"], 2)
        self.assertGreaterEqual(strat["timing"]["median_ms"], 0.0)
        self.assertGreater(strat["process_peak_rss_kb"], 0)

    # -- Malformed inputs/options ------------------------------------------

    def test_malformed_inputs_and_options_are_refused(self) -> None:
        fold4 = str(SPARSE / "fold4.system")
        bad_system = self.tmpdir / "bad.system"
        bad_system.write_text("not-a-system\n", encoding="utf-8")
        cases = [
            ("unknown-command",),
            ("solve",),
            ("solve", fold4, "--mode", "nope", "--json"),
            ("solve", fold4, "--workers", "0", "--json"),
            ("solve", fold4, "--workers", "abc", "--json"),
            ("solve", fold4, "--memory-budget-mb", "16385", "--json"),
            ("solve", fold4, "--per-worker-memory-mb", "8192", "--memory-budget-mb", "4096", "--json"),
            ("solve", fold4, "--bogus", "1", "--json"),
            ("solve", "/nonexistent/system", "--mode", "serial", "--json"),
            ("solve", str(bad_system), "--mode", "serial", "--json"),
            ("incremental", fold4, "--json"),
            ("incremental", fold4, "--candidates", "/nonexistent/candidates", "--json"),
            ("incremental", fold4, "--candidates", str(DSFB / "fold4_missing_terminal.candidates"), "--schedule", "bogus", "--json"),
            ("strategies", fold4, "--candidates", str(DSFB / "fold4_missing_terminal.candidates"), "--schedules", "bogus", "--json"),
            ("bench-sparse", fold4, "--mode", "serial", "--json"),
            ("bench-sparse", fold4, "--mode", "modular-parallel", "--iterations", "0", "--json"),
            ("bench-incremental", fold4, "--candidates", str(DSFB / "fold4_missing_terminal.candidates"), "--schedule", "bogus", "--json"),
            ("selftest", "--bogus"),
        ]
        for args in cases:
            with self.subTest(args=args):
                self.assert_refused(self.run_tool(*args, timeout=60))


if __name__ == "__main__":
    unittest.main()
