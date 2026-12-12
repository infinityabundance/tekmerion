#!/usr/bin/env python3
"""T11.93.2 / XCII.533 — pre-run freeze and two-phase (blended) record.

The sweep is bound to a full *experiment identity*, not just an emitter digest
(see ``experiment_identity.py``).  A fresh run writes a single-phase freeze with
``--write``.  XCII.533, however, was run in **two phases** around the freeze:

* phase 1 (pre-freeze, old emitter) covered register 000–049, schedule 000–025
  and substitution 000–010 (87 attempted: 77 checked + 10 failed);
* phase 2 (frozen) covered schedule 026–049 and substitution 011–049
  (63 attempted: 48 checked + 15 failed).

Three source changes landed between the phases (XCII.537, XCII.538, XCII.541),
so the emitter and ``pass_close.rs`` hash differently.  Phase 1 therefore has
its own ``experiment_id``; the historical freeze records both phases
(``--write-blended``) and the manifest stamps each row with the identity of the
phase that produced it.  The 125/150 checked total is a **blend**.

``run_sweep.py`` refuses to start from a blended record: a fresh single-engine
run needs a single-phase freeze.
"""

import argparse
import json
import sys
from copy import deepcopy
from pathlib import Path

# Shared identity code lives one directory up (research/experiments/).
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import experiment_identity as identity_lib  # noqa: E402

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]

DELIVERABLE = "T11.93.2"
EXPERIMENT = "XCII.533"
EMITTER = "target/debug/emit_x86"
PASS_CLOSE = "src/tools/arith_derive/pass_close.rs"
GENERATOR = "research/experiments/xcii464/generate_variants.py"
POPULATION = ".bench/xcii533/generator-manifest.json"
MANIFEST = "research/experiments/xcii533/variant-manifest.json"
FREEZE = "research/experiments/xcii533/sweep-freeze.json"
PHASES = "research/experiments/xcii533/phases.json"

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

SEEDS = {
    "register_permutation": 5331,
    "schedule_reordering": 5332,
    "instruction_substitution": 5333,
}
BUDGETS = {"cap": "3G", "timeout": "900"}

OPERATORS = ("register_permutation", "schedule_reordering", "instruction_substitution")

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


# ---------------------------------------------------------------------------
# Single-phase freeze (a fresh run)
# ---------------------------------------------------------------------------

def compute_identity(repo=REPO):
    """The live identity tuple derived from the working tree and HEAD."""
    return identity_lib.build_identity(SPEC, repo)


def compute_freeze(repo=REPO):
    """The freeze document (identity + experiment_id) derived from the live tree."""
    return identity_lib.freeze_record(SPEC, compute_identity(repo))


def write_freeze(path=None, repo=REPO):
    """Record a single-phase freeze now, overwriting an existing file."""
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


# ---------------------------------------------------------------------------
# Two-phase (blended) record
# ---------------------------------------------------------------------------

def _phase_for(phases, operator, index):
    """The unique phase whose range covers (operator, index), or None."""
    hits = []
    for phase in phases:
        bounds = phase["ranges"].get(operator)
        if bounds and bounds[0] <= index <= bounds[1]:
            hits.append(phase)
    if len(hits) > 1:
        raise FreezeError(
            f"{(operator, index)} is covered by more than one phase: "
            f"{[p['phase'] for p in hits]}")
    return hits[0] if hits else None


def _validate_phases(freeze):
    """Structural and cross-phase validation of a blended record."""
    phases = freeze.get("phases")
    if not isinstance(phases, list) or not phases:
        raise FreezeError("blended freeze has no phases")
    numbers = set()
    for phase in phases:
        number = phase.get("phase")
        if number in numbers:
            raise FreezeError(f"duplicate phase number {number}")
        numbers.add(number)
        identity = phase.get("identity")
        if not isinstance(identity, dict):
            raise FreezeError(f"phase {number} has no identity")
        expected = identity_lib.experiment_id(identity)
        if phase.get("experiment_id") != expected:
            raise FreezeError(
                f"phase {number} experiment_id {phase.get('experiment_id')} does not "
                f"hash its identity ({expected})")
        ranges = phase.get("ranges")
        if not isinstance(ranges, dict) or not ranges:
            raise FreezeError(f"phase {number} has no ranges")
        for op, bounds in ranges.items():
            if op not in OPERATORS:
                raise FreezeError(f"phase {number} names an unknown operator {op!r}")
            if (not isinstance(bounds, list) or len(bounds) != 2
                    or bounds[0] > bounds[1]):
                raise FreezeError(f"phase {number} range for {op} is invalid: {bounds}")
        counts = phase.get("counts") or {}
        for key in ("attempted", "checked", "failed"):
            if not isinstance(counts.get(key), int) or counts[key] < 0:
                raise FreezeError(f"phase {number} count {key} is not a non-negative int")
        if counts["checked"] + counts["failed"] != counts["attempted"]:
            raise FreezeError(
                f"phase {number} counts do not add up: "
                f"{counts['checked']}+{counts['failed']} != {counts['attempted']}")
        reconstructed = phase.get("reconstructed")
        if reconstructed is not None:
            if not isinstance(reconstructed, dict):
                raise FreezeError(f"phase {number} reconstructed is not an object")
            unknown = set(reconstructed) - set(identity)
            if unknown:
                raise FreezeError(
                    f"phase {number} marks unknown components reconstructed: "
                    f"{sorted(unknown)}")
            if any(value is not True for value in reconstructed.values()):
                raise FreezeError(
                    f"phase {number} reconstructed markers must all be true")

    # No operator/index may belong to two phases.
    for i, a in enumerate(phases):
        for b in phases[i + 1:]:
            for op, ra in a["ranges"].items():
                rb = b["ranges"].get(op)
                if rb and not (ra[1] < rb[0] or rb[1] < ra[0]):
                    raise FreezeError(
                        f"phase {a['phase']} and {b['phase']} overlap on {op}: "
                        f"{ra} vs {rb}")

    expected_ids = {f"phase{p['phase']}": p["experiment_id"] for p in phases}
    if freeze.get("experiment_ids") != expected_ids:
        raise FreezeError(
            f"experiment_ids {freeze.get('experiment_ids')} do not match the phases "
            f"({expected_ids})")


def write_blended(path=None, repo=REPO, phases_file=None):
    """Turn the current single-phase freeze into a two-phase historical record.

    Phase 2 is the recorded identity, unchanged.  Phase 1 is the same tuple with
    the phase-1 emitter / pass_close digests substituted; generator, population,
    revision, seeds, kernel, configuration and budgets stay as recorded (the
    phase-1 source revision is not separately recorded).
    """
    path = Path(path) if path is not None else Path(repo) / FREEZE
    if not path.is_file():
        raise FreezeError(
            f"no single-phase freeze at {path}; run 'freeze_run.py --write' first")
    current = json.loads(path.read_text())
    if current.get("blended"):
        base = next(p["identity"] for p in current["phases"] if p["phase"] == 2)
    else:
        base = current["identity"]
        record = identity_lib.freeze_record(SPEC, base)
        for key in _MIRROR_KEYS:
            if key in current and current[key] != record[key]:
                raise FreezeError(
                    f"current freeze {key} does not match its identity; rewrite it")

    spec = json.loads(Path(phases_file or (Path(repo) / PHASES)).read_text())
    # Bind the whole src/ tree to the base identity.  A historical identity may
    # predate the binding; ``bind_src`` derives it from the recorded revision.
    base = identity_lib.bind_src(base, repo)
    phases = []
    for phase in spec["phases"]:
        identity = deepcopy(base)
        overrides = phase.get("overrides") or {}
        unknown = set(overrides) - set(identity)
        if unknown:
            raise FreezeError(f"phase {phase['phase']} overrides unknown keys: {sorted(unknown)}")
        identity.update(overrides)
        record = {
            "phase": phase["phase"],
            "label": phase.get("label", ""),
            "identity": identity,
            "experiment_id": identity_lib.experiment_id(identity),
            "ranges": phase["ranges"],
            "counts": phase["counts"],
        }
        if phase.get("reconstructed"):
            record["reconstructed"] = dict(phase["reconstructed"])
        phases.append(record)

    record = {
        "schema": "tekmerion-sweep-freeze/2",
        "deliverable": DELIVERABLE,
        "experiment": EXPERIMENT,
        "emitter_path": EMITTER,
        "pass_close_path": PASS_CLOSE,
        "generator_path": GENERATOR,
        "population_manifest_path": POPULATION,
        "manifest_path": MANIFEST,
        "blended": True,
        "boundary_commits": spec.get("boundary_commits", []),
        "phases": phases,
        "experiment_ids": {f"phase{p['phase']}": p["experiment_id"] for p in phases},
    }
    _validate_phases(record)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(record, indent=2) + "\n")
    return record


# ---------------------------------------------------------------------------
# Verification
# ---------------------------------------------------------------------------

def load_freeze(path=None, repo=REPO):
    path = Path(path) if path is not None else Path(repo) / FREEZE
    if not path.is_file():
        raise FreezeError(
            f"freeze file missing: {path}; run 'freeze_run.py --write' first")
    return json.loads(path.read_text())


def check_freeze(path=None, repo=REPO, live=None):
    """Return the frozen record, or raise :class:`FreezeError`.

    A single-phase record is compared leaf-by-leaf against the live tuple.  A
    blended record cannot be compared to one live tuple; instead its two phase
    identities are checked for internal integrity (and the manifest is checked
    by :func:`check_manifest`).  A blended record is not a runnable freeze.

    A dirty ``src/`` refuses in every case: the identity binds the committed
    ``src/`` tree, and an uncommitted edit means the tree no longer corresponds
    to the freeze.
    """
    identity_lib.require_clean_src(repo)
    frozen = load_freeze(path, repo)

    if frozen.get("blended"):
        _validate_phases(frozen)
        return frozen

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


def check_manifest(freeze, manifest):
    """Validate every row against the phase that produced it, and reconcile counts.

    Refuses when a row lies outside every phase range, when a row carries an
    experiment_id other than its phase's, when the manifest's top-level blended
    fields disagree with the freeze, or when a phase's counted rows do not
    reconcile with the declared ``attempted/checked/failed``.
    """
    if not freeze.get("blended"):
        raise FreezeError("check_manifest needs a blended freeze")
    _validate_phases(freeze)

    if manifest.get("blended") is not True:
        raise FreezeError("blended manifest must record blended=true")
    if manifest.get("experiment_ids") != freeze["experiment_ids"]:
        raise FreezeError(
            f"manifest experiment_ids {manifest.get('experiment_ids')} do not match "
            f"the freeze {freeze['experiment_ids']}")
    declared_counts = {f"phase{p['phase']}": p["counts"] for p in freeze["phases"]}
    if manifest.get("phase_counts") != declared_counts:
        raise FreezeError(
            f"manifest phase_counts {manifest.get('phase_counts')} do not match "
            f"the freeze {declared_counts}")

    counts = {p["phase"]: {"attempted": 0, "checked": 0, "failed": 0}
              for p in freeze["phases"]}
    for row in manifest.get("variants", []):
        op = row.get("operator")
        index = row.get("index")
        phase = _phase_for(freeze["phases"], op, index)
        if phase is None:
            raise FreezeError(
                f"row {op} {index} is outside every phase range")
        expected = phase["experiment_id"]
        actual = row.get("experiment_id")
        if actual != expected:
            raise FreezeError(
                f"row {op} {index:03d} carries experiment_id {actual}, but phase "
                f"{phase['phase']} is {expected}")
        status = row.get("kernel_status")
        if status != "not-run":
            counted = counts[phase["phase"]]
            counted["attempted"] += 1
            if status == "checked":
                counted["checked"] += 1
            else:
                counted["failed"] += 1

    for phase in freeze["phases"]:
        declared = phase["counts"]
        got = counts[phase["phase"]]
        if got != declared:
            raise FreezeError(
                f"phase {phase['phase']} rows count {got}, which does not reconcile "
                f"with the record {declared}")
    return counts


# ---------------------------------------------------------------------------
# Stamping a per-variant manifest
# ---------------------------------------------------------------------------

def stamp_manifest(manifest_path, freeze_path=None, repo=REPO):
    """Write the correct experiment_id into every manifest row.

    Single-phase: one id for all rows (delegates to the shared tool).  Blended:
    each row gets the id of the phase whose range contains it; a row outside the
    ranges, or counts that do not reconcile, refuse.
    """
    freeze_path = Path(freeze_path) if freeze_path is not None else Path(repo) / FREEZE
    freeze = json.loads(freeze_path.read_text())
    if not freeze.get("blended"):
        return identity_lib.stamp_manifest(manifest_path, freeze_path, repo)

    _validate_phases(freeze)
    path = Path(manifest_path)
    if not path.is_file():
        raise FreezeError(f"variant manifest missing: {manifest_path}")
    data = json.loads(path.read_text())
    for row in data.get("variants", []):
        phase = _phase_for(freeze["phases"], row.get("operator"), row.get("index"))
        if phase is None:
            raise FreezeError(
                f"row {row.get('operator')} {row.get('index')} is outside every phase range")
        row["experiment_id"] = phase["experiment_id"]
    data["blended"] = True
    data["experiment_ids"] = freeze["experiment_ids"]
    data["phase_counts"] = {f"phase{p['phase']}": p["counts"] for p in freeze["phases"]}
    data.pop("experiment_id", None)
    data["freeze"] = freeze
    check_manifest(freeze, data)
    path.write_text(json.dumps(data, indent=2) + "\n")
    return data


# ---------------------------------------------------------------------------
# Legacy migration
# ---------------------------------------------------------------------------

def migrate(legacy_path, path=None, repo=REPO):
    """Rewrite a legacy (digest-only) freeze with the full single-phase identity."""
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


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------

def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--write", action="store_true", help="(re)write a single-phase freeze")
    group.add_argument("--check", action="store_true", help="verify the freeze (and rows)")
    group.add_argument("--write-blended", action="store_true",
                       help="turn the single-phase freeze into the two-phase record")
    group.add_argument("--migrate", metavar="OLD",
                       help="rewrite a legacy freeze, preserving its emitter/revision/seeds")
    group.add_argument("--stamp-manifest", metavar="MANIFEST",
                       help="write experiment_id into a per-variant manifest and every row")
    parser.add_argument("--file", default=None, help="freeze path (default: repo default)")
    parser.add_argument("--phases-file", default=None, help="phase spec (default: repo default)")
    parser.add_argument("--manifest", default=None,
                        help="manifest path for --check (default: the freeze's manifest_path)")
    args = parser.parse_args(argv)

    if args.stamp_manifest:
        path = Path(args.file) if args.file else Path(REPO) / FREEZE
        data = stamp_manifest(args.stamp_manifest, path)
        print("stamped manifest:", args.stamp_manifest,
              "rows=", len(data.get("variants", [])),
              "experiment_ids=", data.get("experiment_ids", data.get("experiment_id")))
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

    if args.write_blended:
        data = write_blended(args.file, phases_file=args.phases_file)
        print("wrote blended freeze:", json.dumps(
            {"experiment_ids": data["experiment_ids"]}, sort_keys=True))
        return 0

    path = Path(args.file) if args.file else Path(REPO) / FREEZE
    try:
        frozen = check_freeze(path)
        if frozen.get("blended"):
            manifest_path = Path(args.manifest) if args.manifest else (
                Path(REPO) / frozen["manifest_path"])
            manifest = json.loads(manifest_path.read_text())
            counts = check_manifest(frozen, manifest)
            print("freeze matches blended record experiment_ids=",
                  frozen["experiment_ids"], " counts=", counts, sep="")
        else:
            print("freeze matches experiment_id=", frozen["experiment_id"], sep="")
    except FreezeError as exc:
        print(f"freeze check FAILED: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
