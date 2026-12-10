#!/usr/bin/env python3
"""Standalone exhaustive TODO tracker (development-only).

Observes TODO.md and the repository's receipts.  It never changes production
code, never writes outside its own state/exports, and never declares a kernel or
mathematical verdict.  Deleting this directory leaves Tekmerion's build and API
unchanged.
"""

from __future__ import annotations

import argparse
import json
import re
import sqlite3
import subprocess
import sys
from pathlib import Path
from typing import Optional

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import parser as census_parser  # noqa: E402
import storage  # noqa: E402

SCHEMA_VERSION = 1
DEFAULT_REPO = HERE.parents[1]
TOKEN_RE = re.compile(r"[A-Za-z][A-Za-z0-9._-]*")
EVIDENCE_CUE_RE = re.compile(
    r"(?i)\b(todo|requirements?|items?|tasks?|acceptance|done|complet\w*|closed|"
    r"resolv\w*|verif\w*|outstanding|blocked|partial|superseded|regressed|status)\b"
)
CLOSED = set(storage.COMPLETED_STATUSES) | {"duplicate", "superseded", "standing"}
NEXT = {
    "open": "begin requirement",
    "in_progress": "resume in-progress requirement",
    "partial": "complete the remaining work",
    "blocked": "clear the recorded blocker",
    "stale": "re-audit after the text change",
    "regressed": "re-verify after the regression",
    "duplicate": "reconcile with the canonical item",
    "superseded": "no action; superseded",
    "standing": "standing obligation; observe only",
    "completed_with_evidence": "",
    "historically_complete_unverified": "supply an explicit item-ID receipt or commit pointer",
    "unaudited": "audit requirement",
}
AUDIT_DISPOSITIONS = ("open", "in_progress", "partial", "blocked",
                      "completed_with_evidence", "historically_complete_unverified",
                      "stale", "regressed", "superseded", "standing")


# -- deterministic helpers ---------------------------------------------------


def dump_json(value) -> str:
    return json.dumps(value, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def git_revision(repo: Path) -> str:
    try:
        proc = subprocess.run(
            ["git", "-C", str(repo), "rev-parse", "HEAD"],
            capture_output=True, text=True, timeout=20,
        )
        if proc.returncode == 0 and proc.stdout.strip():
            return proc.stdout.strip()
    except (OSError, subprocess.SubprocessError):
        pass
    return "local"


def _rel(repo: Path, path: Path) -> str:
    try:
        return str(path.relative_to(repo))
    except ValueError:
        return str(path)


def _prose(conn) -> dict:
    return {
        "blocks_total": int(storage.get_meta(conn, "prose_blocks_total", "0") or 0),
        "captured": int(storage.get_meta(conn, "prose_captured", "0") or 0),
        "unaccounted": int(storage.get_meta(conn, "prose_unaccounted", "0") or 0),
    }


# -- evidence pointers (administrative only) --------------------------------


def build_evidence_index(repo: Path, candidate_ids: set[str]) -> dict[str, list[str]]:
    """Find explicit item-ID references in receipts and commit subjects.

    A pointer is not a validity judgement and never certifies a result.
    """
    index: dict[str, set[str]] = {cid: set() for cid in candidate_ids}
    receipts = repo / "research" / "receipts"
    if receipts.is_dir():
        for path in sorted(p for p in receipts.rglob("*") if p.is_file()):
            rel = _rel(repo, path)
            try:
                with path.open("r", encoding="utf-8", errors="ignore") as handle:
                    in_fence = False
                    for lineno, line in enumerate(handle, start=1):
                        stripped = line.lstrip()
                        if stripped.startswith("```") or stripped.startswith("~~~"):
                            in_fence = not in_fence
                            continue
                        if in_fence or stripped.startswith("|"):
                            continue
                        if not EVIDENCE_CUE_RE.search(line):
                            continue
                        for token in TOKEN_RE.findall(line):
                            token = token.rstrip(".-_")
                            if token in index:
                                index[token].add(f"{rel}:{lineno}")
            except OSError:
                continue
    try:
        proc = subprocess.run(
            ["git", "-C", str(repo), "log", "--all", "--format=%h%x09%s"],
            capture_output=True, text=True, timeout=60,
        )
        if proc.returncode == 0:
            for line in proc.stdout.splitlines():
                sha, _, subject = line.partition("\t")
                for token in TOKEN_RE.findall(subject):
                    token = token.rstrip(".-_")
                    if token in index:
                        index[token].add(f"commit:{sha}:{subject}")
    except (OSError, subprocess.SubprocessError):
        pass
    return {key: sorted(values)[:5] for key, values in index.items() if values}


# -- status derivation -------------------------------------------------------


def derive_initial(item: census_parser.Item, evidence: dict[str, list[str]]) -> dict:
    if item.duplicate_of:
        return {"status": "duplicate", "disposition": "duplicate", "evidence": [],
                "blocker": "", "next_action": NEXT["duplicate"]}
    if item.kind != "checkbox":
        return {"status": "unaudited", "disposition": "unaudited", "evidence": [],
                "blocker": "", "next_action": NEXT["unaudited"]}
    if item.checkbox == "x":
        pointers = evidence.get(item.original_id or "", [])
        status = "completed_with_evidence" if pointers else "historically_complete_unverified"
        return {"status": status, "disposition": status, "evidence": pointers,
                "blocker": "", "next_action": NEXT[status]}
    status = {"~": "in_progress", "!": "blocked"}.get(item.checkbox or " ", "open")
    return {
        "status": status,
        "disposition": status,
        "evidence": [],
        "blocker": (census_parser.extract_blocker(item.text) or "blocked by TODO.md state")
        if status == "blocked" else "",
        "next_action": NEXT[status],
    }


def _row_for(item: census_parser.Item, derived: dict, revision: str,
             old: Optional[dict]) -> dict:
    old = old or {}
    locked = bool(old.get("status_locked"))
    status = old.get("status", derived["status"])
    evidence = old.get("evidence", derived["evidence"])
    blocker = old.get("blocker", derived["blocker"])
    next_action = old.get("next_action", derived["next_action"])
    disposition = old.get("disposition", derived["disposition"])
    audited = bool(old.get("audited", False))
    audit_note = old.get("audit_note", "")
    audited_at = old.get("audited_at_revision") if audited else None
    if old:
        digest_changed = old.get("requirement_digest") != item.requirement_digest
        checkbox_changed = old.get("checkbox") != item.checkbox
        if digest_changed or checkbox_changed:
            # A changed requirement invalidates the previous audit.  Reading
            # (or re-reading) a checkbox is never an audit.
            audited = False
            audit_note = ""
            audited_at = None
            locked = False
        reset = (old.get("removed") or checkbox_changed) and not locked
        if reset:
            status, evidence, blocker = derived["status"], derived["evidence"], derived["blocker"]
        if item.kind == "checkbox" and not audited and not locked:
            disposition = derived["disposition"]
        if digest_changed and old.get("status") in storage.COMPLETED_STATUSES and not locked:
            status = "stale"
        if not audited:
            if (old.get("status") == "duplicate"
                    and item.duplicate_of != old.get("duplicate_of") and not locked):
                status, evidence, blocker = derived["status"], derived["evidence"], derived["blocker"]
            if (old.get("status") == "historically_complete_unverified"
                    and derived["status"] == "completed_with_evidence" and not locked):
                status, evidence = derived["status"], derived["evidence"]
            if (old.get("status") == "completed_with_evidence"
                    and derived["status"] == "historically_complete_unverified" and not locked):
                status, evidence = derived["status"], []
        if status == "completed_with_evidence" and not evidence:
            evidence = derived["evidence"]
        if status == "blocked" and not blocker:
            blocker = derived["blocker"]
        if not next_action:
            next_action = NEXT.get(status, "")
    return {
        "id": item.id, "original_id": item.original_id, "kind": item.kind,
        "section_slug": item.section_slug, "section_path": item.section_path,
        "heading": item.heading, "document_order": item.document_order,
        "line_start": item.line_start, "line_end": item.line_end, "indent": item.indent,
        "checkbox": item.checkbox, "text": item.text, "title": item.title,
        "acceptance": item.acceptance, "requirement_digest": item.requirement_digest,
        "status": status, "disposition": disposition, "dependencies": item.dependencies,
        "parent_id": item.parent_id, "duplicate_of": item.duplicate_of,
        "uncertain": item.uncertain, "removed": False if old.get("removed") else item.removed,
        "evidence": evidence, "blocker": blocker, "next_action": next_action,
        "status_locked": locked, "audited": audited, "audit_note": audit_note,
        "audit_revision": old.get("audit_revision"),
        "audited_at_revision": audited_at,
        "created_revision": old.get("created_revision", revision),
        "updated_revision": revision,
    }


# -- synchronisation ---------------------------------------------------------


def sync_census(conn, census: census_parser.Census, revision: str,
                evidence_index: dict[str, list[str]]) -> dict:
    result = {key: [] for key in (
        "added", "removed", "revived", "text_changed", "acceptance_changed",
        "checkbox_changed", "reordered", "split", "merge",
    )}
    result.update({"duplicates": list(census.duplicates), "unchanged": 0})
    existing_items = storage.list_requirements(conn, include_removed=True)
    existing = {i["id"]: i for i in existing_items}
    seen: set[str] = set()
    with conn:
        for order, section in enumerate(census.sections):
            storage.save_section(conn, section, order)
        for item in census.items:
            seen.add(item.id)
            derived = derive_initial(item, evidence_index)
            old = existing.get(item.id)
            if old is None:
                result["added"].append(item.id)
                storage.history_add(conn, item.id, revision, "added", {"id": item.id})
            else:
                if old.get("removed"):
                    result["revived"].append(item.id)
                    storage.history_add(conn, item.id, revision, "revived", {"id": item.id})
                changed = old.get("requirement_digest") != item.requirement_digest
                if changed:
                    kind = ("acceptance_changed"
                            if old.get("acceptance") != item.acceptance else "text_changed")
                    result[kind].append(item.id)
                    storage.history_add(conn, item.id, revision, kind,
                                        {"id": item.id, "text": item.text,
                                         "acceptance": item.acceptance})
                if old.get("checkbox") != item.checkbox:
                    result["checkbox_changed"].append(item.id)
                    storage.history_add(conn, item.id, revision, "checkbox_changed",
                                        {"id": item.id, "checkbox": item.checkbox})
                if old.get("document_order") != item.document_order:
                    result["reordered"].append(item.id)
                if not changed and old.get("checkbox") == item.checkbox and not old.get("removed"):
                    result["unchanged"] += 1
            storage.upsert_requirement(conn, _row_for(item, derived, revision, old))
        current_ids = {item.id for item in census.items}
        for old in existing_items:
            if old["id"] not in current_ids and not old.get("removed"):
                storage.mark_removed(conn, old["id"], revision)
                storage.history_add(conn, old["id"], revision, "removed", {"id": old["id"]})
                result["removed"].append(old["id"])
        added_rows = [storage.get_requirement(conn, rid) for rid in result["added"]]
        for old in (existing[rid] for rid in result["removed"] if rid in existing):
            old_norm = census_parser.normalize(old.get("text", ""))
            if len(old_norm) < 40:
                continue
            for new in added_rows:
                if not new:
                    continue
                new_norm = census_parser.normalize(new.get("text", ""))
                if old_norm[:120] and old_norm[:120] in new_norm:
                    result["merge"].append({"from": old["id"], "to": new["id"]})
                elif new_norm[:120] and new_norm[:120] in old_norm:
                    result["split"].append({"from": old["id"], "to": new["id"]})
        for key, value in (
            ("revision", revision), ("todo_digest", census.todo_digest),
            ("todo_path", census.todo_path),
            ("prose_blocks_total", census.prose_blocks_total),
            ("prose_captured", census.prose_captured),
            ("prose_unaccounted", census.prose_unaccounted),
        ):
            storage.set_meta(conn, key, str(value))
    return result


# -- cursors -----------------------------------------------------------------


def compute_cursors(conn) -> dict:
    items = [i for i in storage.list_requirements(conn, include_removed=False) if not i["removed"]]
    by_id = {i["id"]: i for i in items}
    manual = {d["requirement_id"]: d for d in storage.defer_list(conn)}
    deferrals: list[dict] = []
    execution = None
    for item in items:
        if item["status"] == "blocked":
            deferrals.append({"id": item["id"], "reason": "blocked",
                              "detail": item.get("blocker") or "recorded blocker"})
            continue
        if item["status"] not in storage.EXECUTABLE_STATUSES:
            continue
        if item["id"] in manual:
            deferrals.append({"id": item["id"], "reason": "manual",
                              "detail": manual[item["id"]]["reason"]})
            continue
        unmet = [f"{dep}={by_id[dep]['status']}" for dep in item.get("dependencies", [])
                 if dep in by_id and by_id[dep]["status"] not in CLOSED]
        if unmet:
            deferrals.append({"id": item["id"], "reason": "dependency",
                              "detail": ", ".join(unmet)})
            continue
        execution = item
        break
    reported = {d["id"] for d in deferrals}
    for requirement_id, deferral in manual.items():
        if requirement_id not in reported:
            deferrals.append({"id": requirement_id, "reason": "manual",
                              "detail": deferral["reason"]})
    return {
        "audit_cursor": next((i for i in items if not i.get("audited")), None),
        "execution_cursor": execution,
        "earliest_outstanding": next(
            (i for i in items if i["status"] in storage.OUTSTANDING_STATUSES), None),
        "deferrals": deferrals,
        "manual_deferrals": list(manual.values()),
        "next_action": (execution or {}).get("next_action", ""),
    }


def persist_cursors(conn, cursors: dict) -> None:
    with conn:
        for key in ("audit_cursor", "execution_cursor"):
            item = cursors.get(key)
            storage.set_meta(conn, key, item["id"] if item else None)


def cursor_position(item: Optional[dict]) -> Optional[dict]:
    if not item:
        return None
    return {key: item.get(key) for key in (
        "id", "original_id", "line_start", "section_path", "status",
        "title", "next_action", "dependencies", "document_order",
    )}


# -- status and exports ------------------------------------------------------


def status_payload(conn, cursors: dict) -> dict:
    current = cursors.get("execution_cursor") or cursors.get("audit_cursor")
    return {
        "schema": SCHEMA_VERSION,
        "revision": storage.get_meta(conn, "revision", "local"),
        "todo_path": storage.get_meta(conn, "todo_path", "TODO.md"),
        "todo_digest": storage.get_meta(conn, "todo_digest", ""),
        "counts": storage.summary_counts(conn, include_removed=False),
        "historical": storage.historical_counts(conn),
        "removed": sum(1 for i in storage.list_requirements(conn, True) if i["removed"]),
        "prose": _prose(conn),
        "audit_cursor": cursor_position(cursors.get("audit_cursor")),
        "execution_cursor": cursor_position(cursors.get("execution_cursor")),
        "current_document_position": cursor_position(current),
        "earliest_outstanding": cursor_position(cursors.get("earliest_outstanding")),
        "next_executable_action": (cursors.get("execution_cursor") or {}).get("next_action", ""),
        "last_audited_revision": storage.get_meta(conn, "last_audited_revision", ""),
        "deferrals": cursors.get("deferrals", []),
        "consistency_issues": storage.consistency_check(conn),
        "benchmark_or_assurance_counts": None,
    }


def _write(out_dir: Path, name: str, payload: dict) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    path = out_dir / name
    path.write_text(dump_json(payload), encoding="utf-8")
    return path


def export_inventory(conn, out_dir: Path) -> Path:
    items = storage.list_requirements(conn, include_removed=True)
    payload = {
        "schema": SCHEMA_VERSION,
        "revision": storage.get_meta(conn, "revision", "local"),
        "todo_path": storage.get_meta(conn, "todo_path", "TODO.md"),
        "todo_digest": storage.get_meta(conn, "todo_digest", ""),
        "counts": storage.summary_counts(conn, include_removed=False),
        "historical": storage.historical_counts(conn),
        "removed": sum(1 for i in items if i["removed"]),
        "prose": _prose(conn),
        "sections": [dict(r) for r in conn.execute(
            "SELECT * FROM sections ORDER BY document_order").fetchall()],
        "items": [{key: i[key] for key in (
            "id", "original_id", "kind", "section_slug", "section_path", "heading",
            "document_order", "line_start", "line_end", "indent", "checkbox", "text",
            "title", "acceptance", "requirement_digest", "dependencies", "parent_id",
            "duplicate_of", "uncertain", "removed", "status", "disposition",
            "evidence", "blocker", "next_action", "audited", "audit_note",
            "audited_at_revision",
        )} for i in items],
    }
    return _write(out_dir, "inventory.json", payload)


def export_ledger(conn, out_dir: Path) -> Path:
    items = storage.list_requirements(conn, include_removed=True)
    order = {i["id"]: i["document_order"] for i in items}
    attempts = sorted(storage.attempt_list(conn),
                      key=lambda a: (order.get(a["requirement_id"], 10**9), a["attempt_no"]))
    payload = {
        "schema": SCHEMA_VERSION,
        "revision": storage.get_meta(conn, "revision", "local"),
        "todo_digest": storage.get_meta(conn, "todo_digest", ""),
        "counts": storage.summary_counts(conn, include_removed=False),
        "historical": storage.historical_counts(conn),
        "items": [{key: i[key] for key in (
            "id", "original_id", "kind", "removed", "status", "disposition",
            "evidence", "blocker", "next_action", "audited", "audit_note",
            "audit_revision",
        )} for i in items],
        "attempts": [{key: a[key] for key in (
            "requirement_id", "attempt_no", "start_revision", "end_revision", "action",
            "result", "tests", "evidence", "remaining", "blocker", "next_action",
        )} | {"closed": bool(a["closed_at"])} for a in attempts],
    }
    return _write(out_dir, "ledger.json", payload)


def export_continuation(conn, cursors: dict, out_dir: Path) -> Path:
    current = cursors.get("execution_cursor") or cursors.get("audit_cursor")
    payload = {
        "schema": SCHEMA_VERSION,
        "revision": storage.get_meta(conn, "revision", "local"),
        "todo_digest": storage.get_meta(conn, "todo_digest", ""),
        "audit_cursor": cursor_position(cursors.get("audit_cursor")),
        "execution_cursor": cursor_position(cursors.get("execution_cursor")),
        "current_requirement": cursor_position(current),
        "current_document_position": {
            key: (current or {}).get(key) for key in ("line_start", "section_path", "document_order")
        },
        "earliest_outstanding": cursor_position(cursors.get("earliest_outstanding")),
        "next_executable_action": (cursors.get("execution_cursor") or {}).get("next_action", ""),
        "last_audited_revision": storage.get_meta(conn, "last_audited_revision", ""),
        "deferrals": cursors.get("deferrals", []),
        "open_attempts": [{key: a[key] for key in (
            "requirement_id", "attempt_no", "action", "result", "next_action",
        )} for a in storage.attempt_list(conn) if not a["closed_at"]],
    }
    return _write(out_dir, "continuation.json", payload)


def build_report(conn, cursors: dict) -> str:
    status = status_payload(conn, cursors)
    counts, st, hist = status["counts"], status["counts"]["statuses"], status["historical"]
    current = cursors.get("execution_cursor") or cursors.get("audit_cursor")
    outstanding = [i for i in storage.list_requirements(conn, include_removed=False)
                   if i["status"] in storage.OUTSTANDING_STATUSES]
    lines = [
        "# TODO tracker — outstanding-work report", "",
        f"Source: `{status['todo_path']}`  ",
        f"Revision: `{status['revision']}`  ",
        f"TODO digest: `sha256:{status['todo_digest']}`", "",
        "This report is produced by the standalone instrument in `dev/todo_tracker/`.",
        "It counts administrative requirements; it does not compute or certify benchmark,",
        "coverage or assurance statistics, and it never declares a kernel verdict.", "",
        "## Exact counts", "", "| Metric | Count |", "|---|---:|",
        f"| Total actionable (current) | {counts['total']} |",
        f"| Checkbox items | {counts['by_kind'].get('checkbox', 0)} |",
        f"| Numbered requirements | {counts['by_kind'].get('numbered', 0)} |",
        f"| Actionable prose (uncertain) | {counts['by_kind'].get('prose', 0)} |",
        f"| Removed (historical baseline) | {status['removed']} |",
        f"| Audited | {counts['audited']} |", f"| Unaudited | {counts['unaudited']} |",
        f"| Completed with evidence | {st.get('completed_with_evidence', 0)} |",
        f"| Historically complete, unverified | {st.get('historically_complete_unverified', 0)} |",
        f"| In progress | {st.get('in_progress', 0)} |", f"| Partial | {st.get('partial', 0)} |",
        f"| Open | {st.get('open', 0)} |", f"| Blocked | {st.get('blocked', 0)} |",
        f"| Stale | {st.get('stale', 0)} |", f"| Regressed | {st.get('regressed', 0)} |",
        f"| Duplicate | {st.get('duplicate', 0)} |",
        f"| Superseded | {st.get('superseded', 0)} |",
        f"| Standing | {st.get('standing', 0)} |", "",
        "No percentage is reported. Benchmark and assurance counts are separate and are",
        "not derived here. `Audited` counts explicit `audit` records only; parsing a",
        "checkbox is not an audit. Every item starts unaudited.", "",
        "## Historical `[x]` dispositions", "",
        f"`[x]` items: {hist['total_x']}.", "",
    ]
    for key, value in sorted(hist["dispositions"].items()):
        lines.append(f"- `{key}`: {value}")
    lines += [
        "", "A `completed_with_evidence` row means only that an explicit item-ID pointer was",
        "found in `research/receipts/**` or a commit subject. It is not a validity judgment.", "",
        "## Prose accounting", "",
        f"- Non-item prose blocks read: {status['prose']['blocks_total']}",
        f"- Actionable prose captured (explicit cue): {status['prose']['captured']}",
        f"- Unaccounted prose (no explicit requirement cue): {status['prose']['unaccounted']}", "",
        "## Cursors", "",
    ]
    for label, key in (("Audit cursor", "audit_cursor"), ("Execution cursor", "execution_cursor"),
                       ("Earliest outstanding", "earliest_outstanding")):
        pos = status[key]
        lines.append(f"- {label}: " + (
            f"`{pos['id']}` at line {pos['line_start']} — {pos['status']} — "
            f"`{pos['section_path']}`" if pos else "none"))
    lines += [
        f"- Current requirement: `{current['id']}`" if current else "- Current requirement: none",
        f"- Current document position: line {current['line_start']}" if current
        else "- Current document position: none",
        f"- Next executable action: {status['next_executable_action'] or 'none'}",
        f"- Last audited revision: `{status['last_audited_revision'] or 'none'}`",
        f"- Consistency issues: {len(status['consistency_issues'])}", "",
        "## Outstanding items (first 25, document order)", "",
        "| Order | ID | Status | Line | Title |", "|---:|---|---|---:|---|",
    ]
    for item in outstanding[:25]:
        title = item["title"].replace("|", "\\|")
        lines.append(f"| {item['document_order']} | `{item['id']}` | {item['status']} | "
                     f"{item['line_start']} | {title[:90]} |")
    if len(outstanding) > 25:
        lines.append(f"| … | … | … | … | {len(outstanding) - 25} more |")
    lines += ["", "## Deferrals before the execution cursor", ""]
    lines += [f"- `{d['id']}` — {d['reason']}: {d.get('detail', '')}"
              for d in cursors["deferrals"]] or ["- none"]
    lines += ["", "## Isolation", "",
              "`dev/todo_tracker/` is a development-only observer. Deleting the directory leaves",
              "`cargo build`, the production tests and the public API unchanged. It may read",
              "receipts but never writes to production paths and never certifies a result.", ""]
    return "\n".join(lines)


# -- CLI plumbing ------------------------------------------------------------


_CONNECTIONS: list[sqlite3.Connection] = []


def _open(args) -> tuple:
    repo = Path(args.repo).resolve()
    todo = Path(args.todo).resolve() if args.todo else repo / "TODO.md"
    db = Path(args.db).resolve() if args.db else HERE / "state.sqlite3"
    out_dir = Path(args.out_dir).resolve() if args.out_dir else db.parent
    conn = storage.connect(db)
    storage.init_schema(conn)
    _CONNECTIONS.append(conn)
    return repo, todo, db, out_dir, conn


def _do_scan(conn, todo: Path, repo: Path, out_dir: Path, export: bool = True) -> tuple:
    census = census_parser.parse_todo(todo)
    census.todo_path = _rel(repo, todo)
    revision = git_revision(repo)
    candidates = {i.original_id for i in census.items
                  if i.kind == "checkbox" and i.checkbox == "x" and i.original_id}
    result = sync_census(conn, census, revision, build_evidence_index(repo, candidates))
    cursors = compute_cursors(conn)
    persist_cursors(conn, cursors)
    if export:
        export_inventory(conn, out_dir)
        export_ledger(conn, out_dir)
        export_continuation(conn, cursors, out_dir)
        out_dir.mkdir(parents=True, exist_ok=True)
        (out_dir / "report.md").write_text(build_report(conn, cursors), encoding="utf-8")
    return census, result, cursors


def _human_status(payload: dict) -> str:
    counts, st = payload["counts"], payload["counts"]["statuses"]
    cur = payload["execution_cursor"] or payload["audit_cursor"]
    return "\n".join([
        f"TODO tracker — revision {payload['revision'][:12]}",
        f"TODO digest: sha256:{payload['todo_digest']}",
        f"total actionable: {counts['total']} "
        f"(checkbox {counts['by_kind'].get('checkbox', 0)}, "
        f"numbered {counts['by_kind'].get('numbered', 0)}, "
        f"prose {counts['by_kind'].get('prose', 0)}); removed historical: {payload['removed']}",
        f"audited: {counts['audited']}; unaudited: {counts['unaudited']}",
        f"open: {st.get('open', 0)}; in progress: {st.get('in_progress', 0)}; "
        f"partial: {st.get('partial', 0)}; blocked: {st.get('blocked', 0)}",
        f"completed with evidence: {st.get('completed_with_evidence', 0)}; "
        f"historically complete unverified: {st.get('historically_complete_unverified', 0)}",
        f"stale: {st.get('stale', 0)}; regressed: {st.get('regressed', 0)}; "
        f"duplicate: {st.get('duplicate', 0)}; superseded: {st.get('superseded', 0)}; "
        f"standing: {st.get('standing', 0)}",
        f"prose blocks: {payload['prose']['blocks_total']}; captured: "
        f"{payload['prose']['captured']}; unaccounted: {payload['prose']['unaccounted']}",
        f"current: {cur['id']} (line {cur['line_start']}, {cur['status']}) "
        f"— {cur['section_path']}" if cur else "current: none",
        f"earliest outstanding: {payload['earliest_outstanding']['id']} "
        f"(line {payload['earliest_outstanding']['line_start']}, "
        f"{payload['earliest_outstanding']['status']})"
        if payload["earliest_outstanding"] else "earliest outstanding: none",
        f"audit cursor: {payload['audit_cursor']['id']} "
        f"(line {payload['audit_cursor']['line_start']}, "
        f"{payload['audit_cursor']['status']}) — {payload['audit_cursor']['section_path']}"
        if payload["audit_cursor"] else "audit cursor: none (all items audited)",
        f"next executable action: {payload['next_executable_action'] or 'none'}",
        f"last audited revision: {payload['last_audited_revision'] or 'none'}",
        f"consistency issues: {len(payload['consistency_issues'])}",
    ])


def _print_items(items: list[dict], limit: int) -> None:
    for item in items[:limit]:
        print(f"  {item['id']:<28} {item['status']:<32} "
              f"line {item['line_start']}: {item['title'][:80]}")
    if len(items) > limit:
        print(f"  … {len(items) - limit} more")


def cmd_scan(args) -> int:
    repo, todo, _db, out, conn = _open(args)
    census, result, cursors = _do_scan(conn, todo, repo, out, export=not args.no_export)
    if args.json:
        print(dump_json({"census": census.counts(), "reconcile": result,
                         "audit_cursor": cursor_position(cursors["audit_cursor"]),
                         "execution_cursor": cursor_position(cursors["execution_cursor"]),
                         "prose_unaccounted": census.prose_unaccounted}))
    else:
        print(f"scanned {census.todo_path}: {census.counts()['total']} items "
              f"({census.checkbox_markers} checkbox markers, "
              f"{census.prose_captured}/{census.prose_blocks_total} prose captured)")
        print(f"added {len(result['added'])}, removed {len(result['removed'])}, "
              f"text changed {len(result['text_changed'])}, "
              f"acceptance changed {len(result['acceptance_changed'])}, "
              f"duplicates {len(result['duplicates'])}")
        print(f"execution cursor: {cursors['execution_cursor']['id'] if cursors['execution_cursor'] else 'none'}")
    return 0


def cmd_status(args) -> int:
    _repo, _todo, _db, _out, conn = _open(args)
    cursors = compute_cursors(conn)
    persist_cursors(conn, cursors)
    payload = status_payload(conn, cursors)
    print(dump_json(payload) if args.json else _human_status(payload))
    return 0


def cmd_next(args) -> int:
    _repo, _todo, _db, _out, conn = _open(args)
    if args.defer:
        if not args.reason:
            print("error: --defer requires --reason", file=sys.stderr)
            return 2
        with conn:
            storage.defer_add(conn, args.defer, args.reason,
                              storage.get_meta(conn, "revision", "local"))
    cursors = compute_cursors(conn)
    persist_cursors(conn, cursors)
    payload = {
        "execution_cursor": cursor_position(cursors["execution_cursor"]),
        "audit_cursor": cursor_position(cursors["audit_cursor"]),
        "earliest_outstanding": cursor_position(cursors["earliest_outstanding"]),
        "next_executable_action": cursors.get("next_action", ""),
        "deferrals": cursors["deferrals"],
    }
    if args.json:
        print(dump_json(payload))
    else:
        cur = payload["execution_cursor"]
        if cur:
            print(f"execution cursor: {cur['id']} (line {cur['line_start']}, {cur['status']})")
            print(f"section: {cur['section_path']}")
            print(f"next action: {payload['next_executable_action'] or 'none'}")
        else:
            print("execution cursor: none (no executable outstanding item)")
        audit_cur = payload["audit_cursor"]
        print(f"audit cursor: {audit_cur['id']} (line {audit_cur['line_start']}, "
              f"{audit_cur['status']})" if audit_cur else "audit cursor: none (all items audited)")
        print(f"deferrals visible: {len(payload['deferrals'])}")
        for d in payload["deferrals"][:10]:
            print(f"  {d['id']}: {d['reason']} — {d.get('detail', '')}")
        if len(payload["deferrals"]) > 10:
            print(f"  … {len(payload['deferrals']) - 10} more")
    return 0


LISTS = {
    "remaining": ("outstanding", lambda i: i["status"] in storage.OUTSTANDING_STATUSES),
    "completed": ("completed", lambda i: i["status"] in set(storage.COMPLETED_STATUSES)),
    "blocked": ("blocked", lambda i: i["status"] == "blocked"),
    "unverified": ("unverified",
                   lambda i: i["status"] == "historically_complete_unverified"),
    "regressions": ("stale or regressed",
                    lambda i: i["status"] in ("stale", "regressed")),
}


def cmd_list(args) -> int:
    _repo, _todo, _db, _out, conn = _open(args)
    label, predicate = LISTS[args.command]
    items = [i for i in storage.list_requirements(conn, include_removed=False) if predicate(i)]
    if args.command == "completed" and args.verified:
        items = [i for i in items if i["status"] == "completed_with_evidence"]
    if args.json:
        fields = ("id", "status", "line_start", "title")
        if args.command == "completed":
            fields += ("evidence",)
        if args.command == "blocked":
            fields += ("blocker",)
        print(dump_json({"count": len(items), "items": [
            {key: i[key] for key in fields} for i in items]}))
    else:
        print(f"{label}: {len(items)}")
        if args.command == "blocked":
            for i in items[:args.limit]:
                print(f"  {i['id']:<24} line {i['line_start']}: "
                      f"{i['blocker'] or i['title'][:80]}")
            if len(items) > args.limit:
                print(f"  … {len(items) - args.limit} more")
        else:
            _print_items(items, args.limit)
    return 0


def cmd_inspect(args) -> int:
    _repo, _todo, _db, _out, conn = _open(args)
    item = storage.find_requirement(conn, args.id)
    if not item:
        print(f"not found: {args.id}", file=sys.stderr)
        return 1
    payload = {"item": item, "attempts": storage.attempt_list(conn, item["id"]),
               "history": storage.history_list(conn, item["id"])}
    if args.json:
        print(dump_json(payload))
        return 0
    print(f"{item['id']}  {item['status']}  ({item['kind']})")
    print(f"line {item['line_start']}  section: {item['section_path']}")
    print(f"digest: {item['requirement_digest']}")
    print(f"acceptance: {item['acceptance'] or '(none)'}")
    print(f"evidence: {', '.join(item['evidence']) or '(none)'}")
    print(f"blocker: {item['blocker'] or '(none)'}")
    print(f"next action: {item['next_action'] or '(none)'}")
    print("text:\n  " + item["text"].replace("\n", "\n  "))
    if payload["attempts"]:
        print("attempts:")
        for a in payload["attempts"]:
            print(f"  #{a['attempt_no']} {a['action']} -> {a['result']} "
                  f"(next: {a['next_action']})")
    if payload["history"]:
        print(f"history events: {len(payload['history'])}")
    return 0


def cmd_reconcile(args) -> int:
    repo, todo, _db, out, conn = _open(args)
    census, result, _cursors = _do_scan(conn, todo, repo, out, export=not args.no_export)
    if args.json:
        print(dump_json({"census": census.counts(), "reconcile": result}))
    else:
        print("reconciliation classifications:")
        for key in ("added", "removed", "revived", "text_changed", "acceptance_changed",
                    "checkbox_changed", "reordered", "duplicates", "split", "merge"):
            print(f"  {key}: {len(result[key])}")
            for entry in result[key][:10]:
                print(f"    {entry}")
        print(f"unchanged: {result['unchanged']}")
    return 0


def cmd_resume(args) -> int:
    _repo, _todo, _db, _out, conn = _open(args)
    cursors = compute_cursors(conn)
    persist_cursors(conn, cursors)
    current = cursors.get("execution_cursor") or cursors.get("audit_cursor")
    payload = {
        "revision": storage.get_meta(conn, "revision", "local"),
        "todo_digest": storage.get_meta(conn, "todo_digest", ""),
        "audit_cursor": cursor_position(cursors.get("audit_cursor")),
        "execution_cursor": cursor_position(cursors.get("execution_cursor")),
        "current_requirement": cursor_position(current),
        "earliest_outstanding": cursor_position(cursors.get("earliest_outstanding")),
        "next_executable_action": (cursors.get("execution_cursor") or {}).get("next_action", ""),
        "last_audited_revision": storage.get_meta(conn, "last_audited_revision", ""),
        "deferrals": cursors["deferrals"],
        "open_attempts": [{key: a[key] for key in (
            "requirement_id", "attempt_no", "action", "result", "next_action",
        )} for a in storage.attempt_list(conn) if not a["closed_at"]],
    }
    if args.json:
        print(dump_json(payload))
        return 0
    cur = payload["current_requirement"]
    if cur:
        print(f"resume at {cur['id']} (line {cur['line_start']}, {cur['status']})")
        print(f"section: {cur['section_path']}")
        print(f"next action: {payload['next_executable_action'] or 'none'}")
    else:
        print("nothing to resume: no outstanding executable item")
    if payload["open_attempts"]:
        print("open attempts:")
        for a in payload["open_attempts"]:
            print(f"  {a['requirement_id']} #{a['attempt_no']}: {a['action']} "
                  f"(next: {a['next_action']})")
    print(f"deferrals visible: {len(payload['deferrals'])}")
    return 0


def cmd_report(args) -> int:
    _repo, _todo, _db, out, conn = _open(args)
    cursors = compute_cursors(conn)
    text = build_report(conn, cursors)
    if args.write:
        out.mkdir(parents=True, exist_ok=True)
        (out / "report.md").write_text(text, encoding="utf-8")
    print(dump_json(status_payload(conn, cursors)) if args.json else text)
    return 0


def cmd_audit(args) -> int:
    repo, _todo, _db, out, conn = _open(args)
    revision = git_revision(repo)
    if not args.status:
        print("error: audit requires --status", file=sys.stderr)
        return 2
    if args.status not in AUDIT_DISPOSITIONS:
        print(f"error: invalid audit disposition: {args.status}", file=sys.stderr)
        return 2
    note = (args.note or "").strip()
    if not note:
        print("error: audit requires a non-empty --note", file=sys.stderr)
        return 2
    if args.id and args.limit is not None:
        print("error: --limit cannot be combined with an explicit id", file=sys.stderr)
        return 2

    if args.id:
        item = storage.find_requirement(conn, args.id)
        if not item:
            print(f"not found: {args.id}", file=sys.stderr)
            return 1
        if item.get("removed"):
            print(f"cannot audit removed requirement: {args.id}", file=sys.stderr)
            return 1
        targets = [item]
    else:
        limit = 1 if args.limit is None else args.limit
        if limit < 1:
            print("error: --limit must be at least 1", file=sys.stderr)
            return 2
        targets = [i for i in storage.list_requirements(conn, include_removed=False)
                   if not i.get("audited")][:limit]
        if not targets:
            print("nothing to audit", file=sys.stderr)
            return 1

    prepared = []
    for item in targets:
        evidence = list(dict.fromkeys(list(item["evidence"]) + list(args.evidence or [])))
        if args.status == "completed_with_evidence" and not evidence:
            print("error: completed_with_evidence requires --evidence", file=sys.stderr)
            return 2
        prepared.append((item, evidence))

    results = []
    changed_any = False
    with conn:
        for item, evidence in prepared:
            blocker = (args.blocker if args.blocker is not None
                       else item["blocker"] if args.status == "blocked" else "")
            if args.status == "blocked" and not blocker:
                blocker = census_parser.extract_blocker(item["text"]) or "blocked by audit"
            next_action = (args.next_action if args.next_action is not None
                           else NEXT.get(args.status, ""))
            changed = (not item.get("audited") or item["status"] != args.status
                       or item.get("audit_note", "") != note
                       or list(item["evidence"]) != evidence)
            attempt_requested = any((args.action, args.result, args.tests, args.remaining,
                                     args.blocker, args.next_action))
            if changed:
                conn.execute(
                    "UPDATE requirements SET status=?, disposition=?, evidence=?, "
                    "blocker=?, next_action=?, status_locked=1, audited=1, audit_note=?, "
                    "audit_revision=?, audited_at_revision=?, updated_revision=? WHERE id=?",
                    (args.status, args.status, json.dumps(evidence, ensure_ascii=False),
                     blocker, next_action, note, revision, revision, revision, item["id"]),
                )
                storage.audit_add(conn, item["id"], item["status"], args.status, note, revision)
                changed_any = True
            if changed and attempt_requested:
                storage.attempt_add(
                    conn, item["id"],
                    start_revision=item.get("audit_revision") or revision,
                    end_revision=revision, action=args.action or "", result=args.result or "",
                    tests=args.tests or "", evidence=args.evidence or [],
                    remaining=args.remaining or "", blocker=blocker,
                    next_action=next_action, closed=not args.open_attempt)
            results.append({"requirement": item["id"], "status": args.status,
                            "note": note, "evidence": evidence, "changed": changed})
        if changed_any:
            storage.set_meta(conn, "last_audited_revision", revision)

    cursors = compute_cursors(conn)
    persist_cursors(conn, cursors)
    export_inventory(conn, out)
    export_ledger(conn, out)
    export_continuation(conn, cursors, out)
    out.mkdir(parents=True, exist_ok=True)
    (out / "report.md").write_text(build_report(conn, cursors), encoding="utf-8")
    payload = {"audited": results, "count": len(results), "changed": changed_any,
               "audit_cursor": cursor_position(cursors["audit_cursor"]),
               "execution_cursor": cursor_position(cursors["execution_cursor"])}
    if args.json:
        print(dump_json(payload))
    else:
        for result in results:
            state = "audited" if result["changed"] else "already audited (unchanged)"
            print(f"{state} {result['requirement']}: {result['status']} "
                  f"— {result['note']}")
        cur = payload["audit_cursor"]
        print(f"audit cursor: {cur['id']} (line {cur['line_start']}, {cur['status']})"
              if cur else "audit cursor: none (all items audited)")
    return 0


def build_arg_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(prog="tracker.py",
                                 description="Standalone exhaustive TODO tracker.")
    sub = ap.add_subparsers(dest="command", required=True)

    def add(name, func, *extra):
        p = sub.add_parser(name)
        p.add_argument("--repo", default=str(DEFAULT_REPO))
        p.add_argument("--todo", default=None)
        p.add_argument("--db", default=None)
        p.add_argument("--out-dir", default=None)
        for item in extra:
            p.add_argument(*item[0], **item[1])
        p.set_defaults(func=func)
        return p

    add("scan", cmd_scan, (("--json",), {"action": "store_true"}),
        (("--no-export",), {"action": "store_true"}))
    add("audit", cmd_audit, (("id",), {"nargs": "?"}),
        (("--status",), {"choices": AUDIT_DISPOSITIONS}), (("--note",), {"default": ""}),
        (("--limit",), {"type": int, "default": None}),
        (("--evidence",), {"action": "append"}), (("--action",), {"default": ""}),
        (("--result",), {"default": ""}), (("--tests",), {"default": ""}),
        (("--remaining",), {"default": ""}), (("--blocker",), {"default": None}),
        (("--next-action",), {"dest": "next_action", "default": None}),
        (("--open-attempt",), {"action": "store_true"}),
        (("--json",), {"action": "store_true"}))
    add("status", cmd_status, (("--json",), {"action": "store_true"}))
    add("next", cmd_next, (("--json",), {"action": "store_true"}),
        (("--defer",), {}), (("--reason",), {}))
    for name in ("remaining", "completed", "blocked", "unverified", "regressions"):
        add(name, cmd_list, (("--json",), {"action": "store_true"}),
            (("--limit",), {"type": int, "default": 20}))
    sub.choices["completed"].add_argument("--verified", action="store_true")
    add("inspect", cmd_inspect, (("id",), {}), (("--json",), {"action": "store_true"}))
    add("reconcile", cmd_reconcile, (("--json",), {"action": "store_true"}),
        (("--no-export",), {"action": "store_true"}))
    add("resume", cmd_resume, (("--json",), {"action": "store_true"}))
    add("report", cmd_report, (("--json",), {"action": "store_true"}),
        (("--write",), {"action": "store_true"}))
    return ap


def main(argv: Optional[list[str]] = None) -> int:
    args = build_arg_parser().parse_args(argv)
    try:
        return int(args.func(args))
    finally:
        while _CONNECTIONS:
            try:
                _CONNECTIONS.pop().close()
            except sqlite3.Error:
                pass


if __name__ == "__main__":
    raise SystemExit(main())
