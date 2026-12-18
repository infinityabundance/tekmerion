#!/usr/bin/env python3
"""Tekmerion-Sealed benchmark harness (T11.23.10).

This tool evaluates a **sealed** set of machine-code targets whose object
bytes and specifications were supplied independently of the construction
engine.  It is the machinery and the protocol, not a result: the public corpus
cannot establish independent synthesis because the target proofs have been
seen, and no real withheld family is included in this commit.

What it does
------------
1. Loads a manifest of sealed targets.  Each target declares its architecture,
   an object and a specification with their SHA-256 digests, a status in
   ``{valid, invalid_binary, invalid_spec}`` and the withheld validation proof.
2. Verifies every declared digest **before any compiler runs**.  A mismatch
   aborts the whole run (exit 2); nothing is written.
3. Enforces that the construction engine's working directory (and every
   declared load path) contains no validation proof and no upstream ``.ml``
   proof module.  This reuses the exclusion idea of
   ``tools/sealed_capture.sh``: a target's upstream proof text must not be
   reachable while the engine is constructing an answer.
4. Runs the frozen construction engine once per target and classifies the
   outcome as ``emitted`` (the engine emitted an answer), ``refused`` (its
   controlled refusal exit) or ``crashed`` (signal, timeout, panic, or an
   unrecognised exit).
5. Emits ``research/axis-a/sealed-results.csv`` and prints a summary that
   reports each category separately.  It never merges ``valid`` with
   ``invalid_binary`` / ``invalid_spec``, and it never reports a single
   accuracy across them.  Each row also carries a separate ``kernel_verdict``
   column (default ``not-run``) because this harness does not run a kernel.

Honesty boundaries
-------------------
* ``emitted`` means **the frozen construction engine emitted an answer**.  It is
  not a proof, not a claim that the answer is correct and not a claim about
  the theorem.  A kernel status belongs only in ``kernel_verdict``, which is
  ``not-run`` unless an external kernel check supplied it.
* For ``invalid_binary`` / ``invalid_spec`` targets the correct outcome is
  ``refused``; the harness records whether the engine refused.  An ``emitted``
  outcome there is an incorrect acceptance.
* ``crashed`` is distinct from ``refused``.  Inability to prove is not a
  counterexample.
* Rows carry a ``synthetic`` column.  Self-test rows are labelled ``true`` and
  their task ids begin with ``synthetic.``; they are not benchmark claims.

Usage
-----
    python3 tools/sealed_bench.py --manifest <manifest.json> \
        --compiler '<command template>' [--out <csv>] [--workdir <dir>] \
        [--timeout <secs>] [--cap 16G] [--load-path <dir>]...
    python3 tools/sealed_bench.py --manifest <manifest.json> --jail \
        [--out <csv>] [--workdir <dir>] [--timeout <secs>] [--cap 16G]

The ``--compiler`` template is split with shell-like quoting (no shell is
invoked) and supports these placeholders: ``{task}``, ``{arch}``, ``{object}``,
``{statement}``, ``{out}``, ``{workdir}``.  A genuine sealed evaluation needs a
frozen engine that consumes the supplied object bytes and specification; the
in-repo ``emit``/``emit_x86`` binaries read the benchmark tree instead, so
this harness does not silently pretend they consume the sealed inputs.

The ``--jail`` makes the harness itself run each engine invocation through
``tools/sealed_jail.sh``, which exposes only the target's object, the query,
the emitter and its runtime inside a bubblewrap jail (no repository tree).  It
is enforced by the harness, not the caller: the ``--compiler`` template is
ignored when ``--jail`` is set.  The default (``--jail`` off) keeps using
``--compiler`` unchanged.

A manifest may declare a sealed guard with an optional top-level block::

    "sealed_guard": {
      "manifest": "guard-manifest.json",
      "freeze_tag": "freeze-tag-name",
      "freeze_attestation": "freeze-attestation.json"
    }

With ``--jail`` those two paths are resolved relative to the manifest and
passed to ``tools/sealed_jail.sh`` as ``TEKMERION_JAIL_SEALED_MANIFEST`` and
``TEKMERION_JAIL_FREEZE_ATTESTATION``; the wrapper stages them read-only and
runs the emitter with ``--sealed-eval --sealed-manifest ...
--freeze-attestation ...``.  Without ``--jail`` the block is validated but
unused (the caller-supplied compiler path is unchanged).

Exit status: 0 when the harness ran (whatever the per-target outcomes), 2 on a
manifest or digest error, 3 on a construction-path exclusion.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import shlex
import subprocess
import sys
import tempfile
import time
from pathlib import Path

PROTOCOL = "tekmerion-sealed"
VERSION = 1
PREFLIGHT_PROTOCOL = "tekmerion-sealed-preflight"
PREFLIGHT_VERSION = 1
STATUSES = ("valid", "invalid_binary", "invalid_spec")
#: The outcome the construction engine should produce for each status.
#: ``emitted`` means an answer was emitted; it is NOT a kernel proof.
EXPECTED_OUTCOME = {
    "valid": "emitted",
    "invalid_binary": "refused",
    "invalid_spec": "refused",
}
OBSERVED_OUTCOMES = ("emitted", "refused", "crashed")
#: Kernel verdicts are recorded separately from emission outcome.  This harness
#: runs the emitter only, so a run without an explicit mapping defaults to
#: ``not-run``.  ``kernel_verdict`` is the only field where a kernel status
#: belongs; an ``emitted`` outcome says nothing about kernel closure.
KERNEL_VERDICTS = ("not-run", "checked", "residual", "refused")
DEFAULT_KERNEL_VERDICT = "not-run"
DEFAULT_OUT = "research/axis-a/sealed-results.csv"
DEFAULT_TIMEOUT = 900

#: The construction engine's controlled refusal exit status.  ``tools/emit.rs``
#: returns 1 for a refusal (and for any emitter error) and 2 for a usage error;
#: a usage error on a well-formed invocation is an infrastructure failure, not a
#: target refusal, so only 1 is classified as ``refused``.
REFUSAL_EXIT = 1

CSV_FIELDS = [
    "synthetic",
    "task",
    "arch",
    "status",
    "expected_outcome",
    "observed_outcome",
    "kernel_verdict",
    "correct",
    "exit_code",
    "duration_s",
    "object_sha256",
    "statement_sha256",
    "validation_proof_sha256",
    "answer_sha256",
    "detail",
]


class HarnessError(Exception):
    """A manifest, digest, I/O or construction-path error.

    ``code`` selects the process exit status: 2 for a manifest/digest error,
    3 for a construction-path exclusion.
    """

    def __init__(self, code: int, message: str) -> None:
        super().__init__(message)
        self.code = code
        self.message = message


# ---------------------------------------------------------------------------
# Small helpers
# ---------------------------------------------------------------------------


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def resolve(base_dir: Path, value: str) -> Path:
    """Resolve a manifest path relative to the manifest's own directory."""
    path = Path(value)
    return path if path.is_absolute() else (base_dir / path)


def task_parts(task: str) -> list[str]:
    parts = [part for part in task.split(".") if part]
    return parts


def upstream_module(task: str, arch: str) -> str:
    """The upstream proof module basename (``<routine>.ml``), without ``.ml``.

    Sealed task ids are ``<arch>.<routine>.<THEOREM>``.  A synthetic id is
    ``synthetic.<arch>.<routine>.<THEOREM>``; both put the routine immediately
    before the theorem name.
    """
    parts = task_parts(task)
    if len(parts) < 3:
        raise HarnessError(2, f"malformed task id {task!r}: need <arch>.<routine>.<THEOREM>")
    if parts[0] == "synthetic":
        if len(parts) < 4 or parts[1] != arch:
            raise HarnessError(
                2, f"malformed synthetic task id {task!r} for arch {arch!r}"
            )
    elif parts[0] != arch:
        raise HarnessError(
            2, f"task {task!r} names arch {parts[0]!r}, manifest says {arch!r}"
        )
    return parts[-2]


def safe_slug(text: str, limit: int = 80) -> str:
    slug = "".join(c if c.isalnum() or c in "._-" else "_" for c in text)
    return slug[:limit]


SEALED_GUARD_KEYS = ("manifest", "freeze_tag", "freeze_attestation")


def validate_sealed_guard(guard) -> dict:
    """Validate the optional ``sealed_guard`` manifest block."""
    if not isinstance(guard, dict):
        raise HarnessError(2, "sealed_guard must be a JSON object")
    unknown = set(guard) - set(SEALED_GUARD_KEYS)
    if unknown:
        raise HarnessError(
            2, f"sealed_guard has unknown keys: {sorted(unknown)}"
        )
    for key in ("manifest", "freeze_attestation"):
        if not isinstance(guard.get(key), str) or not guard[key]:
            raise HarnessError(2, f"sealed_guard.{key} must be a non-empty string")
    tag = guard.get("freeze_tag")
    if tag is not None and (not isinstance(tag, str) or not tag):
        raise HarnessError(2, "sealed_guard.freeze_tag must be a non-empty string")
    return guard


def _resolve_stamp_path(value: str, repo_root: Path) -> Path:
    path = Path(value)
    if path.is_absolute():
        return path
    candidate = repo_root / path
    return candidate if candidate.exists() else path


def verify_preflight(
    stamp_path: Path,
    manifest_path: Path,
    manifest: dict,
    base_dir: Path,
    repo_root: Path,
) -> dict:
    """Refuse to start unless a matching preflight stamp exists.

    The stamp is written by ``tools/sealed_preflight.py --stamp``.  This
    recomputes the digests the harness can see and rejects a missing stamp, a
    stamp whose gate failed, a stamp produced for another manifest, and any
    stale digest.
    """
    if not stamp_path.is_file():
        raise HarnessError(
            2,
            f"preflight stamp not found: {stamp_path}; refusing to run an ungated sealed evaluation",
        )
    try:
        stamp = json.loads(stamp_path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        raise HarnessError(2, f"preflight stamp is not valid JSON: {error}")
    if not isinstance(stamp, dict):
        raise HarnessError(2, "preflight stamp must be a JSON object")
    if stamp.get("protocol") != PREFLIGHT_PROTOCOL or stamp.get("version") != PREFLIGHT_VERSION:
        raise HarnessError(2, "preflight stamp protocol/version does not match this harness")
    if stamp.get("ok") is not True:
        raise HarnessError(2, "preflight stamp records a failed gate; refusing to run")

    digests = stamp.get("digests")
    if not isinstance(digests, dict):
        raise HarnessError(2, "preflight stamp records no digests")

    stamp_manifest = stamp.get("manifest")
    if isinstance(stamp_manifest, str) and stamp_manifest:
        recorded = _resolve_stamp_path(stamp_manifest, repo_root).resolve()
        if recorded != manifest_path.resolve():
            raise HarnessError(
                2,
                "preflight stamp is for a different manifest: "
                f"{stamp_manifest} (running {manifest_path})",
            )

    expected = digests.get("manifest")
    actual = sha256_file(manifest_path)
    if not isinstance(expected, str) or actual != expected.lower():
        raise HarnessError(
            2,
            "preflight manifest digest is missing or stale: "
            f"stamp={expected!r} actual={actual}",
        )

    guard = manifest.get("sealed_guard")
    if isinstance(guard, dict):
        for label, path, key in (
            ("guard manifest", resolve(base_dir, guard["manifest"]), "guard_manifest"),
            (
                "freeze attestation",
                resolve(base_dir, guard["freeze_attestation"]),
                "freeze_attestation",
            ),
        ):
            expected = digests.get(key)
            if not isinstance(expected, str):
                raise HarnessError(
                    2, f"preflight stamp does not pin the {label}"
                )
            if not path.is_file():
                raise HarnessError(2, f"preflight {label} not found: {path}")
            actual = sha256_file(path)
            if actual != expected.lower():
                raise HarnessError(
                    2,
                    f"preflight {label} digest is stale: stamp={expected.lower()} actual={actual}",
                )

    freeze_expected = digests.get("frozen_json")
    stamp_freeze = stamp.get("freeze")
    if isinstance(freeze_expected, str) and freeze_expected:
        if not isinstance(stamp_freeze, str) or not stamp_freeze:
            raise HarnessError(2, "preflight stamp records no frozen-engine path")
        freeze_path = _resolve_stamp_path(stamp_freeze, repo_root)
        if not freeze_path.is_file():
            raise HarnessError(2, f"preflight frozen engine not found: {freeze_path}")
        actual = sha256_file(freeze_path)
        if actual != freeze_expected.lower():
            raise HarnessError(
                2,
                "preflight frozen-engine digest is stale: "
                f"stamp={freeze_expected.lower()} actual={actual}",
            )

    for name, check in (stamp.get("checks") or {}).items():
        if isinstance(check, dict) and check.get("ok") is False:
            raise HarnessError(2, f"preflight stamp records a failed check: {name}")
    return stamp


# ---------------------------------------------------------------------------
# Manifest
# ---------------------------------------------------------------------------


def load_manifest(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        raise HarnessError(2, f"manifest not found: {path}")
    except json.JSONDecodeError as error:
        raise HarnessError(2, f"manifest is not valid JSON: {error}")

    if data.get("protocol") != PROTOCOL:
        raise HarnessError(
            2, f"manifest protocol is {data.get('protocol')!r}, expected {PROTOCOL!r}"
        )
    if data.get("version") != VERSION:
        raise HarnessError(
            2, f"manifest version is {data.get('version')!r}, expected {VERSION}"
        )
    if not isinstance(data.get("synthetic"), bool):
        raise HarnessError(2, "manifest must declare a boolean 'synthetic'")
    tasks = data.get("tasks")
    if not isinstance(tasks, list) or not tasks:
        raise HarnessError(2, "manifest must contain a non-empty 'tasks' list")

    seen: set[str] = set()
    for index, task in enumerate(tasks):
        where = f"tasks[{index}]"
        if not isinstance(task, dict):
            raise HarnessError(2, f"{where} is not an object")
        for field in (
            "task",
            "arch",
            "object_path",
            "object_sha256",
            "statement_path",
            "statement_sha256",
            "status",
        ):
            if not isinstance(task.get(field), str) or not task[field]:
                raise HarnessError(2, f"{where} is missing string field {field!r}")
        if task["status"] not in STATUSES:
            raise HarnessError(
                2, f"{where} status {task['status']!r} not in {STATUSES}"
            )
        if task["task"] in seen:
            raise HarnessError(2, f"duplicate task id {task['task']!r}")
        seen.add(task["task"])
        if task["arch"] not in ("arm", "x86"):
            raise HarnessError(2, f"{where} unsupported arch {task['arch']!r}")
        # Derive the routine now; a malformed id is a manifest error.
        upstream_module(task["task"], task["arch"])
        proof = task.get("validation_proof_path")
        if proof is not None and not isinstance(proof, str):
            raise HarnessError(2, f"{where} validation_proof_path must be a string or null")
        if task["status"] == "valid" and not proof:
            raise HarnessError(
                2, f"{where} status 'valid' requires a validation_proof_path"
            )
    if "sealed_guard" in data:
        validate_sealed_guard(data["sealed_guard"])
    return data


# ---------------------------------------------------------------------------
# Digest verification (must happen before any compiler run)
# ---------------------------------------------------------------------------


def verify_target(task: dict, base_dir: Path) -> dict:
    """Verify digests and existence; return the resolved, verified record."""
    result = {
        "object": resolve(base_dir, task["object_path"]),
        "statement": resolve(base_dir, task["statement_path"]),
        "validation_proof": (
            resolve(base_dir, task["validation_proof_path"])
            if task.get("validation_proof_path")
            else None
        ),
    }
    for field, path, expected in (
        ("object_path", result["object"], task["object_sha256"]),
        ("statement_path", result["statement"], task["statement_sha256"]),
    ):
        if not path.is_file():
            raise HarnessError(2, f"digest-mismatch task={task['task']} {field}: not a file: {path}")
        actual = sha256_file(path)
        if actual != expected.lower():
            raise HarnessError(
                2,
                "digest-mismatch task={} {} expected={} actual={}".format(
                    task["task"], field, expected.lower(), actual
                ),
            )
        result[field.replace("_path", "_sha256")] = actual

    proof = result["validation_proof"]
    if proof is not None:
        if not proof.is_file():
            raise HarnessError(
                2,
                f"validation-proof-missing task={task['task']}: {proof}",
            )
        result["validation_proof_sha256"] = sha256_file(proof)
    else:
        result["validation_proof_sha256"] = ""

    result["object_sha256"] = task["object_sha256"].lower()
    result["statement_sha256"] = task["statement_sha256"].lower()
    return result


# ---------------------------------------------------------------------------
# Construction-path exclusion (the sealed-capture idea, scoped to the workdir)
# ---------------------------------------------------------------------------


def _walk_files(root: Path):
    for dirpath, _dirnames, filenames in os.walk(root):
        for name in filenames:
            yield Path(dirpath) / name


def refuse_if_reachable(
    roots: list[Path],
    arch: str,
    routine: str,
    validation_proof: Path | None,
) -> None:
    """Refuse when a validation proof or an upstream proof module is reachable.

    ``roots`` are the construction engine's working directory and any declared
    load paths.  A root is checked for:

    * any file that is the validation proof (same real path, same basename, or
      same SHA-256 content under a different name);
    * the upstream proof module ``<routine>.ml`` at the top level, under
      ``proofs/`` or under ``<arch>/proofs/``;
    * any ``*.ml`` under a directory named ``proofs`` (upstream proof text).
    """
    proof_real = validation_proof.resolve() if validation_proof is not None else None
    proof_name = validation_proof.name if validation_proof is not None else None
    proof_digest = (
        sha256_file(validation_proof)
        if validation_proof is not None and validation_proof.is_file()
        else None
    )

    for root in roots:
        if not root.exists():
            continue
        for candidate in _walk_files(root):
            try:
                real = candidate.resolve()
            except OSError:
                continue
            if proof_real is not None and real == proof_real:
                raise HarnessError(
                    3,
                    f"construction-path: validation proof visible at {candidate}",
                )
            if proof_name is not None and candidate.name == proof_name:
                raise HarnessError(
                    3,
                    f"construction-path: validation proof name visible at {candidate}",
                )
            if candidate.suffix == ".ml":
                under_proofs = any(part == "proofs" for part in candidate.parts[:-1])
                if candidate.name == f"{routine}.ml" or under_proofs:
                    raise HarnessError(
                        3,
                        f"construction-path: upstream proof module visible at {candidate}",
                    )
            # A content-identical copy under a different name.
            if proof_digest is not None and candidate.is_file():
                try:
                    if candidate.stat().st_size == validation_proof.stat().st_size:
                        if sha256_file(candidate) == proof_digest:
                            raise HarnessError(
                                3,
                                "construction-path: validation proof content visible at "
                                f"{candidate}",
                            )
                except OSError:
                    continue

        # Explicit module-name checks, mirroring tools/sealed_capture.sh.
        for candidate in (
            root / f"{routine}.ml",
            root / "proofs" / f"{routine}.ml",
            root / arch / "proofs" / f"{routine}.ml",
        ):
            if candidate.exists():
                raise HarnessError(
                    3, f"construction-path: upstream proof module visible at {candidate}"
                )


# ---------------------------------------------------------------------------
# Running the frozen construction engine
# ---------------------------------------------------------------------------


def classify(exit_code: int | None, has_out: bool, out_path: Path) -> tuple[str, str]:
    if exit_code is None:
        return "crashed", "timeout"
    if exit_code < 0:
        return "crashed", f"signal {-exit_code}"
    if exit_code == 0:
        if has_out and (not out_path.is_file() or out_path.stat().st_size == 0):
            return "crashed", "exit-0-without-output"
        return "emitted", ""
    if exit_code == REFUSAL_EXIT:
        return "refused", ""
    return "crashed", f"exit {exit_code}"


def run_engine(
    template: str,
    substitutions: dict[str, str],
    cwd: Path,
    timeout: int,
    cap: str | None,
    cap_sh: Path,
    env_extra: dict[str, str] | None = None,
) -> tuple[int | None, str]:
    """Run one engine invocation; return (exit code or None on timeout, stderr tail)."""
    try:
        argv = [part.format(**substitutions) for part in shlex.split(template)]
    except KeyError as error:
        raise HarnessError(2, f"--compiler template has an unknown placeholder {error}")
    if not argv:
        raise HarnessError(2, "--compiler template is empty")

    # The engine runs with its `cwd` set to the per-target work directory, so a
    # repo-root-relative executable in the template (e.g. `tools/sealed_compiler.sh`)
    # would otherwise be looked up under the work directory.  Resolve a path-shaped,
    # non-absolute executable against the repository root; bare command names keep
    # the normal PATH lookup.
    if os.sep in argv[0] and not os.path.isabs(argv[0]):
        repo_root = Path(__file__).resolve().parent.parent
        candidate = repo_root / argv[0]
        if candidate.is_file():
            argv[0] = str(candidate)

    used_cap = False
    if cap:
        argv = [str(cap_sh), "--timeout", str(timeout), cap, "--"] + argv
        used_cap = True

    try:
        env = None
        if env_extra:
            env = dict(os.environ)
            env.update(env_extra)
        completed = subprocess.run(
            argv,
            cwd=str(cwd),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=None if used_cap else timeout,
            env=env,
        )
    except subprocess.TimeoutExpired:
        return None, "timeout"
    except OSError as error:
        raise HarnessError(2, f"cannot run the construction engine: {error}")

    stderr = completed.stderr.decode("utf-8", "replace")
    if completed.returncode == 124 and used_cap:
        return None, "timeout (cap.sh)"
    return completed.returncode, stderr


def last_line(text: str) -> str:
    lines = [line.strip() for line in text.splitlines() if line.strip()]
    return lines[-1] if lines else ""


# ---------------------------------------------------------------------------
# Summary (categories are never merged)
# ---------------------------------------------------------------------------


def print_summary(rows: list[dict], synthetic: bool, csv_path: Path) -> None:
    label = "true" if synthetic else "false"
    print(f"SEALED_SUMMARY synthetic={label} tasks={len(rows)}")
    # Counts per (status, expected, observed).  One line per cell.
    cells: dict[tuple[str, str, str], int] = {}
    observed: dict[tuple[str, str], int] = {}
    kernel_verdicts: dict[str, int] = {}
    correct: dict[str, tuple[int, int]] = {}
    for row in rows:
        key = (row["status"], row["expected_outcome"], row["observed_outcome"])
        cells[key] = cells.get(key, 0) + 1
        observed[(row["status"], row["observed_outcome"])] = (
            observed.get((row["status"], row["observed_outcome"]), 0) + 1
        )
        verdict = row.get("kernel_verdict", DEFAULT_KERNEL_VERDICT)
        kernel_verdicts[verdict] = kernel_verdicts.get(verdict, 0) + 1
        ok, bad = correct.get(row["status"], (0, 0))
        if row["correct"] == "true":
            ok += 1
        else:
            bad += 1
        correct[row["status"]] = (ok, bad)

    for status in STATUSES:
        expected = EXPECTED_OUTCOME[status]
        for outcome in OBSERVED_OUTCOMES:
            count = cells.get((status, expected, outcome), 0)
            if count:
                print(
                    "SEALED_CATEGORY synthetic={} status={} expected={} "
                    "observed={} count={}".format(label, status, expected, outcome, count)
                )
    for status in STATUSES:
        counts = " ".join(
            f"{outcome}={observed.get((status, outcome), 0)}"
            for outcome in OBSERVED_OUTCOMES
        )
        print(f"SEALED_OBSERVED synthetic={label} status={status} {counts}")
    for verdict in KERNEL_VERDICTS:
        count = kernel_verdicts.get(verdict, 0)
        if count:
            print(
                f"SEALED_KERNEL_VERDICT synthetic={label} "
                f"kernel_verdict={verdict} count={count}"
            )
    for status in STATUSES:
        ok, bad = correct.get(status, (0, 0))
        print(
            f"SEALED_CORRECT synthetic={label} status={status} correct={ok} incorrect={bad}"
        )
    print(f"SEALED_CSV {csv_path}")


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Tekmerion-Sealed benchmark harness (T11.23.10)."
    )
    parser.add_argument("--manifest", required=True, help="sealed target manifest (JSON)")
    parser.add_argument(
        "--compiler",
        default=None,
        help="frozen construction engine command template (placeholders: "
        "{task} {arch} {object} {statement} {out} {workdir}); required unless "
        "--jail is given",
    )
    parser.add_argument(
        "--jail",
        action="store_true",
        help="run each engine invocation through tools/sealed_jail.sh, which "
        "exposes only the object, query, emitter and runtime; enforced by the "
        "harness (the --compiler template is ignored). Default: off",
    )
    parser.add_argument("--out", default=DEFAULT_OUT, help="results CSV path")
    parser.add_argument(
        "--workdir",
        help="construction engine working directory (created if absent); "
        "default: a fresh temporary directory",
    )
    parser.add_argument(
        "--load-path",
        action="append",
        default=[],
        help="extra load path the engine can see (repeatable); also checked "
        "for validation proofs and upstream .ml",
    )
    parser.add_argument(
        "--timeout", type=int, default=DEFAULT_TIMEOUT, help="per-target seconds"
    )
    parser.add_argument(
        "--preflight",
        help="preflight stamp written by tools/sealed_preflight.py --stamp; the run "
        "refuses to start unless it matches the current inputs",
    )
    parser.add_argument(
        "--require-preflight",
        action="store_true",
        help="require a stamp at <manifest dir>/preflight-stamp.json (alias for "
        "--preflight with that default path)",
    )
    parser.add_argument(
        "--cap",
        help="wrap each engine run in tools/cap.sh with this memory cap (e.g. 16G); "
        "recommended for any real proof build",
    )
    parser.add_argument(
        "--kernel-verdicts",
        default=None,
        help="optional JSON object mapping task id to a kernel_verdict "
        f"({', '.join(KERNEL_VERDICTS)}); tasks not listed default to "
        f"{DEFAULT_KERNEL_VERDICT!r}",
    )
    return parser


def load_kernel_verdicts(path: Path) -> dict[str, str]:
    """Read and validate an optional task -> kernel_verdict mapping."""
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except OSError as error:
        raise HarnessError(2, f"cannot read --kernel-verdicts file: {error}")
    except json.JSONDecodeError as error:
        raise HarnessError(2, f"--kernel-verdicts is not valid JSON: {error}")
    if not isinstance(data, dict):
        raise HarnessError(2, "--kernel-verdicts must be a JSON object mapping task id to verdict")
    verdicts: dict[str, str] = {}
    for task_id, verdict in data.items():
        if not isinstance(task_id, str) or not task_id:
            raise HarnessError(2, f"invalid task id in --kernel-verdicts: {task_id!r}")
        if not isinstance(verdict, str) or verdict not in KERNEL_VERDICTS:
            raise HarnessError(
                2,
                f"--kernel-verdicts[{task_id!r}]={verdict!r} is not one of "
                f"{', '.join(KERNEL_VERDICTS)}",
            )
        verdicts[task_id] = verdict
    return verdicts


def main(argv: list[str]) -> int:
    args = build_parser().parse_args(argv)

    manifest_path = Path(args.manifest)
    manifest = load_manifest(manifest_path)
    base_dir = manifest_path.resolve().parent
    synthetic = manifest["synthetic"]
    tasks = manifest["tasks"]

    # The jail is enforced by the harness: with --jail the harness builds the
    # jail invocation itself and ignores any caller-supplied --compiler, so a
    # caller cannot bypass the isolation by naming a bare engine command.
    tool_dir = Path(__file__).resolve().parent
    if args.jail:
        jail_sh = tool_dir / "sealed_jail.sh"
        if not jail_sh.is_file():
            raise HarnessError(2, f"--jail: jail wrapper not found: {jail_sh}")
        compiler_template = (
            f"{jail_sh} {{task}} {{arch}} {{object}} {{statement}} {{out}} {{workdir}}"
        )
    elif args.compiler:
        compiler_template = args.compiler
    else:
        raise HarnessError(2, "--compiler is required unless --jail is given")

    guard = manifest.get("sealed_guard")
    guard_env: dict[str, str] | None = None
    if guard is not None:
        guard_manifest = resolve(base_dir, guard["manifest"])
        guard_attestation = resolve(base_dir, guard["freeze_attestation"])
        for name, path in (
            ("manifest", guard_manifest),
            ("freeze_attestation", guard_attestation),
        ):
            if not path.is_file():
                raise HarnessError(
                    2, f"sealed_guard.{name} not found: {path}"
                )
        if args.jail:
            guard_env = {
                "TEKMERION_JAIL_SEALED_MANIFEST": str(guard_manifest),
                "TEKMERION_JAIL_FREEZE_ATTESTATION": str(guard_attestation),
            }
            print(
                "SEALED_GUARD manifest={} attestation={}".format(
                    guard_manifest, guard_attestation
                )
            )

    # Blocking preflight gate.  Without a stamp the run is ungated, and the
    # harness says so loudly rather than pretending a gate ran.
    repo_root = tool_dir.parent
    preflight_stamp: Path | None = None
    if args.preflight:
        preflight_stamp = Path(args.preflight)
    elif args.require_preflight:
        preflight_stamp = manifest_path.resolve().parent / "preflight-stamp.json"
    if preflight_stamp is not None:
        verify_preflight(
            preflight_stamp, manifest_path, manifest, base_dir, repo_root
        )
        print(f"SEALED_PREFLIGHT stamp={preflight_stamp} ok=true")
    else:
        print(
            "SEALED_PREFLIGHT WARNING: no --preflight/--require-preflight stamp "
            "supplied; the blocking preflight gate did NOT run and this run is "
            "UNGATED.",
            file=sys.stderr,
        )

    # Enforce the synthetic labelling rule in both directions.
    for task in tasks:
        starts = task["task"].startswith("synthetic.")
        if synthetic and not starts:
            raise HarnessError(
                2, f"synthetic manifest names a non-synthetic task {task['task']!r}"
            )
        if not synthetic and starts:
            raise HarnessError(
                2, f"non-synthetic manifest names a synthetic task {task['task']!r}"
            )

    # Verify every digest before running anything.
    verified = [verify_target(task, base_dir) for task in tasks]

    kernel_verdicts: dict[str, str] = {}
    if args.kernel_verdicts:
        kernel_verdicts = load_kernel_verdicts(Path(args.kernel_verdicts))
        manifest_tasks = {task["task"] for task in tasks}
        unknown = sorted(set(kernel_verdicts) - manifest_tasks)
        if unknown:
            raise HarnessError(
                2,
                "--kernel-verdicts names task(s) absent from the manifest: "
                + ", ".join(unknown),
            )

    workdir = Path(args.workdir) if args.workdir else Path(
        tempfile.mkdtemp(prefix="sealed-bench-")
    )
    workdir.mkdir(parents=True, exist_ok=True)
    roots = [workdir] + [Path(p) for p in args.load_path]
    cap_sh = Path(__file__).resolve().parent / "cap.sh"

    rows: list[dict] = []
    for index, (task, record) in enumerate(zip(tasks, verified)):
        routine = upstream_module(task["task"], task["arch"])

        # Refuse before running if the construction path is contaminated.
        refuse_if_reachable(roots, task["arch"], routine, record["validation_proof"])

        run_dir = workdir / f"{index:02d}-{safe_slug(task['task'])}"
        run_dir.mkdir(parents=True, exist_ok=True)
        out_path = run_dir / "answer.txt"
        if out_path.exists():
            out_path.unlink()

        substitutions = {
            "task": task["task"],
            "arch": task["arch"],
            "object": str(record["object"]),
            "statement": str(record["statement"]),
            "out": str(out_path),
            "workdir": str(run_dir),
        }
        started = time.monotonic()
        exit_code, stderr = run_engine(
            compiler_template,
            substitutions,
            run_dir,
            args.timeout,
            args.cap,
            cap_sh,
            guard_env,
        )
        duration = time.monotonic() - started

        has_out = "{out}" in compiler_template
        observed, note = classify(exit_code, has_out, out_path)
        if observed == "refused":
            reason = last_line(stderr)
            if reason:
                note = reason
        elif observed == "crashed" and note == "":
            note = last_line(stderr)

        expected = EXPECTED_OUTCOME[task["status"]]
        answer_digest = sha256_file(out_path) if out_path.is_file() else ""
        rows.append(
            {
                "synthetic": "true" if synthetic else "false",
                "task": task["task"],
                "arch": task["arch"],
                "status": task["status"],
                "expected_outcome": expected,
                "observed_outcome": observed,
                "kernel_verdict": kernel_verdicts.get(
                    task["task"], DEFAULT_KERNEL_VERDICT
                ),
                "correct": "true" if observed == expected else "false",
                "exit_code": "" if exit_code is None else str(exit_code),
                "duration_s": f"{duration:.3f}",
                "object_sha256": record["object_sha256"],
                "statement_sha256": record["statement_sha256"],
                "validation_proof_sha256": record["validation_proof_sha256"],
                "answer_sha256": answer_digest,
                "detail": note,
            }
        )

    csv_path = Path(args.out)
    csv_path.parent.mkdir(parents=True, exist_ok=True)
    with csv_path.open("w", newline="", encoding="utf-8") as handle:
        writer = csv.DictWriter(handle, fieldnames=CSV_FIELDS)
        writer.writeheader()
        writer.writerows(rows)

    print_summary(rows, synthetic, csv_path)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except HarnessError as error:
        print(f"SEALED_REFUSED {error.message}", file=sys.stderr)
        sys.exit(error.code)
