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
                                     [--spent-manifest PATH]
    python3 tools/emission_census.py --tasks-file FILE [--audit PATH]

The default `--audit` is the resolver's current-identity audit
(`research/receipts/xcii329-accepted-identity-audit.json`); pass a newer audit
to bind a refreshed identity.  The default `--out` is the committed census.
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


def emit_one(
    task: str,
    audit_answer: str,
    revision: str,
    spent: set[str],
    source_identity: str,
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
    argv = [emitter_rel, "--task", task, "--mode", "answer", "--out", out_rel]
    if task in spent:
        argv += ["--spent", "--spent-manifest", ".bench/xcii39/spent-union.json"]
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
    parser.add_argument("--spent-manifest", default=SPENT)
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
    spent = set()
    if os.path.isfile(args.spent_manifest):
        with open(args.spent_manifest, "r", encoding="utf-8") as handle:
            spent = set(json.load(handle).get("spent") or [])
    revision = args.compiler_revision or git_head()
    # The source identity is measured once from the tree that produced this
    # census; it records *what code was built*, not a compiler rebuild claim.
    source_identity = ed.emitter_source_identity()

    replaced = {}
    for task in tasks:
        if task not in audit_answers:
            raise SystemExit(f"audit has no row for {task}")
        replaced[task] = emit_one(
            task, audit_answers[task], revision, spent, source_identity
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
