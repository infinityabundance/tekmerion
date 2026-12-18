#!/usr/bin/env python3
"""Tests for tools/modular_arith.py (T11.116.24 / XCII.745).

Standard library only.  No network, cargo, HOL, kernel, emitter or human-proof
file is opened.  Reference checks use Python exact integers, `%`, `divmod`,
`pow(a, -1, p)` and `fractions.Fraction` independently of the tool's own
certificate verifier.

Run:
    python3 -m unittest tests.test_modular_arith -v
"""

from __future__ import annotations

import copy
import hashlib
import importlib.util
import json
import math
import subprocess
import sys
import tempfile
import unittest
from fractions import Fraction
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "modular_arith.py"
FIXTURE = REPO / "research/fixtures/modular-arithmetic/cases.json"
RESULTS = REPO / "research/receipts/xcii745-modular-arithmetic-results.json"


def load_tool():
    spec = importlib.util.spec_from_file_location("modular_arith_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    sys.modules["modular_arith_tool"] = module
    spec.loader.exec_module(module)
    return module


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def naf_independent(n: int) -> list[tuple[int, int]]:
    terms: list[tuple[int, int]] = []
    i = 0
    while n:
        if n & 1:
            z = 2 - (n & 3)
            terms.append((z, i))
            n -= z
        n >>= 1
        i += 1
    return terms


def fold_bound_independent(width: int, k: int, c: int, p: int) -> tuple[int, int]:
    limit = 1 << k
    b = (1 << width) - 1
    folds = 0
    while b >= limit:
        hi = b >> k
        lo = b & (limit - 1)
        nxt = lo + hi * c
        assert nxt < b
        b = nxt
        folds += 1
    return folds, b


def fib_bound_independent(p: int) -> tuple[int, int, int]:
    fibs = [1, 1]
    while True:
        nxt = fibs[-1] + fibs[-2]
        if nxt <= p:
            fibs.append(nxt)
        else:
            break
    k = len(fibs)
    return k - 2, fibs[k - 1], fibs[-1] + fibs[-2]


def mat_mul_2x2(a, b):
    return [
        [a[0][0] * b[0][0] + a[0][1] * b[1][0], a[0][0] * b[0][1] + a[0][1] * b[1][1]],
        [a[1][0] * b[0][0] + a[1][1] * b[1][0], a[1][0] * b[0][1] + a[1][1] * b[1][1]],
    ]


def resign(entry: dict) -> dict:
    entry = copy.deepcopy(entry)
    entry.pop("digest", None)
    payload = json.dumps(entry, sort_keys=True, separators=(",", ":"), ensure_ascii=True)
    entry["digest"] = "sha256:" + hashlib.sha256(payload.encode("utf-8")).hexdigest()
    return entry


class ModularArithmeticTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tool = load_tool()
        cls.fixture_doc = json.loads(FIXTURE.read_text(encoding="utf-8"))
        cls.moduli = {k: int(v) for k, v in cls.fixture_doc["moduli"].items()}
        cls.report = cls.tool.build_report(REPO)
        cls.by_id = {e["id"]: e for e in cls.report["cases"]}

    # ------------------------------------------------------------------
    # Fixture/report/CLI
    # ------------------------------------------------------------------

    def test_report_check_summary_and_cli(self) -> None:
        self.tool.verify_report(self.report, REPO)
        self.assertEqual(self.report["schema"], self.tool.SCHEMA_REPORT)
        s = self.report["summary"]
        self.assertEqual(s["cases"], 90)
        self.assertEqual(s["ok"], 74)
        self.assertEqual(s["refused"], 16)
        self.assertEqual(s["ops"], {
            "bezout_extended": 2,
            "identify_modulus": 6,
            "invert_binary_gcd": 12,
            "invert_extended_euclid": 14,
            "reduce_barrett": 14,
            "reduce_generic": 5,
            "reduce_generic_binary": 4,
            "reduce_montgomery": 10,
            "reduce_pseudo_mersenne": 11,
            "reduce_solinas": 7,
            "reduce_wide_barrett": 5,
        })
        self.assertEqual(self.report["fixture"]["sha256"], sha256_file(FIXTURE))
        self.assertEqual(
            RESULTS.read_text(encoding="utf-8"),
            self.tool.canonical_pretty(self.report),
        )
        checked = subprocess.run(
            [sys.executable, str(TOOL), "--check"],
            capture_output=True, text=True, cwd=str(REPO),
        )
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("modular_arith: OK", checked.stdout)
        verified = subprocess.run(
            [sys.executable, str(TOOL), "verify", str(RESULTS)],
            capture_output=True, text=True, cwd=str(REPO),
        )
        self.assertEqual(verified.returncode, 0, verified.stdout + verified.stderr)
        self.assertIn("modular_arith: verified", verified.stdout)

    def test_run_and_identify_cli(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            out = Path(td) / "report.json"
            result = subprocess.run(
                [sys.executable, str(TOOL), "run",
                 "research/fixtures/modular-arithmetic/cases.json", "--out", str(out)],
                capture_output=True, text=True, cwd=str(REPO),
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            doc = json.loads(out.read_text(encoding="utf-8"))
            self.tool.verify_report(doc, REPO)
            verified = subprocess.run(
                [sys.executable, str(TOOL), "verify", str(out)],
                capture_output=True, text=True, cwd=str(REPO),
            )
            self.assertEqual(verified.returncode, 0, verified.stdout + verified.stderr)
        ident = subprocess.run(
            [sys.executable, str(TOOL), "identify", "17", "--base", "8", "--radix-bits", "8"],
            capture_output=True, text=True, cwd=str(REPO),
        )
        self.assertEqual(ident.returncode, 0, ident.stdout + ident.stderr)
        cert = json.loads(ident.stdout)
        self.assertTrue(cert["classes"]["barrett"]["supported"])
        self.assertEqual(cert["classes"]["barrett"]["n"], 2)
        self.assertTrue(cert["classes"]["solinas"]["supported"])

    # ------------------------------------------------------------------
    # Pseudo-Mersenne and Solinas
    # ------------------------------------------------------------------

    def _assert_pseudo_cert(self, cert: dict, p: int, x: int) -> None:
        ident = cert["identity"]
        k = ident["k"]
        d = int(ident["d"])
        self.assertEqual(int(ident["p"]), p)
        self.assertEqual(int(ident["two_k"]), 1 << k)
        self.assertEqual(p, (1 << k) - d)
        self.assertEqual(k, p.bit_length())
        self.assertTrue(0 < d < p)
        self.assertNotEqual(p & (p - 1), 0)
        self.assertEqual(int(cert["input"]["x"]), x)
        cur = x
        qsum = 0
        for i, fold in enumerate(cert["folds"]):
            hi, lo = divmod(cur, 1 << k)
            self.assertEqual(fold["i"], i + 1)
            self.assertEqual(int(fold["hi"]), hi)
            self.assertEqual(int(fold["lo"]), lo)
            folded = lo + hi * d
            self.assertEqual(int(fold["folded"]), folded)
            self.assertEqual(cur, hi * p + folded)
            self.assertLess(folded, cur)
            qsum += hi
            cur = folded
        self.assertLess(cur, 1 << k)
        self.assertEqual(cert["fold_count"], len(cert["folds"]))
        final = cert["final"]
        cond = final["conditional_subtractions"]
        self.assertEqual(cond, 1 if cur >= p else 0)
        self.assertLessEqual(cond, 1)
        rem = cur - cond * p
        self.assertEqual(int(final["pre_conditional"]), cur)
        self.assertEqual(int(final["remainder"]), rem)
        self.assertEqual(rem, x % p)
        self.assertEqual(int(final["quotient"]), x // p)
        self.assertEqual(x, (qsum + cond) * p + rem)
        width = cert["input"]["width"]
        fb, ba = fold_bound_independent(width, k, d, p)
        self.assertEqual(cert["bound"]["fold_bound"], fb)
        self.assertEqual(int(cert["bound"]["bound_after_folds"]), ba)
        self.assertLessEqual(len(cert["folds"]), fb)
        self.assertLess(ba, 2 * p)

    def _assert_solinas_cert(self, cert: dict, p: int, x: int) -> None:
        ident = cert["identity"]
        k = ident["k"]
        c = int(ident["C"])
        terms = [(t["coefficient"], t["shift"]) for t in ident["terms"]]
        self.assertEqual(int(ident["p"]), p)
        self.assertEqual(p, (1 << k) - c)
        self.assertTrue(0 < c < p)
        self.assertEqual(k, p.bit_length())
        self.assertEqual(terms, naf_independent(c))
        self.assertEqual(sum(coeff * (1 << shift) for coeff, shift in terms), c)
        self.assertTrue(all(terms[i + 1][1] - terms[i][1] >= 2 for i in range(len(terms) - 1)))
        self.assertLessEqual(len(terms), ident["max_terms"])
        cur = x
        qsum = 0
        for i, fold in enumerate(cert["folds"]):
            hi, lo = divmod(cur, 1 << k)
            self.assertEqual(int(fold["hi"]), hi)
            self.assertEqual(int(fold["lo"]), lo)
            contribs = [int(v) for v in fold["term_contributions"]]
            self.assertEqual(contribs, [coeff * (hi << shift) for coeff, shift in terms])
            self.assertEqual(sum(contribs), hi * c)
            folded = lo + hi * c
            self.assertEqual(int(fold["folded"]), folded)
            self.assertEqual(cur, hi * p + folded)
            qsum += hi
            cur = folded
        self.assertEqual(cert["fold_count"], len(cert["folds"]))
        self.assertLess(cur, 1 << k)
        final = cert["final"]
        cond = final["conditional_subtractions"]
        self.assertEqual(cond, 1 if cur >= p else 0)
        self.assertLessEqual(cond, 1)
        rem = cur - cond * p
        self.assertEqual(int(final["remainder"]), rem)
        self.assertEqual(rem, x % p)
        self.assertEqual(int(final["quotient"]), x // p)
        self.assertEqual(x, (qsum + cond) * p + rem)
        width = cert["input"]["width"]
        fb, ba = fold_bound_independent(width, k, c, p)
        self.assertEqual(cert["bound"]["fold_bound"], fb)
        self.assertEqual(int(cert["bound"]["bound_after_folds"]), ba)
        self.assertLessEqual(len(cert["folds"]), fb)

    def test_pseudo_mersenne_boundaries_and_synthetic_moduli(self) -> None:
        p = self.moduli["pm127"]
        k, d = 127, 13
        self.assertEqual(p, (1 << k) - d)
        for entry in self.report["cases"]:
            if entry["status"] == "ok" and entry["certificate"]["kind"] == "pseudo_mersenne_reduction":
                self._assert_pseudo_cert(entry["certificate"], p, int(entry["request"]["input"]))
        values = [0, 1, p - 1, p, p + 1, (1 << k) - 1, 1 << k, (1 << k) + d,
                  (1 << k) * 3 + 7, (p - 1) * 12345 + p - 1, (1 << 600) - 1]
        for x in values:
            width = max(1, x.bit_length())
            cert = self.tool.reduce_pseudo_mersenne(x, p, width)
            self._assert_pseudo_cert(cert, p, x)
            self.tool.verify_certificate(
                self.tool.decode_request({
                    "op": "reduce_pseudo_mersenne", "modulus": str(p),
                    "input": str(x), "width": width,
                }),
                cert,
            )
        # Fresh synthetic pseudo-Mersenne moduli not present in the fixture.
        for kk, dd in ((41, 5), (61, 17), (89, 3), (107, 41)):
            pp = (1 << kk) - dd
            for x in (pp * 33 + pp - 1, (1 << (2 * kk)) - 1, pp, 1):
                cert = self.tool.reduce_pseudo_mersenne(x, pp)
                self._assert_pseudo_cert(cert, pp, x)
                self.tool.verify_certificate(
                    self.tool.decode_request({
                        "op": "reduce_pseudo_mersenne", "modulus": str(pp), "input": str(x),
                    }),
                    cert,
                )
        # Refusals: power of two, too small, dense offset.
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.reduce_pseudo_mersenne(1, 1 << 20)
        self.assertEqual(cm.exception.code, "PowerOfTwoModulus")
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.reduce_pseudo_mersenne(1, 2)
        self.assertEqual(cm.exception.code, "ModulusTooSmall")
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.reduce_pseudo_mersenne(1, self.moduli["bar192"])
        self.assertEqual(cm.exception.code, "NotPseudoMersenne")

    def test_solinas_sparse_decomposition_and_refusals(self) -> None:
        p = self.moduli["sol127"]
        self.assertEqual((1 << p.bit_length()) - p, (1 << 64) - 1)
        for entry in self.report["cases"]:
            if entry["status"] == "ok" and entry["certificate"]["kind"] == "solinas_reduction":
                self._assert_solinas_cert(entry["certificate"], p, int(entry["request"]["input"]))
        for x in (0, p - 1, p, (1 << 127) + ((1 << 64) - 1),
                  (1 << 700) - 1, (p - 1) * 99 + 7):
            cert = self.tool.reduce_solinas(x, p)
            self._assert_solinas_cert(cert, p, x)
        # Fresh sparse synthetic moduli.
        for kk, cc in ((96, (1 << 32) - (1 << 16) + 1), (100, (1 << 40) + (1 << 20) + 1)):
            pp = (1 << kk) - cc
            for x in (pp * 17 + pp - 1, (1 << (2 * kk)) - 1, 1 << kk):
                cert = self.tool.reduce_solinas(x, pp)
                self._assert_solinas_cert(cert, pp, x)
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.reduce_solinas(1, p, max_terms=1)
        self.assertEqual(cm.exception.code, "SolinasTooDense")
        # The dense 192-bit modulus is refused at the default 8-term bound but
        # still usable with an explicit wider sparse-term allowance.
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.reduce_solinas(1, self.moduli["bar192"])
        self.assertEqual(cm.exception.code, "SolinasTooDense")
        dense = self.tool.solinas_candidate(self.moduli["bar192"], 64)
        self.assertTrue(dense["supported"])
        cert = self.tool.reduce_solinas(self.moduli["bar192"] * 7 + 5,
                                        self.moduli["bar192"], max_terms=64)
        self._assert_solinas_cert(cert, self.moduli["bar192"], self.moduli["bar192"] * 7 + 5)

    # ------------------------------------------------------------------
    # Barrett and wide multi-stage composition
    # ------------------------------------------------------------------

    def _assert_barrett_cert(self, cert: dict, p: int, base: int, n: int, x: int) -> None:
        bnm1 = base ** (n - 1)
        b2n = base ** (2 * n)
        bnp1 = base ** (n + 1)
        mu = b2n // p
        rem_mu = b2n - mu * p
        self.assertTrue(0 <= rem_mu < p)
        self.assertEqual(int(cert["identity"]["mu"]), mu)
        self.assertEqual(int(cert["identity"]["rem_mu"]), rem_mu)
        self.assertEqual(cert["identity"]["n"], n)
        derivation = cert["bound_derivation"]
        self.assertEqual(derivation["mu"], str(mu))
        self.assertEqual(derivation["rem_mu"], str(rem_mu))
        xmax = b2n - 1
        mu_min = Fraction(b2n - (p - 1), p)

        def lower_diff(xx: int) -> Fraction:
            return (Fraction(xx - (bnm1 - 1), bnm1) * mu_min / Fraction(bnp1)
                    - (Fraction(xx, p) - 2))

        self.assertEqual(Fraction(derivation["error_lower_endpoint_0"]), lower_diff(0))
        self.assertEqual(Fraction(derivation["error_lower_endpoint_xmax"]), lower_diff(xmax))
        self.assertGreaterEqual(lower_diff(0), 0)
        self.assertGreaterEqual(lower_diff(xmax), 0)
        self.assertEqual(derivation["error_lower"], 0)
        self.assertEqual(derivation["error_upper"], 2)
        x1, x0 = divmod(x, bnm1)
        q_hat = (x1 * mu) // bnp1
        q = x // p
        error = q - q_hat
        self.assertTrue(0 <= error <= 2)
        self.assertLess(x1, bnp1)
        r0 = x - q_hat * p
        self.assertTrue(0 <= r0 < 3 * p)
        cond = r0 // p
        self.assertEqual(cond, error)
        self.assertLessEqual(cond, 2)
        rem = r0 - cond * p
        self.assertEqual(rem, x % p)
        self.assertEqual(x, q * p + rem)
        approx = cert["approx"]
        self.assertEqual(int(approx["x1"]), x1)
        self.assertEqual(int(approx["x0"]), x0)
        self.assertEqual(int(approx["q_hat"]), q_hat)
        self.assertEqual(int(approx["true_quotient"]), q)
        self.assertEqual(approx["quotient_error"], error)
        red = cert["reduction"]
        self.assertEqual(int(red["r0"]), r0)
        self.assertEqual(red["conditional_subtractions"], cond)
        self.assertEqual(int(red["final_remainder"]), rem)
        self.assertEqual(int(red["quotient"]), q)

    def test_barrett_quotient_bound_and_refusals(self) -> None:
        p17 = 17
        b, n, x = 8, 2, 2703
        cert = self.tool.reduce_barrett(x, p17, b, n)
        self._assert_barrett_cert(cert, p17, b, n, x)
        self.assertEqual(cert["approx"]["quotient_error"], 2)
        self.assertEqual(cert["reduction"]["conditional_subtractions"], 2)
        self.assertEqual(int(cert["reduction"]["r0"]), 2 * p17)
        self.assertEqual(cert["reduction"]["final_remainder"], "0")
        for entry in self.report["cases"]:
            if entry["status"] == "ok" and entry["certificate"]["kind"] == "barrett_reduction":
                req = entry["request"]
                self._assert_barrett_cert(
                    entry["certificate"], int(req["modulus"]), req["base"],
                    req.get("n", self.tool.barrett_digit_count(int(req["modulus"]), req["base"])),
                    int(req["input"]),
                )
        # Fresh synthetic bases/moduli and boundary inputs.
        cases = [(13, 3, 2), (17, 8, 2), (257, 4, 4), (65537, 2, 17)]
        for pp, bb, nn in cases:
            mu = (bb ** (2 * nn)) // pp
            _ = mu
            if not (bb ** (nn - 1) <= pp < bb**nn):
                nn = self.tool.barrett_digit_count(pp, bb)
            b2n = bb ** (2 * nn)
            for xx in (0, 1, pp - 1, pp, 2 * pp - 1, 3 * pp - 1, b2n - 1,
                       (b2n // 2) + 7):
                if xx >= b2n:
                    continue
                cert = self.tool.reduce_barrett(xx, pp, bb, nn)
                self._assert_barrett_cert(cert, pp, bb, nn, xx)
        # Deterministic pseudo-random small Barrett sweep.
        state = 0x12345678
        for _ in range(120):
            state = (1103515245 * state + 12345) & 0x7FFFFFFF
            bb = [2, 4, 8, 16, 256][state % 5]
            nn = 2
            span = bb * bb - bb - 2
            if span <= 0:
                continue
            pp = (bb + 1) + ((state >> 7) % span)
            pp |= 1
            if not (bb ** (nn - 1) <= pp < bb**nn):
                continue
            b2n = bb ** (2 * nn)
            xx = ((state * 7919) ^ (state >> 3)) % b2n
            cert = self.tool.reduce_barrett(xx, pp, bb, nn)
            self._assert_barrett_cert(cert, pp, bb, nn, xx)
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.reduce_barrett(1 << 384, self.moduli["bar192"], 1 << 64, 3)
        self.assertEqual(cm.exception.code, "BarrettInputOutOfRange")
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.reduce_barrett(1, self.moduli["bar192"], 1 << 64, 2)
        self.assertEqual(cm.exception.code, "BarrettRadixMismatch")
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.execute_request({"op": "reduce_barrett", "modulus": "17",
                                       "input": "1", "base": 1})
        self.assertEqual(cm.exception.code, "InvalidBase")

    def test_wide_barrett_composition(self) -> None:
        p = self.moduli["bar192"]
        base = 1 << 64
        n = 3
        chunk_base = base**n
        for entry in self.report["cases"]:
            if entry["status"] == "ok" and entry["certificate"]["kind"] == "wide_barrett_reduction":
                cert = entry["certificate"]
                req = entry["request"]
                pp = int(req["modulus"])
                bb = req["base"]
                nn = req["n"]
                xx = int(req["input"])
                cb = bb**nn
                chunks = [xx] if xx == 0 else []
                if xx != 0:
                    temp = xx
                    while temp:
                        temp, ch = divmod(temp, cb)
                        chunks.append(ch)
                    chunks.reverse()
                self.assertEqual(len(cert["stages"]), len(chunks))
                acc = 0
                Qt = 0
                for idx, stage in enumerate(cert["stages"]):
                    self.assertEqual(int(stage["chunk"]), chunks[idx])
                    self.assertEqual(int(stage["acc_before"]), acc)
                    t = acc * cb + chunks[idx]
                    self.assertEqual(int(stage["t"]), t)
                    self._assert_barrett_cert(stage["barrett"], pp, bb, nn, t)
                    acc = int(stage["barrett"]["reduction"]["final_remainder"])
                    Qt = Qt * cb + int(stage["barrett"]["reduction"]["quotient"])
                self.assertEqual(int(cert["composition"]["quotient"]), Qt)
                self.assertEqual(int(cert["composition"]["final_remainder"]), acc)
                self.assertEqual(acc, xx % pp)
                self.assertEqual(xx, Qt * pp + acc)
        # Synthetic wide inputs of 3, 5 and 7 chunks.
        for nchunks in (3, 5, 7):
            x = 0
            for i in range(nchunks):
                x = x * chunk_base + ((i + 1) * 9876543210123456789 + 17) % chunk_base
            cert = self.tool.reduce_wide_barrett(x, p, base, n)
            self.assertEqual(len(cert["stages"]), nchunks)
            self.assertEqual(int(cert["composition"]["final_remainder"]), x % p)
            self.assertEqual(
                x,
                int(cert["composition"]["quotient"]) * p
                + int(cert["composition"]["final_remainder"]),
            )
            self.tool.verify_certificate(
                self.tool.decode_request({
                    "op": "reduce_wide_barrett", "modulus": str(p), "input": str(x),
                    "base": base, "n": n,
                }),
                cert,
            )

    # ------------------------------------------------------------------
    # Montgomery
    # ------------------------------------------------------------------

    def _assert_montgomery_cert(self, cert: dict, p: int, w: int, T: int) -> None:
        r = 1 << w
        p_inv = pow(p, -1, r)
        p_prime = (-p_inv) % r
        k = (p * p_prime + 1) // r
        self.assertEqual(int(cert["identity"]["R"]), r)
        self.assertEqual(int(cert["identity"]["p_inv"]), p_inv)
        self.assertEqual(int(cert["identity"]["p_prime"]), p_prime)
        self.assertEqual(int(cert["identity"]["k"]), k)
        self.assertEqual((p * p_inv) % r, 1)
        self.assertEqual((p * p_prime) % r, r - 1)
        self.assertEqual(p * p_prime + 1, k * r)
        self.assertEqual(int(cert["input"]["T"]), T)
        self.assertTrue(0 <= T < p * r)
        t_mod = T % r
        m = (t_mod * p_prime) % r
        total = T + m * p
        self.assertEqual(total % r, 0)
        U = total // r
        self.assertTrue(0 <= m < r)
        self.assertTrue(0 <= U < 2 * p)
        cond = 1 if U >= p else 0
        result = U - cond * p
        expected = (T * pow(r, -1, p)) % p
        self.assertEqual(result, expected)
        red = cert["reduction"]
        self.assertEqual(int(red["T_mod_R"]), t_mod)
        self.assertEqual(int(red["m"]), m)
        self.assertEqual(int(red["T_plus_m_p"]), total)
        self.assertEqual(int(red["U"]), U)
        self.assertEqual(red["conditional_subtractions"], cond)
        self.assertEqual(int(red["final_remainder"]), result)

    def test_montgomery_boundaries_and_generated_moduli(self) -> None:
        p = self.moduli["bar192"]
        w = 192
        for entry in self.report["cases"]:
            if entry["status"] == "ok" and entry["certificate"]["kind"] == "montgomery_reduction":
                req = entry["request"]
                self._assert_montgomery_cert(
                    entry["certificate"], int(req["modulus"]), req["radix_bits"],
                    int(req["input"]),
                )
        cert = self.by_id["mont_p"]["certificate"]
        self.assertEqual(int(cert["reduction"]["m"]), (1 << 192) - 1)
        self.assertEqual(cert["reduction"]["conditional_subtractions"], 1)
        self.assertEqual(cert["reduction"]["final_remainder"], "0")
        cert_r = self.by_id["mont_r"]["certificate"]
        self.assertEqual(cert_r["reduction"]["m"], "0")
        self.assertEqual(cert_r["reduction"]["U"], "1")
        # Deterministic synthetic odd moduli and radices.
        state = 0x9E3779B9
        for idx in range(12):
            state = (1103515245 * state + 12345) & 0xFFFFFFFF
            bits = [8, 16, 32, 64, 128][idx % 5]
            pp = ((1 << (bits - 1)) | (state << 1) | 1) % (1 << bits)
            pp |= (1 << (bits - 1)) | 1
            ww = [8, 16, 32, 64, 128][(idx + 2) % 5]
            rr = 1 << ww
            for T in (0, 1, rr, pp - 1, pp, pp * rr - 1,
                      ((state * 1234567) % (pp * rr)) if pp * rr > 0 else 0):
                if not (0 <= T < pp * rr):
                    continue
                cert = self.tool.reduce_montgomery(T, pp, ww)
                self._assert_montgomery_cert(cert, pp, ww, T)
        # Refusals.
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.execute_request({"op": "reduce_montgomery", "modulus": str(2 * p),
                                       "input": "1", "radix_bits": 8})
        self.assertEqual(cm.exception.code, "ModulusNotOdd")
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.reduce_montgomery(p * (1 << 192), p, 192)
        self.assertEqual(cm.exception.code, "MontgomeryInputOutOfRange")
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.execute_request({"op": "reduce_montgomery", "modulus": "17",
                                       "input": "1", "radix_bits": 0})
        self.assertEqual(cm.exception.code, "InputOutOfRange")

    # ------------------------------------------------------------------
    # Generic variable modulus and binary long division
    # ------------------------------------------------------------------

    def test_generic_and_binary_division(self) -> None:
        for entry in self.report["cases"]:
            if entry["status"] != "ok":
                continue
            kind = entry["certificate"]["kind"]
            if kind not in ("generic_division_reduction", "generic_binary_reduction"):
                continue
            req = entry["request"]
            pp = int(req["modulus"])
            xx = int(req["input"])
            cert = entry["certificate"]
            self.assertEqual(int(cert["reduction"]["remainder"]), xx % pp)
            self.assertEqual(int(cert["reduction"]["quotient"]), xx // pp)
            self.assertEqual(
                xx,
                int(cert["reduction"]["quotient"]) * pp
                + int(cert["reduction"]["remainder"]),
            )
            if kind == "generic_binary_reduction":
                bound = cert["bound"]
                if pp == 1:
                    self.assertEqual(bound["iterations"], 0)
                    self.assertEqual(bound["fixed_iteration_bound"], xx.bit_length())
                else:
                    self.assertEqual(bound["iterations"], xx.bit_length())
                    self.assertEqual(bound["fixed_iteration_bound"], xx.bit_length())
                    # Independent replay of subtraction count.
                    rem = 0
                    subs = 0
                    for bit_index in range(xx.bit_length() - 1, -1, -1):
                        rem = (rem << 1) | ((xx >> bit_index) & 1)
                        if rem >= pp:
                            rem -= pp
                            subs += 1
                    self.assertEqual(bound["subtractions"], subs)
                    self.assertEqual(rem, xx % pp)
                self.assertLessEqual(bound["iterations"], bound["fixed_iteration_bound"])
        moduli = [1, 2, 3, 4, 15, 16, 17, 1000003, self.moduli["even_mod"],
                  self.moduli["bar192"], self.moduli["pm127"]]
        for pp in moduli:
            for xx in (0, 1, pp - 1, pp, pp + 1, (1 << 129) + 17, (1 << 321) - 1):
                if xx < 0:
                    continue
                gcert = self.tool.reduce_generic(xx, pp)
                self.assertEqual(int(gcert["reduction"]["remainder"]), xx % pp)
                self.assertEqual(int(gcert["reduction"]["quotient"]), xx // pp)
                bcert = self.tool.reduce_generic_binary(xx, pp)
                self.assertEqual(int(bcert["reduction"]["remainder"]), xx % pp)
                self.assertEqual(int(bcert["reduction"]["quotient"]), xx // pp)
                self.tool.verify_certificate(
                    self.tool.decode_request({
                        "op": "reduce_generic_binary", "modulus": str(pp), "input": str(xx),
                    }),
                    bcert,
                )
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.execute_request({"op": "reduce_generic", "modulus": "0", "input": "1"})
        self.assertEqual(cm.exception.code, "ZeroModulus")
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.execute_request({"op": "reduce_generic", "modulus": "17", "input": -1})
        self.assertEqual(cm.exception.code, "NegativeInput")
        with self.assertRaises(self.tool.Refusal) as cm:
            self.tool.execute_request({
                "op": "reduce_generic", "modulus": 1 << 70000, "input": "1"
            })
        self.assertEqual(cm.exception.code, "InputTooLarge")

    # ------------------------------------------------------------------
    # Extended Euclid and binary GCD / iterative inversion
    # ------------------------------------------------------------------

    def _assert_euclid_cert(self, cert: dict, p: int, a: int, mode: str) -> None:
        self.assertEqual(cert["mode"], mode)
        r0, r1 = p, a
        cp0, ca0 = 1, 0
        cp1, ca1 = 0, 1
        matrix = [[1, 0], [0, 1]]
        for idx, step in enumerate(cert["steps"]):
            self.assertEqual(step["i"], idx + 1)
            self.assertEqual(int(step["r0"]), r0)
            self.assertEqual(int(step["r1"]), r1)
            self.assertEqual(int(step["cp0"]), cp0)
            self.assertEqual(int(step["ca0"]), ca0)
            self.assertEqual(int(step["cp1"]), cp1)
            self.assertEqual(int(step["ca1"]), ca1)
            q = r0 // r1
            self.assertGreater(r1, 0)
            self.assertEqual(int(step["q"]), q)
            r2 = r0 - q * r1
            self.assertEqual(int(step["r2"]), r2)
            self.assertTrue(0 <= r2 < r1)
            self.assertEqual(cp0 * p + ca0 * a, r0)
            self.assertEqual(cp1 * p + ca1 * a, r1)
            cp2 = cp0 - q * cp1
            ca2 = ca0 - q * ca1
            self.assertEqual(cp2 * p + ca2 * a, r2)
            matrix = mat_mul_2x2([[0, 1], [1, -q]], matrix)
            r0, r1 = r1, r2
            cp0, ca0, cp1, ca1 = cp1, ca1, cp2, ca2
        self.assertEqual(cert["step_count"], len(cert["steps"]))
        self.assertEqual(r1, 0)
        g = r0
        self.assertEqual(g, math.gcd(p, a))
        self.assertEqual(cp0 * p + ca0 * a, g)
        self.assertEqual(int(cert["result"]["gcd"]), g)
        self.assertEqual(int(cert["result"]["bezout_cp"]), cp0)
        self.assertEqual(int(cert["result"]["bezout_ca"]), ca0)
        M = [[int(cert["matrix_summary"]["M"][i][j]) for j in range(2)] for i in range(2)]
        self.assertEqual(M, matrix)
        self.assertEqual(M[0][0] * p + M[0][1] * a, g)
        self.assertEqual(M[1][0] * p + M[1][1] * a, 0)
        det = M[0][0] * M[1][1] - M[0][1] * M[1][0]
        self.assertIn(det, (1, -1))
        self.assertEqual(det, (-1) ** len(cert["steps"]))
        bound = cert["bound"]
        n_bound, fn2, fn3 = fib_bound_independent(p)
        self.assertEqual(bound["max_steps"], n_bound)
        self.assertEqual(int(bound["lower_F_N_plus_2"]), fn2)
        self.assertEqual(int(bound["upper_F_N_plus_3"]), fn3)
        self.assertLessEqual(fn2, p)
        self.assertLess(p, fn3)
        self.assertLessEqual(len(cert["steps"]), bound["max_steps"])
        if mode == "inverse":
            self.assertEqual(g, 1)
            inv = cert["result"]["inverse"]
            u = int(inv["u"])
            v = int(inv["v"])
            self.assertEqual(u, pow(a, -1, p))
            self.assertEqual(u * a + v * p, 1)
            self.assertTrue(0 <= u < p)

    def test_extended_euclid_invariants_matrix_bound_and_refusals(self) -> None:
        for entry in self.report["cases"]:
            if entry["status"] != "ok" or entry["certificate"]["kind"] != "extended_euclid":
                continue
            req = entry["request"]
            self._assert_euclid_cert(
                entry["certificate"], int(req["modulus"]), int(req["input"]),
                entry["certificate"]["mode"],
            )
        high = self.by_id["ext_pm_high_steps"]["certificate"]
        self.assertEqual(high["step_count"], 135)
        self.assertLessEqual(high["step_count"], high["bound"]["max_steps"])
        # Fibonacci worst case reaches the Lamé bound.
        p_fib = 6765
        a_fib = 4181
        cert = self.tool.invert_extended(a_fib, p_fib)
        self._assert_euclid_cert(cert, p_fib, a_fib, "inverse")
        bound, _fn2, _fn3 = fib_bound_independent(p_fib)
        self.assertEqual(cert["step_count"], bound)
        # Synthetic pairs including even moduli and non-coprime Bezout.
        state = 0xDEADBEEF
        for idx in range(40):
            state = (1103515245 * state + 12345) & 0xFFFFFFFF
            bits = [8, 16, 32, 64, 127][idx % 5]
            pp = ((1 << (bits - 1)) | (state << 1) | (idx % 2)) % (1 << bits)
            pp |= 1 << (bits - 1)
            if pp < 3:
                continue
            aa = (state * 2654435761 + idx * 17) % pp
            if aa == 0:
                aa = 1
            if math.gcd(aa, pp) == 1:
                cert = self.tool.invert_extended(aa, pp)
                self._assert_euclid_cert(cert, pp, aa, "inverse")
            else:
                bc = self.tool.bezout_extended(aa, pp)
                self._assert_euclid_cert(bc, pp, aa, "bezout")
                with self.assertRaises(self.tool.Refusal) as cm:
                    self.tool.invert_extended(aa, pp)
                self.assertEqual(cm.exception.code, "NotInvertible")
                self.assertEqual(int(cm.exception.detail["gcd"]), math.gcd(aa, pp))
        for req, code in (
            ({"op": "invert_extended_euclid", "modulus": str(17), "input": "0"}, "ZeroInput"),
            ({"op": "invert_extended_euclid", "modulus": str(17), "input": "17"}, "InputOutOfRange"),
            ({"op": "invert_extended_euclid", "modulus": "1", "input": "0"}, "ModulusTooSmall"),
            ({"op": "invert_extended_euclid", "modulus": "0", "input": "0"}, "ZeroModulus"),
        ):
            with self.assertRaises(self.tool.Refusal) as cm:
                self.tool.execute_request(req)
            self.assertEqual(cm.exception.code, code)

    def _assert_binary_cert(self, cert: dict, p: int, a: int) -> None:
        self.assertEqual(cert["mode"], "inverse")
        u, xu, yu = a, 1, 0
        v, xv, yv = p, 0, 1
        initial_potential = u + v
        for idx, step in enumerate(cert["steps"]):
            self.assertEqual(step["i"], idx + 1)
            self.assertEqual(int(step["u_before"]), u)
            self.assertEqual(int(step["v_before"]), v)
            self.assertEqual(int(step["xu_before"]), xu)
            self.assertEqual(int(step["yu_before"]), yu)
            self.assertEqual(int(step["xv_before"]), xv)
            self.assertEqual(int(step["yv_before"]), yv)
            self.assertEqual(xu * a + yu * p, u)
            self.assertEqual(xv * a + yv * p, v)
            self.assertEqual(step["potential_before"], u + v)
            self.assertNotEqual(u, 1)
            self.assertNotEqual(v, 1)
            self.assertNotEqual(u, v)
            branch = step["branch"]
            pk = step["parity_k"]
            if u % 2 == 0:
                self.assertEqual(branch, "halve_u")
                k = xu & 1
                self.assertEqual(pk, k)
                self.assertEqual((xu + k * p) % 2, 0)
                self.assertEqual((yu - k * a) % 2, 0)
                u2 = u // 2
                xu2 = (xu + k * p) // 2
                yu2 = (yu - k * a) // 2
                v2, xv2, yv2 = v, xv, yv
            elif v % 2 == 0:
                self.assertEqual(branch, "halve_v")
                k = xv & 1
                self.assertEqual(pk, k)
                self.assertEqual((xv + k * p) % 2, 0)
                self.assertEqual((yv - k * a) % 2, 0)
                v2 = v // 2
                xv2 = (xv + k * p) // 2
                yv2 = (yv - k * a) // 2
                u2, xu2, yu2 = u, xu, yu
            elif u > v:
                self.assertEqual(branch, "subtract_u")
                self.assertIsNone(pk)
                u2, xu2, yu2 = u - v, xu - xv, yu - yv
                v2, xv2, yv2 = v, xv, yv
            else:
                self.assertEqual(branch, "subtract_v")
                self.assertIsNone(pk)
                v2, xv2, yv2 = v - u, xv - xu, yv - yu
                u2, xu2, yu2 = u, xu, yu
            self.assertEqual(int(step["u_after"]), u2)
            self.assertEqual(int(step["v_after"]), v2)
            self.assertEqual(int(step["xu_after"]), xu2)
            self.assertEqual(int(step["yu_after"]), yu2)
            self.assertEqual(int(step["xv_after"]), xv2)
            self.assertEqual(int(step["yv_after"]), yv2)
            self.assertEqual(xu2 * a + yu2 * p, u2)
            self.assertEqual(xv2 * a + yv2 * p, v2)
            self.assertGreater(u2, 0)
            self.assertGreater(v2, 0)
            self.assertEqual(step["potential_after"], u2 + v2)
            self.assertLess(u2 + v2, u + v)
            u, xu, yu, v, xv, yv = u2, xu2, yu2, v2, xv2, yv2
        self.assertEqual(cert["step_count"], len(cert["steps"]))
        self.assertTrue((u == 1) != (v == 1))
        fs = cert["final_state"]
        self.assertEqual(int(fs["u"]), u)
        self.assertEqual(int(fs["v"]), v)
        self.assertEqual(int(fs["xu"]), xu)
        self.assertEqual(int(fs["yu"]), yu)
        self.assertEqual(int(fs["xv"]), xv)
        self.assertEqual(int(fs["yv"]), yv)
        if u == 1:
            row, bx, by = "u", xu, yu
        else:
            row, bx, by = "v", xv, yv
        self.assertEqual(fs["terminal_row"], row)
        self.assertEqual(int(fs["bezout_x"]), bx)
        self.assertEqual(int(fs["bezout_y"]), by)
        self.assertEqual(bx * a + by * p, 1)
        inv = bx % p
        self.assertEqual(inv, pow(a, -1, p))
        self.assertEqual(int(cert["result"]["inverse_u"]), inv)
        ranking = cert["ranking"]
        self.assertEqual(ranking["initial_potential"], initial_potential)
        self.assertEqual(ranking["final_potential"], u + v)
        self.assertEqual(ranking["fixed_iteration_bound"], a + p - 2)
        self.assertEqual(ranking["uniform_bound_independent_of_a"], 2 * p - 3)
        self.assertLessEqual(len(cert["steps"]), a + p - 2)
        self.assertLessEqual(len(cert["steps"]), 2 * p - 3)
        self.assertLessEqual(len(cert["steps"]), initial_potential - (u + v))

    def test_binary_gcd_conditional_transitions_ranking_and_refusals(self) -> None:
        for entry in self.report["cases"]:
            if entry["status"] != "ok" or entry["certificate"]["kind"] != "binary_gcd":
                continue
            req = entry["request"]
            self._assert_binary_cert(
                entry["certificate"], int(req["modulus"]), int(req["input"]),
            )
        p = self.moduli["pm127"]
        # High-step binary-GCD trace and agreement with extended Euclid.
        for a in (3, 7, 104, 123456789, p - 1):
            cert = self.tool.invert_binary(a, p)
            self._assert_binary_cert(cert, p, a)
            ext = self.tool.invert_extended(a, p)
            self.assertEqual(cert["result"]["inverse_u"], ext["result"]["inverse"]["u"])
        # Deterministic synthetic odd moduli.
        state = 0xCAFEBABE
        for idx in range(40):
            state = (1103515245 * state + 12345) & 0xFFFFFFFF
            bits = [8, 16, 32, 64][idx % 4]
            pp = ((1 << (bits - 1)) | (state << 1) | 1) % (1 << bits)
            pp |= 1 << (bits - 1) | 1
            if pp < 3:
                pp = 3
            aa = (state * 2654435761 + 13) % pp
            if aa == 0:
                aa = 1
            if math.gcd(aa, pp) == 1:
                cert = self.tool.invert_binary(aa, pp)
                self._assert_binary_cert(cert, pp, aa)
                with self.assertRaises(self.tool.Refusal) as cm:
                    self.tool.invert_binary(pp, pp)
                self.assertEqual(cm.exception.code, "InputOutOfRange")
            else:
                with self.assertRaises(self.tool.Refusal) as cm:
                    self.tool.invert_binary(aa, pp)
                self.assertEqual(cm.exception.code, "NotInvertible")
                self.assertEqual(int(cm.exception.detail["gcd"]), math.gcd(aa, pp))
                self.assertTrue(cm.exception.detail["identity_ok"])
                self.assertTrue(cm.exception.detail["g_divides_a"])
                self.assertTrue(cm.exception.detail["g_divides_p"])
        for req, code in (
            ({"op": "invert_binary_gcd", "modulus": str(17 * 2), "input": "3"},
             "EvenModulusUnsupported"),
            ({"op": "invert_binary_gcd", "modulus": "1", "input": "0"}, "ModulusTooSmall"),
            ({"op": "invert_binary_gcd", "modulus": str(17), "input": "0"}, "ZeroInput"),
            ({"op": "invert_binary_gcd", "modulus": str(17), "input": "17"}, "InputOutOfRange"),
            ({"op": "invert_binary_gcd", "modulus": "0", "input": "1"}, "ZeroModulus"),
        ):
            with self.assertRaises(self.tool.Refusal) as cm:
                self.tool.execute_request(req)
            self.assertEqual(cm.exception.code, code)

    # ------------------------------------------------------------------
    # Certificate determinism, tampering and malformed inputs
    # ------------------------------------------------------------------

    def test_certificate_determinism_and_tamper_rejection(self) -> None:
        self.assertEqual(
            self.tool.canonical_pretty(self.tool.build_report(REPO)),
            self.tool.canonical_pretty(self.report),
        )

        def verify_mutated(case_id: str, mutate, re_sign: bool, expect_code=None) -> None:
            entry = copy.deepcopy(self.by_id[case_id])
            mutate(entry)
            if re_sign:
                entry = resign(entry)
            with self.assertRaises(self.tool.Refusal) as cm:
                self.tool.verify_entry(entry)
            if not re_sign:
                self.assertEqual(cm.exception.code, "DigestMismatch")
            elif expect_code is not None:
                self.assertEqual(cm.exception.code, expect_code)

        # Digest-only mutation.
        verify_mutated("pm_two_k", lambda e: e["certificate"]["final"].__setitem__("remainder", "0"),
                       False)
        mutations = [
            ("pm_wide_381", lambda e: e["certificate"]["folds"][0].__setitem__("folded", "1")),
            ("pm_wide_381", lambda e: e["certificate"]["bound"].__setitem__("fold_bound", 99)),
            ("pm_wide_381", lambda e: e["certificate"]["identity"].__setitem__("d", "14")),
            ("sol_wide_511", lambda e: e["certificate"]["folds"][0]["term_contributions"].__setitem__(0, "1")),
            ("sol_wide_511", lambda e: e["certificate"]["identity"]["terms"][0].__setitem__("shift", 2)),
            ("bar17_error2_2703", lambda e: e["certificate"]["approx"].__setitem__("q_hat", "158")),
            ("bar17_error2_2703", lambda e: e["certificate"]["reduction"].__setitem__("conditional_subtractions", 1)),
            ("bar192_max", lambda e: e["certificate"]["bound_derivation"].__setitem__("mu", "1")),
            ("bar192_max", lambda e: e["certificate"]["bound_derivation"].__setitem__(
                "error_lower_endpoint_0", "-1/1")),
            ("wide_bar192_4chunks", lambda e: e["certificate"]["stages"][1].__setitem__("t", "1")),
            ("wide_bar192_4chunks", lambda e: e["certificate"]["composition"].__setitem__("final_remainder", "0")),
            ("mont_p", lambda e: e["certificate"]["reduction"].__setitem__("m", "1")),
            ("mont_p", lambda e: e["certificate"]["identity"].__setitem__("p_prime", "1")),
            ("mont_max", lambda e: e["certificate"]["reduction"].__setitem__("U", "1")),
            ("gen_pm_boundary", lambda e: e["certificate"]["reduction"].__setitem__("remainder", "0")),
            ("gen_binary_pm_wide", lambda e: e["certificate"]["bound"].__setitem__("iterations", 1)),
            ("ext_pm_high_steps", lambda e: e["certificate"]["steps"][0].__setitem__("r2", "1")),
            ("ext_pm_high_steps", lambda e: e["certificate"]["matrix_summary"]["M"][0].__setitem__(0, "1")),
            ("ext_pm_high_steps", lambda e: e["certificate"]["bound"].__setitem__("max_steps", 999)),
            ("ext_pm_high_steps", lambda e: e["certificate"]["result"]["inverse"].__setitem__("u", "1")),
            ("bin_pm_a2", lambda e: e["certificate"]["steps"][0].__setitem__("branch", "subtract_u")),
            ("bin_pm_a2", lambda e: e["certificate"]["steps"][0].__setitem__("potential_after", 1)),
            ("bin_pm_a2", lambda e: e["certificate"]["ranking"].__setitem__("fixed_iteration_bound", 1)),
            ("bin_pm_a2", lambda e: e["certificate"]["final_state"].__setitem__("bezout_x", "1")),
            ("identify_bar192", lambda e: e["certificate"]["classes"]["generic"].__setitem__("p", "2")),
            ("mont_even_mod_refusal", lambda e: e["refusal"].__setitem__("code", "ZeroModulus")),
        ]
        for case_id, mutate in mutations:
            verify_mutated(case_id, mutate, True)
        # Wrong type / malformed certificate structures.
        verify_mutated("pm_two_k", lambda e: e["certificate"].__setitem__("fold_count", True), True,
                       "CertificateMalformed")
        verify_mutated("pm_two_k", lambda e: e["certificate"].__setitem__("extra", 1), True,
                       "UnknownField")
        verify_mutated("pm_two_k", lambda e: e.__setitem__("status", "other"), True,
                       "CertificateMalformed")

    def test_report_level_tampering_and_summary(self) -> None:
        def check_bad(report, code=None):
            with self.assertRaises(self.tool.Refusal) as cm:
                self.tool.verify_report(report, REPO)
            if code is not None:
                self.assertEqual(cm.exception.code, code)

        r = copy.deepcopy(self.report)
        r["cases"][0]["certificate"]["classes"]["generic"]["p"] = "2"
        check_bad(r, "DigestMismatch")
        r = copy.deepcopy(self.report)
        r["fixture"]["sha256"] = "0" * 64
        check_bad(r, "DigestMismatch")
        r = copy.deepcopy(self.report)
        r["summary"]["ok"] += 1
        check_bad(r, "IdentityMismatch")
        r = copy.deepcopy(self.report)
        r["schema"] = "wrong"
        check_bad(r, "UnsupportedSchema")
        r = copy.deepcopy(self.report)
        r["cases"].append(copy.deepcopy(r["cases"][0]))
        check_bad(r)
        r = copy.deepcopy(self.report)
        r["cases"][0]["digest"] = "sha256:nothex"
        check_bad(r, "DigestMismatch")
        # Tampered report file through the CLI exits non-zero.
        with tempfile.TemporaryDirectory() as td:
            bad = Path(td) / "bad.json"
            bad.write_text(json.dumps(r), encoding="utf-8")
            res = subprocess.run(
                [sys.executable, str(TOOL), "verify", str(bad)],
                capture_output=True, text=True, cwd=str(REPO),
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("REFUSED", res.stderr)

    def test_strict_json_request_and_fixture_refusals(self) -> None:
        tool = self.tool
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            bad_files = {
                "duplicate.json": '{"a":1,"a":2}',
                "float.json": '{"a":1.5}',
                "nan.json": '{"a":NaN}',
                "inf.json": '{"a":Infinity}',
                "crlf.json": '{"a":1}\r\n',
                "malformed.json": '{"a":',
            }
            expected = {
                "duplicate.json": "DuplicateJsonKey",
                "float.json": "UnsupportedJsonFloat",
                "nan.json": "InvalidJsonConstant",
                "inf.json": "InvalidJsonConstant",
                "crlf.json": "MalformedJson",
                "malformed.json": "MalformedJson",
            }
            for name, text in bad_files.items():
                path = tmp / name
                path.write_text(text, encoding="utf-8")
                with self.assertRaises(tool.Refusal) as cm:
                    tool.load_json_strict(path)
                self.assertEqual(cm.exception.code, expected[name], name)
            # Forbidden paths are refused before any read.
            ml = tmp / "proof.ml"
            ml.write_text("x", encoding="utf-8")
            with self.assertRaises(tool.Refusal) as cm:
                tool.load_json_strict(ml)
            self.assertEqual(cm.exception.code, "ForbiddenInputPath")
            proofdir = tmp / "proofs"
            proofdir.mkdir()
            pf = proofdir / "data.json"
            pf.write_text("{}", encoding="utf-8")
            with self.assertRaises(tool.Refusal) as cm:
                tool.load_json_strict(pf)
            self.assertEqual(cm.exception.code, "ForbiddenInputPath")
            bench = tmp / ".bench" / "s2n-bignum" / "x" / "proofs"
            bench.mkdir(parents=True)
            bf = bench / "data.json"
            bf.write_text("{}", encoding="utf-8")
            with self.assertRaises(tool.Refusal) as cm:
                tool.load_json_strict(bf)
            self.assertEqual(cm.exception.code, "ForbiddenInputPath")
            with self.assertRaises(tool.Refusal) as cm:
                tool.load_json_strict(tmp / "missing.json")
            self.assertEqual(cm.exception.code, "MissingFile")

        malformed_requests = [
            (None, "RequestMalformed"),
            ({}, "MissingField"),
            ({"op": "unknown", "modulus": "17"}, "UnsupportedOperation"),
            ({"op": "reduce_generic", "modulus": "17"}, "MissingField"),
            ({"op": "reduce_generic", "modulus": "17", "input": "1", "extra": 1}, "UnknownField"),
            ({"op": "reduce_generic", "modulus": True, "input": "1"}, "ExpectedInteger"),
            ({"op": "reduce_generic", "modulus": "17", "input": 1.5}, "ExpectedInteger"),
            ({"op": "reduce_generic", "modulus": "17", "input": "01"}, "MalformedInteger"),
            ({"op": "reduce_generic", "modulus": "17", "input": "+1"}, "MalformedInteger"),
            ({"op": "reduce_generic", "modulus": "17", "input": " 1"}, "MalformedInteger"),
            ({"op": "reduce_generic", "modulus": "17", "input": "-3"}, "MalformedInteger"),
            ({"op": "reduce_generic", "modulus": "0", "input": "1"}, "ZeroModulus"),
            ({"op": "reduce_barrett", "modulus": "17", "input": "1", "base": 1}, "InvalidBase"),
            ({"op": "reduce_barrett", "modulus": "17", "input": "1", "base": True}, "ExpectedInteger"),
            ({"op": "reduce_barrett", "modulus": "17", "input": "1", "base": 8, "n": 0}, "InputOutOfRange"),
            ({"op": "reduce_montgomery", "modulus": "17", "input": "1", "radix_bits": 0}, "InputOutOfRange"),
            ({"op": "reduce_montgomery", "modulus": "17", "input": "1", "radix_bits": True}, "ExpectedInteger"),
            ({"op": "reduce_solinas", "modulus": "17", "input": "1", "max_terms": 0}, "InputOutOfRange"),
            ({"op": "reduce_pseudo_mersenne", "modulus": "17", "input": "1", "width": 0}, "InputOutOfRange"),
            ({"op": "identify_modulus", "modulus": "17", "base": 8}, "MissingField"),
        ]
        for req, code in malformed_requests:
            with self.assertRaises(tool.Refusal) as cm:
                tool.execute_request(req)
            self.assertEqual(cm.exception.code, code, repr(req))

        base_doc = copy.deepcopy(self.fixture_doc)
        # malformed fixtures
        bad_docs = []
        d = copy.deepcopy(base_doc); d["schema"] = "x"; bad_docs.append((d, "UnsupportedSchema"))
        d = copy.deepcopy(base_doc); d["cases"] = []; bad_docs.append((d, "MalformedFixture"))
        d = copy.deepcopy(base_doc); d["extra"] = 1; bad_docs.append((d, "UnknownField"))
        d = copy.deepcopy(base_doc); d["description"] = ""; bad_docs.append((d, "MalformedFixture"))
        d = copy.deepcopy(base_doc); d["moduli"]["pm127"] = "01"; bad_docs.append((d, "MalformedInteger"))
        d = copy.deepcopy(base_doc); d["cases"][0]["modulus"] = "nope"; bad_docs.append((d, "UnknownModulusReference"))
        d = copy.deepcopy(base_doc); d["cases"][1]["id"] = d["cases"][0]["id"]; bad_docs.append((d, "DuplicateCaseId"))
        d = copy.deepcopy(base_doc); d["cases"][0]["expect"] = {"refused": 3}; bad_docs.append((d, "MalformedFixture"))
        d = copy.deepcopy(base_doc); d["cases"][0]["extra"] = 1; bad_docs.append((d, "UnknownField"))
        d = copy.deepcopy(base_doc); d["cases"][0]["id"] = "BadId"; bad_docs.append((d, "MalformedFixture"))
        for doc, code in bad_docs:
            with self.assertRaises(tool.Refusal) as cm:
                tool.parse_fixture(doc)
            self.assertEqual(cm.exception.code, code)

        # Expectation mismatches are hard failures, not silently accepted.
        d = copy.deepcopy(base_doc)
        for c in d["cases"]:
            if c["id"] == "pm_zero":
                c["expect"] = {"refused": "ZeroInput"}
        with self.assertRaises(tool.Refusal) as cm:
            parsed = tool.parse_fixture(d)
            for case in parsed["cases"]:
                dec = tool.decode_request(case["request"])
                tool.build_case_entry(case["id"], dec, case["expect"])
        self.assertEqual(cm.exception.code, "FixtureExpectationMismatch")

    def test_no_name_branching_fresh_moduli_and_proof_hygiene(self) -> None:
        source = TOOL.read_text(encoding="utf-8")
        # No fixture modulus value or case/modulus name is embedded in the tool.
        for value in self.fixture_doc["moduli"].values():
            if len(value) >= 8:
                self.assertNotIn(value, source)
        for case in self.fixture_doc["cases"]:
            self.assertNotIn(case["id"], source)
        lowered = source.lower()
        for forbidden in ("p384", "p521", "25519", "curve25519", "secp", "ed25519",
                          "import subprocess", "import socket", "import urllib"):
            self.assertNotIn(forbidden, lowered)
        # Renaming modulus ids and case ids leaves certificates unchanged.
        doc = copy.deepcopy(self.fixture_doc)
        renamed_moduli = {}
        mod_map = {}
        for i, (old_key, value) in enumerate(sorted(doc["moduli"].items())):
            new_key = f"m{i}"
            mod_map[old_key] = new_key
            renamed_moduli[new_key] = value
        doc["moduli"] = renamed_moduli
        renamed_cases = []
        for case in doc["cases"]:
            case = dict(case)
            case["modulus"] = mod_map[case["modulus"]]
            renamed_cases.append(case)
        doc["cases"] = renamed_cases
        parsed = self.tool.parse_fixture(doc)
        for idx, case in enumerate(parsed["cases"]):
            dec = self.tool.decode_request(case["request"])
            entry = self.tool.build_case_entry(case["id"], dec, case["expect"])
            original = self.report["cases"][idx]
            self.assertEqual(entry["request"], original["request"])
            self.assertEqual(entry["status"], original["status"])
            self.assertEqual(entry.get("certificate"), original.get("certificate"))
            self.assertEqual(entry.get("refusal"), original.get("refusal"))
        # Fresh modulus not in the fixture works end to end.
        fresh_p = 0x1F123BB5A5F7C001
        self.assertEqual(fresh_p & 1, 1)
        for op, req_extra in (
            ("reduce_generic", {}),
            ("reduce_generic_binary", {}),
            ("invert_extended_euclid", {}),
            ("invert_binary_gcd", {}),
        ):
            req = {"op": op, "modulus": str(fresh_p), "input": "2"}
            req.update(req_extra)
            cert = self.tool.execute_request(req)
            self.tool.verify_certificate(self.tool.decode_request(req), cert)
        # Proof exposure log remains empty (no human proof read).
        log = REPO / "research/axis-a/proof-consultations.jsonl"
        if log.exists():
            self.assertEqual(log.read_text(encoding="utf-8").splitlines(), [])


if __name__ == "__main__":
    unittest.main()
