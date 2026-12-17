#!/usr/bin/env python3
"""Focused suite-level tests for the XCII.713 deterministic report."""

from __future__ import annotations

import importlib.util
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
X713 = ROOT / "research" / "experiments" / "xcii713"


def load_module():
    spec = importlib.util.spec_from_file_location("xcii713_report", X713 / "report.py")
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    spec.loader.exec_module(module)
    return module


class Xcii713ReportSuite(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.module = load_module()
        cls.document = json.loads((X713 / "report.json").read_text(encoding="utf-8"))

    def test_report_regenerates_byte_for_byte(self):
        document, markdown = self.module.build_document()
        self.assertEqual(document, self.document)
        self.assertEqual(
            (X713 / "report.json").read_text(encoding="utf-8"),
            json.dumps(document, indent=2, sort_keys=True) + "\n",
        )
        self.assertEqual((X713 / "report.md").read_text(encoding="utf-8"), markdown)

    def test_report_binds_the_captured_carry_bound_digest(self):
        fields = self.document["demo"]["fields"]
        self.assertEqual(
            self.document["demo"]["body_sha256"],
            fields["report_canonical_sha256"],
        )
        self.assertEqual(fields["closed"], "true")
        self.assertEqual(fields["minimal"], "true")
        self.assertEqual(fields["relationships"], "1")
        self.assertEqual(fields["lifted_equations"], "6")
        self.assertEqual(fields["carry_recursions"], "5")


if __name__ == "__main__":
    unittest.main()
