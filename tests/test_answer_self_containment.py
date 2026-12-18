#!/usr/bin/env python3
"""Tests for tools/answer_self_containment.py (T11.118.1)."""

from __future__ import annotations

import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import answer_self_containment as asc  # noqa: E402


class AnswerSelfContainmentTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.library_symbols, _ = asc.load_allowlist(ROOT)

    def test_repository_scan_counts_and_unbound_names(self):
        report = asc.scan_repository(ROOT)
        s = report["summary"]
        self.assertEqual(s["accepted_rows"], 279)
        self.assertEqual(s["scanned_rows"], 279)
        self.assertEqual(s["self_contained_rows"], 246)
        self.assertEqual(s["unbound_rows"], 33)
        self.assertEqual(s["distinct_unbound_identifiers"], 12)
        self.assertEqual(s["unbound_identifier_occurrences"], 37)
        names = s["unbound_names"]
        self.assertEqual(names["mmlemma"]["rows"], 3)
        self.assertEqual(names["swlemma"]["rows"], 5)
        self.assertEqual(names["lemma1"]["rows"], 2)
        self.assertEqual(names["lemma2"]["rows"], 1)
        self.assertEqual(names["ADK_36_TAC"]["rows"], 1)
        self.assertEqual(names["p256k1redlemma"]["rows"], 2)
        self.assertEqual(names["WORD_NEGMODINV_SEED_LEMMA_16"]["rows"], 2)
        self.assertEqual(names["BIGNUM_FROM_MEMORY_LT_P521"]["rows"], 2)
        for byte_name in (
            "BIGNUM_FROMBEBYTES_4_CORRECT",
            "BIGNUM_FROMBEBYTES_6_CORRECT",
            "BIGNUM_FROMLEBYTES_4_CORRECT",
            "BIGNUM_FROMLEBYTES_6_CORRECT",
        ):
            self.assertEqual(names[byte_name]["rows"], 4)
        # Every row has a committed answer digest and exactly the two statuses.
        self.assertTrue(all(r["answer_sha256"] for r in report["rows"]))
        self.assertEqual(
            {r["status"] for r in report["rows"]}, {"self_contained", "unbound"}
        )

    def test_mmlemma_and_swlemma_fail_closed_unless_defined(self):
        answer = (
            "(fun g -> try\n"
            "  RULE_ASSUM_TAC(fun th -> try MATCH_MP mmlemma th with Failure _ -> th) THEN\n"
            "  RULE_ASSUM_TAC(REWRITE_RULE[swlemma]) THEN\n"
            "  ALL_TAC g with e -> raise e)\n"
        )
        res = asc.scan_answer(
            "arm.bignum_x.BIGNUM_X_CORRECT",
            answer,
            "`!x. x = x`",
            self.library_symbols,
        )
        self.assertEqual(res["status"], "unbound")
        self.assertEqual(
            {u["name"] for u in res["unbound_identifiers"]}, {"mmlemma", "swlemma"}
        )
        defined = (
            "(fun g -> try\n"
            "  let swlemma = WORD_RULE `x = x` in\n"
            "  let mmlemma = prove(`x = x`, REFL_TAC) in\n"
            "  RULE_ASSUM_TAC(fun th -> try MATCH_MP mmlemma th with Failure _ -> th) THEN\n"
            "  RULE_ASSUM_TAC(REWRITE_RULE[swlemma]) THEN\n"
            "  ALL_TAC g with e -> raise e)\n"
        )
        res2 = asc.scan_answer(
            "arm.bignum_x.BIGNUM_X_CORRECT",
            defined,
            "`!x. x = x`",
            self.library_symbols,
        )
        self.assertEqual(res2["status"], "self_contained")

    def test_comments_strings_and_hol_quotations_are_ignored(self):
        answer = (
            "(* mmlemma swlemma in a nested (* comment *) block *)\n"
            'let msg = "mmlemma swlemma inside a string" in\n'
            "let t = prove(`mmlemma swlemma x = x`, REFL_TAC) in\n"
            "ALL_TAC\n"
        )
        res = asc.scan_answer(
            "arm.bignum_x.BIGNUM_X_CORRECT",
            answer,
            "`x = x`",
            self.library_symbols,
        )
        self.assertEqual(res["status"], "self_contained")

    def test_local_binders_multiline_let_fun_match_for_and(self):
        answer = (
            "let helper (a, b)\n"
            "      (c: term ref option)\n"
            "      (d: thm_tactic) =\n"
            "  let rec f x = x and g y = y in\n"
            "  for i = 0 to 3 do\n"
            "    (match some_value with Some v -> v | None -> 0) |> ignore\n"
            "  done;\n"
            "  List.map (fun th -> th) []\n"
        )
        res = asc.scan_answer(
            "arm.bignum_x.BIGNUM_X_CORRECT",
            answer,
            "`x = x`",
            self.library_symbols | {"some_value"},
        )
        self.assertEqual(res["status"], "self_contained")

    def test_query_symbols_and_derived_exec_name(self):
        query = (
            "`!z x a pc. ensures arm "
            "(\\s. aligned_bytes_loaded s (word pc) bignum_montsqr_p384_alt_tmc /\\ "
            "bignum_from_memory (x,6) s = a) "
            "(\\s. bignum_from_memory (z,6) s = a)`"
        )
        answer = (
            "ARM_SIM_TAC BIGNUM_MONTSQR_P384_ALT_EXEC (1--2) THEN "
            "BIGNUM_MONTSQR_P384_ALT_CORRECT"
        )
        res = asc.scan_answer(
            "arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT",
            answer,
            query,
            self.library_symbols,
        )
        self.assertEqual(res["status"], "self_contained")

    def test_allowlist_excludes_target_local_helpers(self):
        symbols, cfg = asc.load_allowlist(ROOT)
        self.assertEqual(cfg["schema"], "tekmerion.answer-self-containment-allowlist.v1")
        helpers = {
            "mmlemma",
            "swlemma",
            "lemma1",
            "lemma2",
            "ADK_36_TAC",
            "p256k1redlemma",
            "WORD_NEGMODINV_SEED_LEMMA_16",
            "BIGNUM_FROM_MEMORY_LT_P521",
            "BIGNUM_FROMBEBYTES_4_CORRECT",
            "BIGNUM_FROMBEBYTES_6_CORRECT",
            "BIGNUM_FROMLEBYTES_4_CORRECT",
            "BIGNUM_FROMLEBYTES_6_CORRECT",
        }
        self.assertEqual(helpers & symbols, set())

    def test_missing_answer_fails_closed(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / "research/axis-a/observations").mkdir(parents=True)
            (root / "tools").mkdir()
            shutil.copy(
                ROOT / "tools/answer_self_containment_allowlist.json",
                root / "tools/answer_self_containment_allowlist.json",
            )
            (root / "research/axis-a/coverage.csv").write_text(
                '"task","arch","status"\n'
                '"arm.x.BIGNUM_X_CORRECT","arm","official_accepted"\n',
                encoding="utf-8",
            )
            with self.assertRaises(asc.ScanError):
                asc.scan_repository(root)

    def test_deterministic_render_and_report_check(self):
        full = ROOT / "tools/answer_self_containment_allowlist.json"
        self.assertTrue(full.is_file())
        report = asc.scan_repository(ROOT)
        text = asc.render_json(report)
        self.assertTrue(text.endswith("\n"))
        self.assertNotIn("generated_at", text)
        self.assertEqual(asc.main(["--check"]), 0)


if __name__ == "__main__":
    unittest.main()
