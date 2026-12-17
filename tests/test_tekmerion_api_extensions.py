#!/usr/bin/env python3
"""Tests for the T11.113.3 (XCII.711) reference-API capability exposure.

Focused tests for the five operations added in API 1.2.0:

* ``proof.check``
* ``proof.adjudicate``
* ``certificate.synthesize``
* ``obstruction.analyze``
* ``verification.diagnostics``

Standard library only.  No network, no cargo, no HOL.  Shipped binaries under
``target/debug`` are invoked through the API; malformed-input and subprocess
failure paths use throwaway ``tempfile`` repositories/scripts.  Fixtures are
small committed text/certificate files, never human proof files.

Run with:
    python3 -m unittest tests.test_tekmerion_api_extensions -v
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "tekmerion_api.py"
REFCHECK_BIN = REPO_ROOT / "target" / "debug" / "refcheck"
ADJUDICATE_BIN = REPO_ROOT / "target" / "debug" / "adjudicate"
CEGIS_BIN = REPO_ROOT / "target" / "debug" / "cegis"
OBLIGATIONS_BIN = REPO_ROOT / "target" / "debug" / "obligations"

CERT_FIXTURE = "tests/fixtures/native/add_comm_8.cert"
ANSWER_FIXTURE = "tests/fixtures/api/adjudicate.answer.txt"
TRANSCRIPT_FIXTURE = "tests/fixtures/api/adjudicate.transcript.txt"
VARIANT_CLAIM = "research/assessments/claims/variant-a-generalises.claim.json"
X86_CLAIM = "research/assessments/claims/x86-bignum-madd-checked.claim.json"
X86_TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"

CONCLUSION = "1" * 64
OBJECT = "2" * 64
THEOREM = "BIGNUM_ADD_CORRECT"

BINARY_ENV_KEYS = (
    "TEKMERION_REFCHECK",
    "TEKMERION_ADJUDICATE",
    "TEKMERION_CEGIS",
    "TEKMERION_OBLIGATIONS",
)


def load_tool():
    spec = importlib.util.spec_from_file_location("tekmerion_api_ext_under_test", TOOL)
    assert spec is not None
    assert spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


API = load_tool()


def clean_env(env_extra: dict[str, str] | None = None) -> dict[str, str]:
    env = dict(os.environ)
    for key in BINARY_ENV_KEYS:
        env.pop(key, None)
    if env_extra:
        env.update(env_extra)
    return env


def run_api(
    *args: str,
    repo: Path = REPO_ROOT,
    env_extra: dict[str, str] | None = None,
) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), "--repo", str(repo), *args],
        capture_output=True,
        text=True,
        check=False,
        env=clean_env(env_extra),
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


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def make_executable(path: Path, content: str) -> Path:
    path.write_text(content, encoding="utf-8")
    path.chmod(0o755)
    return path


class EnvelopeContract(unittest.TestCase):
    def assert_envelope(self, proc: subprocess.CompletedProcess) -> dict:
        self.assertNotIn("Traceback", proc.stdout, proc.stdout)
        self.assertNotIn("Traceback", proc.stderr, proc.stderr)
        body = response(proc)
        self.assertEqual(body["schema"], "tekmerion.api-response/1")
        self.assertEqual(body["api_version"], API.API_VERSION)
        for key in ("operation", "ok", "status", "result", "error", "trust_boundary"):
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
        self.assertIs(body["trust_boundary"]["live_reasoning_service"], False)
        if body["error"] is not None:
            self.assertIn(
                body["error"]["code"],
                ("unknown-operation", "invalid-input", "not-found", "refused", "internal"),
            )
            self.assertIs(body["ok"], False)
            self.assertIs(body["error"]["retryable"], False)
        else:
            self.assertIs(body["ok"], True)
        return body

    def assert_clean_error(
        self,
        proc: subprocess.CompletedProcess,
        exit_code: int,
        error_code: str,
    ) -> dict:
        self.assertEqual(proc.returncode, exit_code, proc.stdout + proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["error"]["code"], error_code)
        self.assertIs(body["ok"], False)
        self.assertNotIn("Traceback", proc.stdout + proc.stderr)
        return body


class CapabilityDiscoveryTest(EnvelopeContract):
    def test_capabilities_lists_all_fourteen_operations_and_new_schemas(self) -> None:
        proc = run_api("capabilities", "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["api_version"], "1.2.0")
        result = body["result"]
        names = [row["name"] for row in result["operations"]]
        self.assertEqual(names, sorted(API.OPERATIONS))
        self.assertEqual(len(names), 14)
        for required in (
            "proof.check",
            "proof.adjudicate",
            "certificate.synthesize",
            "obstruction.analyze",
            "verification.diagnostics",
        ):
            self.assertIn(required, names)
        for row in result["operations"]:
            self.assertIs(row["mutating"], False, row["name"])
            self.assertIs(row["idempotent"], True, row["name"])
        for authority in (
            "proof_check",
            "adjudicate",
            "certificate_synthesis",
            "obligations",
        ):
            self.assertIn(authority, result["authority"])
        rows = {row["key"]: row for row in result["schemas"]}
        self.assertEqual(set(rows), set(API.SCHEMAS))
        for required in (
            "proof-check-result",
            "proof-adjudicate-result",
            "certificate-synthesis-result",
            "obstruction-analysis-result",
            "verification-diagnostics-result",
        ):
            self.assertIn(required, rows)
            self.assertTrue(rows[required]["present"], required)
            self.assertTrue(rows[required]["matches_canonical"], required)
        for key, row in rows.items():
            self.assertTrue(row["present"], key)
            self.assertTrue(row["matches_canonical"], key)

    def test_schema_files_match_embedded_schemas(self) -> None:
        for key, relative in API.SCHEMA_PATHS.items():
            path = REPO_ROOT / relative
            self.assertTrue(path.is_file(), relative)
            self.assertEqual(
                json.loads(path.read_text(encoding="utf-8")),
                API.SCHEMAS[key],
                relative,
            )

    def test_unknown_operation_lists_new_operations(self) -> None:
        proc = run_api("does.not.exist")
        self.assertEqual(proc.returncode, 4, proc.stdout + proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["error"]["code"], "unknown-operation")
        known = body["error"]["detail"]["known_operations"]
        for required in (
            "proof.check",
            "proof.adjudicate",
            "certificate.synthesize",
            "obstruction.analyze",
            "verification.diagnostics",
        ):
            self.assertIn(required, known)


class ProofCheckTest(EnvelopeContract):
    def test_real_fixture_certificate_is_accepted_and_stages_parsed(self) -> None:
        proc = run_api("proof.check", "--cert", CERT_FIXTURE)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(
            API.validate_instance(result, API.SCHEMAS["proof-check-result"]), []
        )
        self.assertTrue(result["accepted"])
        self.assertEqual(result["verdict"], "ACCEPTED")
        self.assertEqual(result["returncode"], 0)
        self.assertEqual(
            result["certificate"]["path"],
            CERT_FIXTURE,
        )
        self.assertEqual(
            result["certificate"]["sha256"],
            sha256_bytes((REPO_ROOT / CERT_FIXTURE).read_bytes()),
        )
        self.assertEqual(
            result["certificate"]["size"], (REPO_ROOT / CERT_FIXTURE).stat().st_size
        )
        self.assertEqual(result["tool"]["name"], "refcheck")
        self.assertEqual(result["tool"]["path"], "target/debug/refcheck")
        stages = result["stages"]
        self.assertGreaterEqual(len(stages), 9)
        for row in stages:
            self.assertEqual(
                set(row),
                {"stage", "step", "measure", "outcome", "detail", "ms"},
            )
        by_stage = {row["stage"]: row for row in stages}
        self.assertEqual(by_stage["read"]["outcome"], "ok")
        self.assertEqual(by_stage["lrat_accept"]["outcome"], "ok")
        self.assertEqual(by_stage["lrat_grammar"]["measure"], "parse+replay")
        self.assertEqual(len(result["blobs"]), 2)
        self.assertTrue(all(blob["ok"] for blob in result["blobs"]))
        self.assertEqual(result["annotated_deletions"], 25)
        self.assertFalse(result["truncated"])
        self.assertIn("verdict: ACCEPTED", result["stdout"])

    def test_corrupted_certificate_is_structured_not_established(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-check-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        source = (REPO_ROOT / CERT_FIXTURE).read_text(encoding="utf-8")
        (tmp / "truncated.cert").write_text(
            source[: len(source) // 2], encoding="utf-8"
        )
        proc = run_api(
            "proof.check",
            "--cert",
            "truncated.cert",
            repo=tmp,
            env_extra={"TEKMERION_REFCHECK": str(REFCHECK_BIN)},
        )
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        body = self.assert_envelope(proc)
        self.assertEqual(body["status"], "not-established")
        result = body["result"]
        self.assertFalse(result["accepted"])
        self.assertEqual(result["returncode"], 1)
        self.assertTrue(result["verdict"].startswith("REFUSED"))
        outcomes = {row["stage"]: row["outcome"] for row in result["stages"]}
        self.assertEqual(outcomes["parse"], "refused")
        self.assertEqual(outcomes["digests"], "not attempted")

    def test_missing_certificate_is_not_found(self) -> None:
        proc = run_api("proof.check", "--cert", "tests/fixtures/native/absent.cert")
        body = self.assert_clean_error(proc, 3, "not-found")
        self.assertIsNone(body["result"])

    def test_path_refusals(self) -> None:
        absolute = run_api("proof.check", "--cert", str(REPO_ROOT / CERT_FIXTURE))
        body = self.assert_clean_error(absolute, 5, "refused")
        self.assertEqual(body["error"]["detail"]["reason"], "absolute-path")

        traversal = run_api("proof.check", "--cert", "../../etc/passwd")
        body = self.assert_clean_error(traversal, 5, "refused")
        self.assertEqual(body["error"]["detail"]["reason"], "parent-traversal")

        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-symlink-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        outside = REPO_ROOT / CERT_FIXTURE
        os.symlink(outside, tmp / "escape.cert")
        escaped = run_api(
            "proof.check",
            "--cert",
            "escape.cert",
            repo=tmp,
            env_extra={"TEKMERION_REFCHECK": str(REFCHECK_BIN)},
        )
        body = self.assert_clean_error(escaped, 5, "refused")
        self.assertEqual(body["error"]["detail"]["reason"], "outside-repository")

        (tmp / "subdir").mkdir()
        directory = run_api(
            "proof.check",
            "--cert",
            "subdir",
            repo=tmp,
            env_extra={"TEKMERION_REFCHECK": str(REFCHECK_BIN)},
        )
        self.assert_clean_error(directory, 2, "invalid-input")

    def test_missing_binary_is_clean_not_found(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-nobin-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        shutil.copy(REPO_ROOT / CERT_FIXTURE, tmp / "copy.cert")
        proc = run_api("proof.check", "--cert", "copy.cert", repo=tmp)
        body = self.assert_clean_error(proc, 3, "not-found")
        self.assertIsNone(body["result"])

    def test_subprocess_failure_and_malformed_output_are_clean(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-rc-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        shutil.copy(REPO_ROOT / CERT_FIXTURE, tmp / "copy.cert")

        rc2 = make_executable(tmp / "fail2.sh", "#!/bin/sh\necho boom >&2\nexit 2\n")
        proc = run_api(
            "proof.check",
            "--cert",
            "copy.cert",
            repo=tmp,
            env_extra={"TEKMERION_REFCHECK": str(rc2)},
        )
        body = self.assert_clean_error(proc, 2, "invalid-input")
        self.assertNotIn("internal", json.dumps(body["error"]))

        rc9 = make_executable(tmp / "fail9.sh", "#!/bin/sh\nexit 9\n")
        proc = run_api(
            "proof.check",
            "--cert",
            "copy.cert",
            repo=tmp,
            env_extra={"TEKMERION_REFCHECK": str(rc9)},
        )
        self.assert_clean_error(proc, 5, "refused")

        garbage = make_executable(tmp / "garbage.sh", "#!/bin/sh\necho not-a-table\n")
        proc = run_api(
            "proof.check",
            "--cert",
            "copy.cert",
            repo=tmp,
            env_extra={"TEKMERION_REFCHECK": str(garbage)},
        )
        self.assert_clean_error(proc, 5, "refused")


class ProofAdjudicateTest(EnvelopeContract):
    def base_args(self) -> list[str]:
        return [
            "proof.adjudicate",
            "--answer",
            ANSWER_FIXTURE,
            "--transcript",
            TRANSCRIPT_FIXTURE,
            "--exit-code",
            "0",
            "--theorem",
            THEOREM,
            "--conclusion-sha256",
            CONCLUSION,
            "--object-sha256",
            OBJECT,
        ]

    def test_fixture_verdict_is_admitted(self) -> None:
        answer_bytes = (REPO_ROOT / ANSWER_FIXTURE).read_bytes()
        answer_sha = sha256_bytes(answer_bytes)
        args = self.base_args() + [
            "--answer-digest",
            answer_sha,
            "--source",
            "x86.bignum_add.BIGNUM_ADD_CORRECT",
        ]
        proc = run_api(*args)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(
            API.validate_instance(result, API.SCHEMAS["proof-adjudicate-result"]), []
        )
        self.assertTrue(result["admitted"])
        self.assertEqual(result["returncode"], 0)
        self.assertIsNone(result["rejection"])
        verdict = result["verdict"]
        self.assertEqual(verdict["theorem"], THEOREM)
        self.assertEqual(verdict["conclusion_sha256"], CONCLUSION)
        self.assertEqual(verdict["object_sha256"], OBJECT)
        self.assertEqual(verdict["answer_sha256"], answer_sha)
        self.assertEqual(verdict["hyp"], 0)
        self.assertEqual(verdict["frees"], 0)
        self.assertEqual(verdict["mask"], [1, 2, 3])
        self.assertEqual(verdict["source"], "x86.bignum_add.BIGNUM_ADD_CORRECT")
        self.assertEqual(result["inputs"]["answer"]["path"], ANSWER_FIXTURE)
        self.assertEqual(result["inputs"]["answer"]["sha256"], answer_sha)
        self.assertEqual(result["inputs"]["transcript"]["path"], TRANSCRIPT_FIXTURE)
        self.assertEqual(
            result["inputs"]["transcript"]["sha256"],
            sha256_bytes((REPO_ROOT / TRANSCRIPT_FIXTURE).read_bytes()),
        )
        self.assertEqual(result["inputs"]["answer_digest"], answer_sha)
        self.assertEqual(result["tool"]["name"], "adjudicate")
        self.assertEqual(result["tool"]["path"], "target/debug/adjudicate")
        self.assertFalse(result["truncated"])

    def test_rejections_are_structured_not_established(self) -> None:
        cases = [
            (["--exit-code", "1"], "ProcessFailed"),
            (["--theorem", "BIGNUM_SUB_CORRECT"], "TheoremMismatch"),
            (["--conclusion-sha256", "3" * 64], "ConclusionMismatch"),
            (["--object-sha256", "4" * 64], "ObjectMismatch"),
            (["--answer-digest", "0" * 64], "AnswerDigestMismatch"),
        ]
        base = self.base_args()
        for override, expected in cases:
            args = list(base)
            if override[0] == "--exit-code":
                args[args.index("--exit-code") + 1] = override[1]
            elif override[0] == "--theorem":
                args[args.index("--theorem") + 1] = override[1]
            elif override[0] == "--conclusion-sha256":
                args[args.index("--conclusion-sha256") + 1] = override[1]
            elif override[0] == "--object-sha256":
                args[args.index("--object-sha256") + 1] = override[1]
            elif override[0] == "--answer-digest":
                args = args + ["--answer-digest", override[1]]
            proc = run_api(*args)
            self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
            body = self.assert_envelope(proc)
            self.assertEqual(body["status"], "not-established")
            result = body["result"]
            self.assertFalse(result["admitted"], expected)
            self.assertIsNone(result["verdict"], expected)
            self.assertIn(expected, result["rejection"])

    def test_transcript_variants_rejected_in_temp_repo(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-adj-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        answer = b"fixture answer bytes\n"
        (tmp / "answer.txt").write_bytes(answer)
        variants = {
            "nonfoundational.txt": (
                f"===CLOSED===\n===VERDICT=== status=checked theorem={THEOREM} "
                f"conclusion_sha256={CONCLUSION} hyp=0 frees=0 axiom_mask=1,2 "
                f"object_sha256={OBJECT}\n",
                "NonFoundationalAxiomMask",
            ),
            "hypothesis.txt": (
                f"===CLOSED===\n===VERDICT=== status=checked theorem={THEOREM} "
                f"conclusion_sha256={CONCLUSION} hyp=1 frees=0 axiom_mask=1,2,3 "
                f"object_sha256={OBJECT}\n",
                "UndischargedHypotheses",
            ),
            "exception.txt": (
                "===TACTIC EXCEPTION===\n"
                f"===VERDICT=== status=checked theorem={THEOREM} "
                f"conclusion_sha256={CONCLUSION} hyp=0 frees=0 axiom_mask=1,2,3 "
                f"object_sha256={OBJECT}\n",
                "TacticException",
            ),
            "noverdict.txt": ("===CLOSED===\nNo subgoals!\n", "MissingVerdict"),
        }
        env = {"TEKMERION_ADJUDICATE": str(ADJUDICATE_BIN)}
        for name, (text, expected) in variants.items():
            (tmp / name).write_text(text, encoding="utf-8")
            proc = run_api(
                "proof.adjudicate",
                "--answer",
                "answer.txt",
                "--transcript",
                name,
                "--exit-code",
                "0",
                "--theorem",
                THEOREM,
                "--conclusion-sha256",
                CONCLUSION,
                "--object-sha256",
                OBJECT,
                repo=tmp,
                env_extra=env,
            )
            self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
            body = self.assert_envelope(proc)
            result = body["result"]
            self.assertFalse(result["admitted"], name)
            self.assertIsNone(result["verdict"], name)
            self.assertIn(expected, result["rejection"], name)

    def test_malformed_arguments_and_paths_are_refused(self) -> None:
        base = self.base_args()
        # Missing required flag.
        proc = run_api(*[arg for arg in base if arg != "--theorem"])
        self.assert_clean_error(proc, 2, "invalid-input")
        # Duplicate/non-integer/out-of-range exit code.
        for bad_exit in ("abc", "1.0", "999999999999999999999"):
            args = list(base)
            args[args.index("--exit-code") + 1] = bad_exit
            proc = run_api(*args)
            self.assert_clean_error(proc, 2, "invalid-input")
        # Bad hex shapes.
        args = list(base)
        args[args.index("--conclusion-sha256") + 1] = "not-hex"
        self.assert_clean_error(run_api(*args), 2, "invalid-input")
        args = list(base)
        args[args.index("--object-sha256") + 1] = "a" * 63
        self.assert_clean_error(run_api(*args), 2, "invalid-input")
        # Bad theorem text and source task shape.
        args = list(base)
        args[args.index("--theorem") + 1] = "BAD THEOREM!"
        self.assert_clean_error(run_api(*args), 2, "invalid-input")
        self.assert_clean_error(
            run_api(*(base + ["--source", "not-a-task"])), 2, "invalid-input"
        )
        self.assert_clean_error(
            run_api(*(base + ["--source", "../bad"])), 5, "refused"
        )
        # Stdin transcript sentinel is refused.
        args = list(base)
        args[args.index("--transcript") + 1] = "-"
        self.assert_clean_error(run_api(*args), 2, "invalid-input")
        # Absolute and parent traversal paths.
        args = list(base)
        args[args.index("--answer") + 1] = str(REPO_ROOT / ANSWER_FIXTURE)
        self.assert_clean_error(run_api(*args), 5, "refused")
        args = list(base)
        args[args.index("--transcript") + 1] = "../etc/passwd"
        self.assert_clean_error(run_api(*args), 5, "refused")
        # Missing file.
        args = list(base)
        args[args.index("--answer") + 1] = "tests/fixtures/api/absent.txt"
        self.assert_clean_error(run_api(*args), 3, "not-found")

    def test_missing_binary_and_subprocess_failure_are_clean(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-adjnobin-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        shutil.copy(
            REPO_ROOT / ANSWER_FIXTURE, tmp / "answer.txt"
        )
        shutil.copy(
            REPO_ROOT / TRANSCRIPT_FIXTURE, tmp / "transcript.txt"
        )
        args = [
            "proof.adjudicate",
            "--answer",
            "answer.txt",
            "--transcript",
            "transcript.txt",
            "--exit-code",
            "0",
            "--theorem",
            THEOREM,
            "--conclusion-sha256",
            CONCLUSION,
            "--object-sha256",
            OBJECT,
        ]
        proc = run_api(*args, repo=tmp)
        self.assert_clean_error(proc, 3, "not-found")

        script2 = make_executable(tmp / "fail2.sh", "#!/bin/sh\nexit 2\n")
        proc = run_api(
            *args,
            repo=tmp,
            env_extra={"TEKMERION_ADJUDICATE": str(script2)},
        )
        self.assert_clean_error(proc, 2, "invalid-input")

        script0 = make_executable(tmp / "garbage.sh", "#!/bin/sh\necho garbage\n")
        proc = run_api(
            *args,
            repo=tmp,
            env_extra={"TEKMERION_ADJUDICATE": str(script0)},
        )
        self.assert_clean_error(proc, 5, "refused")


class CertificateSynthesisTest(EnvelopeContract):
    def test_real_cegis_pilot_is_structured_and_deterministic(self) -> None:
        first = run_api("certificate.synthesize")
        self.assertEqual(first.returncode, 0, first.stderr)
        body = self.assert_envelope(first)
        result = body["result"]
        self.assertEqual(
            API.validate_instance(result, API.SCHEMAS["certificate-synthesis-result"]),
            [],
        )
        self.assertEqual(result["capability"], "exact-certificate-synthesis")
        self.assertIn("not arbitrary theorem proving", result["scope"])
        self.assertEqual(result["tool"]["name"], "cegis")
        self.assertEqual(result["tool"]["path"], "target/debug/cegis")
        names = [goal["name"] for goal in result["goals"]]
        self.assertEqual(names, ["congr_left", "congr_right", "assoc", "alt_once"])
        for goal in result["goals"]:
            self.assertTrue(goal["proved"], goal["name"])
            self.assertTrue(goal["checker_accept"], goal["name"])
            self.assertRegex(goal["certificate_digest"], r"^[0-9a-f]{64}$")
        goals = {goal["name"]: goal for goal in result["goals"]}
        self.assertEqual(goals["congr_left"]["lemmas_used"], ["comm8"])
        self.assertEqual(goals["congr_right"]["lemmas_used"], ["comm8"])
        self.assertEqual(goals["assoc"]["lemmas_used"], [])
        self.assertEqual(goals["alt_once"]["lemmas_used"], ["comm8_alt"])
        reuse = {row["lemma"]: row for row in result["reuse"]}
        self.assertEqual(reuse["comm8"]["times_used"], 2)
        self.assertEqual(reuse["comm8"]["goals"], ["congr_left", "congr_right"])
        self.assertEqual(reuse["comm8_alt"]["times_used"], 1)
        self.assertEqual(result["solver_calls"], 6)
        self.assertEqual(result["budget"], 64)
        self.assertIs(result["exhausted"], False)
        self.assertEqual(result["reused"], 1)
        self.assertEqual(result["returncode"], 0)
        self.assertFalse(result["truncated"])

        second = run_api("certificate.synthesize")
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(first.stdout, second.stdout)

    def test_missing_binary_is_clean_not_found(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-cegisnobin-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        proc = run_api("certificate.synthesize", repo=tmp)
        body = self.assert_clean_error(proc, 3, "not-found")
        self.assertIsNone(body["result"])

    def test_subprocess_failure_missing_cadical_and_garbage_are_clean(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-cegisfail-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        fail = make_executable(tmp / "fail.sh", "#!/bin/sh\necho boom >&2\nexit 1\n")
        proc = run_api(
            "certificate.synthesize",
            repo=tmp,
            env_extra={"TEKMERION_CEGIS": str(fail)},
        )
        self.assert_clean_error(proc, 5, "refused")

        nocadical = make_executable(
            tmp / "nocadical.sh",
            "#!/bin/sh\necho 'cegis: cadical not found' >&2\nexit 1\n",
        )
        proc = run_api(
            "certificate.synthesize",
            repo=tmp,
            env_extra={"TEKMERION_CEGIS": str(nocadical)},
        )
        self.assert_clean_error(proc, 3, "not-found")

        garbage = make_executable(
            tmp / "garbage.sh",
            "#!/bin/sh\necho 'not the pilot format'\nexit 0\n",
        )
        proc = run_api(
            "certificate.synthesize",
            repo=tmp,
            env_extra={"TEKMERION_CEGIS": str(garbage)},
        )
        self.assert_clean_error(proc, 5, "refused")

    def test_extra_argument_is_refused(self) -> None:
        self.assert_clean_error(
            run_api("certificate.synthesize", "--task", X86_TASK), 2, "invalid-input"
        )


class ObstructionAnalysisTest(EnvelopeContract):
    def test_claim_analysis_exposes_typed_residual_and_suggestions(self) -> None:
        first = run_api("obstruction.analyze", "--claim", VARIANT_CLAIM)
        self.assertEqual(first.returncode, 0, first.stderr)
        body = self.assert_envelope(first)
        result = body["result"]
        self.assertEqual(
            API.validate_instance(result, API.SCHEMAS["obstruction-analysis-result"]),
            [],
        )
        self.assertEqual(result["mode"], "claim")
        self.assertEqual(result["status"], "obstructed")
        self.assertEqual(result["subject"]["claim"]["status"], "UNRESOLVED")
        classes = [item["class"] for item in result["obstructions"]]
        self.assertIn("MissingEvidence", classes)
        self.assertIn("MissingMechanism", classes)
        for item in result["obstructions"]:
            self.assertEqual(set(item), {"class", "detail", "source", "suggestion"})
            self.assertTrue(item["detail"])
            self.assertTrue(item["source"].startswith("claim:"))
            if item["suggestion"] is not None:
                self.assertEqual(item["suggestion"]["label"], "suggestion")
                self.assertEqual(item["suggestion"]["status"], "suggestion")
                self.assertIs(item["suggestion"]["is_evidence"], False)
                self.assertIs(item["suggestion"]["admitted"], False)
                self.assertIs(item["suggestion"]["checked"], False)
        self.assertGreaterEqual(len(result["suggestions"]), 1)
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
        self.assertIs(result["promotion"]["evidence_from_suggestions"], False)
        self.assertGreaterEqual(len(result["negative_knowledge"]), 1)
        for entry in result["negative_knowledge"]:
            self.assertIn("authority", entry)
            self.assertIn("may_exclude", entry)
        self.assertTrue(result["limits"])
        self.assertTrue(result["notes"])

        second = run_api("obstruction.analyze", "--claim", VARIANT_CLAIM)
        self.assertEqual(first.stdout, second.stdout)

    def test_stale_x86_claim_is_obstructed(self) -> None:
        proc = run_api("obstruction.analyze", "--claim", X86_CLAIM)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        result = self.assert_envelope(proc)["result"]
        self.assertEqual(result["mode"], "claim")
        self.assertEqual(result["status"], "obstructed")
        self.assertEqual(result["subject"]["claim"]["status"], "STALE")
        self.assertIn("MissingEvidence", [item["class"] for item in result["obstructions"]])

    def test_task_analysis_aggregates_claims_events_negative_and_obligations(
        self,
    ) -> None:
        proc = run_api("obstruction.analyze", "--task", X86_TASK)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        body = self.assert_envelope(proc)
        result = body["result"]
        self.assertEqual(
            API.validate_instance(result, API.SCHEMAS["obstruction-analysis-result"]),
            [],
        )
        self.assertEqual(result["mode"], "task")
        self.assertEqual(result["status"], "obstructed")
        self.assertEqual(result["subject"]["task"], X86_TASK)
        claim_ids = [row["id"] for row in result["subject"]["claims"]]
        self.assertIn("variant-a-generalises", claim_ids)
        self.assertIn("x86-bignum-madd-checked", claim_ids)
        sources = [item["source"] for item in result["obstructions"]]
        self.assertTrue(any(source.startswith("claim:") for source in sources))
        self.assertTrue(
            any(source.startswith("failure_store.event:") for source in sources)
        )
        self.assertTrue(
            any(source.startswith("failure_store.negative:") for source in sources)
        )
        context = result["subject"]["obligation_context"]
        self.assertTrue(context["available"])
        self.assertEqual(context["registry"], "research/obligations.json")
        self.assertIsInstance(context["actionable_count"], int)
        self.assertGreater(context["actionable_count"], 0)
        self.assertGreaterEqual(len(result["negative_knowledge"]), 1)
        for item in result["suggestions"]:
            self.assertEqual(item["label"], "suggestion")
            self.assertIs(item["is_evidence"], False)
        self.assertEqual(result["promotion"]["evidence_from_suggestions"], False)
        self.assertTrue(any("not ESTABLISHED" in note for note in result["notes"]))
        self.assertTrue(any("superseded" in note for note in result["notes"]))

    def test_unknown_task_is_uncovered(self) -> None:
        proc = run_api(
            "obstruction.analyze",
            "--task",
            "x86.no_such_task.NO_SUCH_THEOREM",
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        result = self.assert_envelope(proc)["result"]
        self.assertEqual(result["mode"], "task")
        self.assertEqual(result["status"], "uncovered")
        self.assertEqual(result["subject"]["claims"], [])
        self.assertEqual(result["obstructions"], [])
        self.assertTrue(result["subject"]["obligation_context"]["available"])

    def test_refusals_and_malformed_inputs(self) -> None:
        both = run_api(
            "obstruction.analyze",
            "--claim",
            VARIANT_CLAIM,
            "--task",
            X86_TASK,
        )
        self.assert_clean_error(both, 2, "invalid-input")
        neither = run_api("obstruction.analyze")
        self.assert_clean_error(neither, 2, "invalid-input")
        missing = run_api(
            "obstruction.analyze",
            "--claim",
            "research/assessments/claims/absent.claim.json",
        )
        self.assert_clean_error(missing, 3, "not-found")
        absolute = run_api(
            "obstruction.analyze",
            "--claim",
            str(REPO_ROOT / VARIANT_CLAIM),
        )
        body = self.assert_clean_error(absolute, 5, "refused")
        self.assertEqual(body["error"]["detail"]["reason"], "absolute-path")
        traversal = run_api("obstruction.analyze", "--task", "../etc/passwd")
        self.assert_clean_error(traversal, 5, "refused")
        bad_task = run_api("obstruction.analyze", "--task", "not-a-task")
        self.assert_clean_error(bad_task, 2, "invalid-input")

        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-obsbad-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        claims = tmp / "research" / "assessments" / "claims"
        claims.mkdir(parents=True)
        (claims / "bad.claim.json").write_text("{not json", encoding="utf-8")
        proc = run_api(
            "obstruction.analyze",
            "--claim",
            "research/assessments/claims/bad.claim.json",
            repo=tmp,
        )
        self.assert_clean_error(proc, 2, "invalid-input")


class VerificationDiagnosticsTest(EnvelopeContract):
    def test_real_diagnostics_are_consistent_and_deterministic(self) -> None:
        first = run_api("verification.diagnostics")
        self.assertEqual(first.returncode, 0, first.stderr)
        body = self.assert_envelope(first)
        result = body["result"]
        self.assertEqual(
            API.validate_instance(result, API.SCHEMAS["verification-diagnostics-result"]),
            [],
        )
        self.assertEqual(result["status"], "consistent")
        self.assertTrue(all(result["checks"].values()), result["checks"])
        obligations = result["obligations"]
        self.assertEqual(obligations["registry"], "research/obligations.json")
        self.assertEqual(obligations["tool"]["name"], "obligations")
        self.assertEqual(obligations["returncode"], 0)
        self.assertEqual(obligations["dashboard_returncode"], 0)
        summary = obligations["summary"]
        self.assertEqual(
            set(summary), {"counts", "actionable", "blocked_by", "satisfied"}
        )
        self.assertGreater(len(summary["actionable"]), 0)
        self.assertEqual(len(summary["actionable"]), len(obligations["dashboard"]["actionable"]))
        self.assertEqual(summary["counts"], obligations["dashboard"]["counts"])
        coverage = result["coverage"]
        self.assertEqual(coverage["status"], "consistent")
        self.assertTrue(all(coverage["consistency"].values()))
        self.assertTrue(result["limits"])

        second = run_api("verification.diagnostics")
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(first.stdout, second.stdout)

    def test_missing_binary_is_clean_not_found(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-diagbin-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        proc = run_api("verification.diagnostics", repo=tmp)
        body = self.assert_clean_error(proc, 3, "not-found")
        self.assertIsNone(body["result"])

    def test_subprocess_failure_and_malformed_output_are_clean(self) -> None:
        tmp = Path(tempfile.mkdtemp(prefix="tekmerion-api-diagfail-"))
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        fail = make_executable(tmp / "fail.sh", "#!/bin/sh\nexit 1\n")
        proc = run_api(
            "verification.diagnostics",
            repo=tmp,
            env_extra={"TEKMERION_OBLIGATIONS": str(fail)},
        )
        self.assert_clean_error(proc, 5, "refused")

        garbage = make_executable(
            tmp / "garbage.sh", "#!/bin/sh\necho not-json\nexit 0\n"
        )
        proc = run_api(
            "verification.diagnostics",
            repo=tmp,
            env_extra={"TEKMERION_OBLIGATIONS": str(garbage)},
        )
        self.assert_clean_error(proc, 5, "refused")

        shape = make_executable(
            tmp / "shape.sh", "#!/bin/sh\necho '{}'\nexit 0\n"
        )
        proc = run_api(
            "verification.diagnostics",
            repo=tmp,
            env_extra={"TEKMERION_OBLIGATIONS": str(shape)},
        )
        self.assert_clean_error(proc, 5, "refused")

    def test_extra_argument_is_refused(self) -> None:
        self.assert_clean_error(
            run_api("verification.diagnostics", "--cert", CERT_FIXTURE),
            2,
            "invalid-input",
        )


class ReadOnlyAndCanonicalTest(EnvelopeContract):
    def test_new_operations_emit_canonical_json_and_valid_schemas(self) -> None:
        invocations = [
            (("proof.check", "--cert", CERT_FIXTURE), "proof-check-result"),
            (
                (
                    "proof.adjudicate",
                    "--answer",
                    ANSWER_FIXTURE,
                    "--transcript",
                    TRANSCRIPT_FIXTURE,
                    "--exit-code",
                    "0",
                    "--theorem",
                    THEOREM,
                    "--conclusion-sha256",
                    CONCLUSION,
                    "--object-sha256",
                    OBJECT,
                ),
                "proof-adjudicate-result",
            ),
            (("certificate.synthesize",), "certificate-synthesis-result"),
            (
                ("obstruction.analyze", "--claim", VARIANT_CLAIM),
                "obstruction-analysis-result",
            ),
            (("verification.diagnostics",), "verification-diagnostics-result"),
        ]
        for args, schema_key in invocations:
            proc = run_api(*args)
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            body = self.assert_envelope(proc)
            self.assertEqual(proc.stdout.strip(), canonical(body))
            self.assertEqual(
                API.validate_instance(body["result"], API.SCHEMAS[schema_key]),
                [],
                args[0],
            )

    def test_new_operations_do_not_mutate_repository_files(self) -> None:
        tracked = [
            "tools/tekmerion_api.py",
            "research/obligations.json",
            "research/axis-a/coverage-summary.json",
            VARIANT_CLAIM,
            X86_CLAIM,
            CERT_FIXTURE,
            ANSWER_FIXTURE,
            TRANSCRIPT_FIXTURE,
        ]
        before = {
            relative: sha256_bytes((REPO_ROOT / relative).read_bytes())
            for relative in tracked
        }
        root_entries_before = sorted(path.name for path in REPO_ROOT.iterdir())
        invocations = [
            ("proof.check", "--cert", CERT_FIXTURE),
            (
                "proof.adjudicate",
                "--answer",
                ANSWER_FIXTURE,
                "--transcript",
                TRANSCRIPT_FIXTURE,
                "--exit-code",
                "0",
                "--theorem",
                THEOREM,
                "--conclusion-sha256",
                CONCLUSION,
                "--object-sha256",
                OBJECT,
            ),
            ("certificate.synthesize",),
            ("obstruction.analyze", "--claim", VARIANT_CLAIM),
            ("obstruction.analyze", "--task", X86_TASK),
            ("verification.diagnostics",),
        ]
        for args in invocations:
            proc = run_api(*args)
            self.assertIn(proc.returncode, (0, 1), proc.stdout + proc.stderr)
        after = {
            relative: sha256_bytes((REPO_ROOT / relative).read_bytes())
            for relative in tracked
        }
        self.assertEqual(before, after)
        self.assertEqual(
            root_entries_before,
            sorted(path.name for path in REPO_ROOT.iterdir()),
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
