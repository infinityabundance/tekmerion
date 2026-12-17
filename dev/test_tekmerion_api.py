#!/usr/bin/env python3
"""Tests for tools/tekmerion_api.py (P1.2 / T11.86.6).

The tests drive the shipped CLI exactly as an external agent would: every
response must be one JSON document with the fixed envelope, an exact exit code
and no traceback.  The real committed claims, failure store, withholding
protocol and coverage summary are used; throwaway repositories under
``tempfile`` exercise malformed input.

Standard library only.  No network, no cargo, no HOL.

Run with:
    python3 -m unittest dev/test_tekmerion_api.py -v
"""

from __future__ import annotations

import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "tekmerion_api.py"
CLAIMS = REPO_ROOT / "research" / "assessments" / "claims"
X86_CLAIM = CLAIMS / "x86-bignum-madd-checked.claim.json"
VARIANT_CLAIM = CLAIMS / "variant-a-generalises.claim.json"

VARIANT_EVENT = "317fe20b63c467839e3ca8013d21d1434dcc20007fc45c9d770c58c7b06ac5b6"
REFUSAL_EVENT = "05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc"
SUPERSEDED_BASE = "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT"


def load_tool():
    spec = importlib.util.spec_from_file_location("tekmerion_api_under_test", TOOL)
    assert spec is not None
    assert spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


API = load_tool()


def run_api(*args: str, repo: Path = REPO_ROOT) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), "--repo", str(repo), *args],
        capture_output=True,
        text=True,
        check=False,
    )


def response(proc: subprocess.CompletedProcess) -> dict:
    try:
        body = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:  # pragma: no cover - assertion aid
        raise AssertionError(
            f"stdout is not one JSON document: {exc}\nstdout={proc.stdout!r}\n"
            f"stderr={proc.stderr!r}"
        ) from exc
    assert isinstance(body, dict), body
    return body


def canonical(value: dict) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


class EnvelopeContract(unittest.TestCase):
    """Shared assertions: every response satisfies the envelope contract."""

    def assert_envelope(self, proc: subprocess.CompletedProcess) -> dict:
        self.assertNotIn("Traceback", proc.stdout, proc.stdout)
        self.assertNotIn("Traceback", proc.stderr, proc.stderr)
        body = response(proc)
        self.assertEqual(body["schema"], "tekmerion.api-response/1")
        self.assertEqual(body["api_version"], API.API_VERSION)
        for key in ("operation", "ok", "status", "result", "error"):
            self.assertIn(key, body)
        self.assertIsInstance(body["ok"], bool)
        self.assertIn(body["status"], ("ok", "not-established", "refused", "error"))
        self.assertEqual(
            API.validate_instance(body, API.SCHEMAS["api-response"]),
            [],
            body,
        )
        self.assertIs(body["trust_boundary"]["production_service"], False)
        self.assertIs(body["trust_boundary"]["network"], False)
        self.assertIs(body["trust_boundary"]["mutates_repository"], False)
        self.assertIs(body["trust_boundary"]["suggestions_are_evidence"], False)
        if body["error"] is not None:
            self.assertIn(
                body["error"]["code"],
                ("unknown-operation", "invalid-input", "not-found", "refused", "internal"),
            )
            self.assertIsInstance(body["error"]["message"], str)
            self.assertIs(body["error"]["retryable"], False)
            self.assertIs(body["ok"], False)
        else:
            self.assertIs(body["ok"], True)
        return body


class CapabilityTest(EnvelopeContract):
    def test_capabilities_lists_every_operation(self) -> None:
        proc = run_api("capabilities", "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["operation"], "capabilities")
        names = [row["name"] for row in body["result"]["operations"]]
        self.assertEqual(names, sorted(API.OPERATIONS))
        self.assertEqual(
            names,
            [
                "capabilities",
                "certificate.synthesize",
                "claim.assess",
                "coverage.summary",
                "evidence.status",
                "failure.graph",
                "failure.list",
                "failure.negative",
                "failure.show",
                "obstruction.analyze",
                "proof.adjudicate",
                "proof.check",
                "verification.diagnostics",
                "withholding.status",
            ],
        )
        for row in body["result"]["operations"]:
            self.assertIs(row["mutating"], False)
            self.assertIs(row["idempotent"], True)
        self.assertEqual(
            body["result"]["error_codes"],
            sorted(API.ERROR_EXIT),
        )
        self.assertEqual(body["result"]["exit_codes"]["70"], "internal")
        self.assertIn("claim_assessment", body["result"]["authority"])

    def test_schema_files_match_the_embedded_schemas(self) -> None:
        for key, relative in API.SCHEMA_PATHS.items():
            path = REPO_ROOT / relative
            self.assertTrue(path.is_file(), relative)
            self.assertEqual(
                json.loads(path.read_text(encoding="utf-8")),
                API.SCHEMAS[key],
                relative,
            )

    def test_capability_schema_rows_are_present_and_canonical(self) -> None:
        body = response(run_api("capabilities"))
        rows = {row["key"]: row for row in body["result"]["schemas"]}
        self.assertEqual(set(rows), set(API.SCHEMAS))
        for key, row in rows.items():
            self.assertTrue(row["present"], key)
            self.assertTrue(row["matches_canonical"], key)
            self.assertRegex(row["sha256"], r"^[0-9a-f]{64}$")


class ClaimTest(EnvelopeContract):
    def test_x86_checked_claim_is_stale_at_current_tree(self) -> None:
        proc = run_api(
            "claim.assess",
            "--claim",
            "research/assessments/claims/x86-bignum-madd-checked.claim.json",
        )
        # The referenced construction record changed after the claim was written,
        # so the shipped assessor returns STALE (not ESTABLISHED).
        self.assertEqual(proc.returncode, 1, proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["status"], "not-established")
        result = body["result"]
        self.assertEqual(result["status"], "STALE")
        self.assertEqual(result["validated_roles"], ["evidence_bundle"])
        self.assertIs(result["assessment"]["statement_is_authority"], False)
        self.assertGreaterEqual(len(result["residual"]), 1)
        residual = result["residual"][0]
        self.assertEqual(residual["class"], "MissingEvidence")
        self.assertEqual(residual["kind"], "construction_record")
        self.assertEqual(residual["reason"], "digest_mismatch")
        for item in result["suggestions"]:
            self.assertEqual(item["label"], "suggestion")
            self.assertIs(item["is_evidence"], False)
            self.assertIs(item["admitted"], False)
            self.assertIs(item["checked"], False)
        self.assertEqual(
            result["promotion"]["suggestions_total"], len(result["suggestions"])
        )
        self.assertEqual(result["promotion"]["suggestions_admitted"], 0)
        self.assertEqual(result["promotion"]["suggestions_checked"], 0)
        self.assertEqual(result["promotion"]["evidence_from_suggestions"], False)
        self.assertRegex(result["claim"]["sha256"], r"^[0-9a-f]{64}$")
        self.assertEqual(
            result["claim"]["path"],
            "research/assessments/claims/x86-bignum-madd-checked.claim.json",
        )

    def test_variant_a_stays_unresolved_without_kernel_evidence(self) -> None:
        proc = run_api(
            "claim.assess",
            "--claim",
            "research/assessments/claims/variant-a-generalises.claim.json",
        )
        self.assertEqual(proc.returncode, 1, proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["status"], "not-established")
        result = body["result"]
        self.assertEqual(result["status"], "UNRESOLVED")
        self.assertEqual(result["validated_roles"], ["variant_a_transfer"])
        self.assertNotIn("variant_a_kernel_verdict", result["validated_roles"])

        kernel = next(
            row for row in result["assessment"]["required"]
            if row["role"] == "variant_a_kernel_verdict"
        )
        self.assertNotEqual(kernel["state"], "validated")
        self.assertIn("no-checked-verdict", kernel["detail"])

        residual_classes = {row["class"] for row in result["residual"]}
        self.assertIn("MissingEvidence", residual_classes)
        self.assertIn("MissingMechanism", residual_classes)
        missing = next(
            row for row in result["residual"]
            if row["class"] == "MissingEvidence"
        )
        self.assertEqual(missing["role"], "variant_a_kernel_verdict")
        self.assertEqual(missing["reason"], "no-checked-verdict")
        mechanism = next(
            row for row in result["residual"]
            if row["class"] == "MissingMechanism"
        )
        self.assertEqual(mechanism["transition"], "generalises")
        self.assertIs(result["assessment"]["mechanism"]["supported"], False)

        # No suggestion may be promoted to evidence.
        self.assertGreaterEqual(len(result["suggestions"]), 1)
        for item in result["suggestions"]:
            self.assertEqual(item["label"], "suggestion")
            self.assertEqual(item["status"], "suggestion")
            self.assertIs(item["is_evidence"], False)
            self.assertIs(item["admitted"], False)
            self.assertIs(item["checked"], False)
        self.assertEqual(result["promotion"]["suggestions_total"], len(result["suggestions"]))
        self.assertEqual(result["promotion"]["suggestions_admitted"], 0)
        self.assertEqual(result["promotion"]["suggestions_checked"], 0)
        self.assertIs(result["promotion"]["evidence_from_suggestions"], False)

    def test_missing_claim_file_is_not_found(self) -> None:
        proc = run_api(
            "claim.assess",
            "--claim",
            "research/assessments/claims/absent.claim.json",
        )
        self.assertEqual(proc.returncode, 3, proc.stdout + proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["error"]["code"], "not-found")
        self.assertIsNone(body["result"])

    def test_malformed_claim_json_is_invalid_input(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-bad-"))
        try:
            claims = tmp / "research" / "assessments" / "claims"
            claims.mkdir(parents=True)
            (claims / "bad.claim.json").write_text("{not json", encoding="utf-8")
            proc = run_api(
                "claim.assess",
                "--claim",
                "research/assessments/claims/bad.claim.json",
                repo=tmp,
            )
            self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
            body = self.assert_envelope(proc)
            self.assertEqual(body["error"]["code"], "invalid-input")
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def test_absolute_and_parent_paths_are_refused(self) -> None:
        absolute = run_api("claim.assess", "--claim", str(X86_CLAIM))
        self.assertEqual(absolute.returncode, 5, absolute.stdout + absolute.stderr)
        body = self.assert_envelope(absolute)
        self.assertEqual(body["error"]["code"], "refused")
        self.assertEqual(body["error"]["detail"]["reason"], "absolute-path")

        traversal = run_api(
            "claim.assess",
            "--claim",
            "../../etc/passwd",
        )
        self.assertEqual(traversal.returncode, 5, traversal.stdout + traversal.stderr)
        body = self.assert_envelope(traversal)
        self.assertEqual(body["error"]["code"], "refused")
        self.assertEqual(body["error"]["detail"]["reason"], "parent-traversal")

    def test_output_is_canonical_json(self) -> None:
        proc = run_api(
            "claim.assess",
            "--claim",
            "research/assessments/claims/x86-bignum-madd-checked.claim.json",
        )
        body = response(proc)
        self.assertEqual(proc.stdout.strip(), canonical(body))
        self.assertEqual(json.loads(proc.stdout), body)


class EvidenceStatusTest(EnvelopeContract):
    def test_x86_task_aggregates_checked_evidence_and_unresolved_claim(self) -> None:
        proc = run_api(
            "evidence.status",
            "--task",
            "x86.bignum_madd.BIGNUM_MADD_CORRECT",
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(result["task"], "x86.bignum_madd.BIGNUM_MADD_CORRECT")
        # At the current tree the checked claim is STALE (construction record
        # digest mismatch) and the variant-A claim is UNRESOLVED, so the
        # aggregate is unresolved and neither claim is hidden.
        self.assertEqual(result["status"], "unresolved")
        self.assertEqual(result["coverage"]["status"], "official_accepted")
        self.assertEqual(result["coverage"]["arch"], "x86")
        self.assertEqual(result["evidence_bundle"]["verdict_status"], "checked")
        self.assertIs(result["evidence_bundle"]["admitted"], False)

        claims = {row["id"]: row for row in result["claims"]}
        self.assertEqual(claims["x86-bignum-madd-checked"]["status"], "STALE")
        self.assertEqual(claims["variant-a-generalises"]["status"], "UNRESOLVED")
        self.assertEqual(result["established_claims"], [])
        self.assertEqual(
            result["unresolved_claims"],
            ["variant-a-generalises", "x86-bignum-madd-checked"],
        )

        failure_ids = {row["id"] for row in result["failures"]}
        self.assertIn(VARIANT_EVENT, failure_ids)
        self.assertTrue(result["notes"])

    def test_unknown_task_is_uncovered_not_a_crash(self) -> None:
        proc = run_api("evidence.status", "--task", "x86.no_such_task.NO_SUCH_THEOREM")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["result"]["status"], "uncovered")
        self.assertIsNone(body["result"]["coverage"])
        self.assertEqual(body["result"]["claims"], [])

    def test_task_validation_rejects_path_shapes(self) -> None:
        proc = run_api("evidence.status", "--task", "../etc/passwd")
        self.assertEqual(proc.returncode, 5, proc.stdout + proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["error"]["code"], "refused")

        proc = run_api("evidence.status", "--task", "not-a-task")
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["error"]["code"], "invalid-input")

    def test_reads_are_idempotent(self) -> None:
        first = run_api("evidence.status", "--task", "x86.bignum_madd.BIGNUM_MADD_CORRECT")
        second = run_api("evidence.status", "--task", "x86.bignum_madd.BIGNUM_MADD_CORRECT")
        self.assertEqual(first.stdout, second.stdout)
        self.assertEqual(first.returncode, second.returncode)

    def test_superseded_refusal_is_not_current(self) -> None:
        proc = run_api(
            "evidence.status",
            "--task",
            "x86.bignum_madd.BIGNUM_MADD_CORRECT",
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]

        refusal = f"{SUPERSEDED_BASE}/refusal.json"
        observation = f"{SUPERSEDED_BASE}/observation.json"
        bound = f"{SUPERSEDED_BASE}/bound-observation.json"

        # The historical refusal is present but explicitly superseded.
        superseded = {row["path"]: row for row in result["superseded"]}
        self.assertIn(refusal, superseded)
        self.assertIn(
            "the observation path now admits",
            " ".join(superseded[refusal]["reasons"]),
        )

        # The current effective record names the superseding observations, never
        # the refusal.
        current = {row["path"] for row in result["current_effective"]}
        self.assertIn(observation, current)
        self.assertIn(bound, current)
        self.assertNotIn(refusal, current)

        # The failure listing keeps the event but marks it superseded.
        failures = {row["id"]: row for row in result["failures"]}
        self.assertIn(REFUSAL_EVENT, failures)
        self.assertEqual(failures[REFUSAL_EVENT]["effective_status"], "superseded")
        self.assertTrue(failures[REFUSAL_EVENT]["superseded_by"])


class FailureStoreTest(EnvelopeContract):
    def test_list_is_deterministic_and_complete(self) -> None:
        proc = run_api("failure.list")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(result["view"], "list")
        ids = [row["id"] for row in result["events"]]
        self.assertEqual(ids, sorted(ids))
        # The committed index is the authority for how many records exist, so
        # the expected counts are derived from it, not hardcoded.
        committed = json.loads(
            (REPO_ROOT / "research" / "failures" / "index.json").read_text(
                encoding="utf-8"
            )
        )["counts"]
        self.assertEqual(len(ids), committed["events"])
        self.assertEqual(result["counts"]["events"], committed["events"])
        self.assertEqual(result["counts"]["diagnoses"], committed["diagnoses"])
        self.assertEqual(result["counts"]["links"], committed["links"])
        self.assertEqual(
            result["counts"]["negative_knowledge"],
            committed["negative_knowledge"],
        )
        self.assertEqual(
            result["counts"]["logical_refutations"],
            committed["logical_refutations"],
        )
        variant = next(row for row in result["events"] if row["id"] == VARIANT_EVENT)
        self.assertEqual(variant["outcome_type"], "backend_exception")
        self.assertEqual(variant["epistemic_category"], "implementation-fault")
        self.assertIs(variant["logical_invalidity"], False)

        again = run_api("failure.list")
        self.assertEqual(proc.stdout, again.stdout)

    def test_show_full_id_and_unique_prefix(self) -> None:
        for selector in (VARIANT_EVENT, "317fe20b63c4"):
            proc = run_api("failure.show", "--id", selector)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            body = self.assert_envelope(proc)
            result = body["result"]
            self.assertEqual(result["view"], "show")
            self.assertEqual(result["id"], VARIANT_EVENT)
            self.assertEqual(result["event"]["id"], VARIANT_EVENT)
            self.assertEqual(result["event"]["outcome"]["type"], "backend_exception")
            self.assertIs(result["event"]["epistemic"]["logical_invalidity"], False)
            self.assertEqual(result["counts"], {
                "diagnoses": 2,
                "links": 2,
                "negative_knowledge": 1,
            })
            self.assertGreaterEqual(len(result["next_actions"]), 1)
            for action in result["next_actions"]:
                self.assertEqual(action["label"], "suggestion")
                self.assertIs(action["admitted"], False)
                self.assertIs(action["checked"], False)
                self.assertIs(action["is_evidence"], False)

    def test_show_positional_id_matches_flag_form(self) -> None:
        flagged = run_api("failure.show", "--id", "317fe20b63c4")
        positional = run_api("failure.show", "317fe20b63c4")
        self.assertEqual(flagged.returncode, 0, flagged.stderr)
        self.assertEqual(positional.returncode, 0, positional.stderr)
        self.assertEqual(flagged.stdout, positional.stdout)

    def test_show_missing_and_ambiguous_ids(self) -> None:
        missing = run_api("failure.show", "--id", "ffffffffffff")
        self.assertEqual(missing.returncode, 3, missing.stdout + missing.stderr)
        body = self.assert_envelope(missing)
        self.assertEqual(body["error"]["code"], "not-found")

        ambiguous = run_api("failure.show", "--id", "0")
        self.assertEqual(ambiguous.returncode, 2, ambiguous.stdout + ambiguous.stderr)
        body = self.assert_envelope(ambiguous)
        self.assertEqual(body["error"]["code"], "invalid-input")
        self.assertGreater(len(body["error"]["detail"]["matches"]), 1)

    def test_graph(self) -> None:
        proc = run_api("failure.graph")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(result["view"], "graph")
        keys = [(edge["from"], edge["kind"], edge["to"]) for edge in result["edges"]]
        self.assertEqual(keys, sorted(keys))
        committed = json.loads(
            (REPO_ROOT / "research" / "failures" / "index.json").read_text(
                encoding="utf-8"
            )
        )["counts"]
        self.assertEqual(result["counts"], {
            "links": committed["links"],
            "links_established": committed["links_established"],
            "links_hypothesis": committed["links_hypothesis"],
        })
        for edge in result["edges"]:
            self.assertIn(edge["status"], ("hypothesis", "established"))
            self.assertIsInstance(edge["meaning"], str)

    def test_negative_knowledge_never_excludes(self) -> None:
        proc = run_api("failure.negative")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(result["view"], "negative")
        rows = result["negative_knowledge"]
        self.assertEqual(len(rows), 3)
        self.assertEqual(result["counts"]["certified_impossibilities"], 0)
        self.assertEqual(result["counts"]["empirical_strategy_failures"], 3)
        for row in rows:
            self.assertEqual(row["authority"], "empirical_strategy_failure")
            self.assertIs(row["may_exclude"], False)
            self.assertIsNone(row["excluding_entry"])


class WithholdingAndCoverageTest(EnvelopeContract):
    def test_withholding_defined_with_pilot_records(self) -> None:
        proc = run_api("withholding.status")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(result["protocol"], "target-proof-withholding")
        # The committed protocol now carries pilot records; the state and its
        # count are asserted explicitly so a silent change is visible.
        expected_status = "defined-with-pilot-records"
        self.assertEqual(
            result["declared_status"],
            expected_status,
            f"expected withholding status {expected_status!r}, got "
            f"{result['declared_status']!r}",
        )
        self.assertEqual(
            result["record_count"],
            12,
            f"expected 12 withheld records for {expected_status!r}, got "
            f"{result['record_count']}",
        )
        self.assertEqual(result["accepted"], 12)
        self.assertIs(result["validator"]["ok"], True)
        self.assertEqual(result["validator"]["exit"], 0)
        self.assertIn("accepted", result["interpretation"])

    def test_coverage_summary(self) -> None:
        proc = run_api("coverage.summary")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(result["status"], "consistent")
        self.assertEqual(result["summary"]["total"], 898)
        self.assertEqual(result["summary"]["official_accepted"], 279)
        self.assertEqual(result["summary"]["unsupported"], 619)
        self.assertEqual(set(result["summary"]["by_arch"]), {"arm", "x86"})
        for check, ok in result["consistency"].items():
            self.assertIs(ok, True, check)
        self.assertRegex(result["sha256"], r"^[0-9a-f]{64}$")


class ErrorContractTest(EnvelopeContract):
    def test_unknown_operation(self) -> None:
        proc = run_api("does.not.exist")
        self.assertEqual(proc.returncode, 4, proc.stdout + proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["operation"], "does.not.exist")
        self.assertEqual(body["error"]["code"], "unknown-operation")
        self.assertIn("known_operations", body["error"]["detail"])

    def test_missing_operation_and_arguments(self) -> None:
        proc = run_api()
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["error"]["code"], "invalid-input")

        proc = run_api("evidence.status")
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
        self.assertEqual(response(proc)["error"]["code"], "invalid-input")

        proc = run_api("claim.assess")
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
        self.assertEqual(response(proc)["error"]["code"], "invalid-input")

    def test_unknown_option_and_duplicate_argument(self) -> None:
        proc = run_api("capabilities", "--wat")
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
        self.assertEqual(response(proc)["error"]["code"], "invalid-input")

        proc = run_api(
            "claim.assess",
            "--claim",
            "research/assessments/claims/x86-bignum-madd-checked.claim.json",
            "--claim",
            "research/assessments/claims/variant-a-generalises.claim.json",
        )
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
        self.assertEqual(response(proc)["error"]["code"], "invalid-input")

    def test_no_traceback_leakage_across_error_classes(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-trace-"))
        try:
            claims = tmp / "research" / "assessments" / "claims"
            claims.mkdir(parents=True)
            (claims / "bad.claim.json").write_text("[1, 2,", encoding="utf-8")
            invocations = [
                ("does.not.exist",),
                ("evidence.status",),
                ("claim.assess", "--claim", "research/assessments/claims/nope.json"),
                (
                    "claim.assess",
                    "--repo",
                    str(tmp),
                    "--claim",
                    "research/assessments/claims/bad.claim.json",
                ),
                ("claim.assess", "--claim", "/etc/passwd"),
                ("failure.show", "--id", "0"),
            ]
            for args in invocations:
                if "--repo" in args:
                    proc = subprocess.run(
                        [sys.executable, str(TOOL), *args],
                        capture_output=True,
                        text=True,
                        check=False,
                    )
                else:
                    proc = run_api(*args)
                combined = proc.stdout + proc.stderr
                self.assertNotIn("Traceback", combined, args)
                self.assertNotIn("File \"", combined, args)
                body = response(proc)
                self.assertIs(body["ok"], False)
                self.assertIsNotNone(body["error"])
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def test_every_success_response_satisfies_its_schema(self) -> None:
        invocations = {
            "capabilities": ("capabilities",),
            "claim.assess": (
                "claim.assess",
                "--claim",
                "research/assessments/claims/x86-bignum-madd-checked.claim.json",
            ),
            "evidence.status": (
                "evidence.status",
                "--task",
                "x86.bignum_madd.BIGNUM_MADD_CORRECT",
            ),
            "failure.list": ("failure.list",),
            "failure.show": ("failure.show", "--id", VARIANT_EVENT),
            "failure.graph": ("failure.graph",),
            "failure.negative": ("failure.negative",),
            "withholding.status": ("withholding.status",),
            "coverage.summary": ("coverage.summary",),
            "proof.check": (
                "proof.check",
                "--cert",
                "tests/fixtures/native/add_comm_8.cert",
            ),
            "proof.adjudicate": (
                "proof.adjudicate",
                "--answer",
                "tests/fixtures/api/adjudicate.answer.txt",
                "--transcript",
                "tests/fixtures/api/adjudicate.transcript.txt",
                "--exit-code",
                "0",
                "--theorem",
                "BIGNUM_ADD_CORRECT",
                "--conclusion-sha256",
                "1111111111111111111111111111111111111111111111111111111111111111",
                "--object-sha256",
                "2222222222222222222222222222222222222222222222222222222222222222",
            ),
            "certificate.synthesize": ("certificate.synthesize",),
            "obstruction.analyze": (
                "obstruction.analyze",
                "--claim",
                "research/assessments/claims/variant-a-generalises.claim.json",
            ),
            "verification.diagnostics": ("verification.diagnostics",),
        }
        schema_for = {
            "capabilities": "capabilities-result",
            "claim.assess": "claim-assessment-result",
            "evidence.status": "evidence-status-result",
            "failure.list": "failure-result",
            "failure.show": "failure-result",
            "failure.graph": "failure-result",
            "failure.negative": "failure-result",
            "withholding.status": "withholding-status-result",
            "coverage.summary": "coverage-summary-result",
            "proof.check": "proof-check-result",
            "proof.adjudicate": "proof-adjudicate-result",
            "certificate.synthesize": "certificate-synthesis-result",
            "obstruction.analyze": "obstruction-analysis-result",
            "verification.diagnostics": "verification-diagnostics-result",
        }
        for operation, args in invocations.items():
            proc = run_api(*args)
            self.assertIn(proc.returncode, (0, 1), proc.stdout + proc.stderr)
            body = self.assert_envelope(proc)
            self.assertEqual(
                API.validate_instance(body["result"], API.SCHEMAS[schema_for[operation]]),
                [],
                operation,
            )


if __name__ == "__main__":
    unittest.main(verbosity=2)
