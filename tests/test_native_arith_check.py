#!/usr/bin/env python3
"""Deterministic tests for the native exact linear-certificate checker (T11.116.8).

These tests compile the standalone Rust checker with `rustc` into a temporary
directory, run its built-in unit tests, and exercise the command-line checker on
the committed montmul width-4 certificate plus positive, negative and
adversarial variants.  They do not run HOL Light, do not read human proof files
and do not touch `src/**` (the checker includes `exact_int.rs` read-only at
compile time).
"""

from __future__ import annotations

import hashlib
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "native_arith_check.rs"
FIXTURE = REPO / "research" / "fixtures" / "native-arith" / "montmul_n4.cert"
DIGEST_PREFIX = "digest=sha256:"


def payload_and_digest(text: str) -> tuple[str, str]:
    lines = text.splitlines(keepends=True)
    assert lines and lines[-1].startswith(DIGEST_PREFIX), "digest line required"
    payload = "".join(lines[:-1])
    return payload, hashlib.sha256(payload.encode("utf-8")).hexdigest()


def seal_payload(payload: str) -> str:
    digest = hashlib.sha256(payload.encode("utf-8")).hexdigest()
    return f"{payload}{DIGEST_PREFIX}{digest}\n"


def reseal(text: str) -> str:
    """Replace the digest line with the recomputed digest of the payload."""
    payload, _ = payload_and_digest(text)
    return seal_payload(payload)


class NativeArithCheckTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        rustc = shutil.which("rustc")
        if rustc is None:
            raise unittest.SkipTest("rustc is not available")
        cls._tmp = tempfile.TemporaryDirectory(prefix="t1111168_")
        tmp = Path(cls._tmp.name)
        cls.binary = tmp / "native_arith_check"
        cls.test_binary = tmp / "native_arith_check_test"
        subprocess.run(
            [rustc, "--edition=2021", "-O", str(TOOL), "-o", str(cls.binary)],
            check=True,
            capture_output=True,
            text=True,
            timeout=180,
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
            timeout=180,
        )
        cls.fixture_text = FIXTURE.read_text(encoding="utf-8")

    @classmethod
    def tearDownClass(cls) -> None:
        cls._tmp.cleanup()

    def run_binary(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [str(self.binary), *args],
            capture_output=True,
            text=True,
            timeout=30,
        )

    def verify_text(self, text: str) -> subprocess.CompletedProcess[str]:
        with tempfile.NamedTemporaryFile(
            "w", suffix=".cert", delete=False, encoding="utf-8"
        ) as handle:
            handle.write(text)
            path = handle.name
        try:
            return self.run_binary("verify", path)
        finally:
            Path(path).unlink(missing_ok=True)

    def assert_refused(
        self, text: str, kind: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        result = self.verify_text(text)
        self.assertNotEqual(result.returncode, 0, f"unexpected accept: {result.stdout}")
        combined = result.stdout + result.stderr
        self.assertIn("REFUSED ", combined)
        if kind is not None:
            self.assertIn(f"REFUSED {kind}:", combined)
        return result

    def test_rust_unit_tests_pass(self) -> None:
        result = subprocess.run(
            [str(self.test_binary)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("test result: ok. 9 passed; 0 failed", result.stdout)

    def test_committed_montmul_fixture_verifies(self) -> None:
        payload, expected_digest = payload_and_digest(self.fixture_text)
        result = self.run_binary("verify", str(FIXTURE))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            result.stdout.strip(),
            "VERIFIED kind=scaled-linear-identity facts=124 nonzero_coeffs=116 "
            "atoms=224 scale=1 payload_bytes=21944 "
            f"digest={expected_digest}",
        )
        self.assertEqual(len(payload.encode("utf-8")), 21944)
        self.assertIn(f"digest=sha256:{expected_digest}\n", self.fixture_text)

    def test_canonicalize_roundtrip(self) -> None:
        result = self.run_binary("canonicalize", str(FIXTURE))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, self.fixture_text)
        tampered = reseal(
            self.fixture_text.replace("coeff=f0 1\n", "coeff=f0 2\n", 1)
        )
        with tempfile.NamedTemporaryFile(
            "w", suffix=".cert", delete=False, encoding="utf-8"
        ) as handle:
            handle.write(tampered)
            path = handle.name
        try:
            refused = self.run_binary("canonicalize", path)
            self.assertNotEqual(refused.returncode, 0)
            self.assertIn("REFUSED identity_mismatch:", refused.stderr)
        finally:
            Path(path).unlink(missing_ok=True)

    def test_wrong_coefficient_refused_after_digest_reseal(self) -> None:
        tampered = reseal(
            self.fixture_text.replace("coeff=f0 1\n", "coeff=f0 2\n", 1)
        )
        self.assert_refused(tampered, "identity_mismatch")

    def test_wrong_scale_refused_after_digest_reseal(self) -> None:
        tampered = reseal(
            self.fixture_text.replace("scale=1\n", "scale=2\n", 1)
        )
        self.assert_refused(tampered, "identity_mismatch")
        zero_scale = reseal(
            self.fixture_text.replace("scale=1\n", "scale=0\n", 1)
        )
        self.assert_refused(zero_scale, "malformed")

    def test_missing_fact_or_term_refused(self) -> None:
        # Drop a term from a fact without updating the coefficients or digest.
        lines = self.fixture_text.splitlines(keepends=True)
        self.assertTrue(lines[-1].startswith(DIGEST_PREFIX))
        lines.pop()
        for index, line in enumerate(lines):
            if line.startswith("fact=f2 "):
                fields = line.rstrip("\n").split(" ")
                self.assertGreater(len(fields), 2)
                lines[index] = " ".join(fields[:-1]) + "\n"
                break
        else:
            self.fail("fact=f2 not found")
        self.assert_refused(seal_payload("".join(lines)), "identity_mismatch")

        # Drop a coefficient line entirely (malformed: coefficient count differs).
        lines = self.fixture_text.splitlines(keepends=True)
        self.assertTrue(lines[-1].startswith(DIGEST_PREFIX))
        lines.pop()
        for index, line in enumerate(lines):
            if line.startswith("coeff=f2 "):
                del lines[index]
                break
        else:
            self.fail("coeff=f2 not found")
        self.assert_refused(seal_payload("".join(lines)), "malformed")

    def test_tampered_digest_and_body_refused(self) -> None:
        text = self.fixture_text
        digest_line = text.splitlines()[-1]
        replacement = "1" if digest_line[-1] == "0" else "0"
        tampered = (
            text[: -len(digest_line) - 1]
            + digest_line[:-1]
            + replacement
            + "\n"
        )
        self.assert_refused(tampered, "digest_mismatch")

        body_tampered = text.replace("t0_0=1/1", "t0_0=2/1", 1)
        self.assert_refused(body_tampered, "digest_mismatch")

    def test_malformed_and_adversarial_format_refused(self) -> None:
        text = self.fixture_text
        cases = {
            "wrong header": text.replace(
                "tekmerion-native-arith-cert/v1", "tekmerion-native-arith-cert/v2", 1
            ),
            "wrong claim": text.replace(
                "claim=scaled-linear-identity", "claim=other", 1
            ),
            "crlf": text.replace("\n", "\r\n"),
            "missing trailing newline": text[:-1],
            "blank line": text.replace(
                "claim=scaled-linear-identity\n",
                "claim=scaled-linear-identity\n\n",
                1,
            ),
            "extra trailing line": text + "extra=1\n",
            "uppercase digest": (
                text[: -65] + text[-65:-1].upper() + "\n"
                if text.endswith("\n")
                else text
            ),
            "unsorted atoms": text.replace(
                "acarry_0_7=", "zzz=", 1
            ),
            "non-sequential fact": text.replace("fact=f1 ", "fact=f2 ", 1),
            "coeff names unknown fact": text.replace("coeff=f1 ", "coeff=f9 ", 1),
            "leading-zero coefficient": text.replace(
                "coeff=f0 1\n", "coeff=f0 01\n", 1
            ),
            "negative zero coefficient": text.replace(
                "coeff=f0 1\n", "coeff=f0 -0\n", 1
            ),
            "plus coefficient": text.replace("coeff=f0 1\n", "coeff=f0 +1\n", 1),
            "unreduced rational": text.replace("t0_0=1/1", "t0_0=2/2", 1),
            "zero term": text.replace("t0_0=1/1", "t0_0=0/1", 1),
            "double space": text.replace("target 0/1 ", "target 0/1  ", 1),
            "tab": text.replace("target 0/1 ", "target\t0/1 ", 1),
        }
        for name, tampered in cases.items():
            with self.subTest(name=name):
                result = self.assert_refused(tampered)
                self.assertIn("REFUSED ", result.stdout + result.stderr)

    def test_no_identity_bypass_with_valid_digest(self) -> None:
        # Every adversarial seal below has a matching SHA-256 digest, so only
        # exact semantic replay or strict format validation can refuse it.
        text = self.fixture_text
        mutated = [
            text.replace("target 0/1 ", "target 1/1 ", 1),
            text.replace("coeff=f3 ", "coeff=f3 1", 1),
            text.replace("fact=f0 0/1 t0_0=1/1", "fact=f0 0/1 t0_0=2/1", 1),
        ]
        for case in mutated:
            with self.subTest(case=case[:40]):
                sealed = reseal(case)
                result = self.assert_refused(sealed)
                self.assertTrue(
                    "identity_mismatch:" in result.stderr
                    or "malformed:" in result.stderr
                    or "non_canonical:" in result.stderr,
                    result.stderr,
                )

        # A syntactically valid certificate with a false identity must fail
        # only because of the semantic check, not because of parsing/digest.
        false_identity = seal_payload(
            "tekmerion-native-arith-cert/v1\n"
            "claim=scaled-linear-identity\n"
            "scale=1\n"
            "target 0/1 x=2/1\n"
            "fact=f0 0/1 x=1/1\n"
            "coeff=f0 1\n"
        )
        result = self.assert_refused(false_identity, "identity_mismatch")
        self.assertIn("term x: lhs=2/1 rhs=1/1", result.stderr)

    def test_missing_file_refused(self) -> None:
        result = self.run_binary("verify", "/nonexistent/native-arith.cert")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("REFUSED io_error:", result.stderr)


if __name__ == "__main__":
    unittest.main()
