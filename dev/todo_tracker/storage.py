#!/usr/bin/env python3
"""SQLite state for the standalone TODO tracker (local, disposable, ignored)."""

from __future__ import annotations

import json
import sqlite3
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Iterable, Optional

STATUSES = ("unaudited", "open", "in_progress", "partial", "blocked",
            "completed_with_evidence", "historically_complete_unverified", "stale",
            "regressed", "duplicate", "superseded", "standing")
# Only an explicitly recorded acceptance check counts as complete.  A pointer
# found in a receipt or a commit subject is evidence that something was said,
# not that the acceptance criterion was checked.
COMPLETED_STATUSES = ("completed_with_evidence",)
HISTORICAL_UNVERIFIED = ("historically_complete_unverified",)
OUTSTANDING_STATUSES = ("unaudited", "open", "in_progress", "partial", "blocked",
                        "stale", "regressed", "historically_complete_unverified")
EXECUTABLE_STATUSES = ("open", "in_progress", "partial", "stale", "regressed",
                       "historically_complete_unverified")
HISTORICAL_STATES = ("HISTORICALLY_MARKED_COMPLETE", "SUPPORTING_EVIDENCE_LOCATED",
                     "ACCEPTANCE_CRITERIA_VERIFIED")
PROSE_CLASSES = ("informational", "actionable", "uncertain-actionable")
STATE_SCHEMA_VERSION = 2

SCHEMA = """
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sections (
    slug TEXT PRIMARY KEY, heading TEXT NOT NULL, path TEXT NOT NULL,
    level INTEGER NOT NULL, line INTEGER NOT NULL, document_order INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS requirements (
    id TEXT PRIMARY KEY, original_id TEXT, kind TEXT NOT NULL,
    section_slug TEXT NOT NULL, section_path TEXT NOT NULL, heading TEXT NOT NULL,
    document_order INTEGER NOT NULL, line_start INTEGER NOT NULL, line_end INTEGER NOT NULL,
    indent INTEGER NOT NULL, checkbox TEXT, text TEXT NOT NULL, title TEXT NOT NULL,
    acceptance TEXT NOT NULL, requirement_digest TEXT NOT NULL, status TEXT NOT NULL,
    disposition TEXT NOT NULL, dependencies TEXT NOT NULL DEFAULT '[]', parent_id TEXT,
    duplicate_of TEXT, uncertain INTEGER NOT NULL DEFAULT 0, removed INTEGER NOT NULL DEFAULT 0,
    evidence TEXT NOT NULL DEFAULT '[]', blocker TEXT NOT NULL DEFAULT '',
    next_action TEXT NOT NULL DEFAULT '', status_locked INTEGER NOT NULL DEFAULT 0,
    audited INTEGER NOT NULL DEFAULT 0, audit_note TEXT NOT NULL DEFAULT '',
    audit_revision TEXT, audited_at_revision TEXT, created_revision TEXT,
    updated_revision TEXT,
    historical_marked_complete INTEGER NOT NULL DEFAULT 0,
    evidence_located INTEGER NOT NULL DEFAULT 0,
    acceptance_verified INTEGER NOT NULL DEFAULT 0,
    verification_note TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS history (
    seq INTEGER PRIMARY KEY AUTOINCREMENT, requirement_id TEXT NOT NULL, revision TEXT,
    classification TEXT NOT NULL, snapshot TEXT NOT NULL, at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS attempts (
    seq INTEGER PRIMARY KEY AUTOINCREMENT, requirement_id TEXT NOT NULL,
    attempt_no INTEGER NOT NULL, start_revision TEXT, end_revision TEXT,
    action TEXT NOT NULL DEFAULT '', result TEXT NOT NULL DEFAULT '',
    tests TEXT NOT NULL DEFAULT '', evidence TEXT NOT NULL DEFAULT '[]',
    remaining TEXT NOT NULL DEFAULT '', blocker TEXT NOT NULL DEFAULT '',
    next_action TEXT NOT NULL DEFAULT '', opened_at TEXT NOT NULL,
    closed_at TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS deferrals (
    seq INTEGER PRIMARY KEY AUTOINCREMENT, requirement_id TEXT NOT NULL,
    reason TEXT NOT NULL, revision TEXT, resolved INTEGER NOT NULL DEFAULT 0,
    at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS audit_log (
    seq INTEGER PRIMARY KEY AUTOINCREMENT, requirement_id TEXT NOT NULL,
    status_before TEXT, status_after TEXT NOT NULL, note TEXT NOT NULL DEFAULT '',
    revision TEXT, at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS prose_review (
    id TEXT PRIMARY KEY, section_slug TEXT NOT NULL, section_path TEXT NOT NULL,
    line_start INTEGER NOT NULL, line_end INTEGER NOT NULL, digest TEXT NOT NULL,
    classification TEXT NOT NULL, rationale TEXT NOT NULL, cue INTEGER NOT NULL DEFAULT 0,
    captured_item_id TEXT, reviewed INTEGER NOT NULL DEFAULT 0, text_excerpt TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS duplicate_review (
    requirement_id TEXT PRIMARY KEY, base_id TEXT NOT NULL, verdict TEXT NOT NULL,
    rationale TEXT NOT NULL, final_id TEXT NOT NULL, reviewed INTEGER NOT NULL DEFAULT 0);
"""

FIELDS = """id original_id kind section_slug section_path heading document_order
line_start line_end indent checkbox text title acceptance requirement_digest status
disposition dependencies parent_id duplicate_of uncertain removed evidence blocker
next_action status_locked audited audit_note audit_revision audited_at_revision
created_revision updated_revision historical_marked_complete evidence_located
acceptance_verified verification_note""".split()


def now_iso() -> str:
    return datetime.now(timezone.utc).replace(microsecond=0).isoformat()


def connect(db_path: str | Path) -> sqlite3.Connection:
    path = Path(db_path)
    path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(str(path), timeout=30)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA foreign_keys = ON")
    conn.execute("PRAGMA journal_mode = WAL")
    return conn


def init_schema(conn: sqlite3.Connection) -> None:
    """Create or migrate the local state schema.

    The migration is additive: v1 databases keep every requirement, audit,
    attempt, deferral and history row.  The first audited item (the workstream
    table prose block) is therefore preserved when the evidence-state columns
    are added.  `schema_version` records the applied version.
    """
    conn.executescript(SCHEMA)
    columns = {row["name"] for row in conn.execute("PRAGMA table_info(requirements)")}
    additions = (
        ("audited", "INTEGER NOT NULL DEFAULT 0"),
        ("audit_note", "TEXT NOT NULL DEFAULT ''"),
        ("historical_marked_complete", "INTEGER NOT NULL DEFAULT 0"),
        ("evidence_located", "INTEGER NOT NULL DEFAULT 0"),
        ("acceptance_verified", "INTEGER NOT NULL DEFAULT 0"),
        ("verification_note", "TEXT NOT NULL DEFAULT ''"),
    )
    for name, ddl in additions:
        if name not in columns:
            conn.execute(f"ALTER TABLE requirements ADD COLUMN {name} {ddl}")
    current = get_meta(conn, "schema_version")
    if current is None:
        # A v1 database has requirements but no version marker.  The columns
        # above have just been added; nothing is rewritten or deleted.
        set_meta(conn, "schema_version", str(STATE_SCHEMA_VERSION))
    elif int(current) < STATE_SCHEMA_VERSION:
        set_meta(conn, "schema_version", str(STATE_SCHEMA_VERSION))
    conn.commit()


def set_meta(conn: sqlite3.Connection, key: str, value: Optional[str]) -> None:
    if value is None:
        conn.execute("DELETE FROM meta WHERE key = ?", (key,))
    else:
        conn.execute("INSERT INTO meta(key, value) VALUES(?, ?) "
                     "ON CONFLICT(key) DO UPDATE SET value = excluded.value", (key, str(value)))


def get_meta(conn: sqlite3.Connection, key: str, default: Optional[str] = None) -> Optional[str]:
    row = conn.execute("SELECT value FROM meta WHERE key = ?", (key,)).fetchone()
    return row["value"] if row else default


def save_section(conn: sqlite3.Connection, section: Any, order: int) -> None:
    conn.execute(
        "INSERT INTO sections(slug, heading, path, level, line, document_order) "
        "VALUES(?, ?, ?, ?, ?, ?) ON CONFLICT(slug) DO UPDATE SET heading=excluded.heading, "
        "path=excluded.path, level=excluded.level, line=excluded.line, "
        "document_order=excluded.document_order",
        (section.slug, section.heading, section.path, section.level, section.line, order))


def _db_row(row: dict) -> dict:
    nullable = {"original_id", "checkbox", "parent_id", "duplicate_of",
                "audit_revision", "audited_at_revision", "created_revision",
                "updated_revision"}
    out = {}
    for field in FIELDS:
        value = row.get(field)
        if field in ("dependencies", "evidence"):
            value = json.dumps(value or [], ensure_ascii=False)
        elif field in ("uncertain", "removed", "status_locked", "audited",
                       "historical_marked_complete", "evidence_located",
                       "acceptance_verified"):
            value = 1 if value else 0
        elif value is None and field not in nullable:
            value = 0 if field in ("document_order", "line_start", "line_end", "indent") else ""
        out[field] = value
    return out


def upsert_requirement(conn: sqlite3.Connection, row: dict) -> None:
    data = _db_row(row)
    updates = ", ".join(f"{f}=excluded.{f}" for f in FIELDS if f != "id")
    conn.execute(f"INSERT INTO requirements({', '.join(FIELDS)}) VALUES("
                 f"{', '.join('?' for _ in FIELDS)}) ON CONFLICT(id) DO UPDATE SET {updates}",
                 tuple(data[f] for f in FIELDS))


def row_to_dict(row: sqlite3.Row) -> dict:
    out = dict(row)
    for field in ("dependencies", "evidence"):
        try:
            out[field] = json.loads(out.get(field) or "[]")
        except json.JSONDecodeError:
            out[field] = []
    for field in ("uncertain", "removed", "status_locked", "audited",
                  "historical_marked_complete", "evidence_located", "acceptance_verified"):
        out[field] = bool(out.get(field))
    return out


def get_requirement(conn: sqlite3.Connection, requirement_id: str) -> Optional[dict]:
    row = conn.execute("SELECT * FROM requirements WHERE id = ?", (requirement_id,)).fetchone()
    return row_to_dict(row) if row else None


def find_requirement(conn: sqlite3.Connection, needle: str) -> Optional[dict]:
    row = conn.execute("SELECT * FROM requirements WHERE id = ?", (needle,)).fetchone()
    if row:
        return row_to_dict(row)
    row = conn.execute("SELECT * FROM requirements WHERE original_id = ? "
                       "ORDER BY document_order LIMIT 1", (needle,)).fetchone()
    return row_to_dict(row) if row else None


def list_requirements(conn: sqlite3.Connection, include_removed: bool = True) -> list[dict]:
    sql = "SELECT * FROM requirements"
    if not include_removed:
        sql += " WHERE removed = 0"
    sql += " ORDER BY document_order, id"
    return [row_to_dict(r) for r in conn.execute(sql).fetchall()]


def mark_removed(conn: sqlite3.Connection, requirement_id: str, revision: str) -> None:
    conn.execute("UPDATE requirements SET removed = 1, updated_revision = ? WHERE id = ?",
                 (revision, requirement_id))


def rename_requirement(conn: sqlite3.Connection, old_id: str, new_id: str) -> bool:
    """Rename a requirement without losing audit, attempt or history rows."""
    row = conn.execute("SELECT 1 FROM requirements WHERE id = ?", (old_id,)).fetchone()
    if row is None:
        return False
    if conn.execute("SELECT 1 FROM requirements WHERE id = ?", (new_id,)).fetchone():
        return False
    conn.execute("UPDATE requirements SET id = ? WHERE id = ?", (new_id, old_id))
    for table in ("history", "attempts", "deferrals", "audit_log"):
        conn.execute(f"UPDATE {table} SET requirement_id = ? WHERE requirement_id = ?",
                     (new_id, old_id))
    conn.execute("UPDATE requirements SET parent_id = ? WHERE parent_id = ?", (new_id, old_id))
    conn.execute("UPDATE requirements SET duplicate_of = ? WHERE duplicate_of = ?",
                 (new_id, old_id))
    return True


def history_add(conn: sqlite3.Connection, requirement_id: str, revision: str,
                classification: str, snapshot: dict) -> None:
    conn.execute("INSERT INTO history(requirement_id, revision, classification, snapshot, at) "
                 "VALUES(?, ?, ?, ?, ?)",
                 (requirement_id, revision, classification,
                  json.dumps(snapshot, ensure_ascii=False, sort_keys=True), now_iso()))


def history_list(conn: sqlite3.Connection, requirement_id: str) -> list[dict]:
    out = []
    for row in conn.execute("SELECT * FROM history WHERE requirement_id = ? ORDER BY seq",
                            (requirement_id,)).fetchall():
        d = dict(row)
        try:
            d["snapshot"] = json.loads(d["snapshot"])
        except json.JSONDecodeError:
            pass
        out.append(d)
    return out


def attempt_add(conn: sqlite3.Connection, requirement_id: str, *, start_revision: str = "",
                end_revision: str = "", action: str = "", result: str = "",
                tests: str = "", evidence: Iterable[str] = (), remaining: str = "",
                blocker: str = "", next_action: str = "", closed: bool = True) -> int:
    row = conn.execute("SELECT COALESCE(MAX(attempt_no), 0) AS n FROM attempts "
                       "WHERE requirement_id = ?", (requirement_id,)).fetchone()
    cur = conn.execute(
        "INSERT INTO attempts(requirement_id, attempt_no, start_revision, end_revision, "
        "action, result, tests, evidence, remaining, blocker, next_action, opened_at, closed_at) "
        "VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        (requirement_id, int(row["n"]) + 1, start_revision, end_revision, action, result,
         tests, json.dumps(list(evidence), ensure_ascii=False), remaining, blocker,
         next_action, now_iso(), now_iso() if closed else ""))
    return int(cur.lastrowid)


def attempt_list(conn: sqlite3.Connection, requirement_id: Optional[str] = None) -> list[dict]:
    if requirement_id:
        rows = conn.execute("SELECT * FROM attempts WHERE requirement_id = ? "
                            "ORDER BY attempt_no", (requirement_id,)).fetchall()
    else:
        rows = conn.execute("SELECT * FROM attempts ORDER BY seq").fetchall()
    out = []
    for row in rows:
        d = dict(row)
        try:
            d["evidence"] = json.loads(d.get("evidence") or "[]")
        except json.JSONDecodeError:
            d["evidence"] = []
        out.append(d)
    return out


def defer_add(conn: sqlite3.Connection, requirement_id: str, reason: str, revision: str) -> None:
    conn.execute("INSERT INTO deferrals(requirement_id, reason, revision, resolved, at) "
                 "VALUES(?, ?, ?, 0, ?)", (requirement_id, reason, revision, now_iso()))


def defer_list(conn: sqlite3.Connection, include_resolved: bool = False) -> list[dict]:
    sql = "SELECT * FROM deferrals"
    if not include_resolved:
        sql += " WHERE resolved = 0"
    return [dict(r) for r in conn.execute(sql + " ORDER BY seq").fetchall()]


def audit_add(conn: sqlite3.Connection, requirement_id: str, before: str, after: str,
              note: str, revision: str) -> None:
    conn.execute("INSERT INTO audit_log(requirement_id, status_before, status_after, note, "
                 "revision, at) VALUES(?, ?, ?, ?, ?, ?)",
                 (requirement_id, before, after, note, revision, now_iso()))


def prose_review_upsert(conn: sqlite3.Connection, review: dict) -> None:
    conn.execute(
        "INSERT INTO prose_review(id, section_slug, section_path, line_start, line_end, "
        "digest, classification, rationale, cue, captured_item_id, reviewed, text_excerpt) "
        "VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) "
        "ON CONFLICT(id) DO UPDATE SET section_slug=excluded.section_slug, "
        "section_path=excluded.section_path, line_start=excluded.line_start, "
        "line_end=excluded.line_end, digest=excluded.digest, "
        "classification=excluded.classification, rationale=excluded.rationale, "
        "cue=excluded.cue, captured_item_id=excluded.captured_item_id, "
        "reviewed=excluded.reviewed, text_excerpt=excluded.text_excerpt",
        (review["id"], review["section_slug"], review["section_path"],
         review["line_start"], review["line_end"], review["digest"],
         review["classification"], review["rationale"], 1 if review.get("cue") else 0,
         review.get("captured_item_id"), 1 if review.get("reviewed", True) else 0,
         review.get("text_excerpt", "")))


def prose_review_list(conn: sqlite3.Connection) -> list[dict]:
    return [dict(r) for r in conn.execute(
        "SELECT * FROM prose_review ORDER BY line_start, id").fetchall()]


def prose_review_counts(conn: sqlite3.Connection) -> dict:
    rows = prose_review_list(conn)
    counts = {name: 0 for name in PROSE_CLASSES}
    for row in rows:
        counts[row["classification"]] = counts.get(row["classification"], 0) + 1
    return {"total": len(rows), "classified": sum(1 for r in rows if r["reviewed"]),
            "unaccounted": sum(1 for r in rows
                              if not r["reviewed"] or r["classification"] not in PROSE_CLASSES),
            "by_classification": counts}


def duplicate_review_upsert(conn: sqlite3.Connection, review: dict) -> None:
    conn.execute(
        "INSERT INTO duplicate_review(requirement_id, base_id, verdict, rationale, "
        "final_id, reviewed) VALUES(?, ?, ?, ?, ?, ?) "
        "ON CONFLICT(requirement_id) DO UPDATE SET base_id=excluded.base_id, "
        "verdict=excluded.verdict, rationale=excluded.rationale, "
        "final_id=excluded.final_id, reviewed=excluded.reviewed",
        (review["requirement_id"], review["base_id"], review["verdict"],
         review["rationale"], review["final_id"], 1 if review.get("reviewed", True) else 0))


def duplicate_review_list(conn: sqlite3.Connection) -> list[dict]:
    return [dict(r) for r in conn.execute(
        "SELECT * FROM duplicate_review ORDER BY requirement_id").fetchall()]


def duplicate_review_counts(conn: sqlite3.Connection) -> dict:
    rows = duplicate_review_list(conn)
    verdicts: dict[str, int] = {}
    for row in rows:
        verdicts[row["verdict"]] = verdicts.get(row["verdict"], 0) + 1
    return {"total": len(rows), "reviewed": sum(1 for r in rows if r["reviewed"]),
            "verdicts": verdicts}


def attempt_restore(conn: sqlite3.Connection, attempt: dict) -> None:
    """Recreate an attempt row from a deterministic ledger export."""
    closed = bool(attempt.get("closed"))
    stamp = "restored"
    conn.execute(
        "INSERT INTO attempts(requirement_id, attempt_no, start_revision, end_revision, "
        "action, result, tests, evidence, remaining, blocker, next_action, opened_at, "
        "closed_at) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        (attempt["requirement_id"], int(attempt["attempt_no"]),
         attempt.get("start_revision", ""), attempt.get("end_revision", ""),
         attempt.get("action", ""), attempt.get("result", ""), attempt.get("tests", ""),
         json.dumps(attempt.get("evidence") or [], ensure_ascii=False),
         attempt.get("remaining", ""), attempt.get("blocker", ""),
         attempt.get("next_action", ""), stamp, stamp if closed else ""))


def summary_counts(conn: sqlite3.Connection, include_removed: bool = False) -> dict:
    items = list_requirements(conn, include_removed=include_removed)
    counts = {status: 0 for status in STATUSES}
    by_kind: dict[str, int] = {}
    by_checkbox: dict[str, int] = {}
    for item in items:
        counts[item["status"]] = counts.get(item["status"], 0) + 1
        by_kind[item["kind"]] = by_kind.get(item["kind"], 0) + 1
        if item["kind"] == "checkbox":
            key = item["checkbox"] or "?"
            by_checkbox[key] = by_checkbox.get(key, 0) + 1
    total = len(items)
    audited = sum(1 for item in items if item.get("audited"))
    return {"total": total, "audited": audited,
            "unaudited": total - audited, "by_kind": by_kind,
            "by_checkbox": by_checkbox, "statuses": counts}


def historical_counts(conn: sqlite3.Connection) -> dict:
    rows = list_requirements(conn, include_removed=True)
    x_items = [i for i in rows if i["kind"] == "checkbox" and i["checkbox"] == "x"]
    current = [i for i in x_items if not i["removed"]]
    dispositions: dict[str, int] = {}
    for item in x_items:
        key = item.get("disposition") or item["status"]
        dispositions[key] = dispositions.get(key, 0) + 1
    verified = sum(1 for i in current if i.get("acceptance_verified"))
    located = sum(1 for i in current if i.get("evidence_located"))
    return {
        "total_x": len(x_items),
        "current_x": len(current),
        "HISTORICALLY_MARKED_COMPLETE": len(current),
        "SUPPORTING_EVIDENCE_LOCATED": located,
        "ACCEPTANCE_CRITERIA_VERIFIED": verified,
        "unverified": len(current) - verified,
        "dispositions": dispositions,
        "removed_x": sum(1 for i in x_items if i["removed"]),
    }


def consistency_check(conn: sqlite3.Connection) -> list[dict]:
    """Administrative inconsistencies.  A non-empty list is a defect."""
    issues: list[dict] = []
    items = list_requirements(conn, include_removed=True)
    by_id = {i["id"]: i for i in items}
    reviewed_duplicates = {row["requirement_id"] for row in conn.execute(
        "SELECT requirement_id FROM duplicate_review WHERE reviewed = 1").fetchall()}
    orders: dict[int, str] = {}
    for item in items:
        iid = item["id"]
        if item["status"] not in STATUSES:
            issues.append({"code": "unknown_status", "id": iid, "detail": item["status"]})
        if item["status"] == "completed_with_evidence" and not item.get("acceptance_verified"):
            issues.append({"code": "completed_without_acceptance_verification", "id": iid,
                           "detail": "status is completed but acceptance was not verified"})
        if item["status"] == "duplicate" and not item["duplicate_of"]:
            issues.append({"code": "duplicate_without_target", "id": iid,
                           "detail": "duplicate_of is empty"})
        if item["status"] == "duplicate" and item["duplicate_of"] not in by_id:
            issues.append({"code": "duplicate_target_missing", "id": iid,
                           "detail": item["duplicate_of"]})
        if item["status"] == "duplicate" and iid not in reviewed_duplicates:
            issues.append({"code": "duplicate_without_review", "id": iid,
                           "detail": "no recorded duplicate decision"})
        if item["status"] == "blocked" and not item["blocker"]:
            issues.append({"code": "blocked_without_blocker", "id": iid,
                           "detail": "blocker is empty"})
        if item.get("audited") and (not item.get("audit_note")
                                    or item.get("disposition") == "unaudited"):
            issues.append({"code": "audited_without_disposition", "id": iid,
                           "detail": "audited item lacks a note or disposition"})
        if (item["kind"] == "checkbox" and item["checkbox"] == "x"
                and item["disposition"] not in ("completed_with_evidence",
                                                "historically_complete_unverified",
                                                "duplicate")):
            issues.append({"code": "historical_without_disposition", "id": iid,
                           "detail": item["disposition"]})
        if item.get("acceptance_verified") and not item.get("audited"):
            issues.append({"code": "verification_without_audit", "id": iid,
                           "detail": "acceptance_verified without an audit record"})
        if item["parent_id"] and item["parent_id"] not in by_id:
            issues.append({"code": "parent_missing", "id": iid, "detail": item["parent_id"]})
        if not item["removed"]:
            if item["document_order"] in orders:
                issues.append({"code": "duplicate_order", "id": iid,
                               "detail": str(item["document_order"])})
            orders[item["document_order"]] = iid
    if orders and sorted(orders) != list(range(len(orders))):
        issues.append({"code": "order_gaps", "id": "-", "detail": "document_order not contiguous"})
    return issues
