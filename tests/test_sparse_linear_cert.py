#!/usr/bin/env python3
"""Deterministic tests for the adaptive exact sparse linear algebra engine
(T11.116.11 / XCII.733).

These tests compile `tools/sparse_linear_cert.rs` and the independent
`tools/native_arith_check.rs` with `rustc` in a temporary directory, run the
Rust unit tests, and exercise the CLI on small/medium/large sparse systems,
committed fixtures, adversarial corrupted certificates/formats, inconsistent
and obstructed systems, and typed refusals.  They do not run HOL Light and do
not read human proof paths.
"""

from __future__ import annotations

import hashlib
import shutil
import subprocess
import tempfile
import unittest
from fractions import Fraction
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "sparse_linear_cert.rs"
NATIVE = REPO / "tools" / "native_arith_check.rs"
MONTMUL_SYSTEM = REPO / "research" / "fixtures" / "sparse-linear" / "montmul_n4.system"
FOLD4_SYSTEM = REPO / "research" / "fixtures" / "sparse-linear" / "fold4.system"
MONTMUL_CERT = REPO / "research" / "fixtures" / "native-arith" / "montmul_n4.cert"
DIGEST_PREFIX = "digest=sha256:"


def reseal(text: str) -> str:
    payload = text[: text.rfind(DIGEST_PREFIX)]
    digest = hashlib.sha256(payload.encode("utf-8")).hexdigest()
    return f"{payload}{DIGEST_PREFIX}{digest}\n"


def parse_kv(line: str) -> dict[str, str]:
    result: dict[str, str] = {}
    for token in line.split():
        if "=" in token:
            key, value = token.split("=", 1)
            result[key] = value
    return result


def format_int_form(terms: dict[str, int]) -> str:
    fields = ["0/1"]
    for atom in sorted(terms):
        value = terms[atom]
        if value:
            fields.append(f"{atom}={value}/1")
    return " ".join(fields)


def write_int_system(path: Path, facts: list[dict[str, int]], target: dict[str, int]) -> None:
    atoms = sorted(set(target) | set().union(*(set(f) for f in facts)))
    lines = [
        "tekmerion-sparse-system/v1",
        "claim=A-transpose-lambda-e",
        f"dims={len(facts)}x{len(atoms)}",
        "target " + format_int_form(target),
    ]
    for index, fact in enumerate(facts):
        lines.append(f"fact=f{index} " + format_int_form(fact))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def write_rational_system(
    path: Path,
    facts: list[dict[str, Fraction]],
    target: dict[str, Fraction],
) -> None:
    atoms = sorted(set(target) | set().union(*(set(f) for f in facts)))

    def fmt(d: dict[str, Fraction]) -> str:
        fields = ["0/1"]
        for atom in sorted(d):
            value = d[atom]
            if value:
                fields.append(f"{atom}={value.numerator}/{value.denominator}")
        return " ".join(fields)

    lines = [
        "tekmerion-sparse-system/v1",
        "claim=A-transpose-lambda-e",
        f"dims={len(facts)}x{len(atoms)}",
        "target " + fmt(target),
    ]
    for index, fact in enumerate(facts):
        lines.append(f"fact=f{index} " + fmt(fact))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def generate_large_sparse(n: int = 120) -> tuple[list[dict[str, int]], dict[str, int]]:
    facts: list[dict[str, int]] = []
    for i in range(n):
        d: dict[str, int] = {f"x{i}": 2, f"x{(i + 1) % n}": -1}
        if i % 4 == 0:
            key = f"x{(i * 7 + 3) % n}"
            d[key] = d.get(key, 0) + 3
        if i % 5 == 0:
            key = f"x{(i * 11 + 5) % n}"
            d[key] = d.get(key, 0) - 2
        facts.append({k: v for k, v in d.items() if v})
    lambdas = [((i * 7) % 5) - 2 for i in range(n)]
    target: dict[str, int] = {}
    for coefficient, fact in zip(lambdas, facts):
        for atom, value in fact.items():
            target[atom] = target.get(atom, 0) + coefficient * value
    return facts, {k: v for k, v in target.items() if v}


def generate_medium_sparse(n: int = 20) -> tuple[list[dict[str, int]], dict[str, int]]:
    facts: list[dict[str, int]] = []
    for i in range(n):
        d: dict[str, int] = {f"x{i}": 2, f"x{(i + 1) % n}": -1}
        if i % 5 == 0:
            key = f"x{(i + 7) % n}"
            d[key] = d.get(key, 0) + 1
        facts.append(d)
    target: dict[str, int] = {}
    for i, fact in enumerate(facts):
        coefficient = -2 if i % 3 == 0 else 1
        for atom, value in fact.items():
            target[atom] = target.get(atom, 0) + coefficient * value
    return facts, {k: v for k, v in target.items() if v}


class SparseLinearCertTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        rustc = shutil.which("rustc")
        if rustc is None:
            raise unittest.SkipTest("rustc is not available")
        cls._tmp = tempfile.TemporaryDirectory(prefix="t11111611_")
        tmp = Path(cls._tmp.name)
        cls.tmpdir = tmp
        cls.binary = tmp / "sparse_linear_cert"
        cls.test_binary = tmp / "sparse_linear_cert_test"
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

    def run_binary(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [str(self.binary), *args],
            capture_output=True,
            text=True,
            timeout=120,
        )

    def run_native(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [str(self.native_binary), *args],
            capture_output=True,
            text=True,
            timeout=60,
        )

    def solve(
        self,
        system: Path,
        *,
        solver: str = "auto",
        extra: tuple[str, ...] = (),
    ) -> tuple[subprocess.CompletedProcess[str], Path | None]:
        out = self.tmpdir / f"out_{hashlib.sha256(str(system).encode()).hexdigest()[:8]}_{solver}.cert"
        out.unlink(missing_ok=True)
        result = self.run_binary(
            "solve", str(system), "--solver", solver, "--out", str(out), *extra
        )
        return result, out if result.returncode == 0 else None

    def test_rust_unit_tests_pass(self) -> None:
        result = subprocess.run(
            [str(self.test_binary)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("test result: ok. 8 passed; 0 failed", result.stdout)

    def test_committed_montmul_fixture_is_byte_identical_and_equivalent(self) -> None:
        result, out = self.solve(MONTMUL_SYSTEM, solver="auto")
        self.assertEqual(result.returncode, 0, result.stderr)
        assert out is not None
        self.assertEqual(out.read_bytes(), MONTMUL_CERT.read_bytes())
        for solver in ("markowitz", "bareiss", "modular", "auto"):
            equiv = self.run_binary("equiv", str(MONTMUL_SYSTEM), "--solver", solver)
            self.assertEqual(equiv.returncode, 0, equiv.stderr)
            fields = parse_kv(equiv.stdout)
            self.assertEqual(fields["same_scale"], "true", solver)
            self.assertEqual(fields["same_coeffs"], "true", solver)
            self.assertEqual(fields["new_verified"], "true", solver)
            self.assertEqual(fields["legacy_verified"], "true", solver)
        native = self.run_native("verify", str(out))
        self.assertEqual(native.returncode, 0, native.stderr)
        self.assertIn("VERIFIED kind=scaled-linear-identity facts=124", native.stdout)

    def test_fold4_fixture_equivalent_and_native_verified(self) -> None:
        result, out = self.solve(FOLD4_SYSTEM, solver="auto")
        self.assertEqual(result.returncode, 0, result.stderr)
        assert out is not None
        summary = parse_kv(result.stderr)
        self.assertEqual(summary["solver"], "auto:markowitz")
        self.assertEqual(summary["blocks"], "1")
        self.assertEqual(summary["scale"], "1")
        for solver in ("markowitz", "bareiss", "modular", "auto"):
            equiv = self.run_binary("equiv", str(FOLD4_SYSTEM), "--solver", solver)
            self.assertEqual(equiv.returncode, 0, equiv.stderr)
            fields = parse_kv(equiv.stdout)
            self.assertEqual(fields["same_scale"], "true", solver)
            self.assertEqual(fields["same_coeffs"], "true", solver)
        native = self.run_native("verify", str(out))
        self.assertEqual(native.returncode, 0, native.stderr)
        self.assertIn("facts=11", native.stdout)
        verify = self.run_binary("verify", str(out), "--system", str(FOLD4_SYSTEM))
        self.assertEqual(verify.returncode, 0, verify.stderr)
        self.assertIn("residual_nonzero=0", verify.stdout)

    def test_small_rational_and_integer_systems(self) -> None:
        system_path = self.tmpdir / "small_rational.system"
        facts = [{"a": 2, "b": 3}, {"a": 1, "b": -1}]
        target = {"a": 7, "b": -1}
        write_int_system(system_path, facts, target)
        for solver in ("markowitz", "bareiss", "modular", "auto"):
            result, out = self.solve(system_path, solver=solver)
            self.assertEqual(result.returncode, 0, result.stderr)
            summary = parse_kv(result.stderr)
            self.assertEqual(summary["scale"], "5", solver)
            text = out.read_text(encoding="utf-8")
            self.assertIn("coeff=f0 6\n", text)
            self.assertIn("coeff=f1 23\n", text)
            native = self.run_native("verify", str(out))
            self.assertEqual(native.returncode, 0, native.stderr)
        # Integral certificate (D = 1).
        system_path = self.tmpdir / "small_integer.system"
        write_int_system(system_path, [{"a": 2, "b": 1}, {"a": 1, "b": 3}], {"a": 3, "b": 4})
        result, out = self.solve(system_path, solver="auto")
        self.assertEqual(result.returncode, 0, result.stderr)
        summary = parse_kv(result.stderr)
        self.assertEqual(summary["scale"], "1")
        self.assertIn("coeff=f0 1\n", out.read_text(encoding="utf-8"))
        self.assertIn("coeff=f1 1\n", out.read_text(encoding="utf-8"))

    def test_rational_input_system_certificate(self) -> None:
        system_path = self.tmpdir / "rational_input.system"
        facts = [
            {"a": Fraction(1, 2), "b": Fraction(1, 3)},
            {"a": Fraction(-1, 5), "b": Fraction(2, 7)},
        ]
        # target = 2*f0 + (-3)*f1
        target: dict[str, Fraction] = {}
        for coefficient, fact in zip((2, -3), facts):
            for atom, value in fact.items():
                target[atom] = target.get(atom, Fraction(0)) + coefficient * value
        write_rational_system(system_path, facts, target)
        for solver in ("markowitz", "bareiss", "modular", "auto"):
            result, out = self.solve(system_path, solver=solver)
            self.assertEqual(result.returncode, 0, result.stderr)
            summary = parse_kv(result.stderr)
            self.assertEqual(summary["scale"], "1", solver)
            self.assertEqual(summary["residual_rows"], "2", solver)
            native = self.run_native("verify", str(out))
            self.assertEqual(native.returncode, 0, native.stderr)

    def test_medium_and_large_sparse_systems_all_paths_agree(self) -> None:
        medium_path = self.tmpdir / "medium20.system"
        facts, target = generate_medium_sparse(20)
        write_int_system(medium_path, facts, target)
        certs = {}
        for solver in ("markowitz", "bareiss", "modular", "auto"):
            result, out = self.solve(medium_path, solver=solver)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(parse_kv(result.stderr)["residual_rows"], "20")
            certs[solver] = out.read_bytes()
            native = self.run_native("verify", str(out))
            self.assertEqual(native.returncode, 0, native.stderr)
        self.assertEqual(len(set(certs.values())), 1, "all exact paths emit identical certificate")
        large_path = self.tmpdir / "large120.system"
        facts, target = generate_large_sparse(120)
        write_int_system(large_path, facts, target)
        large_certs = {}
        for solver in ("markowitz", "bareiss", "modular", "auto"):
            result, out = self.solve(large_path, solver=solver)
            self.assertEqual(result.returncode, 0, result.stderr)
            summary = parse_kv(result.stderr)
            self.assertEqual(summary["residual_rows"], "120")
            if solver == "auto":
                self.assertTrue(summary["solver"].startswith("auto:"), summary)
            large_certs[solver] = out.read_bytes()
            native = self.run_native("verify", str(out))
            self.assertEqual(native.returncode, 0, native.stderr)
        self.assertEqual(len(set(large_certs.values())), 1)

    def test_block_decomposition_reports_two_blocks_and_exact_certificate(self) -> None:
        path = self.tmpdir / "blocks.system"
        facts = [
            {"a0": 2, "a1": 1},
            {"a0": 1, "a1": 3},
            {"b0": 2, "b1": 1},
            {"b0": 1, "b1": 3},
        ]
        target = {"a0": 4, "a1": 7, "b0": 8, "b1": 14}
        write_int_system(path, facts, target)
        result, out = self.solve(path, solver="auto")
        self.assertEqual(result.returncode, 0, result.stderr)
        summary = parse_kv(result.stderr)
        self.assertEqual(summary["blocks"], "2")
        self.assertEqual(summary["scale"], "1")
        native = self.run_native("verify", str(out))
        self.assertEqual(native.returncode, 0, native.stderr)

    def test_inconsistent_and_obstructed_systems_refused(self) -> None:
        path = self.tmpdir / "inconsistent.system"
        write_int_system(
            path,
            [{"x": 4}, {"y": 2}],
            {"x": 1, "z": 1},
        )
        for solver in ("markowitz", "bareiss", "modular", "auto"):
            result, _ = self.solve(path, solver=solver)
            self.assertEqual(result.returncode, 1, solver)
            self.assertIn("REFUSED inconsistent:", result.stderr, solver)
        # Real committed montmul fixture with the load-bearing net-top rows
        # dropped becomes obstructed/out of span.
        lines = MONTMUL_SYSTEM.read_text(encoding="utf-8").splitlines()
        facts = lines[4:]
        retained = []
        for line in facts:
            rest = line.split(" ", 1)[1]
            tokens = rest.split(" ")
            atoms = [token.split("=")[0] for token in tokens[1:]]
            if any(
                (atom.startswith("acarry_") or atom.startswith("borrow_"))
                and atom.endswith("_7")
                for atom in atoms
            ):
                continue
            retained.append(rest)
        atoms_union = set()
        target_line = lines[3]
        for token in target_line.split()[2:]:
            atoms_union.add(token.split("=")[0])
        for rest in retained:
            for token in rest.split(" ")[1:]:
                atoms_union.add(token.split("=")[0])
        dropped_path = self.tmpdir / "montmul_dropped_top.system"
        out_lines = [
            "tekmerion-sparse-system/v1",
            "claim=A-transpose-lambda-e",
            f"dims={len(retained)}x{len(atoms_union)}",
            target_line,
        ]
        for index, rest in enumerate(retained):
            out_lines.append(f"fact=f{index} " + rest)
        dropped_path.write_text("\n".join(out_lines) + "\n", encoding="utf-8")
        result, _ = self.solve(dropped_path, solver="auto")
        self.assertEqual(result.returncode, 1)
        self.assertIn("REFUSED inconsistent:", result.stderr)

    def test_nonintegral_refusal_when_integrality_required(self) -> None:
        path = self.tmpdir / "nonintegral.system"
        write_int_system(path, [{"a": 2}], {"a": 1})
        result, out = self.solve(path, solver="auto")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(parse_kv(result.stderr)["scale"], "2")
        refused, _ = self.solve(path, solver="auto", extra=("--require-integral",))
        self.assertEqual(refused.returncode, 1)
        self.assertIn("REFUSED nonintegral: solution denominator D=2", refused.stderr)
        # Integral solution accepted under --require-integral.
        path2 = self.tmpdir / "integral.system"
        write_int_system(path2, [{"a": 2, "b": 1}, {"a": 1, "b": 3}], {"a": 3, "b": 4})
        ok, _ = self.solve(path2, solver="auto", extra=("--require-integral",))
        self.assertEqual(ok.returncode, 0, ok.stderr)

    def test_exhausted_limits_are_refusals_not_acceptances(self) -> None:
        path = self.tmpdir / "elim_limit.system"
        write_int_system(path, [{"a": 2, "b": 1}, {"a": 1, "b": 3}], {"a": 3, "b": 4})
        result, _ = self.solve(path, solver="markowitz", extra=("--max-elim", "0"))
        self.assertEqual(result.returncode, 1)
        self.assertIn("REFUSED exhausted: stage=markowitz", result.stderr)
        result, _ = self.solve(path, solver="bareiss", extra=("--max-elim", "0"))
        self.assertEqual(result.returncode, 1)
        self.assertIn("REFUSED exhausted: stage=bareiss", result.stderr)

    def test_single_prime_modular_speculation_is_refused_as_exhausted(self) -> None:
        huge = "1" + "0" * 70
        path = self.tmpdir / "huge_coefficient.system"
        path.write_text(
            "tekmerion-sparse-system/v1\n"
            "claim=A-transpose-lambda-e\n"
            "dims=1x1\n"
            "target 0/1 a=1/1\n"
            f"fact=f0 0/1 a={huge}/1\n",
            encoding="utf-8",
        )
        result, _ = self.solve(path, solver="modular", extra=("--max-primes", "1"))
        self.assertEqual(result.returncode, 1)
        self.assertIn("REFUSED exhausted: stage=modular", result.stderr)
        # The exact rational paths still solve this rational system.
        result, out = self.solve(path, solver="auto")
        self.assertEqual(result.returncode, 0, result.stderr)
        native = self.run_native("verify", str(out))
        self.assertEqual(native.returncode, 0, native.stderr)

    def test_adversarial_corrupted_certificates_and_system_formats(self) -> None:
        path = self.tmpdir / "tamper_base.system"
        write_int_system(path, [{"a": 2, "b": 1}, {"a": 1, "b": 3}], {"a": 3, "b": 4})
        result, out = self.solve(path, solver="auto")
        self.assertEqual(result.returncode, 0, result.stderr)
        valid = out.read_text(encoding="utf-8")

        # Semantic corruption with a valid, resealed digest must still fail.
        for name, mutated in {
            "wrong coefficient": valid.replace("coeff=f0 1\n", "coeff=f0 2\n"),
            "wrong scale": valid.replace("scale=1\n", "scale=2\n"),
            "wrong target": valid.replace("a=3/1", "a=4/1"),
        }.items():
            with self.subTest(name=name):
                tampered_path = self.tmpdir / f"tamper_{name.replace(' ', '_')}.cert"
                tampered_path.write_text(reseal(mutated), encoding="utf-8")
                verify = self.run_binary("verify", str(tampered_path), "--system", str(path))
                self.assertEqual(verify.returncode, 1)
                self.assertIn("REFUSED verification_failed:", verify.stderr)

        # Format/digest attacks.
        digest_line = valid.splitlines()[-1]
        replacement = "1" if digest_line[-1] == "0" else "0"
        bad_digest = (
            valid[: -len(digest_line) - 1] + digest_line[:-1] + replacement + "\n"
        )
        format_cases = {
            "tampered digest": (bad_digest, "digest_mismatch"),
            "crlf": (valid.replace("\n", "\r\n"), "malformed"),
            "missing trailing newline": (valid[:-1], "malformed"),
            "wrong header": (valid.replace("tekmerion-native-arith-cert/v1", "tekmerion-native-arith-cert/v2", 1), "unsupported_header"),
            "wrong claim": (valid.replace("claim=scaled-linear-identity", "claim=other", 1), "unsupported_claim"),
            "blank line": (valid.replace("claim=scaled-linear-identity\n", "claim=scaled-linear-identity\n\n", 1), "malformed"),
            "dropped coeff line": (valid.replace("coeff=f1 1\n", "", 1), "dimension_mismatch"),
            "extra line": (valid.replace(digest_line, "extra=1\n" + digest_line, 1), "malformed"),
            "unreduced rational": (valid.replace("a=3/1", "a=6/2", 1), "malformed"),
            "zero term": (valid.replace("a=3/1", "a=0/1", 1), "malformed"),
            "unsorted atoms": (valid.replace("a=3/1 b=4/1", "b=4/1 a=3/1", 1), "malformed"),
            "leading-zero coefficient": (valid.replace("coeff=f0 1\n", "coeff=f0 01\n", 1), "malformed"),
            "negative-zero coefficient": (valid.replace("coeff=f0 1\n", "coeff=f0 -0\n", 1), "malformed"),
            "unknown coefficient": (valid.replace("coeff=f1 1\n", "coeff=f9 1\n", 1), "malformed"),
        }
        for name, (text, kind) in format_cases.items():
            with self.subTest(name=name):
                tampered_path = self.tmpdir / f"fmt_{name.replace(' ', '_')}.cert"
                tampered_path.write_text(text, encoding="utf-8")
                verify = self.run_binary("verify", str(tampered_path))
                self.assertEqual(verify.returncode, 1, name)
                self.assertIn(f"REFUSED {kind}:", verify.stderr, name)

        # Corrupted input system formats.
        valid_system = path.read_text(encoding="utf-8")
        system_cases = {
            "dims mismatch": (
                valid_system.replace("dims=2x2", "dims=3x2", 1),
                "dimension_mismatch",
            ),
            "system crlf": (valid_system.replace("\n", "\r\n"), "malformed"),
            "system wrong header": (
                valid_system.replace("tekmerion-sparse-system/v1", "tekmerion-sparse-system/v2", 1),
                "unsupported_header",
            ),
            "system wrong claim": (
                valid_system.replace("claim=A-transpose-lambda-e", "claim=other", 1),
                "unsupported_claim",
            ),
            "system gap in fact ids": (
                valid_system.replace("fact=f1 ", "fact=f2 ", 1),
                "malformed",
            ),
            "system double space": (
                valid_system.replace("target 0/1 ", "target 0/1  ", 1),
                "malformed",
            ),
            "system unreduced rational": (
                valid_system.replace("a=3/1", "a=6/2", 1),
                "malformed",
            ),
        }
        for name, (text, kind) in system_cases.items():
            with self.subTest(name=name):
                bad_path = self.tmpdir / f"badsys_{name.replace(' ', '_')}.system"
                bad_path.write_text(text, encoding="utf-8")
                result = self.run_binary("solve", str(bad_path))
                self.assertEqual(result.returncode, 1, name)
                self.assertIn(f"REFUSED {kind}:", result.stderr, name)

        # Missing files and malformed CLI.
        missing = self.run_binary("solve", "/nonexistent/sparse.system")
        self.assertEqual(missing.returncode, 2)
        self.assertIn("REFUSED io_error:", missing.stderr)
        bad_flag = self.run_binary("solve", str(path), "--solver", "bogus")
        self.assertEqual(bad_flag.returncode, 2)
        self.assertIn("REFUSED malformed:", bad_flag.stderr)
        # Certificate from one system cannot verify against another.
        other = self.tmpdir / "other.system"
        write_int_system(other, [{"a": 1}, {"b": 1}], {"a": 1, "b": 1})
        mismatch = self.run_binary("verify", str(out), "--system", str(other))
        self.assertEqual(mismatch.returncode, 1)
        self.assertIn("REFUSED verification_failed:", mismatch.stderr)


if __name__ == "__main__":
    unittest.main()
