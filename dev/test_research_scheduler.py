#!/usr/bin/env python3
"""Tests for dev/research_scheduler/schedule.py (T11.81.9 / T11.86.3.3-.5).

Standard library only.  No network, no cargo, no HOL, no kernel.

Run with:
    python3 -m unittest dev/test_research_scheduler.py -v
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent / "research_scheduler"))

import schedule as research_schedule  # noqa: E402


def build_schedule(command: str = "python3 dev/research_scheduler/schedule.py") -> dict:
    return research_schedule.build_schedule(
        coverage_path=REPO_ROOT / research_schedule.DEFAULT_COVERAGE,
        summary_path=REPO_ROOT / research_schedule.DEFAULT_SUMMARY,
        by_op_path=REPO_ROOT / research_schedule.DEFAULT_BY_OP,
        by_family_path=REPO_ROOT / research_schedule.DEFAULT_BY_FAMILY,
        failures_path=REPO_ROOT / research_schedule.DEFAULT_FAILURES,
        priors_path=REPO_ROOT / research_schedule.DEFAULT_PRIORS,
        command=command,
    )


class SchedulerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.schedule = build_schedule()
        cls.summary = json.loads(
            (REPO_ROOT / research_schedule.DEFAULT_SUMMARY).read_text(encoding="utf-8")
        )
        cls.clusters = {item["cluster"]: item for item in cls.schedule["clusters"]}
        cls.capability_clusters = {
            item["cluster"]: item for item in cls.schedule["capability_clusters"]
        }

    # 1. Measured counts -------------------------------------------------
    def test_counts_sum_to_642_and_match_summary(self) -> None:
        counts = self.schedule["counts"]
        self.assertEqual(counts["unsupported"], 642)
        self.assertEqual(counts["coverage_rows"], 898)
        self.assertEqual(counts["cluster_task_sum"], 642)
        self.assertEqual(counts["family_subcluster_task_sum"], 642)
        self.assertEqual(counts["unsupported_by_op_clusters"], 52)
        self.assertEqual(counts["unsupported_by_op_family_subclusters"], 248)
        self.assertEqual(counts["unsupported"], self.summary["unsupported"])
        self.assertEqual(counts["coverage_rows"], self.summary["total"])

        self.assertEqual(counts["by_arch"]["arm"]["unsupported"], 343)
        self.assertEqual(counts["by_arch"]["x86"]["unsupported"], 299)
        self.assertEqual(
            counts["by_arch"]["arm"]["unsupported"],
            self.summary["by_arch"]["arm"]["unsupported"],
        )
        self.assertEqual(
            counts["by_arch"]["x86"]["unsupported"],
            self.summary["by_arch"]["x86"]["unsupported"],
        )

        task_union = [task for item in self.schedule["clusters"] for task in item["tasks"]]
        self.assertEqual(len(task_union), 642)
        self.assertEqual(len(set(task_union)), 642)
        self.assertEqual(
            sum(item["blocked_tasks"] for item in self.schedule["family_subclusters"]),
            642,
        )

    # 2. Determinism -----------------------------------------------------
    def test_ranking_is_deterministic_across_two_runs(self) -> None:
        first = build_schedule()
        second = build_schedule()
        self.assertEqual(
            research_schedule.canonical_json(first),
            research_schedule.canonical_json(second),
        )
        signature = lambda item: (
            item["rank"],
            item["cluster"],
            item["score"],
            item["measured"]["R"],
            item["measured"]["spread_G"],
            item["rare"],
        )
        self.assertEqual(
            [signature(item) for item in first["clusters"]],
            [signature(item) for item in second["clusters"]],
        )
        self.assertEqual(
            hashlib.sha256(research_schedule.canonical_json(first)).hexdigest(),
            hashlib.sha256(research_schedule.canonical_json(second)).hexdigest(),
        )

    # 3. Rare-cluster quota ---------------------------------------------
    def test_rare_cluster_quota_fires(self) -> None:
        ranking = []
        for index in range(10):
            ranking.append(
                {
                    "rank": index + 1,
                    "cluster": "c%02d" % index,
                    "score": float(100 - index),
                    "rare": index == 9,
                }
            )
        selection = research_schedule.select_shortlist(ranking, 5, 0.2)
        self.assertEqual(selection["quota_slots"], 1)
        self.assertEqual(selection["reserved_rare_slots"], 1)
        reserved = [
            entry
            for entry in selection["entries"]
            if entry["selection_reason"] == "exploration_quota"
        ]
        self.assertEqual(len(reserved), 1)
        self.assertEqual(reserved[0]["cluster"], "c09")
        self.assertTrue(reserved[0]["rare"])
        self.assertTrue(selection["quota_satisfied"])

        # The quota is a parameter: zero disables the reservation.
        no_quota = research_schedule.select_shortlist(ranking, 5, 0.0)
        self.assertEqual(no_quota["quota_slots"], 0)
        self.assertEqual(no_quota["reserved_rare_slots"], 0)
        self.assertFalse(
            any(
                entry["selection_reason"] == "exploration_quota"
                for entry in no_quota["entries"]
            )
        )

        # The real 642-task run reserves exactly its declared quota.
        real = self.schedule["selection"]
        self.assertEqual(real["quota_slots"], 4)
        self.assertEqual(real["reserved_rare_slots"], 4)
        self.assertTrue(real["quota_satisfied"])

    # 4. Failure awareness ----------------------------------------------
    def test_empirical_failure_does_not_exclude_a_cluster(self) -> None:
        self.assertEqual(self.schedule["failure_summary"]["certified_impossibilities"], 0)
        self.assertEqual(
            self.schedule["failure_summary"]["scheduler_inferred_impossibilities"], 0
        )
        self.assertEqual(len(self.schedule["clusters"]), 52)

        cmadd = self.clusters["cmadd"]
        self.assertEqual(
            cmadd["failure_awareness"]["verdict"], "established_resolution_available"
        )
        self.assertGreater(len(cmadd["failure_awareness"]["established_resolved_by"]), 0)
        for entry in cmadd["failure_awareness"]["negative_knowledge"]:
            self.assertIs(entry["may_exclude_in_its_domain"], False)

        madd = self.clusters["madd"]
        self.assertEqual(
            madd["failure_awareness"]["verdict"], "empirical_negative_knowledge_only"
        )
        self.assertGreater(len(madd["failure_awareness"]["events"]), 0)
        self.assertGreater(len(madd["failure_awareness"]["negative_knowledge"]), 0)
        self.assertIn("not an impossibility", madd["failure_awareness"]["statement"])
        for entry in madd["failure_awareness"]["negative_knowledge"]:
            self.assertIs(entry["may_exclude_in_its_domain"], False)

        # Every cluster stays in the ranking, with zero inferred impossibilities.
        for cluster in self.schedule["clusters"]:
            self.assertEqual(
                cluster["failure_awareness"]["scheduler_inferred_impossibilities"], 0
            )
            self.assertEqual(cluster["failure_awareness"]["certified_impossibilities"], 0)

    # 5. Missing input / refusal path ------------------------------------
    def test_missing_csv_exits_cleanly(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            missing = Path(tmp) / "does-not-exist.csv"
            result = subprocess.run(
                [
                    sys.executable,
                    str(REPO_ROOT / "dev" / "research_scheduler" / "schedule.py"),
                    "--coverage",
                    str(missing),
                    "--out",
                    str(Path(tmp) / "schedule.json"),
                    "--markdown",
                    str(Path(tmp) / "schedule.md"),
                ],
                cwd=str(REPO_ROOT),
                capture_output=True,
                text=True,
                timeout=60,
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn("schedule: refused:", result.stderr)
            self.assertIn("missing input file", result.stderr)
            self.assertNotIn("Traceback", result.stderr)
            self.assertFalse((Path(tmp) / "schedule.json").exists())

    # 6. Priors are labelled uncalibrated --------------------------------
    def test_prior_inputs_are_labelled_uncalibrated(self) -> None:
        priors = research_schedule.load_priors(
            REPO_ROOT / research_schedule.DEFAULT_PRIORS
        )
        self.assertEqual(priors["label"], "uncalibrated_prior")
        self.assertIs(priors["uncalibrated"], True)
        for name in ("P", "C", "V", "eps"):
            self.assertIs(priors[name]["uncalibrated"], True)
            self.assertTrue(priors[name]["source"])
            self.assertTrue(priors[name]["rationale"])

        for cluster in self.schedule["clusters"]:
            for name in ("P", "C", "V", "eps"):
                self.assertTrue(
                    cluster["provenance"][name].startswith("prior:uncalibrated:")
                )
            for name in ("G", "R"):
                self.assertTrue(cluster["provenance"][name].startswith("measured:"))
            self.assertEqual(cluster["prior_sources"]["P"]["label"], "uncalibrated_prior")
            self.assertEqual(cluster["eps_source"]["label"], "uncalibrated_prior")
            for name in ("P", "C", "V", "eps"):
                self.assertEqual(cluster["labels"][name], "uncalibrated_prior")
            for name in ("G", "R"):
                self.assertEqual(cluster["labels"][name], "measured")

    # 7. Advisory boundary -----------------------------------------------
    def test_scheduler_is_advisory_only(self) -> None:
        self.assertIs(self.schedule["advisory_only"], True)
        self.assertIs(self.schedule["changes_coverage"], False)
        self.assertIs(self.schedule["admits_proofs"], False)
        self.assertEqual(self.schedule["schema"], "tekmerion-research-schedule/v1")
        self.assertEqual(
            self.schedule["failure_summary"]["statement"].count("infers zero impossibilities"),
            1,
        )

    # 8. Capability mapping reconciles to the same 642 --------------------
    def test_capability_mapping_totals_reconcile(self) -> None:
        capmap = self.schedule["capability_map"]
        capcounts = self.schedule["capability_counts"]
        clusters = self.schedule["capability_clusters"]
        rows = research_schedule.read_coverage(
            REPO_ROOT / research_schedule.DEFAULT_COVERAGE
        )
        unsupported = [row for row in rows if row["status"] == "unsupported"]

        self.assertEqual(capcounts["capabilities"], len(clusters))
        self.assertEqual(capmap["mapped_operations"], 51)
        self.assertEqual(capmap["unmapped_operations"], 1)
        self.assertEqual(capmap["mapped_tasks"], 641)
        self.assertEqual(capmap["unmapped_tasks"], 1)
        self.assertEqual(capcounts["capability_task_sum"], 641)
        self.assertEqual(capcounts["total_task_sum"], 642)
        self.assertEqual(capcounts["unsupported"], 642)
        self.assertIs(capmap["reconciles_to_unsupported"], True)

        mapped_ops = [op for cluster in clusters for op in cluster["ops"]]
        unmapped_ops = [item["op"] for item in capmap["unmapped"]]
        self.assertEqual(len(mapped_ops), 51)
        self.assertEqual(len(set(mapped_ops)), 51)
        self.assertEqual(len(unmapped_ops), 1)
        self.assertEqual(set(mapped_ops) | set(unmapped_ops), {row["op"] for row in unsupported})
        self.assertFalse(set(mapped_ops) & set(unmapped_ops))

        capability_tasks = [task for cluster in clusters for task in cluster["tasks"]]
        unmapped_tasks = [
            row["task"] for row in unsupported if row["op"] in set(unmapped_ops)
        ]
        self.assertEqual(len(capability_tasks), 641)
        self.assertEqual(len(set(capability_tasks)), 641)
        self.assertEqual(len(unmapped_tasks), 1)
        self.assertEqual(
            set(capability_tasks) | set(unmapped_tasks),
            {row["task"] for row in unsupported},
        )
        self.assertEqual(
            sum(cluster["measured"]["R"] for cluster in clusters)
            + sum(item["blocked_tasks"] for item in capmap["unmapped"]),
            642,
        )

        for cluster in clusters:
            measured = cluster["measured"]
            self.assertEqual(measured["R"], len(cluster["tasks"]))
            self.assertEqual(measured["distinct_ops"], len(cluster["ops"]))
            self.assertEqual(
                measured["spread_G"],
                measured["distinct_ops"]
                * measured["family_spread"]
                * measured["architecture_spread"],
            )

    # 9. Unmapped operations are explicit --------------------------------
    def test_unmapped_operations_are_explicit(self) -> None:
        capmap = self.schedule["capability_map"]
        self.assertEqual([item["op"] for item in capmap["unmapped"]], ["copy"])
        for item in capmap["unmapped"]:
            self.assertTrue(item["reason"].strip())
            self.assertGreater(item["blocked_tasks"], 0)
        self.assertEqual(
            capmap["unmapped_operations"], len(capmap["unmapped"])
        )
        self.assertEqual(
            self.schedule["capability_counts"]["unmapped_task_sum"],
            sum(item["blocked_tasks"] for item in capmap["unmapped"]),
        )

    # 10. Capability ranking is deterministic ----------------------------
    def test_capability_ranking_is_deterministic(self) -> None:
        first = build_schedule()
        second = build_schedule()
        self.assertEqual(
            research_schedule.canonical_json(first),
            research_schedule.canonical_json(second),
        )
        signature = lambda item: (
            item["rank"],
            item["cluster"],
            item["score"],
            item["measured"]["R"],
            item["measured"]["distinct_ops"],
            item["measured"]["spread_G"],
            item["rare"],
        )
        self.assertEqual(
            [signature(item) for item in first["capability_clusters"]],
            [signature(item) for item in second["capability_clusters"]],
        )
        ranks = sorted(item["rank"] for item in first["capability_clusters"])
        self.assertEqual(ranks, list(range(1, len(first["capability_clusters"]) + 1)))

    # 11. The same rare-cluster quota applies to capabilities --------------
    def test_capability_quota_fires(self) -> None:
        selection = self.schedule["capability_selection"]
        rarity = self.schedule["capability_rarity"]
        self.assertEqual(
            selection["quota_fraction"], self.schedule["selection"]["quota_fraction"]
        )
        self.assertGreater(selection["quota_slots"], 0)
        self.assertGreaterEqual(selection["reserved_rare_slots"], 1)
        self.assertTrue(selection["quota_satisfied"])
        reserved = [
            entry
            for entry in selection["entries"]
            if entry["selection_reason"] == "exploration_quota"
        ]
        self.assertGreaterEqual(len(reserved), 1)
        for entry in reserved:
            self.assertTrue(entry["rare"])
        self.assertGreater(len(rarity["rare_capabilities"]), 0)
        for cluster in self.schedule["capability_clusters"]:
            self.assertEqual(
                cluster["rare"],
                cluster["measured"]["R"] <= rarity["count_threshold"],
            )

    # 12. Empirical failure does not exclude a capability -----------------
    def test_empirical_failure_does_not_exclude_a_capability(self) -> None:
        clusters = {
            cluster["cluster"]: cluster
            for cluster in self.schedule["capability_clusters"]
        }
        bignum = clusters["bignum-multiplication-and-squaring"]
        self.assertEqual(
            bignum["failure_awareness"]["verdict"],
            "empirical_negative_knowledge_only",
        )
        self.assertGreater(len(bignum["failure_awareness"]["negative_knowledge"]), 0)
        self.assertIn("not an impossibility", bignum["failure_awareness"]["statement"])
        for entry in bignum["failure_awareness"]["negative_knowledge"]:
            self.assertIs(entry["may_exclude_in_its_domain"], False)
        self.assertIn("madd", bignum["ops"])
        self.assertEqual(bignum["measured"]["R"], 52)

        conditional = clusters["constant-time-conditional-arithmetic"]
        self.assertEqual(
            conditional["failure_awareness"]["verdict"],
            "established_resolution_available",
        )
        self.assertGreater(
            len(conditional["failure_awareness"]["established_resolved_by"]), 0
        )

        self.assertEqual(len(self.schedule["capability_clusters"]), 12)
        for cluster in self.schedule["capability_clusters"]:
            self.assertEqual(
                cluster["failure_awareness"]["scheduler_inferred_impossibilities"], 0
            )
            self.assertEqual(
                cluster["failure_awareness"]["certified_impossibilities"], 0
            )
        self.assertEqual(self.schedule["capability_counts"]["total_task_sum"], 642)


    # 13. Declared prerequisite hypergraph: edges and transitive closure --
    def test_hypergraph_declared_edges_and_transitive_closure(self) -> None:
        hypergraph = self.schedule["capability_hypergraph"]
        self.assertEqual(
            hypergraph["schema"], "tekmerion-research-capability-hypergraph/v1"
        )
        self.assertEqual(hypergraph["label"], "declared_prerequisite_hypergraph")
        self.assertIs(hypergraph["declared_not_measured"], True)

        requires = hypergraph["requires"]
        self.assertEqual(
            requires["montgomery-arithmetic"],
            sorted(
                [
                    "fixed-modulus-reduction",
                    "certified-quotient-witness-synthesis",
                ]
            ),
        )
        self.assertEqual(
            requires["modular-inversion-and-exponentiation"],
            sorted(
                [
                    "certified-quotient-witness-synthesis",
                    "fixed-modulus-reduction",
                ]
            ),
        )
        self.assertEqual(
            requires["elliptic-curve-group-operations"],
            sorted(
                [
                    "prime-field-scalar-multiplication",
                    "fixed-modulus-reduction",
                ]
            ),
        )
        self.assertEqual(requires["bignum-multiplication-and-squaring"], [])
        self.assertEqual(
            requires["polynomial-and-lattice-arithmetic"],
            ["bignum-multiplication-and-squaring"],
        )

        closure = hypergraph["transitive_requires"]
        self.assertIn("fixed-modulus-reduction", closure["montgomery-arithmetic"])
        self.assertIn(
            "certified-quotient-witness-synthesis", closure["montgomery-arithmetic"]
        )
        self.assertIn(
            "fixed-modulus-reduction", closure["elliptic-curve-group-operations"]
        )
        self.assertIn(
            "certified-quotient-witness-synthesis",
            closure["elliptic-curve-group-operations"],
        )
        # A capability never transitively requires itself.
        for name, requested in closure.items():
            self.assertNotIn(name, requested)

        edges = {
            (edge["prerequisite"], edge["dependent"])
            for edge in hypergraph["edges"]
        }
        self.assertIn(("fixed-modulus-reduction", "montgomery-arithmetic"), edges)
        self.assertIn(
            ("certified-quotient-witness-synthesis", "montgomery-arithmetic"), edges
        )
        self.assertIn(
            ("prime-field-scalar-multiplication", "elliptic-curve-group-operations"),
            edges,
        )
        self.assertIn(
            ("bignum-multiplication-and-squaring", "polynomial-and-lattice-arithmetic"),
            edges,
        )
        self.assertEqual(len(edges), len(hypergraph["edges"]))
        self.assertEqual(hypergraph["counts"]["declared_edges"], len(edges))

        for name, row in hypergraph["leverage"].items():
            self.assertIn(name, row["requiring_capabilities"])
            expected = sum(
                self.capability_clusters[member]["measured"]["R"]
                for member in row["requiring_capabilities"]
            )
            self.assertEqual(row["shared_leverage_tasks"], expected)
            self.assertGreaterEqual(
                row["shared_leverage_distinct_operation_families"],
                self.capability_clusters[name]["measured"]["family_spread"],
            )
            self.assertGreaterEqual(
                row["shared_leverage_distinct_architectures"],
                self.capability_clusters[name]["measured"]["architecture_spread"],
            )

    # 14. A cycle in the declared prerequisite map is refused --------------
    def test_hypergraph_cycle_is_refused(self) -> None:
        cyclic = {
            "a": {"prerequisites": ["b"]},
            "b": {"prerequisites": ["a"]},
        }
        with self.assertRaises(research_schedule.Refusal):
            research_schedule.prerequisite_closure(cyclic)

        self_loop = {"a": {"prerequisites": ["a"]}}
        with self.assertRaises(research_schedule.Refusal):
            research_schedule.prerequisite_closure(self_loop)

        payload = {
            "schema": research_schedule.CAPABILITY_SCHEMA,
            "label": research_schedule.CAPABILITY_LABEL,
            "unmapped": [],
            "capabilities": {
                "a": {
                    "ops": ["opa"],
                    "prerequisites": ["b"],
                    "source": "test",
                    "rationale": "test",
                },
                "b": {
                    "ops": ["opb"],
                    "prerequisites": ["a"],
                    "source": "test",
                    "rationale": "test",
                },
            },
        }
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "capabilities.json"
            path.write_text(json.dumps(payload), encoding="utf-8")
            with self.assertRaises(research_schedule.Refusal):
                research_schedule.load_capabilities(path)

    # 15. A capability with no declared prerequisites -----------------------
    def test_hypergraph_capability_with_no_prerequisites(self) -> None:
        hypergraph = self.schedule["capability_hypergraph"]
        self.assertEqual(
            hypergraph["requires"]["bignum-multiplication-and-squaring"], []
        )
        self.assertIn(
            "bignum-multiplication-and-squaring",
            hypergraph["counts"]["capabilities_without_prerequisites"],
        )
        bignum = hypergraph["leverage"]["bignum-multiplication-and-squaring"]
        self.assertEqual(
            bignum["transitive_dependents"],
            ["polynomial-and-lattice-arithmetic"],
        )
        self.assertEqual(
            bignum["shared_leverage_tasks"],
            self.capability_clusters["bignum-multiplication-and-squaring"][
                "measured"
            ]["R"]
            + self.capability_clusters["polynomial-and-lattice-arithmetic"][
                "measured"
            ]["R"],
        )

        # Every capability either has a non-empty prerequisite list or is
        # explicitly declared prerequisite-free; nothing is silently absent.
        for name in self.capability_clusters:
            self.assertIn(name, hypergraph["requires"])

    # 16. The existing primary ranking is preserved, not replaced -----------
    def test_primary_ranking_is_preserved_and_labelled(self) -> None:
        hypergraph = self.schedule["capability_hypergraph"]
        existing = [
            cluster["cluster"]
            for cluster in sorted(
                self.schedule["capability_clusters"], key=lambda item: item["rank"]
            )
        ]
        primary = hypergraph["rankings"]["primary"]
        self.assertEqual(
            primary["label"], "existing primary ranking (score S), unchanged"
        )
        self.assertEqual(
            [entry["capability"] for entry in primary["entries"]], existing
        )
        self.assertEqual(
            [entry["rank"] for entry in primary["entries"]],
            list(range(1, len(existing) + 1)),
        )

        leverage_order = [
            entry["capability"]
            for entry in hypergraph["rankings"]["shared_leverage"]["entries"]
        ]
        self.assertNotEqual(leverage_order, existing)
        self.assertEqual(sorted(leverage_order), sorted(existing))

        # The primary capability_clusters ranking is still non-increasing by score.
        scores = [cluster["score"] for cluster in self.schedule["capability_clusters"]]
        self.assertEqual(scores, sorted(scores, reverse=True))

        # The declared map makes a prerequisite the top shared-leverage item,
        # not the capability with the largest primary blocked count.
        self.assertEqual(
            hypergraph["top_shared_leverage"],
            "certified-quotient-witness-synthesis",
        )
        self.assertEqual(
            hypergraph["rankings"]["primary_count"]["entries"][0]["capability"],
            "elliptic-curve-group-operations",
        )


class RefusalGraphTests(unittest.TestCase):
    """T11.90.7: sealed refusals in the declared capability graph."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.schedule = build_schedule()
        cls.rows = research_schedule.read_coverage(
            REPO_ROOT / research_schedule.DEFAULT_COVERAGE
        )
        cls.graph = cls._build()
        cls.sealed = json.loads(
            (REPO_ROOT / research_schedule.DEFAULT_SEALED_REFUSALS).read_text(
                encoding="utf-8"
            )
        )

    @classmethod
    def _build(cls, refusals_path=None, refusal_map_path=None) -> dict:
        return research_schedule.build_refusal_graph(
            refusals_path=refusals_path
            or (REPO_ROOT / research_schedule.DEFAULT_SEALED_REFUSALS),
            refusal_capabilities_path=refusal_map_path
            or (REPO_ROOT / research_schedule.DEFAULT_REFUSAL_CAPABILITIES),
            schedule=cls.schedule,
            coverage_rows=cls.rows,
            command="test",
        )

    def _build_with_sealed(self, tasks: list[dict]) -> dict:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "sealed-refusals.json"
            path.write_text(json.dumps({"tasks": tasks}), encoding="utf-8")
            return self._build(refusals_path=path)

    # 1. Determinism -----------------------------------------------------
    def test_refusal_graph_is_deterministic(self) -> None:
        first = self._build()
        second = self._build()
        self.assertEqual(
            research_schedule.canonical_json(first),
            research_schedule.canonical_json(second),
        )
        self.assertIs(first["declared_not_measured"], True)
        self.assertIs(first["diagnostics_only"], True)

    # 2. Unknown stage/reason is unmapped with a reason ------------------
    def test_unknown_stage_or_reason_is_unmapped_with_reason(self) -> None:
        unknown = self._build_with_sealed(
            [
                {
                    "task": "arm.unknown.TASK_CORRECT",
                    "stage": "parse",
                    "reason": "an unclassified parse refusal",
                }
            ]
        )
        record = unknown["refusals"][0]
        self.assertEqual(record["capability"], "unmapped")
        self.assertIsNone(record["reason_pattern"])
        self.assertEqual(unknown["counts"]["unmapped_refusals"], 1)
        self.assertEqual(len(unknown["unmapped_refusals"]), 1)
        self.assertTrue(unknown["unmapped_refusals"][0]["why"].strip())
        self.assertEqual(
            unknown["unmapped_refusals"][0]["task"], "arm.unknown.TASK_CORRECT"
        )

    # 3. A registry refusal of an undeclared operation is unmapped -------
    def test_registry_undeclared_operation_is_unmapped(self) -> None:
        task = "x86.bignum_copy_row_from_table.BIGNUM_COPY_ROW_FROM_TABLE_CORRECT"
        graph = self._build_with_sealed(
            [
                {
                    "task": task,
                    "stage": "registry",
                    "reason": "not a bignum add/sub task: \"%s\"" % task,
                }
            ]
        )
        self.assertEqual(graph["refusals"][0]["capability"], "unmapped")
        why = graph["unmapped_refusals"][0]["why"]
        self.assertIn("not declared", why)
        self.assertIn("copy", why)

    # 4. All 12 refusals are accounted for exactly once ------------------
    def test_all_twelve_refusals_accounted_exactly_once(self) -> None:
        sealed_tasks = [entry["task"] for entry in self.sealed["tasks"]]
        graph_tasks = [record["task"] for record in self.graph["refusals"]]
        self.assertEqual(len(sealed_tasks), 12)
        self.assertEqual(len(graph_tasks), 12)
        self.assertEqual(len(set(graph_tasks)), 12)
        self.assertEqual(set(graph_tasks), set(sealed_tasks))
        counts = self.graph["counts"]
        self.assertEqual(counts["sealed_refusals"], 12)
        self.assertEqual(counts["distinct_refusal_tasks"], 12)
        self.assertEqual(
            counts["mapped_refusals"] + counts["unmapped_refusals"], 12
        )
        self.assertIs(counts["refusals_accounted_exactly_once"], True)

    # 5. Counts reconcile with the scheduler's unsupported total ---------
    def test_counts_reconcile_with_scheduler(self) -> None:
        counts = self.graph["counts"]
        self.assertEqual(
            counts["scheduler_unsupported"], self.schedule["counts"]["unsupported"]
        )
        self.assertEqual(counts["scheduler_unsupported"], 642)
        self.assertEqual(counts["capability_mapped_tasks"], 641)
        self.assertEqual(counts["capability_unmapped_tasks"], 1)
        self.assertEqual(
            counts["capability_mapped_tasks"] + counts["capability_unmapped_tasks"],
            counts["scheduler_unsupported"],
        )
        self.assertIs(counts["reconciles_to_scheduler_unsupported"], True)

        capability_clusters = {
            item["capability"]: item for item in self.schedule["capability_clusters"]
        }
        leverage = self.schedule["capability_hypergraph"]["leverage"]
        for gap in self.graph["capability_gaps"]:
            name = gap["capability"]
            self.assertEqual(
                gap["declared_unsupported_tasks_unlocked"],
                capability_clusters[name]["measured"]["R"],
            )
            self.assertEqual(
                gap["declared_shared_leverage_tasks"],
                leverage[name]["shared_leverage_tasks"],
            )
            self.assertEqual(
                gap["sealed_refusal_count"], len(gap["sealed_refusals"])
            )
            self.assertEqual(gap["label"], "declared_not_measured")

    # 6. The refusal map carries the required declared assignments -------
    def test_expected_capability_assignments(self) -> None:
        by_task = {record["task"]: record for record in self.graph["refusals"]}
        expected = {
            "x86.bignum_cdiv.BIGNUM_CDIV_CORRECT":
                "certified-quotient-witness-synthesis",
            "x86.bignum_cmod.BIGNUM_CMOD_CORRECT":
                "certified-quotient-witness-synthesis",
            "x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT":
                "constant-time-conditional-arithmetic",
            "x86.bignum_modexp.BIGNUM_MODEXP_CORRECT":
                "modular-inversion-and-exponentiation",
            "x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT":
                "bignum-multiplication-and-squaring",
            "x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT":
                "montgomery-arithmetic",
            "arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT":
                "montgomery-arithmetic",
            "arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT":
                "certified-quotient-witness-synthesis",
            "arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT":
                "certified-quotient-witness-synthesis",
            "arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT":
                "bignum-multiplication-and-squaring",
            "arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT":
                "montgomery-arithmetic",
            "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT":
                "bignum-multiplication-and-squaring",
        }
        self.assertEqual(set(by_task), set(expected))
        for task, capability in expected.items():
            self.assertEqual(by_task[task]["capability"], capability)
            self.assertIs(by_task[task]["declared_not_measured"], True)

    # 7. The lifecycle boundary is recorded ------------------------------
    def test_lifecycle_boundary_is_recorded(self) -> None:
        boundary = self.graph["lifecycle_boundary"]
        self.assertIs(boundary["not_a_second_admission_authority"], True)
        self.assertIs(boundary["must_not_be_connected_as_a_competing_source"], True)
        self.assertIn("tools/evidence_dimensions.py", boundary["production_admission"])
        self.assertIn("development model", boundary["role"])


if __name__ == "__main__":
    unittest.main()
