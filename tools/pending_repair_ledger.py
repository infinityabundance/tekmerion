#!/usr/bin/env python3
"""Pending-repair ledger for the unbound accepted rows (T11.119.5).

This tool is a deterministic, fail-closed **pending-repair ledger and repair
planner** over the rows already admitted to the official coverage ledger whose
committed answer artefacts use unbound proof-local identifiers.

Inputs (all committed files, read-only):

* ``research/axis-a/coverage.csv`` — the official ledger; its
  ``official_accepted`` rows define the row universe and are never edited here;
* ``research/axis-a/answer-self-containment.json`` — the committed scanner
  report, cross-checked against a live scan of every pending answer artefact
  with ``tools/answer_self_containment.py``;
* ``research/axis-a/observations/<arch>__<base>__<theorem>/answer.fed`` and
  ``statement.txt`` — the committed answer/query bytes (hashes, sizes and
  identifier lines only; answer text is never copied into the report);
* ``research/axis-a/self-containment-admission-status.json`` — the committed
  strict status used to cross-check ``pending_repair_unbound`` /
  ``strict_admission_eligible = false``;
* ``research/axis-a/evidence-refusals.csv`` — committed helper metadata
  (helper kind, defining file, defining commit, class, sealed-boundary reason);
  the defining proof files named there are **not** read;
* ``src/tools/emit.rs`` and ``src/tools/shift_ir.rs`` — read-only emitter
  source scan for candidate template/emitter origin lines.

No file under ``.bench``, ``*/proofs/*``, ``*/ml_files`` or
``*/toplevel-thms`` is read.  No network, cargo, OCaml, HOL or kernel command
runs.  The tool never edits an ``answer.fed`` file, ``coverage.csv`` or any
committed evidence ledger; ``--write`` only writes the two report files.

The tool asserts the pending-repair shape derived from the committed inputs:
**33 rows / 12 distinct unbound identifiers / 37 occurrences**, with
``mmlemma`` in **3** rows and ``swlemma`` in **5** rows.  Any disagreement
between the ledger, scanner report, live scanner, strict status report,
evidence-refusals manifest or answer bytes fails closed.

Repair path (planned/checked, not applied)
------------------------------------------
The sanctioned repair path is:

1. change the emitter/template source (``src/tools/emit.rs`` /
   ``src/tools/shift_ir.rs``) so the generated answer defines or derives the
   helper from allowed library primitives instead of citing a proof-local name
   (this is a ``src/**`` change requiring identity/refreeze and a fresh
   emission);
2. regenerate the answer with the sanctioned emitter/tooling;
3. run the official evaluator and the dependency-closed/sealed replay and
   admission tooling on the new bytes;
4. update accepted evidence/coverage only through the sanctioned admission
   workflow, never by raw editing.

``refuse_raw_mutation(path)`` and ``verify_dry_run_plan(root, ledger)`` refuse
raw edits to ``answer.fed``/``coverage.csv``; ``require_sanctioned_repair``
refuses to mark a pending row repaired/self-contained without complete
sanctioned evidence.  The actual template change/regeneration is blocked in
this task by the consulted-proof-derived templates and the ``src/**``
identity/refreeze protocol; the report states those blockers explicitly.

Usage::

    python3 tools/pending_repair_ledger.py            # print summary
    python3 tools/pending_repair_ledger.py --write    # write JSON + Markdown
    python3 tools/pending_repair_ledger.py --check    # verify committed report
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import answer_self_containment as asc  # noqa: E402

COVERAGE_REL = "research/axis-a/coverage.csv"
SCANNER_REPORT_REL = "research/axis-a/answer-self-containment.json"
ALLOWLIST_REL = "tools/answer_self_containment_allowlist.json"
STATUS_REPORT_REL = "research/axis-a/self-containment-admission-status.json"
EVIDENCE_REFUSALS_REL = "research/axis-a/evidence-refusals.csv"
EMIT_RS_REL = "src/tools/emit.rs"
SHIFT_IR_REL = "src/tools/shift_ir.rs"
PROVENANCE_SOURCES = (EMIT_RS_REL, SHIFT_IR_REL)
OBSERVATIONS_REL = "research/axis-a/observations"
REPORT_JSON_REL = "research/axis-a/self-containment-pending-repair.json"
REPORT_MD_REL = "research/axis-a/self-containment-pending-repair.md"

SCHEMA = "tekmerion.self-containment-pending-repair.v1"
SCANNER_SCHEMA = "tekmerion.answer-self-containment.v1"
STATUS_SCHEMA = "tekmerion.self-containment-admission-status.v1"

CLASS_PENDING = "pending_repair_unbound"
REPAIR_STATUS_PENDING = "pending_repair"
STRICT_STATUS_PENDING = "pending_repair_unbound"
STRICT_ELIGIBLE = False

EXPECTED_PENDING_ROWS = 33
EXPECTED_DISTINCT_NAMES = 12
EXPECTED_OCCURRENCES = 37
EXPECTED_NAME_ROW_COUNTS = {"mmlemma": 3, "swlemma": 5}

FORBIDDEN_READ_PARTS = (
    "/.bench/",
    "/proofs/",
    "/ml_files/",
    "/toplevel-thms/",
)

# Paths this tool must never write (or be asked to write) as reports.
PROTECTED_WRITE_PATTERNS = (
    COVERAGE_REL,
    SCANNER_REPORT_REL,
    ALLOWLIST_REL,
    STATUS_REPORT_REL,
    EVIDENCE_REFUSALS_REL,
    EMIT_RS_REL,
    SHIFT_IR_REL,
    OBSERVATIONS_REL,
)

# Provenance facts already recorded in committed receipts/decisions.  No proof
# file is opened to obtain them.
KNOWN_EMITTER_HISTORY = {
    "mmlemma": {
        "initial_emitter_commit": "8c05be4fff0e012021e4432d9111e61ca76086d4",
        "initial_emitter_lines": [5344, 5450],
        "current_template_status": (
            "referenced without local definition in the ARM p384 montmul/montsqr/"
            "almost templates; the x86 templates and the shift-cancel generator "
            "emit a local definition"
        ),
        "evidence_refs": [
            "research/receipts/xcii747-answer-self-containment-audit.md",
            "research/decisions/0015-answer-self-containment-audit.md",
        ],
    },
    "swlemma": {
        "initial_emitter_commit": "c91ba8fb8911bd953bd6333cc1927d1f4157235a",
        "initial_emitter_lines": [6477, 6606],
        "current_template_status": (
            "referenced without local definition in the x86 p384 montmul/montsqr/"
            "almost/mulx templates; the shift-cancel generator emits a local "
            "WORD_RULE definition"
        ),
        "evidence_refs": [
            "research/receipts/xcii747-answer-self-containment-audit.md",
            "research/decisions/0015-answer-self-containment-audit.md",
        ],
    },
}

REQUIRED_REFUSAL_COLUMNS = (
    "task",
    "arch",
    "target",
    "helper",
    "helper_kind",
    "defining_file",
    "defining_commit",
    "class",
    "disposition",
    "sealed_boundary_reason",
)

REPAIR_EVIDENCE_KEYS = (
    "emitter_commit",
    "emission_receipt",
    "evaluator_verdict",
    "evaluator_receipt",
    "sealed_replay_receipt",
    "admission_channel",
    "admission_receipt",
    "new_answer_sha256",
    "live_scanner_status",
)


class LedgerError(RuntimeError):
    """Input, schema, count or provenance disagreement; fail closed."""


class RawMutationRefused(RuntimeError):
    """A raw answer/ledger mutation or an unsanctioned repair was refused."""


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _is_hex64(value: object) -> bool:
    if not isinstance(value, str) or len(value) != 64:
        return False
    return all(ch in "0123456789abcdef" for ch in value.lower())


def _assert_safe_read_path(path: Path) -> None:
    posix = "/" + path.as_posix().replace("\\", "/")
    for part in FORBIDDEN_READ_PARTS:
        if part in posix:
            raise LedgerError(f"forbidden proof/bench source path: {path}")


def _assert_required_readable(root: Path, rel: str, label: str) -> Path:
    path = root / rel
    _assert_safe_read_path(path)
    if not path.is_file():
        raise LedgerError(f"{label} missing: {rel}")
    return path


def _parse_task(task: str) -> tuple[str, str, str]:
    parts = task.split(".")
    if len(parts) != 3 or not all(parts):
        raise LedgerError(f"malformed task id: {task!r}")
    arch, base, theorem = parts
    return arch, base, theorem


def _observation_paths(task: str) -> tuple[str, str]:
    arch, base, theorem = _parse_task(task)
    d = f"{OBSERVATIONS_REL}/{arch}__{base}__{theorem}"
    return f"{d}/answer.fed", f"{d}/statement.txt"


def _declaration_symbols(lines: list[str]) -> list[dict]:
    """Top-level Rust ``const``/``fn`` declarations with line spans."""
    decls: list[dict] = []
    pattern = re.compile(
        r"^(?:pub(?:\([^)]*\))?\s+)?(const|fn)\s+([A-Za-z0-9_]+)"
    )
    for line_no, line in enumerate(lines, 1):
        m = pattern.match(line)
        if m:
            decls.append(
                {
                    "line": line_no,
                    "kind": m.group(1),
                    "symbol": m.group(2),
                }
            )
    for idx, decl in enumerate(decls):
        decl["end_line"] = (
            decls[idx + 1]["line"] - 1 if idx + 1 < len(decls) else len(lines)
        )
    return decls


def _load_source_indexes(root: Path) -> dict[str, dict]:
    indexes: dict[str, dict] = {}
    for rel in PROVENANCE_SOURCES:
        path = _assert_required_readable(root, rel, "emitter source")
        text = path.read_text(encoding="utf-8")
        lines = text.splitlines()
        indexes[rel] = {
            "lines": lines,
            "symbols": _declaration_symbols(lines),
            "sha256": sha256_file(path),
        }
    return indexes


def _enclosing_symbol(index: dict, line_no: int) -> dict | None:
    for sym in index["symbols"]:
        if sym["line"] <= line_no <= sym["end_line"]:
            return sym
    return None


def _find_symbol(index: dict, symbol: str) -> dict | None:
    for sym in index["symbols"]:
        if sym["symbol"] == symbol:
            return sym
    return None


def _literal_origins(name: str, indexes: dict[str, dict]) -> list[dict]:
    """Template/emitter symbols that literally reference ``name`` in code."""
    pattern = re.compile(r"\b" + re.escape(name) + r"\b")
    found: dict[tuple, dict] = {}
    for rel, index in indexes.items():
        for line_no, line in enumerate(index["lines"], 1):
            if line.lstrip().startswith("//"):
                continue
            if not pattern.search(line):
                continue
            sym = _enclosing_symbol(index, line_no)
            if sym is None:
                continue
            key = (rel, sym["kind"], sym["symbol"], sym["line"], sym["end_line"])
            entry = found.get(key)
            if entry is None:
                entry = {
                    "source": rel,
                    "kind": sym["kind"],
                    "symbol": sym["symbol"],
                    "declaration_line": sym["line"],
                    "declaration_end_line": sym["end_line"],
                    "occurrence_lines": [],
                    "origin_type": "literal_template_reference",
                }
                found[key] = entry
            entry["occurrence_lines"].append(line_no)
    origins = list(found.values())
    for origin in origins:
        origin["occurrence_lines"] = sorted(set(origin["occurrence_lines"]))
    origins.sort(
        key=lambda o: (
            o["source"],
            o["declaration_line"],
            o["symbol"],
            o["kind"],
        )
    )
    return origins


def _dynamic_origins(name: str, indexes: dict[str, dict]) -> list[dict]:
    """Dynamic ``byte_order_core_name`` origins for the derived byte-order rows."""
    m = re.fullmatch(r"BIGNUM_(FROMBEBYTES|FROMLEBYTES)_(\d+)_CORRECT", name)
    if not m:
        return []
    prefix, limbs = m.group(1), m.group(2)
    index = indexes.get(EMIT_RS_REL)
    if index is None:
        return []
    core = _find_symbol(index, "byte_order_core_name")
    derive = _find_symbol(index, "byte_order_derive")
    if core is None or derive is None:
        return []
    core_lines = index["lines"][core["line"] - 1 : core["end_line"]]
    has_format = any("BIGNUM_{prefix}_{limbs}_CORRECT" in line for line in core_lines)
    has_prefix = any(f'"{prefix}"' in line for line in core_lines)
    if not (has_format and has_prefix):
        return []
    core_occ = [
        line_no
        for line_no in range(core["line"], core["end_line"] + 1)
        if "BIGNUM_{prefix}" in index["lines"][line_no - 1]
        or f'"{prefix}"' in index["lines"][line_no - 1]
    ]
    derive_occ = [
        line_no
        for line_no in range(derive["line"], derive["end_line"] + 1)
        if "byte_order_core_name(" in index["lines"][line_no - 1]
    ]
    if not derive_occ:
        return []
    construction = f"BIGNUM_{prefix}_{limbs}_CORRECT"
    return [
        {
            "source": EMIT_RS_REL,
            "kind": core["kind"],
            "symbol": core["symbol"],
            "declaration_line": core["line"],
            "declaration_end_line": core["end_line"],
            "occurrence_lines": sorted(set(core_occ)),
            "origin_type": "dynamic_template_construction",
            "dynamic_construction": construction,
        },
        {
            "source": EMIT_RS_REL,
            "kind": derive["kind"],
            "symbol": derive["symbol"],
            "declaration_line": derive["line"],
            "declaration_end_line": derive["end_line"],
            "occurrence_lines": sorted(set(derive_occ)),
            "origin_type": "dynamic_template_construction",
            "dynamic_construction": construction,
        },
    ]


def _origin_sort_key(origin: dict) -> tuple:
    return (
        origin["source"],
        origin["declaration_line"],
        origin["symbol"],
        origin["kind"],
        tuple(origin.get("occurrence_lines", [])),
    )


def _name_origins(name: str, indexes: dict[str, dict]) -> list[dict]:
    origins = _literal_origins(name, indexes) + _dynamic_origins(name, indexes)
    # De-duplicate on the full origin identity.
    dedup: dict[tuple, dict] = {}
    for origin in origins:
        key = (
            origin["source"],
            origin["kind"],
            origin["symbol"],
            origin["declaration_line"],
            tuple(origin["occurrence_lines"]),
            origin.get("origin_type"),
        )
        dedup[key] = origin
    result = sorted(dedup.values(), key=_origin_sort_key)
    if not result:
        raise LedgerError(
            f"no emitter/template provenance origin found for unbound identifier {name!r}"
        )
    return result


def _score_origin(index: dict, origin: dict, answer_text: str) -> int:
    lines = index["lines"][origin["declaration_line"] - 1 : origin["declaration_end_line"]]
    score = 0
    for line in lines:
        stripped = line.strip()
        if len(stripped) >= 15 and stripped in answer_text:
            score += 1
    return score


def _select_row_origin(
    name: str,
    origins: list[dict],
    indexes: dict[str, dict],
    answer_text: str,
) -> tuple[dict, int]:
    scored = []
    for origin in origins:
        index = indexes[origin["source"]]
        scored.append((_score_origin(index, origin, answer_text), origin))
    best_score = max(score for score, _ in scored)
    top = [origin for score, origin in scored if score == best_score]
    if best_score == 0 and len(origin_list_for_symbols(top)) > 1:
        # Dynamic constructions (e.g. byte_order_core_name + byte_order_derive)
        # share a construction with no verbatim answer lines.  Prefer the single
        # candidate whose source calls another candidate symbol (the emitter
        # site that cites the constructed theorem).
        if all(
            o.get("origin_type") == "dynamic_template_construction" for o in top
        ):
            callers = []
            for origin in top:
                index = indexes[origin["source"]]
                span = index["lines"][
                    origin["declaration_line"] - 1 : origin["declaration_end_line"]
                ]
                others = {
                    other["symbol"] for other in top if other is not origin
                }
                if any(
                    f"{other}(" in line for line in span for other in others
                ):
                    callers.append(origin)
            if len(callers) == 1:
                top = callers
        if len(origin_list_for_symbols(top)) > 1:
            # Unique candidate functions (e.g. word_newton_tactic with
            # placeholder-heavy format text) are still safe; multiple zero-score
            # candidates are an ambiguous template mapping and fail closed.
            raise LedgerError(
                f"ambiguous template origin for {name!r}: multiple candidates "
                f"with zero answer overlap: "
                + ", ".join(sorted(f"{o['source']}:{o['symbol']}" for o in top))
            )
    top.sort(key=_origin_sort_key)
    chosen = top[0]
    chosen_score = best_score
    return chosen, chosen_score


def origin_list_for_symbols(origins: list[dict]) -> list[str]:
    return sorted(
        {f"{o['source']}:{o['symbol']}@{o['declaration_line']}" for o in origins}
    )


def _identifier_occurrence_lines(
    answer_text: str, names: set[str]
) -> dict[str, list[int]]:
    """Line numbers of each unbound identifier in stripped OCaml answer code."""
    code = asc.strip_ocaml_surface(answer_text)
    lines: dict[str, list[int]] = {name: [] for name in names}
    for match in asc.IDENT.finditer(code):
        token = match.group(0)
        if token in lines:
            lines[token].append(code.count("\n", 0, match.start()) + 1)
    return lines


def _load_coverage(root: Path) -> tuple[list[dict], int, str]:
    path = _assert_required_readable(root, COVERAGE_REL, "coverage ledger")
    coverage_sha = sha256_file(path)
    with path.open(newline="", encoding="utf-8") as handle:
        rows = list(csv.DictReader(handle))
    accepted = [row for row in rows if row.get("status") == "official_accepted"]
    tasks = [row["task"] for row in accepted]
    if len(tasks) != len(set(tasks)):
        raise LedgerError("duplicate official_accepted task in coverage ledger")
    return accepted, len(rows), coverage_sha


def _load_scanner_report(
    root: Path, coverage_sha: str, allowlist_sha: str
) -> dict:
    path = _assert_required_readable(root, SCANNER_REPORT_REL, "scanner report")
    try:
        report = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise LedgerError(f"scanner report unreadable: {exc}") from exc
    if not isinstance(report, dict):
        raise LedgerError("scanner report is not an object")
    if report.get("schema") != SCANNER_SCHEMA:
        raise LedgerError(
            f"scanner report schema {report.get('schema')!r} != {SCANNER_SCHEMA!r}"
        )
    if report.get("coverage_sha256") != coverage_sha:
        raise LedgerError(
            "scanner report coverage_sha256 disagrees with committed coverage.csv"
        )
    if report.get("allowlist_sha256") != allowlist_sha:
        raise LedgerError(
            "scanner report allowlist_sha256 disagrees with committed allowlist"
        )
    rows = report.get("rows")
    if not isinstance(rows, list) or not rows:
        raise LedgerError("scanner report rows is not a non-empty list")
    return report


def _load_status_report(
    root: Path, coverage_sha: str, scanner_sha: str
) -> dict:
    path = _assert_required_readable(root, STATUS_REPORT_REL, "strict status report")
    try:
        report = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise LedgerError(f"strict status report unreadable: {exc}") from exc
    if not isinstance(report, dict) or report.get("schema") != STATUS_SCHEMA:
        raise LedgerError("strict status report schema mismatch")
    if report.get("coverage_sha256") != coverage_sha:
        raise LedgerError("strict status report coverage_sha256 disagrees")
    if report.get("scanner_report_sha256") != scanner_sha:
        raise LedgerError("strict status report scanner_report_sha256 disagrees")
    rows = report.get("rows")
    if not isinstance(rows, list) or not rows:
        raise LedgerError("strict status report rows is not a non-empty list")
    return report


def _load_refusals(root: Path, pending_tasks: list[str]) -> dict[str, dict]:
    path = _assert_required_readable(
        root, EVIDENCE_REFUSALS_REL, "evidence-refusals manifest"
    )
    with path.open(newline="", encoding="utf-8") as handle:
        reader = csv.DictReader(handle)
        fieldnames = reader.fieldnames or []
        missing_cols = [c for c in REQUIRED_REFUSAL_COLUMNS if c not in fieldnames]
        if missing_cols:
            raise LedgerError(
                "evidence-refusals.csv missing columns: " + ", ".join(missing_cols)
            )
        rows = list(reader)
    by_task: dict[str, dict] = {}
    for row in rows:
        task = row.get("task") or ""
        if not task:
            raise LedgerError("evidence-refusals.csv has a row without task")
        if task in by_task:
            raise LedgerError(f"evidence-refusals.csv duplicate task {task}")
        by_task[task] = row
    if set(by_task) != set(pending_tasks):
        missing = sorted(set(pending_tasks) - set(by_task))
        extra = sorted(set(by_task) - set(pending_tasks))
        raise LedgerError(
            "evidence-refusals.csv tasks disagree with pending rows"
            + (f"; missing={missing[:5]}" if missing else "")
            + (f"; extra={extra[:5]}" if extra else "")
        )
    return by_task


def _unbound_names_from_row(row: dict, task: str) -> list[dict]:
    items = row.get("unbound_identifiers")
    if not isinstance(items, list):
        raise LedgerError(f"{task}: unbound_identifiers is not a list")
    names = []
    seen = set()
    for item in items:
        if not isinstance(item, dict):
            raise LedgerError(f"{task}: unbound identifier entry is not an object")
        name = item.get("name")
        if not isinstance(name, str) or not name:
            raise LedgerError(f"{task}: unbound identifier has no name")
        if name in seen:
            raise LedgerError(f"{task}: duplicate unbound identifier {name!r}")
        seen.add(name)
        occ = item.get("occurrences")
        if not isinstance(occ, int) or occ <= 0:
            raise LedgerError(f"{task}: bad occurrences for {name!r}")
        first_line = item.get("first_line")
        if not isinstance(first_line, int) or first_line <= 0:
            raise LedgerError(f"{task}: bad first_line for {name!r}")
        names.append(
            {
                "name": name,
                "occurrences": occ,
                "first_line": first_line,
            }
        )
    names.sort(key=lambda item: item["name"])
    recorded = row.get("unbound_count")
    if recorded is not None and recorded != len(names):
        raise LedgerError(
            f"{task}: unbound_count={recorded} disagrees with {len(names)} entries"
        )
    return names


def _repair_strategy(name: str) -> dict:
    """Name-level sanctioned repair classification (no row list hard-coded)."""
    if re.fullmatch(r"BIGNUM_(FROMBEBYTES|FROMLEBYTES)_\d+_CORRECT", name):
        return {
            "change_class": "inline_derived_from_bytes_core",
            "summary": (
                "Extend the derived byte-order emitter so it generates and inlines "
                "the from-bytes core theorem from allowed library primitives instead "
                "of citing the sibling routine's upstream *_CORRECT theorem; do not "
                "copy upstream proof text. The committed receipt XCII.364 §11.3 "
                "classifies these rows as human-proof-dependent and recoverable by "
                "own construction through the structural byte-order route."
            ),
            "recoverable_by_own_construction": True,
            "blocker_codes": [
                "template-ported-from-consulted-proof",
                "src-change-requires-identity-refreeze-new-emission",
            ],
            "evidence_refs": [
                "research/receipts/xcii364-bound-adjudication.md#11.3",
                "research/receipts/xcii33-byte-order.md",
            ],
        }
    if name == "mmlemma":
        return {
            "change_class": "define_or_derive_proof_local_helper",
            "summary": (
                "Define mmlemma locally in the matched ARM template (or derive the "
                "needed congruence from allowed library primitives) instead of "
                "assuming a benchmark-preamble binding. The x86 templates and the "
                "shift-cancel generator already emit local definitions; the ARM "
                "montmul/montsqr/almost templates do not."
            ),
            "recoverable_by_own_construction": True,
            "blocker_codes": [
                "template-ported-from-consulted-proof",
                "src-change-requires-identity-refreeze-new-emission",
            ],
            "evidence_refs": [
                "research/receipts/xcii747-answer-self-containment-audit.md",
                "research/decisions/0015-answer-self-containment-audit.md",
                "research/receipts/xcii364-bound-adjudication.md#10.4",
            ],
        }
    if name == "swlemma":
        return {
            "change_class": "define_or_derive_proof_local_helper",
            "summary": (
                "Define swlemma locally in the matched x86 template (as a WORD_RULE "
                "or from allowed library primitives) instead of assuming a "
                "benchmark-preamble binding; the shift-cancel generator already "
                "emits a local WORD_RULE definition."
            ),
            "recoverable_by_own_construction": True,
            "blocker_codes": [
                "template-ported-from-consulted-proof",
                "src-change-requires-identity-refreeze-new-emission",
            ],
            "evidence_refs": [
                "research/receipts/xcii747-answer-self-containment-audit.md",
                "research/decisions/0015-answer-self-containment-audit.md",
                "research/receipts/xcii364-bound-adjudication.md#10.4",
            ],
        }
    if name == "p256k1redlemma":
        return {
            "change_class": "define_or_derive_proof_local_helper",
            "summary": (
                "Define p256k1redlemma locally in the matched MODMUL_P256K1 "
                "template from allowed library primitives or replace its use with "
                "an allowed rewrite; the upstream helper is target-local."
            ),
            "recoverable_by_own_construction": True,
            "blocker_codes": [
                "template-ported-from-consulted-proof",
                "src-change-requires-identity-refreeze-new-emission",
            ],
            "evidence_refs": [
                "research/receipts/xcii364-bound-adjudication.md#10.4",
                "research/receipts/xcii16-compositional-modp.md",
            ],
        }
    if name == "BIGNUM_FROM_MEMORY_LT_P521":
        return {
            "change_class": "define_or_derive_proof_local_helper",
            "summary": (
                "Define BIGNUM_FROM_MEMORY_LT_P521 locally in the matched ARM "
                "MONT_P521 template from allowed library primitives (the x86 "
                "MONT_X86_P521 templates already define it locally)."
            ),
            "recoverable_by_own_construction": True,
            "blocker_codes": [
                "template-ported-from-consulted-proof",
                "src-change-requires-identity-refreeze-new-emission",
            ],
            "evidence_refs": [
                "research/receipts/xcii364-bound-adjudication.md#10.4",
                "research/receipts/xcii19-x86-montgomery.md",
            ],
        }
    if name == "WORD_NEGMODINV_SEED_LEMMA_16":
        return {
            "change_class": "define_or_derive_proof_local_helper",
            "summary": (
                "Define the mod-16 seed congruence locally in word_newton_tactic "
                "from allowed library primitives or replace its use; the helper is "
                "a prove in the target's own proof file."
            ),
            "recoverable_by_own_construction": True,
            "blocker_codes": [
                "template-ported-from-consulted-proof",
                "src-change-requires-identity-refreeze-new-emission",
            ],
            "evidence_refs": [
                "research/receipts/xcii364-bound-adjudication.md#10.4",
                "research/receipts/xcii35-word-functional.md",
            ],
        }
    if name == "ADK_36_TAC":
        return {
            "change_class": "replace_proof_local_tactic",
            "summary": (
                "Replace the target-local ADK_36_TAC close in the matched "
                "KARATSUBA template with allowed library primitives/certificates "
                "or a self-contained derivation; do not import or copy the upstream "
                "tactic."
            ),
            "recoverable_by_own_construction": True,
            "blocker_codes": [
                "template-ported-from-consulted-proof",
                "src-change-requires-identity-refreeze-new-emission",
            ],
            "evidence_refs": [
                "research/receipts/xcii364-bound-adjudication.md#10.4",
                "research/receipts/xcii14-karatsuba-3limb.md",
            ],
        }
    if name in ("lemma1", "lemma2"):
        return {
            "change_class": "define_or_derive_proof_local_helper",
            "summary": (
                f"Define/prove {name} locally in the matched shift_ir template "
                "from allowed library primitives or remove the dependency; the "
                "template is ported from the upstream shape proof."
            ),
            "recoverable_by_own_construction": True,
            "blocker_codes": [
                "template-ported-from-consulted-proof",
                "src-change-requires-identity-refreeze-new-emission",
            ],
            "evidence_refs": [
                "research/receipts/xcii364-bound-adjudication.md#10.4",
                "research/receipts/xcii65-shift-close.md",
            ],
        }
    return {
        "change_class": "unregistered_repair_strategy",
        "summary": (
            f"No sanctioned repair strategy is registered for {name!r}; derive a "
            "self-contained replacement from allowed primitives and record a "
            "decision before changing the emitter."
        ),
        "recoverable_by_own_construction": False,
        "blocker_codes": [
            "unregistered-identifier-strategy",
            "src-change-requires-identity-refreeze-new-emission",
        ],
        "evidence_refs": [
            "research/receipts/xcii364-bound-adjudication.md#10.4",
        ],
    }


def derive_ledger(root: Path | str = ROOT_DEFAULT) -> dict:
    """Derive the pending-repair ledger from committed inputs (fail closed)."""
    root = Path(root).resolve()
    accepted_rows, total_coverage_rows, coverage_sha = _load_coverage(root)
    accepted_tasks = [row["task"] for row in accepted_rows]
    accepted_by_task = {row["task"]: row for row in accepted_rows}

    allowlist_path = _assert_required_readable(
        root, ALLOWLIST_REL, "scanner allowlist"
    )
    allowlist_sha = sha256_file(allowlist_path)
    scanner_path = root / SCANNER_REPORT_REL
    scanner = _load_scanner_report(root, coverage_sha, allowlist_sha)
    scanner_sha = sha256_file(scanner_path)
    status = _load_status_report(root, coverage_sha, scanner_sha)
    indexes = _load_source_indexes(root)

    scanner_rows = scanner.get("rows")
    scanner_by_task: dict[str, dict] = {}
    for raw in scanner_rows:
        if not isinstance(raw, dict):
            raise LedgerError("scanner row is not an object")
        task = raw.get("task")
        if not isinstance(task, str) or not task:
            raise LedgerError("scanner row has no task")
        if task in scanner_by_task:
            raise LedgerError(f"duplicate scanner row for task {task}")
        scanner_by_task[task] = raw
    if set(scanner_by_task) != set(accepted_tasks):
        missing = sorted(set(accepted_tasks) - set(scanner_by_task))
        extra = sorted(set(scanner_by_task) - set(accepted_tasks))
        raise LedgerError(
            "scanner rows disagree with official_accepted rows"
            + (f"; missing={missing[:5]}" if missing else "")
            + (f"; extra={extra[:5]}" if extra else "")
        )

    # Pending rows are derived from the scanner report's unbound rows joined to
    # the official ledger; nothing is hard-coded as a row list.
    pending_scanner_rows = []
    for task in sorted(accepted_tasks):
        row = scanner_by_task[task]
        status_value = row.get("status")
        if status_value not in ("self_contained", "unbound"):
            raise LedgerError(f"{task}: unclassified scanner status {status_value!r}")
        if status_value == "unbound":
            pending_scanner_rows.append(row)
    pending_tasks = [row["task"] for row in pending_scanner_rows]
    if len(pending_tasks) != EXPECTED_PENDING_ROWS:
        raise LedgerError(
            f"pending repair rows = {len(pending_tasks)}, expected {EXPECTED_PENDING_ROWS}"
        )

    scanner_summary = scanner.get("summary")
    if not isinstance(scanner_summary, dict):
        raise LedgerError("scanner report summary is not an object")
    if scanner_summary.get("accepted_rows") != len(accepted_tasks):
        raise LedgerError("scanner summary accepted_rows disagrees with coverage")
    if scanner_summary.get("unbound_rows") != len(pending_tasks):
        raise LedgerError("scanner summary unbound_rows disagrees with derived rows")

    refusals_by_task = _load_refusals(root, pending_tasks)
    refusal_sha = sha256_file(root / EVIDENCE_REFUSALS_REL)
    status_by_task = {
        row.get("task"): row for row in status["rows"] if isinstance(row, dict)
    }

    try:
        library_symbols, _cfg = asc.load_allowlist(root)
    except asc.ScanError as exc:
        raise LedgerError(f"scanner allowlist unreadable: {exc}") from exc

    # Join scanner rows with live scanner + committed artifacts.
    rows_out: list[dict] = []
    name_tasks: dict[str, set[str]] = {}
    name_occ: dict[str, int] = {}
    total_occurrences = 0
    for scanner_row in pending_scanner_rows:
        task = scanner_row["task"]
        arch, base, theorem = _parse_task(task)
        expected_answer_rel, expected_query_rel = _observation_paths(task)
        if scanner_row.get("answer_path") != expected_answer_rel:
            raise LedgerError(
                f"{task}: scanner answer_path {scanner_row.get('answer_path')!r} "
                f"!= {expected_answer_rel!r}"
            )
        if scanner_row.get("query_path") != expected_query_rel:
            raise LedgerError(
                f"{task}: scanner query_path {scanner_row.get('query_path')!r} "
                f"!= {expected_query_rel!r}"
            )
        answer_path = root / expected_answer_rel
        query_path = root / expected_query_rel
        _assert_safe_read_path(answer_path)
        _assert_safe_read_path(query_path)
        if not answer_path.is_file() or not query_path.is_file():
            raise LedgerError(f"{task}: missing committed answer/query artefact")
        answer_bytes = answer_path.read_bytes()
        answer_sha = hashlib.sha256(answer_bytes).hexdigest()
        if scanner_row.get("answer_sha256") != answer_sha:
            raise LedgerError(f"{task}: scanner answer_sha256 disagrees with answer.fed")
        if scanner_row.get("answer_bytes") != len(answer_bytes):
            raise LedgerError(f"{task}: scanner answer_bytes disagrees with answer.fed")
        query_sha = sha256_file(query_path)
        if scanner_row.get("query_sha256") != query_sha:
            raise LedgerError(f"{task}: scanner query_sha256 disagrees with statement.txt")
        try:
            answer_text = answer_bytes.decode("utf-8")
            query_text = query_path.read_text(encoding="utf-8")
        except UnicodeDecodeError as exc:
            raise LedgerError(f"{task}: non-UTF8 answer/query: {exc}") from exc

        scanned = asc.scan_answer(task, answer_text, query_text, library_symbols)
        if scanned.get("prohibited_constructs"):
            raise LedgerError(
                f"{task}: prohibited constructs present: "
                + ",".join(scanned["prohibited_constructs"])
            )
        if scanned.get("status") != "unbound":
            raise LedgerError(
                f"{task}: live scanner status {scanned.get('status')!r} != 'unbound'"
            )
        scanner_items = _unbound_names_from_row(scanner_row, task)
        live_items = _unbound_names_from_row(scanned, task)
        if scanner_items != live_items:
            raise LedgerError(
                f"{task}: live scanner unbound identifiers disagree with committed report"
            )
        names = {item["name"] for item in scanner_items}
        occurrence_lines = _identifier_occurrence_lines(answer_text, names)
        unbound = []
        for item in scanner_items:
            name = item["name"]
            lines = occurrence_lines.get(name, [])
            if len(lines) != item["occurrences"]:
                raise LedgerError(
                    f"{task}: occurrence line count for {name!r} = {len(lines)}, "
                    f"expected {item['occurrences']}"
                )
            if not lines or lines[0] != item["first_line"]:
                raise LedgerError(
                    f"{task}: first_line for {name!r} disagrees with live scan"
                )
            unbound.append(
                {
                    "name": name,
                    "occurrences": item["occurrences"],
                    "first_line": item["first_line"],
                    "lines": lines,
                }
            )
        unbound.sort(key=lambda item: item["name"])

        status_row = status_by_task.get(task)
        if status_row is None:
            raise LedgerError(f"{task}: missing from strict status report")
        status_names = status_row.get("unbound_identifiers")
        if status_names != sorted(names):
            raise LedgerError(f"{task}: strict status unbound names disagree")
        if (
            status_row.get("classification") != CLASS_PENDING
            or status_row.get("status") != "unbound"
            or status_row.get("strict_admission_eligible") is not False
            or status_row.get("pending_repair") is not True
        ):
            raise LedgerError(
                f"{task}: strict status does not mark row pending_repair_unbound/ineligible"
            )

        refusal = refusals_by_task[task]
        coverage_row = accepted_by_task[task]
        rows_out.append(
            {
                "task": task,
                "arch": arch,
                "base": base,
                "theorem": theorem,
                "answer_path": expected_answer_rel,
                "answer_sha256": answer_sha,
                "answer_bytes": len(answer_bytes),
                "query_path": expected_query_rel,
                "query_sha256": query_sha,
                "unbound_identifiers": unbound,
                "unbound_count": len(unbound),
                "strict_status": STRICT_STATUS_PENDING,
                "classification": CLASS_PENDING,
                "strict_admission_eligible": STRICT_ELIGIBLE,
                "pending_repair": True,
                "repair_status": REPAIR_STATUS_PENDING,
                "repair_blocked": True,
                "coverage_row": {
                    "arch": coverage_row.get("arch"),
                    "op": coverage_row.get("op"),
                    "family": coverage_row.get("family"),
                    "status": coverage_row.get("status"),
                    "solver": coverage_row.get("solver"),
                    "provenance": coverage_row.get("provenance"),
                    "construction": coverage_row.get("construction"),
                },
                "evidence_refusal": {
                    "helper": refusal.get("helper"),
                    "helper_kind": refusal.get("helper_kind"),
                    "defining_file": refusal.get("defining_file"),
                    "defining_commit": refusal.get("defining_commit"),
                    "class": refusal.get("class"),
                    "disposition": refusal.get("disposition"),
                    "sealed_boundary_reason": refusal.get("sealed_boundary_reason"),
                    "source": (
                        f"{EVIDENCE_REFUSALS_REL} committed metadata; "
                        "defining proof file not read"
                    ),
                },
                "evidence_refs": sorted(
                    {
                        "research/axis-a/answer-self-containment.json",
                        "research/axis-a/coverage.csv",
                        "research/axis-a/evidence-refusals.csv",
                        "research/axis-a/self-containment-admission-status.json",
                        "research/receipts/xcii747-answer-self-containment-audit.md",
                        "research/receipts/xcii364-bound-adjudication.md",
                        "research/decisions/0015-answer-self-containment-audit.md",
                    }
                ),
                "_answer_text": answer_text,  # internal; stripped before output
            }
        )
        for item in unbound:
            name = item["name"]
            name_tasks.setdefault(name, set()).add(task)
            name_occ[name] = name_occ.get(name, 0) + item["occurrences"]
            total_occurrences += item["occurrences"]

    # Build provenance and repair plan per identifier.
    provenance_by_name: dict[str, dict] = {}
    for name in sorted(name_tasks):
        origins = _name_origins(name, indexes)
        tasks = sorted(name_tasks[name])
        helper_rows = [
            refusals_by_task[t] for t in tasks if refusals_by_task[t].get("helper") == name
        ]
        inherited_from = None
        if not helper_rows:
            candidates = [
                refusals_by_task[t] for t in tasks if refusals_by_task[t].get("helper")
            ]
            if candidates:
                inherited_from = candidates[0].get("helper")
                helper_rows = [
                    refusals_by_task[t]
                    for t in tasks
                    if refusals_by_task[t].get("helper") == inherited_from
                ]
        if helper_rows:
            upstream = {
                "helper_kind": sorted({r.get("helper_kind") or "" for r in helper_rows}),
                "defining_files": sorted({r.get("defining_file") or "" for r in helper_rows}),
                "defining_commits": sorted({r.get("defining_commit") or "" for r in helper_rows}),
                "class": sorted({r.get("class") or "" for r in helper_rows}),
                "dispositions": sorted({r.get("disposition") or "" for r in helper_rows}),
                "sealed_boundary_reasons": sorted(
                    {r.get("sealed_boundary_reason") or "" for r in helper_rows}
                ),
                "source": (
                    f"{EVIDENCE_REFUSALS_REL} committed metadata; "
                    "defining proof files not read"
                ),
                "receipt": "research/receipts/xcii364-bound-adjudication.md#10",
            }
            if inherited_from is not None:
                upstream["inherited_from_same_task_helper"] = inherited_from
                upstream["note"] = (
                    "not the recorded first-error helper; helper metadata inherited "
                    f"from the same task's recorded helper {inherited_from!r}"
                )
        else:
            upstream = {
                "note": "no committed evidence-refusals metadata for this identifier",
                "source": EVIDENCE_REFUSALS_REL,
            }
        known_history = KNOWN_EMITTER_HISTORY.get(name)
        if known_history is None:
            known_history = {
                "note": (
                    "initial emitter introduction commit is not traced in the "
                    "existing receipts/decisions; current emitter source lines are "
                    "recorded in emitter_origins"
                )
            }
        strategy = _repair_strategy(name)
        provenance_by_name[name] = {
            "identifier": name,
            "rows": len(tasks),
            "occurrences": name_occ[name],
            "tasks": tasks,
            "upstream_helper": upstream,
            "known_emitter_history": known_history,
            "emitter_origins": origins,
            "repair_strategy": strategy,
        }

    # Per-row provenance/template matching and required changes.
    template_groups: dict[str, dict] = {}
    rows_final: list[dict] = []
    for row in rows_out:
        answer_text = row.pop("_answer_text")
        required_changes = []
        for item in row["unbound_identifiers"]:
            name = item["name"]
            provenance = provenance_by_name[name]
            chosen, match_score = _select_row_origin(
                name, provenance["emitter_origins"], indexes, answer_text
            )
            strategy = provenance["repair_strategy"]
            template_key = f"{chosen['source']}:{chosen['symbol']}"
            change = {
                "identifier": name,
                "change_class": strategy["change_class"],
                "template_source": chosen["source"],
                "template_symbol": chosen["symbol"],
                "template_kind": chosen["kind"],
                "template_declaration_line": chosen["declaration_line"],
                "template_declaration_end_line": chosen["declaration_end_line"],
                "name_occurrence_lines_in_template": chosen["occurrence_lines"],
                "answer_overlap_match_lines": match_score,
                "shared_template_key": template_key,
                "summary": strategy["summary"],
                "recoverable_by_own_construction": strategy[
                    "recoverable_by_own_construction"
                ],
                "blocker_codes": list(strategy["blocker_codes"]),
                "evidence_refs": list(strategy["evidence_refs"]),
                "candidate_emitter_origins": [
                    f"{o['source']}:{o['symbol']}@{o['declaration_line']}"
                    for o in provenance["emitter_origins"]
                ],
                "known_emitter_history": provenance["known_emitter_history"],
                "upstream_helper": provenance["upstream_helper"],
            }
            required_changes.append(change)
            group = template_groups.get(template_key)
            if group is None:
                group = {
                    "template_key": template_key,
                    "source": chosen["source"],
                    "symbol": chosen["symbol"],
                    "kind": chosen["kind"],
                    "declaration_line": chosen["declaration_line"],
                    "declaration_end_line": chosen["declaration_end_line"],
                    "identifiers": set(),
                    "tasks": set(),
                    "change_classes": set(),
                    "blocker_codes": set(),
                    "repair_summaries": set(),
                }
                template_groups[template_key] = group
            group["identifiers"].add(name)
            group["tasks"].add(row["task"])
            group["change_classes"].add(strategy["change_class"])
            group["blocker_codes"].update(strategy["blocker_codes"])
            group["repair_summaries"].add(strategy["summary"])

        row["required_template_changes"] = required_changes
        row["template_symbols"] = sorted(
            {change["template_symbol"] for change in required_changes}
        )
        row["blocker_codes"] = sorted(
            {
                code
                for change in required_changes
                for code in change["blocker_codes"]
            }
        )
        rows_final.append(row)

    # Name and template group summaries.
    name_groups = {}
    for name in sorted(name_tasks):
        provenance = provenance_by_name[name]
        name_groups[name] = {
            "rows": len(name_tasks[name]),
            "occurrences": name_occ[name],
            "tasks": sorted(name_tasks[name]),
            "change_classes": sorted(
                {provenance["repair_strategy"]["change_class"]}
            ),
            "emitter_origins": [
                f"{o['source']}:{o['symbol']}@{o['declaration_line']}"
                for o in provenance["emitter_origins"]
            ],
        }

    template_groups_list = []
    for key in sorted(template_groups):
        group = template_groups[key]
        template_groups_list.append(
            {
                "template_key": group["template_key"],
                "source": group["source"],
                "symbol": group["symbol"],
                "kind": group["kind"],
                "declaration_line": group["declaration_line"],
                "declaration_end_line": group["declaration_end_line"],
                "identifiers": sorted(group["identifiers"]),
                "tasks": sorted(group["tasks"]),
                "row_count": len(group["tasks"]),
                "change_classes": sorted(group["change_classes"]),
                "blocker_codes": sorted(group["blocker_codes"]),
                "repair_summaries": sorted(group["repair_summaries"]),
            }
        )

    distinct_names = len(provenance_by_name)
    if distinct_names != EXPECTED_DISTINCT_NAMES:
        raise LedgerError(
            f"distinct unbound identifiers = {distinct_names}, "
            f"expected {EXPECTED_DISTINCT_NAMES}"
        )
    if total_occurrences != EXPECTED_OCCURRENCES:
        raise LedgerError(
            f"unbound occurrences = {total_occurrences}, "
            f"expected {EXPECTED_OCCURRENCES}"
        )
    for name, expected_rows in sorted(EXPECTED_NAME_ROW_COUNTS.items()):
        actual = len(name_tasks.get(name, set()))
        if actual != expected_rows:
            raise LedgerError(
                f"unbound identifier {name!r} rows = {actual}, expected {expected_rows}"
            )
    if len(rows_final) != EXPECTED_PENDING_ROWS:
        raise LedgerError(
            f"pending repair rows = {len(rows_final)}, expected {EXPECTED_PENDING_ROWS}"
        )

    # Cross-check scanner summary against derived name/occurrence totals.
    if scanner_summary.get("distinct_unbound_identifiers") != distinct_names:
        raise LedgerError("scanner summary distinct_unbound_identifiers disagrees")
    if scanner_summary.get("unbound_identifier_occurrences") != total_occurrences:
        raise LedgerError("scanner summary unbound_identifier_occurrences disagrees")
    expected_names = {
        name: {"rows": name_groups[name]["rows"], "occurrences": name_groups[name]["occurrences"]}
        for name in sorted(name_groups)
    }
    if scanner_summary.get("unbound_names") != expected_names:
        raise LedgerError("scanner summary unbound_names disagrees with derived rows")

    source_hashes = {
        COVERAGE_REL: coverage_sha,
        SCANNER_REPORT_REL: scanner_sha,
        ALLOWLIST_REL: allowlist_sha,
        STATUS_REPORT_REL: sha256_file(root / STATUS_REPORT_REL),
        EVIDENCE_REFUSALS_REL: refusal_sha,
        EMIT_RS_REL: indexes[EMIT_RS_REL]["sha256"],
        SHIFT_IR_REL: indexes[SHIFT_IR_REL]["sha256"],
    }

    blockers = [
        {
            "code": "consulted-proof-derived-templates",
            "detail": (
                "The unbound names originate in emitter/template sources ported "
                "from earlier consulted-proof work (evidence-refusals.csv classifies "
                "every helper as forbidden/target-local; receipt XCII.364 §10 and "
                "decision 0015). A repair must derive replacements from allowed "
                "library primitives without reading or copying proof text."
            ),
            "evidence_refs": [
                "research/receipts/xcii364-bound-adjudication.md#10",
                "research/receipts/xcii747-answer-self-containment-audit.md",
                "research/decisions/0015-answer-self-containment-audit.md",
            ],
        },
        {
            "code": "src-change-requires-identity-refreeze",
            "detail": (
                "Changing the repair sites in src/tools/emit.rs or "
                "src/tools/shift_ir.rs is a src/** change requiring the repository "
                "identity/refreeze protocol and a fresh sanctioned emission; this "
                "task is pure Python and does not touch src/**."
            ),
            "evidence_refs": ["AGENTS.md", "research/decisions/0015-answer-self-containment-audit.md"],
        },
        {
            "code": "emission-evaluator-sealed-replay-not-run",
            "detail": (
                "Regenerating the 33 answers requires running the emitter, the "
                "official evaluator, dependency-closed/sealed replay and sanctioned "
                "admission on new bytes (cargo/HOL/kernel work outside this task). "
                "No answer.fed is rewritten here."
            ),
            "evidence_refs": ["research/receipts/xcii755-self-containment-replay-gate.md"],
        },
        {
            "code": "historical-answer-bytes-and-ledger-immutable",
            "detail": (
                "The committed answer.fed files are historical evidence and "
                "coverage.csv is the OTS-anchored official ledger. Raw mutation is "
                "refused; pending rows remain official_accepted (279/898) until a "
                "sanctioned repair admission updates them through the proper tooling."
            ),
            "evidence_refs": ["research/axis-a/coverage.csv"],
        },
    ]

    dry_run = verify_dry_run_plan(
        root,
        {
            "source_hashes": {COVERAGE_REL: coverage_sha},
            "rows": rows_final,
        },
    )

    report = {
        "schema": SCHEMA,
        "dimension": "self_containment_pending_repair_ledger",
        "separate_from_official_coverage": True,
        "coverage_mutated": False,
        "raw_answer_mutated": False,
        "note": (
            "Pending-repair ledger for unbound official_accepted rows. The official "
            f"ledger remains {len(accepted_tasks)}/{total_coverage_rows} and no "
            "coverage cell or answer.fed file is edited; repairs require sanctioned "
            "emitter regeneration and admission."
        ),
        "coverage_path": COVERAGE_REL,
        "coverage_sha256": coverage_sha,
        "official_coverage": {
            "official_accepted_rows": len(accepted_tasks),
            "total_rows": total_coverage_rows,
            "headline": f"{len(accepted_tasks)}/{total_coverage_rows}",
        },
        "expected": {
            "pending_repair_rows": EXPECTED_PENDING_ROWS,
            "distinct_unbound_identifiers": EXPECTED_DISTINCT_NAMES,
            "unbound_identifier_occurrences": EXPECTED_OCCURRENCES,
            "name_row_counts": dict(EXPECTED_NAME_ROW_COUNTS),
        },
        "source_hashes": source_hashes,
        "summary": {
            "official_accepted_rows": len(accepted_tasks),
            "pending_repair_rows": len(rows_final),
            "distinct_unbound_identifiers": distinct_names,
            "unbound_identifier_occurrences": total_occurrences,
            "strict_admission_eligible_rows": 0,
            "strict_admission_ineligible_rows": len(rows_final),
            "repair_status_counts": {REPAIR_STATUS_PENDING: len(rows_final)},
            "name_row_counts": dict(EXPECTED_NAME_ROW_COUNTS),
            "name_groups": name_groups,
        },
        "provenance_by_name": provenance_by_name,
        "template_groups": template_groups_list,
        "repair_plan": {
            "sanctioned_workflow": [
                (
                    "1. Change the emitter/template source (src/tools/emit.rs or "
                    "src/tools/shift_ir.rs) so the generated answer defines or "
                    "derives each unbound helper from allowed library primitives "
                    "instead of citing a proof-local name; this src/** change "
                    "requires the identity/refreeze protocol."
                ),
                (
                    "2. Regenerate the answer with the sanctioned emitter/tooling "
                    "and record the emission receipt/commit."
                ),
                (
                    "3. Run the official evaluator and the dependency-closed/sealed "
                    "replay and admission tooling (tools/evidence_dimensions.py and "
                    "the sanctioned admission workflow) on the new answer bytes."
                ),
                (
                    "4. Update accepted evidence/coverage only through sanctioned "
                    "admission; never edit answer.fed or coverage.csv directly."
                ),
            ],
            "raw_mutation_policy": (
                "Raw mutation of answer.fed, coverage.csv or coverage/evidence "
                "ledgers is refused; require_sanctioned_repair refuses to mark a "
                "pending row repaired/self-contained without complete sanctioned "
                "evidence."
            ),
            "protected_write_paths": list(PROTECTED_WRITE_PATTERNS),
            "dry_run": dry_run,
            "blockers": blockers,
            "shared_repair_groups": [
                {
                    "template_key": group["template_key"],
                    "source": group["source"],
                    "symbol": group["symbol"],
                    "declaration_line": group["declaration_line"],
                    "identifiers": group["identifiers"],
                    "row_count": group["row_count"],
                    "tasks": group["tasks"],
                    "change_classes": group["change_classes"],
                    "repair_summaries": group["repair_summaries"],
                }
                for group in template_groups_list
            ],
            "name_groups": {
                name: {
                    "rows": name_groups[name]["rows"],
                    "occurrences": name_groups[name]["occurrences"],
                    "tasks": name_groups[name]["tasks"],
                }
                for name in sorted(name_groups)
            },
        },
        "rows": rows_final,
    }
    return report


def verify_dry_run_plan(root: Path | str, ledger: dict) -> dict:
    """Verify that the dry-run repair plan leaves raw artifacts unchanged.

    Checks that coverage.csv and every pending answer.fed file still match the
    hashes recorded in the ledger, and that no pending row has been marked
    self-contained/eligible.  Raises ``RawMutationRefused`` on any change.
    """
    root = Path(root).resolve()
    source_hashes = ledger.get("source_hashes")
    rows = ledger.get("rows")
    if not isinstance(source_hashes, dict) or not isinstance(rows, list):
        raise LedgerError("dry-run ledger is missing source_hashes/rows")
    coverage_expected = source_hashes.get(COVERAGE_REL)
    if not _is_hex64(coverage_expected):
        raise LedgerError("dry-run ledger missing coverage sha256")
    coverage_path = root / COVERAGE_REL
    if not coverage_path.is_file():
        raise RawMutationRefused("raw-mutation-check: coverage ledger missing")
    coverage_actual = sha256_file(coverage_path)
    if coverage_actual != coverage_expected:
        raise RawMutationRefused(
            "raw-mutation-check: coverage.csv changed "
            f"(expected {coverage_expected}, actual {coverage_actual})"
        )
    checked = 0
    for row in rows:
        if not isinstance(row, dict):
            raise LedgerError("dry-run row is not an object")
        if (
            row.get("strict_admission_eligible") is not False
            or row.get("repair_status") != REPAIR_STATUS_PENDING
            or row.get("pending_repair") is not True
        ):
            raise RawMutationRefused(
                f"raw-repair-refused:row-not-pending:task={row.get('task')}"
            )
        answer_rel = row.get("answer_path")
        expected_sha = row.get("answer_sha256")
        expected_bytes = row.get("answer_bytes")
        if not isinstance(answer_rel, str) or not _is_hex64(expected_sha):
            raise LedgerError(f"dry-run row missing answer path/hash: {row.get('task')}")
        answer_path = root / answer_rel
        _assert_safe_read_path(answer_path)
        if not answer_path.is_file():
            raise RawMutationRefused(
                f"raw-mutation-check: answer missing: {answer_rel}"
            )
        raw = answer_path.read_bytes()
        actual_sha = hashlib.sha256(raw).hexdigest()
        if actual_sha != expected_sha or len(raw) != expected_bytes:
            raise RawMutationRefused(
                "raw-mutation-check: answer.fed changed "
                f"({answer_rel}: expected {expected_sha}/{expected_bytes}, "
                f"actual {actual_sha}/{len(raw)})"
            )
        checked += 1
    return {
        "coverage_sha256_unchanged": True,
        "answer_hashes_unchanged": True,
        "answer_files_checked": checked,
        "raw_mutation_detected": False,
        "would_mutate_raw_artifacts": False,
    }


def _is_protected_write_path(rel: str) -> bool:
    normalized = rel.replace("\\", "/").lstrip("./")
    for pat in PROTECTED_WRITE_PATTERNS:
        if normalized == pat or normalized.startswith(pat + "/"):
            return True
        if pat.startswith(normalized + "/"):
            return True
    if normalized.endswith("/answer.fed") or normalized.startswith(
        OBSERVATIONS_REL + "/"
    ):
        return True
    return False


def refuse_raw_mutation(path: str | Path) -> None:
    """Refuse a raw mutation/raw report target for answer/ledger artifacts."""
    text = str(path).replace("\\", "/")
    if _is_protected_write_path(text):
        raise RawMutationRefused(
            f"raw-mutation-refused: {text} is a protected accepted-answer/ledger "
            "path; repairs must go through sanctioned emitter regeneration and "
            "admission tooling"
        )


def require_sanctioned_repair(
    row: object, *, evidence: dict | None = None
) -> dict:
    """Refuse marking a pending row repaired/self-contained without evidence.

    This is a pure guard: it never edits the row or any file.  A pending row
    needs complete sanctioned evidence (emitter commit, emission receipt,
    official evaluator verdict/receipt, sealed replay receipt, sanctioned
    admission channel/receipt, a new answer digest distinct from the pending
    digest, and a live scanner status of ``self_contained``).
    """
    if not isinstance(row, dict):
        raise RawMutationRefused("raw-repair-refused:row-not-object")
    task = row.get("task", "?")
    if row.get("strict_admission_eligible") is not False or row.get(
        "repair_status"
    ) != REPAIR_STATUS_PENDING:
        # Already not pending: never let a caller use this guard to flip state.
        raise RawMutationRefused(
            f"raw-repair-refused:row-not-pending-or-not-ineligible:task={task}"
        )
    if not isinstance(evidence, dict):
        raise RawMutationRefused(
            f"raw-repair-refused:missing-sanctioned-evidence:task={task}"
        )
    missing = [
        key
        for key in REPAIR_EVIDENCE_KEYS
        if not isinstance(evidence.get(key), str) or not evidence.get(key, "").strip()
    ]
    if missing:
        raise RawMutationRefused(
            f"raw-repair-refused:incomplete-evidence:task={task}:"
            f"missing={','.join(missing)}"
        )
    old_sha = row.get("answer_sha256")
    new_sha = evidence.get("new_answer_sha256")
    if not _is_hex64(new_sha) or new_sha == old_sha:
        raise RawMutationRefused(
            f"raw-repair-refused:answer-digest-not-replaced:task={task}"
        )
    if evidence.get("live_scanner_status") != "self_contained":
        raise RawMutationRefused(
            f"raw-repair-refused:live-scanner-not-clean:task={task}"
        )
    if evidence.get("evaluator_verdict") != "OK":
        raise RawMutationRefused(
            f"raw-repair-refused:evaluator-not-ok:task={task}"
        )
    if evidence.get("admission_channel") != "sanctioned":
        raise RawMutationRefused(
            f"raw-repair-refused:admission-channel-not-sanctioned:task={task}"
        )
    for receipt_key in ("emission_receipt", "evaluator_receipt", "sealed_replay_receipt", "admission_receipt"):
        receipt_rel = evidence.get(receipt_key, "")
        if not receipt_rel.startswith("research/receipts/"):
            raise RawMutationRefused(
                f"raw-repair-refused:{receipt_key}-not-a-receipt:task={task}"
            )
    # Validate the declared receipts are not proof/bench paths.
    for receipt_key in ("emission_receipt", "evaluator_receipt", "sealed_replay_receipt", "admission_receipt"):
        _assert_safe_read_path(Path(evidence[receipt_key]))
    return {
        "task": task,
        "transition": "pending_repair -> sanctioned_repair_evidence_complete",
        "raw_mutation": False,
        "new_answer_sha256": new_sha,
    }


def render_json(report: dict) -> str:
    return json.dumps(report, indent=1, sort_keys=True) + "\n"


def _fmt_lines(lines: list[int]) -> str:
    return ",".join(str(n) for n in lines)


def render_markdown(report: dict) -> str:
    s = report["summary"]
    cov = report["official_coverage"]
    lines = [
        "# Pending-repair ledger for unbound accepted rows (T11.119.5)",
        "",
        "Generated by `tools/pending_repair_ledger.py` from committed",
        "`research/axis-a/coverage.csv` (`official_accepted` rows), the committed",
        "`research/axis-a/answer-self-containment.json` scanner report plus a live",
        "scan of the committed answer artefacts, the committed strict status report,",
        "the committed `research/axis-a/evidence-refusals.csv` metadata, and a",
        "read-only source scan of `src/tools/emit.rs` and `src/tools/shift_ir.rs`.",
        "No `answer.fed` file and no coverage cell is edited.",
        "",
        f"- schema: `{report['schema']}`",
        f"- official coverage: **{cov['headline']}** "
        f"(`{report['coverage_path']}`, `{report['coverage_sha256']}`)",
        f"- pending-repair rows: **{s['pending_repair_rows']}**",
        f"- distinct unbound identifiers: **{s['distinct_unbound_identifiers']}**",
        f"- unbound identifier occurrences: **{s['unbound_identifier_occurrences']}**",
        f"- strict admission eligible among pending: **{s['strict_admission_eligible_rows']}**",
        f"- strict admission ineligible (pending repair): **{s['strict_admission_ineligible_rows']}**",
        "- repair status: `pending_repair` for every pending row; "
        "`strict_admission_eligible = false` for every pending row",
        "",
        "## Source hashes",
        "",
        "| source | sha256 |",
        "|---|---|",
    ]
    for rel in sorted(report["source_hashes"]):
        lines.append(f"| `{rel}` | `{report['source_hashes'][rel]}` |")
    lines += [
        "",
        "## Name / row group summary",
        "",
        "| identifier | rows | occurrences | upstream helper kind | repair class | emitter origins |",
        "|---|---:|---:|---|---|---|",
    ]
    for name in sorted(report["provenance_by_name"]):
        prov = report["provenance_by_name"][name]
        upstream = prov["upstream_helper"]
        kinds = ", ".join(upstream.get("helper_kind", [])) or "—"
        if upstream.get("inherited_from_same_task_helper"):
            kinds = f"{kinds} (inherited from `{upstream['inherited_from_same_task_helper']}`)"
        origins = "; ".join(
            f"`{o['source']}:{o['symbol']}@{o['declaration_line']}`"
            for o in prov["emitter_origins"]
        )
        lines.append(
            f"| `{name}` | {prov['rows']} | {prov['occurrences']} | {kinds} | "
            f"`{prov['repair_strategy']['change_class']}` | {origins} |"
        )
    lines += [
        "",
        "## Shared template / repair groups",
        "",
        "Rows sharing the same template/name can be repaired by one template change.",
        "",
        "| template | kind | declared line | identifiers | rows | tasks | change classes |",
        "|---|---|---:|---|---:|---|---|",
    ]
    for group in report["template_groups"]:
        tasks = ", ".join(f"`{t}`" for t in group["tasks"])
        ids = ", ".join(f"`{i}`" for i in group["identifiers"])
        classes = ", ".join(f"`{c}`" for c in group["change_classes"])
        lines.append(
            f"| `{group['source']}:{group['symbol']}` | {group['kind']} | "
            f"{group['declaration_line']} | {ids} | {group['row_count']} | "
            f"{tasks} | {classes} |"
        )
    lines += [
        "",
        "Shared name groups (explicit):",
        "",
    ]
    for name in sorted(report["repair_plan"]["name_groups"]):
        ng = report["repair_plan"]["name_groups"][name]
        tasks = ", ".join(f"`{t}`" for t in ng["tasks"])
        lines.append(
            f"- `{name}`: **{ng['rows']} rows**, {ng['occurrences']} occurrences — {tasks}"
        )
    lines += [
        "",
        "## Row ledger",
        "",
        "| task | arch | base | theorem | answer path | bytes | answer sha256 | unbound (name x occurrences @ lines) | status | eligible | repair status | template change(s) |",
        "|---|---|---|---|---|---:|---|---|---|---|---|---|",
    ]
    for row in report["rows"]:
        unbound = "; ".join(
            f"`{u['name']}` x{u['occurrences']} @ L{_fmt_lines(u['lines'])}"
            for u in row["unbound_identifiers"]
        )
        changes = "; ".join(
            f"`{c['identifier']}` -> `{c['template_source']}:{c['template_symbol']}:{c['template_declaration_line']}`"
            for c in row["required_template_changes"]
        )
        lines.append(
            f"| `{row['task']}` | {row['arch']} | {row['base']} | {row['theorem']} | "
            f"`{row['answer_path']}` | {row['answer_bytes']} | `{row['answer_sha256']}` | "
            f"{unbound} | `{row['strict_status']}` | "
            f"{str(row['strict_admission_eligible']).lower()} | "
            f"`{row['repair_status']}` | {changes} |"
        )
    lines += [
        "",
        "## Provenance by identifier",
        "",
    ]
    for name in sorted(report["provenance_by_name"]):
        prov = report["provenance_by_name"][name]
        lines.append(f"### `{name}`")
        lines.append("")
        lines.append(
            f"- rows: **{prov['rows']}**; occurrences: **{prov['occurrences']}**; "
            f"tasks: {', '.join(f'`{t}`' for t in prov['tasks'])}"
        )
        upstream = prov["upstream_helper"]
        if "helper_kind" in upstream:
            lines.append(
                "- upstream helper metadata: kind="
                + ", ".join(f"`{k}`" for k in upstream["helper_kind"])
                + "; class="
                + ", ".join(f"`{k}`" for k in upstream["class"])
                + "; defining files="
                + ", ".join(f"`{k}`" for k in upstream["defining_files"])
                + "; defining commits="
                + ", ".join(f"`{k}`" for k in upstream["defining_commits"])
            )
            if upstream.get("inherited_from_same_task_helper"):
                lines.append(
                    "- note: " + upstream.get("note", "")
                    + f" (`{upstream['inherited_from_same_task_helper']}`)"
                )
        else:
            lines.append("- upstream helper metadata: " + upstream.get("note", "not recorded"))
        known = prov["known_emitter_history"]
        if "initial_emitter_commit" in known:
            lines.append(
                "- known emitter history: initial commit "
                f"`{known['initial_emitter_commit']}` at lines "
                f"{', '.join(str(n) for n in known['initial_emitter_lines'])}; "
                f"evidence: {', '.join(f'`{e}`' for e in known['evidence_refs'])}"
            )
        else:
            lines.append("- known emitter history: " + known.get("note", "not traced"))
        lines.append("- emitter/template origins (current read-only source scan):")
        for origin in prov["emitter_origins"]:
            lines.append(
                f"  - `{origin['source']}:{origin['symbol']}` ({origin['kind']}, "
                f"declared lines {origin['declaration_line']}–{origin['declaration_end_line']}); "
                f"occurrence lines {_fmt_lines(origin['occurrence_lines'])}; "
                f"origin `{origin.get('origin_type', 'literal_template_reference')}`"
            )
        strategy = prov["repair_strategy"]
        lines.append(
            f"- repair class: `{strategy['change_class']}`; recoverable by own "
            f"construction: {str(strategy['recoverable_by_own_construction']).lower()}; "
            f"blocker codes: "
            + ", ".join(f"`{c}`" for c in strategy["blocker_codes"])
        )
        lines.append("- repair requirement: " + strategy["summary"])
        lines.append("")
    lines += [
        "## Sanctioned repair workflow, blockers and raw-mutation guard",
        "",
        "### Sanctioned workflow (planned, not applied here)",
        "",
    ]
    for step in report["repair_plan"]["sanctioned_workflow"]:
        lines.append(f"- {step}")
    lines += [
        "",
        "### Blockers",
        "",
    ]
    for blocker in report["repair_plan"]["blockers"]:
        lines.append(f"- `{blocker['code']}`: {blocker['detail']}")
    lines += [
        "",
        "### Raw-mutation refusal and dry-run checker",
        "",
        f"- policy: {report['repair_plan']['raw_mutation_policy']}",
        "- protected write paths: "
        + ", ".join(f"`{p}`" for p in report["repair_plan"]["protected_write_paths"]),
        "- dry-run verification: "
        + json.dumps(report["repair_plan"]["dry_run"], sort_keys=True),
        "- `refuse_raw_mutation(path)` refuses protected answer/ledger paths; "
        "`verify_dry_run_plan(root, ledger)` verifies coverage.csv and every "
        "answer.fed hash are unchanged; `require_sanctioned_repair(...)` refuses "
        "to mark a pending row repaired/self-contained without complete sanctioned "
        "evidence.",
        "",
        "## Limits",
        "",
        "- The 33 rows remain `official_accepted` in `research/axis-a/coverage.csv`;",
        "  official coverage remains **279/898** and no coverage cell is edited.",
        "  They are tracked here as `pending_repair_unbound` with",
        "  `strict_admission_eligible = false`.",
        "- No raw answer or ledger edit was performed; no repair is faked. Actual",
        "  repair is blocked by the consulted-proof-derived emitter templates and",
        "  the `src/**` identity/refreeze plus emission/evaluator/sealed-replay/",
        "  admission workflow.",
        "- Provenance lines come from a read-only scan of current `src/tools/emit.rs`",
        "  and `src/tools/shift_ir.rs`; upstream defining-file/commit metadata comes",
        "  from committed `research/axis-a/evidence-refusals.csv` only, and those",
        "  proof files were not read.",
        "- The tool uses only Python stdlib and committed Python tooling; no proof",
        "  file, `.bench` file, network, cargo, OCaml, HOL or kernel command was used.",
        "",
    ]
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    parser.add_argument("--write", action="store_true", help="write JSON and Markdown report")
    parser.add_argument("--check", action="store_true", help="verify committed report freshness")
    parser.add_argument("--json", default=REPORT_JSON_REL)
    parser.add_argument("--md", default=REPORT_MD_REL)
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    try:
        refuse_raw_mutation(args.json)
        refuse_raw_mutation(args.md)
    except RawMutationRefused as exc:
        print(f"pending_repair_ledger: REFUSED: {exc}", file=sys.stderr)
        return 2
    try:
        report = derive_ledger(root)
    except LedgerError as exc:
        print(f"pending_repair_ledger: REFUSED: {exc}", file=sys.stderr)
        return 2
    json_text = render_json(report)
    md_text = render_markdown(report)
    json_path = root / args.json
    md_path = root / args.md
    s = report["summary"]

    if args.write:
        try:
            verify_dry_run_plan(root, report)
        except RawMutationRefused as exc:
            print(f"pending_repair_ledger: REFUSED: {exc}", file=sys.stderr)
            return 2
        json_path.parent.mkdir(parents=True, exist_ok=True)
        md_path.parent.mkdir(parents=True, exist_ok=True)
        json_path.write_text(json_text, encoding="utf-8")
        md_path.write_text(md_text, encoding="utf-8")
        print(
            f"pending_repair_ledger: wrote {args.json} "
            f"({len(json_text.encode('utf-8'))} bytes), {args.md} "
            f"({len(md_text.encode('utf-8'))} bytes); "
            f"pending_repair_rows={s['pending_repair_rows']} "
            f"distinct_unbound_identifiers={s['distinct_unbound_identifiers']} "
            f"unbound_identifier_occurrences={s['unbound_identifier_occurrences']} "
            f"official_coverage={report['official_coverage']['headline']}"
        )
        return 0

    if args.check:
        drift = []
        if not json_path.is_file() or json_path.read_text(encoding="utf-8") != json_text:
            drift.append(args.json)
        if not md_path.is_file() or md_path.read_text(encoding="utf-8") != md_text:
            drift.append(args.md)
        if drift:
            print(
                "pending_repair_ledger: DRIFT: " + ", ".join(drift),
                file=sys.stderr,
            )
            return 1
        try:
            verify_dry_run_plan(root, report)
        except RawMutationRefused as exc:
            print(f"pending_repair_ledger: REFUSED: {exc}", file=sys.stderr)
            return 2
        print(
            f"pending_repair_ledger: OK pending_repair_rows={s['pending_repair_rows']} "
            f"distinct_unbound_identifiers={s['distinct_unbound_identifiers']} "
            f"unbound_identifier_occurrences={s['unbound_identifier_occurrences']} "
            f"official_coverage={report['official_coverage']['headline']} "
            f"dry_run_unchanged=true"
        )
        return 0

    print(
        f"pending_repair_ledger: pending_repair_rows={s['pending_repair_rows']} "
        f"distinct_unbound_identifiers={s['distinct_unbound_identifiers']} "
        f"unbound_identifier_occurrences={s['unbound_identifier_occurrences']} "
        f"official_coverage={report['official_coverage']['headline']} "
        f"strict_eligible={s['strict_admission_eligible_rows']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
