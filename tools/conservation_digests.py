#!/usr/bin/env python3
"""Extract the committed kernel-statement digests for the conservation lemmas.

T11.65.3.  `.bench/conservation.log` is the transcript of

    cat tools/conservation_check.ml | .bench/hol-light-stamp3/hol.sh

The proof session prints the association list `conservation_theorems` with the
full statement of every lemma, and then one `NAME hyps=<n> stamp=[<ids>]` line
per lemma.  This script reads both from the same transcript and writes
`research/axis-a/conservation-lemmas.json`.

Digest convention (the `tools/w1_hol_capture.ml` / `tools/telescope_check.ml`
`canon` convention): take the statement text the kernel printed after the `|-`
turnstile, strip ANSI colour escapes, collapse every run of spaces, tabs and
newlines to one space, and trim.  The digest is the lowercase SHA-256 (FIPS
180-4) of that canonical string.  Line breaking therefore does not move it.

The log is the source of truth: `--check` regenerates everything in memory and
exits non-zero (printing the differences) when the committed JSON disagrees with
the log.  The default mode writes the JSON.

Usage:
    python3 tools/conservation_digests.py [--log PATH] [--out PATH] [--check]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import re
import sys

LEMMAS = ("MONT_PROLOGUE_FOLD", "M5_EQUIVALENCE", "OUTER_SHIFT_FOLD", "RADIX_FOLD")

ANSI = re.compile(r"\x1b\[[0-9;]*m")
ENTRY = re.compile(r'\("([A-Z][A-Z0-9_]*)",')


def canon(text: str) -> str:
    """The `canon` convention: collapse formatting whitespace, then trim."""
    return re.sub(r"[ \n\t\r]+", " ", text).strip()


def statements_from_list(text: str) -> dict[str, str]:
    """Read `name -> canonical statement` from the `conservation_theorems` list.

    Every entry starts with `("NAME",`.  Slicing at the next entry start avoids
    having to match nested parentheses; the trailing list delimiter (`);` or
    `)]`) is then removed from the slice.
    """
    marker = "val conservation_theorems"
    start = text.find(marker)
    if start < 0:
        raise SystemExit("conservation_digests: `conservation_theorems` not found in the log")
    block = text[start:]

    starts = [m.start() for m in ENTRY.finditer(block)]
    names = [m.group(1) for m in ENTRY.finditer(block)]
    if not starts:
        raise SystemExit("conservation_digests: no theorem entries after `conservation_theorems`")

    statements: dict[str, str] = {}
    for index, (offset, name) in enumerate(zip(starts, names)):
        end = starts[index + 1] if index + 1 < len(starts) else block.find(")]", offset)
        if end < 0:
            end = len(block)
        chunk = block[offset:end]
        if "|-" not in chunk:
            raise SystemExit(f"conservation_digests: {name} has no `|-` statement")
        statement = chunk.split("|-", 1)[1].rstrip()
        for delimiter in (");", ")]", ";"):
            if statement.endswith(delimiter):
                statement = statement[: -len(delimiter)]
                break
        statements[name] = canon(statement)
    return statements


def reports_from_log(text: str) -> dict[str, tuple[int, list[int]]]:
    """Read `name -> (hyps, stamp)` from the plain report lines.

    The same text also appears prefixed by `#` in the pretty-printer output;
    only the un-prefixed report line is the proof session's summary, so the
    regex is anchored at the start of the line.
    """
    pattern = re.compile(
        r"^([A-Z][A-Z0-9_]*) hyps=(\d+) stamp=\[([0-9; ]*)\]$", re.MULTILINE
    )
    reports: dict[str, tuple[int, list[int]]] = {}
    for match in pattern.finditer(text):
        name, hyps, stamp = match.groups()
        reports[name] = (int(hyps), [int(part) for part in stamp.split(";") if part.strip()])
    return reports


def build(log_text: str) -> dict:
    text = ANSI.sub("", log_text)
    statements = statements_from_list(text)
    reports = reports_from_log(text)

    lemmas = []
    for name in LEMMAS:
        if name not in statements:
            raise SystemExit(f"conservation_digests: {name} is missing from the theorem list")
        if name not in reports:
            raise SystemExit(f"conservation_digests: {name} has no `hyps=`/`stamp=` report line")
        hyps, stamp = reports[name]
        if hyps != 0:
            raise SystemExit(f"conservation_digests: {name} reports hyps={hyps}, expected 0")
        if stamp != [1, 2, 3]:
            raise SystemExit(
                f"conservation_digests: {name} reports stamp={stamp}, expected [1, 2, 3]"
            )
        statement = statements[name]
        lemmas.append(
            {
                "name": name,
                "hyps": hyps,
                "stamp": stamp,
                "statement_sha256": hashlib.sha256(statement.encode("utf-8")).hexdigest(),
                "statement": statement,
            }
        )

    return {
        "schema": "tekmerion.conservation-lemmas.v1",
        "ticket": "T11.65.3",
        "log": ".bench/conservation.log",
        "digest_convention": (
            "SHA-256 (FIPS 180-4) of the canonical statement: the text after the "
            "`|-` turnstile in the kernel's `conservation_theorems` list, with ANSI "
            "colour escapes removed and every run of spaces, tabs and newlines "
            "collapsed to one space and trimmed (the tools/w1_hol_capture.ml "
            "`canon` convention)."
        ),
        "lemmas": lemmas,
    }


def diff(expected: dict, actual: dict) -> list[str]:
    problems: list[str] = []
    if expected.get("schema") != actual.get("schema"):
        problems.append(f"schema: json={expected.get('schema')} log={actual.get('schema')}")
    want = {lemma["name"]: lemma for lemma in expected.get("lemmas", [])}
    got = {lemma["name"]: lemma for lemma in actual.get("lemmas", [])}
    for name in sorted(set(want) | set(got)):
        if name not in want:
            problems.append(f"{name}: present in the log but not in the JSON")
        elif name not in got:
            problems.append(f"{name}: present in the JSON but not in the log")
        else:
            for key in ("hyps", "stamp", "statement_sha256", "statement"):
                if want[name].get(key) != got[name].get(key):
                    problems.append(
                        f"{name}.{key}: json={want[name].get(key)!r} log={got[name].get(key)!r}"
                    )
    return problems


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    root = pathlib.Path(__file__).resolve().parents[1]
    parser.add_argument("--log", type=pathlib.Path, default=root / ".bench" / "conservation.log")
    parser.add_argument(
        "--out",
        type=pathlib.Path,
        default=root / "research" / "axis-a" / "conservation-lemmas.json",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="do not write; fail when the committed JSON disagrees with the log",
    )
    args = parser.parse_args(argv)

    if not args.log.is_file():
        print(f"conservation_digests: log missing: {args.log}", file=sys.stderr)
        return 2
    generated = build(args.log.read_text(encoding="utf-8", errors="replace"))

    if args.check:
        if not args.out.is_file():
            print(f"conservation_digests: committed JSON missing: {args.out}", file=sys.stderr)
            return 2
        committed = json.loads(args.out.read_text(encoding="utf-8"))
        problems = diff(committed, generated)
        if problems:
            print("conservation_digests: DRIFT", file=sys.stderr)
            for problem in problems:
                print(f"  {problem}", file=sys.stderr)
            return 1
        print(f"conservation_digests: OK ({args.out} matches {args.log})")
        for lemma in generated["lemmas"]:
            print(f"  {lemma['name']} hyps={lemma['hyps']} stamp={lemma['stamp']} sha256={lemma['statement_sha256']}")
        return 0

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(generated, indent=2) + "\n", encoding="utf-8")
    print(f"conservation_digests: wrote {args.out}")
    for lemma in generated["lemmas"]:
        print(f"  {lemma['name']} hyps={lemma['hyps']} stamp={lemma['stamp']} sha256={lemma['statement_sha256']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
