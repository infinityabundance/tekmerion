#!/usr/bin/env python3
"""Synthetic construction engine for the sealed-harness self-test.

THIS IS NOT A COMPILER AND IS NOT A BENCHMARK CLAIM.  It validates sentinel
markers in a miniature synthetic object and specification so that
`tools/sealed_bench.py` can be exercised offline.  It proves no theorem, reads
no machine code, and never reads or writes anything under `proofs/`.

The harness runs it once per target with the object, specification and answer
path.  It exits 0 only when both sentinels are the canonical 4-limb add; it
exits 1 (the controlled refusal status) otherwise.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import sys


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--arch", required=True)
    parser.add_argument("--object", required=True)
    parser.add_argument("--statement", required=True)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    runlog = os.environ.get("SYNTHETIC_RUNLOG")
    if runlog:
        with open(runlog, "a", encoding="utf-8") as handle:
            handle.write(f"RUN {args.arch} {os.path.basename(args.object)}\n")

    with open(args.object, "rb") as handle:
        obj = handle.read()
    with open(args.statement, "rb") as handle:
        statement = handle.read()

    # Negative control: force an answer even for an invalid target, so the
    # harness can be tested for classifying an incorrect acceptance correctly.
    if os.environ.get("SYNTHETIC_FORCE_PROVE") == "1":
        with open(args.out, "w", encoding="utf-8") as handle:
            handle.write(
                "synthetic-forced-answer arch={} sha256={}\n".format(
                    args.arch, hashlib.sha256(obj).hexdigest()
                )
            )
        return 0

    if not obj.startswith(b"SEALED-SYNTHETIC-OBJECT v1\n"):
        print("refused: synthetic object header missing", file=sys.stderr)
        return 1
    if b"op=add" not in obj or b"limbs=4" not in obj:
        print("refused: synthetic object is not a 4-limb add", file=sys.stderr)
        return 1
    if b"statement=synthetic-add-4limb" not in statement:
        print("refused: specification does not state a 4-limb add", file=sys.stderr)
        return 1
    if b"conclusion=correct" not in statement:
        print("refused: specification conclusion is not the canonical residue", file=sys.stderr)
        return 1

    with open(args.out, "w", encoding="utf-8") as handle:
        handle.write(
            "synthetic-answer arch={} sha256={}\n".format(
                args.arch, hashlib.sha256(obj).hexdigest()
            )
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
