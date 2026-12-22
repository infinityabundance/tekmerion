#!/usr/bin/env python3
"""Default-deny helper-library trust guard for capture paths (T11.114.3).

The preloaded Mont_help library loads 118 theorem values with OCaml
``Marshal`` and therefore bypasses kernel proof replay.  It is a
development-corpus speed-up only.  Any admitted, sealed, reserve or
official-evaluator capture must use a helper library whose theorems were
elaborated by the real kernel.

This guard is called by ``tools/sealed_capture.sh`` before compiling or
running the kernel.  It detects a preloaded-image helper library/module by:

* a marker file (``TEKMERION_PRELOADED_IMAGE_MARKER``) in ``--library-dir``;
* the marker token ``TEKMERION_PRELOADED_IMAGE_MARKER_V1`` in a helper
  source/interface/object (``.ml``, ``.cmx``, ``.cmi``) or any small
  top-level text artifact; and
* ``Marshal.from_string`` in a top-level or extra-module ``.ml`` loader.

Detection is a refusal by default, with exit status 3 and an explicit
``sealed: refused:`` line.  A narrowly scoped opt-in
(``--allow-preloaded-image-dev-corpus``) permits the image only when the
task, object, statement and manifest are demonstrably under
``research/dev-corpus/`` and the task is not a benchmark or reserve id.
Every other use of the opt-in fails closed.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import sys
from pathlib import Path

MARKER_TOKEN = "TEKMERION_PRELOADED_IMAGE_MARKER_V1"
MARKER_FILE_NAME = "TEKMERION_PRELOADED_IMAGE_MARKER"
MANIFEST_SCAN_LIMIT_BYTES = 4 * 1024 * 1024


def realpath(value: str | os.PathLike[str]) -> Path:
    return Path(os.path.realpath(os.fspath(value)))


def is_within(path: str | os.PathLike[str], root: str | os.PathLike[str]) -> bool:
    try:
        realpath(path).relative_to(realpath(root))
        return True
    except ValueError:
        return False


def _marker_findings_in_file(path: Path, findings: list[str], seen: set[str]) -> None:
    try:
        size = path.stat().st_size
    except OSError:
        return
    if size > MANIFEST_SCAN_LIMIT_BYTES:
        return
    try:
        data = path.read_bytes()
    except OSError:
        return
    token = MARKER_TOKEN.encode("utf-8")
    if token in data:
        item = f"marker-token:{path}"
        if item not in seen:
            seen.add(item)
            findings.append(item)
    if path.suffix == ".ml" and b"Marshal.from_string" in data:
        item = f"marshal-from-string:{path}"
        if item not in seen:
            seen.add(item)
            findings.append(item)


def detect_preloaded(library_dir: Path, extra_modules: list[str]) -> list[str]:
    """Return explicit findings when the library carries preloaded-image markers."""
    findings: list[str] = []
    seen: set[str] = set()
    if not library_dir.is_dir():
        return findings
    try:
        entries = sorted(library_dir.iterdir())
    except OSError:
        return findings
    for entry in entries:
        if not entry.is_file():
            continue
        name = entry.name
        if (
            name == MARKER_FILE_NAME
            or "PRELOADED_IMAGE_MARKER" in name
            or name.endswith(".preloaded-image.marker")
        ):
            item = f"marker-file:{entry}"
            if item not in seen:
                seen.add(item)
                findings.append(item)
            continue
        if entry.suffix in {".ml", ".cmx", ".cmi", ".marker", ".txt"}:
            _marker_findings_in_file(entry, findings, seen)
    for module in extra_modules:
        for ext in (".ml", ".cmx", ".cmi"):
            path = library_dir / f"{module}{ext}"
            if path.is_file():
                _marker_findings_in_file(path, findings, seen)
    return findings


def _collect_task_ids(value, ids: set[str]) -> None:
    if isinstance(value, dict):
        task = value.get("task")
        if isinstance(task, str) and task:
            ids.add(task)
        for child in value.values():
            _collect_task_ids(child, ids)
    elif isinstance(value, list):
        for child in value:
            _collect_task_ids(child, ids)


def load_benchmark_reserve_ids(repo_root: Path) -> set[str] | None:
    """Benchmark and reserve task ids; None means a present list was unreadable."""
    ids: set[str] = set()
    coverage = repo_root / "research/axis-a/coverage.csv"
    if coverage.is_file():
        try:
            with coverage.open(newline="", encoding="utf-8") as handle:
                for row in csv.DictReader(handle):
                    task = (row.get("task") or "").strip()
                    if task:
                        ids.add(task)
        except (OSError, csv.Error):
            return None
    json_paths = [
        repo_root / "research/sealed/targets.json",
        repo_root / "research/sealed/harness-manifest.json",
        repo_root / "research/sealed/population2/harness-manifest.json",
        repo_root / "research/sealed/population3/harness-manifest.json",
        repo_root / "research/sealed/reserve-populations.json",
        repo_root / "research/sealed/reserve-populations-v2.json",
        repo_root / "research/sealed/reserve-populations-v3.json",
    ]
    for path in json_paths:
        if not path.is_file():
            continue
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return None
        _collect_task_ids(data, ids)
    return ids


def validate_dev_scope(args: argparse.Namespace, repo_root: Path) -> str | None:
    dev_root = repo_root / "research/dev-corpus"
    if not is_within(args.object, dev_root):
        return f"object-outside-dev-corpus:{realpath(args.object)}"
    if not is_within(args.statement, dev_root):
        return f"statement-outside-dev-corpus:{realpath(args.statement)}"
    if not args.manifest:
        return "dev-corpus-manifest-missing"
    manifest = Path(args.manifest)
    if not is_within(manifest, dev_root):
        return f"manifest-outside-dev-corpus:{realpath(manifest)}"
    if not manifest.is_file():
        return f"dev-corpus-manifest-unreadable:{manifest}"
    blocked = load_benchmark_reserve_ids(repo_root)
    if blocked is None:
        return "benchmark-reserve-ids-unverifiable"
    if args.task in blocked:
        return f"task-is-benchmark-or-reserve-id:{args.task}"
    try:
        data = json.loads(manifest.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return f"dev-corpus-manifest-unreadable:{manifest}"
    tasks = data.get("tasks") if isinstance(data, dict) else None
    if not isinstance(tasks, list):
        return f"dev-corpus-manifest-has-no-tasks:{manifest}"
    entry = next(
        (
            item
            for item in tasks
            if isinstance(item, dict) and item.get("task") == args.task
        ),
        None,
    )
    if entry is None:
        return f"task-not-in-dev-corpus-manifest:{args.task}"
    base = manifest.parent
    for field, supplied in (
        ("object_path", args.object),
        ("statement_path", args.statement),
    ):
        value = entry.get(field)
        if field == "statement_path" and not value:
            value = entry.get("query")
        if not isinstance(value, str) or not value:
            return f"dev-manifest-entry-missing-{field}:{args.task}"
        resolved = Path(value) if Path(value).is_absolute() else base / value
        if not is_within(resolved, dev_root):
            return f"manifest-{field}-outside-dev-corpus:{realpath(resolved)}"
        if realpath(resolved) != realpath(supplied):
            return f"{field}-does-not-match-dev-manifest:{args.task}"
    return None


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--task", required=True)
    parser.add_argument("--arch", required=True)
    parser.add_argument("--library-dir", required=True)
    parser.add_argument("--object", required=True)
    parser.add_argument("--statement", required=True)
    parser.add_argument("--manifest", default="")
    parser.add_argument("--extra-module", action="append", default=[])
    parser.add_argument("--allow-preloaded-image-dev-corpus", action="store_true")
    parser.add_argument(
        "--repo-root",
        default=str(Path(__file__).resolve().parent.parent),
        help=argparse.SUPPRESS,
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    repo_root = Path(args.repo_root)
    library_dir = Path(args.library_dir)
    findings = detect_preloaded(library_dir, list(args.extra_module))
    if not findings:
        print(
            f"library_trust_guard: task={args.task} verdict=allow "
            f"reason=no-preloaded-image-marker library={realpath(library_dir)}"
        )
        return 0

    if not args.allow_preloaded_image_dev_corpus:
        print(
            f"library_trust_guard: task={args.task} verdict=refuse "
            f"reason=preloaded-image-forbidden library={realpath(library_dir)}",
            file=sys.stderr,
        )
        for finding in findings:
            print(f"library_trust_guard: preloaded-evidence={finding}", file=sys.stderr)
        print(
            "sealed: refused: preloaded-image helper library/module detected; "
            "marshaled theorem values bypass kernel replay and are forbidden for "
            "sealed/admitted/official-evaluator/reserve captures. Use a "
            "kernel-replayed helper library; --allow-preloaded-image-dev-corpus "
            "is development-corpus only.",
            file=sys.stderr,
        )
        return 3

    reason = validate_dev_scope(args, repo_root)
    if reason is not None:
        print(
            f"library_trust_guard: task={args.task} verdict=refuse "
            f"reason=dev-opt-in-rejected detail={reason} "
            f"library={realpath(library_dir)}",
            file=sys.stderr,
        )
        print(
            f"sealed: refused: --allow-preloaded-image-dev-corpus rejected "
            f"({reason}); the opt-in requires task/object/statement/manifest "
            "under research/dev-corpus/ and not a benchmark or reserve id.",
            file=sys.stderr,
        )
        return 3

    print(
        f"library_trust_guard: task={args.task} verdict=allow "
        f"reason=preloaded-image-dev-corpus-opt-in library={realpath(library_dir)} "
        f"object={realpath(args.object)} statement={realpath(args.statement)} "
        f"manifest={realpath(args.manifest)}"
    )
    for finding in findings:
        print(f"library_trust_guard: preloaded-evidence={finding}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
