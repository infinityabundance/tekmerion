#!/usr/bin/env python3
"""Tests for ``tools/dependency_closure.py`` (T11.86.4.4 / T11.86.4.5).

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
DIMENSIONS = os.path.join(ROOT, "research", "axis-a", "evidence-dimensions.csv")
KEYS = os.path.join(ROOT, "research", "axis-a", "evidence-keys.csv")
COMMITTED_CSV = os.path.join(ROOT, "research", "axis-a", "dependency-closure.csv")
OBSERVATION = os.path.join(
    ROOT,
    "research",
    "axis-a",
    "observations",
    "arm__bignum_add__BIGNUM_ADD_CORRECT",
    "observation.json",
)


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


class AuditTests(unittest.TestCase):
    def test_audit_is_deterministic(self):
        with tempfile.TemporaryDirectory() as temporary:
            first = os.path.join(temporary, "first.csv")
            second = os.path.join(temporary, "second.csv")
            one = run_tool("--audit", "--out", first)
            two = run_tool("--audit", "--out", second)
            self.assertEqual(one.returncode, 0, one.stdout + one.stderr)
            self.assertEqual(two.returncode, 0, two.stdout + two.stderr)
            with open(first, "rb") as handle:
                first_bytes = handle.read()
            with open(second, "rb") as handle:
                second_bytes = handle.read()
            self.assertEqual(first_bytes, second_bytes)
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
            output = os.path.join(temporary, "closure.csv")
            result = run_tool("--audit", "--out", output)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            rows = read_table(output)
            self.assertEqual(len(rows), 256 * 17)
            tasks = {row["task"] for row in rows}
            self.assertEqual(len(tasks), 256)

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

            gap_tasks = {row["task"] for row in gap_rows}
            fully_closed = len(tasks) - len(gap_tasks)
            summary = re.search(
                r"^dependency_closed (\d+)/256$", result.stdout, re.MULTILINE
            )
            gaps = re.search(r"^gaps (\d+)$", result.stdout, re.MULTILINE)
            gap_row_line = re.search(
                r"^gap_rows (\d+)$", result.stdout, re.MULTILINE
            )
            self.assertIsNotNone(summary)
            self.assertIsNotNone(gaps)
            self.assertIsNotNone(gap_row_line)
            self.assertEqual(int(summary.group(1)), fully_closed)
            self.assertEqual(int(gaps.group(1)), len(gap_rows))
            self.assertEqual(int(gap_row_line.group(1)), len(gap_tasks))
            self.assertEqual(fully_closed + len(gap_tasks), 256)

    def test_audit_refuses_a_malformed_digest(self):
        with tempfile.TemporaryDirectory() as temporary:
            dim_rows = read_table(DIMENSIONS)
            key_rows = read_table(KEYS)
            key_rows[0]["artifact"] = "z" * 64  # 64 chars, not a hex digest
            dimensions = os.path.join(temporary, "dimensions.csv")
            keys = os.path.join(temporary, "keys.csv")
            output = os.path.join(temporary, "closure.csv")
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
        task = "arm.bignum_add.BIGNUM_ADD_CORRECT"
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
            output = os.path.join(temporary, "closure.csv")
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
        # The row is admissible; the table records *why* the certificate is a
        # gap, so it is a named gap rather than an inferred closure.
        self.assertNotIn(
            "currently_admissible=yes-with-no-certificate-and-no-recorded-reason",
            certificate["reason"],
        )


class SubstitutionControlTests(unittest.TestCase):
    def test_substitution_control_records_a_boolean_and_a_finding(self):
        before = file_sha256(OBSERVATION)
        result = run_tool(
            "--substitution-control", "arm.bignum_add.BIGNUM_ADD_CORRECT"
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        match = re.search(
            r"^substitution_control accepted=(true|false)$",
            result.stdout,
            re.MULTILINE,
        )
        self.assertIsNotNone(match)
        accepted = match.group(1) == "true"
        self.assertIsInstance(accepted, bool)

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

        if accepted:
            # A pass is a finding, not a tool error: it must name the binding
            # that failed to bite.
            self.assertIn("missing_binding:", result.stdout)
        else:
            # Refusal is recorded verbatim, not smoothed into a bare boolean.
            self.assertIn("refusal:", result.stdout)
            refusal_lines = [
                line
                for line in result.stdout.splitlines()
                if line.startswith("  refuse ")
            ]
            self.assertTrue(refusal_lines)
            self.assertIn("adjudication:answer", result.stdout)

        # The result document records exactly the same outcome.
        result_path = os.path.join(os.path.dirname(tampered_path), "result.json")
        self.assertTrue(os.path.isfile(result_path))
        import json

        with open(result_path, "r", encoding="utf-8") as handle:
            document = json.load(handle)
        self.assertIs(document["accepted"], accepted)
        self.assertEqual(
            bool(document["refusal"]), not accepted
        )

    def test_substitution_control_rejects_an_unknown_task(self):
        result = run_tool("--substitution-control", "no.such.TASK")
        self.assertEqual(result.returncode, 2)
        self.assertIn("refusing:", result.stdout)


if __name__ == "__main__":
    unittest.main()
