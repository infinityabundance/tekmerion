#!/usr/bin/env python3
"""tools/todo_split.py — one-time migration of TODO.md into active/archive/backlog.

Active queue (TODO.md): open items in the current review-intake milestones
T11.118..T11.125.
Open backlog (research/todo-open/<group>.md): all other open items, grouped by
milestone/task prefix.
Finished archive (research/todo-archive/<group>.md): every done item, grouped by
milestone/task prefix, with an archive-record line carrying receipt/evidence link.

This tool requires the original monolithic TODO.md as input. After migration,
use tools/todo_index.py and tools/todo_lint.py for ongoing checks.
"""

from __future__ import annotations

import argparse
import re
import sys
from collections import defaultdict
from pathlib import Path

from todo_index import (
    ACTIVE_REL,
    ARCHIVE_DIR_REL,
    ITEM_RE,
    OPEN_DIR_REL,
    ROOT,
    group_for,
    parse_markdown,
)

ACTIVE_SECTION_RE = re.compile(r"^T11\.(11[89]|12[0-5])\b")
RECEIPT_RE = re.compile(r"research/(?:receipts|decisions)/[A-Za-z0-9._/-]+")
RECEIPT_ID_RE = re.compile(
    r"\b(?:T\d+(?:\.\d+){1,3}|[A-Z]{1,4}\d+(?:\.\d+)*)\b"
)


def build_receipt_map(root: Path) -> dict[str, list[str]]:
    mapping: dict[str, list[str]] = defaultdict(list)
    dirs = [root / "research" / "receipts", root / "research" / "decisions"]
    for directory in dirs:
        if not directory.is_dir():
            continue
        for path in sorted(directory.glob("*")):
            if not path.is_file():
                continue
            try:
                text = path.read_text(encoding="utf-8", errors="ignore")
            except OSError:
                continue
            rel = str(path.relative_to(root))
            for item_id in set(RECEIPT_ID_RE.findall(text)):
                if rel not in mapping[item_id]:
                    mapping[item_id].append(rel)
            for item_id in set(RECEIPT_ID_RE.findall(path.name)):
                if rel not in mapping[item_id]:
                    mapping[item_id].append(rel)
    return mapping


def clean_intro(intro: list[str]) -> list[str]:
    while intro and not intro[-1].strip():
        intro = intro[:-1]
    return intro


def write_group_file(
    path: Path,
    title: str,
    note: str,
    sections: list[dict],
    *,
    root: Path,
    archive: bool,
    receipt_map: dict[str, list[str]],
) -> None:
    out: list[str] = [f"# {title}", "", note, ""]
    for section in sections:
        out.append(f"## {section['title']}")
        out.append("")
        for line in clean_intro(section["intro"]):
            out.append(line.rstrip("\n"))
        if section["intro"]:
            out.append("")
        for item in section["items"]:
            raw = item["raw"]
            out.append(raw.rstrip("\n"))
            if archive:
                receipts = item["receipts"]
                if not receipts and item["id"]:
                    receipts = receipt_map.get(item["id"], [])
                if receipts:
                    rel = receipts[0]
                    link = f"[{rel}](../../{rel})"
                    prefix = "receipt/evidence"
                else:
                    link = "not recorded in original item (see [TODO index](../todo-index.md))"
                    prefix = "receipt/evidence"
                out.append(
                    f"  - **Archive-record:** status=done; source-section={section['title']}; "
                    f"{prefix}={link}"
                )
            out.append("")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(out).rstrip() + "\n", encoding="utf-8")


def split(root: Path) -> dict[str, int]:
    todo_path = root / ACTIVE_REL
    if not todo_path.is_file():
        raise SystemExit("todo_split: TODO.md not found")
    parsed = parse_markdown(todo_path.read_text(encoding="utf-8"), default_title="TODO")
    if not parsed["sections"]:
        raise SystemExit("todo_split: TODO.md has no sections")

    active_sections: list[dict] = []
    open_sections: dict[str, list[dict]] = defaultdict(list)
    archive_sections: dict[str, list[dict]] = defaultdict(list)

    def add_group(
        groups: dict[str, list[dict]],
        group: str,
        section_title: str,
        intro: list[str],
        item: dict,
    ) -> None:
        bucket = groups[group]
        if bucket and bucket[-1]["title"] == section_title:
            bucket[-1]["items"].append(item)
        else:
            bucket.append({"title": section_title, "intro": list(intro), "items": [item]})

    counts = {"active": 0, "open_backlog": 0, "archive": 0}
    for section in parsed["sections"]:
        is_active_section = bool(ACTIVE_SECTION_RE.match(section["title"].strip()))
        section_open_for_active: list[dict] = []
        for item in section["items"]:
            group = group_for(section["title"], item["id"])
            if item["status"] == "done":
                add_group(
                    archive_sections,
                    group,
                    section["title"],
                    section["intro"],
                    item,
                )
                counts["archive"] += 1
            elif is_active_section:
                section_open_for_active.append(item)
                counts["active"] += 1
            else:
                add_group(
                    open_sections,
                    group,
                    section["title"],
                    section["intro"],
                    item,
                )
                counts["open_backlog"] += 1
        if section_open_for_active:
            active_sections.append(
                {
                    "title": section["title"],
                    "intro": list(section["intro"]),
                    "items": section_open_for_active,
                }
            )

    archive_dir = root / ARCHIVE_DIR_REL
    archive_dir.mkdir(parents=True, exist_ok=True)
    preamble = "".join(parsed["preamble"]).strip()
    if preamble:
        (archive_dir / "00-original-preamble.md").write_text(
            "# Original TODO preamble (archived)\n\n" + preamble + "\n",
            encoding="utf-8",
        )

    receipt_map = build_receipt_map(root)
    for group, sections in sorted(archive_sections.items()):
        write_group_file(
            archive_dir / f"{group}.md",
            f"TODO archive — {group}",
            "Finished work moved from `TODO.md`; every item carries an "
            "archive-record line with its receipt/evidence link or an explicit "
            "statement that none was recorded.",
            sections,
            root=root,
            archive=True,
            receipt_map=receipt_map,
        )

    open_dir = root / OPEN_DIR_REL
    open_dir.mkdir(parents=True, exist_ok=True)
    for group, sections in sorted(open_sections.items()):
        write_group_file(
            open_dir / f"{group}.md",
            f"TODO open backlog — {group}",
            "Open work deferred from the active `TODO.md` queue; kept here so "
            "nothing is lost. Items remain open and are indexed in "
            "`research/todo-index.md`.",
            sections,
            root=root,
            archive=False,
            receipt_map=receipt_map,
        )

    header = [
        "# TODO — Tekmerion (active open work)",
        "",
        "Status: `[ ]` todo · `[~]` in progress · `[!]` blocked (done items are archived)",
        "",
        "Rule: an item is done when its acceptance criterion is met with a receipt, not when it",
        "looks finished. This file contains only active open work (T11.118–T11.125).",
        "",
        "- Full open backlog by milestone: `research/todo-open/`",
        "- Finished work archive by milestone: `research/todo-archive/`",
        "- Generated index (every id -> status, source, receipt/evidence):",
        "  `research/todo-index.md` / `research/todo-index.json`",
        "- Size lint: `python3 tools/todo_lint.py` (fails above 100 KB)",
        "",
    ]
    for section in active_sections:
        header.append(f"## {section['title']}")
        header.append("")
        intro = clean_intro(section["intro"])
        if intro:
            header.extend(line.rstrip("\n") for line in intro)
            header.append("")
        for item in section["items"]:
            header.append(item["raw"].rstrip("\n"))
            header.append("")
        header.append("---")
        header.append("")
    todo_path.write_text("\n".join(header).rstrip() + "\n", encoding="utf-8")
    counts["active_bytes"] = todo_path.stat().st_size
    counts["archive_groups"] = len(archive_sections)
    counts["open_groups"] = len(open_sections)
    return counts


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args(argv)
    counts = split(args.root.resolve())
    print(
        "todo_split: "
        + " ".join(f"{k}={v}" for k, v in sorted(counts.items()))
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
