#!/usr/bin/env python3
"""Deterministic tests for tiered exact arithmetic and layout efficiency
(T11.116.13 / XCII.737).

Compiles `tools/tiered_exact_arith.rs` with `rustc` in a temporary directory,
runs its built-in Rust unit tests, and exercises the CLI on committed
sparse-linear/incremental-DSFB fixtures, small representative systems,
malformed inputs, overflow/promotion boundaries, deterministic output and
benchmark comparisons.  No HOL Light is run and no human proof path is read.
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import tempfile
import unittest
from fractions import Fraction
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "tiered_exact_arith.rs"
SPARSE = REPO / "research" / "fixtures" / "sparse-linear"
DSFB = REPO / "research" / "fixtures" / "incremental-dsfb"


def fmt_form(terms: dict[str, Fraction]) -> str:
    fields = ["0/1"]
    for atom in sorted(terms):
        value = terms[atom]
        if value:
            fields.append(f"{atom}={value.numerator}/{value.denominator}")
    return " ".join(fields)


def write_system(
    path: Path,
    facts: list[dict[str, Fraction]],
    target: dict[str, Fraction],
) -> None:
    atoms = sorted(set(target) | set().union(*(set(f) for f in facts)))
    lines = [
        "tekmerion-sparse-system/v1",
        "claim=A-transpose-lambda-e",
        f"dims={len(facts)}x{len(atoms)}",
        "target " + fmt_form(target),
    ]
    for index, fact in enumerate(facts):
        lines.append(f"fact=f{index} " + fmt_form(fact))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def linear_target(
    facts: list[dict[str, Fraction]],
    coefficients: list[Fraction],
) -> dict[str, Fraction]:
    target: dict[str, Fraction] = {}
    for coefficient, fact in zip(coefficients, facts):
        for atom, value in fact.items():
            target[atom] = target.get(atom, Fraction(0)) + coefficient * value
    return {atom: value for atom, value in target.items() if value}


def dense_integer_system(path: Path) -> None:
    n = 8
    facts: list[dict[str, Fraction]] = []
    for i in range(n):
        terms: dict[str, Fraction] = {}
        for j in range(n):
            value = ((i * 5 + j * 3) % 9) - 4
            if value == 0:
                value = 1
            terms[f"x{j}"] = Fraction(value)
        facts.append(terms)
    coeffs = [Fraction((i % 5) - 2 or 1) for i in range(n)]
    write_system(path, facts, linear_target(facts, coeffs))


def wide_integer_system(path: Path) -> None:
    n = 4
    base = 1 << 70
    facts: list[dict[str, Fraction]] = []
    for i in range(n):
        terms: dict[str, Fraction] = {}
        for j in range(n):
            if (i + j) % 2 == 0:
                value = (base + i * (1 << 12) + j) * (1 if (i + j) % 4 == 0 else -1)
            else:
                value = -(1 << 80) + i * 97 - j * 13
            terms[f"y{j}"] = Fraction(value)
        facts.append(terms)
    coeffs = [Fraction((i % 3) - 1) for i in range(n)]
    write_system(path, facts, linear_target(facts, coeffs))


def sparse_integer_system(path: Path) -> None:
    n = 16
    facts: list[dict[str, Fraction]] = []
    for i in range(n):
        terms: dict[str, Fraction] = {
            f"z{i}": Fraction(2),
            f"z{(i + 1) % n}": Fraction(-1),
        }
        if i % 4 == 0:
            key = f"z{(i + 5) % n}"
            terms[key] = terms.get(key, Fraction(0)) + 1
        facts.append({k: v for k, v in terms.items() if v})
    coeffs = [Fraction(((i * 3) % 5) - 2 or 1) for i in range(n)]
    write_system(path, facts, linear_target(facts, coeffs))


def rational_system(path: Path) -> None:
    n = 8
    facts: list[dict[str, Fraction]] = []
    for i in range(n):
        terms: dict[str, Fraction] = {}
        for j in range(n):
            numerator = ((i * 3 + j * 5) % 7) - 3
            if numerator == 0:
                numerator = 1
            denominator = 2 + ((i + j) % 6)
            terms[f"q{j}"] = Fraction(numerator, denominator)
        facts.append(terms)
    coeffs = [Fraction((i % 5) - 2 or 1, (i % 4) + 2) for i in range(n)]
    write_system(path, facts, linear_target(facts, coeffs))


def large_integer_system(path: Path) -> None:
    # Coefficients around 2^200; naive fixed-width/float paths would lose digits.
    big = 1 << 200
    facts = [
        {"a": Fraction(big + 1), "b": Fraction(1)},
        {"a": Fraction(1), "b": Fraction(big + 3)},
    ]
    target = linear_target(facts, [Fraction(3), Fraction(-2)])
    write_system(path, facts, target)


class TieredExactArithTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        rustc = shutil.which("rustc")
        if rustc is None:
            raise unittest.SkipTest("rustc is not available")
        cls._tmp = tempfile.TemporaryDirectory(prefix="t1111613_")
        tmp = Path(cls._tmp.name)
        cls.tmpdir = tmp
        cls.binary = tmp / "tiered_exact_arith"
        cls.test_binary = tmp / "tiered_exact_arith_test"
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

    def verify(self, system: Path, candidates: Path | None = None) -> dict:
        args = ["verify", str(system), "--json"]
        if candidates is not None:
            args = [
                "verify",
                str(system),
                "--candidates",
                str(candidates),
                "--json",
            ]
        result, data = self.run_json(*args)
        self.assertEqual(result.returncode, 0, result.stderr)
        return data

    # -- Rust unit tests / boundary selftest -------------------------------

    def test_rust_unit_tests_pass(self) -> None:
        result = subprocess.run(
            [str(self.test_binary)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("test result: ok. 9 passed; 0 failed", result.stdout)

    def test_selftest_promotions_overflow_and_no_precision_loss(self) -> None:
        first = self.run_tool("selftest", "--json")
        second = self.run_tool("selftest", "--json")
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(first.stdout, second.stdout)
        data = json.loads(first.stdout)
        self.assertTrue(data["ok"])
        self.assertGreaterEqual(data["checks"], 13)
        promotions = {item["label"]: item["kind"] for item in data["promotions"]}
        self.assertEqual(promotions["i64::MAX + 1"], "wide")
        self.assertEqual(promotions["i128::MAX + 1"], "big")

    # -- Committed fixtures -------------------------------------------------

    def test_committed_sparse_linear_fixtures_equivalent_and_deterministic(self) -> None:
        for name in ("fold4.system", "montmul_n4.system"):
            with self.subTest(fixture=name):
                system = SPARSE / name
                first = self.run_tool("verify", str(system), "--json")
                second = self.run_tool("verify", str(system), "--json")
                self.assertEqual(first.returncode, 0, first.stderr)
                self.assertEqual(first.stdout, second.stdout)
                data = json.loads(first.stdout)
                eq = data["equivalence"]
                self.assertTrue(eq["all_ok"])
                self.assertTrue(eq["int_big_vs_tiered"])
                self.assertTrue(eq["rational_big_vs_tiered_vs_lazy"])
                self.assertTrue(eq["arena_vs_baseline_forms"])
                self.assertTrue(eq["layouts_vs_baseline"])
                self.assertTrue(eq["scratch_reuse_vs_fresh"])
                self.assertFalse(eq["int_i64_applicable"])
                self.assertFalse(eq["int_i128_applicable"])
                self.assertIn("does not fit", eq["int_i64_reason"])
                self.assertIn("does not fit", eq["int_i128_reason"])
                digests = data["digests"]
                self.assertEqual(digests["int_big"], digests["int_tiered"])
                self.assertEqual(digests["rat_big"], digests["rat_tiered"])
                self.assertEqual(digests["rat_big"], digests["rat_lazy_end"])
                self.assertEqual(digests["rat_big"], digests["rat_lazy_batch8"])
                self.assertEqual(digests["baseline_forms"], digests["arena"])
                for layout in data["layouts"].values():
                    self.assertEqual(layout["digest"], digests["matvec_baseline"])
                    self.assertGreater(layout["storage_bytes"], 0)
                self.assertTrue(
                    data["layouts"]["adaptive"]["kind"].startswith("csc:")
                )

    def test_incremental_dsfb_fixtures_with_candidates(self) -> None:
        for stem in (
            "fold4_missing_terminal",
            "montmul_n4_missing_net_top",
            "montmul_n4_missing_net_top12",
        ):
            with self.subTest(fixture=stem):
                system = DSFB / f"{stem}.system"
                candidates = DSFB / f"{stem}.candidates"
                data = self.verify(system, candidates)
                self.assertTrue(data["equivalence"]["all_ok"])
                self.assertGreater(data["candidate_rows"], 0)
                self.assertEqual(
                    data["rows"],
                    data["base_rows"] + data["candidate_rows"],
                )
                self.assertEqual(
                    data["digests"]["matvec_adaptive"],
                    data["digests"]["matvec_baseline"],
                )
                self.assertTrue(
                    data["layouts"]["adaptive"]["kind"].startswith("csc:")
                )

    # -- Small representative systems --------------------------------------

    def test_small_systems_native_paths_and_adaptive_dense_sparse(self) -> None:
        dense = self.tmpdir / "dense_int_8.system"
        dense_integer_system(dense)
        data = self.verify(dense)
        self.assertTrue(data["equivalence"]["all_ok"])
        self.assertTrue(data["equivalence"]["int_i64_applicable"])
        self.assertTrue(data["equivalence"]["int_i64_checked"])
        self.assertTrue(data["equivalence"]["int_i128_applicable"])
        self.assertTrue(data["equivalence"]["int_i128_checked"])
        self.assertTrue(data["layouts"]["adaptive"]["kind"].startswith("dense:"))
        digests = data["digests"]
        self.assertEqual(digests["int_big"], digests["int_tiered"])
        self.assertEqual(digests["rat_big"], digests["rat_lazy_end"])

        wide = self.tmpdir / "wide_int_4.system"
        wide_integer_system(wide)
        data = self.verify(wide)
        self.assertTrue(data["equivalence"]["all_ok"])
        self.assertFalse(data["equivalence"]["int_i64_applicable"])
        self.assertTrue(data["equivalence"]["int_i128_applicable"])
        self.assertTrue(data["equivalence"]["int_i128_checked"])
        self.assertEqual(
            data["digests"]["int_big"],
            data["digests"]["int_i128_checked"],
        )
        self.assertIsNone(data["digests"]["int_i64_checked"])

        sparse = self.tmpdir / "sparse_int_16.system"
        sparse_integer_system(sparse)
        data = self.verify(sparse)
        self.assertTrue(data["equivalence"]["all_ok"])
        self.assertTrue(data["equivalence"]["int_i64_applicable"])
        self.assertTrue(data["layouts"]["adaptive"]["kind"].startswith("csc:"))

        rational = self.tmpdir / "rational_8.system"
        rational_system(rational)
        data = self.verify(rational)
        self.assertTrue(data["equivalence"]["all_ok"])
        self.assertTrue(data["equivalence"]["rational_big_vs_tiered_vs_lazy"])
        self.assertTrue(data["equivalence"]["arena_vs_baseline_forms"])
        self.assertTrue(data["equivalence"]["layouts_vs_baseline"])
        self.assertEqual(
            data["digests"]["rat_big"], data["digests"]["rat_lazy_end"]
        )

    def test_large_values_exact_equivalence(self) -> None:
        path = self.tmpdir / "large_int_2.system"
        large_integer_system(path)
        data = self.verify(path)
        self.assertTrue(data["equivalence"]["all_ok"])
        self.assertTrue(data["equivalence"]["int_big_vs_tiered"])
        self.assertFalse(data["equivalence"]["int_i64_applicable"])
        self.assertFalse(data["equivalence"]["int_i128_applicable"])

    # -- Bench subcommand ---------------------------------------------------

    def test_bench_subcommand_timings_digests_and_peak_rss(self) -> None:
        system = SPARSE / "fold4.system"
        result, data = self.run_json(
            "bench",
            str(system),
            "--iterations",
            "3",
            "--warmup",
            "1",
            "--only",
            "all",
            "--json",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(data["schema"], "tekmerion.tiered-exact-arith-bench/1")
        self.assertGreater(data["process_peak_rss_kb"], 0)
        self.assertEqual(data["adaptive_choice"], "csc")
        modes = data["modes"]
        for mode in (
            "int_big",
            "int_tiered",
            "rat_norm",
            "rat_tiered",
            "rat_lazy_end",
            "rat_lazy_batch8",
            "baseline_forms",
            "arena",
            "layout_aos",
            "layout_soa",
            "layout_csr",
            "layout_csc",
            "layout_dense",
            "layout_adaptive",
            "matvec_fresh",
            "matvec_scratch",
        ):
            self.assertIn(mode, modes, mode)
            for key in ("min_ms", "median_ms", "mean_ms", "p95_ms", "max_ms"):
                self.assertIn(key, modes[mode], f"{mode}:{key}")
                self.assertGreaterEqual(modes[mode][key], 0.0, f"{mode}:{key}")
        self.assertEqual(
            modes["int_big"]["digest"], modes["int_tiered"]["digest"]
        )
        rat_digest = modes["rat_norm"]["digest"]
        for mode in ("rat_tiered", "rat_lazy_end", "rat_lazy_batch8"):
            self.assertEqual(modes[mode]["digest"], rat_digest, mode)
        self.assertEqual(
            modes["baseline_forms"]["digest"], modes["arena"]["digest"]
        )
        baseline_digest = modes["layout_csr"]["baseline_digest"]
        for mode in (
            "layout_aos",
            "layout_soa",
            "layout_csr",
            "layout_csc",
            "layout_dense",
            "layout_adaptive",
            "matvec_fresh",
            "matvec_scratch",
        ):
            self.assertEqual(modes[mode]["digest"], baseline_digest, mode)
        self.assertEqual(
            modes["matvec_fresh"]["digest"], modes["matvec_scratch"]["digest"]
        )
        self.assertFalse(modes["int_i64_checked"]["applicable"])
        self.assertFalse(modes["int_i128_checked"]["applicable"])

        only = self.run_json(
            "bench",
            str(system),
            "--iterations",
            "1",
            "--warmup",
            "0",
            "--only",
            "layout_csr",
            "--json",
        )[1]
        self.assertEqual(list(only["modes"].keys()), ["layout_csr"])

    def test_bench_native_paths_on_small_dense_system(self) -> None:
        dense = self.tmpdir / "bench_dense_8.system"
        dense_integer_system(dense)
        result, data = self.run_json(
            "bench",
            str(dense),
            "--iterations",
            "2",
            "--warmup",
            "1",
            "--only",
            "int_i64_checked",
            "--json",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        mode = data["modes"]["int_i64_checked"]
        self.assertTrue(mode["applicable"])
        self.assertIsNotNone(mode["digest"])
        _, full = self.run_json(
            "bench",
            str(dense),
            "--iterations",
            "1",
            "--warmup",
            "0",
            "--only",
            "int_big",
            "--json",
        )
        self.assertEqual(
            mode["digest"], full["modes"]["int_big"]["digest"]
        )

    # -- Malformed inputs / options ----------------------------------------

    def test_malformed_inputs_and_options_are_refused(self) -> None:
        good_system = (
            "tekmerion-sparse-system/v1\n"
            "claim=A-transpose-lambda-e\n"
            "dims=1x1\n"
            "target 0/1 x=1/1\n"
            "fact=f0 0/1 x=1/1\n"
        )
        good_candidates = (
            "tekmerion-incremental-candidates/v1\n"
            "claim=obstruction-directed-relationships\n"
            "count=1\n"
            "candidate=c0 cost=1 0/1 x=1/1\n"
        )
        good_system_path = self.tmpdir / "good.system"
        good_candidates_path = self.tmpdir / "good.candidates"
        good_system_path.write_text(good_system, encoding="utf-8")
        good_candidates_path.write_text(good_candidates, encoding="utf-8")

        bad_systems = {
            "crlf": good_system.replace("\n", "\r\n"),
            "missing_newline": good_system.rstrip("\n"),
            "bad_header": good_system.replace(
                "tekmerion-sparse-system/v1", "tekmerion-sparse-system/v2", 1
            ),
            "bad_claim": good_system.replace(
                "claim=A-transpose-lambda-e", "claim=other", 1
            ),
            "wrong_dims": good_system.replace("dims=1x1", "dims=1x2", 1),
            "blank_line": good_system.replace("\ntarget", "\n\ntarget", 1),
            "bad_fact_id": good_system.replace("fact=f0", "fact=f1", 1),
            "bad_denominator": good_system.replace("x=1/1", "x=1/0", 1),
            "noncanonical_plus": good_system.replace("x=1/1", "x=+1/1", 1),
            "zero_coefficient": good_system.replace("x=1/1", "x=0/1", 1),
            "negative_zero": good_system.replace("0/1", "-0/1", 1),
            "unsorted_atoms": good_system.replace(
                "fact=f0 0/1 x=1/1", "fact=f0 0/1 y=1/1 x=1/1", 1
            ),
            "duplicate_atom": good_system.replace(
                "fact=f0 0/1 x=1/1", "fact=f0 0/1 x=1/1 x=2/1", 1
            ),
            "tab_whitespace": good_system.replace("target 0/1", "target\t0/1", 1),
            "double_space": good_system.replace("fact=f0 0/1", "fact=f0  0/1", 1),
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
            "bad_candidate_id": good_candidates.replace(
                "candidate=c0", "candidate=c1", 1
            ),
            "bad_denominator": good_candidates.replace("x=1/1", "x=1/0", 1),
            "zero_coefficient": good_candidates.replace("x=1/1", "x=0/1", 1),
            "missing_form": (
                "tekmerion-incremental-candidates/v1\n"
                "claim=obstruction-directed-relationships\n"
                "count=1\n"
                "candidate=c0 cost=1\n"
            ),
            "double_space": good_candidates.replace(
                "cost=1 0/1", "cost=1  0/1", 1
            ),
        }
        for name, text in bad_systems.items():
            path = self.tmpdir / f"bad_{name}.system"
            path.write_text(text, encoding="utf-8")
            with self.subTest(bad_system=name):
                result = self.run_tool("verify", str(path), "--json")
                self.assertNotEqual(result.returncode, 0, name)
                self.assertIn("REFUSED", result.stderr, name)
        for name, text in bad_candidates.items():
            path = self.tmpdir / f"bad_{name}.candidates"
            path.write_text(text, encoding="utf-8")
            with self.subTest(bad_candidates=name):
                result = self.run_tool(
                    "verify",
                    str(good_system_path),
                    "--candidates",
                    str(path),
                    "--json",
                )
                self.assertNotEqual(result.returncode, 0, name)
                self.assertIn("REFUSED", result.stderr, name)

        missing = self.run_tool("verify", str(self.tmpdir / "missing.system"))
        self.assertNotEqual(missing.returncode, 0)
        self.assertIn("REFUSED", missing.stderr)
        unknown_option = self.run_tool(
            "verify", str(good_system_path), "--nope"
        )
        self.assertNotEqual(unknown_option.returncode, 0)
        self.assertIn("REFUSED", unknown_option.stderr)
        bad_mode = self.run_tool(
            "bench", str(good_system_path), "--only", "nope"
        )
        self.assertNotEqual(bad_mode.returncode, 0)
        self.assertIn("REFUSED", bad_mode.stderr)
        bad_iter = self.run_tool(
            "bench", str(good_system_path), "--iterations", "0"
        )
        self.assertNotEqual(bad_iter.returncode, 0)
        self.assertIn("REFUSED", bad_iter.stderr)
        missing_value = self.run_tool(
            "verify", str(good_system_path), "--candidates"
        )
        self.assertNotEqual(missing_value.returncode, 0)
        self.assertIn("REFUSED", missing_value.stderr)

    def test_verify_deterministic_across_runs_for_generated_rational(self) -> None:
        path = self.tmpdir / "det_rational_8.system"
        rational_system(path)
        first = self.run_tool("verify", str(path), "--json")
        second = self.run_tool("verify", str(path), "--json")
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(first.stdout, second.stdout)
        self.assertEqual(
            hashlib.sha256(first.stdout.encode("utf-8")).hexdigest(),
            hashlib.sha256(second.stdout.encode("utf-8")).hexdigest(),
        )


if __name__ == "__main__":
    unittest.main()
