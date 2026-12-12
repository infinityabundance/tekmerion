#!/usr/bin/env python3
"""T11.95.4 / XCII.555 — pre-run freeze of the clean-object constructor test.

The run is bound to a full *experiment identity* (see
``research/experiments/experiment_identity.py``): emitter digest, the
``pass_close.rs`` source, the git revision, the ``src/`` tree object id, the
mechanical generator, the population manifest, the HOL kernel + approved
prelude digests, the declared ``TEKMERION_*`` configuration and the run budgets.
Its canonical hash is ``experiment_id``.

Write it with ``python3 freeze_run.py --write``; verify with ``--check``.  The
check refuses if ``src/`` is dirty or if any leaf of the identity has moved,
naming the changed key.

The freeze is an *identity attestation*, not a sealed-census seal.  The
synthetic permuted object has no human proof and is not a census target.
"""

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import experiment_identity as identity_lib  # noqa: E402

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]

DELIVERABLE = "T11.95.4"
EXPERIMENT = "XCII.555"
EMITTER = "target/release/emit"
PASS_CLOSE = "src/tools/arith_derive/pass_close.rs"
GENERATOR = "research/experiments/xcii555/make_permuted.py"
POPULATION = "research/experiments/xcii555/population.json"
MANIFEST = "research/experiments/xcii555/variant-manifest.json"
FREEZE = "research/experiments/xcii555/sweep-freeze.json"

HOL_ENTRY_FILES = (
    ".bench/hol-light-stamp3/hol.sh",
    ".bench/hol-light-stamp3/hol_lib.cmxa",
)
LIBRARY_FILES = (
    ".bench/xcii34/gen/x25_prelude_arm.cmx",
    ".bench/xcii34/gen/x25_prelude_arm.ml",
    ".bench/xcii34/gen/x25_defs.cmx",
    ".bench/xcii34/gen/x25_defs.ml",
    ".bench/xcii34/gen/x25_prelude_x86.cmx",
    ".bench/xcii34/gen/x25_prelude_x86.ml",
)

SEEDS = {}
BUDGETS = {"cap": "3G", "timeout": "600"}

SPEC = {
    "deliverable": DELIVERABLE,
    "experiment": EXPERIMENT,
    "emitter_path": EMITTER,
    "pass_close_path": PASS_CLOSE,
    "generator_path": GENERATOR,
    "population_path": POPULATION,
    "manifest_path": MANIFEST,
    "hol_entry_files": HOL_ENTRY_FILES,
    "library_files": LIBRARY_FILES,
    "seeds": SEEDS,
    "budgets": BUDGETS,
}

FreezeError = identity_lib.IdentityError


def compute_identity(repo=REPO):
    return identity_lib.build_identity(SPEC, repo)


def compute_freeze(repo=REPO):
    return identity_lib.freeze_record(SPEC, compute_identity(repo))


def write_freeze(path=None, repo=REPO):
    path = Path(path) if path is not None else Path(repo) / FREEZE
    data = compute_freeze(repo)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n")
    return data


_MIRROR_KEYS = (
    "emitter_sha256",
    "pass_close_sha256",
    "git_revision",
    "src_tree_sha256",
    "src_clean",
    "seeds",
    "population_manifest_sha256",
)


def check_freeze(path=None, repo=REPO, live=None):
    identity_lib.require_clean_src(repo)
    path = Path(path) if path is not None else Path(repo) / FREEZE
    if not path.is_file():
        raise FreezeError(f"freeze file missing: {path}; run 'freeze_run.py --write' first")
    frozen = json.loads(path.read_text())
    recorded = frozen.get("identity")
    if not isinstance(recorded, dict):
        raise FreezeError(f"freeze has no identity block: {path}")
    expected = identity_lib.experiment_id(recorded)
    if frozen.get("experiment_id") != expected:
        raise FreezeError(
            f"experiment_id {frozen.get('experiment_id')} does not hash its identity ({expected})")
    for key in _MIRROR_KEYS:
        if key in frozen and frozen[key] != recorded.get(key):
            raise FreezeError(
                f"freeze {key} does not match identity.{key} "
                f"(frozen={frozen[key]!r} identity={recorded.get(key)!r})")
    if live is None:
        live = compute_identity(repo)
    changed = identity_lib.diff_identity(recorded, live)
    if changed:
        detail = "; ".join(
            f"{key} frozen={fv!r} live={lv!r}" for key, fv, lv in changed)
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
        print("wrote freeze:", json.dumps({"experiment_id": data["experiment_id"]}, sort_keys=True))
        return 0
    try:
        frozen = check_freeze(args.file)
    except FreezeError as exc:
        print(f"freeze check FAILED: {exc}", file=sys.stderr)
        return 1
    print("freeze matches experiment_id=", frozen["experiment_id"], sep="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
