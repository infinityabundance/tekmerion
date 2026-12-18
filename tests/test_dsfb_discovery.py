#!/usr/bin/env python3
"""Deterministic tests for production DSFB obstruction-directed discovery
(T11.116.23 / XCII.744).

Compiles `tools/incremental_dsfb.rs` and `tools/native_arith_check.rs` with
`rustc` in a temporary directory, exercises the `discover` subcommand on the
committed synthetic restricted-typed-semantics fixture, independently replays
obstruction witnesses, semantic span certificates and the final exact
certificate in Python with exact rationals, checks relevance rejection,
refusal of unsound-but-relevant candidates, determinism, tampering and
adversarial/malformed inputs.  No HOL Light is run and no human proof path or
`.bench` proof tree is read.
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
TOOL = REPO / "tools" / "incremental_dsfb.rs"
NATIVE = REPO / "tools" / "native_arith_check.rs"
FIXTURES = REPO / "research" / "fixtures" / "dsfb-discovery"
SYSTEM = FIXTURES / "folded_correction.system"
SEMANTICS = FIXTURES / "folded_correction.semantics"
RELATIONSHIPS = FIXTURES / "folded_correction.relationships"
DIGEST_PREFIX = "digest=sha256:"


def parse_rat(token: str) -> Fraction:
    if "/" not in token:
        return Fraction(int(token))
    num, den = token.split("/")
    return Fraction(int(num), int(den))


def parse_form_tokens(tokens: list[str]) -> tuple[Fraction, dict[str, Fraction]]:
    if not tokens:
        raise ValueError("empty form")
    constant = parse_rat(tokens[0])
    terms: dict[str, Fraction] = {}
    for token in tokens[1:]:
        atom, rat = token.split("=", 1)
        terms[atom] = parse_rat(rat)
    return constant, terms


def parse_form_text(text: str) -> tuple[Fraction, dict[str, Fraction]]:
    return parse_form_tokens(text.split(" "))


def form_dot(v: dict[str, Fraction], form: tuple[Fraction, dict[str, Fraction]]) -> Fraction:
    constant, terms = form
    total = constant * v.get("const", Fraction(0))
    for atom, coeff in terms.items():
        total += coeff * v.get(atom, Fraction(0))
    return total


def scale_form(
    factor: Fraction, form: tuple[Fraction, dict[str, Fraction]]
) -> tuple[Fraction, dict[str, Fraction]]:
    constant, terms = form
    return factor * constant, {atom: coeff * factor for atom, coeff in terms.items()}


def add_forms(
    left: tuple[Fraction, dict[str, Fraction]],
    right: tuple[Fraction, dict[str, Fraction]],
) -> tuple[Fraction, dict[str, Fraction]]:
    constant = left[0] + right[0]
    terms = dict(left[1])
    for atom, coeff in right[1].items():
        terms[atom] = terms.get(atom, Fraction(0)) + coeff
    return constant, {atom: coeff for atom, coeff in terms.items() if coeff != 0}


def assert_forms_equal(
    testcase: unittest.TestCase,
    left: tuple[Fraction, dict[str, Fraction]],
    right: tuple[Fraction, dict[str, Fraction]],
) -> None:
    testcase.assertEqual(left[0], right[0], "constant mismatch")
    atoms = set(left[1]) | set(right[1])
    for atom in sorted(atoms):
        testcase.assertEqual(
            left[1].get(atom, Fraction(0)),
            right[1].get(atom, Fraction(0)),
            f"atom {atom}",
        )


def parse_system_forms(path: Path) -> tuple[
    tuple[Fraction, dict[str, Fraction]],
    list[tuple[Fraction, dict[str, Fraction]]],
]:
    lines = path.read_text(encoding="utf-8").splitlines()
    target = parse_form_tokens(lines[3].split(" ")[1:])
    facts = [
        parse_form_tokens(line.split(" ")[1:])
        for line in lines[4:]
        if line.startswith("fact=")
    ]
    return target, facts


def parse_semantics_facts(path: Path) -> list[tuple[Fraction, dict[str, Fraction]]]:
    lines = path.read_text(encoding="utf-8").splitlines()
    return [
        parse_form_tokens(line.split(" ")[1:])
        for line in lines
        if line.startswith("fact=")
    ]


def parse_witness(text: str) -> dict[str, Fraction]:
    body = text.split("v = ", 1)[1].split(" ; e^T v = ", 1)[0]
    if body == "0":
        return {}
    vector: dict[str, Fraction] = {}
    for token in body.split(" "):
        atom, rat = token.split("=", 1)
        vector[atom] = parse_rat(rat)
    return vector


def parse_certificate(text: str) -> dict:
    lines = text.splitlines()
    scale = parse_rat(lines[2].split("=", 1)[1])
    target = parse_form_tokens(lines[3].split(" ")[1:])
    facts = [
        parse_form_tokens(line.split(" ")[1:])
        for line in lines
        if line.startswith("fact=")
    ]
    coeffs = [
        int(line.split(" ", 1)[1])
        for line in lines
        if line.startswith("coeff=")
    ]
    digest = lines[-1].split(DIGEST_PREFIX, 1)[1]
    payload = text[: text.rfind(DIGEST_PREFIX)]
    return {
        "scale": scale,
        "target": target,
        "facts": facts,
        "coeffs": coeffs,
        "digest": digest,
        "payload": payload,
    }


class DsfbDiscoveryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        rustc = shutil.which("rustc")
        if rustc is None:
            raise unittest.SkipTest("rustc is not available")
        cls._tmp = tempfile.TemporaryDirectory(prefix="t1111623_")
        tmp = Path(cls._tmp.name)
        cls.tmpdir = tmp
        cls.binary = tmp / "incremental_dsfb"
        cls.native_binary = tmp / "native_arith_check"
        subprocess.run(
            [rustc, "--edition=2021", "-O", str(TOOL), "-o", str(cls.binary)],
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

    def run_discover(
        self,
        *args: str,
        system: Path = SYSTEM,
        semantics: Path = SEMANTICS,
        relationships: Path = RELATIONSHIPS,
        schedule: str = "cost",
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                str(self.binary),
                "discover",
                str(system),
                "--semantics",
                str(semantics),
                "--relationships",
                str(relationships),
                "--schedule",
                schedule,
                *args,
            ],
            capture_output=True,
            text=True,
            timeout=180,
        )

    def run_json(
        self,
        *args: str,
        system: Path = SYSTEM,
        semantics: Path = SEMANTICS,
        relationships: Path = RELATIONSHIPS,
        schedule: str = "cost",
    ) -> tuple[subprocess.CompletedProcess[str], dict]:
        result = self.run_discover(
            *args,
            system=system,
            semantics=semantics,
            relationships=relationships,
            schedule=schedule,
        )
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

    # -- Main discovered instance ------------------------------------------

    def test_discovery_instance_obstruction_validation_and_native_verification(self) -> None:
        cert_path = self.tmpdir / "folded_correction.cert"
        result, data = self.run_json("--out", str(cert_path), "--json")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(data["success"])
        self.assertFalse(data["initial_in_span"])
        self.assertIsNone(data["refusal"])
        self.assertEqual(data["semantics"]["source"], "synthetic-limb-fold-v1")
        self.assertEqual(data["semantics"]["facts"], 13)
        self.assertEqual(data["semantics"]["nonnegativity_witnesses"], 2)
        self.assertEqual(data["accepted"], ["c7", "c8", "c9", "c10", "c11"])
        self.assertEqual(data["removed_by_minimisation"], [])
        self.assertTrue(data["final"]["target_in_span"])
        self.assertTrue(data["final"]["required_each"])
        self.assertEqual(len(data["final"]["removal_witnesses"]), 5)

        # 1. Independently verify the exact initial obstruction witness:
        #    A v = 0 and e^T v = 1 over the base system.
        obstruction = data["initial_obstruction"]
        self.assertIsNotNone(obstruction)
        self.assertTrue(obstruction["exact_A_v_zero_and_e_dot_v_one"])
        target_form, base_forms = parse_system_forms(SYSTEM)
        witness = parse_witness(obstruction["witness"])
        for fact in base_forms:
            self.assertEqual(form_dot(witness, fact), 0, "A v = 0 failed")
        self.assertEqual(form_dot(witness, target_form), 1, "e^T v = 1 failed")

        # 2. Independently verify every adopted relationship is exactly
        #    entailed by the declared machine-semantics facts, using the
        #    tool-provided exact certificate coefficients.
        semantics_facts = parse_semantics_facts(SEMANTICS)
        kinds = {
            f"c{relationship['candidate']}": relationship["kind"]
            for relationship in data["relationships"]
        }
        self.assertEqual(
            kinds,
            {
                "c7": "carry_bound",
                "c8": "conditional_correction",
                "c9": "unit",
                "c10": "congruence",
                "c11": "carry_bound",
            },
        )
        candidate_by_id = {f"c{entry['candidate']}": entry for entry in data["candidates"]}
        for relationship in data["relationships"]:
            evidence = relationship["evidence"]
            self.assertTrue(evidence["identity_verified"])
            self.assertTrue(evidence["matrix_residual_verified"])
            self.assertEqual(evidence["semantics_facts"], 13)
            relation_form = parse_form_text(relationship["relation"])
            self.assertEqual(evidence["rank_facts"], evidence["rank_with_relation"])
            lhs = scale_form(parse_rat(evidence["scale"]), relation_form)
            rhs = (Fraction(0), {})
            self.assertEqual(len(evidence["mu"]), len(semantics_facts))
            for mu_token, fact in zip(evidence["mu"], semantics_facts):
                mu = Fraction(int(mu_token))
                rhs = add_forms(rhs, scale_form(mu, fact))
            assert_forms_equal(self, lhs, rhs)
            self.assertNotEqual(relationship["obstruction_dot"], "0/1")
            if relationship["kind"] == "carry_bound":
                self.assertIsNotNone(relationship["range_witness"])
                self.assertEqual(relationship["range_witness"]["lower"], "0/1")
            else:
                self.assertIsNone(relationship["range_witness"])

        # 3. Relevance rejection and refusal despite nonzero relevance.
        c0 = candidate_by_id["c0"]
        self.assertFalse(c0["validated"])
        self.assertEqual(c0["refusal"]["kind"], "false_under_facts")
        self.assertEqual(c0["first_obstruction_dot"], "1/1")
        self.assertEqual(c0["status"], "refused")
        self.assertEqual(candidate_by_id["c1"]["status"], "irrelevant")
        self.assertTrue(candidate_by_id["c1"]["validated"])
        self.assertEqual(candidate_by_id["c1"]["first_obstruction_dot"], "0/1")
        self.assertEqual(candidate_by_id["c2"]["status"], "irrelevant")
        self.assertTrue(candidate_by_id["c2"]["validated"])
        self.assertEqual(candidate_by_id["c2"]["first_obstruction_dot"], "0/1")
        expected_refusals = {
            "c3": "needs_nonnegativity_witness",
            "c4": "nonlinear_term",
            "c5": "needs_quotient_witness",
            "c6": "uncertified_recurrence",
            "c12": "needs_nonnegativity_witness",
            "c13": "invalid_candidate",
            "c14": "not_entailed",
        }
        for candidate_id, kind in expected_refusals.items():
            entry = candidate_by_id[candidate_id]
            self.assertFalse(entry["validated"], candidate_id)
            self.assertIsNotNone(entry["refusal"], candidate_id)
            self.assertEqual(entry["refusal"]["kind"], kind, candidate_id)
        self.assertEqual(candidate_by_id["c12"]["first_obstruction_dot"], "1/1")

        # Every step selects a nonzero-dot certified candidate; irrelevant
        # evaluations have exactly zero dot; refused candidates are visible.
        for step in data["steps"]:
            self.assertIsNotNone(step["selected"])
            self.assertNotEqual(step["selected_dot"], "0/1")
            for evaluation in step["evaluations"]:
                candidate_id = f"c{evaluation['candidate']}"
                if evaluation["outcome"] == "irrelevant":
                    self.assertEqual(evaluation["dot"], "0/1")
                if not candidate_by_id[candidate_id]["validated"]:
                    self.assertEqual(evaluation["outcome"], "refused")

        # 4. Independently verify each removal witness against the final
        #    certificate facts (base + all adopted relationships): removing
        #    one relationship leaves an exact obstruction witness.
        cert_text = cert_path.read_text(encoding="utf-8")
        cert = parse_certificate(cert_text)
        digest = hashlib.sha256(cert["payload"].encode("utf-8")).hexdigest()
        self.assertEqual(digest, cert["digest"])
        self.assertEqual(cert["digest"], data["certificate"]["digest"])
        relationship_forms = {
            relation["candidate"]: parse_form_text(relation["relation"])
            for relation in data["relationships"]
        }
        for item in data["final"]["removal_witnesses"]:
            candidate_index = int(item["candidate"][1:])
            removal_witness = parse_witness(item["witness"])
            self.assertEqual(form_dot(removal_witness, target_form), 1)
            relationship = next(
                relation
                for relation in data["relationships"]
                if relation["candidate"] == candidate_index
            )
            removed_form = parse_form_text(relationship["relation"])
            for fact in cert["facts"]:
                if fact == removed_form:
                    continue
                self.assertEqual(form_dot(removal_witness, fact), 0)

        # 5. Independently verify the final scaled identity from the emitted
        #    canonical certificate and then replay it with native_arith_check.
        lhs = scale_form(cert["scale"], cert["target"])
        rhs = (Fraction(0), {})
        self.assertEqual(len(cert["coeffs"]), len(cert["facts"]))
        for mu_int, fact in zip(cert["coeffs"], cert["facts"]):
            rhs = add_forms(rhs, scale_form(Fraction(mu_int), fact))
        assert_forms_equal(self, lhs, rhs)
        self.assertTrue(data["certificate"]["verified"])
        self.assertEqual(data["certificate"]["nonzero_coeffs"], 5)
        self.assertEqual(data["certificate"]["fact_count"], 7)
        native = self.run_native("verify", str(cert_path))
        self.assertEqual(native.returncode, 0, native.stderr)
        self.assertIn("VERIFIED", native.stdout)
        self.assertIn(f"digest={cert['digest']}", native.stdout)

        # Tampered certificate with a re-sealed digest is rejected by the
        # independent native verifier.
        tampered_payload = (
            cert["payload"].replace("coeff=f2 1\n", "coeff=f2 2\n", 1)
        )
        self.assertNotEqual(tampered_payload, cert["payload"])
        tampered_digest = hashlib.sha256(tampered_payload.encode("utf-8")).hexdigest()
        tampered_path = self.write(
            "tampered.cert", f"{tampered_payload}{DIGEST_PREFIX}{tampered_digest}\n"
        )
        tampered = self.run_native("verify", str(tampered_path))
        self.assertNotEqual(tampered.returncode, 0)
        self.assertIn("REFUSED", tampered.stderr)

    # -- Determinism and schedule ------------------------------------------

    def test_discovery_output_and_certificate_are_deterministic(self) -> None:
        first_cert = self.tmpdir / "first.cert"
        second_cert = self.tmpdir / "second.cert"
        first = self.run_discover("--out", str(first_cert), "--json")
        second = self.run_discover("--out", str(second_cert), "--json")
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(first.stdout, second.stdout)
        self.assertEqual(first_cert.read_bytes(), second_cert.read_bytes())
        for schedule in ("input", "cost", "effect", "ratio"):
            with self.subTest(schedule=schedule):
                result, data = self.run_json("--json", schedule=schedule)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue(data["success"])
                self.assertEqual(data["accepted"], ["c7", "c8", "c9", "c10", "c11"])
                self.assertTrue(data["final"]["required_each"])

    # -- Only unsound/relevant candidate is refused, obstruction remains ----

    def test_unsound_candidate_with_nonzero_relevance_is_refused_and_obstructed(self) -> None:
        relationships = self.write(
            "unsound_only.relationships",
            "tekmerion-dsfb-relationships/v1\n"
            "claim=obstruction-directed-relationship-candidates\n"
            "count=2\n"
            "relationship=c0 cost=1 source=synthetic-limb-fold-v1 kind=unit atom=c\n"
            "relationship=c1 cost=1 source=synthetic-limb-fold-v1 kind=unit atom=ghost\n",
        )
        cert_path = self.tmpdir / "no_cert.cert"
        result, data = self.run_json(
            "--out", str(cert_path), "--json", relationships=relationships
        )
        self.assertEqual(result.returncode, 1)
        self.assertFalse(data["success"])
        self.assertFalse(data["initial_in_span"])
        self.assertIsNone(data["certificate"])
        self.assertFalse(cert_path.exists())
        self.assertEqual(data["refusal"]["kind"], "obstructed")
        self.assertIn("v =", data["refusal"]["message"])
        self.assertEqual(data["accepted"], [])
        candidates = {f"c{entry['candidate']}": entry for entry in data["candidates"]}
        self.assertEqual(candidates["c0"]["refusal"]["kind"], "false_under_facts")
        self.assertEqual(candidates["c0"]["first_obstruction_dot"], "1/1")
        self.assertEqual(candidates["c1"]["status"], "irrelevant")
        self.assertEqual(candidates["c1"]["first_obstruction_dot"], "0/1")
        last_step = data["steps"][-1]
        self.assertIsNone(last_step["selected"])
        outcomes = {
            evaluation["candidate"]: (evaluation["outcome"], evaluation["dot"])
            for evaluation in last_step["evaluations"]
        }
        self.assertEqual(outcomes[0], ("refused", "1/1"))
        self.assertEqual(outcomes[1], ("irrelevant", "0/1"))

    # -- Adversarial / malformed inputs -----------------------------------

    def test_adversarial_malformed_inputs_are_refused(self) -> None:
        good_semantics = SEMANTICS.read_text(encoding="utf-8")
        good_relationships = RELATIONSHIPS.read_text(encoding="utf-8")
        good_system = SYSTEM.read_text(encoding="utf-8")

        bad_semantics = {
            "crlf": good_semantics.replace("\n", "\r\n"),
            "missing_newline": good_semantics.rstrip("\n"),
            "bad_header": good_semantics.replace(
                "tekmerion-dsfb-semantics/v1", "tekmerion-dsfb-semantics/v2", 1
            ),
            "bad_claim": good_semantics.replace(
                "claim=declared-machine-semantics", "claim=other", 1
            ),
            "bad_source": good_semantics.replace(
                "source=synthetic-limb-fold-v1", "source=bad source", 1
            ),
            "fact_count_mismatch": good_semantics.replace("facts=13", "facts=14", 1),
            "nonneg_count_mismatch": good_semantics.replace("nonneg=2", "nonneg=1", 1),
            "bad_fact_id": good_semantics.replace("fact=s0", "fact=s1", 1),
            "unsorted_atoms": good_semantics.replace(
                "fact=s0 -7/1 c=1/1 x_c=1/1",
                "fact=s0 -7/1 x_c=1/1 c=1/1",
                1,
            ),
            "noncanonical_rat": good_semantics.replace("lower=0/1", "lower=0/2", 1),
            "negative_zero": good_semantics.replace("0/1 d=1/1", "-0/1 d=1/1", 1),
            "duplicate_nonneg": good_semantics.replace(
                "nonneg=n1 atom=qr lower=0/1 source=quotient_range",
                "nonneg=n1 atom=cr lower=1/1 source=quotient_range",
                1,
            ),
            "bad_nonneg_id": good_semantics.replace("nonneg=n1", "nonneg=n2", 1),
            "tab_whitespace": good_semantics.replace(
                "nonneg=n0 atom=cr", "nonneg=n0\tatom=cr", 1
            ),
            "inconsistent_facts": (
                "tekmerion-dsfb-semantics/v1\n"
                "claim=declared-machine-semantics\n"
                "source=inconsistent\n"
                "facts=2\n"
                "fact=s0 -1/1 x=1/1\n"
                "fact=s1 0/1 x=1/1\n"
                "nonneg=0\n"
            ),
        }
        bad_relationships = {
            "crlf": good_relationships.replace("\n", "\r\n"),
            "missing_newline": good_relationships.rstrip("\n"),
            "bad_header": good_relationships.replace(
                "tekmerion-dsfb-relationships/v1",
                "tekmerion-dsfb-relationships/v2",
                1,
            ),
            "bad_claim": good_relationships.replace(
                "claim=obstruction-directed-relationship-candidates",
                "claim=other",
                1,
            ),
            "count_mismatch": good_relationships.replace("count=15", "count=14", 1),
            "bad_id": good_relationships.replace("relationship=c0", "relationship=c1", 1),
            "zero_cost": good_relationships.replace("c0 cost=1", "c0 cost=0", 1),
            "leading_zero_cost": good_relationships.replace("c0 cost=1", "c0 cost=01", 1),
            "missing_field": good_relationships.replace(
                "kind=unit atom=c", "kind=unit", 1
            ),
            "trailing_field": good_relationships.replace(
                "kind=unit atom=c", "kind=unit atom=c extra=1", 1
            ),
            "unknown_kind": good_relationships.replace("kind=unit atom=c", "kind=mystery atom=c", 1),
            "bad_atom": good_relationships.replace("kind=unit atom=c", "kind=unit atom=1bad", 1),
            "bad_rational": good_relationships.replace("modulus=11/1", "modulus=11/0", 1),
            "noncanonical_rational": good_relationships.replace("modulus=11/1", "modulus=22/2", 1),
            "duplicate_space": good_relationships.replace("cost=1 source", "cost=1  source", 1),
        }
        good_semantics_path = self.write("good.semantics", good_semantics)
        good_relationships_path = self.write("good.relationships", good_relationships)
        good_system_path = self.write("good.system", good_system)

        for name, text in bad_semantics.items():
            with self.subTest(bad_semantics=name):
                path = self.write(f"bad_{name}.semantics", text)
                result = self.run_discover(
                    "--json",
                    system=good_system_path,
                    semantics=path,
                    relationships=good_relationships_path,
                )
                self.assertNotEqual(result.returncode, 0, name)
                self.assertIn("REFUSED", result.stderr, name)
        for name, text in bad_relationships.items():
            with self.subTest(bad_relationships=name):
                path = self.write(f"bad_{name}.relationships", text)
                result = self.run_discover(
                    "--json",
                    system=good_system_path,
                    semantics=good_semantics_path,
                    relationships=path,
                )
                self.assertNotEqual(result.returncode, 0, name)
                self.assertIn("REFUSED", result.stderr, name)

        missing_file = self.run_discover(
            "--json",
            system=self.tmpdir / "missing.system",
            semantics=SEMANTICS,
            relationships=RELATIONSHIPS,
        )
        self.assertNotEqual(missing_file.returncode, 0)
        self.assertIn("REFUSED", missing_file.stderr)

        missing_semantics = subprocess.run(
            [str(self.binary), "discover", str(SYSTEM), "--relationships", str(RELATIONSHIPS)],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertNotEqual(missing_semantics.returncode, 0)
        self.assertIn("REFUSED", missing_semantics.stderr)

        unknown_schedule = self.run_discover("--json", schedule="nope")
        self.assertNotEqual(unknown_schedule.returncode, 0)
        self.assertIn("REFUSED", unknown_schedule.stderr)

        budget = self.run_json("--max-steps", "1", "--json")
        self.assertEqual(budget[0].returncode, 1)
        self.assertFalse(budget[1]["success"])
        self.assertEqual(budget[1]["refusal"]["kind"], "exhausted")
        self.assertIsNone(budget[1]["certificate"])


if __name__ == "__main__":
    unittest.main()
