#!/usr/bin/env python3
"""Regenerate one or more rows of `research/axis-a/current-emission.csv`.

This is the shipped, targeted form of the emission census generator that
`.bench/xcii349/make_census.py` used to write the whole table.  It re-emits the
named task(s) with the current debug emitter, measures the emitted answer and
the emitter binary, compares the emission against the accepted (audit)
identity, and rewrites *only* the named rows.  Every other row is copied
through byte-for-byte.  Rows are always taken from measured bytes; nothing is
typed by hand.

`matches` is `yes` only when the fresh emission equals the accepted identity in
`--audit`; a different emission is recorded `no` (the audit-identity split is
kept explicit, never coerced).  `emitter_sha256` and `emitter_bytes_sha256` are
the digest of the emitter binary the run actually executed; `compiler_revision`
is the checked-out HEAD the emitter was built in (or an explicit override);
`emitter_source_sha256` is the SHA-256 of the measured emitter **source tree**
(`Cargo.toml`, `Cargo.lock`, every `src/**/*.rs`).  The source identity is what
code produced the bytes; it is not a claim that a compiler rebuild is
byte-reproducible.

Usage:
    python3 tools/emission_census.py --task T [--task T2 ...]
                                     [--audit PATH] [--out PATH]
                                     [--compiler-revision REV]
                                     [--spent-manifest PATH ...]
                                     [--observations DIR]
                                     [--artifact-bindings PATH]
                                     [--problems PATH]
                                     [--sealed-queries DIR]
    python3 tools/emission_census.py --tasks-file FILE [--audit PATH]

The default `--audit` is the resolver's current-identity audit
(`research/receipts/xcii329-accepted-identity-audit.json`); pass a newer audit
to bind a refreshed identity.  The default `--out` is the committed census.
`--spent-manifest` may be given more than once; a task admitted by a scoped
spent allow-list is re-answered with `--spent` against that manifest.  The
emission mode is chosen from measured bytes: the accepted `partial` emission is
taken when it matches the bound observation's answer, otherwise `answer`.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import evidence_dimensions as ed  # noqa: E402

CENSUS = ed.CURRENT_EMISSION
AUDIT = ed.AUDIT
SPENT = os.path.join(ROOT, ".bench", "xcii39", "spent-union.json")
PROBLEMS = os.path.join(ROOT, ".bench", "problems.json")
ARTIFACT_BINDINGS = os.path.join(ROOT, "research", "axis-a", "artifact-bindings.csv")
SEALED_QUERIES = os.path.join(ROOT, "research", "sealed", "population2", "queries")
QUERY_CACHE = os.path.join(ROOT, ".bench", "xcii349", "queries")
OUT_XIICI349 = ".bench/xcii349"
COLUMNS = [
    "task",
    "emission_path",
    "emitted_sha256",
    "audit_sha256",
    "matches",
    "command",
    "compiler_revision",
    "emitter_sha256",
    "emitter_bytes_sha256",
    "emitter_source_sha256",
]


def sha256_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def git_head() -> str:
    completed = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    return completed.stdout.strip()


def load_audit_answers(path: str) -> dict[str, str]:
    with open(path, "r", encoding="utf-8") as handle:
        doc = json.load(handle)
    return {
        entry["task"]: (entry.get("answer_sha256") or "").strip().lower()
        for entry in doc["tasks"]
    }


def load_existing(path: str) -> list[dict[str, str]]:
    if not os.path.isfile(path):
        return []
    with open(path, "r", encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


def write_atomic(path: str, rows: list[dict[str, str]]):
    temporary = path + ".tmp"
    # The committed census uses CRLF line endings; preserve them so only the
    # targeted row changes.
    with open(temporary, "w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=COLUMNS, lineterminator="\r\n")
        writer.writeheader()
        writer.writerows(rows)
    os.replace(temporary, path)


def load_observation_hints(directory: str) -> dict[str, dict[str, str]]:
    """Map task -> the accepted certificate's answer digest and exposure.

    A bound observation records the answer that the accepted certificate was
    built from (`observation.answer_sha256`) and the exposure class.  The
    census uses both: it emits in the mode whose bytes equal that answer (a
    `demont` certificate is the `partial` emission, everything else the
    `answer` emission) and it passes `--develop` for a task the exposure ledger
    records `development-exposed`.  Both are measured, not chosen per task.
    """
    hints: dict[str, dict[str, str]] = {}
    if not directory or not os.path.isdir(directory):
        return hints
    for name in sorted(os.listdir(directory)):
        path = os.path.join(directory, name, "observation.json")
        if not os.path.isfile(path):
            continue
        try:
            with open(path, "r", encoding="utf-8") as handle:
                record = json.load(handle)
        except (OSError, json.JSONDecodeError):
            continue
        if not isinstance(record, dict):
            continue
        task = str(record.get("task") or "").strip()
        if not task:
            continue
        observation = record.get("observation")
        answer = ""
        if isinstance(observation, dict):
            answer = str(observation.get("answer_sha256") or "").strip().lower()
        exposure = str(record.get("exposure") or "").strip()
        hints[task] = {"answer_sha256": answer, "exposure": exposure}
    return hints


def load_object_paths(path: str) -> dict[str, str]:
    """task -> repository-relative compiled object from the binding table."""
    found: dict[str, str] = {}
    if not os.path.isfile(path):
        return found
    with open(path, "r", encoding="utf-8", newline="") as handle:
        for row in csv.DictReader(handle):
            task = (row.get("task") or "").strip()
            object_path = (row.get("object_path") or "").strip()
            if task and object_path:
                found[task] = object_path
    return found


def load_spent_manifests(paths: list[str]) -> dict[str, str]:
    """task -> the first spent manifest that lists it.

    A spent manifest is either `{"spent": [...]}` (the union ledger) or
    `{"spent": {task: reason}}` (a scoped scratch allow-list).  Several
    manifests may be supplied; a task admitted by more than one is bound to the
    first, so the recorded `--spent-manifest` path is stable.
    """
    found: dict[str, str] = {}
    for path in paths:
        if not os.path.isfile(path):
            continue
        try:
            with open(path, "r", encoding="utf-8") as handle:
                spent = json.load(handle).get("spent") or {}
        except (OSError, json.JSONDecodeError):
            continue
        if isinstance(spent, dict):
            ids = spent.keys()
        elif isinstance(spent, list):
            ids = spent
        else:
            continue
        for task in ids:
            found.setdefault(str(task), path)
    return found


def resolve_query(
    task: str,
    problems_cache: dict,
    sealed_queries: str = SEALED_QUERIES,
    problems_path: str = PROBLEMS,
    query_cache: str = QUERY_CACHE,
) -> str | None:
    """The measured specification file: a sealed query, else the problem-set query.

    The sealed population query is byte-identical to the benchmark `query`
    field where both exist; when no sealed file exists the query is written
    from the problem set given on the command line (a benchmark artefact, never
    the human proof) into a git-ignored cache so the emitter can read it
    wholesale.  The sealed-query directory, problem-set file and query cache all
    come from the caller so the CLI options are the single source of truth.
    """
    sealed = os.path.join(sealed_queries, f"{task}.txt")
    if os.path.isfile(sealed):
        return os.path.relpath(sealed, ROOT)
    if "document" not in problems_cache:
        with open(problems_path, "r", encoding="utf-8") as handle:
            problems_cache["document"] = json.load(handle)
    document = problems_cache["document"]
    entry = document.get(task) if isinstance(document, dict) else None
    text = entry.get("query") if isinstance(entry, dict) else None
    if not isinstance(text, str) or not text.strip():
        return None
    os.makedirs(query_cache, exist_ok=True)
    path = os.path.join(query_cache, f"{task}.txt")
    with open(path, "w", encoding="utf-8", newline="") as handle:
        handle.write(text)
    return os.path.relpath(path, ROOT)


def emit_one(
    task: str,
    audit_answer: str,
    revision: str,
    spent_manifests: dict[str, str],
    source_identity: str,
    hint: dict[str, str] | None = None,
    object_path: str | None = None,
    query_path: str | None = None,
) -> dict[str, str]:
    arch = task.split(".", 1)[0]
    emitter_path = ed.EMITTER.get(arch)
    if emitter_path is None:
        raise SystemExit(f"no emitter for arch {arch!r} (task {task})")
    emitter_rel = os.path.relpath(emitter_path, ROOT)
    emitter_abs = os.path.join(ROOT, emitter_rel)
    if not os.path.isfile(emitter_abs):
        raise SystemExit(f"emitter binary missing: {emitter_rel}")
    out_rel = f"{OUT_XIICI349}/{task}.answer.txt"
    out_abs = os.path.join(ROOT, out_rel)
    os.makedirs(os.path.dirname(out_abs), exist_ok=True)

    wanted = (hint or {}).get("answer_sha256") or ""
    develop = (hint or {}).get("exposure") == "development-exposed"
    modes = ["answer"]
    if wanted:
        modes.append("partial")

    chosen = None
    for mode in modes:
        if os.path.exists(out_abs):
            os.remove(out_abs)
        argv = [emitter_rel, "--task", task, "--mode", mode, "--out", out_rel]
        if object_path:
            argv += ["--object", object_path]
        if query_path:
            argv += ["--query", query_path]
        if task in spent_manifests:
            manifest = os.path.relpath(spent_manifests[task], ROOT)
            argv += ["--spent", "--spent-manifest", manifest]
        elif develop:
            argv += ["--develop"]
        completed = subprocess.run(
            argv, cwd=ROOT, capture_output=True, text=True, check=False
        )
        if completed.returncode != 0 or not os.path.isfile(out_abs):
            tail = (completed.stderr.strip() or completed.stdout.strip()).splitlines()
            raise SystemExit(
                f"emitter refused {task}: rc={completed.returncode} "
                f"{tail[-1] if tail else '(no output)'}"
            )
        emitted = sha256_file(out_abs)
        if chosen is None:
            chosen = (argv, mode, emitted)
        if wanted and emitted == wanted:
            chosen = (argv, mode, emitted)
            break
    argv, mode, emitted = chosen
    # A non-default emission mode is visible in the recorded command.
    if not ed.is_hex64(audit_answer):
        raise SystemExit(f"audit answer for {task} is not a 64-hex digest")
    emitter = sha256_file(emitter_abs)
    return {
        "task": task,
        "emission_path": "standard",
        "emitted_sha256": emitted,
        "audit_sha256": audit_answer,
        "matches": "yes" if emitted == audit_answer else "no",
        "command": " ".join(argv),
        "compiler_revision": revision,
        "emitter_sha256": emitter,
        "emitter_bytes_sha256": emitter,
        "emitter_source_sha256": source_identity,
    }


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--task", action="append", default=[], dest="tasks")
    parser.add_argument("--tasks-file")
    parser.add_argument("--audit", default=AUDIT)
    parser.add_argument("--out", default=CENSUS)
    parser.add_argument("--compiler-revision")
    parser.add_argument(
        "--spent-manifest",
        action="append",
        default=[SPENT],
        dest="spent_manifests",
    )
    parser.add_argument(
        "--observations",
        default=os.path.join(ROOT, "research", "axis-a", "observations"),
    )
    parser.add_argument("--artifact-bindings", default=ARTIFACT_BINDINGS)
    parser.add_argument("--problems", default=PROBLEMS)
    parser.add_argument("--sealed-queries", default=SEALED_QUERIES)
    args = parser.parse_args(argv)

    tasks = list(args.tasks)
    if args.tasks_file:
        with open(args.tasks_file, "r", encoding="utf-8") as handle:
            tasks += [
                line.strip()
                for line in handle
                if line.strip() and not line.lstrip().startswith("#")
            ]
    tasks = list(dict.fromkeys(tasks))
    if not tasks:
        parser.error("give at least one --task or a --tasks-file")

    audit_answers = load_audit_answers(args.audit)
    spent_manifests = load_spent_manifests(args.spent_manifests)
    revision = args.compiler_revision or git_head()
    # The source identity is measured once from the tree that produced this
    # census; it records *what code was built*, not a compiler rebuild claim.
    source_identity = ed.emitter_source_identity()
    hints = load_observation_hints(args.observations)
    objects = load_object_paths(args.artifact_bindings)
    problems_cache: dict = {}

    replaced = {}
    for task in tasks:
        if task not in audit_answers:
            raise SystemExit(f"audit has no row for {task}")
        replaced[task] = emit_one(
            task,
            audit_answers[task],
            revision,
            spent_manifests,
            source_identity,
            hints.get(task),
            objects.get(task),
            resolve_query(
                task,
                problems_cache,
                args.sealed_queries,
                args.problems,
            ),
        )

    existing = load_existing(args.out)
    merged: dict[str, dict[str, str]] = {}
    for row in existing:
        merged[row["task"]] = {column: row.get(column, "") for column in COLUMNS}
    merged.update(replaced)
    rows = [merged[task] for task in sorted(merged)]
    write_atomic(args.out, rows)

    print(f"wrote {args.out} rows={len(rows)}")
    print(f"compiler_revision {revision}")
    print(f"emitter_source_sha256 {source_identity}")
    for task in tasks:
        row = replaced[task]
        print(
            f"  {task} emitted={row['emitted_sha256']} "
            f"audit={row['audit_sha256']} matches={row['matches']} "
            f"emitter={row['emitter_sha256']}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
