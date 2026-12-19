#!/usr/bin/env python3
"""Tests for T11.112.3 two complementary protected evaluation populations.

All witness/receipt/classification fixtures are created under temporary
directories. No real proof file, proof tree or benchmark object is accessed.
"""

from __future__ import annotations

import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import reserve_populations as rp  # noqa: E402
import reserve_scope  # noqa: E402


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verdict_line(theorem: str) -> str:
    return (
        f"===VERDICT=== status=checked theorem={theorem} "
        "conclusion_sha256=1111111111111111111111111111111111111111111111111111111111111111 "
        "hyp=0 frees=0 axiom_mask=1,2,3 "
        "object_sha256=2222222222222222222222222222222222222222222222222222222222222222"
    )


def fixture_tasks() -> list[str]:
    return [f"x86.op{i:02d}.T{i:02d}_CORRECT" for i in range(33)]


def write_json(path: Path, data: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf-8")


class Fixture:
    """A self-contained 33-id protected reserve fixture (no real proofs)."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.tasks = fixture_tasks()
        axis_a = root / "research/axis-a"
        axis_a.mkdir(parents=True, exist_ok=True)
        (root / "research/receipts").mkdir(parents=True, exist_ok=True)
        (root / "research/experiments/xcii678").mkdir(parents=True, exist_ok=True)
        (root / "research/sealed").mkdir(parents=True, exist_ok=True)

        task_list_sha = sha256_bytes(("\n".join(self.tasks) + "\n").encode("utf-8"))
        reserve = {
            "schema": "tekmerion.sealed-reserve.v1",
            "generated_for": "fixture",
            "seed": "fixture",
            "seed_sha256": "0" * 64,
            "size": len(self.tasks),
            "algorithm": "fixture",
            "filter": "fixture",
            "tasks": self.tasks,
            "sha256": task_list_sha,
        }
        self.reserve_path = axis_a / "sealed-reserve.json"
        write_json(self.reserve_path, reserve)
        reserve_raw = self.reserve_path.read_bytes()
        self.reserve_file_sha = sha256_bytes(reserve_raw)
        self.task_list_sha = task_list_sha

        spent = {
            "schema": "tekmerion.sealed-reserve-spent/v1",
            "generated_for": "fixture",
            "active_size": len(self.tasks),
            "active_file_sha256": self.reserve_file_sha,
            "active_task_list_sha256": self.task_list_sha,
            "spent": {
                "x86.spent_fixture.SPENT_FIXTURE_CORRECT": "fixture spent id (not active)"
            },
        }
        self.spent_path = axis_a / "sealed-reserve-spent.json"
        write_json(self.spent_path, spent)

        self.classes = ["shape_alpha", "shape_beta"]
        rows = []
        for index, task in enumerate(self.tasks):
            shape = "shape_alpha" if index < 5 else "shape_beta"
            rows.append(
                {
                    "task": task,
                    "arch": "x86",
                    "op": f"op{index:02d}",
                    "family": "",
                    "query_shape_class": shape,
                    "query_sha256": sha256_bytes((task + " public query").encode("utf-8")),
                }
            )
        self.classification_path = (
            root / "research/experiments/xcii678/reserve-classification.json"
        )
        write_json(
            self.classification_path,
            {
                "schema": "fixture-classification",
                "generated_by": "fixture",
                "rows": rows,
            },
        )
        self.witnesses_path = axis_a / "reserve-shape-witnesses.json"
        self.write_witnesses({})
        self.registry_path = root / "research/sealed/reserve-populations.json"

    def write_witnesses(self, entries: dict[str, list[dict]]) -> None:
        classes = {}
        for shape in self.classes:
            witnesses = entries.get(shape, [])
            classes[shape] = {
                "typed_query_shape": f"fixture typed query shape {shape}",
                "witnesses": witnesses,
                "reason": "fixture class" if not witnesses else "fixture witnesses",
            }
        write_json(
            self.witnesses_path,
            {"schema": reserve_scope.SCHEMA, "classes": classes},
        )

    def make_witness(
        self,
        shape: str,
        *,
        source_class: str = "exposed",
        task: str | None = None,
        routine: str | None = None,
        theorem: str | None = None,
        arch: str = "x86",
        human_proof_consulted: bool | None = None,
        verdict: str = "checked",
    ) -> dict:
        tag = f"{shape}_{source_class}".replace("_", "")
        if task is None:
            task = f"x86.{source_class}_routine_{shape}.{tag.upper()}_CORRECT"
        if theorem is None:
            theorem = task.split(".")[-1]
        if routine is None:
            routine = task.rsplit(".", 1)[0]
        line = verdict_line(theorem)
        receipt_rel = f"research/receipts/fixture-{tag}-{abs(hash(task))}.md"
        receipt_path = self.root / receipt_rel
        receipt_path.write_text(
            f"# Fixture receipt\n\n```text\n{line}\n```\n", encoding="utf-8"
        )
        witness = {
            "task": task,
            "routine": routine,
            "theorem": theorem,
            "source_class": source_class,
            "arch": arch,
            "verdict": verdict,
            "verdict_line": line,
            "verdict_receipt": receipt_rel,
            "verdict_receipt_sha256": sha256_file(receipt_path),
        }
        if human_proof_consulted is not None:
            witness["human_proof_consulted"] = human_proof_consulted
        return witness

    def build_and_write(self, preserve_existing: bool = False) -> dict:
        existing = None
        if preserve_existing and self.registry_path.is_file():
            existing = json.loads(self.registry_path.read_text(encoding="utf-8"))
        doc = rp.build_registry(self.root, existing=existing)
        self.registry_path.write_text(rp.canonical_text(doc), encoding="utf-8")
        return doc

    def make_b_protocol(self, name: str = "population-b-protocol") -> Path:
        protocol_path = self.root / f"research/sealed/{name}.json"
        anchor_rel = f"research/sealed/{name}.json.ots"
        anchor_path = self.root / anchor_rel
        anchor_path.write_bytes(b"fixture-ots-anchor\n")
        write_json(
            protocol_path,
            {
                "schema": rp.B_PROTOCOL_SCHEMA,
                "population": "B",
                "status": "preregistered",
                "preregistered_before_run": True,
                "registry_sha256": sha256_file(self.registry_path),
                "reserve_file_sha256": self.reserve_file_sha,
                "reserve_task_list_sha256": self.task_list_sha,
                "anchor": {
                    "ots_path": anchor_rel,
                    "ots_sha256": sha256_file(anchor_path),
                },
            },
        )
        return protocol_path


class ReservePopulationFixtureTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.fixture = Fixture(self.root)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def test_33_remaining_preserved_and_wrong_size_refused(self) -> None:
        doc = self.fixture.build_and_write()
        self.assertEqual(doc["counts"]["total"], 33)
        self.assertEqual(len(doc["partition"]["A"]) + len(doc["partition"]["B"]), 33)
        self.assertEqual(doc["partition"]["total"], 33)
        self.assertTrue(doc["partition"]["disjoint"])
        self.assertTrue(doc["partition"]["exhaustive"])
        self.assertEqual(doc["sources"]["reserve"]["size"], 33)
        self.assertEqual(doc["sources"]["spent"]["spent_count"], 1)
        self.assertFalse(doc["spend"]["reserve_spent"])
        self.assertEqual(doc["counts"]["reserve_spent_this_operation"], 0)

        # T11.117.15: the active reserve may only shrink from the 33-id frozen
        # snapshot through a sanctioned spend, never grow past it.
        reserve = json.loads(self.fixture.reserve_path.read_text(encoding="utf-8"))
        reserve["tasks"] = sorted(reserve["tasks"] + ["x86.extra.EXTRA_CORRECT"])
        reserve["size"] = 34
        reserve["sha256"] = sha256_bytes(
            ("\n".join(reserve["tasks"]) + "\n").encode("utf-8")
        )
        write_json(self.fixture.reserve_path, reserve)
        with self.assertRaises(rp.PopulationError):
            rp.load_reserve(self.root)

    def test_partition_is_deterministic_and_all_held_without_witness(self) -> None:
        doc1 = self.fixture.build_and_write()
        text1 = self.fixture.registry_path.read_bytes()
        doc2 = self.fixture.build_and_write()
        text2 = self.fixture.registry_path.read_bytes()
        self.assertEqual(text1, text2)
        self.assertEqual(rp.canonical_text(doc1), rp.canonical_text(doc2))
        self.assertEqual(doc1["partition"]["A"], [])
        self.assertEqual(doc1["partition"]["B"], sorted(self.fixture.tasks))
        self.assertEqual(doc1["counts"]["assigned_A"], 0)
        self.assertEqual(doc1["counts"]["assigned_B"], 33)
        self.assertEqual(doc1["counts"]["eligible_A"], 0)
        self.assertEqual(doc1["counts"]["eligible_B"], 0)
        self.assertEqual(doc1["counts"]["spendable_total"], 0)
        for row in doc1["rows"]:
            self.assertEqual(row["assigned_population"], "B")
            self.assertFalse(row["shape_supported_at_registration"])
            self.assertFalse(row["shape_supported_now"])
            self.assertFalse(row["eligibility"]["eligible"])
            self.assertIs(row["spendable"], False)
        checked = rp.verify_registry(self.root, self.fixture.registry_path)
        self.assertEqual(checked["counts"]["total"], 33)

    def test_population_a_selection_requires_same_shape_witness(self) -> None:
        # No witness -> A selects nothing and does not spend.
        self.fixture.build_and_write()
        empty = rp.select_population("A", root=self.root)
        self.assertEqual(empty["eligible_ids_sorted"], [])
        self.assertEqual(empty["selected_task_ids"], [])
        self.assertFalse(empty["spend_permitted"])
        self.assertFalse(empty["spent"])

        # A same-shape exposed witness makes the five shape_alpha ids eligible A.
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        doc = self.fixture.build_and_write()
        expected_a = sorted(self.fixture.tasks[:5])
        self.assertEqual(doc["partition"]["A"], expected_a)
        self.assertEqual(doc["partition"]["B"], sorted(self.fixture.tasks[5:]))
        self.assertEqual(doc["counts"]["eligible_A"], 5)
        for row in doc["rows"]:
            if row["task"] in expected_a:
                self.assertEqual(row["assigned_population"], "A")
                self.assertTrue(row["eligibility"]["eligible"])
                self.assertTrue(row["spendable"])
            else:
                self.assertEqual(row["assigned_population"], "B")
                self.assertFalse(row["eligibility"]["eligible"])
                self.assertFalse(row["spendable"])

        selected = rp.select_population("A", root=self.root)
        self.assertEqual(selected["eligible_ids_sorted"], expected_a)
        self.assertEqual(selected["selected_task_ids"], expected_a[:4])
        self.assertTrue(selected["spend_permitted"])
        self.assertFalse(selected["spent"])
        selected_two = rp.select_population("A", root=self.root, cap=2)
        self.assertEqual(selected_two["selected_task_ids"], expected_a[:2])
        selected_zero = rp.select_population("A", root=self.root, cap=0)
        self.assertEqual(selected_zero["selected_task_ids"], [])
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("A", root=self.root, cap=5)
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("A", root=self.root, cap=-1)

        # An arch-mismatched witness does not give scope.
        arm_witness = self.fixture.make_witness(
            "shape_alpha", source_class="exposed", arch="arm"
        )
        self.fixture.write_witnesses({"shape_alpha": [arm_witness]})
        doc_arm = self.fixture.build_and_write()
        self.assertEqual(doc_arm["counts"]["eligible_A"], 0)
        self.assertEqual(rp.select_population("A", root=self.root)["selected_task_ids"], [])

    def test_population_b_refuses_without_private_dev_witness_or_protocol(self) -> None:
        self.fixture.build_and_write()
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("B", root=self.root)

        protocol = self.fixture.make_b_protocol()
        # No witness at all, even with a protocol -> refused.
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("B", root=self.root, b_protocol_path=protocol)
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population(
                "B", root=self.root, b_protocol_path=protocol, cap=5
            )

        # An exposed benchmark witness is not a Population B private/dev witness.
        exposed = self.fixture.make_witness("shape_beta", source_class="exposed")
        self.fixture.write_witnesses({"shape_beta": [exposed]})
        self.fixture.build_and_write(preserve_existing=True)
        protocol = self.fixture.make_b_protocol("population-b-protocol-v2")
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("B", root=self.root, b_protocol_path=protocol)

        # A private-dev witness with human_proof_consulted != false is rejected.
        bad_private = self.fixture.make_witness(
            "shape_beta",
            source_class="private_dev_corpus",
            human_proof_consulted=True,
        )
        self.fixture.write_witnesses({"shape_beta": [exposed, bad_private]})
        doc_bad = self.fixture.build_and_write(preserve_existing=True)
        self.assertEqual(doc_bad["counts"]["private_dev_witness_ready_B"], 0)
        protocol = self.fixture.make_b_protocol("population-b-protocol-v3")
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("B", root=self.root, b_protocol_path=protocol)

        # A witness naming a reserve target itself is rejected.
        self_referential = self.fixture.make_witness(
            "shape_beta",
            source_class="private_dev_corpus",
            task=self.fixture.tasks[5],
            human_proof_consulted=False,
        )
        self.fixture.write_witnesses({"shape_beta": [exposed, self_referential]})
        doc_self = self.fixture.build_and_write(preserve_existing=True)
        self.assertEqual(doc_self["counts"]["private_dev_witness_ready_B"], 0)

        # A valid private/dev same-shape witness is recorded, but assignments stay B
        # (no silent migration). Population B still refuses without protocol.
        private = self.fixture.make_witness(
            "shape_beta",
            source_class="private_dev_corpus",
            human_proof_consulted=False,
        )
        self.fixture.write_witnesses({"shape_beta": [exposed, private]})
        doc_private = self.fixture.build_and_write(preserve_existing=True)
        self.assertEqual(doc_private["partition"]["A"], [])
        self.assertEqual(doc_private["counts"]["assigned_B"], 33)
        self.assertEqual(doc_private["counts"]["private_dev_witness_ready_B"], 28)
        self.assertEqual(doc_private["counts"]["eligible_B"], 0)
        for row in doc_private["rows"]:
            if row["task"] in self.fixture.tasks[5:]:
                self.assertEqual(row["assigned_population"], "B")
                self.assertTrue(row["private_dev_witness_ready"])
                self.assertTrue(row["migration_blocked"])
                self.assertFalse(row["eligibility"]["eligible"])
                self.assertFalse(row["spendable"])
        # Population A selection does not see these B ids.
        self.assertEqual(rp.select_population("A", root=self.root)["selected_task_ids"], [])
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("B", root=self.root)

        protocol = self.fixture.make_b_protocol("population-b-protocol-final")
        selected = rp.select_population(
            "B", root=self.root, b_protocol_path=protocol, cap=3
        )
        expected_b = sorted(self.fixture.tasks[5:])
        self.assertEqual(selected["eligible_ids_sorted"], expected_b)
        self.assertEqual(selected["selected_task_ids"], expected_b[:3])
        self.assertTrue(selected["spend_permitted"])
        self.assertFalse(selected["spent"])

        # Stale protocol hash is refused.
        protocol_doc = json.loads(protocol.read_text(encoding="utf-8"))
        protocol_doc["registry_sha256"] = "0" * 64
        write_json(protocol, protocol_doc)
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("B", root=self.root, b_protocol_path=protocol)

    def test_tamper_and_drift_rejection(self) -> None:
        self.fixture.build_and_write()
        rp.verify_registry(self.root, self.fixture.registry_path)

        # Tamper a row's assigned population.
        doc = json.loads(self.fixture.registry_path.read_text(encoding="utf-8"))
        doc["rows"][0]["assigned_population"] = "A"
        self.fixture.registry_path.write_text(rp.canonical_text(doc), encoding="utf-8")
        with self.assertRaises(rp.PopulationError):
            rp.verify_registry(self.root, self.fixture.registry_path)
        with self.assertRaises(rp.PopulationError):
            rp.select_population("A", root=self.root)

        # Rebuild and tamper spendable.
        self.fixture.build_and_write()
        doc = json.loads(self.fixture.registry_path.read_text(encoding="utf-8"))
        doc["rows"][0]["spendable"] = True
        self.fixture.registry_path.write_text(rp.canonical_text(doc), encoding="utf-8")
        with self.assertRaises(rp.PopulationError):
            rp.verify_registry(self.root, self.fixture.registry_path)

        # Rebuild and drift a source (witness document changed afterwards).
        self.fixture.build_and_write()
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        with self.assertRaises(rp.PopulationError):
            rp.verify_registry(self.root, self.fixture.registry_path)
        with self.assertRaises(rp.PopulationError):
            rp.select_population("A", root=self.root)

    def test_selection_excludes_spent_and_attempt_history_spent_ids(self) -> None:
        self.fixture.build_and_write()
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        self.fixture.build_and_write()
        expected_a = sorted(self.fixture.tasks[:5])
        spent_target = expected_a[0]
        # Archive the pre-spend fixture reserve/spent bytes so the historical
        # registry still verifies after the live reserve shrinks.
        archive_reserve = self.root / "research/axis-a/sealed-reserve-v1.json"
        archive_reserve.write_bytes(self.fixture.reserve_path.read_bytes())
        archive_spent = self.root / "research/axis-a/sealed-reserve-spent-pre.json"
        archive_spent.write_bytes(self.fixture.spent_path.read_bytes())
        reserve = json.loads(self.fixture.reserve_path.read_text(encoding="utf-8"))
        reserve["tasks"] = [t for t in reserve["tasks"] if t != spent_target]
        reserve["size"] = len(reserve["tasks"])
        reserve["sha256"] = sha256_bytes(
            ("\n".join(reserve["tasks"]) + "\n").encode("utf-8")
        )
        write_json(self.fixture.reserve_path, reserve)
        spent = json.loads(self.fixture.spent_path.read_text(encoding="utf-8"))
        spent["active_size"] = len(reserve["tasks"])
        spent["active_file_sha256"] = sha256_file(self.fixture.reserve_path)
        spent["active_task_list_sha256"] = reserve["sha256"]
        spent["spent"][spent_target] = "fixture spend"
        spent["attempts"] = [
            {"attempt": 1, "target": spent_target, "status": "spent"}
        ]
        write_json(self.fixture.spent_path, spent)
        selected = rp.select_population("A", root=self.root)
        self.assertEqual(selected["eligible_ids_sorted"], expected_a[1:])
        self.assertEqual(selected["selected_task_ids"], expected_a[1:])
        self.assertEqual(selected["spent_excluded_ids_sorted"], [spent_target])
        self.assertNotIn(spent_target, selected["eligible_ids_sorted"])
        self.assertNotIn(spent_target, selected["selected_task_ids"])

        # An attempt-history spend is current spent even if the spent map entry
        # is absent (fail-closed union).
        spent["spent"].pop(spent_target)
        write_json(self.fixture.spent_path, spent)
        analysis = rp.analyze_spent_ledger(spent)
        self.assertIn(spent_target, analysis["current_spent_ids_sorted"])
        selected_history = rp.select_population("A", root=self.root)
        self.assertEqual(selected_history["eligible_ids_sorted"], expected_a[1:])
        self.assertEqual(
            selected_history["spent_excluded_ids_sorted"], [spent_target]
        )

    def test_selection_treats_void_restored_target_as_active_and_eligible(self) -> None:
        self.fixture.build_and_write()
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        self.fixture.build_and_write()
        expected_a = sorted(self.fixture.tasks[:5])
        restored_target = expected_a[0]
        archive_spent = self.root / "research/axis-a/sealed-reserve-spent-pre.json"
        archive_spent.write_bytes(self.fixture.spent_path.read_bytes())
        spent = json.loads(self.fixture.spent_path.read_text(encoding="utf-8"))
        void_entry = {
            "attempt": 1,
            "target": restored_target,
            "status": "voided",
            "returned_to_active_reserve": True,
        }
        spent["voids"] = [void_entry]
        spent["attempts"] = [void_entry]
        write_json(self.fixture.spent_path, spent)
        analysis = rp.analyze_spent_ledger(spent)
        self.assertIn(
            restored_target, analysis["voided_but_restored_ids_sorted"]
        )
        self.assertNotIn(restored_target, analysis["current_spent_ids_sorted"])
        selected = rp.select_population("A", root=self.root)
        self.assertEqual(selected["eligible_ids_sorted"], expected_a)
        self.assertEqual(selected["selected_task_ids"], expected_a[:4])
        self.assertEqual(selected["spent_excluded_ids_sorted"], [])
        self.assertEqual(
            selected["voided_but_restored_ids_sorted"], [restored_target]
        )

    def test_selection_and_registration_do_not_mutate_state(self) -> None:
        self.fixture.build_and_write()
        protocol = self.fixture.make_b_protocol()
        watched = [
            self.fixture.reserve_path,
            self.fixture.spent_path,
            self.fixture.witnesses_path,
            self.fixture.classification_path,
            self.fixture.registry_path,
        ]
        before = {path: sha256_file(path) for path in watched}
        rp.select_population("A", root=self.root)
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("B", root=self.root, b_protocol_path=protocol)
        self.fixture.build_and_write(preserve_existing=True)
        after = {path: sha256_file(path) for path in watched}
        self.assertEqual(before, after)

    def test_json_schema_shape_and_protocol_fields(self) -> None:
        doc = self.fixture.build_and_write()
        for key in (
            "schema",
            "generated_for",
            "generated_by",
            "protocol_version",
            "freeze_policy",
            "sources",
            "partition",
            "populations",
            "rules",
            "counts",
            "spend",
            "rows",
        ):
            self.assertIn(key, doc)
        self.assertEqual(doc["schema"], rp.SCHEMA)
        for population in ("A", "B"):
            pop = doc["populations"][population]
            for key in (
                "label",
                "purpose",
                "definition",
                "assigned_ids_sorted",
                "assigned_count",
                "eligibility_rule",
                "selection_rule",
                "ordering",
                "max_targets",
                "current_eligible_ids_sorted",
                "current_eligible_count",
                "spendable_ids_sorted",
                "spend_permitted",
                "spend_statement",
            ):
                self.assertIn(key, pop, f"{population}.{key}")
            self.assertEqual(pop["max_targets"], 4)
            self.assertFalse(pop["spend_permitted"])
        self.assertTrue(doc["populations"]["B"]["requires_private_dev_corpus_witness"])
        self.assertTrue(
            doc["populations"]["B"]["requires_separate_preregistered_protocol"]
        )
        self.assertEqual(
            doc["populations"]["B"]["separate_protocol_schema"], rp.B_PROTOCOL_SCHEMA
        )
        row_fields = {
            "task",
            "arch",
            "op",
            "family",
            "query_shape_class",
            "query_sha256",
            "assigned_population",
            "assignment_reason",
            "shape_supported_at_registration",
            "shape_supported_now",
            "eligibility",
            "spendable",
            "spend_block_reason",
        }
        for row in doc["rows"]:
            self.assertTrue(row_fields.issubset(row))
            self.assertFalse(row["spendable"])
        rules = doc["rules"]
        for key in (
            "ordering",
            "batch_cap",
            "no_retry",
            "no_cherry_pick",
            "no_rerun",
            "no_spend_without_witness",
            "no_silent_migration",
            "static_classification_no_human_proofs",
            "result_schema",
            "exposure_accounting",
            "preflight_gates",
            "isolation_rules",
        ):
            self.assertIn(key, rules)
        columns = rules["result_schema"]["columns"]
        self.assertIn("emitted", columns)
        self.assertIn("kernel_verdict", columns)
        self.assertIn("session_count", columns)
        self.assertEqual(rules["result_schema"]["kernel_verdict_default"], "not-run")
        self.assertIn("session_count", rules["result_schema"]["session_count_note"])
        self.assertIn("Never sum A+B", rules["result_schema"]["reporting_rule"])
        freeze = doc["freeze_policy"]
        self.assertTrue(freeze["registry_has_no_self_hash"])
        joined = " ".join(freeze["anchor_sequence"]).lower()
        self.assertIn("before preflight", joined)
        self.assertIn("never edit", joined)
        self.assertIn("ots", joined)

    def test_witness_validator_rejects_non_private_and_human_consulted(self) -> None:
        exposed = self.fixture.make_witness("shape_beta", source_class="exposed")
        ok, reason = rp.validate_private_dev_witness(
            exposed,
            set(self.fixture.tasks),
            set(self.fixture.tasks),
            self.fixture.tasks[5],
            self.root,
        )
        self.assertFalse(ok)
        self.assertIn("private_dev_corpus", reason)

        private = self.fixture.make_witness(
            "shape_beta",
            source_class="private_dev_corpus",
            human_proof_consulted=False,
        )
        ok, reason = rp.validate_private_dev_witness(
            private,
            set(self.fixture.tasks),
            set(self.fixture.tasks),
            self.fixture.tasks[5],
            self.root,
        )
        self.assertTrue(ok, reason)

        no_flag = dict(private)
        no_flag.pop("human_proof_consulted")
        ok, reason = rp.validate_private_dev_witness(
            no_flag,
            set(self.fixture.tasks),
            set(self.fixture.tasks),
            self.fixture.tasks[5],
            self.root,
        )
        self.assertFalse(ok)
        self.assertIn("human_proof_consulted", reason)


class ReservePopulationV2Tests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.fixture = Fixture(self.root)
        self.v2_path = self.root / "research/sealed/reserve-populations-v2.json"

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def write_v2(self, preserve_existing: bool = False) -> dict:
        existing = None
        if preserve_existing and self.v2_path.is_file():
            existing = json.loads(self.v2_path.read_text(encoding="utf-8"))
        doc = rp.build_registry_v2(self.root, existing=existing)
        self.v2_path.write_text(rp.canonical_text(doc), encoding="utf-8")
        return doc

    def test_v2_is_versioned_witness_backed_and_checks_without_spend(self) -> None:
        # v1 stays frozen and byte-identical while v2 is a new preregistration.
        v1 = self.fixture.build_and_write()
        v1_bytes = self.fixture.registry_path.read_bytes()
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        doc = self.write_v2()
        self.assertEqual(doc["schema"], rp.SCHEMA_V2)
        self.assertEqual(doc["protocol_version"], "reserve-populations/v2")
        self.assertEqual(doc["counts"]["total"], 33)
        self.assertEqual(doc["counts"]["assigned_A"], 5)
        self.assertEqual(doc["counts"]["assigned_B"], 28)
        self.assertEqual(doc["counts"]["eligible_A"], 5)
        self.assertEqual(doc["counts"]["eligible_B"], 0)
        self.assertEqual(doc["counts"]["reserve_spent_this_operation"], 0)
        expected_a = sorted(self.fixture.tasks[:5])
        self.assertEqual(doc["partition"]["A"], expected_a)
        self.assertEqual(self.fixture.registry_path.read_bytes(), v1_bytes)
        checked = rp.verify_registry(self.root, self.v2_path)
        self.assertEqual(checked["counts"]["eligible_A"], 5)
        watched = [
            self.fixture.reserve_path,
            self.fixture.spent_path,
            self.fixture.witnesses_path,
            self.fixture.classification_path,
            self.fixture.registry_path,
            self.v2_path,
        ]
        before = {path: sha256_file(path) for path in watched}
        selected = rp.select_population("A", root=self.root, registry_path=self.v2_path)
        self.assertEqual(selected["eligible_ids_sorted"], expected_a)
        self.assertEqual(selected["selected_task_ids"], expected_a[:4])
        self.assertTrue(selected["spend_permitted"])
        self.assertFalse(selected["spent"])
        self.assertEqual({path: sha256_file(path) for path in watched}, before)
        # A deterministic second v2 write reproduces byte-identical bytes.
        self.write_v2(preserve_existing=True)
        self.assertEqual(self.v2_path.read_text(encoding="utf-8"), rp.canonical_text(doc))

    def test_v2_rejects_source_drift_and_unknown_schema(self) -> None:
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        self.write_v2()
        rp.verify_registry(self.root, self.v2_path)
        # Witness table changes after v2 freeze -> deterministic recomputation
        # cannot match the frozen bytes; check fails closed.
        other = self.fixture.make_witness("shape_beta", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness], "shape_beta": [other]})
        with self.assertRaises(rp.PopulationError):
            rp.verify_registry(self.root, self.v2_path)
        # A v1 path cannot be silently overwritten as v2.
        self.fixture.registry_path.write_text(rp.canonical_text(self.fixture.build_and_write()), encoding="utf-8")
        rc = rp.main(["--root", str(self.root), "--write", "--schema-version", "v2",
                      "--registry", str(self.fixture.registry_path)])
        self.assertEqual(rc, 1)
        # An unknown schema in a registry file is refused, not silently rewritten.
        bad = json.loads(self.v2_path.read_text(encoding="utf-8"))
        bad["schema"] = "tekmerion.reserve-populations/v9"
        self.v2_path.write_text(rp.canonical_text(bad), encoding="utf-8")
        self.assertEqual(
            rp.main(["--root", str(self.root), "--check", "--registry", str(self.v2_path)]), 1
        )


class ReservePopulationV3Tests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.fixture = Fixture(self.root)
        self.v3_path = self.root / "research/sealed/reserve-populations-v3.json"

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def write_v3(self, preserve_existing: bool = False) -> dict:
        existing = None
        if preserve_existing and self.v3_path.is_file():
            existing = json.loads(self.v3_path.read_text(encoding="utf-8"))
        doc = rp.build_registry_v3(self.root, existing=existing)
        self.v3_path.write_text(rp.canonical_text(doc), encoding="utf-8")
        return doc

    def test_v3_is_versioned_witness_backed_and_checks_without_spend(self) -> None:
        self.fixture.build_and_write()
        v1_bytes = self.fixture.registry_path.read_bytes()
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        doc = self.write_v3()
        self.assertEqual(doc["schema"], rp.SCHEMA_V3)
        self.assertEqual(doc["protocol_version"], "reserve-populations/v3")
        self.assertEqual(doc["counts"]["total"], 33)
        self.assertEqual(doc["counts"]["assigned_A"], 5)
        self.assertEqual(doc["counts"]["assigned_B"], 28)
        self.assertEqual(doc["counts"]["eligible_A"], 5)
        self.assertEqual(doc["counts"]["eligible_B"], 0)
        self.assertEqual(doc["counts"]["reserve_spent_this_operation"], 0)
        expected_a = sorted(self.fixture.tasks[:5])
        self.assertEqual(doc["partition"]["A"], expected_a)
        self.assertEqual(self.fixture.registry_path.read_bytes(), v1_bytes)
        checked = rp.verify_registry(self.root, self.v3_path)
        self.assertEqual(checked["counts"]["eligible_A"], 5)
        watched = [
            self.fixture.reserve_path,
            self.fixture.spent_path,
            self.fixture.witnesses_path,
            self.fixture.classification_path,
            self.fixture.registry_path,
            self.v3_path,
        ]
        before = {path: sha256_file(path) for path in watched}
        selected = rp.select_population("A", root=self.root, registry_path=self.v3_path)
        self.assertEqual(selected["eligible_ids_sorted"], expected_a)
        self.assertEqual(selected["selected_task_ids"], expected_a[:4])
        self.assertTrue(selected["spend_permitted"])
        self.assertFalse(selected["spent"])
        self.assertEqual({path: sha256_file(path) for path in watched}, before)
        self.write_v3(preserve_existing=True)
        self.assertEqual(self.v3_path.read_text(encoding="utf-8"), rp.canonical_text(doc))

    def test_v3_rejects_source_drift_and_unknown_schema(self) -> None:
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        self.write_v3()
        rp.verify_registry(self.root, self.v3_path)
        other = self.fixture.make_witness("shape_beta", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness], "shape_beta": [other]})
        with self.assertRaises(rp.PopulationError):
            rp.verify_registry(self.root, self.v3_path)
        self.fixture.registry_path.write_text(
            rp.canonical_text(self.fixture.build_and_write()), encoding="utf-8"
        )
        rc = rp.main(
            [
                "--root",
                str(self.root),
                "--write",
                "--schema-version",
                "v3",
                "--registry",
                str(self.fixture.registry_path),
            ]
        )
        self.assertEqual(rc, 1)
        bad = json.loads(self.v3_path.read_text(encoding="utf-8"))
        bad["schema"] = "tekmerion.reserve-populations/v9"
        self.v3_path.write_text(rp.canonical_text(bad), encoding="utf-8")
        self.assertEqual(
            rp.main(["--root", str(self.root), "--check", "--registry", str(self.v3_path)]),
            1,
        )


class ReservePopulationV4FixtureTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.fixture = Fixture(self.root)
        self.contracts_path = (
            self.root / "research/axis-a/reserve-target-contracts-v4.json"
        )

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def write_contracts(self, shape: str = "shape_alpha") -> None:
        classification = json.loads(
            self.fixture.classification_path.read_text(encoding="utf-8")
        )
        rows = []
        for row in classification["rows"]:
            if row["query_shape_class"] != shape:
                continue
            rows.append(
                {
                    "task": row["task"],
                    "arch": row["arch"],
                    "query_shape_class": shape,
                    "query_sha256": row["query_sha256"],
                    "v4_supported": True,
                    "operation_class": "forward_montgomery_conversion",
                    "preconditions": {
                        "limb_count": 4,
                        "guard_shape": "unguarded",
                        "guard_bound_bits": None,
                        "reduction_requirement": "forward_multiply_mod_reduction",
                    },
                    "modulus_class": {
                        "residue_class": "multi_limb",
                        "word_boundary_mersenne": False,
                    },
                    "derivation_reason": "fixture",
                }
            )
        write_json(
            self.contracts_path,
            {
                "schema": reserve_scope.TARGET_CONTRACTS_SCHEMA_V4,
                "rule_version": reserve_scope.WITNESS_RULE_VERSION_V4,
                "rows": rows,
            },
        )

    def matching_metadata(self) -> dict:
        return {
            "schema": reserve_scope.WITNESS_METADATA_SCHEMA_V4,
            "rule_version": reserve_scope.WITNESS_RULE_VERSION_V4,
            "operation_class": "forward_montgomery_conversion",
            "preconditions": {
                "limb_count": 4,
                "guard_shape": "unguarded",
                "guard_bound_bits": None,
                "reduction_requirement": "forward_multiply_mod_reduction",
            },
            "modulus_class": {
                "residue_class": "multi_limb",
                "word_boundary_mersenne": False,
            },
        }

    def test_v4_fixture_missing_metadata_refused_and_matching_accepted(self) -> None:
        self.write_contracts("shape_alpha")
        witness = self.fixture.make_witness("shape_alpha", source_class="exposed")
        self.fixture.write_witnesses({"shape_alpha": [witness]})
        v4_path = self.root / "research/sealed/reserve-populations-v4.json"
        doc_missing = rp.build_registry_v4(self.root)
        self.assertEqual(doc_missing["schema"], rp.SCHEMA_V4)
        self.assertEqual(doc_missing["counts"]["eligible_A"], 0)
        self.assertTrue(
            all(
                "v4 metadata missing" in row["v4_reason"]
                for row in doc_missing["rows"]
                if row["query_shape_class"] == "shape_alpha"
            )
        )

        witness_ok = self.fixture.make_witness("shape_alpha", source_class="exposed")
        witness_ok["v4_metadata"] = self.matching_metadata()
        # Keep a deterministic receipt for each witness write.
        self.fixture.write_witnesses({"shape_alpha": [witness_ok]})
        doc = rp.build_registry_v4(self.root)
        expected_a = sorted(self.fixture.tasks[:5])
        self.assertEqual(doc["counts"]["assigned_A"], 5)
        self.assertEqual(doc["counts"]["eligible_A"], 5)
        self.assertEqual(doc["partition"]["A"], expected_a)
        v4_path.parent.mkdir(parents=True, exist_ok=True)
        v4_path.write_text(rp.canonical_text(doc), encoding="utf-8")
        checked = rp.verify_registry(self.root, v4_path)
        self.assertEqual(checked["counts"]["eligible_A"], 5)
        selected = rp.select_population("A", root=self.root, registry_path=v4_path)
        self.assertEqual(selected["eligible_ids_sorted"], expected_a)
        self.assertEqual(selected["selected_task_ids"], expected_a[:4])
        self.assertTrue(selected["spend_permitted"])
        self.assertFalse(selected["spent"])
        # Preserving the frozen v4 assignment snapshot is deterministic.
        doc_repeat = rp.build_registry_v4(self.root, existing=doc)
        self.assertEqual(rp.canonical_text(doc_repeat), rp.canonical_text(doc))


class CommittedReservePopulationTests(unittest.TestCase):
    def test_committed_registry_preserves_historical_33_and_post_spend_32(self) -> None:
        reserve = json.loads(
            (ROOT / "research/axis-a/sealed-reserve.json").read_text(encoding="utf-8")
        )
        archive = json.loads(
            (ROOT / "research/axis-a/sealed-reserve-v3.json").read_text(encoding="utf-8")
        )
        registry_path = ROOT / "research/sealed/reserve-populations.json"
        registry = json.loads(registry_path.read_text(encoding="utf-8"))
        self.assertEqual(len(reserve["tasks"]), 32)
        self.assertEqual(len(archive["tasks"]), 33)
        self.assertEqual(registry["schema"], rp.SCHEMA)
        self.assertEqual(registry["counts"]["total"], 33)
        part = registry["partition"]
        self.assertFalse(set(part["A"]) & set(part["B"]))
        self.assertEqual(sorted(part["A"] + part["B"]), sorted(archive["tasks"]))
        self.assertFalse(registry["spend"]["reserve_spent"])
        self.assertEqual(registry["counts"]["spendable_total"], 0)
        for row in registry["rows"]:
            self.assertIs(row["spendable"], False)
        checked = rp.verify_registry(ROOT, registry_path)
        self.assertEqual(checked["counts"]["reserve_spent_this_operation"], 0)
        selected_a = rp.select_population("A", root=ROOT)
        self.assertEqual(selected_a["selected_task_ids"], [])
        self.assertFalse(selected_a["spend_permitted"])
        with self.assertRaises(rp.SelectionRefused):
            rp.select_population("B", root=ROOT)

    def test_committed_v2_registry_makes_three_tomont_ids_a_eligible_no_spend(self) -> None:
        v1_path = ROOT / "research/sealed/reserve-populations.json"
        v2_path = ROOT / "research/sealed/reserve-populations-v2.json"
        self.assertTrue(v2_path.is_file())
        v1_sha = sha256_file(v1_path)
        v1 = json.loads(v1_path.read_text(encoding="utf-8"))
        self.assertEqual(v1["schema"], rp.SCHEMA)
        self.assertEqual(v1["counts"]["assigned_A"], 0)
        self.assertEqual(v1["counts"]["assigned_B"], 33)
        v2 = json.loads(v2_path.read_text(encoding="utf-8"))
        self.assertEqual(v2["schema"], rp.SCHEMA_V2)
        expected_a = sorted(
            [
                "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
                "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
                "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
            ]
        )
        self.assertEqual(v2["partition"]["A"], expected_a)
        self.assertEqual(v2["counts"]["assigned_A"], 3)
        self.assertEqual(v2["counts"]["assigned_B"], 30)
        self.assertEqual(v2["counts"]["eligible_A"], 3)
        self.assertEqual(v2["counts"]["eligible_B"], 0)
        self.assertEqual(v2["counts"]["reserve_spent_this_operation"], 0)
        self.assertFalse(v2["spend"]["reserve_spent"])
        self.assertEqual(v2["spend"]["spent_this_operation"], 0)
        for row in v2["rows"]:
            if row["task"] in expected_a:
                self.assertEqual(row["assigned_population"], "A")
                self.assertTrue(row["eligibility"]["eligible"])
                self.assertEqual(row["query_shape_class"], "forward_montgomery_conversion")
            else:
                self.assertEqual(row["assigned_population"], "B")
                self.assertFalse(row["eligibility"]["eligible"])
        checked = rp.verify_registry(ROOT, v2_path)
        self.assertEqual(checked["counts"]["eligible_A"], 3)
        watched = [
            ROOT / "research/axis-a/sealed-reserve.json",
            ROOT / "research/axis-a/sealed-reserve-spent.json",
            ROOT / "research/axis-a/reserve-shape-witnesses.json",
            ROOT / "research/experiments/xcii678/reserve-classification.json",
            v1_path,
            v2_path,
        ]
        before = {path: sha256_file(path) for path in watched}
        selected = rp.select_population(
            "A", root=ROOT, registry_path=v2_path
        )
        # T11.117.15 spent arm.bignum_tomont_p384; a spent id is never
        # reselected from a historical registry.
        spent_target = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
        expected_unspent = [task for task in expected_a if task != spent_target]
        self.assertEqual(selected["eligible_ids_sorted"], expected_unspent)
        self.assertEqual(selected["selected_task_ids"], expected_unspent)
        self.assertFalse(selected["spent"])
        self.assertEqual({path: sha256_file(path) for path in watched}, before)
        self.assertEqual(sha256_file(v1_path), v1_sha)
        self.assertEqual(sha256_file(v1_path), "3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329")
        spent = json.loads(
            (ROOT / "research/axis-a/sealed-reserve-spent.json").read_text(encoding="utf-8")
        )
        self.assertIn(spent_target, spent["spent"])
        for task in expected_a:
            if task != spent_target:
                self.assertNotIn(task, spent["spent"])

    def test_committed_v3_registry_makes_five_ids_a_eligible_no_spend(self) -> None:
        v1_path = ROOT / "research/sealed/reserve-populations.json"
        v2_path = ROOT / "research/sealed/reserve-populations-v2.json"
        v3_path = ROOT / "research/sealed/reserve-populations-v3.json"
        self.assertTrue(v3_path.is_file())
        v1_sha = sha256_file(v1_path)
        v2_sha = sha256_file(v2_path)
        v1 = json.loads(v1_path.read_text(encoding="utf-8"))
        v2 = json.loads(v2_path.read_text(encoding="utf-8"))
        self.assertEqual(v1["schema"], rp.SCHEMA)
        self.assertEqual(v1["counts"]["assigned_A"], 0)
        self.assertEqual(v2["schema"], rp.SCHEMA_V2)
        self.assertEqual(v2["counts"]["assigned_A"], 3)
        v3 = json.loads(v3_path.read_text(encoding="utf-8"))
        self.assertEqual(v3["schema"], rp.SCHEMA_V3)
        expected_a = sorted(
            [
                "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
                "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
                "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
                "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
                "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
            ]
        )
        self.assertEqual(v3["partition"]["A"], expected_a)
        self.assertEqual(v3["counts"]["assigned_A"], 5)
        self.assertEqual(v3["counts"]["assigned_B"], 28)
        self.assertEqual(v3["counts"]["eligible_A"], 5)
        self.assertEqual(v3["counts"]["eligible_B"], 0)
        self.assertEqual(v3["counts"]["spendable_total"], 5)
        self.assertEqual(v3["counts"]["reserve_spent_this_operation"], 0)
        self.assertFalse(v3["spend"]["reserve_spent"])
        self.assertEqual(v3["spend"]["spent_this_operation"], 0)
        for row in v3["rows"]:
            if row["task"] in expected_a:
                self.assertEqual(row["assigned_population"], "A")
                self.assertTrue(row["eligibility"]["eligible"])
                if "cmul" in row["task"]:
                    self.assertEqual(row["query_shape_class"], "constant_multiply_mod")
                else:
                    self.assertEqual(
                        row["query_shape_class"], "forward_montgomery_conversion"
                    )
            else:
                self.assertEqual(row["assigned_population"], "B")
                self.assertFalse(row["eligibility"]["eligible"])
        checked = rp.verify_registry(ROOT, v3_path)
        self.assertEqual(checked["counts"]["eligible_A"], 5)
        watched = [
            ROOT / "research/axis-a/sealed-reserve.json",
            ROOT / "research/axis-a/sealed-reserve-spent.json",
            ROOT / "research/axis-a/reserve-shape-witnesses.json",
            ROOT / "research/experiments/xcii678/reserve-classification.json",
            v1_path,
            v2_path,
            v3_path,
        ]
        before = {path: sha256_file(path) for path in watched}
        selected = rp.select_population("A", root=ROOT, registry_path=v3_path)
        spent_target = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
        expected_unspent = [task for task in expected_a if task != spent_target]
        self.assertEqual(selected["eligible_ids_sorted"], expected_unspent)
        self.assertEqual(selected["selected_task_ids"], expected_unspent[:4])
        self.assertFalse(selected["spent"])
        self.assertEqual({path: sha256_file(path) for path in watched}, before)
        self.assertEqual(sha256_file(v1_path), v1_sha)
        self.assertEqual(sha256_file(v2_path), v2_sha)
        self.assertEqual(
            v1_sha,
            "3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329",
        )
        self.assertEqual(
            v2_sha,
            "7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25",
        )
        spent = json.loads(
            (ROOT / "research/axis-a/sealed-reserve-spent.json").read_text(encoding="utf-8")
        )
        self.assertIn(spent_target, spent["spent"])
        for task in expected_a:
            if task != spent_target:
                self.assertNotIn(task, spent["spent"])

    def test_old_v1_v2_v3_registries_verify_unchanged(self) -> None:
        expected = {
            ROOT / "research/sealed/reserve-populations.json": (
                "3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329",
                rp.SCHEMA,
                0,
                33,
                0,
            ),
            ROOT / "research/sealed/reserve-populations-v2.json": (
                "7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25",
                rp.SCHEMA_V2,
                3,
                30,
                3,
            ),
            ROOT / "research/sealed/reserve-populations-v3.json": (
                "8d55918b8cda419e45e756b6842d715b6e9389e53b421d534eb7f237f9eef08d",
                rp.SCHEMA_V3,
                5,
                28,
                5,
            ),
        }
        for path, (digest, schema, assigned_a, assigned_b, eligible_a) in expected.items():
            with self.subTest(path=path.name):
                self.assertEqual(sha256_file(path), digest)
                checked = rp.verify_registry(ROOT, path)
                self.assertEqual(checked["schema"], schema)
                self.assertEqual(checked["counts"]["assigned_A"], assigned_a)
                self.assertEqual(checked["counts"]["assigned_B"], assigned_b)
                self.assertEqual(checked["counts"]["eligible_A"], eligible_a)
                self.assertEqual(checked["counts"]["reserve_spent_this_operation"], 0)

    def test_v4_rederivation_is_deterministic_and_rejects_previous_easy_witnesses(
        self,
    ) -> None:
        first = rp.rederive_v4_eligibility(ROOT)
        second = rp.rederive_v4_eligibility(ROOT)
        self.assertEqual(rp.canonical_text(first), rp.canonical_text(second))
        counts = first["counts"]
        self.assertEqual(counts["total"], 33)
        self.assertEqual(counts["v4_witness_eligible"], 5)
        self.assertEqual(counts["v4_eligible"], 4)
        self.assertEqual(counts["v4_ineligible"], 29)
        self.assertEqual(counts["eligible_in_active_reserve"], 4)
        self.assertEqual(counts["spent_excluded"], 1)
        self.assertEqual(counts["voided_but_restored"], 0)
        self.assertEqual(counts["previously_v3_eligible"], 5)
        self.assertEqual(counts["previously_v3_eligible_still_v4_eligible"], 4)
        self.assertEqual(
            counts["previously_v3_eligible_still_v4_witness_eligible"], 5
        )
        self.assertEqual(counts["previously_v3_eligible_now_v4_ineligible"], 1)
        self.assertEqual(counts["previously_v3_eligible_spent_excluded"], 1)
        self.assertEqual(counts["reserve_spent_this_operation"], 0)
        spent_target = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
        expected_previous = sorted(
            [
                spent_target,
                "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
                "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
                "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
                "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
            ]
        )
        self.assertEqual(first["previously_v3_eligible_ids_sorted"], expected_previous)
        self.assertEqual(first["v4_witness_eligible_ids_sorted"], expected_previous)
        self.assertEqual(first["spent_excluded_ids_sorted"], [spent_target])
        self.assertEqual(first["voided_but_restored_ids_sorted"], [])
        self.assertEqual(first["voided_history_ids_sorted"], [spent_target])
        self.assertEqual(
            [
                (entry["attempt"], entry["status"])
                for entry in first["attempt_history"]
            ],
            [(1, "voided"), (2, "spent")],
        )
        rows = {row["task"]: row for row in first["rows"]}
        eligible_previous = [task for task in expected_previous if task != spent_target]
        self.assertEqual(first["v4_eligible_ids_sorted"], sorted(eligible_previous))
        self.assertEqual(
            first["eligible_in_active_reserve_ids_sorted"], sorted(eligible_previous)
        )
        for task in expected_previous:
            row = rows[task]
            self.assertTrue(row["v4_witness_eligible"])
            if task == spent_target:
                self.assertFalse(row["v4_eligible"])
                self.assertFalse(row["in_active_reserve"])
                self.assertTrue(row["currently_spent"])
                self.assertTrue(row["spent_excluded"])
                self.assertEqual(row["eligibility_state"], "spent_excluded")
            else:
                self.assertTrue(row["v4_eligible"])
                self.assertTrue(row["in_active_reserve"])
                self.assertFalse(row["currently_spent"])
                self.assertEqual(
                    row["eligibility_state"], "eligible_in_active_reserve"
                )
            self.assertEqual(
                row["v4_matching_witnesses"],
                [
                    {
                        "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT":
                            "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT",
                        "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT":
                            "arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT",
                        "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT":
                            "x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT",
                        "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT":
                            "x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT",
                        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT":
                            "x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT",
                    }[task]
                ],
            )
            self.assertIn("valid v4 kernel-checked witness", row["v4_reason"])
        self.assertEqual(
            first["previously_v3_eligible_now_v4_ineligible_sorted"], [spent_target]
        )
        self.assertEqual(
            first["previously_v3_eligible_spent_excluded_sorted"], [spent_target]
        )

    def test_committed_v4_registry_and_report_no_spend(self) -> None:
        v4_path = ROOT / "research/sealed/reserve-populations-v4.json"
        anchored_report_path = (
            ROOT / "research/sealed/reserve-populations-v4-eligibility.json"
        )
        report_path = (
            ROOT / "research/sealed/reserve-populations-v4-eligibility-v2.json"
        )
        self.assertTrue(v4_path.is_file())
        self.assertTrue(anchored_report_path.is_file())
        self.assertTrue(report_path.is_file())
        # The historical report is pinned by the anchored attempt-2
        # preregistration and stays byte-identical (append-only rule).
        self.assertEqual(
            sha256_file(anchored_report_path),
            "e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed",
        )
        registry = rp.verify_registry(ROOT, v4_path)
        self.assertEqual(registry["schema"], rp.SCHEMA_V4)
        self.assertEqual(registry["counts"]["total"], 33)
        self.assertEqual(registry["counts"]["assigned_A"], 0)
        self.assertEqual(registry["counts"]["assigned_B"], 33)
        self.assertEqual(registry["counts"]["eligible_A"], 0)
        self.assertEqual(registry["counts"]["eligible_B"], 0)
        self.assertEqual(registry["counts"]["spendable_total"], 0)
        self.assertEqual(registry["counts"]["reserve_spent_this_operation"], 0)
        selected = rp.select_population("A", root=ROOT, registry_path=v4_path)
        self.assertEqual(selected["eligible_ids_sorted"], [])
        self.assertEqual(selected["selected_task_ids"], [])
        self.assertFalse(selected["spend_permitted"])
        self.assertFalse(selected["spent"])
        expected_report = rp.canonical_text(rp.rederive_v4_eligibility(ROOT))
        self.assertEqual(
            report_path.read_text(encoding="utf-8"), expected_report
        )
        snapshot = ROOT / "research/sealed/reserve-populations-v4-witnesses.json"
        self.assertTrue(snapshot.is_file())
        spent = json.loads(
            (ROOT / "research/axis-a/sealed-reserve-spent.json").read_text(
                encoding="utf-8"
            )
        )
        self.assertEqual(len(spent["spent"]), 8)
        spent_target = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
        for row in registry["rows"]:
            if row["task"] == spent_target:
                self.assertIn(row["task"], spent["spent"])
            else:
                self.assertNotIn(row["task"], spent["spent"])
            self.assertIs(row["spendable"], False)


if __name__ == "__main__":
    unittest.main()
