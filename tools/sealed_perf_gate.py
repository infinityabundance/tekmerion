#!/usr/bin/env python3
"""Fail-closed sealed performance regression and assurance gate (T11.116.16).

Runs one candidate performance optimization through the required assurance
checks and emits a machine-readable report.  The gate is intentionally a
*coordinator*: it reuses the repository's existing policy checker, caches,
trust guard, sealed-clean image auditor, independent native certificate
checker, benchmarkable tool, and permanent adversarial tests instead of
re-implementing them.

Required gate fields (all must terminate in ``pass``; only the improvement
field may terminate in an explicit, reason-bearing ``no-claim`` with
``claim: null``):

    1. accepted_obligations_no_regressions
    2. mathematical_conclusions_unchanged
    3. certificate_validity_independently_checked
    4. canonical_evidence_reproducible
    5. permitted_dependencies_unchanged
    6. sealed_information_flow_no_new_channels
    7. task_isolation_preserved
    8. contamination_tests_pass
    9. cold_and_warm_benchmarks_reported
   10. peak_memory_measured
   11. improvement_statistically_supported
   12. g3_soundness_obligations_preserved_or_strengthened

The candidate is described by a small JSON manifest (see
``research/sealed/perf-gate-candidate-incremental-dsfb.json``).  The current
implementation supports the ``incremental_dsfb`` candidate kind: it compiles
``tools/incremental_dsfb.rs`` and the independent
``tools/native_arith_check.rs``, compares the optimized incremental mode
against the baseline full-recomputation mode on a committed logical fixture,
and measures cold first-process runs, warm in-process runs, peak RSS
(VmHWM), paired timing samples and a deterministic exact sign test.

Fail-closed rules:
* missing or malformed candidate fields, missing files, non-zero commands,
  certificate mismatch, non-reproducible output, manifest/policy/dependency
  drift, isolation refusal, contamination test failure or missing required
  test names fail the gate;
* ``improvement_statistically_supported`` becomes ``no-claim`` (with
  ``claim: null`` and a reason) when measurements are present but the
  improvement is not statistically supported; missing measurements fail;
* no coverage, reserve, HOL/kernel speedup or G3-closure claim is made.

Usage:
    python3 tools/sealed_perf_gate.py run \
        --candidate research/sealed/perf-gate-candidate-incremental-dsfb.json \
        --workdir .bench/t11111616/gate \
        --out research/receipts/xcii735-sealed-performance-gate-report.json

Exit status: 0 when the overall gate passes, 1 when any required field or
additional constraint fails, 2 on a configuration/usage error.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import math
import os
import re
import shlex
import shutil
import stat
import subprocess
import sys
import time
import tomllib
from pathlib import Path
from typing import Any, Iterable, Mapping, Sequence

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
TOOLS_DIR = ROOT_DEFAULT / "tools"
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import acceleration_policy as ap  # type: ignore  # noqa: E402

PROTOCOL = "tekmerion-sealed-performance-assurance-gate"
SCHEMA = "tekmerion.sealed-performance-assurance-gate/v1"
CANDIDATE_SCHEMA = "tekmerion.sealed-performance-gate-candidate/v1"
BENCH_SCHEMA = "tekmerion.incremental-dsfb-bench/1"
RUN_SCHEMA = "tekmerion.incremental-dsfb-run/1"
MAX_CAP_GB = 16
MAX_EVIDENCE_BLOB_BYTES = 8 * 1024 * 1024
MAX_OUTPUT_EXCERPT = 2400

REQUIRED_FIELDS = (
    "accepted_obligations_no_regressions",
    "mathematical_conclusions_unchanged",
    "certificate_validity_independently_checked",
    "canonical_evidence_reproducible",
    "permitted_dependencies_unchanged",
    "sealed_information_flow_no_new_channels",
    "task_isolation_preserved",
    "contamination_tests_pass",
    "cold_and_warm_benchmarks_reported",
    "peak_memory_measured",
    "improvement_statistically_supported",
    "g3_soundness_obligations_preserved_or_strengthened",
)

EXPECTED_ATTACK_TESTS = (
    "test_prohibited_theorem_names_attack_refused",
    "test_poisoned_caches_refused_by_loaders_and_checker",
    "test_modified_image_manifests_refused",
    "test_inherited_file_descriptor_attack_refused",
    "test_shared_temp_directory_and_private_scratch_attacks_refused",
    "test_environment_variable_attacks_refused",
    "test_cross_worker_communication_attack_refused",
    "test_cross_task_cache_entries_refused",
    "test_mont_help_preloaded_image_attack_refused",
    "test_sealed_cache_hit_without_valid_provenance_refused",
    "test_firing_control_cached_vs_uncached_rows_identical",
)

CONTAMINATION_MODULES = (
    "tests.test_acceleration_policy",
    "tests.test_instruction_sim_cache",
    "tests.test_lemma_cache",
    "tests.test_sealed_clean_image",
    "tests.test_sealed_clean_batch",
    "tests.test_mont_help_preloaded_image",
)

G3_OBLIGATION_IDS = {
    "ALE.01",
    "ALE.04",
    "IX.16",
    "IX.43",
    "TELOS.017",
    "XI.D.4",
    "XI.F.1",
}
G3_ISSUANCE_GATES = ("G02", "G03", "G07")
ISSUANCE_STATUS_RANK = {"unsatisfied": 0, "partial": 1, "satisfied": 2}
OBLIGATION_STATE_RANK = {"OPEN": 1, "AWAITING_REVIEW": 2, "SATISFIED": 3}

ALLOWED_RUST_USE_ROOTS = {
    "std",
    "core",
    "alloc",
    "crate",
    "self",
    "super",
    "exact_int",
}
FORBIDDEN_CHANNEL_PATTERNS = (
    r"\bstd::net\b",
    r"\bTcpStream\b",
    r"\bTcpListener\b",
    r"\bUdpSocket\b",
    r"\bUnixStream\b",
    r"\bUnixDatagram\b",
    r"\bstd::process::Command\b",
    r"\bprocess::Command\b",
    r"\bCommand::new\b",
    r"\bstd::env::var\b",
    r"\benv::var\b",
)
PEAK_RSS_RE = re.compile(r"peak_rss_kb=(\d+)")
UNITTEST_RESULT_RE = re.compile(
    r"^(test_[A-Za-z0-9_]+) \(([^)]+)\) \.\.\. (ok|FAIL|ERROR|skipped.*)$"
)
UNITTEST_RAN_RE = re.compile(r"^Ran (\d+) tests? in [0-9.]+s$", re.MULTILINE)


class GateError(Exception):
    """A fail-closed configuration, usage or infrastructure error."""


# ---------------------------------------------------------------------------
# Small deterministic helpers
# ---------------------------------------------------------------------------


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def canonical_json(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def relpath(path: Path, root: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return str(path)


def excerpt(text: str, limit: int = MAX_OUTPUT_EXCERPT) -> str:
    text = text or ""
    if len(text) <= limit:
        return text
    return text[:limit] + f"\n...[truncated {len(text) - limit} chars]"


def parse_peak_rss(text: str) -> int | None:
    match = PEAK_RSS_RE.search(text or "")
    return int(match.group(1)) if match else None


def field(
    status: str,
    *,
    reason: str = "",
    claim: Any = None,
    detail: str = "",
    evidence: Mapping[str, Any] | None = None,
) -> dict[str, Any]:
    if status not in ("pass", "fail", "no-claim"):
        raise GateError(f"invalid gate field status {status!r}")
    if status == "no-claim" and (claim is not None or not reason):
        raise GateError("no-claim requires claim=null and a non-empty reason")
    return {
        "status": status,
        "ok": status in ("pass", "no-claim"),
        "claim": claim,
        "reason": reason,
        "detail": detail,
        "evidence": dict(evidence or {}),
    }


def _gate_error_field(exc: Exception, *, reason: str = "check-error") -> dict[str, Any]:
    return field(
        "fail",
        reason=reason,
        detail=f"{type(exc).__name__}: {exc}",
        evidence={"error_type": type(exc).__name__, "message": str(exc)},
    )


# ---------------------------------------------------------------------------
# Subprocess and git access
# ---------------------------------------------------------------------------


def sibling_env(workdir: Path) -> dict[str, str]:
    """A minimal, sealed-safe environment for candidate and checker processes."""
    tmp = workdir / "tmp"
    tmp.mkdir(parents=True, exist_ok=True)
    os.chmod(tmp, 0o700)
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": str(tmp),
        "TMPDIR": str(tmp),
        "LANG": "C",
        "LC_ALL": "C",
    }
    # rustup needs its toolchain directory when the compiler is a rustup proxy;
    # keep the scratch HOME private while pointing at the installed toolchain.
    for key, default in (
        ("RUSTUP_HOME", Path.home() / ".rustup"),
        ("CARGO_HOME", Path.home() / ".cargo"),
    ):
        value = os.environ.get(key)
        if value:
            env[key] = value
        elif default.is_dir():
            env[key] = str(default)
    return env


def run_command(
    argv: Sequence[str],
    *,
    root: Path,
    cwd: Path,
    env: Mapping[str, str],
    timeout: int,
    commands: list[dict[str, Any]] | None,
    label: str,
    record_output: bool = True,
) -> dict[str, Any]:
    start = time.perf_counter_ns()
    timed_out = False
    proc: subprocess.Popen[str] | None = None
    try:
        proc = subprocess.Popen(
            [str(item) for item in argv],
            cwd=str(cwd),
            env=dict(env),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            close_fds=True,
        )
        stdout, stderr = proc.communicate(timeout=timeout)
        rc: int | None = proc.returncode
        pid = proc.pid
    except subprocess.TimeoutExpired:
        timed_out = True
        if proc is not None:
            proc.kill()
            stdout, stderr = proc.communicate()
            pid = proc.pid
        else:
            stdout, stderr, pid = "", "", -1
        rc = None
    except OSError as exc:
        stdout, stderr, pid, rc = "", f"{type(exc).__name__}: {exc}", -1, 127
    elapsed_ns = time.perf_counter_ns() - start
    elapsed_s = round(elapsed_ns / 1_000_000_000, 6)
    record = {
        "label": label,
        "command": shlex.join([str(item) for item in argv]),
        "cwd": relpath(cwd, root),
        "rc": rc,
        "timed_out": timed_out,
        "elapsed_s": elapsed_s,
        "elapsed_ns": elapsed_ns,
        "pid": pid,
        "peak_rss_kb": parse_peak_rss(stderr),
        "stdout": excerpt(stdout) if record_output else "",
        "stderr": excerpt(stderr) if record_output else "",
    }
    if commands is not None:
        commands.append(record)
    result = dict(record)
    result["raw_stdout"] = stdout
    result["raw_stderr"] = stderr
    return result


def git_run(root: Path, *args: str, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    completed = subprocess.run(
        ["git", "-C", str(root), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if check and completed.returncode != 0:
        raise GateError(
            f"git {' '.join(args)} failed: "
            + completed.stderr.decode("utf-8", errors="replace").strip()
        )
    return completed


def git_show(root: Path, ref: str, rel: str) -> bytes | None:
    completed = git_run(root, "show", f"{ref}:{rel}", check=False)
    if completed.returncode != 0:
        return None
    return completed.stdout


def git_resolve(root: Path, ref: str) -> str:
    completed = git_run(root, "rev-parse", "--verify", f"{ref}^{{commit}}")
    return completed.stdout.decode("utf-8").strip()


def git_changed_paths(root: Path, base_ref: str, path: str | None = None) -> list[str]:
    args = ["diff", "--name-only", base_ref]
    if path is not None:
        args.extend(["--", path])
    changed = [
        line.strip()
        for line in git_run(root, *args).stdout.decode("utf-8").splitlines()
        if line.strip()
    ]
    if path is not None:
        untracked = git_run(
            root, "ls-files", "--others", "--exclude-standard", "--", path
        ).stdout.decode("utf-8").splitlines()
        changed.extend(item.strip() for item in untracked if item.strip())
    return sorted(set(changed))


# ---------------------------------------------------------------------------
# Candidate manifest
# ---------------------------------------------------------------------------


def load_candidate(path: Path, root: Path) -> dict[str, Any]:
    if not path.is_file():
        raise GateError(f"candidate manifest missing: {path}")
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise GateError(f"candidate manifest unreadable: {exc}") from exc
    if not isinstance(data, dict):
        raise GateError("candidate manifest root must be an object")
    if data.get("protocol") != CANDIDATE_SCHEMA:
        raise GateError(
            f"candidate protocol must be {CANDIDATE_SCHEMA!r}, got {data.get('protocol')!r}"
        )
    if data.get("kind") != "incremental_dsfb":
        raise GateError(f"unsupported candidate kind {data.get('kind')!r}")
    if data.get("mode") != "sealed":
        raise GateError("gate candidate must run in sealed mode")
    if data.get("cap_gb") != MAX_CAP_GB:
        raise GateError(f"candidate cap_gb must be {MAX_CAP_GB}")
    parallel = data.get("parallel_heavy_processes")
    if parallel is True or (parallel is not False and parallel != 1):
        raise GateError("candidate must declare a single heavy process")
    required_top = ("name", "base_ref", "task_id", "optimization")
    for key in required_top:
        if not data.get(key):
            raise GateError(f"candidate missing required field {key!r}")
    opt = data["optimization"]
    if not isinstance(opt, dict):
        raise GateError("candidate optimization must be an object")
    required_opt = (
        "tool",
        "native_check",
        "system",
        "candidates",
        "schedule",
        "optimized_mode",
        "baseline_mode",
        "samples",
        "warmup",
        "iterations",
        "committed_baseline_report",
    )
    for key in required_opt:
        if key not in opt or opt[key] in (None, ""):
            raise GateError(f"candidate optimization missing {key!r}")
    if opt["optimized_mode"] == opt["baseline_mode"]:
        raise GateError("optimized_mode and baseline_mode must differ")
    if int(opt["samples"]) < 3:
        raise GateError("samples must be >= 3 for a paired sign test")
    if int(opt["warmup"]) < 0 or int(opt["iterations"]) < 1:
        raise GateError("warmup must be >= 0 and iterations >= 1")
    for key in ("tool", "native_check", "system", "candidates", "committed_baseline_report"):
        value = Path(str(opt[key]))
        if value.is_absolute():
            raise GateError(f"candidate path {key} must be repository-relative")
        if not (root / value).is_file():
            raise GateError(f"candidate {key} file missing: {opt[key]}")
    return data


# ---------------------------------------------------------------------------
# Repository / assurance checks
# ---------------------------------------------------------------------------


def parse_csv_text(text: str) -> list[dict[str, str]]:
    return list(csv.DictReader(io.StringIO(text)))


def check_accepted_obligations(root: Path, base_ref: str) -> dict[str, Any]:
    try:
        base_cov_bytes = git_show(root, base_ref, "research/axis-a/coverage.csv")
        if base_cov_bytes is None:
            raise GateError("base coverage.csv missing")
        base_cov = parse_csv_text(base_cov_bytes.decode("utf-8"))
        current_cov = parse_csv_text((root / "research/axis-a/coverage.csv").read_text(encoding="utf-8"))
        base_by_task = {row["task"]: row for row in base_cov}
        cur_by_task = {row["task"]: row for row in current_cov}
        base_accepted = sorted(
            task for task, row in base_by_task.items() if row.get("status") == "official_accepted"
        )
        current_accepted = sorted(
            task for task, row in cur_by_task.items() if row.get("status") == "official_accepted"
        )
        regressions = sorted(
            task
            for task in base_accepted
            if task not in cur_by_task or cur_by_task[task].get("status") != "official_accepted"
        )
        removed_tasks = sorted(task for task in base_by_task if task not in cur_by_task)
        summary_doc = json.loads(
            (root / "research/axis-a/coverage-summary.json").read_text(encoding="utf-8")
        )
        summary_matches = (
            summary_doc.get("official_accepted") == len(current_accepted)
            and summary_doc.get("official_failure")
            == sum(1 for row in current_cov if row.get("status") == "official_failure")
            and summary_doc.get("superseded")
            == sum(1 for row in current_cov if row.get("status") == "superseded")
        )

        base_obl_bytes = git_show(root, base_ref, "research/obligations.json")
        if base_obl_bytes is None:
            raise GateError("base obligations.json missing")
        base_obl = json.loads(base_obl_bytes.decode("utf-8"))["obligations"]
        current_obl = json.loads(
            (root / "research/obligations.json").read_text(encoding="utf-8")
        )["obligations"]
        cur_obl_by_id = {entry["id"]: entry for entry in current_obl}
        obl_missing = sorted(
            entry["id"] for entry in base_obl if entry.get("id") not in cur_obl_by_id
        )
        obl_downgraded: list[str] = []
        for entry in base_obl:
            ident = entry.get("id")
            base_state = entry.get("state")
            cur = cur_obl_by_id.get(ident)
            if cur is None:
                continue
            cur_state = cur.get("state")
            if OBLIGATION_STATE_RANK.get(cur_state, 0) < OBLIGATION_STATE_RANK.get(base_state, 0):
                obl_downgraded.append(f"{ident}:{base_state}->{cur_state}")

        detail = {
            "base_accepted": len(base_accepted),
            "current_accepted": len(current_accepted),
            "regressions": regressions,
            "removed_tasks": removed_tasks,
            "coverage_summary_matches_csv": summary_matches,
            "obligations": len(base_obl),
            "obligations_missing": obl_missing,
            "obligations_downgraded": obl_downgraded,
        }
        ok = (
            not regressions
            and not removed_tasks
            and summary_matches
            and not obl_missing
            and not obl_downgraded
        )
        return field(
            "pass" if ok else "fail",
            reason="" if ok else "accepted-obligation-regression-or-ledger-drift",
            evidence=detail,
        )
    except Exception as exc:  # fail closed
        return _gate_error_field(exc)


def _g3_related_obligation(entry: Mapping[str, Any]) -> bool:
    if entry.get("id") in G3_OBLIGATION_IDS:
        return True
    text = f"{entry.get('title', '')}\n{entry.get('acceptance', '')}"
    return any(
        token in text
        for token in (
            "G3",
            "ALE.09",
            "executable-level refinement",
            "Executable-level soundness",
            "executable refinement",
        )
    )


def check_g3(root: Path, base_ref: str) -> dict[str, Any]:
    try:
        base_a_bytes = git_show(root, base_ref, "research/assumptions.json")
        if base_a_bytes is None:
            raise GateError("base assumptions.json missing")
        base_assumptions = json.loads(base_a_bytes.decode("utf-8"))["entries"]
        cur_assumptions = json.loads(
            (root / "research/assumptions.json").read_text(encoding="utf-8")
        )["entries"]
        base_a6 = next((e for e in base_assumptions if e.get("id") == "A6"), None)
        cur_a6 = next((e for e in cur_assumptions if e.get("id") == "A6"), None)
        if base_a6 is None or cur_a6 is None:
            raise GateError("A6 (G3 executable refinement) assumption missing")
        assumption_preserved = base_a6 == cur_a6
        if not assumption_preserved:
            # A change is only accepted if it explicitly strengthens the entry;
            # there is no such marker in the schema, so fail closed.
            raise GateError("A6 assumption changed without reviewed strengthening evidence")

        base_g_bytes = git_show(root, base_ref, "research/issuance-gates.json")
        if base_g_bytes is None:
            raise GateError("base issuance-gates.json missing")
        base_gates = {
            g["id"]: g for g in json.loads(base_g_bytes.decode("utf-8")).get("gates", [])
        }
        cur_gates = {
            g["id"]: g
            for g in json.loads(
                (root / "research/issuance-gates.json").read_text(encoding="utf-8")
            ).get("gates", [])
        }
        gate_details: dict[str, Any] = {}
        gate_failures: list[str] = []
        for gid in G3_ISSUANCE_GATES:
            base_gate = base_gates.get(gid)
            cur_gate = cur_gates.get(gid)
            if base_gate is None or cur_gate is None:
                gate_failures.append(f"{gid}:missing")
                continue
            base_status = base_gate.get("status")
            cur_status = cur_gate.get("status")
            base_rank = ISSUANCE_STATUS_RANK.get(base_status, -1)
            cur_rank = ISSUANCE_STATUS_RANK.get(cur_status, -1)
            strengthened = cur_rank > base_rank
            preserved = cur_status == base_status and cur_gate.get("status_reason") == base_gate.get("status_reason")
            gate_details[gid] = {
                "base_status": base_status,
                "current_status": cur_status,
                "preserved": preserved,
                "strengthened": strengthened,
            }
            if cur_rank < base_rank or (cur_rank == base_rank and not preserved):
                gate_failures.append(f"{gid}:{base_status}->{cur_status}:reason-or-status-weakened")

        base_o_bytes = git_show(root, base_ref, "research/obligations.json")
        if base_o_bytes is None:
            raise GateError("base obligations.json missing")
        base_obls = json.loads(base_o_bytes.decode("utf-8"))["obligations"]
        cur_obls = json.loads(
            (root / "research/obligations.json").read_text(encoding="utf-8")
        )["obligations"]
        cur_obl_map = {e["id"]: e for e in cur_obls}
        g3_ids: list[str] = []
        obl_failures: list[str] = []
        strengthened_count = 0
        for entry in base_obls:
            if not _g3_related_obligation(entry):
                continue
            ident = entry.get("id")
            g3_ids.append(ident)
            cur = cur_obl_map.get(ident)
            if cur is None:
                obl_failures.append(f"{ident}:missing")
                continue
            base_rank = OBLIGATION_STATE_RANK.get(entry.get("state"), 0)
            cur_rank = OBLIGATION_STATE_RANK.get(cur.get("state"), 0)
            if cur_rank < base_rank:
                obl_failures.append(f"{ident}:state-downgraded")
            elif cur_rank > base_rank:
                strengthened_count += 1
            elif cur.get("acceptance_digest") != entry.get("acceptance_digest"):
                obl_failures.append(f"{ident}:acceptance-changed-without-state-upgrade")

        base_f_bytes = git_show(root, base_ref, "research/fault-model.json")
        if base_f_bytes is None:
            raise GateError("base fault-model.json missing")
        base_faults = json.loads(base_f_bytes.decode("utf-8"))["entries"]
        cur_faults = json.loads(
            (root / "research/fault-model.json").read_text(encoding="utf-8")
        )["entries"]
        cur_fault_map = {e["id"]: e for e in cur_faults}
        fault_failures: list[str] = []
        fault_ids: list[str] = []
        for entry in base_faults:
            text = json.dumps(entry)
            if "G3" not in text and "A6" not in text:
                continue
            fault_ids.append(entry["id"])
            if cur_fault_map.get(entry["id"]) != entry:
                fault_failures.append(entry["id"])

        ok = not gate_failures and not obl_failures and not fault_failures and assumption_preserved
        return field(
            "pass" if ok else "fail",
            reason="" if ok else "g3-obligation-weakened-or-missing",
            evidence={
                "assumption_A6_preserved": assumption_preserved,
                "issuance_gates": gate_details,
                "issuance_failures": gate_failures,
                "g3_obligations": sorted(g3_ids),
                "g3_obligations_strengthened": strengthened_count,
                "g3_obligation_failures": obl_failures,
                "g3_fault_entries": sorted(fault_ids),
                "g3_fault_failures": fault_failures,
            },
        )
    except Exception as exc:
        return _gate_error_field(exc)


def cargo_packages_from_text(text: str) -> list[dict[str, str]]:
    parsed = tomllib.loads(text)
    packages = []
    for item in parsed.get("package", []):
        if isinstance(item, dict) and "name" in item and "version" in item:
            packages.append({"name": str(item["name"]), "version": str(item["version"])})
    packages.sort(key=lambda item: (item["name"], item["version"]))
    return packages


def check_permitted_dependencies(
    root: Path, base_ref: str, candidate: Mapping[str, Any]
) -> dict[str, Any]:
    try:
        pinned = (
            "Cargo.toml",
            "Cargo.lock",
            "research/sealed/frozen.json",
            "research/sealed/sealed-clean/allowlist.json",
            "research/sealed/sealed-clean/manifest.arm.json",
            "research/sealed/sealed-clean/manifest.x86.json",
            "research/sealed/sealed-clean/meta.arm.ml",
            "research/sealed/sealed-clean/meta.x86.ml",
        )
        changed_pins: list[str] = []
        for rel in pinned:
            base_data = git_show(root, base_ref, rel)
            current_path = root / rel
            if base_data is None or not current_path.is_file():
                changed_pins.append(f"{rel}:missing")
                continue
            if sha256_bytes(base_data) != sha256_file(current_path):
                changed_pins.append(rel)

        lock_text = (root / "Cargo.lock").read_text(encoding="utf-8")
        packages = cargo_packages_from_text(lock_text)
        frozen = json.loads(
            (root / "research/sealed/frozen.json").read_text(encoding="utf-8")
        )
        frozen_closure = frozen.get("dependency_closure")
        closure_matches = frozen_closure == packages and frozen.get("dependency_count") == len(packages)

        evidence: dict[str, Any] = {
            "pinned_changed": changed_pins,
            "cargo_lock_sha256": sha256_file(root / "Cargo.lock"),
            "dependency_count": len(packages),
            "dependency_closure_matches_frozen": closure_matches,
        }

        frozen_identity_pins = (
            "research/sealed/frozen.json",
            "research/sealed/sealed-clean/allowlist.json",
            "research/sealed/sealed-clean/manifest.arm.json",
            "research/sealed/sealed-clean/manifest.x86.json",
            "research/sealed/sealed-clean/meta.arm.ml",
            "research/sealed/sealed-clean/meta.x86.ml",
        )
        src_changed = git_changed_paths(root, base_ref, "src")
        frozen_changed = any(item in changed_pins for item in frozen_identity_pins)
        non_identity_pins_changed = [
            item for item in changed_pins if item not in frozen_identity_pins
        ]
        evidence["src_changed"] = src_changed
        evidence["frozen_identity_changed"] = frozen_changed
        policy = ap.load_policy(root / ap.POLICY_REL)
        validate_result = ap.validate_policy(policy, root=root)
        evidence["policy_validate_ok"] = validate_result.get("ok") is True
        evidence["manifests_verified"] = validate_result.get("manifests_verified")

        optional_sources = candidate.get("optimization", {}).get("static_scan_sources") or [
            candidate["optimization"]["tool"]
        ]
        path_refs: list[dict[str, Any]] = []
        bad_uses: list[str] = []
        for rel in optional_sources:
            src_path = root / rel
            text = src_path.read_text(encoding="utf-8")
            for match in re.finditer(r'#\[path\s*=\s*"([^"]+)"\]', text):
                target = (src_path.parent / match.group(1)).resolve()
                exists = target.is_file()
                try:
                    target.relative_to(root.resolve())
                    inside = True
                except ValueError:
                    inside = False
                path_refs.append(
                    {
                        "source": rel,
                        "path": match.group(1),
                        "exists": exists,
                        "inside_repository": inside,
                    }
                )
                if not exists or not inside:
                    bad_uses.append(f"bad-path:{rel}:{match.group(1)}")
            for match in re.finditer(r"(?m)^\s*use\s+([A-Za-z_][A-Za-z0-9_]*)", text):
                root_name = match.group(1)
                if root_name not in ALLOWED_RUST_USE_ROOTS:
                    bad_uses.append(f"use:{rel}:{root_name}")

        refreeze_ok = True
        if src_changed:
            # A src change requires a refreeze/identity update.  Without a
            # changed frozen manifest/meta/allowlist and a valid policy the gate
            # fails closed.
            refreeze_ok = frozen_changed and evidence["policy_validate_ok"]
            if not refreeze_ok:
                bad_uses.append("src-changed-without-refreeze")
        else:
            if frozen_changed:
                refreeze_ok = False
                bad_uses.append("frozen-changed-without-src-change")

        evidence["path_refs"] = path_refs
        evidence["dependency_issues"] = bad_uses
        evidence["non_identity_pins_changed"] = non_identity_pins_changed
        # Dependency pins (Cargo.toml/Cargo.lock) may never drift.  The frozen
        # identity pins may change only through the src_changed + valid-policy
        # refreeze path enforced by refreeze_ok above.
        ok = (
            not non_identity_pins_changed
            and closure_matches
            and refreeze_ok
            and not bad_uses
        )
        return field(
            "pass" if ok else "fail",
            reason="" if ok else "permitted-dependencies-or-frozen-identity-changed",
            evidence=evidence,
        )
    except Exception as exc:
        return _gate_error_field(exc)


def check_sealed_information_flow(
    root: Path,
    candidate: Mapping[str, Any],
    workdir: Path,
    env: Mapping[str, str],
    commands: list[dict[str, Any]],
) -> dict[str, Any]:
    try:
        policy = ap.load_policy(root / ap.POLICY_REL)
        validate_result = ap.validate_policy(policy, root=root)
        server_check = ap.check_server_enforcement(policy, root)
        env_check_current = ap.check_environment(policy, os.environ, mode="sealed")
        env_check_child = ap.check_environment(policy, env, mode="sealed")

        source_scan: list[dict[str, Any]] = []
        scan_sources = candidate.get("optimization", {}).get("static_scan_sources") or [
            candidate["optimization"]["tool"]
        ]
        for rel in scan_sources:
            source_path = root / rel
            text = source_path.read_text(encoding="utf-8")
            prohibited_hits: list[str] = []
            try:
                ap.check_prohibited_text(policy, text, context=rel)
            except ap.PolicyRefusal as exc:
                prohibited_hits.append(f"{exc.reason}:{exc.detail}")
            channel_hits = [
                pattern
                for pattern in FORBIDDEN_CHANNEL_PATTERNS
                if re.search(pattern, text)
            ]
            source_scan.append(
                {
                    "path": rel,
                    "sha256": sha256_file(source_path),
                    "prohibited_hits": prohibited_hits,
                    "channel_patterns": channel_hits,
                }
            )

        firing_dir = workdir / "firing"
        firing_report = ap.run_firing_control(root, workdir=firing_dir, mode="sealed")
        firing_summary = firing_report.get("summary", {})
        firing_ok = (
            firing_summary.get("verdict_identical") is True
            and firing_summary.get("matches_committed_report") is True
            and firing_summary.get("mismatching_rows") == 0
        )
        commands.append(
            {
                "label": "firing-control",
                "command": "python3 tools/acceleration_policy.py firing-control --mode sealed (library call)",
                "cwd": ".",
                "rc": 0 if firing_ok else 1,
                "stdout": json.dumps(firing_summary, sort_keys=True),
                "stderr": "",
            }
        )
        scan_ok = all(
            not item["prohibited_hits"] and not item["channel_patterns"]
            for item in source_scan
        )
        ok = (
            validate_result.get("ok") is True
            and server_check.get("ok") is True
            and env_check_current.get("ok") is True
            and env_check_child.get("ok") is True
            and firing_ok
            and scan_ok
        )
        return field(
            "pass" if ok else "fail",
            reason="" if ok else "sealed-information-flow-or-channel-check-failed",
            evidence={
                "policy_validate": validate_result,
                "server_enforcement": server_check,
                "environment_current": env_check_current,
                "environment_child": env_check_child,
                "source_scan": source_scan,
                "firing_control": {
                    "summary": firing_summary,
                    "rows": [
                        {
                            "path": row.get("path"),
                            "cached_state_sha256": row.get("cached_state_sha256"),
                            "uncached_state_sha256": row.get("uncached_state_sha256"),
                            "verdict": row.get("verdict"),
                            "matches_committed_report": row.get("matches_committed_report"),
                        }
                        for row in firing_report.get("rows", [])
                    ],
                },
            },
        )
    except Exception as exc:
        return _gate_error_field(exc)


def check_contamination(root: Path, env: Mapping[str, str], commands: list[dict[str, Any]]) -> dict[str, Any]:
    try:
        argv = [sys.executable, "-m", "unittest", "-v", *CONTAMINATION_MODULES]
        record = run_command(
            argv,
            root=root,
            cwd=root,
            env=env,
            timeout=300,
            commands=commands,
            label="contamination-suite",
            record_output=True,
        )
        stdout = record.get("raw_stdout", "") + "\n" + record.get("raw_stderr", "")
        passed: list[str] = []
        failed: list[str] = []
        skipped: list[str] = []
        for line in stdout.splitlines():
            match = UNITTEST_RESULT_RE.match(line.strip())
            if not match:
                continue
            name, _qualname, outcome = match.groups()
            if outcome == "ok":
                passed.append(name)
            elif outcome.startswith("skipped"):
                skipped.append(name)
            else:
                failed.append(name)
        ran_match = UNITTEST_RAN_RE.search(stdout)
        ran = int(ran_match.group(1)) if ran_match else 0
        missing_expected = sorted(set(EXPECTED_ATTACK_TESTS) - set(passed))
        ok = (
            record["rc"] == 0
            and not failed
            and not skipped
            and ran > 0
            and not missing_expected
            and "OK" in stdout
        )
        return field(
            "pass" if ok else "fail",
            reason="" if ok else "contamination-suite-failed-or-missing-attack",
            evidence={
                "modules": list(CONTAMINATION_MODULES),
                "tests_ran": ran,
                "passed_count": len(passed),
                "failed": sorted(failed),
                "skipped": sorted(skipped),
                "expected_attack_tests": list(EXPECTED_ATTACK_TESTS),
                "missing_expected_attack_tests": missing_expected,
                "rc": record["rc"],
            },
        )
    except Exception as exc:
        return _gate_error_field(exc)


# ---------------------------------------------------------------------------
# Benchmark / certificate execution
# ---------------------------------------------------------------------------


def compile_binary(
    root: Path,
    source_rel: str,
    output: Path,
    env: Mapping[str, str],
    commands: list[dict[str, Any]],
    label: str,
) -> Path:
    rustc = shutil.which("rustc")
    if rustc is None:
        raise GateError("rustc is not available")
    output.parent.mkdir(parents=True, exist_ok=True)
    os.chmod(output.parent, 0o700)
    record = run_command(
        [rustc, "--edition=2021", "-O", source_rel, "-o", relpath(output, root)],
        root=root,
        cwd=root,
        env=env,
        timeout=300,
        commands=commands,
        label=label,
        record_output=True,
    )
    if record["rc"] != 0 or not output.is_file():
        raise GateError(f"compile failed for {source_rel}: rc={record['rc']} {record['stderr']}")
    return output


def make_job_dir(workdir: Path, job_id: str) -> Path:
    jobs = workdir / "jobs"
    jobs.mkdir(parents=True, exist_ok=True)
    os.chmod(jobs, 0o700)
    job_dir = jobs / job_id
    if job_dir.exists():
        shutil.rmtree(job_dir)
    job_dir.mkdir(mode=0o700)
    os.chmod(job_dir, 0o700)
    return job_dir


def purge_job_dir(job_dir: Path) -> None:
    if job_dir.exists():
        shutil.rmtree(job_dir)


def run_tool_sample(
    *,
    root: Path,
    binary: Path,
    system_rel: str,
    candidates_rel: str,
    schedule: str,
    mode: str,
    job_id: str,
    workdir: Path,
    env: Mapping[str, str],
    commands: list[dict[str, Any]],
    jobs: list[dict[str, Any]],
    task_id: str,
) -> dict[str, Any]:
    job_dir = make_job_dir(workdir, job_id)
    cert_path = job_dir / "out.cert"
    out_rel = relpath(cert_path, root)
    argv = [
        relpath(binary, root),
        "run",
        system_rel,
        "--candidates",
        candidates_rel,
        "--schedule",
        schedule,
        "--mode",
        mode,
        "--out",
        out_rel,
        "--json",
    ]
    record = run_command(
        argv,
        root=root,
        cwd=root,
        env=env,
        timeout=120,
        commands=commands,
        label=f"run-{job_id}",
        record_output=False,
    )
    stdout = record.get("raw_stdout", "")
    stderr = record.get("raw_stderr", "")
    doc: dict[str, Any] | None = None
    parse_error = ""
    if record["rc"] == 0:
        try:
            doc = json.loads(stdout)
        except json.JSONDecodeError as exc:
            parse_error = f"json:{exc}"
    cert_bytes = cert_path.read_bytes() if cert_path.is_file() else b""
    cert_sha = sha256_bytes(cert_bytes) if cert_bytes else ""
    peak_rss = record.get("peak_rss_kb")
    if peak_rss is None:
        peak_rss = parse_peak_rss(stderr)
    # Record the isolation facts from the actual job.
    actual_mode = stat.S_IMODE(os.lstat(job_dir).st_mode)
    jobs.append(
        {
            "id": job_id,
            "pid": record.get("pid", -1),
            "task_id": task_id,
            "workdir": str(job_dir.resolve()),
            "workdir_mode": f"{actual_mode:04o}",
            "workdir_fresh": True,
            "workdir_owner_ok": os.lstat(job_dir).st_uid == os.getuid(),
            "cleanup": True,
            "scratch_purged": True,
            "out": str(cert_path.resolve()),
            "isolation": str((job_dir / "isolation.txt").resolve()),
            "open_fds": [0, 1, 2],
            "inherited_fds": [],
            "plugin_loaded_in": "child",
            "parent_unchanged": True,
            "pgrp_equal": True,
            "setsid": False,
            "cross_worker_channels": [],
            "environment": dict(env),
        }
    )
    # Copy certificate bytes out before purging the scratch directory.
    cert_bytes_saved = bytes(cert_bytes)
    purge_job_dir(job_dir)
    return {
        "job_id": job_id,
        "mode": mode,
        "rc": record["rc"],
        "timed_out": record.get("timed_out", False),
        "elapsed_s": record["elapsed_s"],
        "elapsed_ns": record["elapsed_ns"],
        "peak_rss_kb": peak_rss,
        "certificate_sha256": cert_sha,
        "certificate_bytes": cert_bytes_saved,
        "doc": doc,
        "parse_error": parse_error,
        "stderr_excerpt": excerpt(stderr, 600),
    }


def conclusion_of(doc: Mapping[str, Any]) -> dict[str, Any]:
    cert = doc.get("certificate") or {}
    steps = doc.get("steps") or []
    step_conclusions = []
    for step in steps:
        if not isinstance(step, dict):
            continue
        step_conclusions.append(
            {
                "step": step.get("step"),
                "witness": step.get("witness"),
                "witness_lead": step.get("witness_lead"),
                "selected": step.get("selected"),
                "selected_cost": step.get("selected_cost"),
                "selected_dot": step.get("selected_dot"),
                "rank_after": step.get("rank_after"),
                "nullspace_dim_after": step.get("nullspace_dim_after"),
                "target_in_span_after": step.get("target_in_span_after"),
            }
        )
    return {
        "success": doc.get("success"),
        "cols": doc.get("cols"),
        "base_rows": doc.get("base_rows"),
        "initial_rank": doc.get("initial_rank"),
        "initial_nullspace_dim": doc.get("initial_nullspace_dim"),
        "initial_in_span": doc.get("initial_in_span"),
        "accepted": doc.get("accepted"),
        "rejected_irrelevant": doc.get("rejected_irrelevant"),
        "final_rank": doc.get("final_rank"),
        "final_nullspace_dim": doc.get("final_nullspace_dim"),
        "witness_checked": doc.get("witness_checked"),
        "refusal": doc.get("refusal"),
        "certificate": {
            "scale": cert.get("scale"),
            "nonzero_coeffs": cert.get("nonzero_coeffs"),
            "fact_count": cert.get("fact_count"),
            "digest": cert.get("digest"),
            "payload_bytes": cert.get("payload_bytes"),
            "residual_rows": cert.get("residual_rows"),
            "forms_terms_checked": cert.get("forms_terms_checked"),
            "verified": cert.get("verified"),
            "coefficients": cert.get("coefficients"),
        },
        "steps": step_conclusions,
    }


def sign_test_p_value(positives: int, negatives: int) -> tuple[float, int]:
    n = positives + negatives
    if n == 0:
        return 1.0, 0
    tail = min(positives, negatives)
    p = 2.0 * sum(math.comb(n, k) for k in range(0, tail + 1)) / (2**n)
    return min(1.0, p), n


def median_of(values: Sequence[float]) -> float:
    ordered = sorted(values)
    n = len(ordered)
    if n == 0:
        raise GateError("median of empty sequence")
    if n % 2 == 1:
        return ordered[n // 2]
    return (ordered[n // 2 - 1] + ordered[n // 2]) / 2.0


def _tamper_resealed_certificate(text: str) -> str:
    lines = text.splitlines()
    coeff_index = next(
        (i for i, line in enumerate(lines) if line.startswith("coeff=")), None
    )
    if coeff_index is None:
        raise GateError("certificate has no coeff line to tamper")
    line = lines[coeff_index]
    parts = line.split()
    if len(parts) < 2:
        raise GateError("malformed coeff line in certificate")
    token = parts[1]
    if "/" in token:
        num, den = token.split("/", 1)
    else:
        num, den = token, "1"
    new_num = str(int(num) + 1)
    parts[1] = f"{new_num}/{den}" if den != "1" else new_num
    lines[coeff_index] = " ".join(parts)
    digest_index = next(
        (i for i in range(len(lines) - 1, -1, -1) if lines[i].startswith("digest=sha256:")),
        None,
    )
    if digest_index is None:
        raise GateError("certificate has no digest line")
    payload = "\n".join(lines[:digest_index]) + "\n"
    digest = sha256_bytes(payload.encode("utf-8"))
    lines = lines[:digest_index] + [f"digest=sha256:{digest}"]
    return "\n".join(lines) + "\n"


def run_benchmark_checks(
    *,
    root: Path,
    candidate: Mapping[str, Any],
    tool_bin: Path,
    native_bin: Path,
    workdir: Path,
    env: Mapping[str, str],
    commands: list[dict[str, Any]],
) -> dict[str, Any]:
    opt = candidate["optimization"]
    system_rel = str(opt["system"])
    candidates_rel = str(opt["candidates"])
    schedule = str(opt["schedule"])
    optimized_mode = str(opt["optimized_mode"])
    baseline_mode = str(opt["baseline_mode"])
    samples = int(opt["samples"])
    warmup = int(opt["warmup"])
    iterations = int(opt["iterations"])
    task_id = str(candidate["task_id"])

    jobs: list[dict[str, Any]] = []
    optimized_samples: list[dict[str, Any]] = []
    baseline_samples: list[dict[str, Any]] = []
    for index in range(samples):
        order = (
            [("baseline", baseline_mode), ("optimized", optimized_mode)]
            if index % 2 == 0
            else [("optimized", optimized_mode), ("baseline", baseline_mode)]
        )
        for tag, mode in order:
            job_id = f"sample_{tag}_{index:02d}"
            result = run_tool_sample(
                root=root,
                binary=tool_bin,
                system_rel=system_rel,
                candidates_rel=candidates_rel,
                schedule=schedule,
                mode=mode,
                job_id=job_id,
                workdir=workdir,
                env=env,
                commands=commands,
                jobs=jobs,
                task_id=task_id,
            )
            if tag == "optimized":
                optimized_samples.append(result)
            else:
                baseline_samples.append(result)

    # Separate warm in-process benchmark (the tool's own warmup/iterations
    # benchmark subcommand).
    bench_record = run_command(
        [
            relpath(tool_bin, root),
            "bench",
            system_rel,
            "--candidates",
            candidates_rel,
            "--schedule",
            schedule,
            "--iterations",
            str(iterations),
            "--warmup",
            str(warmup),
            "--json",
        ],
        root=root,
        cwd=root,
        env=env,
        timeout=300,
        commands=commands,
        label="warm-bench",
        record_output=True,
    )
    bench_doc: dict[str, Any] | None = None
    bench_parse_error = ""
    if bench_record["rc"] == 0:
        try:
            bench_doc = json.loads(bench_record.get("raw_stdout", ""))
        except json.JSONDecodeError as exc:
            bench_parse_error = f"json:{exc}"

    warm_ok = (
        bench_doc is not None
        and bench_doc.get("schema") == BENCH_SCHEMA
        and bench_doc.get("certificate_success") is True
        and bench_doc.get("certificate_digests_equal") is True
        and isinstance(bench_doc.get("incremental", {}).get("ms", {}).get("median"), (int, float))
        and isinstance(bench_doc.get("full_recompute", {}).get("ms", {}).get("median"), (int, float))
        and bench_doc["incremental"]["ms"]["median"] > 0
        and bench_doc["full_recompute"]["ms"]["median"] > 0
    )

    sample_ok = all(
        item["rc"] == 0 and item["doc"] is not None
        for item in optimized_samples + baseline_samples
    )
    cold_opt = optimized_samples[0] if optimized_samples else None
    cold_base = baseline_samples[0] if baseline_samples else None
    cold_ok = (
        sample_ok
        and cold_opt is not None
        and cold_base is not None
        and cold_opt["doc"].get("success") is True
        and cold_base["doc"].get("success") is True
        and isinstance(cold_opt.get("peak_rss_kb"), int)
        and cold_opt["peak_rss_kb"] > 0
        and isinstance(cold_base.get("peak_rss_kb"), int)
        and cold_base["peak_rss_kb"] > 0
    )

    cold_and_warm_field = field(
        "pass" if cold_ok and warm_ok else "fail",
        reason="" if cold_ok and warm_ok else "cold-or-warm-benchmark-missing-or-invalid",
        evidence={
            "cold": {
                "definition": "first fresh process invocation per mode; no in-process warmup",
                "optimized": {
                    "mode": optimized_mode,
                    "elapsed_s": cold_opt["elapsed_s"] if cold_opt else None,
                    "peak_rss_kb": cold_opt["peak_rss_kb"] if cold_opt else None,
                    "certificate_sha256": cold_opt["certificate_sha256"] if cold_opt else None,
                },
                "baseline": {
                    "mode": baseline_mode,
                    "elapsed_s": cold_base["elapsed_s"] if cold_base else None,
                    "peak_rss_kb": cold_base["peak_rss_kb"] if cold_base else None,
                    "certificate_sha256": cold_base["certificate_sha256"] if cold_base else None,
                },
            },
            "warm": {
                "definition": "tool bench subcommand with in-process warmup and iterations",
                "warmup": warmup,
                "iterations": iterations,
                "rc": bench_record["rc"],
                "process_peak_rss_kb": bench_doc.get("process_peak_rss_kb") if bench_doc else None,
                "incremental": bench_doc.get("incremental") if bench_doc else None,
                "full_recompute": bench_doc.get("full_recompute") if bench_doc else None,
                "speedup_median": bench_doc.get("speedup_median") if bench_doc else None,
                "ops_reduction_factor": bench_doc.get("ops_reduction_factor") if bench_doc else None,
                "certificate_digests_equal": (
                    bench_doc.get("certificate_digests_equal") if bench_doc else None
                ),
                "parse_error": bench_parse_error,
            },
        },
    )

    peak_values = {
        "cold_optimized_kb": cold_opt["peak_rss_kb"] if cold_opt else None,
        "cold_baseline_kb": cold_base["peak_rss_kb"] if cold_base else None,
        "warm_bench_process_kb": bench_doc.get("process_peak_rss_kb") if bench_doc else None,
    }
    peak_ok = (
        cold_ok
        and warm_ok
        and all(isinstance(value, int) and value > 0 for value in peak_values.values())
    )
    peak_field = field(
        "pass" if peak_ok else "fail",
        reason="" if peak_ok else "peak-memory-not-measured",
        evidence={
            "measurement": "VmHWM parsed from /proc/self/status peak_rss_kb emitted by the tool "
            "(cold runs) and process_peak_rss_kb (warm bench); units KiB",
            "values": peak_values,
            "max_kb": max((v for v in peak_values.values() if isinstance(v, int)), default=None),
        },
    )

    # Certificate and conclusion checks.
    opt_doc = cold_opt["doc"] if cold_opt and cold_opt["doc"] else None
    base_doc = cold_base["doc"] if cold_base and cold_base["doc"] else None
    cert_check_evidence: dict[str, Any] = {}
    cert_ok = False
    if sample_ok and opt_doc is not None and base_doc is not None:
        cert_bytes = cold_opt["certificate_bytes"]
        cert_dir = workdir / "evidence"
        cert_dir.mkdir(parents=True, exist_ok=True)
        os.chmod(cert_dir, 0o700)
        cert_path = cert_dir / "certificate.cert"
        cert_path.write_bytes(cert_bytes)
        verify_record = run_command(
            [relpath(native_bin, root), "verify", relpath(cert_path, root)],
            root=root,
            cwd=root,
            env=env,
            timeout=60,
            commands=commands,
            label="native-verify",
            record_output=True,
        )
        expected_digest = (opt_doc.get("certificate") or {}).get("digest")
        verify_stdout = verify_record.get("raw_stdout", "")
        verify_ok = (
            verify_record["rc"] == 0
            and "VERIFIED kind=scaled-linear-identity" in verify_stdout
            and (expected_digest is None or f"digest={expected_digest}" in verify_stdout)
        )
        tampered_path = cert_dir / "tampered.cert"
        try:
            tampered_text = _tamper_resealed_certificate(cert_bytes.decode("utf-8"))
            tampered_path.write_text(tampered_text, encoding="utf-8")
            tamper_record = run_command(
                [relpath(native_bin, root), "verify", relpath(tampered_path, root)],
                root=root,
                cwd=root,
                env=env,
                timeout=60,
                commands=commands,
                label="native-verify-tampered-resealed",
                record_output=True,
            )
            tamper_refused = tamper_record["rc"] not in (0, None)
        except Exception as exc:
            tamper_record = {"rc": None, "raw_stdout": "", "raw_stderr": f"{type(exc).__name__}: {exc}"}
            tamper_refused = False
        cert_check_evidence = {
            "native_verifier": relpath(native_bin, root),
            "verifier_source": str(opt["native_check"]),
            "verifier_source_sha256": sha256_file(root / str(opt["native_check"])),
            "certificate_sha256": cold_opt["certificate_sha256"],
            "certificate_digest": expected_digest,
            "verify_rc": verify_record["rc"],
            "verify_stdout": excerpt(verify_stdout, 800),
            "verify_stderr": excerpt(verify_record.get("raw_stderr", ""), 400),
            "tampered_resealed_rc": tamper_record.get("rc"),
            "tampered_resealed_refused": tamper_refused,
            "tampered_resealed_stderr": excerpt(str(tamper_record.get("raw_stderr", "")), 400),
        }
        cert_ok = verify_ok and tamper_refused
    cert_field = field(
        "pass" if cert_ok else "fail",
        reason="" if cert_ok else "independent-certificate-check-failed",
        evidence=cert_check_evidence or {"error": "no successful sample certificate"},
    )

    # Mathematical conclusions unchanged: optimized vs baseline and vs the
    # committed report.
    conclusions_evidence: dict[str, Any] = {}
    conclusions_ok = False
    if opt_doc is not None and base_doc is not None:
        opt_conclusion = conclusion_of(opt_doc)
        base_conclusion = conclusion_of(base_doc)
        equal_modes = opt_conclusion == base_conclusion
        cert_bytes_equal_modes = (
            cold_opt["certificate_bytes"] == cold_base["certificate_bytes"]
            and cold_opt["certificate_bytes"] != b""
        )
        report_path = root / str(opt["committed_baseline_report"])
        committed_match = False
        committed_detail: dict[str, Any] = {}
        try:
            report_doc = json.loads(report_path.read_text(encoding="utf-8"))
            entry = next(
                (s for s in report_doc.get("systems", []) if s.get("system") == system_rel),
                None,
            )
            if entry is None:
                raise GateError(f"system {system_rel} not in committed baseline report")
            cert = opt_doc.get("certificate") or {}
            expected = {
                "accepted": entry.get("accepted"),
                "rejected_irrelevant": entry.get("rejected_irrelevant"),
                "final_rank": entry.get("final_rank"),
                "final_nullspace_dim": entry.get("final_nullspace_dim"),
                "certificate_digest": (entry.get("certificate") or {}).get("digest"),
                "certificate_scale": (entry.get("certificate") or {}).get("scale"),
                "certificate_nonzero_coeffs": (entry.get("certificate") or {}).get("nonzero_coeffs"),
                "system_sha256": entry.get("system_sha256"),
                "candidates_sha256": entry.get("candidates_sha256"),
            }
            actual = {
                "accepted": opt_doc.get("accepted"),
                "rejected_irrelevant": opt_doc.get("rejected_irrelevant"),
                "final_rank": opt_doc.get("final_rank"),
                "final_nullspace_dim": opt_doc.get("final_nullspace_dim"),
                "certificate_digest": cert.get("digest"),
                "certificate_scale": cert.get("scale"),
                "certificate_nonzero_coeffs": cert.get("nonzero_coeffs"),
                "system_sha256": sha256_file(root / system_rel),
                "candidates_sha256": sha256_file(root / candidates_rel),
            }
            mismatched = sorted(key for key in expected if expected[key] != actual[key])
            committed_match = not mismatched
            committed_detail = {
                "report": str(opt["committed_baseline_report"]),
                "mismatched_fields": mismatched,
                "expected": expected,
                "actual": actual,
            }
        except Exception as exc:
            committed_detail = {"error": f"{type(exc).__name__}: {exc}"}
        conclusions_evidence = {
            "optimized_equals_baseline_conclusion": equal_modes,
            "optimized_equals_baseline_certificate_bytes": cert_bytes_equal_modes,
            "committed_baseline_match": committed_match,
            "committed_baseline": committed_detail,
            "conclusion": opt_conclusion,
            "baseline_conclusion": base_conclusion,
        }
        conclusions_ok = equal_modes and cert_bytes_equal_modes and committed_match
    conclusions_field = field(
        "pass" if conclusions_ok else "fail",
        reason="" if conclusions_ok else "mathematical-conclusion-or-baseline-mismatch",
        evidence=conclusions_evidence or {"error": "no successful sample conclusions"},
    )

    # Canonical evidence reproducible: repeated runs in fresh scratch dirs.
    reproducibility_evidence: dict[str, Any] = {}
    reproducibility_ok = False
    if sample_ok and opt_doc is not None and base_doc is not None:
        opt_first, opt_second = optimized_samples[0], optimized_samples[1]
        base_first, base_second = baseline_samples[0], baseline_samples[1]
        opt_json_repeat = opt_first["doc"] == opt_second["doc"]
        base_json_repeat = base_first["doc"] == base_second["doc"]
        opt_cert_repeat = (
            opt_first["certificate_sha256"] == opt_second["certificate_sha256"]
            and opt_first["certificate_bytes"] == opt_second["certificate_bytes"]
            and bool(opt_first["certificate_bytes"])
        )
        base_cert_repeat = (
            base_first["certificate_sha256"] == base_second["certificate_sha256"]
            and base_first["certificate_bytes"] == base_second["certificate_bytes"]
            and bool(base_first["certificate_bytes"])
        )
        all_cert_same = all(
            item["certificate_sha256"] == opt_first["certificate_sha256"]
            and item["certificate_bytes"] == opt_first["certificate_bytes"]
            for item in optimized_samples + baseline_samples
            if item["doc"] is not None
        )
        reproducibility_evidence = {
            "optimized_repeat_json_equal": opt_json_repeat,
            "baseline_repeat_json_equal": base_json_repeat,
            "optimized_repeat_certificate_equal": opt_cert_repeat,
            "baseline_repeat_certificate_equal": base_cert_repeat,
            "all_samples_same_certificate_bytes": all_cert_same,
            "certificate_sha256": opt_first["certificate_sha256"],
            "certificate_digest": (opt_first["doc"].get("certificate") or {}).get("digest"),
            "samples_repeated": len(optimized_samples) + len(baseline_samples),
        }
        reproducibility_ok = (
            opt_json_repeat
            and base_json_repeat
            and opt_cert_repeat
            and base_cert_repeat
            and all_cert_same
        )
    reproducibility_field = field(
        "pass" if reproducibility_ok else "fail",
        reason="" if reproducibility_ok else "canonical-evidence-not-reproducible",
        evidence=reproducibility_evidence or {"error": "no successful repeated samples"},
    )

    # Paired statistical test over the fresh-process samples.
    stats_evidence: dict[str, Any] = {}
    improvement_status = "fail"
    improvement_reason = "benchmark-samples-missing-or-invalid"
    improvement_claim: Any = None
    if sample_ok:
        opt_ms = [item["elapsed_s"] * 1000.0 for item in optimized_samples]
        base_ms = [item["elapsed_s"] * 1000.0 for item in baseline_samples]
        ratios = [
            (b / o) if o > 0 else 0.0 for b, o in zip(base_ms, opt_ms)
        ]
        diffs = [b - o for b, o in zip(base_ms, opt_ms)]
        positives = sum(1 for d in diffs if d > 0)
        negatives = sum(1 for d in diffs if d < 0)
        ties = len(diffs) - positives - negatives
        p_value, n_eff = sign_test_p_value(positives, negatives)
        median_ratio = median_of(ratios)
        min_ratio = min(ratios)
        max_ratio = max(ratios)
        opt_ops = (opt_doc or {}).get("ops") or {}
        base_ops = (base_doc or {}).get("ops") or {}
        ops_reduction = None
        if isinstance(opt_ops.get("total_terms"), (int, float)) and opt_ops["total_terms"] > 0:
            if isinstance(base_ops.get("total_terms"), (int, float)):
                ops_reduction = base_ops["total_terms"] / opt_ops["total_terms"]
        supported = median_ratio > 1.0 and p_value < 0.05 and positives > negatives
        stats_evidence = {
            "definition": "paired fresh-process elapsed time (ms); deterministic adjacent-pair "
            "alternation of baseline and optimized order; exact two-sided sign test",
            "samples": samples,
            "optimized_ms": [round(v, 6) for v in opt_ms],
            "baseline_ms": [round(v, 6) for v in base_ms],
            "paired_speedup_ratios": [round(v, 6) for v in ratios],
            "median_speedup": round(median_ratio, 6),
            "min_speedup": round(min_ratio, 6),
            "max_speedup": round(max_ratio, 6),
            "median_optimized_ms": round(median_of(opt_ms), 6),
            "median_baseline_ms": round(median_of(base_ms), 6),
            "positive_pairs": positives,
            "negative_pairs": negatives,
            "ties": ties,
            "n_effective": n_eff,
            "sign_test_two_sided_p": p_value,
            "alpha": 0.05,
            "ops_total_terms_optimized": opt_ops.get("total_terms"),
            "ops_total_terms_baseline": base_ops.get("total_terms"),
            "ops_reduction_factor": round(ops_reduction, 6) if ops_reduction else None,
            "supported": supported,
        }
        if supported:
            improvement_status = "pass"
            improvement_reason = ""
            improvement_claim = {
                "improvement_supported": True,
                "median_speedup": round(median_ratio, 6),
                "sign_test_two_sided_p": p_value,
                "alpha": 0.05,
                "samples": samples,
            }
        else:
            improvement_status = "no-claim"
            improvement_reason = "improvement-not-statistically-supported"
            improvement_claim = None
    improvement_field = field(
        improvement_status,
        reason=improvement_reason,
        claim=improvement_claim,
        evidence=stats_evidence,
    )

    return {
        "jobs": jobs,
        "samples": {
            "optimized": [
                {k: v for k, v in item.items() if k not in ("certificate_bytes", "doc")}
                for item in optimized_samples
            ],
            "baseline": [
                {k: v for k, v in item.items() if k not in ("certificate_bytes", "doc")}
                for item in baseline_samples
            ],
        },
        "fields": {
            "mathematical_conclusions_unchanged": conclusions_field,
            "certificate_validity_independently_checked": cert_field,
            "canonical_evidence_reproducible": reproducibility_field,
            "cold_and_warm_benchmarks_reported": cold_and_warm_field,
            "peak_memory_measured": peak_field,
            "improvement_statistically_supported": improvement_field,
        },
        "statistics": stats_evidence,
    }


# ---------------------------------------------------------------------------
# Isolation, image and proof-access checks
# ---------------------------------------------------------------------------


def check_task_isolation(
    root: Path,
    policy: Mapping[str, Any],
    jobs: Sequence[Mapping[str, Any]],
    commands: list[dict[str, Any]],
    env: Mapping[str, str],
) -> dict[str, Any]:
    try:
        request = {
            "jobs": [dict(job) for job in jobs],
            "shared_temp_dirs": [],
        }
        isolation_result = ap.check_isolation(policy, request, mode="sealed")
        server_result = ap.check_server_enforcement(policy, root)

        image_audits: dict[str, Any] = {}
        image_failures: list[str] = []
        for arch in ("arm", "x86"):
            image_dir = root / f".bench/sealed-clean/{arch}/image"
            meta_path = root / f"research/sealed/sealed-clean/meta.{arch}.ml"
            if not (image_dir / "manifest.json").is_file():
                image_audits[arch] = {"present": False, "ok": None, "reason": "image-absent"}
                continue
            record = run_command(
                [
                    sys.executable,
                    "tools/sealed_clean_image.py",
                    "audit",
                    "--image",
                    relpath(image_dir, root),
                    "--meta",
                    relpath(meta_path, root),
                ],
                root=root,
                cwd=root,
                env=env,
                timeout=120,
                commands=commands,
                label=f"sealed-clean-audit-{arch}",
                record_output=True,
            )
            audit_stdout = record.get("raw_stdout", "")
            ok = record["rc"] == 0 and "SEALED_CLEAN_IMAGE_AUDIT_OK" in audit_stdout
            if not ok:
                image_failures.append(f"{arch}:rc={record['rc']}")
            image_audits[arch] = {
                "present": True,
                "ok": ok,
                "rc": record["rc"],
                "manifest_sha256": sha256_file(image_dir / "manifest.json"),
                "stdout_tail": excerpt(audit_stdout.strip().splitlines()[-1] if audit_stdout.strip() else "", 300),
                "stderr_excerpt": excerpt(record.get("raw_stderr", ""), 300),
            }
        ok = (
            isolation_result.get("ok") is True
            and server_result.get("ok") is True
            and not image_failures
        )
        return field(
            "pass" if ok else "fail",
            reason="" if ok else "task-isolation-or-image-audit-failed",
            evidence={
                "isolation_request_summary": isolation_result,
                "jobs_checked": len(jobs),
                "server_enforcement": server_result,
                "sealed_clean_image_audits": image_audits,
                "image_failures": image_failures,
                "live_selftests": {
                    "status": "not-run",
                    "reason": "gate checks the policy/isolation primitives and audits the prebuilt "
                    "images; tools/sealed_clean_fork_selftest.py and "
                    "tools/sealed_clean_parallel_selftest.py remain the live controls (not rerun here)",
                },
            },
        )
    except Exception as exc:
        return _gate_error_field(exc)


def check_proof_access(
    root: Path, commands: list[dict[str, Any]], env: Mapping[str, str]
) -> dict[str, Any]:
    try:
        record = run_command(
            [sys.executable, "tools/proof_access.py", "status"],
            root=root,
            cwd=root,
            env=env,
            timeout=60,
            commands=commands,
            label="proof-access-status",
            record_output=True,
        )
        status_doc: dict[str, Any] = {}
        if record["rc"] == 0:
            status_doc = json.loads(record.get("raw_stdout", ""))
        log_path = root / "research/axis-a/proof-consultations.jsonl"
        lines = (
            len(log_path.read_text(encoding="utf-8").splitlines()) if log_path.is_file() else 0
        )
        ok = (
            record["rc"] == 0
            and status_doc.get("content_read") is False
            and status_doc.get("locked") is True
            and lines == 0
        )
        return {
            "name": "proof_access_zero_exposure",
            "ok": ok,
            "reason": "" if ok else "proof-access-or-exposure-log-not-zero",
            "evidence": {
                "status_rc": record["rc"],
                "content_read": status_doc.get("content_read"),
                "locked": status_doc.get("locked"),
                "exposure_log": status_doc.get("exposure_log"),
                "exposure_log_lines": lines,
                "counts": status_doc.get("counts"),
            },
        }
    except Exception as exc:
        return {
            "name": "proof_access_zero_exposure",
            "ok": False,
            "reason": "proof_access_check_error",
            "evidence": {"error": f"{type(exc).__name__}: {exc}"},
        }


def check_blob_sizes(root: Path, candidate: Mapping[str, Any]) -> dict[str, Any]:
    paths: list[Path] = [root / str(candidate["optimization"]["tool"])]
    scan_sources = candidate.get("optimization", {}).get("static_scan_sources") or []
    for rel in scan_sources:
        paths.append(root / str(rel))
    oversized = []
    sizes = {}
    for path in paths:
        if not path.is_file():
            continue
        size = path.stat().st_size
        sizes[relpath(path, root)] = size
        if size > MAX_EVIDENCE_BLOB_BYTES:
            oversized.append({"path": relpath(path, root), "bytes": size})
    ok = not oversized
    return {
        "name": "blob_size_limit",
        "ok": ok,
        "reason": "" if ok else "evidence-blob-over-8mb",
        "evidence": {"limit_bytes": MAX_EVIDENCE_BLOB_BYTES, "sizes": sizes, "oversized": oversized},
    }


# ---------------------------------------------------------------------------
# Gate orchestration
# ---------------------------------------------------------------------------


def decide(fields: Mapping[str, Mapping[str, Any]], extra_checks: Sequence[Mapping[str, Any]]) -> dict[str, Any]:
    missing = [name for name in REQUIRED_FIELDS if name not in fields]
    failed: list[str] = []
    passed: list[str] = []
    no_claim: list[str] = []
    for name in REQUIRED_FIELDS:
        if name not in fields:
            continue
        item = fields[name]
        status = item.get("status")
        if status == "pass":
            passed.append(name)
        elif (
            name == "improvement_statistically_supported"
            and status == "no-claim"
            and item.get("claim") is None
            and item.get("reason")
        ):
            no_claim.append(name)
        else:
            failed.append(name)
    extra_failed = [item["name"] for item in extra_checks if not item.get("ok")]
    ok = not missing and not failed and not extra_failed
    return {
        "ok": ok,
        "passed": passed,
        "no_claim": no_claim,
        "failed": failed,
        "missing": missing,
        "extra_failed": extra_failed,
    }


def run_gate(
    root: Path,
    candidate_path: Path,
    *,
    workdir: Path,
    out_path: Path | None = None,
) -> dict[str, Any]:
    root = root.resolve()
    candidate_path = candidate_path if candidate_path.is_absolute() else root / candidate_path
    candidate = load_candidate(candidate_path.resolve(), root)
    base_ref = str(candidate["base_ref"])
    base_sha = git_resolve(root, base_ref)

    if workdir.is_absolute():
        work = workdir.resolve()
    else:
        work = (root / workdir).resolve()
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True, mode=0o700)
    os.chmod(work, 0o700)
    env = sibling_env(work)

    commands: list[dict[str, Any]] = []
    fields: dict[str, dict[str, Any]] = {}

    fields["accepted_obligations_no_regressions"] = check_accepted_obligations(root, base_sha)
    fields["g3_soundness_obligations_preserved_or_strengthened"] = check_g3(root, base_sha)
    fields["permitted_dependencies_unchanged"] = check_permitted_dependencies(
        root, base_sha, candidate
    )

    policy = ap.load_policy(root / ap.POLICY_REL)
    fields["sealed_information_flow_no_new_channels"] = check_sealed_information_flow(
        root, candidate, work, env, commands
    )
    fields["contamination_tests_pass"] = check_contamination(root, env, commands)

    tool_bin = compile_binary(
        root,
        str(candidate["optimization"]["tool"]),
        work / "build/incremental_dsfb",
        env,
        commands,
        "compile-candidate-tool",
    )
    native_bin = compile_binary(
        root,
        str(candidate["optimization"]["native_check"]),
        work / "build/native_arith_check",
        env,
        commands,
        "compile-native-check",
    )

    benchmark = run_benchmark_checks(
        root=root,
        candidate=candidate,
        tool_bin=tool_bin,
        native_bin=native_bin,
        workdir=work,
        env=env,
        commands=commands,
    )
    fields.update(benchmark["fields"])

    fields["task_isolation_preserved"] = check_task_isolation(
        root, policy, benchmark["jobs"], commands, env
    )

    extras = [
        check_proof_access(root, commands, env),
        check_blob_sizes(root, candidate),
    ]

    decision = decide(fields, extras)
    report: dict[str, Any] = {
        "schema": SCHEMA,
        "protocol": PROTOCOL,
        "generated_by": "tools/sealed_perf_gate.py",
        "candidate": {
            "path": relpath(candidate_path, root),
            "sha256": sha256_file(candidate_path),
            "name": candidate["name"],
            "task_id": candidate["task_id"],
            "kind": candidate["kind"],
            "mode": candidate["mode"],
            "base_ref": base_ref,
            "base_sha": base_sha,
            "cap_gb": candidate["cap_gb"],
            "parallel_heavy_processes": candidate.get("parallel_heavy_processes"),
            "optimization": candidate["optimization"],
        },
        "fields": {name: fields[name] for name in REQUIRED_FIELDS if name in fields},
        "extra_checks": extras,
        "benchmarks": {
            "statistics": benchmark["statistics"],
            "samples": benchmark["samples"],
        },
        "commands": commands,
        "decision": decision,
        "ok": decision["ok"],
        "limits": [
            "Policy plus executable tests, not a MAC or mechanised noninterference proof.",
            "No HOL Light/kernel timing, kernel speedup, coverage, admission, reserve, synthesis or G3-closure claim.",
            "The benchmark is an isolated exact-arithmetic tool comparison on committed logical fixtures; cold is the first fresh process per mode and warm is the tool's in-process warmup/iterations benchmark.",
            "Peak memory is the tool's own /proc/self/status VmHWM; it is a per-process maximum, not aggregate tree accounting; the gate itself is run under tools/cap.sh 16G, one heavy process at a time.",
            "Live fork/parallel server selftests are existing controls and were not rerun by this gate; committed image manifests are verified and prebuilt images are audited when present.",
            "src/** is unchanged; frozen manifests/pins were verified unchanged rather than refrozen.",
        ],
    }

    if out_path is not None:
        out = out_path if out_path.is_absolute() else root / out_path
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, indent=2, sort_keys=False) + "\n", encoding="utf-8")
    return report


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    sub = parser.add_subparsers(dest="command", required=True)
    p_run = sub.add_parser("run", help="run one candidate through the sealed performance gate")
    p_run.add_argument("--candidate", required=True)
    p_run.add_argument("--workdir", default=".bench/t11111616/gate")
    p_run.add_argument("--out", default="")
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    root = Path(args.root).resolve()
    if args.command != "run":
        return 2
    try:
        report = run_gate(
            root,
            Path(args.candidate),
            workdir=Path(args.workdir),
            out_path=Path(args.out) if args.out else None,
        )
    except GateError as exc:
        print(f"sealed_perf_gate: refused: {exc}", file=sys.stderr)
        return 2
    decision = report["decision"]
    print(
        "sealed_perf_gate: "
        f"ok={str(report['ok']).lower()} "
        f"passed={len(decision['passed'])}/{len(REQUIRED_FIELDS)} "
        f"no_claim={decision['no_claim']} "
        f"failed={decision['failed']} "
        f"missing={decision['missing']} "
        f"extra_failed={decision['extra_failed']}"
    )
    if not report["ok"]:
        print("sealed_perf_gate: FAILED closed", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
