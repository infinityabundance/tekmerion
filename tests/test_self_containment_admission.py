#!/usr/bin/env python3
"""Tests for the permanent self-containment admission condition (T11.118.2).

Covers the positive path (a self-contained bound observation is admitted), the
negative path (an unbound proof-local identifier is refused through the real
``--admit-observation`` / ``--admit-strict`` admission entry points), and
adversarial inputs (identifiers hidden in comments/strings/HOL quotations,
nested comment boundaries, local definitions, query symbols, missing files,
and real accepted unbound answers).
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tests"))

import answer_self_containment as asc  # noqa: E402
import bound_observation_fixture as fixture  # noqa: E402
import evidence_dimensions as ed  # noqa: E402

TASK = "arm.bignum_add.BIGNUM_ADD_CORRECT"
UNBOUND_REAL_TASK = "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT"


def observation_dir(task: str) -> Path:
    arch, rest = task.split(".", 1)
    base, theorem = rest.split(".", 1)
    return ROOT / "research/axis-a/observations" / f"{arch}__{base}__{theorem}"


def run_admission(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(ROOT / "tools/evidence_dimensions.py"), *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )


class SelfContainmentAdmissionTests(unittest.TestCase):
    def test_self_contained_bound_observation_is_admitted(self):
        with tempfile.TemporaryDirectory() as tmp:
            record_path = fixture.build(tmp, TASK)
            record = json.loads(Path(record_path).read_text(encoding="utf-8"))
            problems, _ = ed.recompute_bound_observation(record)
            self.assertEqual(problems, [])
            proc = run_admission("--admit-observation", record_path)
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            self.assertIn("admitted 1", proc.stdout)

    def test_unbound_proof_local_identifier_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            record_path = fixture.build(tmp, TASK)
            record = json.loads(Path(record_path).read_text(encoding="utf-8"))
            answer_path = Path(record["certificate"]["path"])
            answer_path.write_text(
                "(fun g -> MATCH_MP mmlemma g)\n", encoding="utf-8"
            )
            Path(record_path).write_text(
                json.dumps(record, indent=1, sort_keys=True) + "\n",
                encoding="utf-8",
            )
            problems, _ = ed.recompute_bound_observation(record)
            self.assertTrue(
                any(
                    p.startswith("self_containment:unbound:") and "mmlemma" in p
                    for p in problems
                ),
                problems,
            )
            proc = run_admission("--admit-observation", record_path)
            self.assertNotEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            self.assertIn("self_containment:unbound:mmlemma", proc.stdout)
            self.assertIn("refused 1", proc.stdout)

    def test_strict_directory_admission_refuses_unbound_answer(self):
        with tempfile.TemporaryDirectory() as tmp:
            obs_root = Path(tmp) / "observations"
            record_path = fixture.build(
                str(Path(tmp) / "fixture"), TASK, observations_root=str(obs_root)
            )
            record = json.loads(Path(record_path).read_text(encoding="utf-8"))
            good = run_admission("--admit-strict", str(obs_root))
            self.assertEqual(good.returncode, 0, good.stdout + good.stderr)
            self.assertIn("admitted 1", good.stdout)

            Path(record["certificate"]["path"]).write_text(
                "(fun g -> REWRITE_RULE[swlemma] g)\n", encoding="utf-8"
            )
            bad = run_admission("--admit-strict", str(obs_root))
            self.assertNotEqual(bad.returncode, 0, bad.stdout + bad.stderr)
            self.assertIn("self_containment:unbound:swlemma", bad.stdout)
            self.assertIn("refused 1", bad.stdout)

    def _strict_row_from_record(self, record: dict) -> dict:
        row = {
            "task": record["task"],
            "artifact": record["artifact"]["sha256"],
            "statement": record["statement"]["expected_statement_sha256"],
            "certificate": record["certificate"]["sha256"],
            "semantics": record["semantics"]["sha256"],
            "dependencies": record["dependencies"]["sha256"],
            "target_manifest": record["target_manifest"]["sha256"],
            "kernel": record["kernel"]["identity_sha256"],
            "engine": record["engine"]["identity_sha256"],
            "configuration": record["configuration"]["sha256"],
            "observation_sha256": record["observation"]["sha256"],
            "transcript_sha256": record["transcript"]["sha256"],
            "verdict": record["verdict"]["sha256"],
            "artifact_path": record["artifact"]["path"],
            "certificate_path": record["certificate"]["path"],
            "statement_path": record["statement"]["path"],
            "statement_file_sha256": record["statement"]["file_sha256"],
            "transcript_path": record["transcript"]["path"],
            "transcript_encoding": record["transcript"]["encoding"],
        }
        row["proof_key"], _ = ed.compute_evidence_key(row)
        row["evidence_key"] = row["proof_key"]
        row["construction_key"], _ = ed.compute_construction_key(row)
        row["observation_key"], _ = ed.compute_observation_key(dict(row))
        return row

    def test_strict_csv_admission_refuses_unbound_answer(self):
        with tempfile.TemporaryDirectory() as tmp:
            record_path = fixture.build(tmp, TASK)
            record = json.loads(Path(record_path).read_text(encoding="utf-8"))
            row = self._strict_row_from_record(record)
            admitted, refusals = ed.admit_strict([dict(row)])
            self.assertEqual(admitted, [TASK])
            self.assertEqual(refusals, [])

            unbound_path = Path(tmp) / "unbound.fed"
            unbound_path.write_text(
                "(fun g -> MATCH_MP p256k1redlemma g)\n", encoding="utf-8"
            )
            unbound_sha = hashlib.sha256(unbound_path.read_bytes()).hexdigest()
            bad = dict(row)
            bad["certificate"] = unbound_sha
            bad["certificate_path"] = str(unbound_path)
            bad["proof_key"], _ = ed.compute_evidence_key(bad)
            bad["evidence_key"] = bad["proof_key"]
            bad["construction_key"], _ = ed.compute_construction_key(bad)
            bad["observation_key"], _ = ed.compute_observation_key(dict(bad))
            admitted, refusals = ed.admit_strict([bad])
            self.assertEqual(admitted, [])
            self.assertTrue(
                any(
                    "self_containment:unbound:p256k1redlemma" in reason
                    for _task, reason in refusals
                ),
                refusals,
            )

    def test_fail_closed_on_missing_answer_or_query(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            answer = root / "answer.fed"
            query = root / "statement.txt"
            answer.write_text("(fun g -> g)\n", encoding="utf-8")
            query.write_text("`!x. x = x`\n", encoding="utf-8")
            problems, _ = asc.check_answer_files(ROOT, TASK, answer, query)
            self.assertEqual(problems, [])
            problems, _ = asc.check_answer_files(
                ROOT, TASK, root / "missing.fed", query
            )
            self.assertTrue(problems[0].startswith("self_containment:answer-unreadable"))
            problems, _ = asc.check_answer_files(
                ROOT, TASK, answer, root / "missing.txt"
            )
            self.assertTrue(problems[0].startswith("self_containment:query-unreadable"))

    def test_adversarial_comments_quotes_definitions_and_query_symbols(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            query = root / "statement.txt"
            answer = root / "answer.fed"
            query.write_text("`!q_public. q_public = q_public`\n", encoding="utf-8")

            safe_cases = {
                "comment": "(* mmlemma (* swlemma *) *)\n(fun g -> g)\n",
                "string": 'let s = "mmlemma swlemma" in (fun g -> g)\n',
                "hol_quote": "let t = prove(`mmlemma swlemma = x`, REFL_TAC) in (fun g -> g)\n",
                "local_definition": (
                    "let mmlemma = prove(`x = x`, REFL_TAC) in\n"
                    "fun g -> MATCH_MP mmlemma g\n"
                ),
                "query_symbol": "fun g -> q_public\n",
            }
            for label, text in safe_cases.items():
                answer.write_text(text, encoding="utf-8")
                problems, _ = asc.check_answer_files(ROOT, TASK, answer, query)
                self.assertEqual(problems, [], f"{label}: {problems}")

            # A nested comment must not swallow a live unbound identifier after
            # its closing marker.
            answer.write_text(
                "(* (* inside *) *) MATCH_MP mmlemma (ALL_TAC)\n", encoding="utf-8"
            )
            problems, scanned = asc.check_answer_files(ROOT, TASK, answer, query)
            self.assertEqual(scanned["status"], "unbound")
            self.assertTrue(
                any("self_containment:unbound:mmlemma" in p for p in problems),
                problems,
            )

    def test_real_accepted_answers_are_checked_fail_closed(self):
        good = observation_dir(TASK)
        problems, scanned = asc.check_answer_files(
            ROOT,
            TASK,
            good / "answer.fed",
            good / "statement.txt",
        )
        self.assertEqual(problems, [])
        self.assertEqual(scanned["status"], "self_contained")

        bad = observation_dir(UNBOUND_REAL_TASK)
        problems, scanned = asc.check_answer_files(
            ROOT,
            UNBOUND_REAL_TASK,
            bad / "answer.fed",
            bad / "statement.txt",
        )
        self.assertEqual(scanned["status"], "unbound")
        self.assertTrue(
            any("self_containment:unbound:mmlemma" in p for p in problems),
            problems,
        )


if __name__ == "__main__":
    unittest.main()
