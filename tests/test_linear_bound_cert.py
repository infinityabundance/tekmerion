#!/usr/bin/env python3
"""Tests for tools/linear_bound_cert.py (T11.118.14 / XCII.756).

Standard library only.  No network, HOL, emitter, or human-proof file is
opened.  Independent checks replay every certificate with Python exact
``fractions.Fraction`` arithmetic directly from the canonical text, and replay
Farkas/unbounded witnesses directly from the declared linear systems.

Run:
    python3 -m unittest tests.test_linear_bound_cert -v
"""

from __future__ import annotations

import copy
import hashlib
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from fractions import Fraction
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "linear_bound_cert.py"
NATIVE = REPO / "tools" / "native_arith_check.rs"
FIXTURES = REPO / "research/fixtures/linear-bounds"
CASES = FIXTURES / "cases.json"
RESULTS = REPO / "research/receipts/xcii756-linear-bound-cert-results.json"
DSFB_SEMANTICS = REPO / "research/fixtures/dsfb-discovery/folded_correction.semantics"
DIGEST_PREFIX = "digest=sha256:"


def load_tool():
    spec = importlib.util.spec_from_file_location("linear_bound_cert_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    sys.modules["linear_bound_cert_tool"] = module
    spec.loader.exec_module(module)
    return module


def parse_rat(token: str) -> Fraction:
    num, den = token.split("/")
    return Fraction(int(num), int(den))


def parse_form(tokens: list[str]) -> dict[str, Fraction]:
    if tokens == ["0/1"]:
        return {}
    out: dict[str, Fraction] = {}
    for token in tokens:
        atom, rat = token.split("=", 1)
        out[atom] = parse_rat(rat)
    return out


def parse_system(text: str) -> dict:
    lines = text.rstrip("\n").split("\n")
    assert lines[0] == "tekmerion-linear-bound-system/v1"
    assert lines[1] == "claim=linear-inequality-system"
    assert lines[2].startswith("vars=")
    vars_list = lines[2][5:].split(" ")
    cursor = 3
    assert lines[cursor].startswith("equalities=")
    m = int(lines[cursor].split("=", 1)[1])
    cursor += 1
    equalities = []
    for _ in range(m):
        line = lines[cursor]
        assert line.startswith("equality=")
        rest = line.split(" ", 1)[1]
        left, right = rest.split(" = ", 1)
        equalities.append((parse_form(left.split(" ")), parse_rat(right)))
        cursor += 1
    assert lines[cursor].startswith("inequalities=")
    k = int(lines[cursor].split("=", 1)[1])
    cursor += 1
    inequalities = []
    for _ in range(k):
        line = lines[cursor]
        assert line.startswith("inequality=")
        rest = line.split(" ", 1)[1]
        left, right = rest.split(" <= ", 1)
        inequalities.append((parse_form(left.split(" ")), parse_rat(right)))
        cursor += 1
    assert lines[cursor].startswith("target ")
    left, right = lines[cursor][7:].split(" <= ", 1)
    target = (parse_form(left.split(" ")), parse_rat(right))
    assert cursor + 1 == len(lines)
    return {
        "vars": vars_list,
        "equalities": equalities,
        "inequalities": inequalities,
        "target": target,
    }


def form_dot(form: dict[str, Fraction], values: dict[str, Fraction]) -> Fraction:
    return sum((coeff * values.get(atom, Fraction(0)) for atom, coeff in form.items()), Fraction(0))


def reseal(text: str) -> str:
    payload = text[: text.rfind(DIGEST_PREFIX)]
    digest = hashlib.sha256(payload.encode("utf-8")).hexdigest()
    return f"{payload}{DIGEST_PREFIX}{digest}\n"


def independent_verify_certificate(text: str) -> dict:
    """Independent exact replay of a bound certificate text with Fraction."""
    assert text.endswith("\n")
    lines = text[:-1].split("\n")
    assert lines[0] == "tekmerion-linear-bound-cert/v1"
    assert lines[1] == "claim=linear-inequality-bound"
    digest_line = lines[-1]
    assert digest_line.startswith(DIGEST_PREFIX)
    payload = "\n".join(lines[:-1]) + "\n"
    assert hashlib.sha256(payload.encode()).hexdigest() == digest_line[len(DIGEST_PREFIX):]
    assert lines[2].startswith("vars=")
    vars_list = lines[2][5:].split(" ")
    assert lines[3].startswith("witness ")
    witness_tokens = lines[3][8:].split(" ")
    assert len(witness_tokens) == len(vars_list)
    witness = {}
    for tok, expected in zip(witness_tokens, vars_list):
        atom, rat = tok.split("=", 1)
        assert atom == expected
        witness[atom] = parse_rat(rat)
    cursor = 4
    assert lines[cursor].startswith("equalities=")
    m = int(lines[cursor].split("=", 1)[1])
    cursor += 1
    equalities = []
    for _ in range(m):
        line = lines[cursor]
        assert line.startswith("equality=")
        rest = line.split(" ", 1)[1]
        left, right = rest.split(" = ", 1)
        equalities.append((parse_form(left.split(" ")), parse_rat(right)))
        cursor += 1
    assert lines[cursor].startswith("inequalities=")
    k = int(lines[cursor].split("=", 1)[1])
    cursor += 1
    inequalities = []
    for _ in range(k):
        line = lines[cursor]
        assert line.startswith("inequality=")
        rest = line.split(" ", 1)[1]
        left, right = rest.split(" <= ", 1)
        inequalities.append((parse_form(left.split(" ")), parse_rat(right)))
        cursor += 1
    assert lines[cursor].startswith("target ")
    left, right = lines[cursor][7:].split(" <= ", 1)
    target_form = parse_form(left.split(" "))
    target_rhs = parse_rat(right)
    cursor += 1
    lambdas = []
    for i in range(m):
        line = lines[cursor]
        assert line.startswith(f"lambda=e{i} ")
        lambdas.append(parse_rat(line.split(" ", 1)[1]))
        cursor += 1
    mus = []
    for j in range(k):
        line = lines[cursor]
        assert line.startswith(f"mu=i{j} ")
        mus.append(parse_rat(line.split(" ", 1)[1]))
        cursor += 1
    assert cursor + 1 == len(lines)
    # Witness feasibility.
    for form, rhs in equalities:
        assert form_dot(form, witness) == rhs
    for form, rhs in inequalities:
        assert form_dot(form, witness) <= rhs
    # Multiplier signs, exact coefficient identity, derived bound.
    assert all(mu >= 0 for mu in mus)
    for var in vars_list:
        coeff = Fraction(0)
        for lam, (form, _) in zip(lambdas, equalities):
            coeff += lam * form.get(var, Fraction(0))
        for mu, (form, _) in zip(mus, inequalities):
            coeff += mu * form.get(var, Fraction(0))
        assert coeff == target_form.get(var, Fraction(0)), var
    derived = sum(
        (lam * rhs for lam, (_, rhs) in zip(lambdas, equalities)), Fraction(0)
    ) + sum((mu * rhs for mu, (_, rhs) in zip(mus, inequalities)), Fraction(0))
    assert derived <= target_rhs
    return {
        "vars": vars_list,
        "witness": witness,
        "equalities": equalities,
        "inequalities": inequalities,
        "target_form": target_form,
        "target_rhs": target_rhs,
        "lambda": lambdas,
        "mu": mus,
        "derived": derived,
        "digest": digest_line[len(DIGEST_PREFIX):],
    }


def independent_parse_semantics(path: Path) -> list[tuple[dict[str, Fraction], Fraction]]:
    facts = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.startswith("fact="):
            continue
        tokens = line.split(" ")[1:]
        constant = parse_rat(tokens[0])
        form = parse_form(tokens[1:]) if len(tokens) > 1 else {}
        # fact line: constant + sum coeff*x = 0  ->  sum coeff*x = -constant
        facts.append((form, -constant))
    return facts


class LinearBoundCertTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tool = load_tool()
        cls.fixture = json.loads(CASES.read_text(encoding="utf-8"))
        cls.case_by_id = {case["id"]: case for case in cls.fixture["cases"]}
        cls.report = cls.tool.build_report(REPO)
        cls.entry_by_id = {entry["id"]: entry for entry in cls.report["cases"]}

    # ------------------------------------------------------------------
    # Fixture/report/CLI
    # ------------------------------------------------------------------

    def test_report_check_summary_and_cli(self) -> None:
        self.tool.verify_report(self.report, REPO)
        self.assertEqual(self.report["schema"], self.tool.SCHEMA_REPORT)
        summary = self.report["summary"]
        self.assertEqual(summary["cases"], 11)
        self.assertEqual(summary["certified"], 6)
        self.assertEqual(summary["refused"], 5)
        self.assertEqual(
            summary["refusal_kinds"],
            {"Infeasible": 2, "NotCertified": 2, "Unbounded": 1},
        )
        self.assertEqual(
            self.report["fixture"]["sha256"],
            hashlib.sha256(CASES.read_bytes()).hexdigest(),
        )
        self.assertEqual(
            RESULTS.read_text(encoding="utf-8"),
            self.tool.canonical_pretty(self.report),
        )
        checked = subprocess.run(
            [sys.executable, str(TOOL), "--check"],
            capture_output=True,
            text=True,
            cwd=str(REPO),
        )
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("linear_bound_cert: OK", checked.stdout)
        verified = subprocess.run(
            [sys.executable, str(TOOL), "verify-report", str(RESULTS)],
            capture_output=True,
            text=True,
            cwd=str(REPO),
        )
        self.assertEqual(verified.returncode, 0, verified.stdout + verified.stderr)
        self.assertIn("linear_bound_cert: verified", verified.stdout)

    def test_independent_replay_of_every_certified_fixture_case(self) -> None:
        certified = 0
        for entry in self.report["cases"]:
            if entry["status"] != "certified":
                continue
            certified += 1
            independent = independent_verify_certificate(entry["certificate"])
            self.assertEqual(independent["derived"], parse_rat(entry["verified"]["derived_bound"]))
            self.assertLessEqual(independent["derived"], independent["target_rhs"])
        self.assertEqual(certified, 6)

    def test_cli_solve_verify_native_and_missing(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            out = Path(td) / "carry.cert"
            solved = subprocess.run(
                [
                    sys.executable,
                    str(TOOL),
                    "solve",
                    str(FIXTURES / "folded_correction_carry.system"),
                    "--out",
                    str(out),
                    "--json",
                ],
                capture_output=True,
                text=True,
                cwd=str(REPO),
            )
            self.assertEqual(solved.returncode, 0, solved.stdout + solved.stderr)
            doc = json.loads(solved.stdout)
            self.assertEqual(doc["status"], "certified")
            independent = independent_verify_certificate(out.read_text(encoding="utf-8"))
            self.assertEqual(independent["derived"], Fraction(15))
            verified = subprocess.run(
                [sys.executable, str(TOOL), "verify", str(out)],
                capture_output=True,
                text=True,
                cwd=str(REPO),
            )
            self.assertEqual(verified.returncode, 0, verified.stdout + verified.stderr)
            self.assertIn("VERIFIED kind=linear-inequality-bound", verified.stdout)
            native = subprocess.run(
                [sys.executable, str(TOOL), "native", str(out)],
                capture_output=True,
                text=True,
                cwd=str(REPO),
            )
            self.assertEqual(native.returncode, 0, native.stdout + native.stderr)
            self.assertIn("tekmerion-native-arith-cert/v1", native.stdout)
            # Missing certificate fails closed non-zero.
            missing = subprocess.run(
                [sys.executable, str(TOOL), "verify", str(Path(td) / "absent.cert")],
                capture_output=True,
                text=True,
                cwd=str(REPO),
            )
            self.assertEqual(missing.returncode, 2)
            self.assertIn("MissingCertificate", missing.stdout)
        refused = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "solve",
                str(FIXTURES / "unbounded_target.system"),
                "--json",
            ],
            capture_output=True,
            text=True,
            cwd=str(REPO),
        )
        self.assertEqual(refused.returncode, 1, refused.stdout + refused.stderr)
        refusal = json.loads(refused.stdout)
        self.assertEqual(refusal["status"], "refused")
        self.assertEqual(refusal["refusal"]["code"], "Unbounded")

    def test_bench_reports_operations_and_timing(self) -> None:
        bench = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "bench",
                str(FIXTURES / "barrett_relaxed_bound.system"),
                "--iterations",
                "5",
            ],
            capture_output=True,
            text=True,
            cwd=str(REPO),
        )
        self.assertEqual(bench.returncode, 0, bench.stdout + bench.stderr)
        doc = json.loads(bench.stdout)
        self.assertEqual(doc["schema"], "tekmerion.linear-bound-bench/v1")
        self.assertEqual(doc["iterations"], 5)
        self.assertGreaterEqual(doc["solve"]["median_ms"], 0.0)
        self.assertGreaterEqual(doc["verify"]["median_ms"], 0.0)
        self.assertEqual(doc["ops"]["primal"]["rows"], 10)
        self.assertEqual(doc["ops"]["dual"]["rows"], 8)
        self.assertEqual(len(doc["digest"]), 64)

    # ------------------------------------------------------------------
    # Real committed-fixture-derived bounds
    # ------------------------------------------------------------------

    def test_committed_dsfb_fixture_bounds_derive_exactly(self) -> None:
        facts = independent_parse_semantics(DSFB_SEMANTICS)
        self.assertEqual(len(facts), 13)
        # Facts s0..s12 from the committed residual-directed discovery fixture.
        expected_forms = {
            "s0": ({"c": Fraction(1), "x_c": Fraction(1)}, Fraction(7)),
            "s1": ({"cr": Fraction(1), "x_c": Fraction(-1)}, Fraction(8)),
            "s2": ({"d": Fraction(1), "z_d": Fraction(2)}, Fraction(0)),
            "s3": ({"z_d": Fraction(1)}, Fraction(0)),
            "s6": ({"q": Fraction(1), "y_q": Fraction(1)}, Fraction(0)),
            "s7": ({"qr": Fraction(1), "y_q": Fraction(-1)}, Fraction(1)),
            "s8": ({"raw": Fraction(1), "z": Fraction(-1)}, Fraction(3)),
            "s9": ({"corr": Fraction(1), "d": Fraction(11), "z": Fraction(-1)}, Fraction(3)),
        }
        by_index = {f"s{i}": facts[i] for i in range(13)}
        for key, value in expected_forms.items():
            self.assertEqual(by_index[key], value, key)

        carry = parse_system((FIXTURES / "folded_correction_carry.system").read_text())
        self.assertEqual(carry["vars"], ["c", "cr", "x_c"])
        self.assertEqual(carry["equalities"], [by_index["s0"], by_index["s1"]])
        self.assertEqual(carry["inequalities"], [({"cr": Fraction(-1)}, Fraction(0))])
        cert = independent_verify_certificate(
            self.entry_by_id["folded_correction_carry"]["certificate"]
        )
        self.assertEqual(cert["derived"], Fraction(15))
        self.assertEqual(cert["lambda"], [Fraction(1), Fraction(1)])
        self.assertEqual(cert["mu"], [Fraction(1)])

        quotient = parse_system(
            (FIXTURES / "folded_correction_quotient.system").read_text()
        )
        self.assertEqual(quotient["vars"], ["q", "qr", "y_q"])
        self.assertEqual(quotient["equalities"], [by_index["s6"], by_index["s7"]])
        self.assertEqual(quotient["inequalities"], [({"qr": Fraction(-1)}, Fraction(0))])
        qcert = independent_verify_certificate(
            self.entry_by_id["folded_correction_quotient"]["certificate"]
        )
        self.assertEqual(qcert["derived"], Fraction(1))
        self.assertEqual(qcert["lambda"], [Fraction(1), Fraction(1)])
        self.assertEqual(qcert["mu"], [Fraction(1)])

        correction = parse_system(
            (FIXTURES / "folded_correction_correction.system").read_text()
        )
        self.assertEqual(correction["vars"], ["corr", "d", "raw", "z", "z_d"])
        self.assertEqual(correction["equalities"], [by_index[k] for k in ("s2", "s3", "s8", "s9")])
        ccert = independent_verify_certificate(
            self.entry_by_id["folded_correction_correction"]["certificate"]
        )
        self.assertEqual(ccert["derived"], Fraction(0))
        self.assertEqual(
            ccert["lambda"],
            [Fraction(11), Fraction(-22), Fraction(1), Fraction(-1)],
        )
        self.assertEqual(ccert["target_rhs"], Fraction(0))

    def test_barrett_relaxed_bound_and_integer_limit(self) -> None:
        system = parse_system((FIXTURES / "barrett_relaxed_bound.system").read_text())
        self.assertEqual(system["vars"], ["q", "q_hat", "r", "t", "x", "x0", "x1"])
        entry = self.entry_by_id["barrett_relaxed_bound"]
        cert = independent_verify_certificate(entry["certificate"])
        self.assertEqual(cert["derived"], Fraction(1039, 512))
        self.assertEqual(cert["target_rhs"], Fraction(1039, 512))
        # Multipliers are exact and the slack inequality is tight.
        self.assertEqual(cert["lambda"], [
            Fraction(15, 256),
            Fraction(1, 512),
            Fraction(-1, 17),
            Fraction(1, 4352),
        ])
        self.assertEqual(cert["mu"], [
            Fraction(15, 256),
            Fraction(0),
            Fraction(1, 512),
            Fraction(0),
            Fraction(0),
            Fraction(1, 17),
        ])
        # The stronger integer target 2 is outside the rational linear fragment.
        integer_entry = self.entry_by_id["barrett_integer_target"]
        self.assertEqual(integer_entry["status"], "refused")
        self.assertEqual(integer_entry["refusal"]["code"], "NotCertified")
        self.assertGreater(Fraction(1039, 512), Fraction(2))

    # ------------------------------------------------------------------
    # Correlation and adversarial controls
    # ------------------------------------------------------------------

    def test_correlated_variables_are_retained(self) -> None:
        transfer = independent_verify_certificate(
            self.entry_by_id["correlated_equality_transfer"]["certificate"]
        )
        self.assertEqual(transfer["derived"], Fraction(3))
        self.assertEqual(transfer["lambda"], [Fraction(-1)])
        self.assertEqual(transfer["mu"], [Fraction(1)])
        sum_tight = independent_verify_certificate(
            self.entry_by_id["correlated_sum_tight"]["certificate"]
        )
        self.assertEqual(sum_tight["derived"], Fraction(10))
        self.assertEqual(sum_tight["lambda"], [Fraction(2)])
        # Removing the correlation leaves y unbounded: exact ray y=1.
        text = "\n".join(
            [
                "tekmerion-linear-bound-system/v1",
                "claim=linear-inequality-system",
                "vars=x y",
                "equalities=0",
                "inequalities=1",
                "inequality=i0 x=1/1 <= 3/1",
                "target y=1/1 <= 3/1",
                "",
            ]
        )
        system = self.tool.parse_system_text(text)
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.solve_system(system)
        self.assertEqual(caught.exception.code, "Unbounded")
        ray = caught.exception.detail["ray"]
        self.assertEqual(parse_rat(ray["x"]), Fraction(0))
        self.assertEqual(parse_rat(ray["y"]), Fraction(1))

    def test_infeasible_farkas_and_unbounded_ray_witnesses(self) -> None:
        for case_id, expected_lambda, expected_mu, expected_constant in [
            (
                "infeasible_equalities",
                {"e0": Fraction(1), "e1": Fraction(-1)},
                {},
                Fraction(-1),
            ),
            (
                "infeasible_inequalities",
                {},
                {"i0": Fraction(1), "i1": Fraction(1)},
                Fraction(-1),
            ),
        ]:
            entry = self.entry_by_id[case_id]
            self.assertEqual(entry["status"], "refused")
            self.assertEqual(entry["refusal"]["code"], "Infeasible")
            detail = entry["refusal"]["detail"]
            self.assertTrue(detail["verified"])
            system = parse_system((FIXTURES / f"{case_id}.system").read_text())
            lam = {k: parse_rat(v) for k, v in detail["lambda"].items()}
            mu = {k: parse_rat(v) for k, v in detail["mu"].items()}
            self.assertEqual(lam, expected_lambda)
            self.assertEqual(mu, expected_mu)
            self.assertEqual(parse_rat(detail["constant"]), expected_constant)
            self.assertTrue(all(v >= 0 for v in mu.values()))
            for var in system["vars"]:
                coeff = Fraction(0)
                for i, (form, _) in enumerate(system["equalities"]):
                    coeff += lam.get(f"e{i}", Fraction(0)) * form.get(var, Fraction(0))
                for j, (form, _) in enumerate(system["inequalities"]):
                    coeff += mu.get(f"i{j}", Fraction(0)) * form.get(var, Fraction(0))
                self.assertEqual(coeff, 0, var)
            constant = sum(
                (lam.get(f"e{i}", Fraction(0)) * rhs for i, (_, rhs) in enumerate(system["equalities"])),
                Fraction(0),
            ) + sum(
                (mu.get(f"i{j}", Fraction(0)) * rhs for j, (_, rhs) in enumerate(system["inequalities"])),
                Fraction(0),
            )
            self.assertEqual(constant, expected_constant)
            self.assertLess(constant, 0)

        unbounded = self.entry_by_id["unbounded_target"]
        self.assertEqual(unbounded["refusal"]["code"], "Unbounded")
        detail = unbounded["refusal"]["detail"]
        self.assertTrue(detail["verified"])
        ray = {k: parse_rat(v) for k, v in detail["ray"].items()}
        self.assertEqual(ray, {"x": Fraction(1), "y": Fraction(0)})
        self.assertEqual(parse_rat(detail["gain"]), Fraction(1))
        system = parse_system((FIXTURES / "unbounded_target.system").read_text())
        for form, rhs in system["inequalities"]:
            self.assertLessEqual(form_dot(form, ray), 0)
        self.assertGreaterEqual(
            form_dot(system["target"][0], ray), 1
        )
        tight = self.entry_by_id["not_certified_tighter_bound"]
        self.assertEqual(tight["refusal"]["code"], "NotCertified")

    # ------------------------------------------------------------------
    # Tamper, malformed and report-level adversarial checks
    # ------------------------------------------------------------------

    def test_certificate_tamper_refusals(self) -> None:
        good = self.entry_by_id["folded_correction_carry"]["certificate"]
        independent_verify_certificate(good)
        # Wrong sign: mu=1/1 -> -1/1, re-sealed.
        bad_sign = good.replace("mu=i0 1/1", "mu=i0 -1/1")
        self.assertNotEqual(bad_sign, good)
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_certificate_text(reseal(bad_sign))
        self.assertEqual(caught.exception.code, "NegativeMultiplier")
        # Wrong coefficient: lambda=e0 1/1 -> 2/1, re-sealed.
        bad_coeff = reseal(good.replace("lambda=e0 1/1", "lambda=e0 2/1"))
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_certificate_text(bad_coeff)
        self.assertEqual(caught.exception.code, "CoefficientMismatch")
        # Wrong bound: target rhs 15/1 -> 14/1, re-sealed.
        bad_bound = reseal(good.replace("target c=1/1 <= 15/1", "target c=1/1 <= 14/1"))
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_certificate_text(bad_bound)
        self.assertEqual(caught.exception.code, "BoundViolation")
        # Wrong witness, re-sealed: violates equality e0.
        bad_witness = reseal(good.replace("witness c=15/1 cr=0/1 x_c=-8/1", "witness c=14/1 cr=0/1 x_c=-8/1"))
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_certificate_text(bad_witness)
        self.assertEqual(caught.exception.code, "WitnessViolation")
        # Digest tamper without re-sealing.
        tampered = good.replace("mu=i0 1/1", "mu=i0 2/1")
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_certificate_text(tampered)
        self.assertEqual(caught.exception.code, "DigestMismatch")
        flipped = good[:-2] + ("0" if good[-2] != "0" else "1") + good[-1]
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_certificate_text(flipped)
        self.assertEqual(caught.exception.code, "DigestMismatch")

    def test_malformed_and_noncanonical_certificates_refused(self) -> None:
        good = self.entry_by_id["folded_correction_carry"]["certificate"]
        bad_inputs = {
            "empty": "",
            "no_trailing_newline": good.rstrip("\n"),
            "crlf": good.replace("\n", "\r\n"),
            "blank_line": good.replace("vars=c cr x_c\n", "vars=c cr x_c\n\n"),
            "bad_header": good.replace(
                "tekmerion-linear-bound-cert/v1", "tekmerion-unknown/v1", 1
            ),
            "noncanonical_rational": reseal(good.replace("lambda=e0 1/1", "lambda=e0 2/2")),
            "unsorted_vars": reseal(good.replace("vars=c cr x_c", "vars=cr c x_c")),
            "duplicate_atoms": reseal(
                good.replace("equality=e0 c=1/1 x_c=1/1", "equality=e0 c=1/1 c=1/1")
            ),
            "zero_coefficient": reseal(
                good.replace("equality=e0 c=1/1 x_c=1/1", "equality=e0 cr=0/1 c=1/1 x_c=1/1")
            ),
            "undeclared_atom": reseal(
                good.replace("equality=e0 c=1/1 x_c=1/1", "equality=e0 c=1/1 ghost=1/1")
            ),
            "missing_lambda": good.replace("lambda=e1 1/1\n", ""),
            "extra_mu": reseal(good.replace("digest=", "mu=i1 0/1\ndigest=")),
            "wrong_witness_order": reseal(
                good.replace(
                    "witness c=15/1 cr=0/1 x_c=-8/1",
                    "witness cr=0/1 c=15/1 x_c=-8/1",
                )
            ),
            "missing_witness_var": reseal(
                good.replace("witness c=15/1 cr=0/1 x_c=-8/1", "witness c=15/1 x_c=-8/1")
            ),
            "target_bad_operator": reseal(good.replace("target c=1/1 <= 15/1", "target c=1/1 = 15/1")),
        }
        for label, text in bad_inputs.items():
            with self.subTest(label=label):
                with self.assertRaises(self.tool.Refusal):
                    self.tool.verify_certificate_text(text)

    def test_infeasible_system_certificate_cannot_be_accepted(self) -> None:
        # Any claimed feasible witness for x=0 and x=1 violates an equality;
        # the verifier fails closed even if the digest is re-sealed.
        fake = "\n".join(
            [
                "tekmerion-linear-bound-cert/v1",
                "claim=linear-inequality-bound",
                "vars=x",
                "witness x=0/1",
                "equalities=2",
                "equality=e0 x=1/1 = 0/1",
                "equality=e1 x=1/1 = 1/1",
                "inequalities=0",
                "target x=1/1 <= 5/1",
                "lambda=e0 1/1",
                "lambda=e1 0/1",
                "",
            ]
        )
        sealed = fake + "digest=sha256:" + hashlib.sha256(fake.encode()).hexdigest() + "\n"
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_certificate_text(sealed)
        self.assertEqual(caught.exception.code, "WitnessViolation")

    def test_report_level_tamper_refused(self) -> None:
        good = copy.deepcopy(self.report)
        self.tool.verify_report(good, REPO)
        bad = copy.deepcopy(good)
        bad["cases"][0]["verified"]["derived_bound"] = "99/1"
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_report(bad, REPO)
        self.assertEqual(caught.exception.code, "DigestMismatch")
        bad = copy.deepcopy(good)
        bad["summary"]["certified"] = 7
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_report(bad, REPO)
        self.assertEqual(caught.exception.code, "IdentityMismatch")
        bad = copy.deepcopy(good)
        bad["fixture"]["sha256"] = "0" * 64
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.verify_report(bad, REPO)
        self.assertEqual(caught.exception.code, "DigestMismatch")
        bad = copy.deepcopy(good)
        bad["cases"][0]["certificate"] = bad["cases"][0]["certificate"].replace(
            "mu=i0 1/1", "mu=i0 -1/1"
        )
        with self.assertRaises(self.tool.Refusal):
            self.tool.verify_report(bad, REPO)

    # ------------------------------------------------------------------
    # Interoperation with native_arith_check.rs and path hygiene
    # ------------------------------------------------------------------

    def test_native_equality_certificate_interop(self) -> None:
        rustc = shutil.which("rustc")
        if rustc is None:
            self.skipTest("rustc is not available")
        with tempfile.TemporaryDirectory(prefix="t1111814_") as td:
            tmp = Path(td)
            native_bin = tmp / "native_arith_check"
            subprocess.run(
                [rustc, "--edition=2021", "-O", str(NATIVE), "-o", str(native_bin)],
                check=True,
                capture_output=True,
                text=True,
                timeout=300,
            )
            for case_id in ("folded_correction_carry", "barrett_relaxed_bound"):
                cert = self.entry_by_id[case_id]["certificate"]
                native_text = self.tool.native_equality_certificate(cert)
                self.assertTrue(native_text.startswith("tekmerion-native-arith-cert/v1\n"))
                path = tmp / f"{case_id}.native.cert"
                path.write_text(native_text, encoding="utf-8")
                result = subprocess.run(
                    [str(native_bin), "verify", str(path)],
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("VERIFIED kind=scaled-linear-identity", result.stdout)

    def test_forbidden_path_guard(self) -> None:
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.guard_path(Path("/tmp/example.ml"))
        self.assertEqual(caught.exception.code, "ForbiddenInputPath")
        with self.assertRaises(self.tool.Refusal) as caught:
            self.tool.guard_path(Path(".bench/s2n-bignum/x/proofs/foo.txt"))
        self.assertEqual(caught.exception.code, "ForbiddenInputPath")
        log = REPO / "research/axis-a/proof-consultations.jsonl"
        self.assertEqual(len(log.read_text(encoding="utf-8").splitlines()), 0)


if __name__ == "__main__":
    unittest.main()
