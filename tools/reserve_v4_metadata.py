#!/usr/bin/env python3
"""T11.115.1: derive v4 target contracts and witness metadata deterministically.

Target contracts are derived from the public query strings only
(``.bench/problems.json`` ``query`` field, public classification metadata, and
the committed public modulus definitions).  Witness metadata is derived from
each private dev-corpus query and its manifest modulus (located by the
witness's ``object_sha256``), or from the public query of an exposed target.

No human proof file, proof tree, benchmark object, or emitter is opened.  An
audit hook refuses proof paths fail closed.

Usage:
    python3 tools/reserve_v4_metadata.py --write-contracts
    python3 tools/reserve_v4_metadata.py --write-witnesses
    python3 tools/reserve_v4_metadata.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = Path(__file__).resolve().parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import reserve_scope  # noqa: E402

RESERVE_REL = "research/axis-a/sealed-reserve.json"
CLASSIFICATION_REL = "research/experiments/xcii678/reserve-classification.json"
WITNESSES_REL = "research/axis-a/reserve-shape-witnesses.json"
PROBLEMS_REL = ".bench/problems.json"
CONTRACTS_REL = "research/axis-a/reserve-target-contracts-v4.json"
PUBLIC_MODULUS_REL = reserve_scope.PUBLIC_MODULUS_REL
DEV_CORPORA = ("tomont", "cmul", "tomont-real", "cmul-real")
OBJECT_SHA_RE = re.compile(r"\bobject_sha256=([0-9a-f]{64})\b")


class MetadataError(RuntimeError):
    """Raised when v4 derivation inputs are missing or inconsistent."""


def install_proof_open_guard() -> None:
    def hook(event: str, args: tuple) -> None:
        if event != "open":
            return
        path = args[0]
        if not isinstance(path, (str, bytes, Path)):
            return
        text = path.decode("utf-8", "replace") if isinstance(path, bytes) else str(path)
        normalized = text.replace("\\", "/")
        if (
            "/proofs/" in normalized
            or normalized.endswith(".ml")
            or "/.bench/s2n-bignum" in normalized
        ):
            raise PermissionError(f"reserve_v4_metadata: forbidden path open: {text}")

    sys.addaudithook(hook)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def canonical_text(document: dict) -> str:
    return json.dumps(document, indent=2, sort_keys=True) + "\n"


def _load_json(path: Path) -> tuple[dict, bytes]:
    if not path.is_file():
        raise MetadataError(f"input missing: {path}")
    raw = path.read_bytes()
    try:
        return json.loads(raw.decode("utf-8")), raw
    except ValueError as exc:
        raise MetadataError(f"unreadable JSON: {path}: {exc}") from exc


def build_contracts_document(root: Path = ROOT) -> dict:
    root_path = Path(root)
    reserve_doc, reserve_raw = _load_json(root_path / RESERVE_REL)
    # The committed v4 target contracts are pinned to the pre-spend 33-id
    # reserve snapshot.  After a sanctioned preregistered spend shrinks the
    # live active reserve, keep deriving from the archived byte-exact snapshot
    # recorded by the committed contracts, as reserve_populations does for the
    # frozen v1-v4 registries.
    contracts_path = root_path / CONTRACTS_REL
    if contracts_path.is_file():
        try:
            current = json.loads(contracts_path.read_text(encoding="utf-8"))
        except ValueError:
            current = {}
        recorded = (
            current.get("sources", {})
            .get("reserve", {})
            .get("file_sha256")
            if isinstance(current, dict)
            else None
        )
        if isinstance(recorded, str) and sha256_bytes(reserve_raw) != recorded:
            for candidate in sorted(
                (root_path / "research/axis-a").glob("sealed-reserve-v*.json")
            ):
                raw = candidate.read_bytes()
                if sha256_bytes(raw) == recorded:
                    reserve_doc = json.loads(raw.decode("utf-8"))
                    reserve_raw = raw
                    break
    classification_doc, classification_raw = _load_json(root_path / CLASSIFICATION_REL)
    modulus_path = root_path / PUBLIC_MODULUS_REL
    modulus_doc, modulus_raw = _load_json(modulus_path)
    problems_doc, problems_raw = _load_json(root_path / PROBLEMS_REL)
    modulus_definitions = reserve_scope.load_public_modulus_definitions(root_path)
    _ = modulus_doc
    rows_by_task = {
        row.get("task"): row
        for row in classification_doc.get("rows", [])
        if isinstance(row, dict)
    }
    tasks = list(reserve_doc.get("tasks", []))
    if tasks != sorted(tasks) or not tasks:
        raise MetadataError("active reserve task list is empty or unsorted")

    contract_rows: list[dict] = []
    for task in tasks:
        class_row = rows_by_task.get(task)
        if class_row is None:
            raise MetadataError(f"classification missing reserve task: {task}")
        shape_class = class_row.get("query_shape_class")
        query_entry = problems_doc.get(task)
        if not isinstance(query_entry, dict) or not isinstance(
            query_entry.get("query"), str
        ):
            raise MetadataError(f"public query missing for reserve task: {task}")
        query = query_entry["query"]
        query_sha = sha256_bytes(query.encode("utf-8"))
        if query_sha != class_row.get("query_sha256"):
            raise MetadataError(
                f"public query sha256 disagrees with classification: {task}"
            )
        base = {
            "task": task,
            "arch": class_row.get("arch"),
            "op": class_row.get("op"),
            "family": class_row.get("family"),
            "query_shape_class": shape_class,
            "query_sha256": query_sha,
        }
        if shape_class in reserve_scope.V4_SUPPORTED_CLASSES:
            try:
                derived = reserve_scope.derive_target_contract_from_query(
                    str(shape_class),
                    query,
                    modulus_definitions=modulus_definitions,
                )
            except reserve_scope.ScopeError as exc:
                raise MetadataError(f"v4 derivation failed for {task}: {exc}") from exc
            base.update(
                {
                    "v4_supported": True,
                    "operation_class": derived["operation_class"],
                    "preconditions": derived["preconditions"],
                    "modulus_class": derived["modulus_class"],
                    "derivation_reason": (
                        "derived from the public query text and the committed "
                        "public modulus definitions; no proof file read"
                    ),
                }
            )
        else:
            base.update(
                {
                    "v4_supported": False,
                    "operation_class": None,
                    "preconditions": None,
                    "modulus_class": None,
                    "derivation_reason": (
                        f"v4 rule not defined for query shape class "
                        f"{shape_class!r}; fail closed"
                    ),
                }
            )
        contract_rows.append(base)
    contract_rows.sort(key=lambda row: str(row["task"]))
    return {
        "schema": reserve_scope.TARGET_CONTRACTS_SCHEMA_V4,
        "rule_version": reserve_scope.WITNESS_RULE_VERSION_V4,
        "generated_for": (
            "T11.115.1 v4 target public-query preconditions and modulus-class contracts"
        ),
        "generated_by": "tools/reserve_v4_metadata.py",
        "public_query_only": True,
        "sources": {
            "reserve": {
                "path": RESERVE_REL,
                "file_sha256": sha256_bytes(reserve_raw),
            },
            "classification": {
                "path": CLASSIFICATION_REL,
                "file_sha256": sha256_bytes(classification_raw),
            },
            "public_modulus_definitions": {
                "path": PUBLIC_MODULUS_REL,
                "file_sha256": sha256_bytes(modulus_raw),
            },
            "problems_query_field_only": {
                "path": PROBLEMS_REL,
                "file_sha256": sha256_bytes(problems_raw),
                "note": "read only the public query field; no proof path opened",
            },
        },
        "counts": {
            "total": len(contract_rows),
            "v4_supported": sum(1 for row in contract_rows if row["v4_supported"]),
            "v4_unsupported": sum(
                1 for row in contract_rows if not row["v4_supported"]
            ),
        },
        "rows": contract_rows,
    }


def _dev_manifest_index(root: Path) -> tuple[dict[str, dict], dict[str, dict]]:
    by_object: dict[str, dict] = {}
    manifest_info: dict[str, dict] = {}
    for corpus in DEV_CORPORA:
        manifest_rel = f"research/dev-corpus/{corpus}/manifest.json"
        manifest_doc, manifest_raw = _load_json(root / manifest_rel)
        manifest_info[manifest_rel] = {
            "path": manifest_rel,
            "file_sha256": sha256_bytes(manifest_raw),
        }
        for width in manifest_doc.get("widths", []):
            if not isinstance(width, dict):
                continue
            obj_sha = width.get("object_sha256")
            if not isinstance(obj_sha, str):
                continue
            if obj_sha in by_object:
                raise MetadataError(f"duplicate dev-corpus object digest: {obj_sha}")
            by_object[obj_sha] = {
                "corpus": corpus,
                "width": width,
                "manifest_rel": manifest_rel,
            }
    return by_object, manifest_info


def annotate_witnesses_document(root: Path = ROOT) -> tuple[dict, dict]:
    root_path = Path(root)
    witness_path = root_path / WITNESSES_REL
    witness_doc, witness_raw = _load_json(witness_path)
    _ = witness_raw
    modulus_definitions = reserve_scope.load_public_modulus_definitions(root_path)
    problems_doc, problems_raw = _load_json(root_path / PROBLEMS_REL)
    by_object, manifest_info = _dev_manifest_index(root_path)
    problems_sha = sha256_bytes(problems_raw)

    for shape_class, entry in witness_doc.get("classes", {}).items():
        if not isinstance(entry, dict):
            continue
        for witness in entry.get("witnesses", []):
            if not isinstance(witness, dict):
                raise MetadataError(f"non-object witness in class {shape_class}")
            source_class = witness.get("source_class")
            task = witness.get("task")
            if source_class == "exposed":
                query_entry = problems_doc.get(task)
                if not isinstance(query_entry, dict) or not isinstance(
                    query_entry.get("query"), str
                ):
                    raise MetadataError(f"public query missing for exposed witness: {task}")
                query = query_entry["query"]
                source = {
                    "query_path": f"{PROBLEMS_REL}#{task}.query",
                    "query_sha256": sha256_bytes(query.encode("utf-8")),
                    "modulus_source": PUBLIC_MODULUS_REL,
                    "problems_file_sha256": problems_sha,
                    "kind": "public query field only",
                }
                metadata = reserve_scope.build_v4_witness_metadata(
                    shape_class,
                    query,
                    modulus_definitions=modulus_definitions,
                    source=source,
                )
            elif source_class == "private_dev_corpus":
                line = witness.get("verdict_line")
                match = OBJECT_SHA_RE.search(str(line))
                if not match:
                    raise MetadataError(
                        f"private witness lacks object_sha256 in verdict_line: {task}"
                    )
                info = by_object.get(match.group(1))
                if info is None:
                    raise MetadataError(
                        f"private witness object digest not found in dev manifests: {task}"
                    )
                width = info["width"]
                query_rel = (
                    f"research/dev-corpus/{info['corpus']}/{width.get('query')}"
                )
                query_path = root_path / query_rel
                if not query_path.is_file():
                    raise MetadataError(f"private query missing: {query_rel}")
                query_raw = query_path.read_bytes()
                query = query_raw.decode("utf-8")
                if sha256_bytes(query_raw) != width.get("query_sha256"):
                    raise MetadataError(
                        f"private query digest mismatch with manifest: {query_rel}"
                    )
                modulus_name = width.get("modulus_name")
                modulus_decimal = width.get("modulus_decimal")
                if not isinstance(modulus_name, str) or not isinstance(
                    modulus_decimal, str
                ):
                    raise MetadataError(f"private manifest modulus missing: {query_rel}")
                source = {
                    "query_path": query_rel,
                    "query_sha256": sha256_bytes(query_raw),
                    "modulus_symbol": modulus_name,
                    "modulus_decimal": modulus_decimal,
                    "modulus_source": info["manifest_rel"],
                    "manifest_sha256": manifest_info[info["manifest_rel"]][
                        "file_sha256"
                    ],
                    "kind": "private dev-corpus query and manifest modulus",
                }
                metadata = reserve_scope.build_v4_witness_metadata(
                    shape_class,
                    query,
                    modulus_definitions=modulus_definitions,
                    modulus_override={modulus_name: int(modulus_decimal, 10)},
                    source=source,
                )
            else:
                raise MetadataError(
                    f"unrecognised witness source_class {source_class!r} for {task}"
                )
            witness["v4_metadata"] = metadata
    return witness_doc, {"manifests": manifest_info, "problems_sha256": problems_sha}


def write_contracts(root: Path = ROOT) -> Path:
    path = Path(root) / CONTRACTS_REL
    document = build_contracts_document(root)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(canonical_text(document), encoding="utf-8")
    return path


def write_witnesses(root: Path = ROOT) -> Path:
    path = Path(root) / WITNESSES_REL
    document, _info = annotate_witnesses_document(root)
    path.write_text(json.dumps(document, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return path


def check_outputs(root: Path = ROOT) -> list[str]:
    problems: list[str] = []
    contracts_path = Path(root) / CONTRACTS_REL
    expected_contracts = canonical_text(build_contracts_document(root))
    if not contracts_path.is_file() or contracts_path.read_text(encoding="utf-8") != expected_contracts:
        problems.append(f"contracts drift: {CONTRACTS_REL}")
    witness_path = Path(root) / WITNESSES_REL
    expected_witnesses, _info = annotate_witnesses_document(root)
    expected_text = json.dumps(expected_witnesses, indent=2, ensure_ascii=False) + "\n"
    if not witness_path.is_file() or witness_path.read_text(encoding="utf-8") != expected_text:
        problems.append(f"witness v4 metadata drift: {WITNESSES_REL}")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root", default=str(ROOT), help="repository root (default repository root)"
    )
    parser.add_argument("--write-contracts", action="store_true")
    parser.add_argument("--write-witnesses", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    install_proof_open_guard()
    try:
        if args.write_contracts:
            path = write_contracts(root)
            doc = json.loads(path.read_text(encoding="utf-8"))
            print(f"wrote {path.relative_to(root).as_posix()}")
            print(
                "contracts total={} v4_supported={} v4_unsupported={} sha256={}".format(
                    doc["counts"]["total"],
                    doc["counts"]["v4_supported"],
                    doc["counts"]["v4_unsupported"],
                    sha256_file(path),
                )
            )
        if args.write_witnesses:
            path = write_witnesses(root)
            doc = json.loads(path.read_text(encoding="utf-8"))
            annotated = sum(
                1
                for entry in doc.get("classes", {}).values()
                for witness in entry.get("witnesses", [])
                if isinstance(witness, dict) and isinstance(witness.get("v4_metadata"), dict)
            )
            print(f"wrote {path.relative_to(root).as_posix()}")
            print(f"witnesses annotated={annotated} sha256={sha256_file(path)}")
        if args.check:
            issues = check_outputs(root)
            if issues:
                for issue in issues:
                    print(issue, file=sys.stderr)
                return 1
            print("check: OK contracts and witness v4 metadata match deterministic derivation")
            return 0
        if not (args.write_contracts or args.write_witnesses or args.check):
            parser.print_help()
        return 0
    except (MetadataError, reserve_scope.ScopeError) as exc:
        print(f"reserve_v4_metadata: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
