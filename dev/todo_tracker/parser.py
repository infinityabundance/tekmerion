#!/usr/bin/env python3
"""Census and reconciliation parser for TODO.md (development-only).

Reads the document sequentially and records checkbox items, numbered
requirements (including nested lists), and actionable prose with an explicit
requirement cue.  Original identifiers are preserved; derived identifiers are
content/chapter based.  Duplicates are marked, never dropped.  Dependencies are
extracted as text and never resolved into proof edges.
"""

from __future__ import annotations

import hashlib
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional

CHECKBOX_RE = re.compile(r"^(\s*)[-*] \[([ xX~!])\]\s+(.*)$")
NUMBERED_RE = re.compile(r"^(\s*)(\d{1,3})[.)]\s+(.*)$")
HEADING_RE = re.compile(r"^(#{1,6})\s*(.*?)\s*$")
FENCE_RE = re.compile(r"^\s*(```|~~~)")
RULE_RE = re.compile(r"^\s*(?:-{3,}|\*{3,}|_{3,})\s*$")
TABLE_RE = re.compile(r"^\s*\|")
QUOTE_RE = re.compile(r"^\s*>")
BULLET_RE = re.compile(r"^(\s*)[-*]\s+(.*)$")
BOLD_ID_RE = re.compile(r"^\s*[-*] \[[^\]]*\]\s+\*\*([A-Za-z][A-Za-z0-9._-]*)")
PLAIN_ID_RE = re.compile(r"^\s*[-*] \[[^\]]*\]\s+(?:\*\*)?"
                         r"([A-Za-z][A-Za-z0-9._-]*\d[A-Za-z0-9._-]*)(?=[\s.:\u2014\u2013*]|$)")
ACCEPTANCE_RE = re.compile(r"(?i)(?:\*{1,2})?Acceptance:(?:\*{1,2})?")
ACCEPTANCE_STOP_RE = re.compile(r"\n\s*\*\*[A-Za-z][^*\n:]{0,50}:\*\*")
CUE_RE = re.compile(r"\b(must|should|add|adds|added|adding|implement|implements|implemented|"
                    r"implementing|implementation|build|builds|building|built|next)\b", re.I)
DEPENDENCY_RE = re.compile(r"\bT\d+(?:\.\d+){1,4}\b")


def normalize(text: str) -> str:
    return re.sub(r"\s+", " ", text or "").strip()


def digest12(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:12]


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def slugify(text: str, limit: int = 60) -> str:
    value = re.sub(r"[^a-z0-9]+", "-", (text or "").lower().replace("`", "")).strip("-")
    return value[:limit].strip("-") or "untitled"


def is_identifier(token: str) -> bool:
    token = (token or "").rstrip(".-_")
    if not token:
        return False
    if re.fullmatch(r"[A-Z]-[A-Z]", token) or re.fullmatch(r"T\d+(?:\.\d+)+", token):
        return True
    return bool(re.fullmatch(r"[A-Za-z][A-Za-z0-9._-]*", token) and re.search(r"\d", token))


def extract_identifier(first_line: str) -> Optional[str]:
    for regex in (BOLD_ID_RE, PLAIN_ID_RE):
        match = regex.match(first_line)
        if match:
            token = match.group(1).rstrip(".-_")
            if is_identifier(token):
                return token
    return None


def extract_acceptance(text: str) -> str:
    match = ACCEPTANCE_RE.search(text)
    if not match:
        return ""
    rest = text[match.end():]
    stop = ACCEPTANCE_STOP_RE.search(rest)
    return normalize(rest[:stop.start()] if stop else rest)


def extract_blocker(text: str) -> str:
    match = re.search(r"\*{0,2}BLOCKED[^\n]*", text)
    if match:
        start = text.rfind("\n", 0, match.start()) + 1
        end = text.find("\n", match.end())
        return normalize(text[start:end if end != -1 else len(text)])[:400]
    for sentence in re.split(r"(?<=[.!?])\s+", normalize(text)):
        if re.search(r"(?i)\bblocked\b", sentence):
            return sentence[:400]
    return ""


def requirement_digest(text: str, acceptance: str) -> str:
    return sha256_text(normalize(text) + "\n\n" + normalize(acceptance))


@dataclass
class Section:
    slug: str
    heading: str
    path: str
    level: int
    line: int


@dataclass
class Item:
    id: str
    original_id: Optional[str]
    kind: str
    section_slug: str
    section_path: str
    heading: str
    document_order: int
    line_start: int
    line_end: int
    indent: int
    checkbox: Optional[str]
    text: str
    title: str
    acceptance: str
    requirement_digest: str
    dependencies: list[str] = field(default_factory=list)
    parent_id: Optional[str] = None
    duplicate_of: Optional[str] = None
    uncertain: bool = False
    removed: bool = False


@dataclass
class ProseBlock:
    """Every non-item prose block, captured or not.

    An id is assigned to *all* prose blocks so that a review can account for
    the uncaptured ones explicitly.  A prose block outside an item is never a
    requirement by itself: it has to be classified before it can count as
    accounted for.
    """

    id: str
    section_slug: str
    section_path: str
    heading: str
    line_start: int
    line_end: int
    text: str
    digest: str
    cue: bool
    captured: bool


@dataclass
class Census:
    todo_path: str
    todo_digest: str
    line_count: int
    sections: list[Section]
    items: list[Item]
    checkbox_markers: int
    prose_blocks_total: int
    prose_captured: int
    prose_unaccounted: int
    duplicates: list[dict]
    prose_blocks: list[ProseBlock] = field(default_factory=list)

    def counts(self) -> dict:
        by_kind: dict[str, int] = {}
        by_checkbox: dict[str, int] = {}
        for item in self.items:
            by_kind[item.kind] = by_kind.get(item.kind, 0) + 1
            if item.kind == "checkbox":
                key = item.checkbox or "?"
                by_checkbox[key] = by_checkbox.get(key, 0) + 1
        return {"total": len(self.items), "by_kind": by_kind, "by_checkbox": by_checkbox,
                "checkbox_markers": self.checkbox_markers,
                "checkbox_items": by_kind.get("checkbox", 0),
                "numbered_items": by_kind.get("numbered", 0),
                "prose_items": by_kind.get("prose", 0),
                "prose_blocks_total": self.prose_blocks_total,
                "prose_captured": self.prose_captured,
                "prose_unaccounted": self.prose_unaccounted,
                "duplicates": len(self.duplicates), "sections": len(self.sections)}


@dataclass
class _Raw:
    kind: str
    lines: list[tuple[int, str]]
    section_slug: str
    section_path: str
    heading: str
    line_start: int
    line_end: int
    indent: int
    checkbox: Optional[str] = None
    parent: Optional["_Raw"] = None
    parent_id: Optional[str] = None
    base_uid: str = ""
    uid: str = ""
    original_id: Optional[str] = None


def _is_content_heading(text: str) -> bool:
    stripped = (text or "").strip()
    return bool(stripped) and not re.fullmatch(r"[=\-*#_\s]+", stripped)


def _trim_block(lines: list[tuple[int, str]]) -> list[tuple[int, str]]:
    while lines and (not lines[-1][1].strip() or RULE_RE.match(lines[-1][1])):
        lines.pop()
    while lines and not lines[0][1].strip():
        lines.pop(0)
    return lines


def _block_text(lines: list[tuple[int, str]]) -> str:
    return "\n".join(text for _, text in lines).strip("\n")


def _marker_title(line: str) -> str:
    match = CHECKBOX_RE.match(line) or NUMBERED_RE.match(line)
    return normalize(match.group(3) if match else BULLET_RE.sub(r"\2", line))


class _SectionTracker:
    def __init__(self) -> None:
        self.stack: list[Section] = []
        self.sections: list[Section] = []
        self.seen: dict[str, int] = {}

    def push(self, level: int, heading: str, line: int) -> Section:
        while self.stack and self.stack[-1].level >= level:
            self.stack.pop()
        base = slugify(heading)
        count = self.seen.get(base, 0) + 1
        self.seen[base] = count
        slug = base if count == 1 else f"{base}-{count}"
        path = " > ".join([s.heading or "untitled" for s in self.stack] + [heading or "untitled"])
        section = Section(slug, heading, path, level, line)
        self.stack.append(section)
        self.sections.append(section)
        return section

    def current(self) -> tuple[str, str, str]:
        if not self.stack:
            return "preamble", "preamble", "preamble"
        section = self.stack[-1]
        return section.slug, section.path, section.heading


def _extract_nested(block: _Raw) -> list[_Raw]:
    """Numbered requirements nested inside a checkbox or numbered block."""
    nested: list[_Raw] = []
    lines = block.lines
    in_fence = False
    index = 0
    while index < len(lines):
        line = lines[index][1]
        if FENCE_RE.match(line):
            in_fence = not in_fence
            index += 1
            continue
        if in_fence:
            index += 1
            continue
        match = NUMBERED_RE.match(line)
        if not match or len(match.group(1)) < 2:
            index += 1
            continue
        indent = len(match.group(1))
        gathered = [lines[index]]
        end = index + 1
        while end < len(lines):
            text = lines[end][1]
            if text.strip() and not FENCE_RE.match(text):
                sub = NUMBERED_RE.match(text)
                sub_indent = len(text) - len(text.lstrip(" "))
                if (sub and len(sub.group(1)) >= 2 and sub_indent <= indent) or (
                        not sub and sub_indent <= indent):
                    break
            gathered.append(lines[end])
            end += 1
        gathered = _trim_block(gathered)
        if gathered:
            nested.append(_Raw("numbered", gathered, block.section_slug, block.section_path,
                               block.heading, gathered[0][0], gathered[-1][0], indent,
                               parent=block))
        index = end
    return nested


def parse_todo(path: str | Path) -> Census:
    path = Path(path)
    text = path.read_text(encoding="utf-8")
    lines = text.splitlines()
    tracker = _SectionTracker()
    raw_blocks: list[_Raw] = []
    raw_prose: list[_Raw] = []
    in_fence = False
    current: Optional[_Raw] = None
    prose: list[tuple[int, str]] = []

    def flush_prose() -> None:
        nonlocal prose
        prose = _trim_block(prose)
        if prose:
            slug, spath, heading = tracker.current()
            raw_prose.append(_Raw("prose", prose, slug, spath, heading,
                                  prose[0][0], prose[-1][0], 0))
        prose = []

    def flush_block() -> None:
        nonlocal current
        if current is not None:
            current.lines = _trim_block(current.lines)
            if current.lines:
                current.line_end = current.lines[-1][0]
                raw_blocks.append(current)
        current = None

    for idx, line in enumerate(lines, start=1):
        if FENCE_RE.match(line):
            if current is not None:
                current.lines.append((idx, line))
            else:
                flush_prose()
            in_fence = not in_fence
            continue
        if in_fence:
            if current is not None:
                current.lines.append((idx, line))
            continue
        heading = HEADING_RE.match(line)
        if heading and _is_content_heading(heading.group(2)):
            flush_block()
            flush_prose()
            tracker.push(len(heading.group(1)), normalize(heading.group(2)), idx)
            continue
        checkbox = CHECKBOX_RE.match(line)
        if checkbox:
            flush_block()
            flush_prose()
            slug, spath, head = tracker.current()
            state = "x" if checkbox.group(2) == "X" else checkbox.group(2)
            current = _Raw("checkbox", [(idx, line)], slug, spath, head, idx, idx,
                           len(checkbox.group(1)), checkbox=state)
            continue
        numbered = NUMBERED_RE.match(line)
        if numbered:
            indent = len(numbered.group(1))
            if current is None or indent <= current.indent:
                flush_block()
                flush_prose()
                slug, spath, head = tracker.current()
                current = _Raw("numbered", [(idx, line)], slug, spath, head, idx, idx, indent)
            else:
                current.lines.append((idx, line))
            continue
        if current is not None:
            current.lines.append((idx, line))
            continue
        if not line.strip():
            flush_prose()
            continue
        if TABLE_RE.match(line) or RULE_RE.match(line) or QUOTE_RE.match(line):
            flush_prose()
            continue
        if BULLET_RE.match(line):
            flush_prose()
            prose = [(idx, line)]
            continue
        prose.append((idx, line))

    flush_block()
    flush_prose()

    nested_blocks: list[_Raw] = []
    for block in raw_blocks:
        nested_blocks.extend(_extract_nested(block))
    numbered_blocks = [b for b in raw_blocks if b.kind == "numbered"] + nested_blocks
    checkbox_blocks = [b for b in raw_blocks if b.kind == "checkbox"]

    numbered_blocks.sort(key=lambda b: (b.line_start, b.line_end))
    counters: dict[str, int] = {}
    for block in numbered_blocks:
        counters[block.section_slug] = counters.get(block.section_slug, 0) + 1
        block.base_uid = block.uid = f"sec:{block.section_slug}:{counters[block.section_slug]}"

    for block in checkbox_blocks:
        body = _block_text(block.lines)
        acceptance = extract_acceptance(body)
        original = extract_identifier(block.lines[0][1])
        block.original_id = original
        block.base_uid = original or (
            f"cb:{block.section_slug}:{digest12(normalize(body) + '|' + acceptance)}")
        block.uid = block.base_uid

    prose_blocks_total = len(raw_prose)
    # Assign an id to every prose block, whether or not it carries an explicit
    # requirement cue.  Identical text in the same section gets a stable
    # positional suffix so that no block is silently merged away.
    prose_seen: dict[str, int] = {}
    prose_bodies: dict[int, str] = {}
    prose_ids: dict[int, str] = {}
    for block in raw_prose:
        body = _block_text(block.lines)
        prose_bodies[id(block)] = body
        base = f"prose:{block.section_slug}:{digest12(normalize(body))}"
        count = prose_seen.get(base, 0) + 1
        prose_seen[base] = count
        block.uid = base if count == 1 else f"{base}#{count}"
        prose_ids[id(block)] = block.uid
    prose_captured: list[_Raw] = []
    for block in raw_prose:
        body = prose_bodies[id(block)]
        if CUE_RE.search(body):
            block.base_uid = block.uid
            prose_captured.append(block)

    all_raw = checkbox_blocks + numbered_blocks + prose_captured
    all_raw.sort(key=lambda b: (b.line_start, b.kind != "checkbox",
                                b.kind != "numbered", b.line_end))
    used: dict[str, str] = {}
    duplicate_counter: dict[str, int] = {}
    duplicates: list[dict] = []
    for raw in all_raw:
        base = raw.uid
        if base not in used:
            used[base] = base
            continue
        duplicate_counter[base] = duplicate_counter.get(base, 1) + 1
        raw.uid = f"{base}#{duplicate_counter[base]}"
        raw.original_id = raw.original_id or (base if raw.kind == "checkbox" else None)
        duplicates.append({"id": raw.uid, "duplicate_of": base, "kind": raw.kind,
                           "original_id": raw.original_id, "line": raw.line_start})

    for raw in all_raw:
        raw.parent_id = raw.parent.uid if raw.parent is not None and raw.parent.uid else None
    duplicate_map = {d["id"]: d["duplicate_of"] for d in duplicates}

    items: list[Item] = []
    for order, raw in enumerate(all_raw):
        body = _block_text(raw.lines)
        acceptance = extract_acceptance(body) if raw.kind in ("checkbox", "numbered") else ""
        items.append(Item(
            id=raw.uid, original_id=raw.original_id if raw.kind == "checkbox" else None,
            kind=raw.kind, section_slug=raw.section_slug, section_path=raw.section_path,
            heading=raw.heading, document_order=order, line_start=raw.line_start,
            line_end=raw.line_end, indent=raw.indent, checkbox=raw.checkbox, text=body,
            title=(_marker_title(raw.lines[0][1]) if raw.kind != "prose"
                   else normalize(raw.lines[0][1])),
            acceptance=acceptance, requirement_digest=requirement_digest(body, acceptance),
            dependencies=sorted(set(DEPENDENCY_RE.findall(body))), parent_id=raw.parent_id,
            duplicate_of=duplicate_map.get(raw.uid), uncertain=(raw.kind == "prose")))

    captured_ids = {id(block) for block in prose_captured}
    prose_blocks = [
        ProseBlock(
            id=prose_ids[id(block)], section_slug=block.section_slug,
            section_path=block.section_path, heading=block.heading,
            line_start=block.line_start, line_end=block.line_end,
            text=prose_bodies[id(block)], digest=digest12(prose_bodies[id(block)]),
            cue=bool(CUE_RE.search(prose_bodies[id(block)])),
            captured=id(block) in captured_ids,
        )
        for block in raw_prose
    ]

    return Census(
        todo_path=str(path), todo_digest=sha256_text(text), line_count=len(lines),
        sections=tracker.sections, items=items,
        checkbox_markers=sum(1 for line in lines if CHECKBOX_RE.match(line)),
        prose_blocks_total=prose_blocks_total, prose_captured=len(prose_captured),
        prose_unaccounted=prose_blocks_total - len(prose_captured), duplicates=duplicates,
        prose_blocks=prose_blocks)
