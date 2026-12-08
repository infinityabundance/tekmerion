#!/usr/bin/env python3
"""Compare the Go harness's replies against the committed Python oracle.

Reads two JSONL files produced by ``main.go`` (cases, results), recomputes each
case with ``research/specs/go_addmulvvw_oracle.py`` (including its bound
assertions, via the ``check_*`` wrappers), and prints

    differential_cases <N> mismatches <0>

on success.  Exit status 1 on any mismatch.  Deterministic: comparison is per
case, in file order, against the oracle model -- no shared random stream.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))  # research/specs
import go_addmulvvw_oracle as O  # noqa: E402


def parse(xs):
    return [int(v, 16) for v in xs]


def main(cases_path, results_path):
    with open(cases_path) as f:
        cases = [json.loads(line) for line in f]
    with open(results_path) as f:
        results = [json.loads(line) for line in f]
    if len(cases) != len(results):
        raise SystemExit(f"length mismatch: {len(cases)} cases, {len(results)} results")

    bad = 0
    for case, got in zip(cases, results):
        n = case["n"]
        kind = case["kind"]
        if kind == "addmulvvw":
            z, c = O.check_addmulvvw(64, n, parse(case["x"]), int(case["y"], 16), parse(case["z"]))
        elif kind == "addvv":
            z, c = O.check_addvv(64, n, parse(case["x"]), parse(case["y"]))
        elif kind == "muladdvww":
            z, c = O.check_muladdvww(64, n, parse(case["x"]), int(case["y"], 16), int(case["r"], 16))
        elif kind == "addmulvvww":
            z, c = O.check_addmulvvww(64, n, parse(case["x"]), int(case["m"], 16),
                                      parse(case["y"]), int(case["a"], 16))
        else:
            raise SystemExit(f"unknown kind {kind}")

        if parse(got["z"]) != z or int(got["c"], 16) != c:
            bad += 1
            if bad <= 10:
                print("MISMATCH", kind, case, got)

    print("differential_cases", len(cases), "mismatches", bad)
    return 1 if bad else 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare.py CASES RESULTS")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
