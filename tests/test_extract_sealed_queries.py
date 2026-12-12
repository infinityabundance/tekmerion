#!/usr/bin/env python3
"""Tests for the opt-in benchmark-dataset query source (XCII.527).

The fresh population has no pre-retrieved ``.bench/*/<task>/query.txt``.  The
``--query-from-problems`` flag lets the extractor take the verbatim ``query``
field from ``.bench/problems.json`` (a benchmark artefact, not the human proof)
and record ``source: "problems.json#query"`` with the exact byte digest.

The default path (no flag) must stay unchanged: no retrieved artefact means
``absent``, and no proof is ever opened.

Run directly::

    python3 tests/test_extract_sealed_queries.py
"""

from __future__ import annotations

import hashlib
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import extract_sealed_queries as E  # noqa: E402

TASK = "arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT"
PROBLEMS = ROOT / ".bench" / "problems.json"


class ProblemsSourceTest(unittest.TestCase):
    def _run(self, *extra: str):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            targets = tmp_path / "targets.json"
            targets.write_text(
                json.dumps({"targets": [{"task": TASK, "arch": "arm"}]}),
                encoding="utf-8",
            )
            out = tmp_path / "queries.json"
            queries_dir = tmp_path / "queries"
            old_manifest, old_dir = E.MANIFEST, E.QUERIES_DIR
            E.MANIFEST, E.QUERIES_DIR = targets, queries_dir
            try:
                code = E.main(
                    [
                        "--out",
                        str(out),
                        "--queries-dir",
                        str(queries_dir),
                        *extra,
                    ]
                )
            finally:
                E.MANIFEST, E.QUERIES_DIR = old_manifest, old_dir
            self.assertEqual(code, 0)
            written = None
            copy = queries_dir / f"{TASK}.txt"
            if copy.is_file():
                written = copy.read_bytes()
            return json.loads(out.read_text(encoding="utf-8")), written

    def test_problems_source_is_recorded_with_exact_bytes(self) -> None:
        document, written = self._run("--query-from-problems")
        self.assertEqual(
            document["counts"], {"targets": 1, "extracted": 1, "absent": 0}
        )
        entry = document["targets"][0]
        self.assertEqual(entry["status"], "extracted")
        self.assertEqual(entry["source"], "problems.json#query")

        problems = json.loads(PROBLEMS.read_text(encoding="utf-8"))
        expected = problems[TASK]["query"].encode("utf-8")
        self.assertEqual(entry["sha256"], hashlib.sha256(expected).hexdigest())
        self.assertEqual(entry["bytes"], len(expected))
        self.assertEqual(written, expected)

        self.assertEqual(
            document["problems_sha256"],
            hashlib.sha256(PROBLEMS.read_bytes()).hexdigest(),
        )
        rule = document["rule"].lower()
        self.assertIn("never taken from the proof", rule)
        self.assertIn("problems.json#query", rule)
        self.assertNotIn(".ml proof is not opened", rule)
        self.assertIn(".ml proof is only hashed", rule)

    def test_default_is_unchanged_without_the_flag(self) -> None:
        document, written = self._run()
        self.assertEqual(
            document["counts"], {"targets": 1, "extracted": 0, "absent": 1}
        )
        self.assertEqual(document["targets"][0]["status"], "absent")
        self.assertEqual(document["targets"][0]["source"], None)
        self.assertIsNone(written)
        self.assertNotIn("problems_sha256", document)
        self.assertIn("never taken from the proof", document["rule"].lower())

    def test_the_problem_query_is_not_a_proof(self) -> None:
        problems = json.loads(PROBLEMS.read_text(encoding="utf-8"))
        text = problems[TASK]["query"]
        # A formal statement, not an OCaml/ML proof script.
        self.assertNotIn("let ", text)
        self.assertNotIn("Theorem", text)
        self.assertIn("nonoverlapping", text.lower())


if __name__ == "__main__":
    unittest.main()
