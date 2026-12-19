#!/usr/bin/env python3
"""Static self-containment scanner for accepted HOL answers (T11.118.1).

For every row in ``research/axis-a/coverage.csv`` whose status is
``official_accepted`` this tool reads the committed answer artefact
``research/axis-a/observations/<arch>__<base>__<theorem>/answer.fed`` and its
committed public query ``statement.txt``.  It enumerates every identifier used
by the answer script that is not defined by the answer itself, the public
query, or the allowlisted generic HOL library.

The result is fail-closed: any identifier that cannot be resolved to one of
those three sources is reported as an unbound proof-local name and marks the
row ``unbound``.  The scanning default exits non-zero when any accepted row is
unbound.  ``check_answer_files`` is the same check as a reusable admission
condition: `tools/evidence_dimensions.py` calls it on the bound answer and
query bytes before admitting a record or strict table row.

Surface syntax and limits
-------------------------
This is a deterministic lexical/structural scan, not a full OCaml or HOL Light
parser.  Before resolving identifiers it removes:

* nested OCaml comments ``(* ... *)``;
* double-quoted strings and character literals;
* backtick HOL term quotations (`` `...` ``).

Identifiers that appear *only* inside a quoted HOL term are therefore not
audited: those are mostly term variables bound by HOL binders and constants,
and resolving them without the full HOL grammar would produce false positives.
Proof-local helper lemmas are OCaml values referenced outside quotations (for
example ``MATCH_MP mmlemma th`` or ``REWRITE_RULE[swlemma]``), so they are in
scope.  The scanner also strips comments/strings/backticks from the committed
generic HOL library files it uses as its symbol source.

Local bindings recognised in answer code: ``let``/``and`` bindings (including
multi-clause ``let rec ... and ...``), ``fun`` parameters, simple ``match`` /
``function`` clause variables, ``for`` loop variables, ``try ... with``
exception variables and ``as`` pattern aliases.  Complex or unusual OCaml
pattern syntax is outside the grammar; when unsure the scanner reports an
unbound identifier rather than ignoring it.

Allowlist sources
-----------------
The only non-answer sources read are:

* the committed generic HOL files matched by ``generic_hol_globs`` in
  ``tools/answer_self_containment_allowlist.json`` (``tools/**/*.ml``,
  ``research/dev-corpus/**/*.ml``, ``tests/**/*.ml``);
* the reviewed standard HOL Light / X25 prelude / OCaml ``base_symbols`` in
  that same committed allowlist file.

No file under ``.bench``, no ``*/proofs/*`` file, no ``ml_files`` prefix and no
``toplevel-thms`` file is ever read.  The scanner refuses any configured
library source path that matches those forbidden locations.

Usage
-----
    python3 tools/answer_self_containment.py            # scan + fail if unbound
    python3 tools/answer_self_containment.py --write    # write JSON + Markdown report
    python3 tools/answer_self_containment.py --check    # verify committed report
"""

from __future__ import annotations

import argparse
import csv
import glob
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
COVERAGE_REL = "research/axis-a/coverage.csv"
OBSERVATIONS_REL = "research/axis-a/observations"
ALLOWLIST_REL = "tools/answer_self_containment_allowlist.json"
REPORT_JSON_REL = "research/axis-a/answer-self-containment.json"
REPORT_MD_REL = "research/axis-a/answer-self-containment.md"
SCHEMA = "tekmerion.answer-self-containment.v1"

IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_']*")

OCAML_KEYWORDS_AND_BUILTINS = {
    "_",
    "and",
    "as",
    "assert",
    "begin",
    "bool",
    "char",
    "class",
    "compare",
    "constraint",
    "do",
    "done",
    "downto",
    "else",
    "end",
    "exception",
    "external",
    "false",
    "for",
    "fun",
    "function",
    "functor",
    "if",
    "in",
    "include",
    "inherit",
    "initializer",
    "int",
    "lazy",
    "let",
    "list",
    "match",
    "method",
    "mod",
    "module",
    "mutable",
    "new",
    "nonrec",
    "not",
    "object",
    "of",
    "open",
    "option",
    "or",
    "private",
    "rec",
    "ref",
    "sig",
    "string",
    "struct",
    "then",
    "to",
    "true",
    "try",
    "type",
    "unit",
    "val",
    "virtual",
    "when",
    "while",
    "with",
    # Common OCaml stdlib names used in answer scripts.
    "Array",
    "Buffer",
    "Char",
    "Digest",
    "Failure",
    "Int32",
    "Int64",
    "List",
    "None",
    "Printf",
    "Some",
    "String",
    "Sys",
    "Sys_error",
    "Unix",
    "abs",
    "asr",
    "land",
    "lor",
    "lsl",
    "lsr",
    "lxor",
    "max",
    "min",
}

FORBIDDEN_SOURCE_PARTS = (
    "/.bench/",
    "/proofs/",
    "/ml_files/",
    "/toplevel-thms/",
)

# Unsafe OCaml constructs that must never be admitted as an answer or query.
# Checked after comments/strings/HOL quotations are stripped from answer code;
# the public query is a HOL term and is checked verbatim for the same tokens.
FORBIDDEN_CONSTRUCT_PATTERNS = (
    ("Marshal", re.compile(r"\bMarshal\b")),
    ("Obj", re.compile(r"\bObj\b")),
    ("Dynlink", re.compile(r"\bDynlink\b")),
    ("#use", re.compile(r"#use\b")),
    ("#load", re.compile(r"#load\b")),
    ("#require", re.compile(r"#require\b")),
    ("#mod_use", re.compile(r"#mod_use\b")),
    ("#directory", re.compile(r"#directory\b")),
)


def forbidden_constructs(text: str) -> list[str]:
    """Return the names of forbidden unsafe constructs present in text."""
    found: list[str] = []
    for name, pattern in FORBIDDEN_CONSTRUCT_PATTERNS:
        if pattern.search(text or ""):
            found.append(name)
    if "\x00" in (text or ""):
        found.append("binary-payload")
    return found


class ScanError(RuntimeError):
    """Input or allowlist problem; fail closed rather than guessing."""


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _forbidden(path: Path) -> bool:
    s = "/" + str(path).replace("\\", "/").lstrip("/")
    return any(part in s for part in FORBIDDEN_SOURCE_PARTS)


def strip_ocaml_surface(text: str) -> str:
    """Remove comments, string/char literals, and backtick HOL quotations.

    Newlines are preserved so callers can report source lines.
    """
    out: list[str] = []
    i = 0
    n = len(text)
    comment_depth = 0
    while i < n:
        if text.startswith("(*", i):
            comment_depth += 1
            i += 2
            out.append(" ")
            continue
        if comment_depth > 0:
            if text.startswith("*)", i):
                comment_depth -= 1
                i += 2
                out.append(" ")
            else:
                out.append("\n" if text[i] == "\n" else " ")
                i += 1
            continue
        c = text[i]
        if c == '"':
            i += 1
            out.append(" ")
            while i < n:
                if text[i] == "\\":
                    i += 2
                    out.append(" ")
                    continue
                if text[i] == '"':
                    i += 1
                    break
                out.append("\n" if text[i] == "\n" else " ")
                i += 1
            continue
        if c == "'":
            # Character literal (skip); otherwise keep a type variable apostrophe.
            if i + 2 < n and text[i + 1] != "\\" and text[i + 2] == "'":
                i += 3
                out.append(" ")
                continue
            if i + 3 < n and text[i + 1] == "\\" and text[i + 3] == "'":
                i += 4
                out.append(" ")
                continue
            out.append(c)
            i += 1
            continue
        if c == "`":
            i += 1
            out.append(" ")
            while i < n and text[i] != "`":
                out.append("\n" if text[i] == "\n" else " ")
                i += 1
            if i < n:
                i += 1
            out.append(" ")
            continue
        out.append(c)
        i += 1
    return "".join(out)


def _matching_end(code: str, start: int, max_len: int = 800) -> int:
    """Find the first top-level '=' after start (outside (), [], {}).

    Binding headers may span newlines (for example a multi-line parameter
    list of a top-level tactic), so newlines are not terminators.  A top-level
    ``in`` before '=' ends the search for non-binding forms such as ``let open``.
    """
    depth = 0
    k = start
    limit = min(len(code), start + max_len)
    while k < limit:
        ch = code[k]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        elif ch == "=" and depth <= 0:
            if k + 1 < len(code) and code[k + 1] == ">":
                k += 1
            else:
                return k
        elif depth <= 0 and code.startswith("in", k):
            before = code[k - 1] if k > start else " "
            after = code[k + 2] if k + 2 < len(code) else " "
            if not (before.isalnum() or before in "_'") and not (
                after.isalnum() or after in "_'"
            ):
                return k
        k += 1
    return limit


def collect_local_bindings(code: str) -> set[str]:
    """Identifiers bound locally by the answer script (heuristic, fail-safe)."""
    bound: set[str] = set()

    # let / and bindings (including let rec and multi-clause let ... and ...).
    for m in re.finditer(r"\b(let|and)\s+(?:rec\s+)?", code):
        j = m.end()
        k = _matching_end(code, j)
        segment = code[j:k]
        for name in IDENT.findall(segment):
            if name not in {"rec", "type", "val", "mutable"}:
                bound.add(name)

    # fun parameters up to the first top-level '->'.
    for m in re.finditer(r"\bfun\b", code):
        j = m.end()
        depth = 0
        k = j
        while k < len(code):
            ch = code[k]
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                depth -= 1
            if depth <= 0 and code.startswith("->", k):
                break
            if depth < 0:
                break
            k += 1
        for name in IDENT.findall(code[j:k]):
            if name[0].islower() or name == "_":
                bound.add(name)

    # Simple match / function clauses: | pattern -> body.
    for m in re.finditer(r"\|([^|]*?)->", code, re.S):
        for name in IDENT.findall(m.group(1)):
            if name not in OCAML_KEYWORDS_AND_BUILTINS and (
                name[0].islower() or name == "_"
            ):
                bound.add(name)

    # for i = ... to/downto ... do
    for m in re.finditer(r"\bfor\s+([a-z_][A-Za-z0-9_']*)\s*=", code):
        bound.add(m.group(1))

    # try ... with e -> / with | e ->
    for m in re.finditer(r"\bwith\s+\|?\s*([a-z_][A-Za-z0-9_']*)\s*->", code):
        bound.add(m.group(1))

    # pattern alias: x as y
    for m in re.finditer(r"\bas\s+([a-z_][A-Za-z0-9_']*)", code):
        bound.add(m.group(1))

    return bound


def extract_code_identifiers(text: str) -> tuple[dict[str, int], dict[str, int], str]:
    """Return (counts, first_line, stripped_code) for identifiers in code."""
    code = strip_ocaml_surface(text)
    counts: dict[str, int] = {}
    first_line: dict[str, int] = {}
    for m in IDENT.finditer(code):
        name = m.group(0)
        counts[name] = counts.get(name, 0) + 1
        if name not in first_line:
            first_line[name] = code.count("\n", 0, m.start()) + 1
    return counts, first_line, code


def load_allowlist(root: Path) -> tuple[set[str], dict]:
    path = root / ALLOWLIST_REL
    if not path.is_file():
        raise ScanError(f"allowlist missing: {ALLOWLIST_REL}")
    try:
        cfg = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        raise ScanError(f"allowlist not valid JSON: {exc}") from exc
    if cfg.get("schema") != "tekmerion.answer-self-containment-allowlist.v1":
        raise ScanError("allowlist schema mismatch")
    globs = cfg.get("generic_hol_globs")
    base = cfg.get("base_symbols")
    if not isinstance(globs, list) or not all(isinstance(g, str) for g in globs):
        raise ScanError("allowlist generic_hol_globs malformed")
    if not isinstance(base, list) or not all(isinstance(s, str) for s in base):
        raise ScanError("allowlist base_symbols malformed")

    symbols: set[str] = set(base)
    symbols.update(OCAML_KEYWORDS_AND_BUILTINS)
    for pattern in globs:
        matches = sorted(glob.glob(str(root / pattern), recursive=True))
        for match in matches:
            p = Path(match)
            if not p.is_file():
                continue
            if _forbidden(p.relative_to(root)):
                raise ScanError(f"forbidden library source path: {p}")
            raw = p.read_text(encoding="utf-8", errors="replace")
            symbols.update(IDENT.findall(strip_ocaml_surface(raw)))
    return symbols, cfg


_ALLOWLIST_CACHE: dict[tuple[str, str], tuple[set[str], dict]] = {}


def load_allowlist_cached(root: Path) -> tuple[set[str], dict]:
    """Load the committed allowlist once per allowlist byte digest.

    Admission recomputes many records in one process; caching keyed by the
    actual allowlist file digest keeps every record's decision tied to the
    committed bytes while avoiding a full rescan of the generic HOL sources
    for each record.
    """
    path = root / ALLOWLIST_REL
    if not path.is_file():
        raise ScanError(f"allowlist missing: {ALLOWLIST_REL}")
    digest = sha256_file(path)
    key = (str(root.resolve()), digest)
    cached = _ALLOWLIST_CACHE.get(key)
    if cached is None:
        cached = load_allowlist(root)
        _ALLOWLIST_CACHE[key] = cached
    return cached


def check_answer_files(
    root: Path,
    task: str,
    answer_path: Path | str,
    query_path: Path | str,
    library_symbols: set[str] | None = None,
) -> tuple[list[str], dict]:
    """Fail-closed admission check for one answer/query byte pair (T11.118.2).

    Returns ``(problems, scanned)``.  ``problems`` is empty only when both
    files are readable, the allowlist is available, and the scanner resolves
    every identifier to the answer itself, the public query, or the allowlist.
    A missing file, an unavailable allowlist, or any unbound proof-local
    identifier is a refusal; nothing is inferred from a recorded hash.
    """
    problems: list[str] = []
    if library_symbols is None:
        try:
            library_symbols, _cfg = load_allowlist_cached(root)
        except ScanError as exc:
            return [f"self_containment:allowlist-unavailable:{exc}"], {}
    answer = Path(answer_path)
    query = Path(query_path)
    try:
        answer_raw = answer.read_bytes()
    except OSError as exc:
        return [
            f"self_containment:answer-unreadable:{answer}:"
            f"{exc.strerror or type(exc).__name__}"
        ], {}
    try:
        query_raw = query.read_bytes()
    except OSError as exc:
        return [
            f"self_containment:query-unreadable:{query}:"
            f"{exc.strerror or type(exc).__name__}"
        ], {}
    if b"\x00" in answer_raw:
        return ["self_containment:answer-binary-payload"], {}
    if b"\x00" in query_raw:
        return ["self_containment:query-binary-payload"], {}
    try:
        answer_text = answer_raw.decode("utf-8")
    except UnicodeDecodeError:
        return ["self_containment:answer-not-utf8"], {}
    try:
        query_text = query_raw.decode("utf-8")
    except UnicodeDecodeError:
        return ["self_containment:query-not-utf8"], {}
    try:
        scanned = scan_answer(task, answer_text, query_text, library_symbols)
    except Exception as exc:  # fail closed on any scanner defect
        return [f"self_containment:scan-failed:{type(exc).__name__}:{exc}"], {}
    prohibited = scanned.get("prohibited_constructs") or []
    for token in prohibited:
        problems.append(f"self_containment:prohibited-construct:{token}")
    if scanned.get("unbound_identifiers"):
        names = ",".join(
            item.get("name", "?") for item in scanned.get("unbound_identifiers", [])
        )
        problems.append(f"self_containment:unbound:{names}")
    if scanned.get("status") != "self_contained" and not problems:
        problems.append("self_containment:unbound:unknown")
    return problems, scanned


def query_symbols(query_text: str, task: str) -> set[str]:
    """Identifiers in the public query plus harness setup names derived from it."""
    syms = set(IDENT.findall(query_text))
    # The sealed harness derives the execution theorem constant from the
    # public machine-code constant (`<name>_mc` or `<name>_tmc`) by uppercasing
    # and replacing the suffix with `_EXEC`.
    for name in list(syms):
        if name.endswith("_tmc") and len(name) > 4:
            syms.add(name[:-4].upper() + "_EXEC")
        elif name.endswith("_mc") and len(name) > 3:
            syms.add(name[:-3].upper() + "_EXEC")
    syms.add(task.split(".")[-1])
    return syms


def observation_dir(task: str) -> str:
    arch, rest = task.split(".", 1)
    base, theorem = rest.split(".", 1)
    return f"{arch}__{base}__{theorem}"


def scan_answer(
    task: str, answer_text: str, query_text: str, library_symbols: set[str]
) -> dict:
    counts, first_line, code = extract_code_identifiers(answer_text)
    answer_defined = collect_local_bindings(code)
    query_syms = query_symbols(query_text, task)
    used = set(counts)
    prohibited = sorted(
        set(forbidden_constructs(code))
        | set(forbidden_constructs(query_text))
        | ({"binary-payload"} if "\x00" in (answer_text or "") else set())
    )

    unbound: list[dict] = []
    for name in sorted(used):
        if name == "_" or name in OCAML_KEYWORDS_AND_BUILTINS:
            continue
        if name in answer_defined or name in query_syms or name in library_symbols:
            continue
        unbound.append(
            {
                "name": name,
                "class": "unbound-proof-local",
                "occurrences": counts[name],
                "first_line": first_line[name],
            }
        )
    clean = not unbound and not prohibited
    result = {
        "status": "self_contained" if clean else "unbound",
        "defined_in_answer_count": len(answer_defined),
        "query_symbol_count": len(query_syms),
        "used_identifier_count": len(used),
        "unbound_identifiers": unbound,
        "unbound_count": len(unbound),
    }
    if prohibited:
        result["prohibited_constructs"] = prohibited
        result["prohibited_count"] = len(prohibited)
    return result


def scan_repository(root: Path) -> dict:
    library_symbols, _cfg = load_allowlist(root)
    coverage_path = root / COVERAGE_REL
    if not coverage_path.is_file():
        raise ScanError(f"coverage ledger missing: {COVERAGE_REL}")
    with coverage_path.open(newline="", encoding="utf-8") as fh:
        rows = list(csv.DictReader(fh))
    accepted = [r["task"] for r in rows if r.get("status") == "official_accepted"]
    if len(accepted) != len(set(accepted)):
        raise ScanError("duplicate accepted task in coverage ledger")

    results: list[dict] = []
    missing: list[str] = []
    for task in sorted(accepted):
        d = observation_dir(task)
        answer_path = root / OBSERVATIONS_REL / d / "answer.fed"
        query_path = root / OBSERVATIONS_REL / d / "statement.txt"
        if not answer_path.is_file() or not query_path.is_file():
            missing.append(task)
            continue
        answer_text = answer_path.read_text(encoding="utf-8", errors="replace")
        query_text = query_path.read_text(encoding="utf-8", errors="replace")
        scanned = scan_answer(task, answer_text, query_text, library_symbols)
        results.append(
            {
                "task": task,
                "answer_path": str(answer_path.relative_to(root)),
                "answer_bytes": len(answer_path.read_bytes()),
                "answer_sha256": sha256_file(answer_path),
                "query_path": str(query_path.relative_to(root)),
                "query_sha256": sha256_file(query_path),
                **scanned,
            }
        )
    if missing:
        raise ScanError(
            "accepted rows missing committed answer/query artefacts: "
            + ", ".join(missing[:10])
            + (f" (+{len(missing) - 10} more)" if len(missing) > 10 else "")
        )

    name_rows: dict[str, int] = {}
    name_occ: dict[str, int] = {}
    total_unbound_occ = 0
    for row in results:
        for item in row["unbound_identifiers"]:
            name = item["name"]
            name_rows[name] = name_rows.get(name, 0) + 1
            name_occ[name] = name_occ.get(name, 0) + item["occurrences"]
            total_unbound_occ += item["occurrences"]

    summary = {
        "accepted_rows": len(accepted),
        "scanned_rows": len(results),
        "self_contained_rows": sum(1 for r in results if r["status"] == "self_contained"),
        "unbound_rows": sum(1 for r in results if r["status"] == "unbound"),
        "unbound_identifier_occurrences": total_unbound_occ,
        "distinct_unbound_identifiers": len(name_rows),
        "unbound_names": {
            name: {"rows": name_rows[name], "occurrences": name_occ[name]}
            for name in sorted(name_rows)
        },
    }
    return {
        "schema": SCHEMA,
        "allowlist_path": ALLOWLIST_REL,
        "allowlist_sha256": sha256_file(root / ALLOWLIST_REL),
        "coverage_path": COVERAGE_REL,
        "coverage_sha256": sha256_file(root / COVERAGE_REL),
        "summary": summary,
        "rows": results,
    }


def render_json(report: dict) -> str:
    return json.dumps(report, indent=1, sort_keys=True) + "\n"


def render_markdown(report: dict) -> str:
    s = report["summary"]
    lines = [
        "# Accepted-answer self-containment audit (T11.118.1)",
        "",
        "Generated by `tools/answer_self_containment.py` from committed answer",
        "artefacts under `research/axis-a/observations/*/answer.fed` and committed",
        "public queries. No proof file or `.bench` file is read.",
        "",
        f"- schema: `{report['schema']}`",
        f"- allowlist: `{report['allowlist_path']}` (`{report['allowlist_sha256']}`)",
        f"- coverage: `{report['coverage_path']}` (`{report['coverage_sha256']}`)",
        f"- accepted rows: **{s['accepted_rows']}**",
        f"- scanned rows: **{s['scanned_rows']}**",
        f"- self-contained rows: **{s['self_contained_rows']}**",
        f"- unbound rows: **{s['unbound_rows']}**",
        f"- distinct unbound identifiers: **{s['distinct_unbound_identifiers']}**",
        f"- unbound identifier occurrences: **{s['unbound_identifier_occurrences']}**",
        "",
        "## Unbound identifiers (fail-closed)",
        "",
        "| identifier | rows | occurrences |",
        "|---|---:|---:|",
    ]
    for name, info in sorted(s["unbound_names"].items()):
        lines.append(f"| `{name}` | {info['rows']} | {info['occurrences']} |")
    lines += [
        "",
        "## Per-row results",
        "",
        "| task | status | unbound identifiers | answer sha256 |",
        "|---|---|---|---|",
    ]
    for row in report["rows"]:
        names = ", ".join(f"`{u['name']}`" for u in row["unbound_identifiers"]) or "—"
        lines.append(
            f"| `{row['task']}` | {row['status']} | {names} | `{row['answer_sha256']}` |"
        )
    lines += [
        "",
        "## Method and limits",
        "",
        "- Scanner: `tools/answer_self_containment.py`; deterministic, offline.",
        "- Strips nested OCaml comments, string/char literals and backtick HOL term",
        "  quotations before resolving identifiers. Identifiers occurring only inside",
        "  quoted HOL terms are not audited (heuristic limit).",
        "- Local bindings recognised: `let`/`and`, `fun` parameters, simple `match`/",
        "  `function` patterns, `for` variables, `try ... with` variables, `as` aliases.",
        "- Resolved against: answer definitions, public query symbols (plus harness",
        "  `*_EXEC` names derived from query `*_mc`/`*_tmc` constants), committed",
        "  generic HOL files in `tools/**/*.ml`, `research/dev-corpus/**/*.ml`,",
        "  `tests/**/*.ml`, and the reviewed base environment symbol list.",
        "- Any remaining identifier is reported `unbound-proof-local` and the row fails",
        "  closed.",
        "",
    ]
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--root", default=str(ROOT_DEFAULT))
    p.add_argument("--write", action="store_true", help="write JSON and Markdown report")
    p.add_argument("--check", action="store_true", help="verify committed report freshness")
    p.add_argument("--json", default=REPORT_JSON_REL)
    p.add_argument("--md", default=REPORT_MD_REL)
    args = p.parse_args(argv)
    root = Path(args.root).resolve()
    try:
        report = scan_repository(root)
    except ScanError as exc:
        print(f"answer_self_containment: REFUSED: {exc}", file=sys.stderr)
        return 2
    json_text = render_json(report)
    md_text = render_markdown(report)
    json_path = root / args.json
    md_path = root / args.md
    s = report["summary"]

    if args.write:
        json_path.write_text(json_text, encoding="utf-8")
        md_path.write_text(md_text, encoding="utf-8")
        print(
            f"answer_self_containment: wrote {args.json} ({len(json_text)} bytes), "
            f"{args.md} ({len(md_text.encode('utf-8'))} bytes); "
            f"accepted={s['accepted_rows']} self_contained={s['self_contained_rows']} "
            f"unbound_rows={s['unbound_rows']} distinct_unbound={s['distinct_unbound_identifiers']}"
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
                "answer_self_containment: DRIFT: " + ", ".join(drift),
                file=sys.stderr,
            )
            return 1
        print(
            f"answer_self_containment: OK accepted={s['accepted_rows']} "
            f"self_contained={s['self_contained_rows']} unbound_rows={s['unbound_rows']} "
            f"distinct_unbound={s['distinct_unbound_identifiers']}"
        )
        return 0

    print(
        f"answer_self_containment: accepted={s['accepted_rows']} "
        f"self_contained={s['self_contained_rows']} unbound_rows={s['unbound_rows']} "
        f"distinct_unbound={s['distinct_unbound_identifiers']} "
        f"occurrences={s['unbound_identifier_occurrences']}"
    )
    if s["unbound_rows"]:
        for name, info in sorted(s["unbound_names"].items()):
            print(f"  unbound {name}: rows={info['rows']} occurrences={info['occurrences']}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
