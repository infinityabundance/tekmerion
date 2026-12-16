#!/usr/bin/env python3
"""Tests for tools/marginal_cost.py (T11.111.3 / XCII.688).

Standard library only.  No network, no cargo, no HOL, no proof files read.
The temp-repository tests create a throwaway git repository under a temporary
directory; they never commit or modify the Tekmerion repository.

Run with:
    python3 -m unittest tests.test_marginal_cost -v
"""

from __future__ import annotations

import csv
import hashlib
import importlib.util
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "marginal_cost.py"
COMMITTED_JSON = REPO_ROOT / "research/axis-a/marginal-cost.json"
COMMITTED_MD = REPO_ROOT / "research/axis-a/marginal-cost.md"


def load_tool():
    spec = importlib.util.spec_from_file_location("marginal_cost_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def run_tool(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), *args],
        capture_output=True,
        text=True,
        cwd=str(REPO_ROOT),
    )


def git(repo: Path, *args: str) -> str:
    completed = subprocess.run(
        [
            "git",
            "-C",
            str(repo),
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            *args,
        ],
        capture_output=True,
        text=True,
    )
    if completed.returncode != 0:
        raise AssertionError(
            f"git {' '.join(args)} failed rc={completed.returncode}: "
            f"{completed.stderr}"
        )
    return completed.stdout


def write(repo: Path, rel: str, content: str) -> None:
    path = repo / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


class FooterParserTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tool = load_tool()

    def test_numeric_and_labeled_lines_are_summed(self) -> None:
        text = (
            "# Receipt\n\n"
            "<!-- TEKMERION_HARNESS_SESSIONS -->\n"
            "kernel_sessions=2 elapsed_s=1.500 max_session_s=1.000 nonzero_rc=0\n"
            "verify_ledger kernel_sessions=3 elapsed_s=2.250 "
            "max_session_s=2.000 nonzero_rc=1\n"
            "<!-- END TEKMERION_HARNESS_SESSIONS -->\n"
        )
        parsed, skipped = self.tool.parse_receipt_markers(
            "research/receipts/fixture.md", text.encode("utf-8")
        )
        self.assertEqual(skipped, [])
        self.assertIsNotNone(parsed)
        assert parsed is not None
        self.assertEqual(parsed["kernel_sessions"], 5)
        self.assertEqual(parsed["elapsed_s"], "3.750")
        self.assertEqual(parsed["max_session_s"], "2.000")
        self.assertEqual(parsed["nonzero_rc"], 1)
        self.assertEqual(len(parsed["components"]), 2)
        self.assertIsNone(parsed["components"][0]["label"])
        self.assertEqual(parsed["components"][1]["label"], "verify_ledger")

    def test_template_and_demo_blocks_are_explicitly_skipped(self) -> None:
        template = (
            "# Erratum\n\n```text\n"
            "<!-- TEKMERION_HARNESS_SESSIONS -->\n"
            "kernel_sessions=<n> elapsed_s=<sum 3dp> max_session_s=<n> "
            "nonzero_rc=<n>\n"
            "<!-- END TEKMERION_HARNESS_SESSIONS -->\n"
            "```\n"
        )
        parsed, skipped = self.tool.parse_receipt_markers(
            "research/receipts/template.md", template.encode("utf-8")
        )
        self.assertIsNone(parsed)
        self.assertEqual([item["reason"] for item in skipped], ["non-numeric-template"])

        demo = (
            "# Harness\n\n```text\n"
            "$ cat /tmp/demo-receipt.md\n"
            "<!-- TEKMERION_HARNESS_SESSIONS -->\n"
            "kernel_sessions=1 elapsed_s=0.024 max_session_s=0.024 nonzero_rc=0\n"
            "<!-- END TEKMERION_HARNESS_SESSIONS -->\n"
            "```\n"
        )
        parsed, skipped = self.tool.parse_receipt_markers(
            "research/receipts/demo.md", demo.encode("utf-8")
        )
        self.assertIsNone(parsed)
        self.assertEqual(
            [item["reason"] for item in skipped], ["demo-or-quoted-other-receipt"]
        )

        genuine = (
            "# Verified\n\n```text\n"
            "$ python3 tools/session_budget.py --ledger /tmp/l.jsonl "
            "--receipt research/receipts/genuine.md\n"
            "<!-- TEKMERION_HARNESS_SESSIONS -->\n"
            "kernel_sessions=7 elapsed_s=12.345 max_session_s=9.000 nonzero_rc=2\n"
            "<!-- END TEKMERION_HARNESS_SESSIONS -->\n"
            "```\n"
        )
        parsed, skipped = self.tool.parse_receipt_markers(
            "research/receipts/genuine.md", genuine.encode("utf-8")
        )
        self.assertEqual(skipped, [])
        self.assertIsNotNone(parsed)
        assert parsed is not None
        self.assertEqual(parsed["kernel_sessions"], 7)
        self.assertEqual(parsed["elapsed_s"], "12.345")

        other = (
            "# Other\n\n```text\n"
            "$ python3 tools/session_budget.py --ledger /tmp/l.jsonl "
            "--receipt /tmp/other.md\n"
            "<!-- TEKMERION_HARNESS_SESSIONS -->\n"
            "kernel_sessions=7 elapsed_s=12.345 max_session_s=9.000 nonzero_rc=2\n"
            "<!-- END TEKMERION_HARNESS_SESSIONS -->\n"
            "```\n"
        )
        parsed, skipped = self.tool.parse_receipt_markers(
            "research/receipts/mine.md", other.encode("utf-8")
        )
        self.assertIsNone(parsed)
        self.assertEqual([item["reason"] for item in skipped], ["footer-for-other-receipt"])

    def test_committed_erratum_correction_is_parsed_not_hardcoded(self) -> None:
        erratum = (
            "# Erratum\n\n"
            "- **Historical receipt left untouched:** `research/receipts/target.md`\n\n"
            "That footer was **hand-computed**, not produced by "
            "`tools/session_budget.py`.\n\n"
            "Verbatim output of `python3 tools/session_budget.py --ledger /tmp/l.jsonl`:\n\n"
            "```\n"
            "kernel_sessions=11 elapsed_s=99.125 max_session_s=42.000 nonzero_rc=3\n"
            "```\n\n"
            "This erratum supersedes the footer numbers only.\n"
        )
        corrections = self.tool.parse_erratum_corrections(
            {
                "research/receipts/erratum.md": (
                    erratum.encode("utf-8"),
                    erratum,
                )
            }
        )
        self.assertIn("research/receipts/target.md", corrections)
        item = corrections["research/receipts/target.md"]
        self.assertEqual(item["correction_receipt"], "research/receipts/erratum.md")
        self.assertEqual(item["kernel_sessions"], 11)
        self.assertEqual(item["elapsed_s"], "99.125")
        self.assertEqual(item["max_session_s"], "42.000")
        self.assertEqual(item["nonzero_rc"], 3)


class FixtureRepoTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="tekmerion-marginal-cost-")
        self.repo = Path(self.tmp.name)
        git(self.repo, "init", "-q")
        git(self.repo, "config", "core.autocrlf", "false")
        git(self.repo, "config", "user.name", "Test")
        git(self.repo, "config", "user.email", "test@example.invalid")
        git(self.repo, "config", "commit.gpgsign", "false")
        git(self.repo, "config", "core.hooksPath", "/dev/null")

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def commit_and_tag(self, message: str, tag: str | None = None) -> None:
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", message)
        if tag is not None:
            git(self.repo, "tag", tag)

    def coverage(self, rows: list[tuple[str, str, str, str, str, str, str, str]]) -> str:
        buffer = io.StringIO()
        writer = csv.writer(buffer, lineterminator="\n")
        writer.writerow(
            [
                "task",
                "arch",
                "op",
                "family",
                "status",
                "solver",
                "provenance",
                "construction",
            ]
        )
        writer.writerows(rows)
        return buffer.getvalue()

    def test_fixture_metric_is_derived_not_hand_entered(self) -> None:
        task_a = "arm.bignum_add.BIGNUM_ADD_CORRECT"
        task_b = "x86.bignum_sub.BIGNUM_SUB_CORRECT"
        task_u = "arm.bignum_mul.BIGNUM_MUL_CORRECT"

        write(
            self.repo,
            "research/axis-a/coverage.csv",
            self.coverage(
                [
                    (task_a, "arm", "add", "f1", "official_accepted", "solver-free", "structural", "generated:research/receipts/r1.md"),
                    (task_u, "arm", "mul", "f3", "unsupported", "solver-free", "structural", ""),
                ]
            ),
        )
        write(
            self.repo,
            "research/axis-a/current-emission.csv",
            "task,matches\n" + f"{task_a},yes\n",
        )
        write(
            self.repo,
            "research/axis-a/kernel-lemmas.json",
            json.dumps({"lemmas": [{"id": "K1"}]}, sort_keys=True) + "\n",
        )
        write(
            self.repo,
            "research/axis-a/conservation-lemmas.json",
            json.dumps({"lemmas": []}, sort_keys=True) + "\n",
        )
        write(
            self.repo,
            "src/tools/arith_derive/pass_close_primitives.rs",
            "pub const ALPHA: &str = alpha_text!();\n"
            "pub const BETA: &str = beta_text!();\n",
        )
        write(self.repo, "research/dev-corpus/shared/a.ml", "let a = 1\n")
        write(self.repo, "research/receipts/r1.md", "# R1\n\nNo footer recorded.\n")
        self.commit_and_tag("base", "v0.1.0")

        # Second snapshot: one more accepted row, a measured construction
        # receipt, two new named primitives, one new shared file, one record.
        write(
            self.repo,
            "research/axis-a/coverage.csv",
            self.coverage(
                [
                    (task_a, "arm", "add", "f1", "official_accepted", "solver-free", "structural", "generated:research/receipts/r1.md"),
                    (task_b, "x86", "sub", "f2", "official_accepted", "solver-free", "structural", "generated:research/receipts/r2.md"),
                    (task_u, "arm", "mul", "f3", "unsupported", "solver-free", "structural", ""),
                ]
            ),
        )
        write(
            self.repo,
            "research/axis-a/current-emission.csv",
            "task,matches\n" + f"{task_a},yes\n{task_b},no\n",
        )
        write(
            self.repo,
            "research/axis-a/kernel-lemmas.json",
            json.dumps({"lemmas": [{"id": "K1"}]}, sort_keys=True) + "\n",
        )
        write(
            self.repo,
            "src/tools/arith_derive/pass_close_primitives.rs",
            "pub const ALPHA: &str = alpha_text!();\n"
            "pub const BETA: &str = beta_text!();\n"
            "pub const GAMMA: &str = gamma_text!();\n"
            "pub const DELTA: &str = delta_text!();\n",
        )
        write(self.repo, "research/dev-corpus/shared/b.ml", "let b = 2\n")
        write(
            self.repo,
            "research/receipts/r2.md",
            "# R2\n\n"
            "<!-- TEKMERION_HARNESS_SESSIONS -->\n"
            "kernel_sessions=6 elapsed_s=20.000 max_session_s=6.000 nonzero_rc=0\n"
            "<!-- END TEKMERION_HARNESS_SESSIONS -->\n",
        )
        record = {
            "schema": "tekmerion.construction-record/1",
            "task": task_b,
            "method": "templated",
            "independently_constructed": False,
            "emitter_reproduces": True,
            "hand_choices": {
                "count": 1,
                "still_hand_supplied": 0,
                "routine_specific_hand_authored_texts": 1,
                "hand_authored_texts": [
                    {
                        "name": "T",
                        "kind": "text",
                        "routine_specific": True,
                        "independently_derived": False,
                        "used_by_emitter": True,
                        "lines": 5,
                    },
                    {
                        "name": "D",
                        "kind": "decision",
                        "routine_specific": True,
                        "independently_derived": False,
                        "used_by_emitter": True,
                        "part_of": "T",
                    },
                ],
            },
            "exposure": {
                "exposure_class": "candidate-clean",
                "human_proof_consulted": "no",
            },
        }
        record_text = json.dumps(record, indent=2, sort_keys=True) + "\n"
        record_rel = f"research/axis-a/construction-records/{task_b}.construction.json"
        write(self.repo, record_rel, record_text)
        record_sha = hashlib.sha256(record_text.encode("utf-8")).hexdigest()
        write(
            self.repo,
            "research/axis-a/construction-records/hand-choices.csv",
            "task,count,still_hand_supplied,"
            "routine_specific_hand_authored_texts,record_sha256\n"
            f"{task_b},1,0,1,{record_sha}\n",
        )
        self.commit_and_tag("second", "v0.1.1")

        out_json = self.repo / "out/metric.json"
        out_md = self.repo / "out/metric.md"
        first = run_tool(
            "--root",
            str(self.repo),
            "--out-json",
            str(out_json),
            "--out-md",
            str(out_md),
        )
        self.assertEqual(first.returncode, 0, first.stderr)
        first_json = out_json.read_text(encoding="utf-8")
        first_md = out_md.read_text(encoding="utf-8")
        second = run_tool(
            "--root",
            str(self.repo),
            "--out-json",
            str(out_json),
            "--out-md",
            str(out_md),
        )
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(first_json, out_json.read_text(encoding="utf-8"))
        self.assertEqual(first_md, out_md.read_text(encoding="utf-8"))

        doc = json.loads(first_json)
        summary = doc["current_summary"]
        self.assertEqual(summary["coverage_rows"], 3)
        self.assertEqual(summary["accepted"], 2)
        self.assertEqual(summary["unsupported"], 1)
        self.assertEqual(summary["accepted_by_arch"], {"arm": 1, "x86": 1})
        self.assertEqual(summary["accepted_by_construction_kind"], {"generated": 2})
        self.assertEqual(summary["accepted_rows_with_measured_construction_receipt"], 1)
        self.assertEqual(
            summary["accepted_rows_without_measured_construction_receipt"], 1
        )
        self.assertEqual(summary["accepted_rows_with_construction_record"], 1)
        self.assertEqual(summary["accepted_rows_without_construction_record"], 1)
        self.assertEqual(summary["receipts_with_measured_footer"], 1)
        self.assertEqual(
            summary["measured_sessions_total"]["kernel_sessions"], 6
        )
        self.assertEqual(summary["measured_sessions_total"]["elapsed_s"], "20.000")
        self.assertEqual(doc["current_emission"]["tasks_equal_accepted_set"], True)
        self.assertEqual(doc["current_emission"]["matches"], {"no": 1, "yes": 1})

        self.assertEqual(doc["construction_records"]["summary"]["record_count"], 1)
        self.assertEqual(
            doc["construction_records"]["summary"][
                "routine_specific_hand_authored_texts"
            ],
            1,
        )
        self.assertEqual(
            doc["construction_records"]["summary"]["routine_specific_hand_authored_decisions"],
            1,
        )
        self.assertEqual(
            doc["construction_records"]["summary"]["hand_choices_ledger"][
                "ledger_reconciliation"
            ]["status"],
            "ok",
        )
        self.assertEqual(len(doc["windows"]), 2)
        window = doc["windows"][0]
        self.assertEqual(window["id"], "v0.1.0..v0.1.1")
        self.assertEqual(window["accepted_delta"], 1)
        self.assertEqual(window["accepted_added"], [task_b])
        self.assertEqual(window["added_by_arch"], {"x86": 1})
        self.assertEqual(window["added_by_op"], {"sub": 1})
        self.assertEqual(window["added_by_family"], {"f2": 1})
        self.assertEqual(window["new_mathematical_primitives"]["total_delta"], 2)
        self.assertEqual(window["shared_library_files"]["delta"], 1)
        self.assertEqual(
            window["construction_records"]["deltas"][
                "routine_specific_hand_authored_texts"
            ],
            1,
        )
        self.assertEqual(
            window["construction_records"]["deltas"]["hand_authored_decisions"], 1
        )
        linked = window["construction_linked"]
        self.assertEqual(linked["status"], "measured-linked-construction-receipts")
        self.assertEqual(linked["linked_rows"], 1)
        self.assertEqual(linked["measured_receipts"], ["research/receipts/r2.md"])
        self.assertEqual(linked["kernel_sessions"], 6)
        self.assertEqual(
            linked["marginal_kernel_sessions_per_additional_accepted_theorem"]["value"],
            "6.000000",
        )
        self.assertEqual(
            linked["marginal_elapsed_s_per_additional_accepted_theorem"]["value"],
            "20.000000",
        )
        self.assertEqual(
            window["all_measured_receipts_in_window"]["kernel_sessions"], 6
        )
        head_window = doc["windows"][1]
        self.assertEqual(head_window["id"], "v0.1.1..HEAD")
        self.assertEqual(head_window["accepted_delta"], 0)
        self.assertEqual(
            head_window["all_measured_receipts_in_window"]["status"], "not-recorded"
        )
        self.assertIsNone(
            head_window["all_measured_receipts_in_window"][
                "marginal_kernel_sessions_per_additional_accepted_theorem"
            ]["value"]
        )
        self.assertEqual(
            head_window["construction_linked"]["status"], "not-recorded"
        )
        missing = doc["missing_data"]
        self.assertEqual(missing["accepted_rows_with_measured_construction_receipt"], 1)
        self.assertEqual(
            missing["accepted_rows_without_measured_construction_receipt"], 1
        )
        self.assertEqual(missing["windows_total"], 2)
        self.assertEqual(missing["windows_with_measured_receipts"], ["v0.1.0..v0.1.1"])
        self.assertEqual(
            missing["windows_without_measured_receipts"], ["v0.1.1..HEAD"]
        )
        self.assertIn("not-recorded", first_md)
        self.assertTrue(
            all(len(item["sha256"]) == 64 for item in doc["inputs"])
        )
        self.assertNotIn(str(self.repo), first_json)
        self.assertNotIn(str(self.repo), first_md)

    def test_bad_hand_choices_digest_fails_closed(self) -> None:
        task = "arm.bignum_add.BIGNUM_ADD_CORRECT"
        write(
            self.repo,
            "research/axis-a/coverage.csv",
            self.coverage(
                [
                    (task, "arm", "add", "f1", "official_accepted", "solver-free", "structural", "generated:research/receipts/r.md"),
                ]
            ),
        )
        write(self.repo, "research/axis-a/current-emission.csv", "task,matches\n" + f"{task},yes\n")
        write(self.repo, "research/axis-a/kernel-lemmas.json", '{"lemmas": []}\n')
        write(self.repo, "research/axis-a/conservation-lemmas.json", '{"lemmas": []}\n')
        write(self.repo, "research/receipts/r.md", "# R\n")
        record = {
            "task": task,
            "method": "emitter",
            "hand_choices": {
                "count": 0,
                "still_hand_supplied": 0,
                "hand_authored_texts": [],
            },
        }
        write(
            self.repo,
            f"research/axis-a/construction-records/{task}.construction.json",
            json.dumps(record, sort_keys=True) + "\n",
        )
        write(
            self.repo,
            "research/axis-a/construction-records/hand-choices.csv",
            "task,count,still_hand_supplied,"
            "routine_specific_hand_authored_texts,record_sha256\n"
            f"{task},0,0,0,{'0' * 64}\n",
        )
        self.commit_and_tag("base", "v0.1.0")
        completed = run_tool(
            "--root",
            str(self.repo),
            "--out-json",
            str(self.repo / "out.json"),
            "--out-md",
            str(self.repo / "out.md"),
        )
        self.assertEqual(completed.returncode, 2)
        self.assertIn("record-sha-mismatch", completed.stderr)


class RepoArtifactTests(unittest.TestCase):
    def test_committed_artifacts_are_fresh_and_deterministic(self) -> None:
        checked = run_tool("--check")
        self.assertEqual(checked.returncode, 0, checked.stderr)
        self.assertIn("marginal_cost: check=ok", checked.stdout)
        self.assertTrue(COMMITTED_JSON.is_file())
        self.assertTrue(COMMITTED_MD.is_file())
        with tempfile.TemporaryDirectory(prefix="tekmerion-mc-det-") as tmp:
            out_json = Path(tmp) / "a.json"
            out_md = Path(tmp) / "a.md"
            first = run_tool(
                "--out-json", str(out_json), "--out-md", str(out_md)
            )
            self.assertEqual(first.returncode, 0, first.stderr)
            json_bytes = out_json.read_bytes()
            md_bytes = out_md.read_bytes()
            second = run_tool(
                "--out-json", str(out_json), "--out-md", str(out_md)
            )
            self.assertEqual(second.returncode, 0, second.stderr)
            self.assertEqual(json_bytes, out_json.read_bytes())
            self.assertEqual(md_bytes, out_md.read_bytes())
            self.assertEqual(json_bytes, COMMITTED_JSON.read_bytes())
            self.assertEqual(md_bytes, COMMITTED_MD.read_bytes())

    def test_committed_metric_reconciles_with_coverage_and_ledgers(self) -> None:
        doc = json.loads(COMMITTED_JSON.read_text(encoding="utf-8"))
        with (REPO_ROOT / "research/axis-a/coverage.csv").open(
            newline="", encoding="utf-8"
        ) as handle:
            coverage_rows = list(csv.DictReader(handle))
        accepted = [
            row for row in coverage_rows if row["status"] == "official_accepted"
        ]
        summary = doc["current_summary"]
        self.assertEqual(summary["coverage_rows"], len(coverage_rows))
        self.assertEqual(summary["accepted"], len(accepted))
        self.assertEqual(
            summary["unsupported"],
            sum(1 for row in coverage_rows if row["status"] == "unsupported"),
        )
        self.assertEqual(
            sum(summary["accepted_by_arch"].values()), len(accepted)
        )
        self.assertEqual(
            sum(summary["accepted_by_construction_kind"].values()), len(accepted)
        )
        self.assertEqual(
            sum(summary["accepted_by_provenance"].values()), len(accepted)
        )
        self.assertEqual(sum(summary["accepted_by_solver"].values()), len(accepted))
        self.assertEqual(
            summary["accepted_rows_with_measured_construction_receipt"]
            + summary["accepted_rows_without_measured_construction_receipt"],
            len(accepted),
        )
        self.assertEqual(
            summary["accepted_rows_with_construction_record"]
            + summary["accepted_rows_without_construction_record"],
            len(accepted),
        )
        self.assertEqual(
            summary["construction_receipts_with_measured_footer"]
            + summary["construction_receipts_without_measured_footer"],
            summary["construction_receipts_referenced"],
        )
        self.assertEqual(
            len(doc["accepted_rows"]), len(accepted)
        )
        self.assertEqual(
            sum(entry["kernel_sessions"] for entry in doc["receipts"]["measured"]),
            summary["measured_sessions_total"]["kernel_sessions"],
        )
        for window in doc["windows"]:
            self.assertEqual(
                window["accepted_end"] - window["accepted_start"],
                window["accepted_delta"],
            )
            self.assertEqual(
                window["accepted_added_count"] - window["accepted_removed_count"],
                window["accepted_delta"],
            )
        for input_entry in doc["inputs"]:
            self.assertRegex(input_entry["sha256"], r"^[0-9a-f]{64}$")
        mounted_root = "/" + "mnt/"
        self.assertNotIn(mounted_root, COMMITTED_JSON.read_text(encoding="utf-8"))
        self.assertNotIn(mounted_root, COMMITTED_MD.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
