#!/usr/bin/env python3
"""tools/supersession.py — machine-readable evidence supersession.

A historical evidence record is sometimes kept byte-for-byte after a later
record makes it non-current.  Prose (``SUPERSEDED.md``) together with an
append-only failure store is enough for a human, but not for a machine: a
consumer that reads ``refusal.json`` cannot tell from that file alone that the
observation path now admits.

This tool reads ``research/axis-a/supersessions.json``, a small registry of
directed edges::

    {id, task, superseded: {path, sha256, kind},
     superseding: {path, sha256, kind}, reason, claim, recorded_at}

Every digest is recomputed from the working tree; a digest that is missing or
disagrees with the file is refused.  The registry is a **status record**, not a
proof, a certificate or an admission.  It never edits an evidence byte.

Commands
--------
    python3 tools/supersession.py --validate
    python3 tools/supersession.py --status TASK
    python3 tools/supersession.py --status TASK --json

Exit status
-----------
    0   valid registry / status printed
    1   registry refused (missing or mismatched digest, duplicate, cycle)
    2   usage error or unreadable registry

Standard library only.  No network, no cargo, no HOL.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

SCHEMA_REGISTRY = "tekmerion.supersessions/1"
SCHEMA_STATUS = "tekmerion.supersession-status/1"
REGISTRY_RELATIVE = Path("research") / "axis-a" / "supersessions.json"

ENTRY_FIELDS = ("id", "task", "superseded", "superseding", "reason", "claim", "recorded_at")
RECORD_FIELDS = ("path", "sha256", "kind")

_HEX64 = re.compile(r"^[0-9a-f]{64}$")


class RegistryError(Exception):
    """The registry is absent, unreadable or not a supersession document."""


def repo_root_from_tool() -> Path:
    return Path(__file__).resolve().parents[1]


def sha256_path(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def registry_path(repo_root: Path, registry: str | None = None) -> Path:
    if registry is not None:
        return Path(registry)
    return Path(repo_root) / REGISTRY_RELATIVE


def load_registry(repo_root: Path, registry: str | None = None) -> dict:
    """Read the registry and return ``{schema, supersessions, path}``."""
    path = registry_path(repo_root, registry)
    if not path.is_file():
        raise RegistryError(f"registry not found: {path}")
    try:
        body = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise RegistryError(f"registry is not readable JSON: {path}: {exc}") from exc

    if isinstance(body, list):
        schema = None
        entries = body
    elif isinstance(body, dict):
        schema = body.get("schema")
        entries = body.get("supersessions")
        if entries is None:
            entries = body.get("entries")
    else:
        raise RegistryError("registry must be a JSON object or array")

    if not isinstance(entries, list):
        raise RegistryError("registry must carry a 'supersessions' array")
    return {"schema": schema, "supersessions": entries, "path": str(path)}


def _record_problem(
    record, side: str, where: str, repo_root: Path, problems: list[str]
) -> tuple[str | None, str | None, str | None]:
    if not isinstance(record, dict):
        problems.append(f"{where}.{side}: must be an object")
        return None, None, None
    path = record.get("path")
    digest = record.get("sha256")
    kind = record.get("kind")
    if not isinstance(path, str) or not path.strip():
        problems.append(f"{where}.{side}.path: must be a non-empty string")
        path = None
    if not isinstance(kind, str) or not kind.strip():
        problems.append(f"{where}.{side}.kind: must be a non-empty string")
        kind = None
    if not isinstance(digest, str) or not _HEX64.match(digest):
        problems.append(f"{where}.{side}.sha256: missing or not a 64-hex digest")
        digest = None
    if path is not None and path.startswith("/"):
        problems.append(f"{where}.{side}.path: must be repository-relative, got {path!r}")
        path = None
    if path is not None and digest is not None:
        full = Path(repo_root) / path
        if not full.is_file():
            problems.append(f"{where}.{side}: missing record {path}")
        else:
            actual = sha256_path(full)
            if actual != digest:
                problems.append(
                    f"{where}.{side}: digest mismatch for {path}: "
                    f"recorded {digest}, actual {actual}"
                )
    return path, digest, kind


def _cycles(edges: dict[str, set[str]]) -> list[list[str]]:
    """Return every directed cycle in the supersession path graph."""
    white, gray, black = 0, 1, 2
    colour: dict[str, int] = {}
    stack: list[str] = []
    found: list[list[str]] = []

    def visit(node: str) -> None:
        colour[node] = gray
        stack.append(node)
        for neighbour in sorted(edges.get(node, ())):
            state = colour.get(neighbour, white)
            if state == gray:
                start = stack.index(neighbour)
                found.append(stack[start:] + [neighbour])
            elif state == white:
                visit(neighbour)
        stack.pop()
        colour[node] = black

    for node in sorted(edges):
        if colour.get(node, white) == white:
            visit(node)
    return found


def validate_registry(registry: dict, repo_root: Path) -> list[str]:
    """Recompute every digest and refuse missing, duplicate or cyclic entries."""
    problems: list[str] = []
    entries = registry.get("supersessions")
    if not isinstance(entries, list):
        return ["registry has no supersessions array"]

    ids: set[str] = set()
    pairs: set[tuple[str, str, str, str]] = set()
    edges: dict[str, set[str]] = {}

    for index, entry in enumerate(entries):
        where = f"entry[{index}]"
        if not isinstance(entry, dict):
            problems.append(f"{where}: must be an object")
            continue
        for field in ENTRY_FIELDS:
            if field not in entry:
                problems.append(f"{where}: missing field {field!r}")
        entry_id = entry.get("id")
        if not isinstance(entry_id, str) or not entry_id.strip():
            problems.append(f"{where}.id: must be a non-empty string")
            entry_id = None
        elif entry_id in ids:
            problems.append(f"{where}.id: duplicate supersession id {entry_id!r}")
        else:
            ids.add(entry_id)

        task = entry.get("task")
        if not isinstance(task, str) or not task.strip():
            problems.append(f"{where}.task: must be a non-empty string")
        for field in ("reason", "claim", "recorded_at"):
            value = entry.get(field)
            if not isinstance(value, str) or not value.strip():
                problems.append(f"{where}.{field}: must be a non-empty string")

        source = entry.get("superseded")
        target = entry.get("superseding")
        src_path, src_sha, src_kind = _record_problem(source, "superseded", where, repo_root, problems)
        dst_path, dst_sha, dst_kind = _record_problem(target, "superseding", where, repo_root, problems)

        if src_path is not None and dst_path is not None:
            if src_path == dst_path:
                problems.append(f"{where}: an entry cannot supersede itself ({src_path})")
            edges.setdefault(src_path, set()).add(dst_path)
            pair = (src_path, src_sha or "", dst_path, dst_sha or "")
            if pair in pairs:
                problems.append(
                    f"{where}: duplicate supersession edge "
                    f"{src_path} -> {dst_path}"
                )
            pairs.add(pair)

    for cycle in _cycles(edges):
        problems.append("cyclic supersession: " + " -> ".join(cycle))
    return problems


def status_for_task(registry: dict, repo_root: Path, task: str) -> dict:
    """Return the current effective records and the superseded records."""
    entries = [
        entry
        for entry in registry.get("supersessions", [])
        if isinstance(entry, dict) and entry.get("task") == task
    ]

    superseded_index: dict[str, dict] = {}
    current_index: dict[str, dict] = {}

    for entry in entries:
        source = entry["superseded"]
        target = entry["superseding"]
        record = superseded_index.setdefault(
            source["path"],
            {
                "path": source["path"],
                "sha256": source["sha256"],
                "kind": source.get("kind"),
                "supersessions": [],
            },
        )
        record["supersessions"].append(
            {
                "id": entry.get("id"),
                "reason": entry.get("reason"),
                "claim": entry.get("claim"),
                "recorded_at": entry.get("recorded_at"),
                "superseding": {
                    "path": target["path"],
                    "sha256": target["sha256"],
                    "kind": target.get("kind"),
                },
            }
        )
        current = current_index.setdefault(
            target["path"],
            {
                "path": target["path"],
                "sha256": target["sha256"],
                "kind": target.get("kind"),
                "supersession_ids": [],
            },
        )
        if entry.get("id") not in current["supersession_ids"]:
            current["supersession_ids"].append(entry.get("id"))

    superseded = []
    for path in sorted(superseded_index):
        record = superseded_index[path]
        record["supersession_ids"] = sorted(
            {item["id"] for item in record["supersessions"]}
        )
        record["reasons"] = sorted(
            {item["reason"] for item in record["supersessions"]}
        )
        record["superseded_by"] = [
            item["superseding"] for item in record["supersessions"]
        ]
        superseded.append(record)

    current_effective = [
        current_index[path]
        for path in sorted(current_index)
        if path not in superseded_index
    ]
    for record in current_effective:
        record["supersession_ids"] = sorted(record["supersession_ids"])

    return {
        "schema": SCHEMA_STATUS,
        "task": task,
        "current_effective": current_effective,
        "superseded": superseded,
        "supersessions": entries,
    }


def _render_status(status: dict) -> str:
    lines = [f"task: {status['task']}"]
    current = status["current_effective"]
    superseded = status["superseded"]
    if not current and not superseded:
        lines.append("no supersessions recorded for this task")
        return "\n".join(lines)

    lines.append("current effective record(s):")
    if not current:
        lines.append("  (none)")
    for record in current:
        lines.append(
            f"  {record['path']} ({record.get('kind')}) "
            f"sha256={record['sha256']} "
            f"supersession_ids={','.join(record['supersession_ids'])}"
        )

    lines.append("superseded record(s):")
    if not superseded:
        lines.append("  (none)")
    for record in superseded:
        lines.append(
            f"  {record['path']} ({record.get('kind')}) "
            f"sha256={record['sha256']}"
        )
        for item in record["supersessions"]:
            target = item["superseding"]
            lines.append(f"    id: {item['id']}")
            lines.append(f"      reason: {item['reason']}")
            lines.append(f"      claim: {item['claim']}")
            lines.append(
                f"      superseded_by: {target['path']} ({target.get('kind')})"
            )
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--validate", action="store_true", help="recompute digests and check the registry")
    parser.add_argument("--status", metavar="TASK", help="print the current and superseded records for a task")
    parser.add_argument("--json", action="store_true", help="emit JSON")
    parser.add_argument("--registry", default=None, help="registry path (default: research/axis-a/supersessions.json)")
    parser.add_argument("--repo", default=None, help="repository root (default: the tool's repository)")
    args = parser.parse_args(argv)

    if not args.validate and args.status is None:
        parser.error("one of --validate or --status TASK is required")

    repo_root = Path(args.repo).resolve() if args.repo else repo_root_from_tool()
    try:
        registry = load_registry(repo_root, args.registry)
    except RegistryError as exc:
        if args.json:
            print(json.dumps({"ok": False, "error": str(exc)}, sort_keys=True))
        else:
            print(f"supersession: {exc}", file=sys.stderr)
        return 2

    problems = validate_registry(registry, repo_root)
    if problems:
        if args.json:
            print(json.dumps({"ok": False, "problems": problems}, sort_keys=True, indent=2))
        else:
            for problem in problems:
                print(f"PROBLEM {problem}", file=sys.stderr)
            print(f"refused: {len(problems)} registry problem(s)", file=sys.stderr)
        return 1

    if args.validate:
        if args.json:
            print(
                json.dumps(
                    {
                        "ok": True,
                        "registry": registry["path"],
                        "entry_count": len(registry["supersessions"]),
                        "digests_recomputed": True,
                    },
                    sort_keys=True,
                    indent=2,
                )
            )
        else:
            print(
                f"ok: {len(registry['supersessions'])} supersession(s) valid; "
                "digests recomputed"
            )
        return 0

    status = status_for_task(registry, repo_root, args.status)
    if args.json:
        print(json.dumps(status, sort_keys=True, indent=2, ensure_ascii=False))
    else:
        print(_render_status(status))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
