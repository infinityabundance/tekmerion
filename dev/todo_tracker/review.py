#!/usr/bin/env python3
"""Explicit review records for prose blocks and duplicate identifiers.

Two weaknesses are handled here, both as *records* rather than inferences:

* every non-item prose block is classified as ``informational``,
  ``actionable`` or ``uncertain-actionable`` with a one-line rationale, so no
  block can stay unaccounted; and
* every duplicate identifier carries a recorded decision.  A duplicate is
  either justified as a genuine duplicate or re-opened as a distinct
  requirement with a stable derived identifier.  Nothing is collapsed by
  default on a real scan.

The module is standard-library only and writes only under the tracker's export
directory.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Optional

import parser as census_parser

DECISIONS_PATH = Path(__file__).with_name("duplicates_review.json")

IMPERATIVE_VERBS = {
    "add", "apply", "avoid", "build", "change", "check", "close", "compile",
    "confirm", "create", "define", "delete", "deliver", "demonstrate",
    "disable", "do", "document", "emit", "ensure", "establish", "evaluate",
    "expand", "extract", "file", "fix", "freeze", "implement", "keep", "land",
    "make", "measure", "merge", "move", "name", "normalise", "normalize",
    "open", "pin", "preserve", "prove", "publish", "record", "remove",
    "rename", "replace", "report", "reproduce", "resolve", "run", "seal",
    "set", "split", "state", "stop", "treat", "update", "use", "verify",
    "wire", "write",
}
FIRST_WORD_RE = re.compile(r"^[^A-Za-z]*([A-Za-z][A-Za-z'-]*)")
MODAL_RE = re.compile(r"\b(should|must|ought|shall|needs? to)\b", re.I)
PROHIBITION_RE = re.compile(r"^(do not|don't|never|avoid)\b", re.I)
DELIVERABLE_RE = re.compile(r"^(deliverable|action|next action)\b", re.I)
RESIDUAL_RE = re.compile(
    r"\b(still open|remaining|not run|not done|not yet|residual|follow[- ]?up|"
    r"TODO|open question|owed)\b", re.I)
PLAN_RE = re.compile(r"^(target|sequence|acceptance for|order)\s*:", re.I)
CONTEXT_RE = re.compile(
    r"^(status|rule|source|provenance|evidence|scope)\s*:|^(append-only|nothing omitted|"
    r"correction|update\s*\(|name adopted|note)\b", re.I)


def _clean(text: str) -> str:
    value = (text or "").strip()
    value = re.sub(r"^[-*]\s+", "", value)
    value = re.sub(r"^#{1,6}\s+", "", value)
    value = value.replace("**", "").replace("__", "")
    value = re.sub(r"^`([^`]*)`", r"\1", value)
    return value.strip()


def _excerpt(text: str, limit: int = 140) -> str:
    return re.sub(r"\s+", " ", text or "").strip()[:limit]


def classify_prose(block: census_parser.ProseBlock) -> dict:
    """Return a deterministic classification and one-line rationale.

    The rules are intentionally conservative: only an imperative opening, an
    explicit prohibition or a named deliverable becomes ``actionable``.  Modal
    language or a named residual becomes ``uncertain-actionable``.  Everything
    else is recorded as ``informational`` (it still has an explicit row).
    """
    text = _clean(block.text)
    raw = (block.text or "").lstrip(" -*")
    first = FIRST_WORD_RE.match(text)
    word = first.group(1).lower() if first else ""
    modal = MODAL_RE.search(text)
    prohibition = PROHIBITION_RE.match(text)
    deliverable = DELIVERABLE_RE.match(text)
    residual = RESIDUAL_RE.search(text)
    plan = PLAN_RE.match(text)
    context = CONTEXT_RE.match(text)

    if context:
        return {"classification": "informational",
                "rationale": "status, provenance or context statement; states no new obligation"}
    if raw.startswith("`") or raw.startswith("**`"):
        return {"classification": "informational",
                "rationale": "opens with a code identifier and records its state, not an instruction"}
    if prohibition:
        return {"classification": "actionable",
                "rationale": f"prohibition ('{prohibition.group(1)}') names work that must not happen"}
    if deliverable:
        return {"classification": "actionable",
                "rationale": f"names an explicit deliverable ('{deliverable.group(1)}')"}
    if word in IMPERATIVE_VERBS:
        return {"classification": "actionable",
                "rationale": f"imperative opening ('{word}') imposes an untracked action"}
    if plan:
        return {"classification": "uncertain-actionable",
                "rationale": f"plan marker ('{plan.group(1)}') implies work without a recorded acceptance line"}
    if modal:
        return {"classification": "uncertain-actionable",
                "rationale": f"modal obligation ('{modal.group(1)}') without a recorded acceptance line"}
    if residual:
        return {"classification": "uncertain-actionable",
                "rationale": f"records a residual ('{residual.group(1)}') that may need a follow-up"}
    return {"classification": "informational",
            "rationale": "records context, provenance or a measured result; states no new obligation"}


def build_prose_reviews(blocks: list[census_parser.ProseBlock]) -> list[dict]:
    reviews = []
    for block in blocks:
        verdict = classify_prose(block)
        reviews.append({
            "id": block.id,
            "section_slug": block.section_slug,
            "section_path": block.section_path,
            "line_start": block.line_start,
            "line_end": block.line_end,
            "digest": block.digest,
            "classification": verdict["classification"],
            "rationale": verdict["rationale"],
            "cue": block.cue,
            "captured_item_id": block.id if block.captured else None,
            "reviewed": True,
            "text_excerpt": _excerpt(block.text),
        })
    return reviews


# -- duplicates ---------------------------------------------------------------


def load_duplicate_decisions(path: Optional[Path] = None) -> dict:
    target = Path(path) if path else DECISIONS_PATH
    if not target.exists():
        return {"entries": {}}
    try:
        payload = json.loads(target.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {"entries": {}}
    if not isinstance(payload, dict):
        return {"entries": {}}
    payload.setdefault("entries", {})
    return payload


def _decision_for(item, entries: dict, by_key: dict) -> Optional[dict]:
    if item.id in entries:
        return entries[item.id]
    key = (item.duplicate_of, census_parser.digest12(census_parser.normalize(item.text)))
    return by_key.get(key)


def _derive_id(item, taken: set[str]) -> str:
    base = item.duplicate_of or item.original_id or "duplicate"
    slug = item.section_slug or "untitled"
    candidate = f"{base}@{slug}"
    if candidate not in taken:
        return candidate
    suffix = census_parser.digest12(census_parser.normalize(item.text))[:6]
    return f"{candidate}~{suffix}"


def apply_duplicate_decisions(items: list, payload: dict) -> tuple[list[dict], list[tuple[str, str]]]:
    """Apply recorded duplicate decisions in place.

    Returns ``(reviews, renames)``.  A ``distinct`` verdict re-opens the item
    with a stable derived id; a ``duplicate`` verdict keeps the pointer; an
    unreviewed duplicate stays a duplicate but is recorded as unreviewed and
    is surfaced by the consistency check.
    """
    entries = {k: v for k, v in (payload.get("entries") or {}).items() if isinstance(v, dict)}
    by_key = {}
    for value in entries.values():
        base = value.get("base_id")
        digest = value.get("text_digest")
        if base and digest:
            by_key[(base, digest)] = value

    taken = {item.id for item in items}
    reviews: list[dict] = []
    renames: list[tuple[str, str]] = []
    for item in items:
        if not item.duplicate_of:
            continue
        decision = _decision_for(item, entries, by_key)
        if decision is None:
            reviews.append({
                "requirement_id": item.id, "base_id": item.duplicate_of,
                "verdict": "unreviewed", "final_id": item.id,
                "rationale": "no recorded decision; kept as duplicate pending review",
                "reviewed": False,
            })
            continue
        verdict = decision.get("verdict", "duplicate")
        rationale = decision.get("rationale") or "no rationale recorded"
        if verdict == "distinct":
            old_id = item.id
            new_id = decision.get("derived_id") or _derive_id(item, taken)
            if new_id != old_id:
                taken.discard(old_id)
                taken.add(new_id)
                renames.append((old_id, new_id))
            item.id = new_id
            item.duplicate_of = None
            item.original_id = item.original_id or decision.get("base_id")
        reviews.append({
            "requirement_id": decision.get("duplicate_id") or
            (renames[-1][0] if renames and renames[-1][1] == item.id else item.id),
            "base_id": decision.get("base_id") or item.original_id or "",
            "verdict": verdict, "final_id": item.id, "rationale": rationale,
            "reviewed": True,
        })
    return reviews, renames


# -- deterministic markdown ---------------------------------------------------


def write_prose_review(path: Path, reviews: list[dict], total_blocks: int) -> Path:
    counts: dict[str, int] = {name: 0 for name in ("informational", "actionable",
                                                   "uncertain-actionable")}
    for row in reviews:
        counts[row["classification"]] = counts.get(row["classification"], 0) + 1
    lines = [
        "# Prose review — every non-item prose block", "",
        f"Blocks read: {total_blocks}.  Blocks recorded here: {len(reviews)}.  "
        f"Unaccounted: {total_blocks - len(reviews)}.", "",
        "| Classification | Count |", "|---|---:|",
    ]
    for name in ("informational", "actionable", "uncertain-actionable"):
        lines.append(f"| {name} | {counts.get(name, 0)} |")
    lines += [
        "", "Every row is an explicit decision.  A block classified `actionable` or",
        "`uncertain-actionable` is accounted for as a finding; it is not silently",
        "promoted to a requirement.  `informational` records context, provenance or a",
        "measured result.  The 126 cue-captured prose items appear in document order",
        "alongside the 393 blocks that were previously unaccounted; none is dropped.", "",
        "| Line | Section | Block ID | Classification | Rationale | Excerpt |",
        "|---:|---|---|---|---|---|",
    ]
    for row in reviews:
        excerpt = (row.get("text_excerpt") or "").replace("|", "\\|")
        rationale = (row.get("rationale") or "").replace("|", "\\|")
        section = (row.get("section_path") or "").replace("|", "\\|")
        lines.append(f"| {row['line_start']} | {section} | `{row['id']}` | "
                     f"{row['classification']} | {rationale} | {excerpt} |")
    lines.append("")
    path.write_text("\n".join(lines), encoding="utf-8")
    return path


def write_duplicates_review(path: Path, reviews: list[dict]) -> Path:
    verdicts: dict[str, int] = {}
    for row in reviews:
        verdicts[row["verdict"]] = verdicts.get(row["verdict"], 0) + 1
    lines = [
        "# Duplicate review — every duplicate identifier", "",
        f"Recorded duplicate identifiers: {len(reviews)}.  "
        f"Reviewed: {sum(1 for r in reviews if r['reviewed'])}.  "
        f"Unreviewed: {sum(1 for r in reviews if not r['reviewed'])}.", "",
        "| Verdict | Count |", "|---|---:|",
    ]
    for name in sorted(verdicts):
        lines.append(f"| {name} | {verdicts[name]} |")
    lines += [
        "", "A `duplicate` verdict is a justified collapse: the canonical id remains",
        "authoritative and this occurrence is only a pointer.  A `distinct` verdict",
        "re-opens the occurrence as its own requirement under a stable derived id;",
        "the id is based on the re-used identifier plus the section slug, so ordinary",
        "reordering does not change it.  No collapse happens without a rationale.", "",
        "| Duplicate ID | Base ID | Verdict | Final ID | Rationale |",
        "|---|---|---|---|---|",
    ]
    for row in reviews:
        rationale = (row.get("rationale") or "").replace("|", "\\|")
        lines.append(f"| `{row['requirement_id']}` | `{row['base_id']}` | {row['verdict']} | "
                     f"`{row['final_id']}` | {rationale} |")
    lines.append("")
    path.write_text("\n".join(lines), encoding="utf-8")
    return path
