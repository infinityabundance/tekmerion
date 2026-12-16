#!/usr/bin/env python3
"""Tests for ``tools/dependency_closure.py`` (T11.86.4.4/.5, T11.91.8).

Run directly:

    python3 tests/test_dependency_closure.py

or with the stdlib runner:

    python3 -m unittest tests.test_dependency_closure

The tests read the committed tables but never modify them: every mutation is
made on a temporary copy and every audit writes to a temporary ``--out``.
"""

from __future__ import annotations

import csv
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tools"))

import dependency_closure as dc  # noqa: E402

TOOL = os.path.join(ROOT, "tools", "dependency_closure.py")
PROOF_ACCESS = os.path.join(ROOT, "tools", "proof_access.py")
DIMENSIONS = os.path.join(ROOT, "research", "axis-a", "evidence-dimensions.csv")
KEYS = os.path.join(ROOT, "research", "axis-a", "evidence-keys.csv")
COMMITTED_CSV = os.path.join(
    ROOT, "research", "axis-a", "evidence-record-completeness.csv"
)
COMMITTED_MD = os.path.join(
    ROOT, "research", "axis-a", "evidence-record-completeness.md"
)
COMMITTED_JSON = os.path.join(
    ROOT, "research", "axis-a", "evidence-record-completeness.json"
)
LEGACY_CSV = os.path.join(ROOT, "research", "axis-a", "dependency-closure.csv")
LEGACY_MD = os.path.join(ROOT, "research", "axis-a", "dependency-closure.md")
OBSERVATIONS = os.path.join(ROOT, "research", "axis-a", "observations")
OBSERVATION = os.path.join(
    OBSERVATIONS,
    "arm__bignum_add__BIGNUM_ADD_CORRECT",
    "observation.json",
)
ADMITTED_TASK = "arm.bignum_add.BIGNUM_ADD_CORRECT"


def read_table(path):
    with open(path, "r", encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


def write_table(path, rows):
    with open(path, "w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(
            handle, fieldnames=list(rows[0].keys()), lineterminator="\n"
        )
        writer.writeheader()
        writer.writerows(rows)


def run_tool(*arguments):
    return subprocess.run(
        [sys.executable, TOOL, *arguments],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )


def file_sha256(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def read_bytes(path):
    with open(path, "rb") as handle:
        return handle.read()


def read_text(path):
    with open(path, "r", encoding="utf-8") as handle:
        return handle.read()


class AuditTests(unittest.TestCase):
    def test_audit_is_deterministic(self):
        with tempfile.TemporaryDirectory() as temporary:
            first = os.path.join(temporary, "first.csv")
            second = os.path.join(temporary, "second.csv")
            one = run_tool("--audit", "--out", first)
            two = run_tool("--audit", "--out", second)
            self.assertEqual(one.returncode, 0, one.stdout + one.stderr)
            self.assertEqual(two.returncode, 0, two.stdout + two.stderr)
            for suffix in (".csv", ".md", ".json"):
                first_path = os.path.join(temporary, "first" + suffix)
                second_path = os.path.join(temporary, "second" + suffix)
                self.assertEqual(
                    read_bytes(first_path),
                    read_bytes(second_path),
                    f"{suffix} is not byte-identical across runs",
                )
            # `audit_rows` is pure: the same inputs give the same records.
            records_one, stats_one, problems_one = dc.audit_rows(
                read_table(DIMENSIONS), read_table(KEYS)
            )
            records_two, stats_two, problems_two = dc.audit_rows(
                read_table(DIMENSIONS), read_table(KEYS)
            )
            self.assertEqual(problems_one, [])
            self.assertEqual(problems_one, problems_two)
            self.assertEqual(records_one, records_two)
            self.assertEqual(stats_one, stats_two)

    def test_summary_counts_reconcile_with_csv_rows(self):
        with tempfile.TemporaryDirectory() as temporary:
            output = os.path.join(temporary, "completeness.csv")
            result = run_tool("--audit", "--out", output)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            rows = read_table(output)
            self.assertEqual(len(rows), 279 * 17)
            tasks = {row["task"] for row in rows}
            self.assertEqual(len(tasks), 279)

            gap_rows = [row for row in rows if row["state"] == "gap"]
            closed_rows = [row for row in rows if row["state"] == "closed"]
            self.assertEqual(len(gap_rows) + len(closed_rows), len(rows))
            self.assertTrue(all(row["present"] == "0" for row in gap_rows))
            self.assertTrue(all(row["present"] == "1" for row in closed_rows))
            self.assertTrue(all(row["reason"] for row in gap_rows))
            self.assertTrue(
                all(
                    len(row["sha256"]) == 64
                    for row in closed_rows
                    if row["component"] != "task"
                )
            )
            # Every gap carries one of the three classifications and an action.
            for row in gap_rows:
                self.assertIn(row["classification"], dc.CLASSES)
                self.assertTrue(row["action"])

            gap_tasks = {row["task"] for row in gap_rows}
            fully_complete = len(tasks) - len(gap_tasks)
            summary = re.search(
                r"^evidence_record_complete (\d+)/279$",
                result.stdout,
                re.MULTILINE,
            )
            gaps = re.search(r"^gaps (\d+)$", result.stdout, re.MULTILINE)
            gap_row_line = re.search(
                r"^gap_rows (\d+)$", result.stdout, re.MULTILINE
            )
            self.assertIsNotNone(summary)
            self.assertIsNotNone(gaps)
            self.assertIsNotNone(gap_row_line)
            self.assertEqual(int(summary.group(1)), fully_complete)
            self.assertEqual(int(gaps.group(1)), len(gap_rows))
            self.assertEqual(int(gap_row_line.group(1)), len(gap_tasks))
            self.assertEqual(fully_complete + len(gap_tasks), 279)
            # The old metric name is gone from the headline.
            self.assertNotRegex(result.stdout, r"^dependency_closed ", re.MULTILINE)

            class_counts = {name: 0 for name in dc.CLASSES}
            for row in gap_rows:
                class_counts[row["classification"]] += 1
            self.assertEqual(sum(class_counts.values()), len(gap_rows))
            for name, count in class_counts.items():
                line = re.search(
                    rf"^class {re.escape(name)} (\d+)$",
                    result.stdout,
                    re.MULTILINE,
                )
                self.assertIsNotNone(line, name)
                self.assertEqual(int(line.group(1)), count)

    def test_gap_classification_matches_stored_bytes(self):
        records, stats, problems = dc.audit_rows(
            read_table(DIMENSIONS), read_table(KEYS)
        )
        self.assertEqual(problems, [])
        gap_records = [record for record in records if record["state"] == "gap"]
        self.assertEqual(len(gap_records), 246)
        self.assertEqual(stats["gap_rows"], 33)
        self.assertEqual(stats["class_counts"][dc.CLASS_RECOVERABLE], 0)
        self.assertEqual(stats["class_counts"][dc.CLASS_PERMANENT], 231)
        self.assertEqual(stats["class_counts"][dc.CLASS_POLICY], 15)

        by_task = {}
        for record in gap_records:
            by_task.setdefault(record["task"], []).append(record)

        # The gap table is the 33 refused captures alone.  They have no stored
        # observation, transcript or run directory, so their seven bound-observation
        # components are permanent and any certificate gap is a policy-superseded
        # emission cell.  The XCII.584 p256k1 row, which entered with a
        # recoverable certificate before its census row existed, was reconciled by
        # the emission-census refresh (82b10d1) followed by a re-fold of its
        # bound observation (XCII.584 addendum): it is now fully complete and
        # absent here, so no gap cell is recoverable from stored bytes.  The four
        # Montgomery reductions folded by the T11.98.8 observation reconciliation
        # are likewise fully complete.
        recoverable_tasks = {
            record["task"]
            for record in gap_records
            if record["classification"] == dc.CLASS_RECOVERABLE
        }
        self.assertEqual(
            recoverable_tasks,
            set(),
            "the folded Montgomery reductions (including p256k1) leave no "
            "recoverable gap cell",
        )
        for task, records_for_task in by_task.items():
            observation_dir = os.path.join(OBSERVATIONS, task.replace(".", "__"))
            has_observation = os.path.isfile(
                os.path.join(observation_dir, "observation.json")
            )
            has_transcript = os.path.isfile(
                os.path.join(observation_dir, "verdict.transcript.gz")
            )
            if task in recoverable_tasks:
                # The stored observation is the recovery source for every cell;
                # the certificate cell recovers from the stored answer bytes.
                self.assertTrue(has_observation)
                for record in records_for_task:
                    self.assertEqual(
                        record["classification"], dc.CLASS_RECOVERABLE
                    )
                    self.assertTrue(record["recovery_source"])
                    self.assertTrue(
                        os.path.isfile(
                            os.path.join(ROOT, record["recovery_source"])
                        ),
                        record["recovery_source"],
                    )
            else:
                self.assertFalse(has_observation)
                self.assertFalse(has_transcript)
                for record in records_for_task:
                    if record["component"] == "certificate":
                        if record["classification"] == dc.CLASS_POLICY:
                            self.assertIn(
                                "current-emission.csv", record["recovery_source"]
                            )
                        else:
                            # No recorded emission row: there is no certificate
                            # byte to supersede, so the gap is permanent.
                            self.assertEqual(
                                record["classification"], dc.CLASS_PERMANENT
                            )
                            self.assertEqual(record["recovery_source"], "")
                    else:
                        self.assertIn(
                            record["component"],
                            set(dc.BOUND_COMPONENTS) | {"artifact", "statement"},
                        )
                        self.assertEqual(
                            record["classification"], dc.CLASS_PERMANENT
                        )
                        self.assertEqual(record["recovery_source"], "")

        # 15 certificate gaps: all policy-superseded emission cells on the refused
        # captures.  The folded Montgomery certificates (including p256k1) were
        # recovered by the fold.
        certificate_gaps = [
            record
            for record in gap_records
            if record["component"] == "certificate"
        ]
        self.assertEqual(len(certificate_gaps), 15)
        self.assertEqual(
            sum(
                record["classification"] == dc.CLASS_POLICY
                for record in certificate_gaps
            ),
            15,
        )
        self.assertEqual(
            sum(
                record["classification"] == dc.CLASS_RECOVERABLE
                for record in certificate_gaps
            ),
            0,
        )
        self.assertEqual(
            sum(
                record["classification"] == dc.CLASS_PERMANENT
                for record in certificate_gaps
            ),
            0,
        )

        # Every gap row has a scheduled plan entry with a contiguous order.
        plan = stats["gap_plan"]
        self.assertEqual({item["task"] for item in plan}, set(by_task))
        self.assertEqual(
            [item["schedule_order"] for item in plan],
            list(range(1, len(plan) + 1)),
        )
        for item in plan:
            self.assertIn(item["schedule_batch"], (1, 2))
            self.assertTrue(item["actions"])

    def test_report_states_the_boundary(self):
        text = read_text(COMMITTED_MD)
        self.assertIn("evidence-record completeness", text)
        for phrase in dc.BOUNDARY_DOES_NOT_ESTABLISH:
            self.assertIn(phrase, text)
        # The legacy files are deprecation pointers, not stale data.
        self.assertIn("Deprecated", read_text(LEGACY_MD))
        self.assertIn(
            "evidence-record-completeness.csv",
            read_text(LEGACY_CSV),
        )

    def test_audit_refuses_a_malformed_digest(self):
        with tempfile.TemporaryDirectory() as temporary:
            dim_rows = read_table(DIMENSIONS)
            key_rows = read_table(KEYS)
            key_rows[0]["artifact"] = "z" * 64  # 64 chars, not a hex digest
            dimensions = os.path.join(temporary, "dimensions.csv")
            keys = os.path.join(temporary, "keys.csv")
            output = os.path.join(temporary, "completeness.csv")
            write_table(dimensions, dim_rows)
            write_table(keys, key_rows)
            result = run_tool(
                "--audit",
                "--dimensions",
                dimensions,
                "--keys",
                keys,
                "--out",
                output,
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn("refusing:", result.stdout)
            self.assertIn(
                "digest-neither-64-hex-nor-unknown-unavailable", result.stdout
            )
            self.assertFalse(os.path.exists(output))

    def test_audit_refuses_admissible_without_certificate_or_reason(self):
        task = ADMITTED_TASK
        with tempfile.TemporaryDirectory() as temporary:
            dim_rows = read_table(DIMENSIONS)
            key_rows = read_table(KEYS)
            dim_row = next(row for row in dim_rows if row["task"] == task)
            key_row = next(row for row in key_rows if row["task"] == task)
            dim_row["currently_reproducible"] = "no"
            dim_row["currently_reproducible_reason"] = ""
            key_row["certificate"] = "unknown"
            key_row["evidence_key_reason"] = ""
            dimensions = os.path.join(temporary, "dimensions.csv")
            keys = os.path.join(temporary, "keys.csv")
            output = os.path.join(temporary, "completeness.csv")
            write_table(dimensions, dim_rows)
            write_table(keys, key_rows)
            result = run_tool(
                "--audit",
                "--dimensions",
                dimensions,
                "--keys",
                keys,
                "--out",
                output,
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn(
                "currently_admissible=yes-with-no-certificate-and-no-recorded-reason",
                result.stdout,
            )
            self.assertFalse(os.path.exists(output))

    def test_unavailable_component_is_a_named_gap_not_inferred(self):
        task = "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT"
        records, _stats, problems = dc.audit_rows(
            read_table(DIMENSIONS), read_table(KEYS)
        )
        self.assertEqual(problems, [])
        by_component = {
            record["component"]: record
            for record in records
            if record["task"] == task
        }
        certificate = by_component["certificate"]
        self.assertEqual(certificate["state"], "gap")
        self.assertEqual(certificate["present"], "0")
        self.assertEqual(certificate["sha256"], "")
        self.assertTrue(certificate["reason"])
        # The certificate is superseded by policy, never inferred from a sibling.
        self.assertEqual(certificate["classification"], dc.CLASS_POLICY)
        self.assertNotIn(
            "currently_admissible=yes-with-no-certificate-and-no-recorded-reason",
            certificate["reason"],
        )


class SelfTestTests(unittest.TestCase):
    def test_self_test_passes(self):
        result = run_tool("--self-test")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("self_test ok", result.stdout)
        self.assertNotIn("self_test failed", result.stdout)


class SubstitutionControlTests(unittest.TestCase):
    def test_substitution_control_is_a_required_negative_control(self):
        if not os.path.isdir(OBSERVATIONS):
            self.skipTest(
                "LOUD SKIP: certificate-substitution control not exercised "
                f"because the observation store {OBSERVATIONS} is absent"
            )
        if not os.path.isfile(OBSERVATION):
            self.skipTest(
                "LOUD SKIP: certificate-substitution control not exercised "
                f"because {OBSERVATION} is absent"
            )
        before = file_sha256(OBSERVATION)
        # The baseline observation binds a proof-semantics digest read from the
        # locked human-proof tree, so run the control through the sanctioned
        # logged unlock with a temporary exposure log; the tree is re-locked
        # before the subprocess returns.
        with tempfile.TemporaryDirectory() as tmp:
            log_path = os.path.join(tmp, "proof-consultations.jsonl")
            result = subprocess.run(
                [
                    sys.executable,
                    PROOF_ACCESS,
                    "--log",
                    log_path,
                    "unlock-run",
                    "--reason",
                    "unit test: substitution control baseline evidence recomputation",
                    "--operator",
                    "test-suite",
                    "--",
                    sys.executable,
                    TOOL,
                    "--substitution-control",
                    ADMITTED_TASK,
                ],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=False,
            )
            with open(log_path, encoding="utf-8") as handle:
                records = [json.loads(line) for line in handle if line.strip()]
            self.assertEqual(len(records), 1)
            self.assertTrue(records[0]["human_proof_access"])
            self.assertEqual(records[0]["operator"], "test-suite")
        status = subprocess.run(
            [sys.executable, PROOF_ACCESS, "status"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(status.returncode, 0, status.stderr)
        self.assertTrue(json.loads(status.stdout)["locked"])
        # A required control passes only when the substitution is refused.
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        match = re.search(
            r"^substitution_control accepted=(true|false)$",
            result.stdout,
            re.MULTILINE,
        )
        self.assertIsNotNone(match)
        self.assertEqual(
            match.group(1),
            "false",
            "the required negative control accepted a substituted certificate",
        )

        # The refusal must be the adjudication-event mismatch, not a checksum.
        self.assertIn("adjudication:answer_sha256-mismatch", result.stdout)
        refusal_lines = [
            line
            for line in result.stdout.splitlines()
            if line.startswith("  refuse ")
        ]
        self.assertTrue(refusal_lines)
        self.assertTrue(
            any(
                "adjudication:answer_sha256-mismatch" in line
                for line in refusal_lines
            ),
            refusal_lines,
        )

        # The evidence copy lives under /tmp and the original observation is
        # byte-identical afterwards: the control never writes into the evidence
        # tree.
        tampered = re.search(r"^tampered_copy (.+)$", result.stdout, re.MULTILINE)
        self.assertIsNotNone(tampered)
        tampered_path = tampered.group(1)
        self.assertTrue(
            tampered_path.startswith("/tmp/tekmerion-substitution-control/")
        )
        self.assertFalse(
            os.path.abspath(tampered_path).startswith(
                os.path.join(ROOT, "research", "axis-a", "observations")
            )
        )
        self.assertEqual(file_sha256(OBSERVATION), before)

        # The result document records exactly the same outcome.
        result_path = os.path.join(os.path.dirname(tampered_path), "result.json")
        self.assertTrue(os.path.isfile(result_path))
        with open(result_path, "r", encoding="utf-8") as handle:
            document = json.load(handle)
        self.assertIs(document["accepted"], False)
        self.assertTrue(document["refusal"])
        self.assertTrue(
            any(
                "adjudication:answer_sha256-mismatch" in line
                for line in document["refusal"]
            )
        )

    def test_substitution_control_rejects_an_unknown_task(self):
        result = run_tool("--substitution-control", "no.such.TASK")
        self.assertEqual(result.returncode, 2)
        self.assertIn("refusing:", result.stdout)


if __name__ == "__main__":
    unittest.main()
