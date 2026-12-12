#!/usr/bin/env python3
"""T11.93.1 — pre-run freeze for the combined XCII.548 held-out sweep.

One experiment identity covers the whole run: all three operators, all three
seeds, one population, one emitter, one ``pass_close.rs``, one kernel, one
configuration and one budget.

The identity tuple (see ``experiment_identity.py``) contains the emitter, the
``pass_close.rs`` source, the git revision, the generator, the *combined*
population manifest, the three seeds, the HOL kernel + approved library digests,
the declared ``TEKMERION_*`` configuration and the run budgets.  Its canonical
hash is ``experiment_id``; it is written here and into every per-variant
manifest row.

Write it with ``python3 freeze_run.py --write``.  ``run_sweep.py`` calls
:func:`check_freeze` before the first variant and again after the last.  A change
in **any** component refuses, and the error names the changed key.
"""

import argparse
import json
import sys
from pathlib import Path

# Shared identity code lives one directory up (research/experiments/).
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import experiment_identity as identity_lib  # noqa: E402

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]

DELIVERABLE = "T11.93.1"
EXPERIMENT = "XCII.548"
EMITTER = "target/debug/emit_x86"
PASS_CLOSE = "src/tools/arith_derive/pass_close.rs"
GENERATOR = "research/experiments/xcii464/generate_variants.py"
POPULATION = "research/experiments/xcii548/generator-manifest.json"
MANIFEST = "research/experiments/xcii548/variant-manifest.json"
FREEZE = "research/experiments/xcii548/sweep-freeze.json"

HOL_ENTRY_FILES = (
    ".bench/hol-light-stamp3/hol.sh",
    ".bench/hol-light-stamp3/hol_lib.cmxa",
)
LIBRARY_FILES = (
    ".bench/xcii34/gen/x25_prelude_x86.cmx",
    ".bench/xcii34/gen/x25_prelude_x86.ml",
    ".bench/xcii34/gen/x25_defs.cmx",
    ".bench/xcii34/gen/x25_defs.ml",
)

# Held-out seeds; cross-checked against the population manifest.
SEEDS = {
    "register_permutation": 5334,
    "schedule_reordering": 5335,
    "instruction_substitution": 5336,
}

BUDGETS = {"cap": "3G", "timeout": "900"}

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
    """The live identity tuple derived from the working tree and HEAD."""
    return identity_lib.build_identity(SPEC, repo)


def compute_freeze(repo=REPO):
    """The freeze document (identity + experiment_id) derived from the live tree."""
    return identity_lib.freeze_record(SPEC, compute_identity(repo))


def write_freeze(path=None, repo=REPO):
    """Record the freeze now, overwriting an existing file."""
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


def migrate(legacy_path, path=None, repo=REPO):
    """Rewrite a legacy (digest-only) freeze with the full identity.

    An emitter binary is not in git, so the historical emitter / pass_close /
    revision / seeds are preserved from the legacy file; everything else is
    re-derived from the live tree at that revision.  This is idempotent and is
    how the committed historical freeze file was migrated.
    """
    legacy = json.loads(Path(legacy_path).read_text())
    revision = legacy.get("git_revision") or identity_lib.git_revision(repo)
    seeds = legacy.get("seeds") or dict(SEEDS)
    recorded_population = legacy.get("population_manifest_sha256")
    identity = identity_lib.build_identity(
        SPEC,
        repo,
        revision=revision,
        emitter_sha256=legacy.get("emitter_sha256"),
        pass_close_sha256=legacy.get("pass_close_sha256"),
        seeds=seeds,
    )
    if recorded_population is not None:
        if recorded_population != identity["population_manifest_sha256"]:
            raise FreezeError(
                "legacy population_manifest_sha256 does not match the live file "
                f"(legacy={recorded_population} live="
                f"{identity['population_manifest_sha256']})")
    data = identity_lib.freeze_record(SPEC, identity)
    path = Path(path) if path is not None else Path(repo) / FREEZE
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n")
    return data


def check_freeze(path=None, repo=REPO, live=None):
    """Return the frozen record, or raise :class:`FreezeError`.

    Refuses when the file is absent, when ``experiment_id`` does not hash its
    own identity, when a scalar mirror drifts from the identity, or when any
    leaf of the recorded identity differs from the live tuple.  The message
    names every changed key.

    A dirty ``src/`` refuses before anything is compared: the identity binds the
    committed ``src/`` tree, so an uncommitted edit means the tree no longer
    corresponds to the freeze.
    """
    identity_lib.require_clean_src(repo)
    path = Path(path) if path is not None else Path(repo) / FREEZE
    if not path.is_file():
        raise FreezeError(
            f"freeze file missing: {path}; run 'freeze_run.py --write' first")

    frozen = json.loads(path.read_text())
    recorded = frozen.get("identity")
    if not isinstance(recorded, dict):
        raise FreezeError(
            f"freeze has no identity block: {path}; run 'freeze_run.py --write'")

    expected = identity_lib.experiment_id(recorded)
    if frozen.get("experiment_id") != expected:
        raise FreezeError(
            f"experiment_id {frozen.get('experiment_id')} does not hash its identity "
            f"({expected})")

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
            f"{key} frozen={frozen_value!r} live={live_value!r}"
            for key, frozen_value, live_value in changed)
        raise FreezeError(f"freeze mismatch: {detail}")
    return frozen


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--write", action="store_true", help="(re)write the freeze file")
    group.add_argument("--check", action="store_true", help="verify the freeze file")
    group.add_argument(
        "--migrate", metavar="OLD",
        help="rewrite a legacy freeze, preserving its emitter/revision/seeds")
    group.add_argument(
        "--stamp-manifest", metavar="MANIFEST",
        help="write experiment_id into a per-variant manifest and every row")
    parser.add_argument("--file", default=None, help="freeze path (default: repo default)")
    args = parser.parse_args(argv)

    if args.stamp_manifest:
        path = Path(args.file) if args.file else Path(REPO) / FREEZE
        data = identity_lib.stamp_manifest(args.stamp_manifest, path, REPO)
        print("stamped manifest:", args.stamp_manifest,
              "experiment_id=", data["experiment_id"], "rows=",
              len(data.get("variants", [])))
        return 0

    if args.migrate:
        data = migrate(args.migrate, args.file)
        print("migrated freeze:", json.dumps(
            {"experiment_id": data["experiment_id"]}, sort_keys=True))
        return 0

    if args.write:
        data = write_freeze(args.file)
        print("wrote freeze:", json.dumps(
            {"experiment_id": data["experiment_id"]}, sort_keys=True))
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
