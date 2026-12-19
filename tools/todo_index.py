#!/usr/bin/env python3
"""tools/todo_index.py — deterministic TODO parser and generated index.

Sources:
  * active queue: ``TODO.md``
  * open backlog: ``research/todo-open/*.md``
  * finished archive: ``research/todo-archive/*.md``

Outputs:
  * ``research/todo-index.json`` — machine-readable id/status/source/receipt index
  * ``research/todo-index.md`` — human-readable table

Usage:
  python3 tools/todo_index.py            # write outputs
  python3 tools/todo_index.py --check    # verify outputs are fresh
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ACTIVE_REL = "TODO.md"
OPEN_DIR_REL = "research/todo-open"
ARCHIVE_DIR_REL = "research/todo-archive"
INDEX_JSON_REL = "research/todo-index.json"
INDEX_MD_REL = "research/todo-index.md"
SCHEMA = "tekmerion.todo-index/v1"
GENERATED_BY = "tools/todo_index.py"

ITEM_RE = re.compile(r"^- \[([ ~!xX])\]\s+(.*)$")
ID_RE = re.compile(
    r"^\*{0,2}([A-Za-z0-9]+(?:\.[A-Za-z0-9]+)+|[A-Za-z]+\d+)\b"
)
RECEIPT_RE = re.compile(r"research/(?:receipts|decisions)/[A-Za-z0-9._/-]+")
SECTION_RE = re.compile(r"^##\s+(.*)$")

STATUS_MAP = {
    " ": "todo",
    "~": "in-progress",
    "!": "blocked",
    "x": "done",
    "X": "done",
}
OPEN_STATUSES = {"todo", "in-progress", "blocked"}
TASK_GROUP_RE = re.compile(r"^(T\d+(?:\.\d+)?)\b")


def group_for(section_title: str, item_id: str | None) -> str:
    match = TASK_GROUP_RE.match(section_title.strip())
    if match:
        return match.group(1)
    if item_id:
        match = TASK_GROUP_RE.match(item_id)
        if match:
            return match.group(1)
    if section_title.strip().startswith("T11"):
        return "T11-legacy"
    return "legacy-pre-t11"


def parse_item_lines(lines: list[str], section_title: str, section_start: int) -> dict:
    first = lines[0]
    match = ITEM_RE.match(first)
    if not match:
        raise ValueError(f"not a TODO item: {first!r}")
    status_char, rest = match.groups()
    id_match = ID_RE.match(rest)
    item_id = id_match.group(1) if id_match else None
    flat = re.sub(r"\s+", " ", " ".join(lines)).strip()
    title = re.sub(r"^- \[[ ~!xX]\]\s*", "", flat)
    if item_id:
        title = re.sub(r"^\*{0,2}" + re.escape(item_id) + r"\b[.\s:-]*", "", title)
    title = re.sub(r"^\*{0,2}", "", title).strip()
    if len(title) > 180:
        title = title[:177].rstrip() + "..."
    raw = "".join(lines)
    receipts = list(dict.fromkeys(RECEIPT_RE.findall(raw)))
    return {
        "id": item_id,
        "status_char": status_char,
        "status": STATUS_MAP[status_char],
        "title": title,
        "section_title": section_title,
        "section_start": section_start,
        "raw": raw,
        "flat": flat,
        "receipts": receipts,
        "acceptance_present": bool(re.search(r"(?i)Acceptance:", raw)),
        "lines": lines,
    }


def parse_markdown(text: str, default_title: str = "") -> dict:
    """Parse markdown into preamble + sections + checkbox items."""
    lines = text.splitlines(keepends=True)
    preamble: list[str] = []
    sections: list[dict] = []
    current_section: dict | None = None
    current_item_lines: list[str] | None = None
    current_item_start = 0

    def finish_item() -> None:
        nonlocal current_item_lines
        if current_item_lines is not None and current_section is not None:
            current_section["items"].append(
                parse_item_lines(
                    current_item_lines,
                    current_section["title"],
                    current_item_start,
                )
            )
            current_item_lines = None

    for number, line in enumerate(lines, start=1):
        section_match = SECTION_RE.match(line)
        if section_match:
            finish_item()
            current_section = {
                "title": section_match.group(1).strip(),
                "intro": [],
                "items": [],
            }
            sections.append(current_section)
            continue
        if ITEM_RE.match(line):
            finish_item()
            if current_section is None:
                current_section = {"title": default_title, "intro": [], "items": []}
                sections.append(current_section)
            current_item_lines = [line]
            current_item_start = number
            continue
        if current_item_lines is not None:
            current_item_lines.append(line)
        elif current_section is not None:
            current_section["intro"].append(line)
        else:
            preamble.append(line)

    finish_item()
    return {"preamble": preamble, "sections": sections}


def parse_file(path: Path, root: Path, kind: str, group: str) -> list[dict]:
    parsed = parse_markdown(path.read_text(encoding="utf-8"), default_title=group)
    entries: list[dict] = []
    seq = 0
    for section in parsed["sections"]:
        for item in section["items"]:
            seq += 1
            item_id = item["id"]
            if not item_id:
                item_id = f"LEGACY.{group}.{seq}"
            entries.append(
                {
                    "id": item_id,
                    "original_id_present": item["id"] is not None,
                    "status_char": item["status_char"],
                    "status": item["status"],
                    "title": item["title"],
                    "section": section["title"],
                    "group": group,
                    "source": str(path.relative_to(root)),
                    "kind": kind,
                    "receipts": item["receipts"],
                    "acceptance_present": item["acceptance_present"],
                }
            )
    return entries


def collect_entries(root: Path) -> list[dict]:
    entries: list[dict] = []
    active = root / ACTIVE_REL
    if active.is_file():
        entries.extend(parse_file(active, root, "active", "TODO.md"))
    open_dir = root / OPEN_DIR_REL
    if open_dir.is_dir():
        for path in sorted(open_dir.glob("*.md")):
            entries.extend(parse_file(path, root, "open-backlog", path.stem))
    archive_dir = root / ARCHIVE_DIR_REL
    if archive_dir.is_dir():
        for path in sorted(archive_dir.glob("*.md")):
            entries.extend(parse_file(path, root, "archive", path.stem))
    entries.sort(key=lambda e: (e["id"], e["kind"], e["source"], e["section"]))
    return entries


def build_index(root: Path) -> tuple[dict, str]:
    entries = collect_entries(root)
    counts = {
        "total": len(entries),
        "open": sum(1 for e in entries if e["status"] in OPEN_STATUSES),
        "done": sum(1 for e in entries if e["status"] == "done"),
        "todo": sum(1 for e in entries if e["status"] == "todo"),
        "in_progress": sum(1 for e in entries if e["status"] == "in-progress"),
        "blocked": sum(1 for e in entries if e["status"] == "blocked"),
        "active": sum(1 for e in entries if e["kind"] == "active"),
        "open_backlog": sum(1 for e in entries if e["kind"] == "open-backlog"),
        "archive": sum(1 for e in entries if e["kind"] == "archive"),
    }
    ids = {e["id"] for e in entries}
    duplicate_ids = sorted(
        {
            e["id"]
            for e in entries
            if sum(1 for other in entries if other["id"] == e["id"]) > 1
        }
    )
    doc = {
        "schema": SCHEMA,
        "generated_by": GENERATED_BY,
        "sources": {
            "active": ACTIVE_REL,
            "open_backlog_dir": OPEN_DIR_REL,
            "archive_dir": ARCHIVE_DIR_REL,
        },
        "counts": counts,
        "duplicate_ids": duplicate_ids,
        "entries": entries,
    }
    lines = [
        "# TODO index",
        "",
        "Generated deterministically by `tools/todo_index.py`. Do not hand-edit;",
        "run `python3 tools/todo_index.py`.",
        "",
        f"- active queue: `{ACTIVE_REL}`",
        f"- open backlog: `{OPEN_DIR_REL}/`",
        f"- finished archive: `{ARCHIVE_DIR_REL}/`",
        f"- total items: {counts['total']}; open: {counts['open']}; done: {counts['done']}; "
        f"active: {counts['active']}; open backlog: {counts['open_backlog']}; archive: {counts['archive']}",
        "",
        "| id | status | kind | section | source | receipt/evidence |",
        "|---|---|---|---|---|---|",
    ]
    for e in entries:
        receipts = e["receipts"]
        if receipts:
            links = ", ".join(
                f"[{r}](../{r})" if Path(r).exists() else f"`{r}`" for r in receipts
            )
        else:
            links = ""
        section = e["section"].replace("|", "\\|")
        title = e["title"].replace("|", "\\|")
        lines.append(
            f"| `{e['id']}` | {e['status']} | {e['kind']} | {section} — {title} | "
            f"`{e['source']}` | {links} |"
        )
    lines.append("")
    markdown = "\n".join(lines)
    return doc, markdown


def render_json(doc: dict) -> bytes:
    return (json.dumps(doc, indent=2, sort_keys=True) + "\n").encode("utf-8")


def render_markdown(markdown: str) -> bytes:
    return markdown.encode("utf-8")


def check_outputs(root: Path = ROOT) -> list[str]:
    problems: list[str] = []
    doc, markdown = build_index(root)
    expected_json = render_json(doc)
    expected_md = render_markdown(markdown)
    json_path = root / INDEX_JSON_REL
    md_path = root / INDEX_MD_REL
    if not json_path.is_file() or json_path.read_bytes() != expected_json:
        problems.append(f"{INDEX_JSON_REL} is missing or stale")
    if not md_path.is_file() or md_path.read_bytes() != expected_md:
        problems.append(f"{INDEX_MD_REL} is missing or stale")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    root = args.root.resolve()
    if args.check:
        problems = check_outputs(root)
        if problems:
            for problem in problems:
                print(f"todo_index: {problem}", file=sys.stderr)
            return 1
        print("todo_index: OK")
        return 0
    doc, markdown = build_index(root)
    (root / INDEX_JSON_REL).write_bytes(render_json(doc))
    (root / INDEX_MD_REL).write_bytes(render_markdown(markdown))
    print(
        "todo_index: wrote "
        f"{INDEX_JSON_REL} ({len(render_json(doc))} B) and {INDEX_MD_REL} "
        f"({len(render_markdown(markdown))} B); "
        f"total={doc['counts']['total']} open={doc['counts']['open']} "
        f"done={doc['counts']['done']} active={doc['counts']['active']} "
        f"open_backlog={doc['counts']['open_backlog']} archive={doc['counts']['archive']}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
