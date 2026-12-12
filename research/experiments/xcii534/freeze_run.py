#!/usr/bin/env python3
"""T11.92.12 — pre-run freeze for the XCII.534 held-out kernel sweep.

A sweep that can start from a different emitter, a different ``pass_close.rs``,
a different git revision, or a different population than the one it was set up
against is not a frozen experiment.  This module records, once, the digests that
must not move:

* ``target/debug/emit_x86`` (sha256),
* ``src/tools/arith_derive/pass_close.rs`` (sha256),
* the git revision (HEAD),
* the held-out seed 5334,
* the generated population manifest (path + sha256).

Write it with ``python3 freeze_run.py --write``.  ``run_sweep.py`` calls
:func:`check_freeze` before the first variant and again after the last, and
refuses when the file is missing or any recorded digest / revision / seed
differs from the live value.
"""

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]

EMITTER = "target/debug/emit_x86"
PASS_CLOSE = "src/tools/arith_derive/pass_close.rs"
MANIFEST = "research/experiments/xcii534/generator-manifest.json"
FREEZE = "research/experiments/xcii534/sweep-freeze.json"

# Held-out seed; must equal the seed recorded in the population manifest.
SEEDS = {"schedule_reordering": 5334}

# Keys that bind the sweep to the frozen inputs; a change in any is a refusal.
DIGEST_KEYS = ("emitter_sha256", "pass_close_sha256", "git_revision",
               "population_manifest_sha256", "seeds")


class FreezeError(RuntimeError):
    """The freeze file is missing or disagrees with the live tree."""


def sha256_file(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def git_revision(repo=REPO):
    return subprocess.run(
        ["git", "--no-optional-locks", "rev-parse", "HEAD"],
        cwd=str(repo), capture_output=True, text=True, check=True,
    ).stdout.strip()


def compute_freeze(repo=REPO):
    """The freeze record derived from the live tree."""
    repo = Path(repo)
    return {
        "deliverable": "T11.92.12",
        "experiment": "XCII.534",
        "emitter_path": EMITTER,
        "emitter_sha256": sha256_file(repo / EMITTER),
        "pass_close_path": PASS_CLOSE,
        "pass_close_sha256": sha256_file(repo / PASS_CLOSE),
        "git_revision": git_revision(repo),
        "seeds": dict(SEEDS),
        "population_manifest_path": MANIFEST,
        "population_manifest_sha256": sha256_file(repo / MANIFEST),
    }


def write_freeze(path=None, repo=REPO):
    """Record the freeze now.  Overwrites an existing file."""
    path = Path(path) if path is not None else Path(repo) / FREEZE
    data = compute_freeze(repo)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n")
    return data


def check_freeze(path=None, repo=REPO):
    """Return the frozen record, or raise :class:`FreezeError`.

    Refuses when the file is absent, or when any recorded digest / revision /
    seed differs from the live tree.  The error names exactly which keys moved.
    """
    path = Path(path) if path is not None else Path(repo) / FREEZE
    if not path.is_file():
        raise FreezeError(
            f"freeze file missing: {path}; run 'freeze_run.py --write' first")

    frozen = json.loads(path.read_text())
    live = compute_freeze(repo)
    changed = [key for key in DIGEST_KEYS if frozen.get(key) != live.get(key)]
    if changed:
        detail = "; ".join(
            f"{key} frozen={frozen.get(key)} live={live.get(key)}" for key in changed)
        raise FreezeError(f"freeze mismatch: {detail}")
    return frozen


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--write", action="store_true", help="(re)write the freeze file")
    group.add_argument("--check", action="store_true", help="verify the freeze file")
    parser.add_argument("--file", default=None, help="freeze path (default: repo default)")
    args = parser.parse_args(argv)

    if args.write:
        data = write_freeze(args.file)
        print("wrote freeze:", json.dumps(data, sort_keys=True))
        return 0

    try:
        frozen = check_freeze(args.file)
    except FreezeError as exc:
        print(f"freeze check FAILED: {exc}", file=sys.stderr)
        return 1
    print("freeze matches:", json.dumps({k: frozen[k] for k in DIGEST_KEYS}, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
