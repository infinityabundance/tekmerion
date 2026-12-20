#!/usr/bin/env python3
"""Structural tests for T11.126.14: bridge cache lifetime and bounds.

Verify that the three process-global caches in tools/bridge.ml are bounded and
attempt-scoped at source level, that every algebraic entry point clears them on
normal and exception exit, and that the forward-Montgomery attempt wrapper is
coordinated with the hook.  These checks are fast and need no HOL Light; the
real-kernel behaviour is exercised by tests/bridge_cache_retention_selftest.sh.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BRIDGE = ROOT / "tools" / "bridge.ml"
BRIDGE_FWD = ROOT / "tools" / "bridge_fwd_mont.ml"
SELFTEST = ROOT / "tests" / "bridge_cache_retention_selftest.sh"
DRIVER = ROOT / "tests" / "bridge_cache_retention_selftest_driver.ml"


def phrase_after(text: str, marker: str) -> str:
    """Return the top-level phrase starting at marker up to its `;;`."""
    start = text.index(marker)
    end = text.index(";;", start) + 2
    return text[start:end]


def block_body(text: str, header: str) -> str:
    """Return the body of a top-level `let header ... ;;` phrase."""
    start = text.index(header)
    # Find the matching `;;` only after the blank line that ends the body;
    # a simple first-`;;` scan is enough because these bindings contain none
    # inside local expressions.
    end = text.index(";;", start) + 2
    return text[start:end]


class BridgeCacheRetentionStructural(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.src = BRIDGE.read_text(encoding="utf-8")
        cls.fwd = BRIDGE_FWD.read_text(encoding="utf-8")

    def test_cache_limit_is_positive_and_bounded(self):
        m = re.search(r"let bridge_cache_limit = (\d+);;", self.src)
        self.assertIsNotNone(m)
        limit = int(m.group(1))
        self.assertGreaterEqual(limit, 1)
        self.assertLessEqual(limit, 1024)
        self.assertIn("let bridge_cache_bounded_cons entry entries =", self.src)
        helper = phrase_after(self.src, "let bridge_cache_bounded_cons entry entries =")
        self.assertIn("bridge_cache_limit - 1", helper)
        self.assertIn("entry :: keep", helper)

    def test_all_three_caches_are_cleared_by_hook(self):
        m = re.search(
            r"let bridge_clear_attempt_caches \(\) =\n(.*?);;", self.src, re.S
        )
        self.assertIsNotNone(m)
        body = m.group(1)
        for ref_name in (
            "bridge_aggregate_cache",
            "bridge_aggregate_context",
            "bridge_cert_carrier_cache",
        ):
            self.assertIn(f"{ref_name} := []", body, ref_name)

    def test_both_growing_caches_use_bounded_insertion(self):
        self.assertEqual(
            self.src.count("bridge_cache_bounded_cons (key,th)"), 1
        )
        self.assertEqual(
            self.src.count(
                "bridge_cache_bounded_cons (c0, v, (ke, tform, hL, hid))"
            ),
            1,
        )
        # No raw unbounded prepend remains on either cache.
        self.assertNotIn(
            "bridge_aggregate_cache :=\n                       (key,th) ::",
            self.src,
        )
        self.assertNotIn(
            "bridge_cert_carrier_cache :=\n               (c0, v, (ke, tform, hL, hid)) ::",
            self.src,
        )

    def test_aggregate_context_is_consumed_and_cleared_once_read(self):
        body = self.src[
            self.src.index("let bridge_aggregates eqs =") : self.src.index(
                "let bridge_int_eq_has_carry th ="
            )
        ]
        read = body.index("let context = !bridge_aggregate_context in")
        clear = body.index("bridge_aggregate_context := [];")
        early = body.index("if n < 2 then begin")
        self.assertLess(read, clear)
        self.assertLess(clear, early)
        # The context is read once and does not linger in the ref.
        self.assertEqual(body.count("!bridge_aggregate_context"), 1)
        # Both callers still populate it immediately before using it.
        self.assertEqual(
            self.src.count(
                "bridge_aggregate_context := List.concat (List.map (fun (_,th) -> concl th :: hyp th) asl);"
            ),
            2,
        )

    def test_attempt_wrapper_clears_on_entry_and_both_exits(self):
        body = phrase_after(self.src, "let bridge_attempt_tac (t : tactic) : tactic =")
        self.assertIn("incr bridge_attempt_depth", body)
        self.assertIn(
            "if !bridge_attempt_depth = 1 then bridge_clear_attempt_caches ()",
            body,
        )
        self.assertIn("match t g with", body)
        # Normal-exit branch and exception branch both decrement and clear at
        # outermost depth, and the exception branch re-raises.
        self.assertEqual(body.count("decr bridge_attempt_depth"), 2)
        self.assertEqual(
            body.count(
                "if !bridge_attempt_depth = 0 then bridge_clear_attempt_caches ()"
            ),
            2,
        )
        self.assertIn("| exception exn ->", body)
        self.assertIn("raise exn", body)

    def test_algebraic_entry_points_are_wrapped(self):
        entries = (
            "let BRIDGE_FINISH_KEEP_ALG_TAC expand : tactic =",
            "let BRIDGE_ADD_REF_ALG_TAC expand pth : tactic =",
            "let BRIDGE_ADD_RESIDUE_ALG_TAC expand pth : tactic =",
            "let BRIDGE_SUB_REF_ALG_TAC expand pth : tactic =",
            "let BRIDGE_NEG_REF_ALG_TAC expand pth : tactic =",
            "let BRIDGE_SUB_RESIDUE_ALG_TAC expand pth : tactic =",
        )
        for marker in entries:
            body = phrase_after(self.src, marker)
            self.assertIn("bridge_attempt_tac", body, marker)

    def test_existing_reuse_guard_is_preserved(self):
        self.assertIn("let reusable th =", self.src)
        self.assertIn("List.for_all in_context (hyp th)", self.src)
        self.assertIn(
            "List.for_all (fun (limb,_) -> List.for_all in_context (hyp limb)) limbs",
            self.src,
        )

    def test_fwd_attempt_wrapper_calls_bridge_clear_on_all_paths(self):
        wrapper = self.fwd[
            self.fwd.index("let fwd_close_branch_tac : tactic =") : self.fwd.index(
                "let BRIDGE_FWD_MONT_DECODED_TAC"
            )
        ]
        self.assertGreaterEqual(wrapper.count("bridge_clear_attempt_caches ()"), 3)
        self.assertIn("fwd_clear_attempt_refs ()", wrapper)
        self.assertIn("| exception exn ->", wrapper)
        self.assertIn("raise exn", wrapper)
        # The extraction anchors for the standalone certificate/word blocks
        # remain unique and in order.
        for name in ("FWD_CERT_STANDALONE", "FWD_WORD_STANDALONE"):
            self.assertEqual(self.fwd.count(f"(* BEGIN {name} *)"), 1)
            self.assertEqual(self.fwd.count(f"(* END {name} *)"), 1)

    def test_cache_selftest_assets_present(self):
        self.assertTrue(SELFTEST.is_file())
        self.assertTrue(DRIVER.is_file())
        script = SELFTEST.read_text(encoding="utf-8")
        self.assertIn("let BRIDGE_ZERO_LT_TAC p : tactic =", script)
        self.assertIn("tools/cap.sh", script)
        self.assertIn("BRIDGE_CACHE_RETENTION_OK", script)
        driver = DRIVER.read_text(encoding="utf-8")
        for token in (
            "bridge_cache_limit",
            "bridge_cache_bounded_cons",
            "bridge_clear_attempt_caches",
            "bridge_attempt_tac",
            "bridge_aggregates",
            "bridge_cert_carrier_kit",
            "BRIDGE_CACHE_RETENTION_OK",
        ):
            self.assertIn(token, driver, token)


if __name__ == "__main__":
    unittest.main()
