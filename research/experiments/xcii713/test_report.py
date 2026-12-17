#!/usr/bin/env python3
"""Tests for the XCII.713 deterministic carry-bound report.

Run:
    python3 research/experiments/xcii713/test_report.py -v
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SCRIPT = HERE / "report.py"
REPORT_JSON = HERE / "report.json"
REPORT_MD = HERE / "report.md"


def load_module():
    spec = importlib.util.spec_from_file_location("xcii713_report", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


class ReportTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.module = load_module()
        cls.document = json.loads(REPORT_JSON.read_text(encoding="utf-8"))
        cls.markdown = REPORT_MD.read_text(encoding="utf-8")

    def test_report_is_deterministic_and_matches_committed_outputs(self):
        document, markdown = self.module.build_document()
        self.assertEqual(document, self.document)
        self.assertEqual(markdown, self.markdown)
        json_text = json.dumps(document, indent=2, sort_keys=True) + "\n"
        self.assertEqual(json_text, REPORT_JSON.read_text(encoding="utf-8"))
        self.assertEqual(markdown, REPORT_MD.read_text(encoding="utf-8"))

    def test_source_digests_match_committed_inputs(self):
        for relative, entry in self.document["sources"].items():
            data = (ROOT / relative).read_bytes()
            self.assertEqual(entry["bytes"], len(data), relative)
            self.assertEqual(entry["sha256"], hashlib.sha256(data).hexdigest(), relative)

    def test_captured_demo_bindings_and_digest_are_valid(self):
        demo = HERE / "rust-demo.txt"
        text = demo.read_text(encoding="utf-8")
        body, digest, fields = self.module.parse_demo(text)
        self.assertEqual(fields["report_canonical_sha256"], digest)
        self.assertEqual(
            self.document["demo"]["body_sha256"],
            hashlib.sha256(body.encode("utf-8")).hexdigest(),
        )
        self.assertEqual(self.document["demo"]["body_sha256"], digest)
        self.assertEqual(fields["closed"], "true")
        self.assertEqual(fields["minimal"], "true")
        self.assertEqual(fields["relationships"], "1")
        self.assertEqual(fields["lifted_equations"], "6")
        self.assertEqual(fields["carry_recursions"], "5")
        self.assertEqual(self.module.verify_fixture_binding(fields), [])
        self.assertIn("r_borrow_complement", body)
        self.assertIn("CertifiedCarryBound", body)
        self.assertIn("not_selected(dot=0)", body)
        self.assertIn("false under the supplied exact facts", body)
        self.assertIn("need a supplied nonnegativity/range witness", body)
        self.assertIn("invalid relationship candidate", body)

    def test_tampered_demo_is_refused(self):
        text = (HERE / "rust-demo.txt").read_text(encoding="utf-8")
        tampered = text.replace("lifted_equations=6", "lifted_equations=7", 1)
        with self.assertRaises(ValueError):
            self.module.parse_demo(tampered)

    def test_reproduce_commands_are_quoted_in_readme_and_report(self):
        readme = (HERE / "README.md").read_text(encoding="utf-8")
        for command in [
            "cargo test --offline",
            "deterministic_carry_bound_report_and_digest",
            "report.py --check",
            "test_report.py -v",
        ]:
            self.assertIn(command, readme)
            self.assertIn(command, self.markdown)


if __name__ == "__main__":
    unittest.main()
