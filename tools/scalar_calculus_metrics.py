#!/usr/bin/env python3
"""Deterministic before/after code metrics for the shared scalar arithmetic
calculus consolidation (T11.116.20).

Reads two committed git trees (``--base-ref`` and ``--after-ref``) and writes a
stable JSON report (no timestamps, sorted keys/entries) with:

* per-file line/byte counts before and after;
* the shared primitive API declarations added in
  ``src/tools/arith_derive/scalar_calculus.rs``;
* reuse call-site counts in the refactored constructors
  (``weighted_sum.rs`` and ``montgomery.rs``);
* total lines of the consolidated modules before and after.

It reads no proof file, runs no kernel and makes no proof-cost claim.

Usage:
    python3 tools/scalar_calculus_metrics.py --base-ref <sha> --after-ref <sha>
    python3 tools/scalar_calculus_metrics.py --base-ref <sha> --after-ref <sha> --out FILE
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

SCHEMA = "tekmerion.scalar-calculus-metrics/1"
TASK = "T11.116.20"
ROOT = Path(__file__).resolve().parent.parent

FILES = [
    "src/tools/arith_derive/scalar_calculus.rs",
    "src/tools/arith_derive/mod.rs",
    "src/tools/arith_derive/weighted_sum.rs",
    "src/tools/arith_derive/montgomery.rs",
    "src/tools/arith_derive/relational_ir.rs",
    "tests/t11_116_20_scalar_calculus.rs",
]

REUSED_MODULES = [
    "src/tools/arith_derive/weighted_sum.rs",
    "src/tools/arith_derive/montgomery.rs",
]

CONSOLIDATED = [
    "src/tools/arith_derive/mod.rs",
    "src/tools/arith_derive/weighted_sum.rs",
    "src/tools/arith_derive/montgomery.rs",
]

PRIMITIVE_CALLS = [
    "LocalLimbProductCarry::new",
    "LimbSplit::new",
    "carry_recurrence(",
    "PositionalLimbSum::new",
]

DECL_RE = re.compile(
    r"(?m)^\s*pub\s+(?:(const)\s+)?(fn|struct|enum)\s+([A-Za-z0-9_]+)"
)
IMPORT_RE = re.compile(r"(?m)^\s*use\s+super::scalar_calculus(?:::|\s*;)")


def git_show(ref: str, path: str) -> bytes | None:
    result = subprocess.run(
        ["git", "--no-optional-locks", "-C", str(ROOT), "show", f"{ref}:{path}"],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if result.returncode != 0:
        return None
    return result.stdout


def rev_parse(ref: str) -> str:
    result = subprocess.run(
        ["git", "--no-optional-locks", "-C", str(ROOT), "rev-parse", "--verify", ref],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise SystemExit(f"scalar_calculus_metrics: cannot resolve {ref}: {result.stderr.strip()}")
    return result.stdout.strip()


def text_of(data: bytes | None) -> str | None:
    return None if data is None else data.decode("utf-8")


def line_count(text: str | None) -> int:
    return 0 if text is None else len(text.splitlines())


def primitive_declarations(text: str | None) -> list[dict]:
    if text is None:
        return []
    found = []
    for is_const, kind, name in DECL_RE.findall(text):
        found.append(
            {
                "kind": "const fn" if is_const else kind,
                "name": name,
            }
        )
    found.sort(key=lambda item: (item["kind"], item["name"]))
    return found


def reuse_counts(text: str | None) -> dict:
    if text is None:
        return {
            "scalar_calculus_imports": 0,
            "primitive_call_sites": {name: 0 for name in PRIMITIVE_CALLS},
        }
    return {
        "scalar_calculus_imports": len(IMPORT_RE.findall(text)),
        "primitive_call_sites": {
            name: text.count(name) for name in PRIMITIVE_CALLS
        },
    }


def build_document(base_ref: str, after_ref: str) -> dict:
    base = rev_parse(base_ref)
    after = rev_parse(after_ref)
    files = []
    for path in FILES:
        before_text = text_of(git_show(base, path))
        after_text = text_of(git_show(after, path))
        before_lines = line_count(before_text)
        after_lines = line_count(after_text)
        files.append(
            {
                "path": path,
                "before_present": before_text is not None,
                "before_lines": before_lines,
                "before_bytes": 0 if before_text is None else len(before_text.encode("utf-8")),
                "after_present": after_text is not None,
                "after_lines": after_lines,
                "after_bytes": 0 if after_text is None else len(after_text.encode("utf-8")),
                "delta_lines": after_lines - before_lines,
            }
        )

    shared_text = text_of(
        git_show(after, "src/tools/arith_derive/scalar_calculus.rs")
    )
    declarations = primitive_declarations(shared_text)

    reuse = {}
    for path in REUSED_MODULES:
        before = reuse_counts(text_of(git_show(base, path)))
        after_counts = reuse_counts(text_of(git_show(after, path)))
        reuse[path] = {
            "before": before,
            "after": after_counts,
            "delta_calls": sum(after_counts["primitive_call_sites"].values())
            - sum(before["primitive_call_sites"].values()),
        }

    before_consolidated = sum(
        line_count(text_of(git_show(base, path))) for path in CONSOLIDATED
    )
    after_consolidated = sum(
        line_count(text_of(git_show(after, path))) for path in CONSOLIDATED
    )

    return {
        "schema": SCHEMA,
        "task": TASK,
        "base_ref": base,
        "after_ref": after,
        "files": files,
        "shared_module": {
            "path": "src/tools/arith_derive/scalar_calculus.rs",
            "present": shared_text is not None,
            "lines": line_count(shared_text),
            "bytes": 0 if shared_text is None else len(shared_text.encode("utf-8")),
            "primitive_declaration_count": len(declarations),
            "primitive_declarations": declarations,
        },
        "reuse": reuse,
        "consolidated_modules": {
            "paths": CONSOLIDATED,
            "before_lines": before_consolidated,
            "after_lines": after_consolidated,
            "delta_lines": after_consolidated - before_consolidated,
        },
    }


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-ref", required=True)
    parser.add_argument("--after-ref", required=True)
    parser.add_argument("--out")
    args = parser.parse_args(argv)
    document = build_document(args.base_ref, args.after_ref)
    text = json.dumps(document, indent=2, sort_keys=True) + "\n"
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8")
        print(f"scalar_calculus_metrics: wrote {args.out}")
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
