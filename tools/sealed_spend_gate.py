#!/usr/bin/env python3
"""Plan-only routing gate for sealed reserve spends (T11.118.4).

The reserve3 spend path runs the frozen release emitter inside
``tools/sealed_jail.sh``.  That path is now rehearsed before a spend: this tool
runs the *same* jail/emitter command line in ``--plan-only`` mode on each
target's public query, verifies the preregistered route for the operation
(``tomont`` -> ``forward-mont``, ``cmul`` -> ``const-mul-mod``), and refuses on
any error, route mismatch, missing plan summary, or written answer.

The check is read-only with respect to reserve state: the jail exposes only the
target's object and public query, the frozen emitter binary is verified against
``research/sealed/frozen.json`` before it runs, and the answer path lives in a
temporary directory that must stay empty.  A refusal is raised as
``PlanGateRefused`` (or exit 1 from the CLI) so the spend application cannot
mark the target spent.

Usage::

    python3 tools/sealed_spend_gate.py \
        --preregistration research/sealed/reserve3/preregistration.json

    python3 tools/sealed_spend_gate.py \
        --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT \
        --arch arm --op tomont \
        --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
        --query research/sealed/reserve3/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt

For future protected spends, ``--require-attempt-budget`` (or the keyword
``require_attempt_budget=True``) first validates that the preregistration records
an explicit positive-integer per-target attempt budget through
``tools/attempt_budget.py`` and refuses the spend before any target is evaluated
when it is missing, invalid, unlimited or conflicting.  The flag is opt-in so
historical anchored preregistrations and existing callers are unchanged.

Exit status 0 only when every requested target selects its preregistered route
and writes no answer; 1 on any refusal; 2 on usage/setup error.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any, Callable

ROOT = Path(__file__).resolve().parent.parent
TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import attempt_budget as attempt_budget_tool  # noqa: E402

#: Preregistered route class per operation.  Anything not listed here fails
#: closed: a future operation needs an explicit preregistered route before the
#: gate can approve a spend.
EXPECTED_ROUTES: dict[str, str] = {
    "tomont": "forward-mont",
    "cmul": "const-mul-mod",
}

#: Frozen emitter entry name in ``research/sealed/frozen.json`` per arch.
EMITTER_NAMES: dict[str, str] = {"arm": "emit", "x86": "emit_x86"}

FORBIDDEN_PATH_PARTS = (".bench/s2n-bignum/arm/proofs", ".bench/s2n-bignum/x86/proofs",
                        ".bench/ml_files", ".bench/toplevel-thms")


class PlanGateRefused(Exception):
    """Raised when the plan-only routing gate refuses a target."""

    def __init__(self, reason: str, result: dict[str, Any] | None = None) -> None:
        super().__init__(reason)
        self.reason = reason
        self.result = result or {}


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _safe_public_path(path: Path, repo: Path) -> Path:
    """Resolve a target object/query path and reject escapes or proof-tree paths."""
    resolved = path if path.is_absolute() else (repo / path)
    resolved = resolved.resolve()
    try:
        rel = resolved.relative_to(repo.resolve()).as_posix()
    except ValueError:
        raise PlanGateRefused(f"path-outside-repo: {resolved}")
    for forbidden in FORBIDDEN_PATH_PARTS:
        if rel == forbidden or rel.startswith(forbidden + "/"):
            raise PlanGateRefused(f"proof-path-refused: {rel}")
    if not resolved.is_file():
        raise PlanGateRefused(f"input-missing: {path}")
    return resolved


def frozen_emitter(repo: Path, arch: str, frozen_json: Path | None) -> tuple[Path, str, dict[str, Any]]:
    """Return the frozen emitter path, digest, and frozen.json document."""
    frozen_path = frozen_json or (repo / "research/sealed/frozen.json")
    try:
        frozen = json.loads(frozen_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise PlanGateRefused(f"frozen-json-unreadable: {frozen_path}: {exc}")
    wanted = EMITTER_NAMES.get(arch)
    if wanted is None:
        raise PlanGateRefused(f"unsupported-arch: {arch!r}")
    rows = frozen.get("engine_binaries", [])
    entry = next(
        (row for row in rows if isinstance(row, dict) and row.get("name") == wanted),
        None,
    )
    if entry is None or not isinstance(entry.get("sha256"), str):
        raise PlanGateRefused(f"frozen-emitter-missing: {wanted}")
    emitter = repo / str(entry.get("path", f"target/release/{wanted}"))
    if not emitter.is_file():
        raise PlanGateRefused(f"frozen-emitter-absent: {emitter}")
    actual = sha256_file(emitter)
    if actual != entry["sha256"]:
        raise PlanGateRefused(
            f"frozen-emitter-mismatch: {emitter} sha256={actual} expected={entry['sha256']}"
        )
    return emitter, actual, frozen


def _parse_route_selection(stdout: str) -> list[dict[str, str]]:
    selections: list[dict[str, str]] = []
    for line in stdout.splitlines():
        if not line.startswith("ROUTE_SELECTION"):
            continue
        tokens = line.split()[1:]
        fields = {}
        for token in tokens:
            if "=" in token:
                key, value = token.split("=", 1)
                fields[key] = value
        selections.append(fields)
    return selections


def _parse_plan_only(stdout: str) -> list[dict[str, str]]:
    summaries: list[dict[str, str]] = []
    for line in stdout.splitlines():
        if not line.startswith("PLAN_ONLY"):
            continue
        tokens = line.split()[1:]
        fields = {}
        for token in tokens:
            if "=" in token:
                key, value = token.split("=", 1)
                fields[key] = value
        summaries.append(fields)
    return summaries


def evaluate_plan_only_target(
    target: dict[str, Any],
    *,
    repo: Path = ROOT,
    frozen_json: Path | None = None,
    runner: Callable[[list[str], Path, dict[str, str]], subprocess.CompletedProcess] | None = None,
    sealed_manifest: Path | None = None,
    freeze_attestation: Path | None = None,
    timeout: int = 120,
) -> dict[str, Any]:
    """Run the plan-only gate for one target without mutating reserve state."""
    task = str(target.get("task", ""))
    arch = str(target.get("arch", ""))
    op = str(target.get("op", ""))
    object_value = str(target.get("object", ""))
    query_value = str(target.get("query", ""))
    base: dict[str, Any] = {
        "task": task,
        "arch": arch,
        "op": op,
        "expected_route": EXPECTED_ROUTES.get(op),
        "observed_route": None,
        "routes": [],
        "returncode": None,
        "answer_written": False,
        "workdir_entries": [],
        "command": [],
        "stdout": "",
        "stderr": "",
        "ok": False,
        "reason": None,
    }

    def refuse(reason: str) -> dict[str, Any]:
        base["ok"] = False
        base["reason"] = reason
        return base

    if not all((task, arch, op, object_value, query_value)):
        return refuse("target-fields-missing")
    expected = EXPECTED_ROUTES.get(op)
    if expected is None:
        return refuse(f"no-preregistered-route-for-op: {op}")
    if sealed_manifest is not None or freeze_attestation is not None:
        if sealed_manifest is None or freeze_attestation is None:
            return refuse("sealed-manifest-and-freeze-attestation-must-both-be-set")

    try:
        emitter, emitter_sha, _ = frozen_emitter(repo, arch, frozen_json)
        object_path = _safe_public_path(Path(object_value), repo)
        query_path = _safe_public_path(Path(query_value), repo)
    except PlanGateRefused as exc:
        return refuse(exc.reason)

    jail = repo / "tools/sealed_jail.sh"
    if not jail.is_file():
        return refuse(f"jail-driver-missing: {jail}")
    base["emitter"] = {"path": emitter.relative_to(repo).as_posix(), "sha256": emitter_sha}

    with tempfile.TemporaryDirectory(prefix="sealed-plan-gate-") as tmp:
        workdir = Path(tmp)
        out_path = workdir / "answer.txt"
        argv = [
            str(jail),
            "--plan-only",
            task,
            arch,
            str(object_path),
            str(query_path),
            str(out_path),
            str(workdir),
        ]
        base["command"] = argv
        env = dict(os.environ)
        if sealed_manifest is not None and freeze_attestation is not None:
            manifest_path = sealed_manifest if sealed_manifest.is_absolute() else repo / sealed_manifest
            att_path = (
                freeze_attestation if freeze_attestation.is_absolute() else repo / freeze_attestation
            )
            if not manifest_path.is_file() or not att_path.is_file():
                return refuse("sealed-inputs-missing")
            env["TEKMERION_JAIL_SEALED_MANIFEST"] = str(manifest_path.resolve())
            env["TEKMERION_JAIL_FREEZE_ATTESTATION"] = str(att_path.resolve())
        else:
            env.pop("TEKMERION_JAIL_SEALED_MANIFEST", None)
            env.pop("TEKMERION_JAIL_FREEZE_ATTESTATION", None)

        try:
            if runner is None:
                completed = subprocess.run(
                    argv,
                    cwd=str(repo),
                    env=env,
                    capture_output=True,
                    text=True,
                    timeout=timeout,
                    check=False,
                )
            else:
                completed = runner(argv, repo, env)
        except subprocess.TimeoutExpired:
            return refuse("plan-only-timeout")
        except Exception as exc:  # noqa: BLE001 - fail closed on any launcher error
            return refuse(f"plan-only-launch-error: {exc}")

        stdout = completed.stdout if isinstance(completed.stdout, str) else (
            completed.stdout.decode("utf-8", "replace") if completed.stdout else ""
        )
        stderr = completed.stderr if isinstance(completed.stderr, str) else (
            completed.stderr.decode("utf-8", "replace") if completed.stderr else ""
        )
        base["returncode"] = completed.returncode
        base["stdout"] = stdout
        base["stderr"] = stderr
        selections = _parse_route_selection(stdout)
        routes = [row.get("class", "") for row in selections]
        base["routes"] = routes
        base["observed_route"] = routes[0] if routes else None
        summaries = _parse_plan_only(stdout)
        base["plan_only"] = summaries
        base["answer_written"] = out_path.exists()
        base["workdir_entries"] = sorted(path.name for path in workdir.iterdir())

        if completed.returncode != 0:
            return refuse(f"jail-rc={completed.returncode}")
        if not selections:
            return refuse("route-selection-missing")
        if any(row.get("basis") != "conclusion" for row in selections):
            return refuse("route-selection-basis-not-conclusion")
        if len(routes) != 1 or routes[0] != expected:
            return refuse(f"route-mismatch: observed={routes!r} expected={expected!r}")
        if len(summaries) != 1:
            return refuse(f"plan-only-summary-count={len(summaries)}")
        summary = summaries[0]
        if (
            summary.get("arch") != arch
            or summary.get("task") != task
            or summary.get("op") != op
            or summary.get("out") != "unwritten"
        ):
            return refuse(f"plan-only-summary-mismatch: {summary}")
        if base["answer_written"]:
            return refuse("plan-only-wrote-answer")
        if base["workdir_entries"]:
            return refuse("plan-only-wrote-files: " + ",".join(base["workdir_entries"]))

    base["ok"] = True
    base["reason"] = None
    return base


def require_plan_only_target(
    target: dict[str, Any],
    **kwargs: Any,
) -> dict[str, Any]:
    result = evaluate_plan_only_target(target, **kwargs)
    if not result["ok"]:
        raise PlanGateRefused(result.get("reason") or "plan-gate-refused", result)
    return result


def targets_from_preregistration(prereg_path: Path, repo: Path = ROOT) -> list[dict[str, Any]]:
    """Extract target records (with object/query paths) from a preregistration."""
    try:
        prereg = json.loads(prereg_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise PlanGateRefused(f"preregistration-unreadable: {prereg_path}: {exc}")
    raw_targets = prereg.get("targets")
    if not isinstance(raw_targets, list) or not raw_targets:
        raise PlanGateRefused("preregistration-has-no-targets")

    sibling_map: dict[str, dict[str, Any]] = {}
    sibling = prereg_path.resolve().parent / "targets.json"
    if sibling.is_file():
        try:
            sib = json.loads(sibling.read_text(encoding="utf-8"))
            for row in sib.get("targets", []):
                if isinstance(row, dict) and isinstance(row.get("task"), str):
                    sibling_map[row["task"]] = row
        except (OSError, json.JSONDecodeError):
            pass

    out: list[dict[str, Any]] = []
    for row in raw_targets:
        if not isinstance(row, dict) or not isinstance(row.get("task"), str):
            raise PlanGateRefused("malformed-preregistration-target")
        merged = dict(sibling_map.get(row["task"], {}))
        for key, value in row.items():
            if value is not None:
                merged[key] = value
        if not merged.get("object") or not merged.get("query"):
            raise PlanGateRefused(
                f"preregistration-target-missing-paths: {row.get('task')}"
            )
        out.append(merged)
    return out


def check_preregistration_attempt_budget(prereg_path: Path) -> dict[str, Any]:
    """Validate a preregistration's explicit attempt budget (generic hook)."""
    return attempt_budget_tool.validate_preregistration_budget(prereg_path)


def evaluate_preregistration_gate(
    prereg_path: Path,
    **kwargs: Any,
) -> dict[str, Any]:
    repo = kwargs.get("repo", ROOT)
    require_attempt_budget = bool(kwargs.pop("require_attempt_budget", False))
    attempt_budget_report: dict[str, Any] | None = None
    if require_attempt_budget:
        attempt_budget_report = check_preregistration_attempt_budget(prereg_path)
        if not attempt_budget_report.get("ok"):
            problems = attempt_budget_report.get("problems") or ["invalid-budget"]
            return {
                "ok": False,
                "reason": "attempt-budget-refused:" + ";".join(str(p) for p in problems),
                "results": [],
                "attempt_budget": attempt_budget_report,
            }
    try:
        targets = targets_from_preregistration(prereg_path, repo)
    except PlanGateRefused as exc:
        report: dict[str, Any] = {"ok": False, "reason": exc.reason, "results": []}
        if attempt_budget_report is not None:
            report["attempt_budget"] = attempt_budget_report
        return report
    results = [evaluate_plan_only_target(target, **kwargs) for target in targets]
    ok = all(result["ok"] for result in results)
    reason = None if ok else next(result["reason"] for result in results if not result["ok"])
    report = {"ok": ok, "reason": reason, "results": results}
    if attempt_budget_report is not None:
        report["attempt_budget"] = attempt_budget_report
    return report


def require_preregistration_gate(prereg_path: Path, **kwargs: Any) -> dict[str, Any]:
    report = evaluate_preregistration_gate(prereg_path, **kwargs)
    if not report["ok"]:
        raise PlanGateRefused(report.get("reason") or "plan-gate-refused", report)
    return report


def _print_result(result: dict[str, Any]) -> None:
    for line in str(result.get("stdout", "")).splitlines():
        print(f"  {line}")
    if result.get("stderr"):
        for line in str(result["stderr"]).splitlines():
            print(f"  stderr: {line}")
    if result.get("ok"):
        print(
            "PLAN_GATE OK "
            f"task={result.get('task')} arch={result.get('arch')} op={result.get('op')} "
            f"expected_route={result.get('expected_route')} "
            f"observed_route={result.get('observed_route')} "
            f"rc={result.get('returncode')} answer_written=no workdir_entries=0"
        )
    else:
        print(
            "PLAN_GATE REFUSED "
            f"task={result.get('task')} arch={result.get('arch')} op={result.get('op')} "
            f"reason={result.get('reason')}"
        )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preregistration", type=Path)
    parser.add_argument("--task")
    parser.add_argument("--arch")
    parser.add_argument("--op")
    parser.add_argument("--object")
    parser.add_argument("--query")
    parser.add_argument("--frozen", type=Path, default=None)
    parser.add_argument("--sealed-manifest", type=Path, default=None)
    parser.add_argument("--freeze-attestation", type=Path, default=None)
    parser.add_argument("--timeout", type=int, default=120)
    parser.add_argument("--require-attempt-budget", action="store_true")
    parser.add_argument("--json", action="store_true", dest="as_json")
    args = parser.parse_args(argv)

    if args.preregistration is None and not all((args.task, args.arch, args.op, args.object, args.query)):
        parser.error("give --preregistration or all of --task/--arch/--op/--object/--query")
    if args.preregistration is not None and any((args.task, args.arch, args.op, args.object, args.query)):
        parser.error("--preregistration and explicit target arguments are mutually exclusive")
    if args.require_attempt_budget and args.preregistration is None:
        parser.error("--require-attempt-budget requires --preregistration")

    kwargs: dict[str, Any] = {
        "repo": ROOT,
        "frozen_json": args.frozen,
        "sealed_manifest": args.sealed_manifest,
        "freeze_attestation": args.freeze_attestation,
        "timeout": args.timeout,
    }
    if args.preregistration is not None:
        if args.require_attempt_budget:
            kwargs["require_attempt_budget"] = True
        report = evaluate_preregistration_gate(args.preregistration, **kwargs)
        results = report["results"]
        if report["reason"] and not results:
            print(f"PLAN_GATE REFUSED preregistration={args.preregistration} reason={report['reason']}")
            print("PLAN_GATE REFUSED count=0")
            return 1
    else:
        target = {
            "task": args.task,
            "arch": args.arch,
            "op": args.op,
            "object": args.object,
            "query": args.query,
        }
        results = [evaluate_plan_only_target(target, **kwargs)]
        report = {
            "ok": results[0]["ok"],
            "reason": results[0]["reason"],
            "results": results,
        }

    if args.as_json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        for result in results:
            _print_result(result)
        if report["ok"]:
            print(f"PLAN_GATE_ALL_OK count={len(results)}")
        else:
            print(f"PLAN_GATE REFUSED count={len(results)} reason={report['reason']}")
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
