#!/usr/bin/env python3
"""Template provenance map and row exposure-tag tests (T11.119.6).

Checks the committed template provenance map, row-level view, schema tag,
construction-record propagation and emitter source comments.  Negative tests
mutate temporary copies only; no proof file, network, cargo/OCaml/HOL command
or tracked repository file is touched.
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import template_provenance as tp  # noqa: E402

MAP_JSON = REPO / tp.MAP_JSON_REL
MAP_MD = REPO / tp.MAP_MD_REL
ROWS_JSON = REPO / tp.ROWS_JSON_REL
ROWS_MD = REPO / tp.ROWS_MD_REL
SCRIPT = REPO / "tools" / "template_provenance.py"
MAX_BLOB_BYTES = 8 * 1024 * 1024


class TemplateProvenanceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.map_bytes = MAP_JSON.read_bytes()
        cls.map_doc = json.loads(cls.map_bytes)
        cls.rows_bytes = ROWS_JSON.read_bytes()
        cls.rows_doc = json.loads(cls.rows_bytes)
        cls.map_sha = hashlib.sha256(cls.map_bytes).hexdigest()

    def test_committed_map_counts_and_classes(self) -> None:
        doc = self.map_doc
        self.assertEqual(doc["schema"], tp.SCHEMA_ID)
        self.assertEqual(doc["generated_by"], "tools/template_provenance.py")
        counts = doc["counts"]
        self.assertEqual(counts["templates_total"], len(doc["templates"]))
        self.assertEqual(counts["templates_total"], 81)
        self.assertEqual(counts["const_templates"], 77)
        self.assertEqual(counts["dynamic_templates"], 4)
        self.assertEqual(counts["consulted_proof_derived"], 44)
        self.assertEqual(counts["pre_lock_unknown"], 31)
        self.assertEqual(counts["pre_lock_local_source"], 3)
        self.assertEqual(counts["post_lock_no_human_proof_recorded"], 3)
        self.assertEqual(counts["unknown_needs_review"], 0)
        self.assertEqual(counts["unknown_introducing_commit"], 0)
        self.assertEqual(counts["with_proof_local_helpers"], 21)
        self.assertEqual(
            counts["by_exposure_class"],
            {
                "consulted-proof-derived": 44,
                "post-lock-no-human-proof-recorded": 3,
                "pre-lock-local-source": 3,
                "pre-lock-unknown": 31,
            },
        )
        self.assertEqual(
            sum(counts["by_exposure_class"].values()), counts["templates_total"]
        )
        self.assertEqual(doc["exposure_classes"], tp.LEGACY_BY_ORIGIN)
        ids = [item["id"] for item in doc["templates"]]
        self.assertEqual(len(ids), len(set(ids)))
        for item in doc["templates"]:
            self.assertIn(item["exposure_class"], tp.ORIGIN_EXPOSURE_CLASSES)
            self.assertEqual(
                item["legacy_exposure_class"],
                tp.LEGACY_BY_ORIGIN[item["exposure_class"]],
            )
            self.assertFalse(item["independently_built"])
            self.assertRegex(item["introducing_commit"], r"^[0-9a-f]{40}$")
            self.assertEqual(item["history_status"], "determined")
            self.assertTrue(item["evidence"])
            for evidence in item["evidence"]:
                self.assertTrue((REPO / evidence["path"]).is_file(), evidence["path"])
            self.assertTrue((REPO / item["file"]).is_file(), item["file"])
        self.assertEqual(len(doc["related_lemma_sources"]), 8)

    def test_committed_row_view_counts_and_separation(self) -> None:
        doc = self.rows_doc
        self.assertEqual(doc["schema"], tp.ROWS_SCHEMA_ID)
        self.assertEqual(doc["generated_by"], "tools/template_provenance.py")
        counts = doc["counts"]
        self.assertEqual(counts["accepted_rows"], 279)
        self.assertEqual(counts["accepted_rows"], len(doc["rows"]))
        self.assertEqual(counts["rows_with_template_match"], 108)
        self.assertEqual(counts["rows_without_template_match"], 171)
        self.assertEqual(
            counts["rows_by_self_contained_status"],
            {"self_contained": 246, "unbound": 33},
        )
        self.assertEqual(
            counts["rows_by_row_construction_exposure_class"],
            {"development-exposed": 118, "unknown": 161},
        )
        self.assertEqual(
            counts["rows_by_template_origin_exposure_summary"],
            {
                "consulted-proof-derived": 107,
                "mixed": 5,
                "post-lock-no-human-proof-recorded": 1,
                "pre-lock-local-source": 1,
                "pre-lock-unknown": 165,
            },
        )
        self.assertEqual(
            counts["rows_by_origin_resolution"],
            {
                "classified-from-construction-receipt": 171,
                "matched-template": 108,
            },
        )
        self.assertEqual(
            counts["rows_without_template_match_by_origin_exposure"],
            {"consulted-proof-derived": 24, "pre-lock-unknown": 147},
        )
        self.assertEqual(
            counts["rows_by_construction_lock_relation"],
            {"post-lock": 3, "pre-lock": 276},
        )
        self.assertNotIn("unknown-needs-review", counts["rows_by_template_origin_exposure_summary"])
        self.assertEqual(counts["templates_with_accepted_rows"], 69)
        self.assertEqual(len(doc["accepted_rows_by_template"]), 69)
        lock = doc["scope"]["lock"]
        self.assertEqual(lock["history_status"], "determined")
        self.assertEqual(lock["commit"], "84b59dba7e3a9e0da6092d7e91d288789f340dd4")
        self.assertEqual(lock["timestamp"], "2026-12-16T10:42:19Z")
        tasks = [row["task"] for row in doc["rows"]]
        self.assertEqual(len(tasks), len(set(tasks)))
        self.assertEqual(tasks, sorted(tasks))
        for row in doc["rows"]:
            self.assertFalse(row["independently_constructed_claim"])
            self.assertEqual(
                row["strict_admission_eligible"],
                row["self_contained_status"] == "self_contained",
            )
            self.assertEqual(row["construction_lock_relation"], "pre-lock" if row["construction_receipt_timestamp"] < lock["timestamp"] else "post-lock")
            if row["self_contained_status"] == "unbound":
                self.assertTrue(row["unbound_identifiers"])
                self.assertFalse(row["strict_admission_eligible"])
            else:
                self.assertEqual(row["unbound_identifiers"], [])
            if row["template_ids"]:
                self.assertEqual(row["origin_resolution"], "matched-template")
                self.assertIsNone(row["origin_classification"])
                self.assertNotEqual(
                    row["template_origin_exposure_summary"], "unknown-needs-review"
                )
                self.assertTrue(row["template_tags"])
                self.assertEqual(
                    set(row["template_origin_exposure_classes"]),
                    {tag["exposure_class"] for tag in row["template_tags"]},
                )
            else:
                self.assertEqual(
                    row["origin_resolution"], "classified-from-construction-receipt"
                )
                oc = row["origin_classification"]
                self.assertIsInstance(oc, dict)
                self.assertEqual(oc["status"], "classified")
                self.assertRegex(oc["introducing_commit"], r"^[0-9a-f]{40}$")
                self.assertTrue(oc["route_id"])
                self.assertTrue(oc["source_files"])
                self.assertTrue(oc["evidence"])
                for ev in oc["evidence"]:
                    self.assertTrue((REPO / ev["path"]).is_file(), ev["path"])
                self.assertEqual(
                    row["template_origin_exposure_summary"], oc["exposure_class"]
                )
                self.assertEqual(
                    row["template_origin_exposure_classes"], [oc["exposure_class"]]
                )
                self.assertIn(
                    row["template_origin_exposure_summary"], tp.ORIGIN_EXPOSURE_CLASSES
                )
                self.assertEqual(oc["lock_relation"], row["construction_lock_relation"])
        self.assertEqual(
            sum(len(v) for v in doc["accepted_rows_by_template"].values()),
            sum(len(row["template_ids"]) for row in doc["rows"]),
        )

    def test_unmatched_route_classification_spot_checks(self) -> None:
        rows = {row["task"]: row for row in self.rows_doc["rows"]}
        # A pre-lock structural route with no human-proof consultation record.
        r = rows["x86.bignum_add.BIGNUM_ADD_CORRECT"]
        self.assertEqual(r["template_origin_exposure_summary"], "pre-lock-unknown")
        self.assertEqual(r["origin_classification"]["route_id"], "src/tools/emit.rs::arith_close_x86")
        self.assertEqual(
            r["origin_classification"]["introducing_commit"],
            "58ed4fae32bb74e570a10a2b8b48a2de056955e1",
        )
        self.assertEqual(r["construction_lock_relation"], "pre-lock")
        # A route whose receipt explicitly disclosed human-proof consultation.
        r = rows["arm.bignum_add.BIGNUM_ADD_CORRECT"]
        self.assertEqual(r["template_origin_exposure_summary"], "consulted-proof-derived")
        self.assertIn("bignum_add.ml", r["origin_classification"]["human_proof_consulted"])
        r = rows["arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT"]
        self.assertEqual(r["template_origin_exposure_summary"], "consulted-proof-derived")
        # Disclosed-dev rows keep unknown origin exposure but development-exposed construction.
        r = rows["x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT"]
        self.assertEqual(r["template_origin_exposure_summary"], "pre-lock-unknown")
        self.assertEqual(r["row_construction_exposure_class"], "development-exposed")
        self.assertIn(
            "construction_exposure_override", r["origin_classification"]
        )
        # Explicit unknown exposure from the receipt/ledger remains explicit.
        r = rows["x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT"]
        self.assertEqual(r["template_origin_exposure_summary"], "pre-lock-unknown")
        self.assertIn("exposure=unknown", r["origin_classification"]["human_proof_consulted"])
        # No 171-row class remains unknown-needs-review.
        self.assertEqual(
            sum(
                1
                for row in self.rows_doc["rows"]
                if not row["template_ids"]
                and row["template_origin_exposure_summary"] == "unknown-needs-review"
            ),
            0,
        )

    def test_source_tags_schema_and_construction_records(self) -> None:
        self.assertEqual(tp.check_tags(REPO, self.map_doc), 0)
        self.assertEqual(tp.check_schema(REPO), 0)
        self.assertEqual(
            tp.check_construction_records(REPO, self.map_doc, self.rows_doc, self.map_sha),
            0,
        )
        self.assertEqual(tp._census_freshness_problems(REPO), [])

        record_dir = REPO / tp.RECORDS_DIR_REL
        records = sorted(record_dir.glob("*.construction.json"))
        self.assertEqual(len(records), 7)
        for path in records:
            record = json.loads(path.read_text(encoding="utf-8"))
            tag = record.get("template_provenance")
            self.assertIsInstance(tag, dict, path.name)
            self.assertEqual(tag["schema"], tp.CONSTRUCTION_TAG_SCHEMA)
            self.assertEqual(tag["map"], tp.MAP_JSON_REL)
            self.assertEqual(tag["map_sha256"], self.map_sha)
            self.assertGreaterEqual(len(tag["templates"]), 1)
            self.assertTrue(tag["self_contained_claim_separate"])
            self.assertFalse(tag["independently_built_claim"])
            self.assertIn(
                tag["row_construction_exposure_class"], tp.LEGACY_EXPOSURE_CLASSES
            )
            for entry in tag["templates"]:
                self.assertIn(entry["exposure_class"], tp.ORIGIN_EXPOSURE_CLASSES)
                self.assertTrue(entry["evidence"])

    def test_negative_mutations_are_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for rel in tp.TAG_FILES:
                dest = root / rel
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(REPO / rel, dest)
            self.assertEqual(tp.check_tags(root, self.map_doc), 0)
            emit = root / tp.EMIT_REL
            original_emit = emit.read_text(encoding="utf-8")
            lines = original_emit.splitlines()
            tagged = next(i for i, line in enumerate(lines) if "// TEMPLATE_PROVENANCE" in line)
            lines[tagged] = "// TEMPLATE_PROVENANCE tampered"
            emit.write_text("\n".join(lines) + "\n", encoding="utf-8")
            self.assertNotEqual(tp.check_tags(root, self.map_doc), 0)
            emit.write_text(original_emit, encoding="utf-8")

            src_records = REPO / tp.RECORDS_DIR_REL
            dst_records = root / tp.RECORDS_DIR_REL
            shutil.copytree(src_records, dst_records)
            self.assertEqual(
                tp.check_construction_records(
                    root, self.map_doc, self.rows_doc, self.map_sha
                ),
                0,
            )
            self.assertEqual(tp.check_schema(root), 0)
            record_path = sorted(dst_records.glob("*.construction.json"))[0]
            record = json.loads(record_path.read_text(encoding="utf-8"))
            record["template_provenance"]["independently_built_claim"] = True
            record_path.write_text(
                json.dumps(record, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            self.assertNotEqual(
                tp.check_construction_records(
                    root, self.map_doc, self.rows_doc, self.map_sha
                ),
                0,
            )
            schema_path = root / tp.SCHEMA_REL
            schema = json.loads(schema_path.read_text(encoding="utf-8"))
            del schema["properties"]["template_provenance"]
            schema_path.write_text(json.dumps(schema), encoding="utf-8")
            self.assertNotEqual(tp.check_schema(root), 0)

    def test_helper_detection_and_report_limits(self) -> None:
        refs, defs = tp._helpers_in(
            "let mmlemma_comm = prove(`!x. x`, "
            "let swlemma = prove(`!x. x`, mmlemma)"
        )
        self.assertEqual(refs, ["mmlemma", "mmlemma_comm", "swlemma"])
        self.assertEqual(defs, ["mmlemma_comm", "swlemma"])
        for path in (MAP_JSON, MAP_MD, ROWS_JSON, ROWS_MD):
            self.assertLess(path.stat().st_size, MAX_BLOB_BYTES, path.name)
        self.assertIn(
            "Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.",
            MAP_MD.read_text(encoding="utf-8"),
        )
        self.assertIn(
            "Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.",
            ROWS_MD.read_text(encoding="utf-8"),
        )

    def test_cli_check_passes(self) -> None:
        result = subprocess.run(
            [sys.executable, str(SCRIPT), "--check"],
            cwd=str(REPO),
            capture_output=True,
            text=True,
            timeout=180,
        )
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        self.assertIn(
            "template_provenance: OK templates=81 consulted=44 "
            "pre_lock_unknown=31 unknown_needs_review=0 rows=279 "
            "rows_matched=108 rows_classified=171 rows_unresolved=0 "
            "tags=ok schema=ok records=ok census=ok",
            result.stdout,
        )


if __name__ == "__main__":
    unittest.main()
