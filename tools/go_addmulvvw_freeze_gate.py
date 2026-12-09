#!/usr/bin/env python3
"""Freeze hook for the Go `addMulVVW1024` specification (T11.63.4.1/.2).

RULE (enforced by this script)
------------------------------
A specification statement may be marked **frozen** (i.e. a `frozen_utc` may be
written for it in `research/specs/go-addmulvvw-freeze.json`, or it may be used
as the statement of a run) **only if** the concrete-instance gate accepts it:

    tools/go_addmulvvw_freeze_gate.py --statement <FILE>

exits 0.  The hook runs `tools/run_go_addmulvvw_concrete_gate.sh
--freeze-check <FILE>`, which compiles and runs `tools/go_addmulvvw_concrete_gate.ml`
under `tools/cap.sh 12G` and instantiates the statement's postcondition with
concrete vectors, reducing each instance with `NUM_REDUCE_CONV`.

The superseded `go-addmulvvw-statement.txt` fails this gate on `V0_falsifier`
(it reads a limb count of 128), so it can never be (re)frozen.  The corrected
`go-addmulvvw-statement-r2.txt` passes.

This is the reproducible check; wiring it into CI is not required by the task.
The rule and the recorded command/output are also documented in the receipt
`research/receipts/xcii365-go-addmulvvw-concrete-gate.md`.

Usage:
    tools/go_addmulvvw_freeze_gate.py --statement FILE
Exit status: 0 iff the gate accepts (and the statement may be frozen).
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUNNER = ROOT / "tools" / "run_go_addmulvvw_concrete_gate.sh"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--statement", required=True,
                    help="statement file to gate before freezing")
    args = ap.parse_args()

    statement = Path(args.statement)
    if not statement.is_absolute():
        statement = (Path.cwd() / statement)
    statement = statement.resolve()

    cmd = [str(RUNNER), "--freeze-check", str(statement)]
    print("$ " + " ".join(cmd), flush=True)
    proc = subprocess.run(cmd)
    if proc.returncode == 0:
        print("FROZEN %s: concrete-instance gate PASS" % statement, flush=True)
        return 0
    print("REFUSED %s: concrete-instance gate FAIL (rc=%d); not frozen"
          % (statement, proc.returncode), file=sys.stderr, flush=True)
    return 1


if __name__ == "__main__":
    sys.exit(main())
