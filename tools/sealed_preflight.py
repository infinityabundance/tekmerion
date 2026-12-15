#!/usr/bin/env python3
"""Blocking preflight for a sealed population run (T11.99.1).

A sealed run may start only after this gate passes.  Population 3 was started
while two pre-run gates were failing; that is the defect this tool closes: a
failing gate is now a refusal, not a warning.

Checks (one output line each, then a final verdict)
---------------------------------------------------
1. ``blindness``      Re-run the receipt-name check under the *preregistered*
                      rule.  If the preregistration records an op-level
                      relaxation, naming selected op tokens is permitted.
                      A named selected task id is permitted only when that
                      exact id is covered by a recorded task-id relaxation
                      (an entry with a non-empty ``kind`` and a valid
                      ``tasks``/``task_ids`` list of non-empty strings).
                      Malformed relaxation entries are ignored, never treated
                      as covering anything.  If no op relaxation is recorded,
                      a named selected op token fails too.
2. ``freeze_identity``The freeze ref must be an immutable commit SHA or a tag
                      that resolves to a commit.  ``staging``, ``main``,
                      ``master`` and every name that exists under
                      ``refs/heads/`` fail; the attestation's ``source_commit``
                      must be the frozen commit.
3. ``jail_selftest``  ``tools/sealed_jail_selftest.sh`` must exit 0.  It is run
                      through ``tools/cap.sh`` (default cap 8G) because it
                      invokes the emitter.
4. ``digest_pins``    The manifest, guard-manifest, frozen-engine and freeze
                      attestation digests recorded in the preregistration must
                      equal the files passed.

Exit status: 0 on ``PREFLIGHT OK``; 2 on ``PREFLIGHT FAIL reason=...``.

The ``--stamp`` file records the computed digests and every gate result.
``tools/sealed_bench.py --preflight/--require-preflight`` refuses to start
unless a stamp exists, records ``ok: true``, and its digests still match the
inputs.

Usage::

    python3 tools/sealed_preflight.py \
        --preregistration research/sealed/population3/preregistration.json \
        --manifest research/sealed/population3/harness-manifest-jail.json \
        --guards research/sealed/population3/guard-manifest.json \
        --freeze research/sealed/frozen.json \
        --stamp research/sealed/population3/preflight-stamp.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Callable

PROTOCOL = "tekmerion-sealed-preflight"
VERSION = 1
TASK = "T11.99.1"

BRANCH_NAMES = ("staging", "main", "master")
HEX40 = re.compile(r"^[0-9a-f]{40}$")

RESERVE_PATH = "research/axis-a/sealed-reserve.json"
RESERVE_SCHEMA = "tekmerion.sealed-reserve.v1"
DISCLOSED_ALLOWLIST_PATH = "research/axis-a/disclosed-development-allowlist.json"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_json(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        raise SystemExit(f"sealed_preflight: not found: {path}")
    except json.JSONDecodeError as error:
        raise SystemExit(f"sealed_preflight: not JSON: {path}: {error}")
    if not isinstance(data, dict):
        raise SystemExit(f"sealed_preflight: expected a JSON object: {path}")
    return data


def git(repo: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", "--no-optional-locks", "-C", str(repo), *args],
        capture_output=True,
        text=True,
    )


def git_ok(repo: Path, *args: str) -> bool:
    return git(repo, *args).returncode == 0


# ---------------------------------------------------------------------------
# Selected population
# ---------------------------------------------------------------------------


def selected_task_ids(manifest: dict) -> list[str]:
    tasks = manifest.get("tasks")
    if not isinstance(tasks, list):
        return []
    return [entry["task"] for entry in tasks if isinstance(entry.get("task"), str)]


def selected_ops(prereg: dict, prereg_path: Path) -> tuple[list[str], str]:
    """Return the selected op tokens and where they came from.

    The preregistration may carry a ``targets`` list; otherwise the sibling
    ``targets.json`` written by the selector is authoritative; otherwise the
    recorded ``blindness_check.selected_ops_named`` is used.
    """
    candidates: list[str] = []
    source = "none"

    targets = prereg.get("targets")
    if isinstance(targets, list) and targets:
        vals = [t.get("op") for t in targets if isinstance(t, dict) and t.get("op")]
        if vals:
            candidates, source = vals, "preregistration.targets"

    if not candidates:
        sibling = prereg_path.resolve().parent / "targets.json"
        if sibling.is_file():
            try:
                data = json.loads(sibling.read_text(encoding="utf-8"))
                vals = [
                    t.get("op")
                    for t in data.get("targets", [])
                    if isinstance(t, dict) and t.get("op")
                ]
                if vals:
                    candidates, source = vals, str(sibling)
            except (OSError, json.JSONDecodeError):
                pass

    if not candidates:
        recorded = prereg.get("blindness_check", {}).get("selected_ops_named")
        if isinstance(recorded, list) and recorded:
            candidates, source = [str(v) for v in recorded], "blindness_check"

    # De-duplicate while preserving order.
    seen: set[str] = set()
    ordered = []
    for op in candidates:
        if op not in seen:
            seen.add(op)
            ordered.append(op)
    return ordered, source


def relaxation_ops(prereg: dict, prereg_path: Path) -> set[str]:
    """Ops for which the preregistration records an op-level relaxation."""
    relaxed: set[str] = set()
    relaxations = prereg.get("relaxations")
    if isinstance(relaxations, list):
        for entry in relaxations:
            if isinstance(entry, dict):
                for op in entry.get("ops", []) or []:
                    relaxed.add(str(op))

    sibling = prereg_path.resolve().parent / "targets.json"
    if sibling.is_file():
        try:
            data = json.loads(sibling.read_text(encoding="utf-8"))
            for op in data.get("relaxed_ops", []) or []:
                relaxed.add(str(op))
            relaxation = data.get("relaxation")
            if isinstance(relaxation, dict):
                for op in relaxation.get("ops", []) or []:
                    relaxed.add(str(op))
        except (OSError, json.JSONDecodeError):
            pass
    return relaxed


def relaxation_recorded(prereg: dict) -> bool:
    relaxations = prereg.get("relaxations")
    if not isinstance(relaxations, list):
        return False
    return any(
        isinstance(entry, dict) and entry.get("ops") for entry in relaxations
    )


def task_relaxation_entries(prereg: dict) -> list[dict]:
    """Valid task-id-level relaxation entries recorded in the preregistration.

    An entry qualifies only when it is an object with a non-empty string
    ``kind`` and a ``tasks`` (or ``task_ids``) list whose every element is a
    non-empty string.  Anything malformed is ignored outright: a broken entry
    must never relax a task id (fail closed).
    """
    entries: list[dict] = []
    relaxations = prereg.get("relaxations")
    if not isinstance(relaxations, list):
        return entries
    for entry in relaxations:
        if not isinstance(entry, dict):
            continue
        kind = entry.get("kind")
        if not isinstance(kind, str) or not kind.strip():
            continue
        raw = entry.get("tasks")
        if raw is None:
            raw = entry.get("task_ids")
        if not isinstance(raw, list) or not raw:
            continue
        if not all(isinstance(task, str) and task.strip() for task in raw):
            continue
        entries.append({"kind": kind, "tasks": sorted(set(raw))})
    return entries


def relaxation_tasks(prereg: dict) -> set[str]:
    """Task ids covered by a recorded task-id-level relaxation."""
    relaxed: set[str] = set()
    for entry in task_relaxation_entries(prereg):
        relaxed.update(entry["tasks"])
    return relaxed


# ---------------------------------------------------------------------------
# Receipt corpus
# ---------------------------------------------------------------------------


def named_in_working_tree(receipts: Path) -> Callable[[str], bool]:
    text = "\n".join(
        path.read_text(encoding="utf-8", errors="ignore")
        for path in sorted(receipts.rglob("*"))
        if path.is_file()
    )

    def named(needle: str) -> bool:
        return needle in text

    return named


def named_at_git_ref(repo: Path, ref: str) -> Callable[[str], bool]:
    def named(needle: str) -> bool:
        result = git(
            repo,
            "grep",
            "-q",
            "-F",
            "-e",
            needle,
            ref,
            "--",
            "research/receipts",
        )
        if result.returncode == 2:
            raise RuntimeError(result.stderr.strip() or "git grep failed")
        return result.returncode == 0

    return named


# ---------------------------------------------------------------------------
# Blind reserve (T11.101.3)
# ---------------------------------------------------------------------------


def reserve_digest(tasks: list[str]) -> str:
    """The digest recorded in ``sealed-reserve.json``.

    ``sha256`` of the sorted ids, one per line, each terminated by ``\n``.
    """
    material = "".join(task + "\n" for task in sorted(tasks))
    return hashlib.sha256(material.encode("utf-8")).hexdigest()


def load_reserve(repo: Path) -> tuple[dict, list[str]]:
    """Load the tracked reserve; return ``({}, failures)`` on any defect."""
    path = repo / RESERVE_PATH
    if not path.is_file():
        return {}, [f"reserve manifest missing: {path}"]
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        return {}, [f"reserve manifest unreadable: {error}"]
    if not isinstance(data, dict):
        return {}, ["reserve manifest must be a JSON object"]

    failures: list[str] = []
    if data.get("schema") != RESERVE_SCHEMA:
        failures.append(
            f"reserve schema is {data.get('schema')!r}, expected {RESERVE_SCHEMA!r}"
        )
    tasks = data.get("tasks")
    if (
        not isinstance(tasks, list)
        or not tasks
        or not all(isinstance(task, str) and task for task in tasks)
    ):
        failures.append("reserve tasks must be a non-empty list of non-empty strings")
        tasks = []
    if len(set(tasks)) != len(tasks):
        failures.append("reserve tasks contains duplicate ids")
    size = data.get("size")
    if not isinstance(size, int) or isinstance(size, bool) or size != len(tasks):
        failures.append(f"reserve size {size!r} does not match {len(tasks)} task ids")
    recorded = data.get("sha256")
    computed = reserve_digest(tasks) if tasks else ""
    if recorded != computed:
        failures.append(
            f"reserve sha256 {recorded!r} does not match the task list {computed!r}"
        )
    return data, failures


def check_reserve(
    repo: Path, manifest: dict, extra_spent: list[str]
) -> tuple[bool, dict, str]:
    """Fail if a reserved id leaks into the allow-list, a spent manifest or the run.

    The disclosed allow-list is always checked.  Additional spent manifests may
    be passed with ``--spent-manifest`` (repeatable).  The selected population
    is the harness manifest being preflighted.
    """
    data, failures = load_reserve(repo)
    reserve = data.get("tasks") if isinstance(data, dict) else None
    reserve_set = {
        task for task in reserve if isinstance(task, str)
    } if isinstance(reserve, list) else set()

    spent_sources: dict[str, set[str]] = {}

    disclosed = repo / DISCLOSED_ALLOWLIST_PATH
    if not disclosed.is_file():
        failures.append(f"disclosed allow-list missing: {disclosed}")
    else:
        try:
            document = json.loads(disclosed.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as error:
            failures.append(f"disclosed allow-list unreadable: {error}")
        else:
            spent = document.get("spent") if isinstance(document, dict) else None
            if isinstance(spent, dict):
                spent_sources[str(disclosed)] = set(spent.keys())
            else:
                failures.append("disclosed allow-list has no spent object")

    for raw in extra_spent:
        path = Path(raw)
        if not path.is_absolute():
            path = repo / path
        if not path.is_file():
            failures.append(f"spent manifest missing: {path}")
            continue
        try:
            document = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as error:
            failures.append(f"spent manifest unreadable: {path}: {error}")
            continue
        spent = document.get("spent") if isinstance(document, dict) else None
        if not isinstance(spent, dict):
            failures.append(f"spent manifest has no spent object: {path}")
            continue
        spent_sources[str(path)] = set(spent.keys())

    selected = set(selected_task_ids(manifest))
    leaks: dict[str, list[str]] = {}
    for source, ids in spent_sources.items():
        hit = sorted(reserve_set & ids)
        if hit:
            leaks[source] = hit
    selected_hits = sorted(reserve_set & selected)
    if selected_hits:
        leaks["selected_population"] = selected_hits

    for source, hits in leaks.items():
        failures.append(f"reserve id in {source}: " + ",".join(hits))

    detail = {
        "ok": not failures,
        "reserve_path": str(repo / RESERVE_PATH),
        "reserve_size": len(reserve_set),
        "selected_count": len(selected),
        "spent_sources": {name: len(ids) for name, ids in spent_sources.items()},
        "leaks": leaks,
        "failures": failures,
    }
    summary = "reserve={} selected={} spent_sources={} leaks={}".format(
        len(reserve_set),
        len(selected),
        len(spent_sources),
        sum(len(hits) for hits in leaks.values()),
    )
    return not failures, detail, summary


# ---------------------------------------------------------------------------
# Checks
# ---------------------------------------------------------------------------


def check_blindness(
    prereg: dict,
    prereg_path: Path,
    manifest: dict,
    receipts: Path,
    receipts_at: str | None,
    repo: Path,
) -> tuple[bool, dict, str]:
    tasks = selected_task_ids(manifest)
    ops, ops_source = selected_ops(prereg, prereg_path)
    if receipts_at:
        named = named_at_git_ref(repo, receipts_at)
        corpus = f"git:{receipts_at}"
    else:
        if not receipts.is_dir():
            return False, {"corpus": str(receipts)}, f"receipts directory missing: {receipts}"
        named = named_in_working_tree(receipts)
        corpus = str(receipts)

    named_tasks = sorted(task for task in tasks if named(task))
    named_ops = sorted(op for op in ops if named(op))
    relaxed = relaxation_recorded(prereg)
    relaxed_set = sorted(relaxation_ops(prereg, prereg_path))
    task_entries = task_relaxation_entries(prereg)
    relaxed_tasks_set = relaxation_tasks(prereg)
    relaxed_task_ids = sorted(relaxed_tasks_set)
    relaxed_named_tasks = sorted(t for t in named_tasks if t in relaxed_tasks_set)
    unrelaxed_named_tasks = sorted(t for t in named_tasks if t not in relaxed_tasks_set)

    failures: list[str] = []
    if unrelaxed_named_tasks:
        failures.append(
            "selected task id(s) named: " + ",".join(unrelaxed_named_tasks)
        )
    if not relaxed and named_ops:
        failures.append("selected op token(s) named without a recorded relaxation: " + ",".join(named_ops))

    detail = {
        "ok": not failures,
        "corpus": corpus,
        "ops_source": ops_source,
        "selected_task_ids_named": named_tasks,
        "selected_task_ids_relaxed": relaxed_named_tasks,
        "selected_task_ids_unrelaxed": unrelaxed_named_tasks,
        "selected_ops_named": named_ops,
        "relaxation_recorded": relaxed,
        "relaxed_ops": relaxed_set,
        "relaxed_task_ids": relaxed_task_ids,
        "task_relaxation_entries": task_entries,
        "failures": failures,
    }
    summary = (
        "selected_tasks_named=[{}] op_tokens_named=[{}] "
        "unrelaxed_tasks_named=[{}] relaxation_recorded={} "
        "relaxed_task_ids=[{}] relaxed_ops=[{}] relaxation_kinds=[{}] "
        "corpus={}".format(
            ",".join(named_tasks),
            ",".join(named_ops),
            ",".join(unrelaxed_named_tasks),
            str(relaxed).lower(),
            ",".join(relaxed_task_ids),
            ",".join(relaxed_set),
            ",".join(entry["kind"] for entry in task_entries),
            corpus,
        )
    )
    return not failures, detail, summary


def check_freeze_identity(
    guard: dict, manifest: dict, manifest_path: Path, repo: Path
) -> tuple[bool, dict, str]:
    failures: list[str] = []
    freeze_commit = guard.get("freeze_commit")
    if not isinstance(freeze_commit, str) or not HEX40.match(freeze_commit):
        failures.append(f"guard freeze_commit is not a 40-hex sha1: {freeze_commit!r}")

    refs: list[tuple[str, str]] = []
    if isinstance(guard.get("freeze_tag"), str) and guard["freeze_tag"]:
        refs.append(("guard_manifest.freeze_tag", guard["freeze_tag"]))
    sealed_guard = manifest.get("sealed_guard")
    if isinstance(sealed_guard, dict) and isinstance(sealed_guard.get("freeze_tag"), str):
        if sealed_guard["freeze_tag"]:
            refs.append(("manifest.sealed_guard.freeze_tag", sealed_guard["freeze_tag"]))
    if not refs:
        failures.append("no freeze_tag recorded in the guard manifest or sealed_guard block")

    distinct = {value for _, value in refs}
    if len(distinct) > 1:
        failures.append("freeze_tag values disagree: " + ", ".join(sorted(distinct)))

    resolved: str | None = None
    for where, ref in refs:
        if ref in BRANCH_NAMES:
            failures.append(f"{where}={ref!r} is a branch name")
            continue
        if git_ok(repo, "show-ref", "--verify", "--quiet", f"refs/heads/{ref}"):
            failures.append(f"{where}={ref!r} exists under refs/heads/ (a branch, not immutable)")
            continue
        if HEX40.match(ref):
            check = git(repo, "cat-file", "-e", f"{ref}^{{commit}}")
            if check.returncode != 0:
                failures.append(f"{where}={ref!r} is not a commit in this repository")
                continue
            got = ref.lower()
        else:
            if not git_ok(repo, "show-ref", "--verify", "--quiet", f"refs/tags/{ref}"):
                failures.append(f"{where}={ref!r} is neither a commit SHA nor a tag")
                continue
            result = git(repo, "rev-parse", "--verify", f"{ref}^{{commit}}")
            if result.returncode != 0:
                failures.append(f"{where}={ref!r} does not resolve to a commit")
                continue
            got = result.stdout.strip().lower()
        if freeze_commit and got != freeze_commit:
            failures.append(f"{where}={ref!r} resolves to {got}, not freeze_commit {freeze_commit}")
            continue
        resolved = got

    # The attestation's source commit must be the immutable freeze commit.
    attestation_path = None
    if isinstance(sealed_guard, dict) and isinstance(sealed_guard.get("freeze_attestation"), str):
        attestation_path = manifest_path.resolve().parent / sealed_guard["freeze_attestation"]
    source_commit = None
    if attestation_path is not None:
        if attestation_path.is_file():
            att = load_json(attestation_path)
            source_commit = att.get("source_commit")
            if not isinstance(source_commit, str) or not HEX40.match(source_commit):
                failures.append(f"attestation source_commit is not a 40-hex sha1: {source_commit!r}")
            elif freeze_commit and source_commit != freeze_commit:
                failures.append(
                    f"attestation source_commit {source_commit} is not freeze_commit {freeze_commit}"
                )
            if att.get("freeze_tag") != (guard.get("freeze_tag")):
                failures.append(
                    "attestation freeze_tag {!r} disagrees with guard freeze_tag {!r}".format(
                        att.get("freeze_tag"), guard.get("freeze_tag")
                    )
                )
        else:
            failures.append(f"freeze attestation not found: {attestation_path}")
    else:
        failures.append("manifest has no sealed_guard.freeze_attestation to check")

    detail = {
        "ok": not failures,
        "freeze_commit": freeze_commit,
        "refs": [{"where": where, "value": value} for where, value in refs],
        "resolved_commit": resolved,
        "source_commit": source_commit,
        "attestation": str(attestation_path) if attestation_path else None,
        "failures": failures,
    }
    summary = "freeze_tag={} resolved={} source_commit={}".format(
        guard.get("freeze_tag"), resolved, source_commit
    )
    return not failures, detail, summary


def check_jail_selftest(
    repo: Path,
    selftest: Path,
    cap_sh: Path,
    cap: str,
    timeout: int,
    no_cap: bool,
) -> tuple[bool, dict, str]:
    if not selftest.is_file():
        return False, {"ok": False, "failures": [f"selftest not found: {selftest}"]}, f"selftest not found: {selftest}"
    command = [str(selftest)]
    if not no_cap and cap_sh.is_file():
        command = [str(cap_sh), "--timeout", str(timeout), cap, "--", str(selftest)]
    result = subprocess.run(
        command,
        cwd=str(repo),
        capture_output=True,
        text=True,
    )
    tail = [line for line in (result.stdout + result.stderr).splitlines() if line.strip()]
    detail = {
        "ok": result.returncode == 0,
        "rc": result.returncode,
        "command": command,
        "tail": tail[-5:],
    }
    if result.returncode != 0:
        detail["failures"] = [f"jail selftest rc={result.returncode}"]
    summary = "rc={} command={}".format(result.returncode, " ".join(command))
    return result.returncode == 0, detail, summary


def check_digest_pins(
    prereg: dict,
    manifest_path: Path,
    guard_path: Path,
    freeze_path: Path,
) -> tuple[bool, dict, str]:
    recorded = prereg.get("digests")
    if not isinstance(recorded, dict) or not recorded:
        return False, {"ok": False, "failures": ["no digests recorded in the preregistration"]}, "recorded=no"

    failures: list[str] = []
    computed: dict[str, str] = {}

    for label, path in (
        ("manifest", manifest_path),
        ("guard", guard_path),
        ("freeze", freeze_path),
    ):
        if not path.is_file():
            failures.append(f"{label} not found: {path}")
            continue
        computed[label] = sha256_file(path)

    manifest_key = (
        "harness_manifest_jail_sha256"
        if "jail" in manifest_path.name.lower()
        else "harness_manifest_sha256"
    )
    pins = [
        ("manifest", manifest_key, "digests." + manifest_key),
        ("guard", "guard_manifest_sha256", "digests.guard_manifest_sha256"),
        ("freeze", "frozen_json_sha256", "digests.frozen_json_sha256"),
    ]
    for label, key, where in pins:
        if label not in computed:
            continue
        expected = recorded.get(key)
        if not isinstance(expected, str):
            failures.append(f"{where} is not recorded")
            continue
        if computed[label] != expected.lower():
            failures.append(
                f"{label} digest {computed[label]} != {where} {expected.lower()}"
            )

    # The freeze attestation named by the sealed_guard block is also pinned.
    attestation_digest = None
    attestation_path = manifest_path.resolve().parent / "freeze-attestation.json"
    manifest_data = load_json(manifest_path)
    sealed_guard = manifest_data.get("sealed_guard")
    if isinstance(sealed_guard, dict) and isinstance(sealed_guard.get("freeze_attestation"), str):
        attestation_path = manifest_path.resolve().parent / sealed_guard["freeze_attestation"]
    if attestation_path.is_file():
        attestation_digest = sha256_file(attestation_path)
        computed["attestation"] = attestation_digest
        expected = recorded.get("freeze_attestation_sha256")
        if not isinstance(expected, str):
            failures.append("digests.freeze_attestation_sha256 is not recorded")
        elif attestation_digest != expected.lower():
            failures.append(
                "attestation digest {} != digests.freeze_attestation_sha256 {}".format(
                    attestation_digest, expected.lower()
                )
            )
    else:
        failures.append(f"freeze attestation not found: {attestation_path}")

    detail = {
        "ok": not failures,
        "computed": computed,
        "manifest_key": manifest_key,
        "failures": failures,
    }
    summary = "manifest={} guard={} freeze={} attestation={}".format(
        computed.get("manifest"),
        computed.get("guard"),
        computed.get("freeze"),
        computed.get("attestation"),
    )
    return not failures, detail, summary


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Blocking preflight gate for a sealed population run (T11.99.1)."
    )
    parser.add_argument("--preregistration", required=True, help="preregistration or plan JSON")
    parser.add_argument("--manifest", required=True, help="harness manifest (the one to run)")
    parser.add_argument("--guards", required=True, help="guard manifest")
    parser.add_argument("--freeze", required=True, help="frozen engine descriptor (frozen.json)")
    parser.add_argument("--stamp", help="write the gate stamp here")
    parser.add_argument(
        "--repo-root",
        default=".",
        help="repository root (default: current directory); git checks run here",
    )
    parser.add_argument(
        "--receipts",
        default=None,
        help="receipt corpus directory (default: <repo>/research/receipts)",
    )
    parser.add_argument(
        "--receipts-at",
        default=None,
        help="read the receipt corpus from this git ref instead of the working tree "
        "(the immutable pre-run corpus)",
    )
    parser.add_argument(
        "--jail-selftest",
        default=None,
        help="jail self-test script (default: <repo>/tools/sealed_jail_selftest.sh)",
    )
    parser.add_argument(
        "--cap-sh",
        default=None,
        help="cap wrapper (default: <repo>/tools/cap.sh)",
    )
    parser.add_argument("--cap", default="8G", help="memory cap for the self-test (default: 8G)")
    parser.add_argument(
        "--selftest-timeout", type=int, default=300, help="self-test timeout in seconds"
    )
    parser.add_argument(
        "--no-cap-selftest",
        action="store_true",
        help="run the self-test directly instead of through tools/cap.sh",
    )
    parser.add_argument(
        "--spent-manifest",
        action="append",
        default=[],
        help="additional spent manifest to check against the blind reserve "
        "(repeatable; the disclosed allow-list is always checked)",
    )
    return parser


def main(argv: list[str]) -> int:
    args = build_parser().parse_args(argv)
    repo = Path(args.repo_root).resolve()

    prereg_path = Path(args.preregistration)
    manifest_path = Path(args.manifest)
    guard_path = Path(args.guards)
    freeze_path = Path(args.freeze)

    prereg = load_json(prereg_path)
    manifest = load_json(manifest_path)
    guard = load_json(guard_path)

    receipts = Path(args.receipts) if args.receipts else repo / "research/receipts"
    selftest = (
        Path(args.jail_selftest) if args.jail_selftest else repo / "tools/sealed_jail_selftest.sh"
    )
    cap_sh = Path(args.cap_sh) if args.cap_sh else repo / "tools/cap.sh"

    checks: dict[str, dict] = {}
    summaries: dict[str, str] = {}
    failures: list[str] = []

    ok, detail, summary = check_blindness(
        prereg, prereg_path, manifest, receipts, args.receipts_at, repo
    )
    checks["blindness"], summaries["blindness"] = detail, summary
    if not ok:
        failures.append("blindness: " + "; ".join(detail["failures"]))

    ok, detail, summary = check_freeze_identity(guard, manifest, manifest_path, repo)
    checks["freeze_identity"], summaries["freeze_identity"] = detail, summary
    if not ok:
        failures.append("freeze_identity: " + "; ".join(detail["failures"]))

    ok, detail, summary = check_jail_selftest(
        repo, selftest, cap_sh, args.cap, args.selftest_timeout, args.no_cap_selftest
    )
    checks["jail_selftest"], summaries["jail_selftest"] = detail, summary
    if not ok:
        failures.append("jail_selftest: " + "; ".join(detail.get("failures", ["failed"])))

    ok, detail, summary = check_digest_pins(prereg, manifest_path, guard_path, freeze_path)
    checks["digest_pins"], summaries["digest_pins"] = detail, summary
    if not ok:
        failures.append("digest_pins: " + "; ".join(detail["failures"]))

    ok, detail, summary = check_reserve(repo, manifest, args.spent_manifest)
    checks["reserve"], summaries["reserve"] = detail, summary
    if not ok:
        failures.append("reserve: " + "; ".join(detail["failures"]))

    for name in ("blindness", "freeze_identity", "jail_selftest", "digest_pins", "reserve"):
        state = "OK" if checks[name]["ok"] else "FAIL"
        print(f"PREFLIGHT CHECK {name} {state} {summaries[name]}")

    stamp = {
        "protocol": PROTOCOL,
        "version": VERSION,
        "task": TASK,
        "ok": not failures,
        "preregistration": str(prereg_path),
        "manifest": str(manifest_path),
        "guards": str(guard_path),
        "freeze": str(freeze_path),
        "receipts_at": args.receipts_at,
        "digests": {
            "manifest": checks["digest_pins"]["computed"].get("manifest"),
            "guard_manifest": checks["digest_pins"]["computed"].get("guard"),
            "frozen_json": checks["digest_pins"]["computed"].get("freeze"),
            "freeze_attestation": checks["digest_pins"]["computed"].get("attestation"),
            "manifest_key": checks["digest_pins"].get("manifest_key"),
        },
        "checks": checks,
        "failures": failures,
    }
    if args.stamp:
        stamp_path = Path(args.stamp)
        stamp_path.parent.mkdir(parents=True, exist_ok=True)
        stamp_path.write_text(json.dumps(stamp, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    if failures:
        print("PREFLIGHT FAIL reason=" + " | ".join(failures))
        return 2
    print("PREFLIGHT OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
