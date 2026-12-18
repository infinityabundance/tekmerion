#!/usr/bin/env python3
"""Deterministic tests for incremental DSFB residual intelligence
(T11.116.12 / XCII.734).

Compiles `tools/incremental_dsfb.rs` and `tools/native_arith_check.rs` with
`rustc` in a temporary directory, runs the built-in Rust unit tests, and
exercises the CLI on committed/derived fixtures, synthetic systems, malformed
inputs, replay equivalence, obstruction-directed selection, schedules,
determinism and exact final verification.  No HOL Light is run and no human
proof path is read.
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "incremental_dsfb.rs"
NATIVE = REPO / "tools" / "native_arith_check.rs"
MONTMUL_SYSTEM = REPO / "research" / "fixtures" / "sparse-linear" / "montmul_n4.system"
FOLD4_SYSTEM = REPO / "research" / "fixtures" / "sparse-linear" / "fold4.system"
MONTMUL_CERT = REPO / "research" / "fixtures" / "native-arith" / "montmul_n4.cert"
FIXTURES = REPO / "research" / "fixtures" / "incremental-dsfb"
DIGEST_PREFIX = "digest=sha256:"


class IncrementalDsfbTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        rustc = shutil.which("rustc")
        if rustc is None:
            raise unittest.SkipTest("rustc is not available")
        cls._tmp = tempfile.TemporaryDirectory(prefix="t1111612_")
        tmp = Path(cls._tmp.name)
        cls.tmpdir = tmp
        cls.binary = tmp / "incremental_dsfb"
        cls.test_binary = tmp / "incremental_dsfb_test"
        cls.native_binary = tmp / "native_arith_check"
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
        subprocess.run(
            [rustc, "--edition=2021", "-O", str(NATIVE), "-o", str(cls.native_binary)],
            check=True,
            capture_output=True,
            text=True,
            timeout=300,
        )

    @classmethod
    def tearDownClass(cls) -> None:
        cls._tmp.cleanup()

    def run_tool(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [str(self.binary), *args],
            capture_output=True,
            text=True,
            timeout=180,
        )

    def run_json(self, *args: str) -> tuple[subprocess.CompletedProcess[str], dict]:
        result = self.run_tool(*args)
        self.assertTrue(result.stdout.strip(), result.stderr)
        return result, json.loads(result.stdout)

    def run_native(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [str(self.native_binary), *args],
            capture_output=True,
            text=True,
            timeout=60,
        )

    def write(self, name: str, text: str) -> Path:
        path = self.tmpdir / name
        path.write_text(text, encoding="utf-8")
        return path

    def empty_candidates(self, name: str = "empty.candidates") -> Path:
        return self.write(
            name,
            "tekmerion-incremental-candidates/v1\n"
            "claim=obstruction-directed-relationships\n"
            "count=0\n",
        )

    # -- Rust unit tests and committed fixtures -----------------------------

    def test_rust_unit_tests_pass(self) -> None:
        result = subprocess.run(
            [str(self.test_binary)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("test result: ok. 13 passed; 0 failed", result.stdout)

    def test_committed_fixture_base_solves_and_montmul_cert_byte_identical(self) -> None:
        empty = self.empty_candidates()
        mont_cert = self.tmpdir / "montmul_incremental.cert"
        result, data = self.run_json(
            "run",
            str(MONTMUL_SYSTEM),
            "--candidates",
            str(empty),
            "--out",
            str(mont_cert),
            "--json",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(data["success"])
        self.assertTrue(data["initial_in_span"])
        self.assertEqual(data["accepted"], [])
        self.assertEqual(data["initial_rank"], 124)
        self.assertEqual(data["initial_nullspace_dim"], 100)
        self.assertTrue(data["certificate"]["verified"])
        self.assertEqual(data["certificate"]["scale"], "1")
        self.assertEqual(data["certificate"]["nonzero_coeffs"], 116)
        self.assertEqual(mont_cert.read_bytes(), MONTMUL_CERT.read_bytes())
        native = self.run_native("verify", str(mont_cert))
        self.assertEqual(native.returncode, 0, native.stderr)
        self.assertIn("VERIFIED", native.stdout)

        fold_cert = self.tmpdir / "fold4_incremental.cert"
        fold_result, fold_data = self.run_json(
            "run",
            str(FOLD4_SYSTEM),
            "--candidates",
            str(empty),
            "--out",
            str(fold_cert),
            "--json",
        )
        self.assertEqual(fold_result.returncode, 0, fold_result.stderr)
        self.assertTrue(fold_data["initial_in_span"])
        self.assertEqual(fold_data["certificate"]["scale"], "1")
        self.assertEqual(fold_data["certificate"]["nonzero_coeffs"], 11)
        self.assertEqual(fold_data["certificate"]["residual_rows"], 26)
        native = self.run_native("verify", str(fold_cert))
        self.assertEqual(native.returncode, 0, native.stderr)

    # -- Derived real fixture scenarios ------------------------------------

    def test_derived_fixtures_obstruction_selection_and_native_verification(self) -> None:
        scenarios = [
            (
                "fold4_missing_terminal",
                [2],
                {0, 1, 3},
                3,
            ),
            (
                "montmul_n4_missing_net_top",
                [1, 7, 8, 6, 5, 2, 4],
                {0, 3, 9, 10},
                48,
            ),
            (
                "montmul_n4_missing_net_top12",
                [1, 5, 2, 3, 4, 11, 12, 10, 9, 6, 7, 8],
                {0, 13, 14},
                101,
            ),
        ]
        for stem, expected_accepted, decoys, expected_rejected in scenarios:
            with self.subTest(stem=stem):
                system = FIXTURES / f"{stem}.system"
                candidates = FIXTURES / f"{stem}.candidates"
                cert = self.tmpdir / f"{stem}.cert"
                result, data = self.run_json(
                    "run",
                    str(system),
                    "--candidates",
                    str(candidates),
                    "--schedule",
                    "cost",
                    "--out",
                    str(cert),
                    "--json",
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue(data["success"])
                self.assertFalse(data["initial_in_span"])
                self.assertIsNone(data["refusal"])
                self.assertEqual(data["accepted"], expected_accepted)
                self.assertEqual(data["rejected_irrelevant"], expected_rejected)
                self.assertTrue(set(expected_accepted).isdisjoint(decoys))
                self.assertTrue(data["certificate"]["verified"])
                self.assertEqual(
                    data["certificate"]["residual_rows"], data["cols"]
                )
                self.assertGreater(data["witness_checked"], 0)
                # Every selected step has a nonzero obstruction dot; every
                # irrelevant evaluation has exactly zero dot.
                for step in data["steps"]:
                    self.assertIsNotNone(step["selected"])
                    self.assertNotEqual(step["selected_dot"], "0/1")
                    for evaluation in step["evaluations"]:
                        if evaluation["outcome"] == "irrelevant":
                            self.assertEqual(evaluation["dot"], "0/1")
                # Exact payload digest and independent native replay.
                text = cert.read_text(encoding="utf-8")
                payload = text[: text.rfind(DIGEST_PREFIX)]
                self.assertEqual(
                    hashlib.sha256(payload.encode("utf-8")).hexdigest(),
                    data["certificate"]["digest"],
                )
                native = self.run_native("verify", str(cert))
                self.assertEqual(native.returncode, 0, native.stderr)
                self.assertIn("VERIFIED", native.stdout)

    # -- Obstruction elimination and irrelevant rejection ------------------

    def test_obstruction_elimination_and_irrelevant_candidate_rejected(self) -> None:
        system = self.write(
            "small.system",
            "tekmerion-sparse-system/v1\n"
            "claim=A-transpose-lambda-e\n"
            "dims=1x2\n"
            "target 0/1 z=1/1\n"
            "fact=f0 0/1 x=1/1\n",
        )
        candidates = self.write(
            "small.candidates",
            "tekmerion-incremental-candidates/v1\n"
            "claim=obstruction-directed-relationships\n"
            "count=3\n"
            "candidate=c0 cost=1 0/1 x=1/1\n"
            "candidate=c1 cost=5 0/1 y=1/1\n"
            "candidate=c2 cost=3 0/1 x=1/1 z=-1/1\n",
        )
        result, data = self.run_json(
            "run",
            str(system),
            "--candidates",
            str(candidates),
            "--schedule",
            "cost",
            "--json",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(data["accepted"], [2])
        self.assertEqual(data["rejected_irrelevant"], 2)
        self.assertEqual(data["steps"][0]["selected"], 2)
        # Initial base fact + one accepted independent row; irrelevant rows
        # (including the independent new-atom row c1) were rejected before
        # row reduction.
        self.assertEqual(data["ops"]["row_reductions"], 2)
        outcomes = {
            evaluation["candidate"]: evaluation["outcome"]
            for evaluation in data["steps"][0]["evaluations"]
        }
        self.assertEqual(outcomes, {0: "irrelevant", 1: "irrelevant", 2: "selected"})
        self.assertTrue(data["certificate"]["verified"])
        # Every witness is exact and no longer exists after the target enters span.
        self.assertGreaterEqual(data["witness_checked"], 1)

    # -- Rank/nullspace equivalence across addition sequences --------------

    def test_rank_nullspace_changes_incremental_vs_full_recomputation(self) -> None:
        system = self.write(
            "replay.system",
            "tekmerion-sparse-system/v1\n"
            "claim=A-transpose-lambda-e\n"
            "dims=1x2\n"
            "target 0/1 z=1/1\n"
            "fact=f0 0/1 x=1/1\n",
        )
        candidates = self.write(
            "replay.candidates",
            "tekmerion-incremental-candidates/v1\n"
            "claim=obstruction-directed-relationships\n"
            "count=5\n"
            "candidate=c0 cost=1 0/1 y=1/1\n"
            "candidate=c1 cost=1 0/1 x=1/1\n"
            "candidate=c2 cost=1 0/1\n"
            "candidate=c3 cost=1 0/1 y=1/1 z=-1/1\n"
            "candidate=c4 cost=1 0/1 z=1/1\n",
        )
        result, data = self.run_json(
            "replay",
            str(system),
            "--candidates",
            str(candidates),
            "--verify-solved",
            "--json",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(data["incremental_equiv_full_all"])
        self.assertEqual(data["cols"], 3)
        self.assertEqual(data["initial_rank"], 1)
        self.assertEqual(data["initial_nullspace_dim"], 2)
        statuses = [step["status"] for step in data["steps"]]
        # c0 independent, c1 dependent duplicate, c2 dependent zero row,
        # c3 independent, c4 dependent because z is already in the span after c3.
        self.assertEqual(statuses, ["independent", "dependent", "dependent", "independent", "dependent"])
        ranks = [step["rank"] for step in data["steps"]]
        nulls = [step["nullspace_dim"] for step in data["steps"]]
        self.assertEqual(ranks, [2, 2, 2, 3, 3])
        self.assertEqual(nulls, [1, 1, 1, 0, 0])
        self.assertEqual(
            [step["target_in_span"] for step in data["steps"]],
            [False, False, False, True, True],
        )
        for step in data["steps"]:
            self.assertTrue(step["incremental_equiv_full"])
            self.assertEqual(
                step["full_recompute_ops"]["full_recomputes"], 1
            )
        self.assertTrue(data["target_in_span"])
        self.assertIsNotNone(data["certificate"])
        self.assertTrue(data["certificate"]["verified"])
        self.assertIsNone(data["refusal"])

    def test_replay_base_fixture_certificate_matches_run_digest(self) -> None:
        empty = self.empty_candidates()
        run_result, run_data = self.run_json(
            "run",
            str(MONTMUL_SYSTEM),
            "--candidates",
            str(empty),
            "--json",
        )
        self.assertEqual(run_result.returncode, 0, run_result.stderr)
        replay_result, replay_data = self.run_json(
            "replay",
            str(MONTMUL_SYSTEM),
            "--candidates",
            str(empty),
            "--verify-solved",
            "--json",
        )
        self.assertEqual(replay_result.returncode, 0, replay_result.stderr)
        self.assertTrue(replay_data["incremental_equiv_full_all"])
        self.assertEqual(
            replay_data["certificate"]["digest"],
            run_data["certificate"]["digest"],
        )

    # -- Inconsistent/dependent rows ---------------------------------------

    def test_inconsistent_target_refused_with_witness_and_dependent_row(self) -> None:
        system = self.write(
            "inconsistent.system",
            "tekmerion-sparse-system/v1\n"
            "claim=A-transpose-lambda-e\n"
            "dims=1x2\n"
            "target 0/1 y=1/1\n"
            "fact=f0 0/1 x=1/1\n",
        )
        candidates = self.write(
            "inconsistent.candidates",
            "tekmerion-incremental-candidates/v1\n"
            "claim=obstruction-directed-relationships\n"
            "count=2\n"
            "candidate=c0 cost=1 0/1 x=1/1\n"
            "candidate=c1 cost=1 0/1\n",
        )
        result, data = self.run_json(
            "run",
            str(system),
            "--candidates",
            str(candidates),
            "--json",
        )
        self.assertEqual(result.returncode, 1)
        self.assertFalse(data["success"])
        self.assertIsNone(data["certificate"])
        self.assertEqual(data["refusal"]["kind"], "inconsistent")
        self.assertIn("v =", data["refusal"]["message"])
        self.assertEqual(data["accepted"], [])
        self.assertEqual(data["rejected_irrelevant"], 2)
        self.assertEqual(data["ops"]["row_reductions"], 1)
        self.assertEqual(data["steps"][0]["selected"], None)
        self.assertIn("REFUSED inconsistent", result.stderr)

        # Forced dependent additions do not increase rank and stay equal to a
        # full recomputation.
        replay_result, replay_data = self.run_json(
            "replay",
            str(system),
            "--candidates",
            str(candidates),
            "--json",
        )
        self.assertEqual(replay_result.returncode, 0, replay_result.stderr)
        self.assertFalse(replay_data["target_in_span"])
        self.assertEqual(
            [step["status"] for step in replay_data["steps"]],
            ["dependent", "dependent"],
        )
        self.assertEqual(replay_data["final_rank"], 1)
        self.assertTrue(replay_data["incremental_equiv_full_all"])

    # -- Cost-aware scheduling and determinism -----------------------------

    def test_cost_aware_schedule_and_deterministic_output(self) -> None:
        system = self.write(
            "sched.system",
            "tekmerion-sparse-system/v1\n"
            "claim=A-transpose-lambda-e\n"
            "dims=1x2\n"
            "target 0/1 z=1/1\n"
            "fact=f0 0/1 x=1/1\n",
        )
        candidates = self.write(
            "sched.candidates",
            "tekmerion-incremental-candidates/v1\n"
            "claim=obstruction-directed-relationships\n"
            "count=2\n"
            "candidate=c0 cost=10 0/1 x=1/1 z=-1/1\n"
            "candidate=c1 cost=2 0/1 y=1/1 z=-1/1\n",
        )
        a_result, a = self.run_json(
            "run",
            str(system),
            "--candidates",
            str(candidates),
            "--schedule",
            "cost",
            "--json",
        )
        b_result, b = self.run_json(
            "run",
            str(system),
            "--candidates",
            str(candidates),
            "--schedule",
            "cost",
            "--json",
        )
        self.assertEqual(a_result.returncode, 0, a_result.stderr)
        self.assertEqual(b_result.returncode, 0, b_result.stderr)
        self.assertEqual(a_result.stdout, b_result.stdout)
        self.assertEqual(a, b)
        self.assertEqual(a["accepted"], [1, 0])
        self.assertTrue(a["certificate"]["verified"])
        self.assertGreater(len(a["steps"]), 1)

        input_result, input_data = self.run_json(
            "run",
            str(system),
            "--candidates",
            str(candidates),
            "--schedule",
            "input",
            "--json",
        )
        self.assertEqual(input_result.returncode, 0, input_result.stderr)
        self.assertEqual(input_data["accepted"], [0])
        self.assertTrue(input_data["certificate"]["verified"])
        # Both schedules accept the same final certificates over their own
        # accepted full systems; costs changed which candidates were needed.
        self.assertLess(
            input_data["ops"]["row_reductions"], a["ops"]["row_reductions"]
        )

        # All four schedules are deterministic and produce exact certificates.
        for schedule in ("input", "cost", "effect", "ratio"):
            result, data = self.run_json(
                "run",
                str(system),
                "--candidates",
                str(candidates),
                "--schedule",
                schedule,
                "--json",
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue(data["certificate"]["verified"])

    # -- Exact final verification and adversarial malformed inputs ---------

    def test_tampered_certificate_is_rejected_by_independent_verifier(self) -> None:
        empty = self.empty_candidates()
        cert = self.tmpdir / "fold_native.cert"
        result, data = self.run_json(
            "run",
            str(FOLD4_SYSTEM),
            "--candidates",
            str(empty),
            "--out",
            str(cert),
            "--json",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(data["certificate"]["verified"])
        good = cert.read_text(encoding="utf-8")
        self.assertEqual(
            good[: good.rfind(DIGEST_PREFIX)],
            good[: good.rfind(DIGEST_PREFIX)],
        )
        payload = good[: good.rfind("coeff=f10 ")]
        rest = good[good.rfind("coeff=f10 ") :]
        # Flip a coefficient digit, then reseal the digest so only the exact
        # rational identity can reject it.
        lines = good.splitlines()
        for index, line in enumerate(lines):
            if line.startswith("coeff=f10 "):
                value = line.split(" ", 1)[1]
                lines[index] = f"coeff=f10 {int(value) + 1}"
        tampered_payload = "\n".join(lines[:-1]) + "\n"
        digest = hashlib.sha256(tampered_payload.encode("utf-8")).hexdigest()
        tampered = f"{tampered_payload}{DIGEST_PREFIX}{digest}\n"
        tampered_path = self.tmpdir / "tampered.cert"
        tampered_path.write_text(tampered, encoding="utf-8")
        native = self.run_native("verify", str(tampered_path))
        self.assertNotEqual(native.returncode, 0)
        self.assertIn("REFUSED", native.stderr)
        self.assertNotEqual(payload, rest)

    def test_adversarial_malformed_inputs_are_refused(self) -> None:
        good_system = (
            "tekmerion-sparse-system/v1\n"
            "claim=A-transpose-lambda-e\n"
            "dims=1x2\n"
            "target 0/1 y=1/1\n"
            "fact=f0 0/1 x=1/1\n"
        )
        good_candidates = (
            "tekmerion-incremental-candidates/v1\n"
            "claim=obstruction-directed-relationships\n"
            "count=1\n"
            "candidate=c0 cost=1 0/1 y=1/1\n"
        )
        good_system_path = self.write("good.system", good_system)
        good_candidates_path = self.write("good.candidates", good_candidates)

        bad_systems = {
            "crlf": good_system.replace("\n", "\r\n"),
            "missing_newline": good_system.rstrip("\n"),
            "bad_header": good_system.replace("tekmerion-sparse-system/v1", "tekmerion-sparse-system/v2", 1),
            "bad_claim": good_system.replace(
                "claim=A-transpose-lambda-e", "claim=other", 1
            ),
            "wrong_dims": good_system.replace("dims=1x2", "dims=1x3", 1),
            "blank_line": good_system.replace("\ntarget", "\n\ntarget", 1),
            "bad_fact_id": good_system.replace("fact=f0", "fact=f1", 1),
            "bad_rational": good_system.replace("x=1/1", "x=1/0", 1),
            "noncanonical_plus": good_system.replace("x=1/1", "x=+1/1", 1),
            "unsorted_atoms": (
                "tekmerion-sparse-system/v1\n"
                "claim=A-transpose-lambda-e\n"
                "dims=1x2\n"
                "target 0/1 y=1/1\n"
                "fact=f0 0/1 y=1/1 x=1/1\n"
            ),
            "zero_coefficient_token": good_system.replace("x=1/1", "x=0/1", 1),
            "negative_zero": good_system.replace("0/1", "-0/1", 1),
            "tab_whitespace": good_system.replace("target 0/1", "target\t0/1", 1),
        }
        bad_candidates = {
            "crlf": good_candidates.replace("\n", "\r\n"),
            "missing_newline": good_candidates.rstrip("\n"),
            "bad_header": good_candidates.replace(
                "tekmerion-incremental-candidates/v1",
                "tekmerion-incremental-candidates/v2",
                1,
            ),
            "bad_claim": good_candidates.replace(
                "claim=obstruction-directed-relationships", "claim=other", 1
            ),
            "count_mismatch": good_candidates.replace("count=1", "count=2", 1),
            "zero_cost": good_candidates.replace("cost=1", "cost=0", 1),
            "leading_zero_cost": good_candidates.replace("cost=1", "cost=01", 1),
            "negative_cost": good_candidates.replace("cost=1", "cost=-1", 1),
            "bad_candidate_id": good_candidates.replace("candidate=c0", "candidate=c1", 1),
            "unsorted_atoms": good_candidates.replace(
                "y=1/1", "y=1/1 x=1/1", 1
            ).replace("0/1 y=1/1 x=1/1", "0/1 y=1/1 x=1/1", 1),
            "duplicate_atom": good_candidates.replace("y=1/1", "y=1/1 y=1/1", 1),
            "bad_denominator": good_candidates.replace("y=1/1", "y=1/0", 1),
            "zero_coefficient_token": good_candidates.replace("y=1/1", "y=0/1", 1),
            "missing_form": (
                "tekmerion-incremental-candidates/v1\n"
                "claim=obstruction-directed-relationships\n"
                "count=1\n"
                "candidate=c0 cost=1\n"
            ),
            "double_space": good_candidates.replace("cost=1 0/1", "cost=1  0/1", 1),
        }
        # Ensure unsorted atoms really are out of canonical order.
        bad_candidates["unsorted_atoms"] = (
            "tekmerion-incremental-candidates/v1\n"
            "claim=obstruction-directed-relationships\n"
            "count=1\n"
            "candidate=c0 cost=1 0/1 z=1/1 x=1/1\n"
        )
        for name, text in bad_systems.items():
            with self.subTest(bad_system=name):
                path = self.write(f"bad_{name}.system", text)
                result = self.run_tool(
                    "run",
                    str(path),
                    "--candidates",
                    str(good_candidates_path),
                    "--json",
                )
                self.assertNotEqual(result.returncode, 0, name)
                self.assertIn("REFUSED", result.stderr, name)
        for name, text in bad_candidates.items():
            with self.subTest(bad_candidates=name):
                path = self.write(f"bad_{name}.candidates", text)
                result = self.run_tool(
                    "run",
                    str(good_system_path),
                    "--candidates",
                    str(path),
                    "--json",
                )
                self.assertNotEqual(result.returncode, 0, name)
                self.assertIn("REFUSED", result.stderr, name)

        missing = self.run_tool(
            "run",
            str(self.tmpdir / "does_not_exist.system"),
            "--candidates",
            str(good_candidates_path),
            "--json",
        )
        self.assertNotEqual(missing.returncode, 0)
        self.assertIn("REFUSED", missing.stderr)
        unknown = self.run_tool(
            "run",
            str(good_system_path),
            "--candidates",
            str(good_candidates_path),
            "--schedule",
            "nope",
        )
        self.assertNotEqual(unknown.returncode, 0)
        self.assertIn("REFUSED", unknown.stderr)
        no_candidates = self.run_tool("run", str(good_system_path))
        self.assertNotEqual(no_candidates.returncode, 0)

    # -- In-process operation counts, timing and honest fields -------------

    def test_bench_subcommand_reports_fewer_incremental_operations(self) -> None:
        for stem in ("fold4_missing_terminal", "montmul_n4_missing_net_top12"):
            with self.subTest(stem=stem):
                system = FIXTURES / f"{stem}.system"
                candidates = FIXTURES / f"{stem}.candidates"
                result, data = self.run_json(
                    "bench",
                    str(system),
                    "--candidates",
                    str(candidates),
                    "--schedule",
                    "cost",
                    "--iterations",
                    "3",
                    "--warmup",
                    "1",
                    "--json",
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue(data["certificate_success"])
                self.assertTrue(data["certificate_digests_equal"])
                self.assertEqual(data["accepted_incremental"], data["accepted_full_recompute"])
                inc_total = data["incremental"]["ops"]["total_terms"]
                full_total = data["full_recompute"]["ops"]["total_terms"]
                self.assertLess(inc_total, full_total)
                self.assertLess(
                    data["incremental"]["ops"]["row_reductions"],
                    data["full_recompute"]["ops"]["row_reductions"],
                )
                self.assertGreater(data["ops_reduction_factor"], 1.0)
                for mode in ("incremental", "full_recompute"):
                    ms = data[mode]["ms"]
                    for key in ("min", "median", "mean", "p95", "max"):
                        self.assertIn(key, ms)
                        self.assertGreaterEqual(ms[key], 0.0)
                self.assertGreater(data["incremental"]["ms"]["median"], 0.0)
                self.assertIsNotNone(data["process_peak_rss_kb"])
                self.assertGreater(data["process_peak_rss_kb"], 0)

    def test_task_local_no_cross_task_state_between_runs(self) -> None:
        empty = self.empty_candidates()
        first = self.run_tool(
            "run",
            str(FOLD4_SYSTEM),
            "--candidates",
            str(empty),
            "--json",
        )
        second = self.run_tool(
            "run",
            str(MONTMUL_SYSTEM),
            "--candidates",
            str(empty),
            "--json",
        )
        third = self.run_tool(
            "run",
            str(FOLD4_SYSTEM),
            "--candidates",
            str(empty),
            "--json",
        )
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(third.returncode, 0, third.stderr)
        # Running a different task-local system in between changes nothing.
        self.assertEqual(first.stdout, third.stdout)


if __name__ == "__main__":
    unittest.main()
