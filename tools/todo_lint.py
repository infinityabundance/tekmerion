#!/usr/bin/env python3
"""tools/todo_lint.py — enforce TODO split, index freshness and size limit.

Checks:
  * TODO.md byte size <= --max-bytes (default 100000).
  * TODO.md contains only open statuses (`[ ]`, `[~]`, `[!]`), never `[x]`.
  * research/todo-index.json and .md are byte-fresh (tools/todo_index.py --check).
  * every item in research/todo-archive/*.md carries an Archive-record line with
    a receipt/evidence link or an explicit "not recorded" statement.
  * every archive/open/active item has an id in the generated index.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

from todo_index import (
    ACTIVE_REL,
    ARCHIVE_DIR_REL,
    INDEX_JSON_REL,
    INDEX_MD_REL,
    ITEM_RE,
    OPEN_DIR_REL,
    ROOT,
    build_index,
    check_outputs,
    parse_markdown,
)

DEFAULT_MAX_BYTES = 100_000


def check(root: Path, max_bytes: int = DEFAULT_MAX_BYTES) -> list[str]:
    problems: list[str] = []
    todo = root / ACTIVE_REL
    if not todo.is_file():
        return ["TODO.md is missing"]
    data = todo.read_bytes()
    if len(data) > max_bytes:
        problems.append(
            f"TODO.md is {len(data)} bytes, above the {max_bytes}-byte limit"
        )
    text = data.decode("utf-8", errors="replace")
    parsed = parse_markdown(text)
    done = [
        item
        for section in parsed["sections"]
        for item in section["items"]
        if item["status"] == "done"
    ]
    if done:
        problems.append(f"TODO.md contains {len(done)} done item(s); move them to archive")

    problems.extend(check_outputs(root))

    archive_dir = root / ARCHIVE_DIR_REL
    if not archive_dir.is_dir():
        problems.append(f"{ARCHIVE_DIR_REL} is missing")
    else:
        for path in sorted(archive_dir.glob("*.md")):
            if path.name == "00-original-preamble.md":
                continue
            archive = parse_markdown(path.read_text(encoding="utf-8"))
            for section in archive["sections"]:
                for item in section["items"]:
                    if item["status"] != "done":
                        problems.append(
                            f"{path.relative_to(root)} contains non-done item in archive"
                        )
                    raw = item["raw"]
                    if not re.search(r"(?i)Archive-record:\*{0,2}\s*status=done", raw):
                        problems.append(
                            f"{path.relative_to(root)} item missing Archive-record line"
                        )
                    if not re.search(r"(?i)receipt/evidence=", raw):
                        problems.append(
                            f"{path.relative_to(root)} item missing receipt/evidence field"
                        )

    doc, _ = build_index(root)
    known_sources = set()
    for path in [root / ACTIVE_REL]:
        if path.is_file():
            known_sources.add(str(path.relative_to(root)))
    for directory in [root / OPEN_DIR_REL, root / ARCHIVE_DIR_REL]:
        if directory.is_dir():
            for path in directory.glob("*.md"):
                if path.name == "00-original-preamble.md":
                    continue
                known_sources.add(str(path.relative_to(root)))
    indexed_sources = {e["source"] for e in doc["entries"]}
    missing_sources = sorted(known_sources - indexed_sources)
    if missing_sources:
        problems.append(
            "source files absent from index (no items?): " + ", ".join(missing_sources[:10])
        )
    if doc["counts"]["total"] == 0:
        problems.append("index has zero items")
    if not (root / INDEX_JSON_REL).is_file():
        problems.append(f"{INDEX_JSON_REL} is missing")
    if not (root / INDEX_MD_REL).is_file():
        problems.append(f"{INDEX_MD_REL} is missing")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--max-bytes", type=int, default=DEFAULT_MAX_BYTES)
    args = parser.parse_args(argv)
    root = args.root.resolve()
    problems = check(root, args.max_bytes)
    if problems:
        for problem in problems:
            print(f"todo_lint: FAIL: {problem}", file=sys.stderr)
        return 1
    size = (root / ACTIVE_REL).stat().st_size
    print(
        f"todo_lint: OK TODO.md={size} bytes limit={args.max_bytes} "
        f"index={INDEX_JSON_REL} archive={ARCHIVE_DIR_REL} open={OPEN_DIR_REL}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
