#!/usr/bin/env python3
"""Run the shipped sealed tools on the fresh population directory.

Why this exists
---------------
``tools/extract_sealed_queries.py`` and ``tools/make_sealed_manifest.py``
hardcode the frozen-pilot paths (``research/sealed/targets.json``,
``queries.json``, ``harness-manifest.json``).  T11.86.1.3/T11.86.1.6 require a
*second* population under ``research/sealed/population2/`` and forbid touching
the frozen files.  This adapter changes only the two tools' module-level path
constants to point at this directory and then calls their unchanged logic.  It
does **not** change a rule, a digest check, or an output schema.

Usage::

    python3 research/sealed/population2/build_artifacts.py extract
    python3 research/sealed/population2/build_artifacts.py manifest
    python3 research/sealed/population2/build_artifacts.py both
    python3 research/sealed/population2/build_artifacts.py --dir DIR extract

``extract`` copies each selected task's already-retrieved
``.bench/*/<task>/query.txt`` (never a ``.ml`` proof) and writes
``queries.json``.  ``manifest`` runs the shipped builder, which refuses on any
count/path/digest disagreement and writes nothing on refusal.
"""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "tools"))


def extract(here: Path) -> int:
    import extract_sealed_queries as tool

    tool.MANIFEST = here / "targets.json"
    tool.QUERIES_DIR = here / "queries"
    return tool.main(
        [
            "--out",
            str(here / "queries.json"),
            "--queries-dir",
            str(here / "queries"),
            # XCII.527: the fresh population has no pre-retrieved query.txt, so
            # take the verbatim `query` field from the benchmark dataset.  The
            # extractor records source "problems.json#query" and the exact
            # byte digest; it never opens the .ml proof.
            "--query-from-problems",
        ]
    )


def manifest(here: Path) -> int:
    import make_sealed_manifest as tool

    tool.TARGETS = here / "targets.json"
    tool.QUERIES = here / "queries.json"
    tool.OUT = here / "harness-manifest.json"
    return tool.main()


def main(argv: list[str]) -> int:
    here = HERE
    action = None
    index = 0
    while index < len(argv):
        token = argv[index]
        if token == "--dir":
            if index + 1 >= len(argv):
                print("build_artifacts: --dir needs a path", file=sys.stderr)
                return 2
            here = Path(argv[index + 1]).resolve()
            index += 2
            continue
        if action is not None:
            print(__doc__, file=sys.stderr)
            return 2
        action = token
        index += 1
    if action not in ("extract", "manifest", "both"):
        print(__doc__, file=sys.stderr)
        return 2
    if action in ("extract", "both"):
        code = extract(here)
        if code != 0:
            return code
    if action in ("manifest", "both"):
        return manifest(here)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
