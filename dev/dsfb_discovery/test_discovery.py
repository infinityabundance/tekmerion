#!/usr/bin/env python3
"""Tests for dev/dsfb_discovery/discovery.py (T11.89.20).

Standard library only.  No network, no cargo, no HOL, no kernel, no proof text.

Run with:
    python3 -m unittest discover -s dev/dsfb_discovery -p 'test_*.py'
"""

from __future__ import annotations

import builtins
import hashlib
import pathlib
import sys
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))

import discovery as dsfb  # noqa: E402

FAILURE_STORE = REPO_ROOT / "research" / "failures"


def _store_failure(prefix: str) -> dsfb.Failure:
    for failure in dsfb.load_failure_store():
        if failure.key.startswith(prefix):
            return failure
    raise AssertionError(f"no store failure with key prefix {prefix!r}")


def _substitution_population():
    manifest = dsfb.load_variant_manifest()
    all_failures = dsfb.substitution_variant_failures(manifest)
    development = tuple(
        failure for failure in all_failures if failure.split == "development"
    )
    heldout = tuple(
        failure for failure in all_failures if failure.split == "held_out"
    )
    return all_failures, development, heldout


class ReadRecorder:
    """Record every path opened through ``pathlib.Path.open`` / ``builtins.open``."""

    def __init__(self) -> None:
        self.reads: list[str] = []
        self._path_open = None
        self._builtin_open = None

    def __enter__(self) -> "ReadRecorder":
        self._path_open = pathlib.Path.open
        self._builtin_open = builtins.open
        recorder = self

        def path_open(path_self, *args, **kwargs):
            recorder.reads.append(str(pathlib.Path(path_self).resolve()))
            return recorder._path_open(path_self, *args, **kwargs)

        def builtin_open(file, *args, **kwargs):
            try:
                recorder.reads.append(str(pathlib.Path(file).resolve()))
            except TypeError:  # pragma: no cover - non-path file object
                pass
            return recorder._builtin_open(file, *args, **kwargs)

        pathlib.Path.open = path_open
        builtins.open = builtin_open
        return self

    def __exit__(self, *_exc) -> bool:
        pathlib.Path.open = self._path_open
        builtins.open = self._builtin_open
        return False


class HierarchyTests(unittest.TestCase):
    def test_r_level_names(self) -> None:
        self.assertEqual(
            dsfb.R_LEVELS,
            {
                "R0": ("obligation", 0),
                "R1": ("structural", 1),
                "R2": ("derivation", 2),
                "R3": ("representation", 3),
                "R4": ("capability", 4),
            },
        )

    def test_hierarchy_mapping_covers_all_levels(self) -> None:
        failures = dsfb.load_failure_store()
        self.assertEqual(len(failures), 10)
        counts = {level: 0 for level in dsfb.R_ORDER}
        for failure in failures:
            counts[failure.r_level] += 1
        for level in dsfb.R_ORDER:
            self.assertGreater(counts[level], 0, f"no failure classified at {level}")
        self.assertEqual(counts, {"R0": 1, "R1": 2, "R2": 3, "R3": 2, "R4": 2})

    def test_documented_marker_examples(self) -> None:
        self.assertEqual(dsfb.classify_text("InnerNotNested")[0], "R1")
        self.assertEqual(dsfb.classify_text("NoIndexedStore")[0], "R2")
        self.assertEqual(dsfb.classify_text("UncertifiedBound")[0], "R3")
        self.assertEqual(dsfb.classify_text("X_GEN_TAC")[0], "R4")
        self.assertEqual(dsfb.classify_text("MISSING_VERDICT")[0], "R4")
        self.assertEqual(dsfb.classify_text("plain obligation")[0], "R0")

    def test_inner_not_nested_store_event_is_r1(self) -> None:
        failure = _store_failure("store:5020694644ce")
        self.assertEqual(failure.r_level, "R1")
        self.assertEqual(failure.level_name, "structural")

    def test_tactic_exception_store_event_is_r4(self) -> None:
        failure = _store_failure("store:c39def44e61a")
        self.assertEqual(failure.r_level, "R4")
        self.assertEqual(failure.level_name, "capability")

    def test_representation_mismatch_diagnosis_overrides_text(self) -> None:
        failure = _store_failure("store:317fe20b63c4")
        self.assertEqual(failure.r_level, "R3")
        self.assertIn("representation_mismatch", failure.markers)


class CertificateTests(unittest.TestCase):
    def test_rule_library_has_required_rules_and_valid_certificates(self) -> None:
        rules = {rule.name: rule for rule in dsfb.rule_library()}
        required = {
            "cfg_nested_loop",
            "flag_preserving_scan",
            "lea_as_address_add",
            "two_operand_address_build",
            "shape_selected_conjuncts",
        }
        self.assertTrue(required.issubset(rules))
        for rule in rules.values():
            self.assertTrue(rule.predicate_doc)
            self.assertTrue(rule.obligations)
            certificate = dsfb.validate_certificate(rule.certificate)
            self.assertIn(certificate.kind, ("identity", "receipt"))
            for evidence in rule.evidence:
                self.assertTrue((REPO_ROOT / evidence).is_file(), evidence)

    def test_unknown_certificate_is_rejected(self) -> None:
        with self.assertRaises(dsfb.UncertifiedRuleError):
            dsfb.validate_certificate("ADD_MAGIC")
        with self.assertRaises(dsfb.UncertifiedRuleError):
            dsfb.validate_certificate("receipt:no-such-receipt")

    def test_uncertified_rule_cannot_be_selected(self) -> None:
        _all, development, _heldout = _substitution_population()
        control = dsfb.uncertified_control_rule()
        selection = dsfb.select_rules(
            development, dsfb.rule_library() + (control,)
        )
        self.assertIn(control.name, selection.refused_names)
        self.assertNotIn(control.name, selection.selected)
        self.assertIn("two_operand_address_build", selection.addressing)

    def test_rule_with_a_missing_receipt_is_rejected(self) -> None:
        _all, development, _heldout = _substitution_population()
        broken = dsfb.Rule(
            name="broken_receipt_rule",
            r_level="R2",
            predicate="lea_substituted_address",
            predicate_doc="a rule whose certificate receipt does not exist",
            certificate="receipt:no-such-receipt",
            obligations=("none",),
        )
        selection = dsfb.select_rules(development, dsfb.rule_library() + (broken,))
        self.assertIn(broken.name, selection.refused_names)
        self.assertNotIn(broken.name, selection.selected)
        self.assertTrue(
            any("no certificate registered" in reason for _, reason in selection.refused)
        )


class SelectionTests(unittest.TestCase):
    def test_deterministic_selection(self) -> None:
        _all, development, _heldout = _substitution_population()
        first = dsfb.select_rules(development)
        second = dsfb.select_rules(development)
        self.assertEqual(first.selected, second.selected)
        self.assertEqual(first.addressing, second.addressing)
        self.assertEqual(first.coverage, second.coverage)
        self.assertEqual(first.refused, second.refused)

    def test_selection_prefers_the_smaller_rule_set(self) -> None:
        _all, development, _heldout = _substitution_population()
        redundant = dsfb.Rule(
            name="zz_redundant_two_operand",
            r_level="R2",
            predicate="lea_substituted_address",
            predicate_doc="a deliberately redundant certified rule",
            certificate="ADD_COMM",
            obligations=("redundant",),
        )
        selection = dsfb.select_rules(
            development, dsfb.rule_library() + (redundant,)
        )
        self.assertEqual(len(selection.addressing), 1)
        self.assertEqual(selection.addressing, ("two_operand_address_build",))
        self.assertNotIn(redundant.name, selection.addressing)
        self.assertEqual(selection.dev_covered, 20)

    def test_selection_uses_the_two_operand_build_and_its_prerequisite(self) -> None:
        _all, development, _heldout = _substitution_population()
        selection = dsfb.select_rules(development)
        self.assertEqual(selection.addressing, ("two_operand_address_build",))
        self.assertEqual(selection.prerequisites, ("lea_as_address_add",))
        self.assertEqual(
            selection.selected,
            ("lea_as_address_add", "two_operand_address_build"),
        )
        self.assertEqual(selection.coverage_of("two_operand_address_build"), 20)
        self.assertEqual(selection.coverage_of("lea_as_address_add"), 14)

    def test_r1_library_rules_select_on_the_schedule_population(self) -> None:
        schedule = dsfb.schedule_variant_failures()
        selection = dsfb.select_rules(schedule)
        self.assertEqual(selection.addressing, ("cfg_nested_loop",))
        self.assertIn("flag_preserving_scan", selection.prerequisites)
        self.assertEqual(selection.dev_covered, len(schedule))


class SplitAndTransferTests(unittest.TestCase):
    def test_split_even_development_odd_heldout(self) -> None:
        split = dsfb.Split()
        self.assertTrue(all(index % 2 == 0 for index in split.development_indices()))
        self.assertTrue(all(index % 2 == 1 for index in split.heldout_indices()))
        self.assertEqual(len(split.development_indices()), 25)
        self.assertEqual(len(split.heldout_indices()), 25)
        self.assertEqual(
            set(split.development_indices()) | set(split.heldout_indices()),
            set(range(50)),
        )
        self.assertFalse(
            set(split.development_indices()) & set(split.heldout_indices())
        )
        self.assertEqual(split.label(0), "development")
        self.assertEqual(split.label(1), "held_out")

    def test_substitution_failure_counts(self) -> None:
        all_failures, development, heldout = _substitution_population()
        self.assertEqual(len(all_failures), 38)
        self.assertEqual(len(development), 20)
        self.assertEqual(len(heldout), 18)
        self.assertEqual(len(dsfb.XOR_ONLY_SUBSTITUTION_INDICES), 12)
        self.assertEqual(
            len(development) + len(heldout) + 12, 50
        )
        self.assertEqual(
            {failure.index for failure in development},
            {0, 2, 4, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 32, 38, 40, 42, 44, 46, 48},
        )

    def test_development_and_heldout_coverage(self) -> None:
        all_failures, development, heldout = _substitution_population()
        selection = dsfb.select_rules(development)
        development_coverage = dsfb.evaluate(
            selection.selected, all_failures, "development"
        )
        heldout_coverage = dsfb.evaluate(
            selection.selected, all_failures, "held_out"
        )
        self.assertEqual(development_coverage.failures, 20)
        self.assertEqual(development_coverage.covered, 20)
        self.assertEqual(heldout_coverage.failures, 18)
        self.assertEqual(heldout_coverage.covered, 18)
        self.assertEqual(development_coverage.ratio, 1.0)
        self.assertEqual(heldout_coverage.ratio, 1.0)

    def test_selector_rejects_a_heldout_failure(self) -> None:
        _all, development, heldout = _substitution_population()
        with self.assertRaises(dsfb.LeakageError):
            dsfb.select_rules(development + (heldout[0],))
        with self.assertRaises(dsfb.LeakageError):
            dsfb.select_rules(heldout)

    def test_heldout_isolation_mutation_cannot_change_selection(self) -> None:
        all_failures, development, heldout = _substitution_population()
        before = dsfb.select_rules(development)

        # Mutate every held-out outcome: flip the marker and level.  The
        # selector only ever sees ``development``, so its output is unchanged.
        mutated = tuple(
            dsfb.Failure(
                key=failure.key,
                source=failure.source,
                r_level="R4",
                reason="mutated held-out outcome",
                markers=("MISSING_VERDICT",),
                operator=failure.operator,
                index=failure.index,
                split="held_out",
                detail="mutated",
            )
            for failure in heldout
        )
        after = dsfb.select_rules(development)
        self.assertEqual(before.selected, after.selected)
        self.assertEqual(before.coverage, after.coverage)

        mutated_coverage = dsfb.evaluate(
            before.selected,
            tuple(
                failure
                for failure in all_failures
                if failure.split != "held_out"
            )
            + mutated,
            "held_out",
        )
        # The mutated labels are R4 capabilities, so the selected R2 rules no
        # longer match: the held-out report changes even though selection did.
        self.assertEqual(mutated_coverage.failures, 18)
        self.assertEqual(mutated_coverage.covered, 0)


class IsolationTests(unittest.TestCase):
    def test_no_proof_or_bench_or_receipt_is_read(self) -> None:
        with ReadRecorder() as recorder:
            dsfb.discover()
        self.assertTrue(recorder.reads, "nothing was read at all")
        forbidden = [
            path
            for path in recorder.reads
            if "/proofs/" in path
            or "/.bench/" in path
            or "/research/receipts/" in path
        ]
        self.assertEqual(forbidden, [])
        self.assertTrue(
            any("/research/failures/" in path for path in recorder.reads),
            "the failure store was not read",
        )
        self.assertTrue(
            any(path.endswith("variant-manifest.json") for path in recorder.reads),
            "the variant manifest was not read",
        )

    def test_failure_store_is_not_modified(self) -> None:
        def snapshot() -> dict[str, str]:
            digests = {}
            for path in sorted(FAILURE_STORE.rglob("*.json")):
                digests[str(path)] = hashlib.sha256(path.read_bytes()).hexdigest()
            return digests

        before = snapshot()
        dsfb.discover()
        after = snapshot()
        self.assertEqual(before, after)

    def test_trace_is_deterministic_and_has_no_wall_clock(self) -> None:
        first = dsfb.discover()
        second = dsfb.discover()
        self.assertEqual(first.trace_id, second.trace_id)
        self.assertEqual(len(first.trace_id), 64)
        self.assertEqual(
            dsfb.content_id({"a": 1, "b": 2}),
            dsfb.content_id({"b": 2, "a": 1}),
        )

    def test_manifest_has_the_expected_population(self) -> None:
        manifest = dsfb.load_variant_manifest()
        self.assertEqual(len(manifest["variants"]), 150)
        operators = [variant["operator"] for variant in manifest["variants"]]
        self.assertEqual(operators.count("instruction_substitution"), 50)
        self.assertEqual(operators.count("schedule_reordering"), 50)
        self.assertEqual(operators.count("register_permutation"), 50)
        substitution = [
            variant
            for variant in manifest["variants"]
            if variant["operator"] == "instruction_substitution"
        ]
        self.assertTrue(
            all(
                variant["kernel_status"] == "emitted-unchecked"
                and variant["conclusion_sha256"] is None
                for variant in substitution
            )
        )


class DemoInvariantTests(unittest.TestCase):
    def test_discover_trace_satisfies_the_demo_invariants(self) -> None:
        trace = dsfb.discover()
        self.assertTrue(trace.selection.selected)
        self.assertIn(
            "two_operand_address_build", trace.selection.addressing
        )
        control_name, control_reason = trace.uncertified_control
        self.assertNotIn(control_name, trace.selection.selected)
        self.assertIn(control_name, trace.selection.refused_names)
        self.assertIn("ADD_MAGIC", control_reason)
        self.assertEqual(trace.development.covered, trace.development.failures)
        self.assertEqual(trace.heldout.covered, trace.heldout.failures)
        self.assertIn("non-development failure", trace.leakage_control)
        for name in trace.selection.selected:
            rule = next(
                rule for rule in dsfb.rule_library() if rule.name == name
            )
            dsfb.validate_certificate(rule.certificate)


if __name__ == "__main__":
    unittest.main()
