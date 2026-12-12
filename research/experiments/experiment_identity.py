#!/usr/bin/env python3
"""T11.93.2 — shared experiment identity for the XCII.533 / XCII.534 sweeps.

An experiment is *identified* by a tuple, not by one digest.  Two sweeps that
share an emitter but differ in seed, population, kernel, configuration or budget
are different experiments and must not be called the same.  This module builds
that tuple and hashes it canonically::

    experiment_id = sha256(canonical JSON of identity)

where ``identity`` is::

    {
      "emitter_sha256", "pass_close_sha256", "git_revision",
      "src_tree_sha256", "src_clean",
      "generator_sha256", "population_manifest_sha256", "seeds",
      "kernel": {"hol_entry": {path: sha256}, "library_digests": {path: sha256}},
      "configuration": {NAME: value-or-null},      # declared TEKMERION_* vars
      "budgets": {"cap": ..., "timeout": ...}
    }

``src_tree_sha256`` is the git tree object id of ``src/`` at ``git_revision``
(``git rev-parse <revision>:src``), so the whole source tree -- not just one
file such as ``emit.rs`` -- is bound.  ``src_clean`` records whether the
working tree's ``src/`` matched the committed tree when the identity was built;
a dirty ``src/`` is refused outright by :func:`require_clean_src`.

Each experiment supplies a *spec* describing where its paths live; the
per-experiment ``freeze_run.py`` owns the spec and calls :func:`build_identity`
and :func:`freeze_record` here.

There is no partial check.  :func:`diff_identity` walks the whole tuple and
names every changed leaf, so a moved seed or a moved budget refuses with the
changed key spelled out.
"""

import hashlib
import json
import os
import subprocess
from pathlib import Path

# The TEKMERION_* variables whose values change the reasoning path.  Kept in
# lock-step with `src/tools/config.rs::ALL_ENV_VARS`; the test suite asserts the
# two lists agree.  `None` means the variable is unset in this process.
DECLARED_ENV = (
    "TEKMERION_ALG_CLOSE",
    "TEKMERION_BREAK_ACC",
    "TEKMERION_BREAK_CERT",
    "TEKMERION_BREAK_P3",
    "TEKMERION_BREAK_ZT",
    "TEKMERION_DEPENDENCY_ASSEMBLY",
    "TEKMERION_DEPENDENCY_NONEMPTY",
    "TEKMERION_DSFB_BASELINE",
    "TEKMERION_EMPTY_LEMMA_INDEX",
    "TEKMERION_FAULT",
    "TEKMERION_LIVENESS",
    "TEKMERION_LOOP_CONJUNCTS",
    "TEKMERION_MADD_PROLOGUE_UNGUARDED",
    "TEKMERION_MULADD_ANSWER",
    "TEKMERION_PARTIAL",
    "TEKMERION_PARTIAL_TERMS",
    "TEKMERION_PROBLEMS",
    "TEKMERION_RECORD_ANSWERS",
    "TEKMERION_SIM_BACKEND",
    "TEKMERION_SLICE_CONTROL",
    "TEKMERION_SLICE_DEBUG",
    "TEKMERION_STRICT_ACC",
    "TEKMERION_STRICT_CERT",
    "TEKMERION_STRICT_P3",
    "TEKMERION_STRICT_ZT",
)


class IdentityError(RuntimeError):
    """The identity tuple cannot be built or does not match."""


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def canonical_json(value):
    """The one canonical encoding used both to hash and to compare."""
    return json.dumps(
        value, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False
    )


def experiment_id(identity):
    """sha256 of the canonical identity tuple."""
    return sha256_bytes(canonical_json(identity).encode("utf-8"))


def _git(repo, args, binary=False):
    proc = subprocess.run(
        ["git", "--no-optional-locks", *args],
        cwd=str(repo), capture_output=True, check=False,
    )
    if proc.returncode != 0:
        raise IdentityError(
            f"git {' '.join(args)} failed: "
            f"{proc.stderr.decode('utf-8', 'replace').strip()}"
        )
    return proc.stdout if binary else proc.stdout.decode("utf-8").strip()


def git_revision(repo):
    return _git(repo, ["rev-parse", "HEAD"])


def git_tree_oid(repo, revision, relpath):
    """The git tree object id of ``relpath`` at ``revision``.

    ``git rev-parse <revision>:src`` names the tree, not a working-tree copy, so
    an uncommitted edit under ``src/`` cannot move it.  The result must be a
    40-character lowercase hex object id.
    """
    oid = _git(repo, ["rev-parse", f"{revision}:{relpath}"])
    if len(oid) != 40 or any(c not in "0123456789abcdef" for c in oid):
        raise IdentityError(
            f"git rev-parse {revision}:{relpath} returned a non-40-hex id: {oid!r}")
    return oid


def src_worktree_clean(repo):
    """True when the working tree has no changes or untracked files under src/."""
    dirty = _git(
        repo,
        ["status", "--porcelain", "--untracked-files=all", "--", "src"],
    )
    return dirty == ""


def require_clean_src(repo):
    """Refuse when ``src/`` is dirty, naming the first offending path."""
    dirty = _git(
        repo,
        ["status", "--porcelain", "--untracked-files=all", "--", "src"],
    )
    if dirty:
        first = dirty.splitlines()[0]
        raise IdentityError(
            f"working tree is dirty under src/: {first} (a frozen identity needs a "
            f"clean src/)")
    return True


def bind_src(identity, repo):
    """Return ``identity`` with the ``src/`` tree binding filled in.

    Used to upgrade a historical identity (which predates the binding) without
    recomputing the components that were recorded at the time: the tree id is
    derived from the identity's own ``git_revision`` and ``src_clean`` from the
    live working tree.
    """
    bound = dict(identity)
    bound["src_tree_sha256"] = git_tree_oid(repo, identity["git_revision"], "src")
    bound["src_clean"] = src_worktree_clean(repo)
    return bound


def git_blob_sha256(repo, revision, relpath):
    """sha256 of ``relpath`` as it exists in ``revision``'s tree, or None."""
    proc = subprocess.run(
        ["git", "--no-optional-locks", "show", f"{revision}:{relpath}"],
        cwd=str(repo), capture_output=True, check=False,
    )
    if proc.returncode != 0:
        return None
    return sha256_bytes(proc.stdout)


def _flatten(value, prefix=""):
    out = {}
    if isinstance(value, dict):
        for key in sorted(value):
            child = f"{prefix}.{key}" if prefix else str(key)
            out.update(_flatten(value[key], child))
    else:
        out[prefix] = value
    return out


def diff_identity(frozen, live):
    """Every leaf that differs, as ``(dotted_key, frozen_value, live_value)``."""
    f = _flatten(frozen)
    l = _flatten(live)
    changed = []
    for key in sorted(set(f) | set(l)):
        if f.get(key) != l.get(key):
            changed.append((key, f.get(key, "<absent>"), l.get(key, "<absent>")))
    return changed


def _kernel_block(spec, repo):
    repo = Path(repo)
    hol = {}
    for rel in spec["hol_entry_files"]:
        path = repo / rel
        if not path.is_file():
            raise IdentityError(f"kernel entry file missing: {rel}")
        hol[rel] = sha256_file(path)
    lib = {}
    for rel in spec["library_files"]:
        path = repo / rel
        if not path.is_file():
            raise IdentityError(f"library file missing: {rel}")
        lib[rel] = sha256_file(path)
    return {"hol_entry": hol, "library_digests": lib}


def _configuration():
    return {name: os.environ.get(name) for name in DECLARED_ENV}


def _seeds(spec, repo):
    """The preregistered seeds, cross-checked against the population manifest."""
    population = Path(repo) / spec["population_path"]
    if not population.is_file():
        raise IdentityError(f"population manifest missing: {spec['population_path']}")
    data = json.loads(population.read_text())
    recorded = data.get("seeds") or {}
    seeds = {}
    for name, value in spec["seeds"].items():
        if name in recorded and recorded[name] != value:
            raise IdentityError(
                f"seeds.{name}: preregistered {value} but the population manifest "
                f"records {recorded[name]}"
            )
        seeds[name] = value
    return seeds


def build_identity(
    spec,
    repo,
    revision=None,
    *,
    emitter_sha256=None,
    pass_close_sha256=None,
    seeds=None,
):
    """Build the full identity tuple for ``spec`` from the live tree.

    ``revision`` defaults to the live HEAD.  The keyword overrides let a
    migration preserve a historical record's emitter / pass_close / revision /
    seeds while re-deriving the components that are not stored in binaries.
    """
    repo = Path(repo)
    if revision is None:
        revision = git_revision(repo)

    for rel in (spec["emitter_path"], spec["pass_close_path"]):
        if not (repo / rel).is_file():
            raise IdentityError(f"required file missing: {rel}")

    generator = git_blob_sha256(repo, revision, spec["generator_path"])
    if generator is None:
        generator = sha256_file(repo / spec["generator_path"])

    population = repo / spec["population_path"]
    if not population.is_file():
        raise IdentityError(f"population manifest missing: {spec['population_path']}")

    identity = {
        "emitter_sha256": (
            emitter_sha256 if emitter_sha256 is not None
            else sha256_file(repo / spec["emitter_path"])
        ),
        "pass_close_sha256": (
            pass_close_sha256 if pass_close_sha256 is not None
            else sha256_file(repo / spec["pass_close_path"])
        ),
        "git_revision": revision,
        "src_tree_sha256": git_tree_oid(repo, revision, "src"),
        "src_clean": src_worktree_clean(repo),
        "generator_sha256": generator,
        "population_manifest_sha256": sha256_file(population),
        "seeds": dict(seeds) if seeds is not None else _seeds(spec, repo),
        "kernel": _kernel_block(spec, repo),
        "configuration": _configuration(),
        "budgets": {key: spec["budgets"][key] for key in ("cap", "timeout")},
    }
    return identity


def freeze_record(spec, identity):
    """The on-disk freeze document that carries an identity and its id.

    The scalar hooks (`emitter_sha256`, `pass_close_sha256`, `git_revision`,
    `seeds`) are mirrored from the identity so existing readers that print them
    keep working; `check_freeze` refuses if a mirror drifts from the identity.
    """
    return {
        "schema": "tekmerion-sweep-freeze/2",
        "deliverable": spec["deliverable"],
        "experiment": spec["experiment"],
        "emitter_path": spec["emitter_path"],
        "pass_close_path": spec["pass_close_path"],
        "generator_path": spec["generator_path"],
        "population_manifest_path": spec["population_path"],
        "manifest_path": spec["manifest_path"],
        "emitter_sha256": identity["emitter_sha256"],
        "pass_close_sha256": identity["pass_close_sha256"],
        "git_revision": identity["git_revision"],
        "src_tree_sha256": identity["src_tree_sha256"],
        "src_clean": identity["src_clean"],
        "seeds": dict(identity["seeds"]),
        "population_manifest_sha256": identity["population_manifest_sha256"],
        "identity": identity,
        "experiment_id": experiment_id(identity),
    }


def stamp_manifest(manifest_path, freeze_path, repo):
    """Write ``experiment_id`` into a per-variant manifest and every row.

    The top-level ``freeze`` block is refreshed from ``freeze_path`` so the
    manifest carries the same identity the freeze does.
    """
    freeze = json.loads(Path(freeze_path).read_text())
    if "experiment_id" not in freeze or "identity" not in freeze:
        raise IdentityError(f"{freeze_path} has no identity; rewrite it first")
    expected = experiment_id(freeze["identity"])
    if freeze["experiment_id"] != expected:
        raise IdentityError(
            f"{freeze_path} experiment_id does not hash its identity"
        )

    path = Path(manifest_path)
    if not path.is_file():
        raise IdentityError(f"variant manifest missing: {manifest_path}")
    data = json.loads(path.read_text())
    data["experiment_id"] = freeze["experiment_id"]
    data["freeze"] = freeze
    for row in data.get("variants", []):
        row["experiment_id"] = freeze["experiment_id"]
    path.write_text(json.dumps(data, indent=2) + "\n")
    return data
