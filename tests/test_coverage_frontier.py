#!/usr/bin/env python3
"""Tests for tools/coverage_frontier.py (T11.116.25).

Standard library only.  No network, cargo, HOL, kernel, emitter or human-proof
file is opened.  Temporary trees are created under tempfile and never commit
or modify the Tekmerion repository.

Run:
    python3 -m unittest tests.test_coverage_frontier -v
"""

from __future__ import annotations

import collections
import csv
import importlib.util
from fractions import Fraction
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "coverage_frontier.py"
METAMORPHIC_TOOL = REPO_ROOT / "tools" / "coverage_frontier_metamorphic.py"
COMMITTED_JSON = REPO_ROOT / "research/axis-a/coverage-frontier.json"
COMMITTED_MD = REPO_ROOT / "research/axis-a/coverage-frontier.md"
COMMITTED_GRAPH = REPO_ROOT / "research/axis-a/capability-dependency-graph.json"
COMMITTED_PORTFOLIO = REPO_ROOT / "research/axis-a/capability-portfolio.json"
COMMITTED_METAMORPHIC = REPO_ROOT / "research/axis-a/coverage-frontier-metamorphic.json"


def load_tool():
    spec = importlib.util.spec_from_file_location("coverage_frontier_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def run_tool(*args: str, cwd: Path = REPO_ROOT) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), *args],
        capture_output=True,
        text=True,
        cwd=str(cwd),
    )


def load_metamorphic_tool():
    spec = importlib.util.spec_from_file_location("coverage_frontier_metamorphic_tool", METAMORPHIC_TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def copy_inputs(root: Path) -> None:
    tool = load_tool()
    for rel in tool.collect_input_paths(REPO_ROOT):
        source = REPO_ROOT / rel
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)


class CoverageFrontierTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tool = load_tool()
        cls.report = json.loads(COMMITTED_JSON.read_text(encoding="utf-8"))
        cls.graph = json.loads(COMMITTED_GRAPH.read_text(encoding="utf-8"))
        cls.portfolio = json.loads(COMMITTED_PORTFOLIO.read_text(encoding="utf-8"))
        cls.metamorphic = json.loads(COMMITTED_METAMORPHIC.read_text(encoding="utf-8"))

    def test_committed_files_exist_and_check_passes(self) -> None:
        for path in (COMMITTED_JSON, COMMITTED_MD, COMMITTED_GRAPH, COMMITTED_PORTFOLIO, COMMITTED_METAMORPHIC):
            self.assertTrue(path.is_file(), path)
        result = run_tool("--check")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("coverage_frontier: OK", result.stdout)
        self.assertIn("unsupported=619", result.stdout)
        metamorphic = subprocess.run(
            [sys.executable, str(METAMORPHIC_TOOL), "--check"],
            capture_output=True,
            text=True,
            cwd=str(REPO_ROOT),
        )
        self.assertEqual(metamorphic.returncode, 0, metamorphic.stdout + metamorphic.stderr)
        self.assertIn("coverage_frontier_metamorphic: OK", metamorphic.stdout)

    def test_counts_reconcile_current_ledger(self) -> None:
        c = self.report["counts"]
        self.assertEqual(c["coverage_total"], 898)
        self.assertEqual(c["accepted"], 279)
        self.assertEqual(c["unsupported"], 619)
        self.assertEqual(c["obligations_classified"], 619)
        self.assertEqual(c["unclassified"], 0)
        self.assertEqual(c["by_arch"], {"arm": 335, "x86": 284})
        self.assertEqual(
            sum(c["by_arch"].values()), c["unsupported"]
        )
        self.assertEqual(sum(c["by_op"].values()), c["unsupported"])
        self.assertEqual(
            sum(e["obligations"] for e in c["by_family"].values()),
            c["unsupported"],
        )
        self.assertGreater(c["capability_membership_incidences"], c["unsupported"])

    def test_every_obligation_is_classified_once(self) -> None:
        with (REPO_ROOT / "research/axis-a/coverage.csv").open(encoding="utf-8") as handle:
            rows = list(csv.DictReader(handle))
        unsupported = {r["task"]: r for r in rows if r["status"] == "unsupported"}
        obligations = {o["task"]: o for o in self.report["obligations"]}
        self.assertEqual(set(obligations), set(unsupported))
        self.assertEqual(len(self.report["obligations"]), 619)
        vocab = set(self.tool.CAPABILITIES)
        for task, item in obligations.items():
            self.assertTrue(item["missing_capabilities"], task)
            self.assertIsInstance(item["missing_capabilities"], list, task)
            self.assertEqual(
                item["missing_capabilities"],
                sorted(item["missing_capabilities"], key=self.tool.CAPABILITY_ORDER.index),
            )
            self.assertEqual(len(item["missing_capabilities"]), len(set(item["missing_capabilities"])))
            self.assertTrue(set(item["missing_capabilities"]).issubset(vocab), task)
            self.assertIn(task, unsupported)
            self.assertEqual(item["arch"], unsupported[task]["arch"])
            self.assertEqual(item["op"], unsupported[task]["op"])
            self.assertEqual(item["family"], unsupported[task]["family"])
            expected_share = round(1.0 / len(item["missing_capabilities"]), 6)
            self.assertAlmostEqual(item["heuristic_probability_share"], expected_share, places=6)

    def test_counts_match_obligations_and_graph(self) -> None:
        obligations = self.report["obligations"]
        by_cap = collections.Counter()
        by_arch_cap = collections.defaultdict(collections.Counter)
        by_family_cap = collections.defaultdict(collections.Counter)
        for item in obligations:
            for cap in item["missing_capabilities"]:
                by_cap[cap] += 1
                by_arch_cap[cap][item["arch"]] += 1
                family = item["family"] or "(unassigned)"
                by_family_cap[cap][family] += 1
        for cap in self.tool.CAPABILITY_ORDER:
            entry = self.report["counts"]["by_capability"][cap]
            self.assertEqual(entry["obligations"], by_cap[cap], cap)
            for arch in ("arm", "x86"):
                self.assertEqual(entry["by_arch"][arch], by_arch_cap[cap][arch], (cap, arch))
            self.assertEqual(entry["distinct_families"], len(by_family_cap[cap]), cap)
        graph = self.report["capability_dependency_graph"]
        self.assertEqual(graph, self.graph)
        self.assertEqual(graph["schema"], self.tool.GRAPH_SCHEMA)
        self.assertEqual(len(graph["capability_nodes"]), len(self.tool.CAPABILITY_ORDER))
        node_ids = {node["id"] for node in graph["capability_nodes"]}
        self.assertEqual(node_ids, set(self.tool.CAPABILITIES))
        for edge in graph["edges"]:
            self.assertIn(edge["from"], node_ids)
            self.assertIn(edge["to"], node_ids)
            self.assertEqual(edge["kind"], "declared_prerequisite")
            self.assertFalse(edge["measured"])
        self.assertEqual(
            graph["capability_to_obligations"],
            {
                cap: sorted(item["task"] for item in obligations if cap in item["missing_capabilities"])
                for cap in self.tool.CAPABILITY_ORDER
            },
        )
        self.assertEqual(
            graph["counts"]["capability_obligation_edges"],
            sum(len(v) for v in graph["capability_to_obligations"].values()),
        )

    def test_leverage_recomputes_from_formula_and_labels(self) -> None:
        entries = {e["capability"]: e for e in self.report["leverage"]["entries"]}
        for cap in self.tool.CAPABILITY_ORDER:
            entry = entries[cap]
            reach = sum(
                1.0 / len(item["missing_capabilities"])
                for item in self.report["obligations"]
                if cap in item["missing_capabilities"]
            )
            self.assertAlmostEqual(entry["weighted_reach"], round(reach, 6), places=6)
            self.assertAlmostEqual(
                entry["leverage_score"],
                round(reach / entry["estimated_cost"], 6),
                places=6,
            )
            self.assertEqual(entry["estimated_cost"], self.tool.CAPABILITIES[cap]["heuristic_cost"])
            self.assertEqual(entry["labels"]["weighted_reach"], "heuristic_not_measured")
            self.assertEqual(entry["labels"]["leverage_score"], "heuristic_not_measured")
        ranks = [e["rank"] for e in self.report["leverage"]["entries"]]
        self.assertEqual(ranks, list(range(1, len(ranks) + 1)))
        scores = [e["leverage_score"] for e in self.report["leverage"]["entries"]]
        self.assertEqual(scores, sorted(scores, reverse=True))
        self.assertIn("heuristic_equal_share_not_measured", json.dumps(self.report["definitions"]))
        self.assertTrue(self.report["leverage"]["heuristic_only"])
        self.assertTrue(self.report["leverage"]["not_a_guarantee"])

    def test_refusal_overlay_and_auxiliary_metadata(self) -> None:
        c = self.report["counts"]
        self.assertEqual(c["refusal_overlay_rows"], 56)
        self.assertEqual(
            c["refusal_overlay_by_stage"],
            {"close": 35, "parse": 2, "registry": 12, "structure": 7},
        )
        overlay_rows = [o for o in self.report["obligations"] if o["refusal_overlay"]]
        self.assertEqual(len(overlay_rows), 56)
        for item in overlay_rows:
            self.assertIn(item["refusal_overlay"]["stage"], {"close", "parse", "registry", "structure"})
            self.assertTrue(item["refusal_overlay"]["source"].startswith("research/"))
            self.assertTrue(item["refusal_overlay"]["capabilities"])
        aux = self.report["auxiliary_metadata"]["auxiliary_blockers"]
        self.assertEqual(aux["evidence_refusals"]["rows"], 33)
        self.assertEqual(
            aux["evidence_refusals"]["class_counts"], {"forbidden/target-local": 33}
        )
        self.assertEqual(aux["evidence_record_completeness"]["rows"], 279)
        self.assertEqual(aux["evidence_record_completeness"]["gap_rows"], 33)
        self.assertEqual(aux["evidence_record_completeness"]["gaps"], 246)
        aux_counts = aux["auxiliary_blockers_by_capability"]
        self.assertEqual(aux_counts["evidence_admission"], 231)
        self.assertEqual(aux_counts["kernel_closure"], 33)
        self.assertEqual(aux_counts["certificate_construction"], 15)

    def test_protected_population_is_aggregate_only(self) -> None:
        protected = self.report["protected_population_isolation"]
        self.assertTrue(protected["aggregate_only"])
        self.assertFalse(protected["used_for_capability_assignment"])
        self.assertFalse(protected["used_for_leverage_weights_or_costs"])
        self.assertFalse(protected["used_for_ranking_priority"])
        self.assertFalse(protected["per_target_protected_ids_emitted_in_leverage"])
        meta = self.report["auxiliary_metadata"]["evidence_and_population_metadata"]
        # No protected target-id list is emitted in the aggregate metadata section.
        for path, entry in meta.items():
            summary = entry.get("summary") or {}
            self.assertNotIn("v4_eligible_ids_sorted", summary, path)
            self.assertNotIn("tasks", summary, path)
            self.assertNotIsInstance(summary.get("rows"), list, path)
        # The full report keeps generated-by, digest and caveat provenance.
        self.assertEqual(self.report["scope"], "public_committed_metadata_only")
        self.assertTrue(any("Protected targets" in caveat for caveat in self.report["caveats"]))
        self.assertTrue(any("heuristic" in caveat.lower() for caveat in self.report["caveats"]))

    def test_proof_exposure_zero_and_no_forbidden_inputs(self) -> None:
        exposure = self.report["proof_exposure"]
        self.assertEqual(exposure["human_proof_files_opened"], 0)
        self.assertFalse(exposure["human_proof_access"])
        self.assertEqual(exposure["proof_consultations_log_lines"], 0)
        for path in self.report["inputs"]["files"]:
            normalized = path.replace("\\", "/")
            self.assertFalse(normalized.endswith(".ml"), path)
            self.assertNotIn("/proofs/", normalized, path)
            self.assertNotIn(".bench/", normalized, path)
            for marker in self.tool.FORBIDDEN_PROOF_MARKERS:
                self.assertNotIn(marker, normalized, path)

    def test_proof_guard_fails_closed(self) -> None:
        code = (
            "import importlib.util, pathlib, sys, tempfile\n"
            f"spec=importlib.util.spec_from_file_location('cf', {str(TOOL)!r})\n"
            "m=importlib.util.module_from_spec(spec); spec.loader.exec_module(m)\n"
            "p=pathlib.Path(tempfile.mkdtemp())/'x.ml'; p.write_text('x')\n"
            "m.install_proof_open_guard()\n"
            "try:\n"
            "    p.open('r')\n"
            "except PermissionError:\n"
            "    print('GUARDED'); sys.exit(0)\n"
            "print('OPENED'); sys.exit(1)\n"
        )
        result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("GUARDED", result.stdout)

    def test_rebuild_is_byte_identical_on_temp_tree(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            tmp = Path(directory)
            copy_inputs(tmp)
            first = run_tool("--root", str(tmp), "--expect-unsupported", "619")
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            paths = [
                tmp / "research/axis-a/coverage-frontier.json",
                tmp / "research/axis-a/coverage-frontier.md",
                tmp / "research/axis-a/capability-dependency-graph.json",
                tmp / "research/axis-a/capability-portfolio.json",
            ]
            first_bytes = [p.read_bytes() for p in paths]
            second = run_tool("--root", str(tmp), "--expect-unsupported", "619")
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            second_bytes = [p.read_bytes() for p in paths]
            self.assertEqual(first_bytes, second_bytes)
            self.assertEqual(
                first_bytes[0], COMMITTED_JSON.read_bytes()
            )
            self.assertEqual(
                first_bytes[1], COMMITTED_MD.read_bytes()
            )
            self.assertEqual(
                first_bytes[2], COMMITTED_GRAPH.read_bytes()
            )
            self.assertEqual(
                first_bytes[3], COMMITTED_PORTFOLIO.read_bytes()
            )
            checked = run_tool("--root", str(tmp), "--check")
            self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
            # Drift in any generated output is detected.
            paths[0].write_text(paths[0].read_text(encoding="utf-8") + "\n", encoding="utf-8")
            drifted = run_tool("--root", str(tmp), "--check")
            self.assertEqual(drifted.returncode, 1)
            self.assertIn("stale output", drifted.stderr)

    def test_mismatched_expectation_is_refused(self) -> None:
        result = run_tool("--expect-unsupported", "620")
        self.assertEqual(result.returncode, 2)
        self.assertIn("coverage_frontier: refused:", result.stderr)

    def test_level2_diagnostic_refinement_and_provenance(self) -> None:
        level2 = self.report["level2_diagnostic_refinement"]
        self.assertEqual(level2["obligations_with_diagnostic_evidence"], 56)
        self.assertEqual(sum(level2["failure_kind_counts"].values()), 56)
        self.assertEqual(level2["sources"]["observation_refusal_sources"]["count"], 34)
        self.assertEqual(level2["sources"]["observation_refusal_sources"]["rows"], 34)
        self.assertEqual(level2["sources"]["observation_refusal_sources"]["unsupported_tasks_affected"], 0)
        self.assertEqual(len(level2["sources"]["construction_record_sources"]), 12)
        self.assertIn("diagnostic_signature_extraction", {
            record["rule"]
            for obligation in self.report["obligations"]
            for record in obligation["refinement_provenance"]
        })
        additions = collections.Counter()
        obligations_with_additions = 0
        for obligation in self.report["obligations"]:
            baseline = set(obligation["missing_capabilities"])
            refined = set(obligation["refined_parent_capabilities"])
            self.assertTrue(baseline.issubset(refined), obligation["task"])
            self.assertEqual(
                obligation["refined_parent_capabilities"],
                sorted(refined, key=self.tool.CAPABILITY_ORDER.index),
                obligation["task"],
            )
            added = sorted(refined - baseline, key=self.tool.CAPABILITY_ORDER.index)
            if added:
                obligations_with_additions += 1
            for cap in added:
                additions[cap] += 1
            signature = obligation["diagnostic_evidence"]
            if signature is not None:
                self.assertNotIn("reason", signature)
                self.assertEqual(signature["source"]["path"], obligation["refusal_overlay"]["source"])
                self.assertIsInstance(signature["source"]["field"], str)
                self.assertIsInstance(signature["source"]["line"], int)
                text = (REPO_ROOT / signature["source"]["path"]).read_text(encoding="utf-8")
                self.assertTrue(1 <= signature["source"]["line"] <= len(text.splitlines()))
                self.assertNotIn("head=0x", json.dumps(signature))
                self.assertNotIn("counter=", json.dumps(signature))
            for record in obligation["refinement_provenance"]:
                source = record["source"]
                self.assertIn("path", source)
                self.assertIn("field", source)
                self.assertIsInstance(source["line"], int)
                text = (REPO_ROOT / source["path"]).read_text(encoding="utf-8")
                self.assertTrue(1 <= source["line"] <= len(text.splitlines()), record)
        self.assertEqual(dict(sorted(additions.items())), level2["parent_capability_addition_counts"])
        self.assertEqual(sum(additions.values()), level2["parent_capability_additions_total"])
        self.assertEqual(obligations_with_additions, level2["obligations_with_parent_additions"])

    def test_primitive_decomposition_invariants_and_rules(self) -> None:
        prim = self.report["primitive_decomposition"]
        self.assertEqual(prim["baseline_parent_obligations"], 614)
        self.assertEqual(prim["refined_parent_obligations"], 614)
        self.assertEqual(prim["obligations_with_primitives"], 614)
        self.assertTrue(prim["rollup"]["union_of_primitive_obligations_equals_refined_parent_obligations"])
        self.assertEqual(prim["fallback_obligations"], 0)
        self.assertEqual(set(prim["counts_by_primitive"]), set(self.tool.PRIMITIVES))
        primitive_counts = collections.Counter()
        for obligation in self.report["obligations"]:
            has_bound = "bound_derivation" in obligation["refined_parent_capabilities"]
            primitives = obligation["bound_derivation_primitives"]
            if has_bound:
                self.assertTrue(primitives, obligation["task"])
                self.assertEqual(
                    primitives,
                    sorted(primitives, key=self.tool.PRIMITIVE_ORDER.index),
                    obligation["task"],
                )
                self.assertTrue(obligation["refinement_provenance"], obligation["task"])
                for primitive in primitives:
                    primitive_counts[primitive] += 1
            else:
                self.assertEqual(primitives, [], obligation["task"])
            declared_rules = {rule["rule"] for rule in self.tool.PRIMITIVE_MAPPING_RULES}
            for rule in obligation["decomposition_rules"]:
                self.assertTrue(rule in declared_rules or rule.startswith("diag_"), rule)
        self.assertEqual(
            prim["primitive_membership_incidences"], sum(primitive_counts.values())
        )
        for name, entry in prim["counts_by_primitive"].items():
            self.assertEqual(entry["obligations"], primitive_counts[name], name)
        graph = self.report["capability_dependency_graph"]
        self.assertEqual(len(graph["primitive_nodes"]), len(self.tool.PRIMITIVES))
        self.assertEqual(len(graph["primitive_edges"]), len(self.tool.PRIMITIVES))
        self.assertEqual(
            graph["primitive_to_obligations"],
            {
                primitive: sorted(
                    obligation["task"]
                    for obligation in self.report["obligations"]
                    if primitive in obligation["bound_derivation_primitives"]
                )
                for primitive in self.tool.PRIMITIVE_ORDER
            },
        )
        # Mapping rule unit checks.
        nonword = self.tool._select_bound_primitives(
            "mod", "p521_9", {"bound_derivation"}, None, ["p_521"]
        )
        self.assertIn("nonword_aligned_modulus_folding", nonword["primitives"])
        self.assertIn("rule_nonword_modulus", {rule for rule, _ in nonword["metadata_rules"]})
        mul = self.tool._select_bound_primitives(
            "mul", "8_16", {"bound_derivation", "arithmetic_recognition"}, None, ["p_521"]
        )
        self.assertIn("nonlinear_product_envelopes", mul["primitives"])
        conditional = self.tool._select_bound_primitives(
            "cmadd", "", {"bound_derivation"}, None, []
        )
        self.assertIn("conditional_correction_bounds", conditional["primitives"])
        inductive = self.tool._select_bound_primitives(
            "word", "divstep59", {"bound_derivation", "invariant_synthesis"}, None, []
        )
        self.assertIn("inductive_range_preservation", inductive["primitives"])
        fallback = self.tool._select_bound_primitives(
            "unrecognised_op", "", {"bound_derivation"}, None, []
        )
        self.assertIn("rule_fallback_core_bound", {rule for rule, _ in fallback["metadata_rules"]})
        reason = (
            'REFUSED at close: "x" parses as modular_square_root '
            '(operands: n modulo p_521 -> z (4 limbs)); no constructor is registered - needs square root witness '
            '(head=0x1234 counter=R1)'
        )
        signature = self.tool._extract_structural_signature(
            "close", "no_constructor_registered", reason, "fixture.json", "tasks[0].reason", 3, True
        )
        self.assertEqual(signature["parsed_shape"], "modular_square_root")
        self.assertNotIn("head=0x", json.dumps(signature))
        self.assertNotIn("counter=", json.dumps(signature))
        additions = {cap for cap, _ in self.tool._diagnostic_parent_additions(signature)}
        self.assertIn("modular_reduction", additions)
        selected = self.tool._select_bound_primitives(
            "mod", "p521", {"bound_derivation", "modular_reduction"}, signature, ["p_521"]
        )
        self.assertIn("quotient_error_bounds", selected["primitives"])
        self.assertIn("nonword_aligned_modulus_folding", selected["primitives"])
        self.assertTrue(selected["diagnostic_rules"])

    def test_and_or_semantics_and_portfolio_optimality(self) -> None:
        portfolio = self.report["capability_portfolio"]
        self.assertEqual(portfolio, self.portfolio)
        self.assertEqual(portfolio["schema"], self.tool.PORTFOLIO_SCHEMA)
        hypergraph = portfolio["hypergraph"]
        self.assertEqual(hypergraph["counts"]["obligations"], 619)
        self.assertEqual(hypergraph["counts"]["or_alternative_groups"], 0)
        self.assertEqual(
            sum(group["obligation_count"] for group in hypergraph["requirement_groups"]), 619
        )
        for group in hypergraph["requirement_groups"]:
            self.assertEqual(group["model"], "and_only")
            self.assertEqual(len(group["routes"]), 1)
            self.assertEqual(group["routes"][0], group["requirement_signature"])
        selectable = {item["id"]: item for item in portfolio["selectable_items"]}
        for entry in portfolio["portfolios"]:
            self.assertLessEqual(Fraction(entry["total_cost_exact"]), Fraction(entry["budget"]))
            selected = set(entry["selected_items"])
            cost = sum(
                (Fraction(str(selectable[item]["effective_cost"])) for item in selected),
                Fraction(0),
            )
            self.assertEqual(cost, Fraction(entry["total_cost_exact"]))
            unlocked = sum(
                group["obligation_count"]
                for group in hypergraph["requirement_groups"]
                if all(item in selected for item in group["requirement_signature"])
            )
            self.assertEqual(entry["unlocked_obligations"], unlocked, entry["budget"])
            self.assertGreaterEqual(
                entry["equal_share_single_item_credit_sum_if_ranked_independently"],
                entry["unlocked_obligations"],
            )
        self.assertTrue(
            any(
                entry["equal_share_single_item_credit_sum_if_ranked_independently"] > entry["unlocked_obligations"]
                for entry in portfolio["portfolios"]
            )
        )
        toy = portfolio["single_capability_illustration"]
        self.assertEqual(toy["label"], "illustrative_synthetic_not_measured")
        self.assertEqual(toy["single_item_ranked_pair_unlocked"], 1)
        self.assertEqual(toy["optimal_pair_unlocked"], 2)
        # Small fixture brute-force optimality check, including OR routes.
        items = ["A", "B", "C", "D"]
        costs = {
            "A": Fraction(1), "B": Fraction(1), "C": Fraction(2), "D": Fraction(1)
        }
        groups = [
            {"routes": [["A", "B"]], "obligation_count": 3, "by_arch": {}, "_by_family": {}},
            {"routes": [["C"]], "obligation_count": 2, "by_arch": {}, "_by_family": {}},
            {"routes": [["B", "C"], ["A", "D"]], "obligation_count": 4, "by_arch": {}, "_by_family": {}},
            {"routes": [["D"]], "obligation_count": 1, "by_arch": {}, "_by_family": {}},
        ]
        for budget in (Fraction(0), Fraction(1), Fraction(2), Fraction(3), Fraction(4)):
            result = self.tool.optimise_portfolio_for_budget(items, costs, groups, budget)
            best = None
            for mask in range(1 << len(items)):
                selected = tuple(
                    item for index, item in enumerate(items) if mask & (1 << index)
                )
                total = sum((costs[item] for item in selected), Fraction(0))
                if total > budget:
                    continue
                unlocked = 0
                selected_set = set(selected)
                for group in groups:
                    if any(all(req in selected_set for req in route) for route in group["routes"]):
                        unlocked += group["obligation_count"]
                candidate = (unlocked, -total, tuple(sorted(selected)))
                if best is None or (unlocked, -total) > (best[0], -best[1]) or (
                    (unlocked, -total) == (best[0], -best[1]) and tuple(sorted(selected)) < best[2]
                ):
                    best = (unlocked, total, tuple(sorted(selected)))
            self.assertEqual(result["unlocked_obligations"], best[0], budget)
            self.assertEqual(Fraction(result["total_cost_exact"]), best[1], budget)
            self.assertEqual(set(result["selected_items"]), set(best[2]), budget)
        self.assertEqual(
            self.tool.optimise_portfolio_for_budget(
                ["A", "B"], {"A": Fraction(1), "B": Fraction(1)},
                [{"routes": [["A"], ["B"]], "obligation_count": 1}], Fraction(1)
            )["unlocked_obligations"],
            1,
        )
        self.assertEqual(
            self.tool.optimise_portfolio_for_budget(
                ["A", "B"], {"A": Fraction(1), "B": Fraction(1)},
                [{"routes": [["A", "B"]], "obligation_count": 1}], Fraction(1)
            )["unlocked_obligations"],
            0,
        )

    def test_level4_calibration_provenance_and_ambiguity(self) -> None:
        level4 = self.report["level4_calibrated_costs"]
        self.assertGreaterEqual(level4["sources"]["measured_receipts_verified"], 61)
        self.assertEqual(
            level4["calibrated_capabilities"],
            ["semantic_decoding", "relationship_discovery", "bound_derivation"],
        )
        self.assertEqual(len(level4["heuristic_only_capabilities"]), 6)
        for cap, entry in level4["capability_costs"].items():
            self.assertEqual(entry["capability"], cap)
            if entry["cost_calibrated"]:
                self.assertGreaterEqual(entry["sample_count"], 5)
                self.assertIsNotNone(entry["calibrated_cost"])
                median = entry["observed_elapsed_s"]["median"]
                expected = round(0.5 * entry["heuristic_cost"] + 0.5 * (median / 600.0), 3)
                self.assertAlmostEqual(entry["calibrated_cost"], expected, places=3)
                self.assertEqual(entry["effective_cost"], entry["calibrated_cost"])
                self.assertIn("blended_heuristic_and_observed", entry["effective_cost_label"])
                self.assertTrue(entry["observations"])
                for observation in entry["observations"]:
                    path = REPO_ROOT / observation["receipt_path"]
                    self.assertTrue(path.is_file(), path)
                    digest = self.tool._sha256_file(path)
                    self.assertEqual(observation["receipt_sha256"], digest)
                    lines = path.read_text(encoding="utf-8").splitlines()
                    self.assertTrue(1 <= observation["marker_line"] <= len(lines))
            else:
                self.assertIsNone(entry["calibrated_cost"])
                self.assertEqual(entry["effective_cost"], float(entry["heuristic_cost"]))
                self.assertIn("heuristic", entry["effective_cost_label"])
                self.assertFalse(entry["cost_calibrated"])
        for primitive, entry in level4["primitive_cost_model"].items():
            self.assertFalse(entry["cost_calibrated"], primitive)
            self.assertIn("heuristic", entry["effective_cost_label"])
        classification = level4["receipt_signature_classification"]
        used_receipts = {
            observation["receipt_path"]
            for cap in level4["calibrated_capabilities"]
            for observation in level4["capability_costs"][cap]["observations"]
        }
        self.assertEqual(
            classification["zero_task_receipts"]["count"]
            + classification["ambiguous_task_receipts"]["count"]
            + classification["non_accepted_task_receipts_excluded"]["count"]
            + len(used_receipts),
            level4["sources"]["measured_receipts_verified"],
        )
        self.assertGreaterEqual(classification["ambiguous_task_receipts"]["count"], 20)
        self.assertEqual(classification["non_accepted_task_receipts_excluded"]["count"], 0)
        self.assertEqual(level4["sources"]["construction_records"]["records"], 12)
        self.assertEqual(level4["sources"]["kernel_attempt_budget_table"]["rows"], 11)
        self.assertEqual(
            level4["sources"]["kernel_attempt_budget_table"]["excluded_protected_outcome_rows_aggregate_only"],
            1,
        )
        self.assertEqual(
            sum(item["rows"] for item in level4["sources"]["sealed_results_csv"]), 16
        )
        self.assertTrue(level4["limitations"])
        self.assertNotIn("arm.bignum_tomont_p384", json.dumps(level4))

    def test_metamorphic_noninterference_actual(self) -> None:
        metamorphic_tool = load_metamorphic_tool()
        document = metamorphic_tool.build_document(REPO_ROOT)
        self.assertTrue(document["proof_checks_pass"])
        self.assertTrue(document["development_classifications_identical"])
        self.assertTrue(document["primitive_mappings_identical"])
        self.assertTrue(document["hypergraph_requirements_identical"])
        self.assertTrue(document["portfolio_selections_identical"])
        self.assertTrue(document["development_rankings_identical"])
        self.assertTrue(document["development_projection_identical"])
        self.assertTrue(document["protected_aggregate_changed"])
        self.assertEqual(document["changed_sections"], ["protected_aggregate"])
        self.assertTrue(all(document["privacy_checks"].values()))
        self.assertEqual(document["mutation"]["kind"], "protected_population_membership_metadata")
        self.assertEqual(len(document["mutation"]["mutated_files"]), 3)
        self.assertTrue(document["mutation"]["development_inputs_held_fixed"])
        self.assertEqual(
            self.metamorphic["baseline_section_hashes"], document["baseline_section_hashes"]
        )
        self.assertEqual(
            self.metamorphic["mutated_section_hashes"], document["mutated_section_hashes"]
        )

    def test_malformed_and_missing_inputs_refused(self) -> None:
        # Missing referenced input file.
        with tempfile.TemporaryDirectory() as directory:
            tmp = Path(directory)
            copy_inputs(tmp)
            (tmp / "research/axis-a/sealed-refusals.json").unlink()
            result = run_tool("--root", str(tmp))
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("coverage_frontier: refused:", result.stderr)
        # Malformed refusal JSON.
        with tempfile.TemporaryDirectory() as directory:
            tmp = Path(directory)
            copy_inputs(tmp)
            (tmp / "research/axis-a/sealed-refusals.json").write_text("{not json", encoding="utf-8")
            result = run_tool("--root", str(tmp))
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("coverage_frontier: refused:", result.stderr)
        # Malformed observation refusal record.
        with tempfile.TemporaryDirectory() as directory:
            tmp = Path(directory)
            copy_inputs(tmp)
            observation = sorted((tmp / "research/axis-a/observations").glob("*/refusal.json"))[0]
            observation.write_text("{\"task\": \"x\"}", encoding="utf-8")
            result = run_tool("--root", str(tmp))
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("coverage_frontier: refused:", result.stderr)
        # Malformed construction record.
        with tempfile.TemporaryDirectory() as directory:
            tmp = Path(directory)
            copy_inputs(tmp)
            record = sorted((tmp / "research/axis-a/construction-records").glob("*.construction.json"))[0]
            record.write_text("{\"schema\": \"wrong\"}", encoding="utf-8")
            result = run_tool("--root", str(tmp))
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("coverage_frontier: refused:", result.stderr)
        # Tampered measured receipt SHA-256 is refused.
        with tempfile.TemporaryDirectory() as directory:
            tmp = Path(directory)
            copy_inputs(tmp)
            marginal = json.loads((tmp / "research/axis-a/marginal-cost.json").read_text(encoding="utf-8"))
            receipt_rel = next(
                entry["path"]
                for entry in marginal["receipts"]["measured"]
                if entry.get("status") == "measured"
            )
            receipt = tmp / receipt_rel
            receipt.write_text(receipt.read_text(encoding="utf-8") + "\ntampered\n", encoding="utf-8")
            result = run_tool("--root", str(tmp))
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("sha256 mismatch", result.stderr)

    def test_protected_target_privacy_extended(self) -> None:
        protected = self.report["protected_population_isolation"]
        self.assertFalse(protected["per_target_protected_ids_emitted_in_portfolio"])
        self.assertFalse(protected["used_for_diagnostic_refinement"])
        self.assertFalse(protected["used_for_calibrated_costs"])
        new_sections = {
            "level2": self.report["level2_diagnostic_refinement"],
            "level3": self.report["level3_hypergraph_portfolio"],
            "level4": self.report["level4_calibrated_costs"],
            "portfolio": self.report["capability_portfolio"],
        }
        for name, section in new_sections.items():
            text = json.dumps(section)
            self.assertNotIn("v4_eligible_ids_sorted", text, name)
            self.assertNotIn("arm.bignum_tomont_p384", text, name)
        sentinel_id = load_metamorphic_tool().SENTINEL_ID
        sentinel_shape = load_metamorphic_tool().SENTINEL_SHAPE_CLASS
        for path in (COMMITTED_JSON, COMMITTED_PORTFOLIO, COMMITTED_MD):
            text = path.read_text(encoding="utf-8")
            self.assertNotIn(sentinel_id, text, path)
        for section in (self.report["level3_hypergraph_portfolio"], self.report["capability_portfolio"]):
            self.assertNotIn(sentinel_shape, json.dumps(section))


if __name__ == "__main__":
    unittest.main(verbosity=2)
