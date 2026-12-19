#!/usr/bin/env python3
"""Tests for the self-containment pending-repair ledger (T11.119.5).

Covers:
* exact 33 pending rows / 12 distinct names / 37 occurrences and
  mmlemma 3 rows / swlemma 5 rows derived from committed data;
* per-row required fields, strict_admission_eligible=false and pending status;
* deterministic ``--write`` / ``--check`` and drift detection;
* mismatch/missing-input fail-closed behaviour;
* raw-edit / unsanctioned-repair refusal and dry-run hash guards;
* repair-group mapping, shared template groups and provenance lines;
* no mutation of coverage/evidence/answer files.
"""

from __future__ import annotations

import glob
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import pending_repair_ledger as prl  # noqa: E402

TOOL = ROOT / "tools" / "pending_repair_ledger.py"
TASK_PENDING = "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT"


def run_tool(root: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), "--root", str(root), *args],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        check=False,
    )


def make_fixture(tmp: Path) -> Path:
    for rel in (
        prl.COVERAGE_REL,
        prl.SCANNER_REPORT_REL,
        prl.ALLOWLIST_REL,
        prl.STATUS_REPORT_REL,
        prl.EVIDENCE_REFUSALS_REL,
        prl.EMIT_RS_REL,
        prl.SHIFT_IR_REL,
    ):
        target = tmp / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / rel, target)

    scanner = json.loads((ROOT / prl.SCANNER_REPORT_REL).read_text(encoding="utf-8"))
    for row in scanner["rows"]:
        if row.get("status") != "unbound":
            continue
        for rel in (row["answer_path"], row["query_path"]):
            target = tmp / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / rel, target)

    cfg = json.loads((ROOT / prl.ALLOWLIST_REL).read_text(encoding="utf-8"))
    for pattern in cfg["generic_hol_globs"]:
        for match in sorted(glob.glob(str(ROOT / pattern), recursive=True)):
            source = Path(match)
            if not source.is_file():
                continue
            rel = source.relative_to(ROOT)
            target = tmp / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, target)
    return tmp


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class PendingRepairLedgerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = prl.derive_ledger(ROOT)
        cls.summary = cls.report["summary"]
        cls.rows = {row["task"]: row for row in cls.report["rows"]}

    def test_exact_counts_and_shared_name_groups(self):
        s = self.summary
        self.assertEqual(s["pending_repair_rows"], 33)
        self.assertEqual(s["distinct_unbound_identifiers"], 12)
        self.assertEqual(s["unbound_identifier_occurrences"], 37)
        self.assertEqual(s["official_accepted_rows"], 279)
        self.assertEqual(s["strict_admission_eligible_rows"], 0)
        self.assertEqual(s["strict_admission_ineligible_rows"], 33)
        self.assertEqual(s["repair_status_counts"], {"pending_repair": 33})
        self.assertEqual(self.report["official_coverage"]["headline"], "279/898")
        self.assertFalse(self.report["coverage_mutated"])
        self.assertFalse(self.report["raw_answer_mutated"])

        name_groups = self.report["repair_plan"]["name_groups"]
        self.assertEqual(name_groups["mmlemma"]["rows"], 3)
        self.assertEqual(name_groups["swlemma"]["rows"], 5)
        self.assertEqual(name_groups["lemma1"]["rows"], 2)
        self.assertEqual(name_groups["lemma1"]["occurrences"], 3)
        self.assertEqual(name_groups["lemma2"]["rows"], 1)
        self.assertEqual(name_groups["BIGNUM_FROMBEBYTES_4_CORRECT"]["rows"], 4)
        self.assertEqual(len(s["name_groups"]), 12)
        self.assertEqual(len(self.rows), 33)
        self.assertEqual(
            sum(info["rows"] for info in name_groups.values()),
            sum(row["unbound_count"] for row in self.rows.values()),
        )

    def test_per_row_required_fields_and_ineligibility(self):
        required = {
            "task",
            "arch",
            "base",
            "theorem",
            "answer_path",
            "answer_sha256",
            "answer_bytes",
            "unbound_identifiers",
            "unbound_count",
            "required_template_changes",
            "evidence_refs",
            "strict_status",
            "classification",
            "strict_admission_eligible",
            "pending_repair",
            "repair_status",
            "repair_blocked",
            "blocker_codes",
            "template_symbols",
        }
        for task, row in self.rows.items():
            self.assertTrue(required.issubset(row), (task, required - set(row)))
            self.assertEqual(task, f"{row['arch']}.{row['base']}.{row['theorem']}")
            answer_path = ROOT / row["answer_path"]
            self.assertTrue(answer_path.is_file(), row["answer_path"])
            raw = answer_path.read_bytes()
            self.assertEqual(row["answer_bytes"], len(raw))
            self.assertEqual(row["answer_sha256"], hashlib.sha256(raw).hexdigest())
            self.assertEqual(row["strict_status"], "pending_repair_unbound")
            self.assertEqual(row["classification"], "pending_repair_unbound")
            self.assertIs(row["strict_admission_eligible"], False)
            self.assertIs(row["pending_repair"], True)
            self.assertEqual(row["repair_status"], "pending_repair")
            self.assertIs(row["repair_blocked"], True)
            self.assertTrue(row["blocker_codes"])
            self.assertTrue(row["evidence_refs"])
            for ref in row["evidence_refs"]:
                self.assertTrue((ROOT / ref.split("#", 1)[0]).is_file(), ref)

            self.assertGreater(row["unbound_count"], 0)
            self.assertEqual(row["unbound_count"], len(row["unbound_identifiers"]))
            change_ids = [c["identifier"] for c in row["required_template_changes"]]
            self.assertEqual(
                sorted(change_ids),
                sorted(u["name"] for u in row["unbound_identifiers"]),
            )
            for item in row["unbound_identifiers"]:
                self.assertEqual(len(item["lines"]), item["occurrences"])
                self.assertEqual(item["lines"], sorted(item["lines"]))
                self.assertEqual(item["first_line"], item["lines"][0])
                self.assertTrue(all(n > 0 for n in item["lines"]))
            for change in row["required_template_changes"]:
                self.assertIn(change["template_source"], prl.PROVENANCE_SOURCES)
                source_lines = (
                    ROOT / change["template_source"]
                ).read_text(encoding="utf-8").splitlines()
                self.assertGreaterEqual(change["template_declaration_line"], 1)
                self.assertLessEqual(
                    change["template_declaration_line"],
                    change["template_declaration_end_line"],
                )
                self.assertLessEqual(
                    change["template_declaration_end_line"], len(source_lines)
                )
                self.assertTrue(change["name_occurrence_lines_in_template"])
                self.assertTrue(change["candidate_emitter_origins"])
                self.assertIn("known_emitter_history", change)
                self.assertIn("upstream_helper", change)
                self.assertTrue(change["blocker_codes"])
                self.assertTrue(change["summary"])
            self.assertEqual(
                sorted(row["template_symbols"]),
                sorted({c["template_symbol"] for c in row["required_template_changes"]}),
            )

    def test_repair_groups_and_provenance_mapping(self):
        groups = self.report["template_groups"]
        self.assertTrue(groups)
        group_tasks = set()
        for group in groups:
            self.assertEqual(group["row_count"], len(group["tasks"]))
            self.assertTrue(group["identifiers"])
            self.assertTrue(group["change_classes"])
            self.assertTrue(group["repair_summaries"])
            group_tasks.update(group["tasks"])
        self.assertEqual(group_tasks, set(self.rows))

        by_symbol = {
            (g["source"], g["symbol"]): g for g in groups
        }
        self.assertIn(("src/tools/emit.rs", "byte_order_derive"), by_symbol)
        self.assertEqual(
            by_symbol[("src/tools/emit.rs", "byte_order_derive")]["row_count"], 16
        )
        self.assertEqual(
            by_symbol[("src/tools/shift_ir.rs", "shift_small_shr_tactic")][
                "identifiers"
            ],
            ["lemma1", "lemma2"],
        )

        prov_names = self.report["provenance_by_name"]
        self.assertEqual(len(prov_names), 12)
        self.assertEqual(prov_names["mmlemma"]["rows"], 3)
        self.assertEqual(prov_names["swlemma"]["rows"], 5)
        for name, prov in prov_names.items():
            self.assertEqual(prov["identifier"], name)
            self.assertTrue(prov["emitter_origins"])
            for origin in prov["emitter_origins"]:
                self.assertIn(origin["source"], prl.PROVENANCE_SOURCES)
                self.assertTrue(origin["occurrence_lines"])
                line_count = len(
                    (ROOT / origin["source"]).read_text(encoding="utf-8").splitlines()
                )
                self.assertLessEqual(origin["declaration_end_line"], line_count)
            self.assertIn("repair_strategy", prov)
            self.assertIn("upstream_helper", prov)
            self.assertIn("known_emitter_history", prov)

        mm = prov_names["mmlemma"]
        self.assertEqual(
            mm["known_emitter_history"]["initial_emitter_commit"],
            "8c05be4fff0e012021e4432d9111e61ca76086d4",
        )
        sw = prov_names["swlemma"]
        self.assertEqual(
            sw["known_emitter_history"]["initial_emitter_commit"],
            "c91ba8fb8911bd953bd6333cc1927d1f4157235a",
        )
        mm_symbols = {o["symbol"] for o in mm["emitter_origins"]}
        self.assertIn("MONT_P384_MUL_CLOSE", mm_symbols)
        self.assertIn("MONT_AMONTMUL_P384_ALT_CLOSE", mm_symbols)
        sw_symbols = {o["symbol"] for o in sw["emitter_origins"]}
        self.assertIn("MONT_X86_P384_MUL_CLOSE", sw_symbols)
        self.assertIn("MONT_X86_AMONTMUL_P384_ALT_CLOSE", sw_symbols)

        mm_row = self.rows[
            "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT"
        ]
        self.assertEqual(
            mm_row["required_template_changes"][0]["template_symbol"],
            "MONT_P384_MUL_CLOSE",
        )
        sw_row = self.rows[
            "x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT"
        ]
        self.assertEqual(
            sw_row["required_template_changes"][0]["template_symbol"],
            "MONT_X86_MULX_P384_MONTMUL_CLOSE",
        )

    def test_mismatch_and_missing_inputs_fail_closed(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))

            # Missing coverage ledger
            cov = tmp / prl.COVERAGE_REL
            original = cov.read_bytes()
            cov.unlink()
            with self.assertRaises(prl.LedgerError):
                prl.derive_ledger(tmp)
            proc = run_tool(tmp, "--check")
            self.assertEqual(proc.returncode, 2)
            self.assertIn("REFUSED", proc.stderr)
            cov.write_bytes(original)

            # Missing scanner report
            scanner_path = tmp / prl.SCANNER_REPORT_REL
            original = scanner_path.read_bytes()
            scanner_path.unlink()
            with self.assertRaises(prl.LedgerError):
                prl.derive_ledger(tmp)
            scanner_path.write_bytes(original)

            # Scanner summary count disagreement
            scanner = json.loads(original.decode("utf-8"))
            broken = json.loads(json.dumps(scanner))
            broken["summary"]["unbound_rows"] = 32
            scanner_path.write_text(json.dumps(broken), encoding="utf-8")
            with self.assertRaises(prl.LedgerError):
                prl.derive_ledger(tmp)
            scanner_path.write_bytes(original)

            # Answer bytes changed without scanner refresh
            target_answer = tmp / self.rows[TASK_PENDING]["answer_path"]
            original_answer = target_answer.read_bytes()
            target_answer.write_bytes(original_answer + b"\n")
            with self.assertRaises(prl.LedgerError):
                prl.derive_ledger(tmp)
            target_answer.write_bytes(original_answer)

            # Strict status forged to eligible for a pending row
            status_path = tmp / prl.STATUS_REPORT_REL
            original_status = status_path.read_bytes()
            status = json.loads(original_status.decode("utf-8"))
            for status_row in status["rows"]:
                if status_row.get("task") == TASK_PENDING:
                    status_row["strict_admission_eligible"] = True
                    status_row["classification"] = "self_contained_accepted"
                    break
            status_path.write_text(json.dumps(status), encoding="utf-8")
            with self.assertRaises(prl.LedgerError):
                prl.derive_ledger(tmp)
            status_path.write_bytes(original_status)

            # Evidence-refusals manifest missing a task
            refusals_path = tmp / prl.EVIDENCE_REFUSALS_REL
            original_refusals = refusals_path.read_bytes()
            lines = original_refusals.decode("utf-8").splitlines()
            without_row = [
                line for line in lines if not line.startswith(TASK_PENDING + ",")
            ]
            self.assertEqual(len(without_row), len(lines) - 1)
            refusals_path.write_text("\n".join(without_row) + "\n", encoding="utf-8")
            with self.assertRaises(prl.LedgerError):
                prl.derive_ledger(tmp)
            refusals_path.write_bytes(original_refusals)

            # Coverage change without scanner refresh
            cov.write_bytes(original.replace(b'"official_accepted"', b'"unsupported"', 1))
            with self.assertRaises(prl.LedgerError):
                prl.derive_ledger(tmp)
            cov.write_bytes(original)

            # Missing allowlist source file changes live scan result -> refuse
            allow = tmp / prl.ALLOWLIST_REL
            original_allow = allow.read_bytes()
            allow.write_bytes(original_allow + b" ")
            with self.assertRaises(prl.LedgerError):
                prl.derive_ledger(tmp)
            allow.write_bytes(original_allow)

    def test_deterministic_write_check_and_drift(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            first = run_tool(tmp, "--write")
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            self.assertIn("pending_repair_rows=33", first.stdout)
            json_path = tmp / prl.REPORT_JSON_REL
            md_path = tmp / prl.REPORT_MD_REL
            self.assertTrue(json_path.is_file())
            self.assertTrue(md_path.is_file())
            j1 = json_path.read_bytes()
            m1 = md_path.read_bytes()
            second = run_tool(tmp, "--write")
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            self.assertEqual(json_path.read_bytes(), j1)
            self.assertEqual(md_path.read_bytes(), m1)

            check = run_tool(tmp, "--check")
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)
            self.assertIn("pending_repair_ledger: OK", check.stdout)
            self.assertIn("dry_run_unchanged=true", check.stdout)
            md_path.write_text(
                md_path.read_text(encoding="utf-8") + "drift\n", encoding="utf-8"
            )
            drift = run_tool(tmp, "--check")
            self.assertEqual(drift.returncode, 1)
            self.assertIn("DRIFT", drift.stderr)

            # Refuses to use a protected answer/ledger path as a report target.
            cov = tmp / prl.COVERAGE_REL
            before = cov.read_bytes()
            guarded = run_tool(
                tmp, "--write", "--json", prl.COVERAGE_REL, "--md", prl.REPORT_MD_REL
            )
            self.assertEqual(guarded.returncode, 2)
            self.assertIn("REFUSED", guarded.stderr)
            self.assertEqual(cov.read_bytes(), before)

    def test_raw_edit_refusal_and_dry_run_hash_guard(self):
        row = self.rows[TASK_PENDING]
        for protected in (
            prl.COVERAGE_REL,
            row["answer_path"],
            prl.EVIDENCE_REFUSALS_REL,
            prl.STATUS_REPORT_REL,
            prl.SCANNER_REPORT_REL,
        ):
            with self.assertRaises(prl.RawMutationRefused):
                prl.refuse_raw_mutation(protected)
        # The dedicated report path is allowed (only the report files are written).
        prl.refuse_raw_mutation(prl.REPORT_JSON_REL)
        prl.refuse_raw_mutation(prl.REPORT_MD_REL)

        with self.assertRaises(prl.RawMutationRefused):
            prl.require_sanctioned_repair(row)
        with self.assertRaises(prl.RawMutationRefused):
            prl.require_sanctioned_repair(row, evidence=None)
        with self.assertRaises(prl.RawMutationRefused):
            prl.require_sanctioned_repair(row, evidence={"raw_edit": True})
        forged = dict(row)
        forged["strict_admission_eligible"] = True
        with self.assertRaises(prl.RawMutationRefused):
            prl.require_sanctioned_repair(forged)

        partial = {
            "emitter_commit": "abc1234",
            "emission_receipt": "research/receipts/fake-emission.md",
            "evaluator_verdict": "OK",
            "evaluator_receipt": "research/receipts/fake-eval.md",
            "sealed_replay_receipt": "research/receipts/fake-replay.md",
            "admission_channel": "sanctioned",
            "admission_receipt": "research/receipts/fake-admission.md",
            "new_answer_sha256": row["answer_sha256"],
            "live_scanner_status": "self_contained",
        }
        with self.assertRaises(prl.RawMutationRefused):
            prl.require_sanctioned_repair(row, evidence=partial)
        partial["new_answer_sha256"] = "0" * 64
        partial["live_scanner_status"] = "unbound"
        with self.assertRaises(prl.RawMutationRefused):
            prl.require_sanctioned_repair(row, evidence=partial)
        partial["live_scanner_status"] = "self_contained"
        partial["admission_channel"] = "raw-edit"
        with self.assertRaises(prl.RawMutationRefused):
            prl.require_sanctioned_repair(row, evidence=partial)

        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            ledger = prl.derive_ledger(tmp)
            dry = prl.verify_dry_run_plan(tmp, ledger)
            self.assertTrue(dry["coverage_sha256_unchanged"])
            self.assertTrue(dry["answer_hashes_unchanged"])
            self.assertEqual(dry["answer_files_checked"], 33)
            self.assertFalse(dry["raw_mutation_detected"])

            answer_path = tmp / row["answer_path"]
            original_answer = answer_path.read_bytes()
            answer_path.write_bytes(original_answer + b"\n")
            with self.assertRaises(prl.RawMutationRefused):
                prl.verify_dry_run_plan(tmp, ledger)
            answer_path.write_bytes(original_answer)

            cov_path = tmp / prl.COVERAGE_REL
            original_cov = cov_path.read_bytes()
            cov_path.write_bytes(original_cov + b"\n")
            with self.assertRaises(prl.RawMutationRefused):
                prl.verify_dry_run_plan(tmp, ledger)
            cov_path.write_bytes(original_cov)

    def test_no_mutation_of_coverage_evidence_answer_inputs(self):
        protected = [
            prl.COVERAGE_REL,
            prl.SCANNER_REPORT_REL,
            prl.STATUS_REPORT_REL,
            prl.EVIDENCE_REFUSALS_REL,
            prl.ALLOWLIST_REL,
            prl.EMIT_RS_REL,
            prl.SHIFT_IR_REL,
            "research/axis-a/coverage-summary.json",
            "research/axis-a/evidence-dimensions.csv",
        ]
        for row in self.report["rows"]:
            protected.append(row["answer_path"])
            protected.append(row["query_path"])
        before = {rel: sha256_file(ROOT / rel) for rel in protected}
        report = prl.derive_ledger(ROOT)
        dry = prl.verify_dry_run_plan(ROOT, report)
        self.assertEqual(dry["answer_files_checked"], 33)
        proc = run_tool(ROOT, "--check")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        after = {rel: sha256_file(ROOT / rel) for rel in protected}
        self.assertEqual(before, after)


if __name__ == "__main__":
    unittest.main()
