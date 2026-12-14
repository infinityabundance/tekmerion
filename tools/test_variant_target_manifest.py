#!/usr/bin/env python3
"""Tests for ``tools/variant_target_manifest.py`` (T11.103.7).

Coverage:
  * the committed bound target manifests validate against bytes and verdicts;
  * the generator reproduces the committed manifests deterministically;
  * a flipped object / statement / query / conclusion digest is refused by kind
    and record name;
  * a bound record with a missing or malformed identity is refused;
  * verdicts bound to another object or with a wrong digest are refused;
  * a not-checked record cannot carry a conclusion;
  * when variant bytes/transcripts are absent, validation and generation fall
    back to the committed manifest digests and report what was not recomputed
    from bytes (without crashing or inventing a conclusion).
"""

from __future__ import annotations

import copy
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import variant_target_manifest as vtm  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CONCL = "cd" * 32
OTHER_CONCL = "ce" * 32
OTHER_OBJECT = "ef" * 32
THEOREM = "BIGNUM_MADD_CORRECT"


def load_committed(name: str) -> dict:
    path = ROOT / vtm.CONFIGS[name]["out"]
    return json.loads(path.read_text(encoding="utf-8"))


def load_source_maps(name: str) -> tuple[dict, dict]:
    source = json.loads(
        (ROOT / vtm.CONFIGS[name]["source_manifest"]).read_text(encoding="utf-8")
    )
    authority = json.loads(
        (ROOT / vtm.CONFIGS[name]["authority_manifest"]).read_text(encoding="utf-8")
    )
    return vtm.variant_map(source), vtm.variant_map(authority)


def flip_digest(digest: str) -> str:
    replacement = "0" if digest[0] != "0" else "1"
    return replacement + digest[1:]


def make_synthetic(root: Path, *, checked: bool = True) -> dict:
    object_bytes = b"synthetic variant object\n"
    query_bytes = b"synthetic variant query statement\n"
    (root / "variant.o").write_bytes(object_bytes)
    (root / "variant.query").write_bytes(query_bytes)
    object_sha = vtm.sha256_bytes(object_bytes)
    query_sha = vtm.sha256_bytes(query_bytes)
    record = {
        "id": "xcii533:register_permutation:000",
        "experiment": "XCII.533",
        "operator": "register_permutation",
        "index": 0,
        "theorem": THEOREM,
        "object_path": "variant.o",
        "object_sha256": object_sha,
        "object_origin": "bytes",
        "statement_path": "variant.query",
        "statement_sha256": query_sha,
        "statement_origin": "bytes",
        "query_path": "variant.query",
        "query_sha256": query_sha,
        "query_origin": "bytes",
        "kernel_status": "checked",
        "conclusion_sha256": CONCL,
        "conclusion_source": "verdict-transcript",
        "verdict_path": "verdict.transcript",
        "verdict_sha256": None,
        "verdict_object_sha256": object_sha,
        "source_conclusion_superseded": False,
    }
    if checked:
        write_verdict(root / "verdict.transcript", object_sha, CONCL)
        record["verdict_sha256"] = vtm.sha256_file(root / "verdict.transcript")
    else:
        record.update(
            {
                "kernel_status": "not-checked",
                "conclusion_sha256": None,
                "conclusion_source": None,
                "verdict_path": None,
                "verdict_sha256": None,
                "verdict_object_sha256": None,
            }
        )
    return record


def write_verdict(
    path: Path,
    object_sha: str,
    conclusion: str,
    *,
    theorem: str = THEOREM,
    status: str = "checked",
    hyp: int = 0,
    frees: int = 0,
    mask: str = "1,2,3",
) -> None:
    path.write_text(
        "transcript noise\n"
        f"===VERDICT=== status={status} theorem={theorem} "
        f"conclusion_sha256={conclusion} hyp={hyp} frees={frees} "
        f"axiom_mask={mask} object_sha256={object_sha}\n",
        encoding="utf-8",
    )


def committed_checked_record(name: str) -> dict:
    data = load_committed(name)
    for record in data["targets"]:
        if record["kernel_status"] == "checked" and record.get("verdict_path"):
            if (ROOT / record["verdict_path"]).is_file():
                return record
    raise AssertionError(f"{name}: no checked record with a present verdict transcript")


class CommittedManifestTests(unittest.TestCase):
    def test_committed_manifests_validate_against_bytes_and_verdicts(self) -> None:
        for name in ("xcii464", "xcii533"):
            with self.subTest(manifest=name):
                data = load_committed(name)
                report = vtm.validate_manifest(data, ROOT, config_name=name)
                total = len(data["targets"])
                self.assertEqual(report["records"], total)
                self.assertEqual(report["accepted"], total)
                self.assertEqual(report["object_recomputed_from_bytes"], total)
                self.assertEqual(report["statement_recomputed_from_bytes"], total)
                self.assertEqual(report["query_recomputed_from_bytes"], total)
                self.assertEqual(
                    report["verdict_recomputed_from_bytes"], report["checked"]
                )
                self.assertEqual(
                    report["checked"] + report["not_checked"], report["records"]
                )
                self.assertEqual(report["fallbacks"], [])
                # null conclusions occur exactly on not-checked records
                for record in data["targets"]:
                    if record["kernel_status"] == "not-checked":
                        self.assertIsNone(record["conclusion_sha256"])
                        self.assertIsNone(record["conclusion_source"])
                    else:
                        self.assertTrue(vtm.is_hex64(record["conclusion_sha256"]))

    def test_generator_reproduces_committed_manifest(self) -> None:
        for name in ("xcii464", "xcii533"):
            with self.subTest(manifest=name):
                self.assertEqual(
                    vtm.build_target_manifest(name, ROOT), load_committed(name)
                )

    def test_committed_conclusion_bound_matches_source_authority(self) -> None:
        for name in ("xcii464", "xcii533"):
            with self.subTest(manifest=name):
                data = load_committed(name)
                _source, authority = load_source_maps(name)
                for record in data["targets"]:
                    key = (record["operator"], record["index"])
                    auth = authority[key]
                    self.assertEqual(
                        record["conclusion_sha256"], auth.get("conclusion_sha256")
                    )


class SyntheticAcceptanceTests(unittest.TestCase):
    def test_checked_record_is_accepted(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            record = make_synthetic(root, checked=True)
            report = vtm.validate_record(
                record,
                root,
                experiment="XCII.533",
                expected_theorem=THEOREM,
            )
            self.assertTrue(report["checked"])
            self.assertTrue(report["object_recomputed"])
            self.assertTrue(report["statement_recomputed"])
            self.assertTrue(report["query_recomputed"])
            self.assertTrue(report["verdict_recomputed"])
            self.assertEqual(report["fallbacks"], [])

    def test_not_checked_record_with_null_conclusion_is_accepted(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            record = make_synthetic(root, checked=False)
            report = vtm.validate_record(
                record,
                root,
                experiment="XCII.533",
                expected_theorem=THEOREM,
            )
            self.assertFalse(report["checked"])
            self.assertTrue(report["object_recomputed"])
            self.assertIsNone(record["conclusion_sha256"])
            self.assertEqual(report["fallbacks"], [])


class DigestFlipRefusalTests(unittest.TestCase):
    def _assert_flip_refused(self, field: str, expected_kind: str) -> None:
        name = "xcii533"
        data = load_committed(name)
        source_map, authority_map = load_source_maps(name)
        record = copy.deepcopy(committed_checked_record(name))
        key = (record["operator"], record["index"])
        record[field] = flip_digest(record[field])
        with self.assertRaises(vtm.TargetRefusal) as captured:
            vtm.validate_record(
                record,
                ROOT,
                source_record=source_map[key],
                authority_record=authority_map[key],
                experiment=data["experiment"],
                expected_theorem=data["theorem"],
            )
        exc = captured.exception
        self.assertEqual(exc.kind, expected_kind)
        self.assertEqual(exc.record_id, record["id"])
        self.assertIn(record["id"], str(exc))
        self.assertEqual(exc.field, field)

    def test_flipped_object_digest_is_refused(self) -> None:
        self._assert_flip_refused("object_sha256", "ObjectDigestMismatch")

    def test_flipped_statement_digest_is_refused(self) -> None:
        self._assert_flip_refused("statement_sha256", "StatementDigestMismatch")

    def test_flipped_query_digest_is_refused(self) -> None:
        self._assert_flip_refused("query_sha256", "QueryDigestMismatch")

    def test_flipped_conclusion_digest_is_refused(self) -> None:
        self._assert_flip_refused("conclusion_sha256", "ConclusionMismatch")

    def test_flipped_verdict_sha_is_refused(self) -> None:
        self._assert_flip_refused("verdict_sha256", "VerdictDigestMismatch")


class IdentityShapeRefusalTests(unittest.TestCase):
    def _record(self) -> dict:
        return copy.deepcopy(committed_checked_record("xcii533"))

    def test_missing_bound_identity_is_refused(self) -> None:
        fields = (
            "id",
            "experiment",
            "operator",
            "index",
            "theorem",
            "object_path",
            "object_sha256",
            "statement_path",
            "statement_sha256",
            "query_path",
            "query_sha256",
            "kernel_status",
            "conclusion_sha256",
        )
        base = self._record()
        for field in fields:
            with self.subTest(field=field):
                record = copy.deepcopy(base)
                del record[field]
                with self.assertRaises(vtm.TargetRefusal) as captured:
                    vtm.validate_record(
                        record,
                        ROOT,
                        experiment="XCII.533",
                        expected_theorem=THEOREM,
                    )
                exc = captured.exception
                self.assertEqual(exc.kind, "MissingIdentity")
                self.assertEqual(exc.field, field)

    def test_malformed_bound_identity_is_refused(self) -> None:
        base = self._record()
        cases = {
            "object_sha256": "not-a-digest",
            "statement_sha256": "xyz",
            "query_sha256": "12",
            "conclusion_sha256": "still-not-hex",
            "object_path": "",
            "statement_path": "",
            "query_path": "",
            "id": "bad-id",
            "experiment": "",
            "theorem": "",
            "kernel_status": "maybe",
            "index": -1,
        }
        for field, bad_value in cases.items():
            with self.subTest(field=field):
                record = copy.deepcopy(base)
                record[field] = bad_value
                with self.assertRaises(vtm.TargetRefusal) as captured:
                    vtm.validate_record(
                        record,
                        ROOT,
                        experiment="XCII.533",
                        expected_theorem=THEOREM,
                    )
                self.assertEqual(captured.exception.kind, "MalformedIdentity")
                self.assertEqual(captured.exception.field, field)

    def test_checked_record_with_null_conclusion_is_refused(self) -> None:
        record = self._record()
        record["conclusion_sha256"] = None
        with self.assertRaises(vtm.TargetRefusal) as captured:
            vtm.validate_record(
                record, ROOT, experiment="XCII.533", expected_theorem=THEOREM
            )
        self.assertEqual(captured.exception.kind, "MissingIdentity")
        self.assertEqual(captured.exception.field, "conclusion_sha256")

    def test_not_checked_record_with_non_null_conclusion_is_refused(self) -> None:
        record = copy.deepcopy(committed_checked_record("xcii533"))
        record["kernel_status"] = "not-checked"
        record["conclusion_sha256"] = CONCL
        with self.assertRaises(vtm.TargetRefusal) as captured:
            vtm.validate_record(
                record, ROOT, experiment="XCII.533", expected_theorem=THEOREM
            )
        self.assertEqual(captured.exception.kind, "ConclusionForUnchecked")
        self.assertEqual(captured.exception.field, "conclusion_sha256")

    def test_not_checked_record_with_checked_verdict_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            record = make_synthetic(root, checked=True)
            record["kernel_status"] = "not-checked"
            record["conclusion_sha256"] = None
            record["conclusion_source"] = None
            with self.assertRaises(vtm.TargetRefusal) as captured:
                vtm.validate_record(
                    record, root, experiment="XCII.533", expected_theorem=THEOREM
                )
            self.assertEqual(captured.exception.kind, "KernelStatusMismatch")


class VerdictBindingRefusalTests(unittest.TestCase):
    def test_verdict_bound_to_other_object_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            record = make_synthetic(root, checked=True)
            write_verdict(root / "verdict.transcript", OTHER_OBJECT, CONCL)
            record["verdict_sha256"] = vtm.sha256_file(root / "verdict.transcript")
            record["verdict_object_sha256"] = OTHER_OBJECT
            with self.assertRaises(vtm.TargetRefusal) as captured:
                vtm.validate_record(
                    record, root, experiment="XCII.533", expected_theorem=THEOREM
                )
            self.assertEqual(captured.exception.kind, "VerdictObjectMismatch")
            self.assertEqual(captured.exception.expected, record["object_sha256"])
            self.assertEqual(captured.exception.found, OTHER_OBJECT)

    def test_verdict_with_different_conclusion_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            record = make_synthetic(root, checked=True)
            write_verdict(
                root / "verdict.transcript", record["object_sha256"], OTHER_CONCL
            )
            record["verdict_sha256"] = vtm.sha256_file(root / "verdict.transcript")
            with self.assertRaises(vtm.TargetRefusal) as captured:
                vtm.validate_record(
                    record, root, experiment="XCII.533", expected_theorem=THEOREM
                )
            self.assertEqual(captured.exception.kind, "ConclusionMismatch")

    def test_verdict_with_other_theorem_or_weaker_counts_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            record = make_synthetic(root, checked=True)
            write_verdict(
                root / "verdict.transcript",
                record["object_sha256"],
                CONCL,
                theorem="OTHER_THEOREM",
            )
            record["verdict_sha256"] = vtm.sha256_file(root / "verdict.transcript")
            with self.assertRaises(vtm.TargetRefusal) as captured:
                vtm.validate_record(
                    record, root, experiment="XCII.533", expected_theorem=THEOREM
                )
            self.assertEqual(captured.exception.kind, "VerdictTheoremMismatch")

            write_verdict(
                root / "verdict.transcript",
                record["object_sha256"],
                CONCL,
                hyp=1,
            )
            record["verdict_sha256"] = vtm.sha256_file(root / "verdict.transcript")
            with self.assertRaises(vtm.TargetRefusal) as captured:
                vtm.validate_record(
                    record, root, experiment="XCII.533", expected_theorem=THEOREM
                )
            self.assertEqual(captured.exception.kind, "VerdictNotChecked")


class FallbackTests(unittest.TestCase):
    def test_validator_falls_back_when_variant_files_are_absent(self) -> None:
        name = "xcii533"
        data = load_committed(name)
        source_map, authority_map = load_source_maps(name)
        record = committed_checked_record(name)
        key = (record["operator"], record["index"])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            report = vtm.validate_record(
                record,
                root,
                source_record=source_map[key],
                authority_record=authority_map[key],
                experiment=data["experiment"],
                expected_theorem=data["theorem"],
            )
        self.assertFalse(report["object_recomputed"])
        self.assertFalse(report["statement_recomputed"])
        self.assertFalse(report["query_recomputed"])
        self.assertFalse(report["verdict_recomputed"])
        fields = {item["field"] for item in report["fallbacks"]}
        self.assertTrue(
            {"object_sha256", "statement_sha256", "query_sha256", "verdict_path"}
            <= fields
        )
        self.assertTrue(
            all(
                item["source"] == "committed-manifest-fallback"
                for item in report["fallbacks"]
            )
        )

    def test_fallback_still_refuses_digest_disagreement(self) -> None:
        name = "xcii533"
        data = load_committed(name)
        source_map, authority_map = load_source_maps(name)
        record = copy.deepcopy(committed_checked_record(name))
        key = (record["operator"], record["index"])
        record["object_sha256"] = flip_digest(record["object_sha256"])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with self.assertRaises(vtm.TargetRefusal) as captured:
                vtm.validate_record(
                    record,
                    root,
                    source_record=source_map[key],
                    authority_record=authority_map[key],
                    experiment=data["experiment"],
                    expected_theorem=data["theorem"],
                )
        exc = captured.exception
        self.assertEqual(exc.kind, "ObjectDigestMismatch")
        self.assertIn("not recomputed", str(exc))

    def test_generator_falls_back_when_bench_is_absent(self) -> None:
        for name in ("xcii464", "xcii533"):
            with self.subTest(manifest=name):
                cfg = vtm.CONFIGS[name]
                with tempfile.TemporaryDirectory() as tmp:
                    root = Path(tmp)
                    relpaths = {cfg["source_manifest"], cfg["authority_manifest"]}
                    if cfg.get("theorem_manifest"):
                        relpaths.add(cfg["theorem_manifest"])
                    for relpath in relpaths:
                        destination = root / relpath
                        destination.parent.mkdir(parents=True, exist_ok=True)
                        destination.write_text(
                            (ROOT / relpath).read_text(encoding="utf-8"),
                            encoding="utf-8",
                        )
                    header = vtm.build_target_manifest(name, root)
                    counts = header["counts"]["all"]
                    br = header["byte_recomputation"]
                    self.assertEqual(counts["total"], len(header["targets"]))
                    self.assertEqual(br["object_recomputed_from_bytes"], 0)
                    self.assertEqual(
                        br["object_committed_manifest_fallback"], counts["total"]
                    )
                    self.assertEqual(br["statement_recomputed_from_bytes"], 0)
                    self.assertEqual(
                        br["statement_committed_manifest_fallback"], counts["total"]
                    )
                    self.assertEqual(br["verdict_recomputed_from_bytes"], 0)
                    self.assertEqual(
                        br["conclusion_committed_manifest_fallback"],
                        counts["checked"],
                    )
                    for record in header["targets"]:
                        self.assertEqual(
                            record["object_origin"], "committed-manifest-fallback"
                        )
                        self.assertEqual(
                            record["statement_origin"], "committed-manifest-fallback"
                        )
                        if record["kernel_status"] == "not-checked":
                            self.assertIsNone(record["conclusion_sha256"])
                            self.assertIsNone(record["conclusion_source"])
                        else:
                            self.assertEqual(
                                record["conclusion_source"],
                                "committed-manifest-fallback",
                            )
                            self.assertTrue(
                                vtm.is_hex64(record["conclusion_sha256"])
                            )
                    report = vtm.validate_manifest(header, root, config_name=name)
                    self.assertEqual(report["accepted"], counts["total"])
                    self.assertEqual(report["verdict_recomputed_from_bytes"], 0)
                    self.assertTrue(report["fallbacks"])


class ManifestShapeRefusalTests(unittest.TestCase):
    def test_duplicate_record_is_refused(self) -> None:
        data = load_committed("xcii533")
        data["targets"].append(copy.deepcopy(data["targets"][0]))
        with self.assertRaises(vtm.TargetRefusal) as captured:
            vtm.validate_manifest(data, ROOT, config_name="xcii533")
        self.assertEqual(captured.exception.kind, "DuplicateRecord")

    def test_missing_variant_is_refused(self) -> None:
        data = load_committed("xcii533")
        data["targets"] = data["targets"][:-1]
        with self.assertRaises(vtm.TargetRefusal) as captured:
            vtm.validate_manifest(data, ROOT, config_name="xcii533")
        self.assertEqual(captured.exception.kind, "MissingVariant")

    def test_wrong_schema_is_refused(self) -> None:
        data = load_committed("xcii533")
        data["schema"] = "something-else"
        with self.assertRaises(vtm.TargetRefusal) as captured:
            vtm.validate_manifest(data, ROOT, config_name="xcii533")
        self.assertEqual(captured.exception.kind, "MalformedManifest")


if __name__ == "__main__":
    unittest.main()
