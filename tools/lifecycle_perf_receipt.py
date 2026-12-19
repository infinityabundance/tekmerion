#!/usr/bin/env python3
"""Full lifecycle instrumentation and automatic performance receipts
(T11.116.15 / XCII.739).

Extends the repository's profiling/measurement infrastructure without
weakening sealed mode or touching `src/**`:

* ``--capture`` compiles ``tools/lifecycle_perf_probe.rs`` (standalone; it
  includes committed tools read-only via ``#[path]``), runs the probe on the
  committed sparse-linear and incremental-DSFB fixtures under ``tools/cap.sh``,
  probes profiler-tool availability honestly (perf/flamegraph/DHAT/heaptrack/
  Cachegrind/Criterion/tracing), and writes a raw capture JSON;
* default/``--build`` derives a deterministic receipt
  (``research/axis-a/lifecycle-perf-receipt.{json,md}``) from committed inputs
  only: the reusable XCII.721 sealed-check profile plus the measured probe
  capture, with all ten lifecycle stages, stage-level wall/CPU/peak RSS/
  allocation metrics, matrix density, elimination fill-in, coefficient bit
  lengths, certificate sizes, explicit N/A/unmeasured labels, schema validation
  and provenance SHA-256 values;
* ``--check`` verifies the committed receipt is byte-identical to a fresh
  derivation; ``--validate PATH`` validates any receipt document against the
  schema/invariant checker (refusing missing/invalid data).

No timestamps are embedded in the derived receipt, so repeated builds are
byte-identical for a fixed committed input state.  No HOL Light/kernel timing,
coverage, reserve or soundness claim is made; the probe runs are isolated
standalone-tool runs on committed logical fixtures.

Usage:
    python3 tools/lifecycle_perf_receipt.py --capture \\
        --workdir .bench/t11111615/capture \\
        --out-capture research/receipts/xcii739-lifecycle-perf-capture.json
    python3 tools/lifecycle_perf_receipt.py            # write derived receipt
    python3 tools/lifecycle_perf_receipt.py --check    # verify freshness
    python3 tools/lifecycle_perf_receipt.py --validate research/axis-a/lifecycle-perf-receipt.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import resource
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parents[1]

SCHEMA = "tekmerion.lifecycle-perf-receipt/v1"
CAPTURE_SCHEMA = "tekmerion.lifecycle-perf-capture/v1"
PROBE_SCHEMA = "tekmerion.lifecycle-perf-probe/v1"
TASK = "T11.116.15"
RECEIPT = "XCII.739"

DEFAULT_JSON_REL = "research/axis-a/lifecycle-perf-receipt.json"
DEFAULT_MD_REL = "research/axis-a/lifecycle-perf-receipt.md"
DEFAULT_CAPTURE_REL = "research/receipts/xcii739-lifecycle-perf-capture.json"

PROFILE_JSON_REL = "research/receipts/xcii721-sealed-check-profile.json"
PROFILE_MD_REL = "research/receipts/xcii721-sealed-check-profiling.md"
MARGINAL_COST_REL = "research/axis-a/marginal-cost.json"
EXPOSURE_LOG_REL = "research/axis-a/proof-consultations.jsonl"
SCHEMA_REL = "research/axis-a/lifecycle-perf-receipt.schema.json"
TODO_REL = "TODO.md"
TODO_ARCHIVE_REL = "research/todo-archive/T11.116.md"

PROBE_SOURCE_REL = "tools/lifecycle_perf_probe.rs"
INCLUDED_SOURCES = [
    "tools/sparse_linear_cert.rs",
    "tools/incremental_dsfb.rs",
    "tools/native_arith_check.rs",
    "src/tools/arith_derive/exact_int.rs",
    "src/tools/arith_derive/linear_certificate.rs",
]

FIXTURE_SPARSE = "research/fixtures/sparse-linear/fold4.system"
FIXTURE_INC_SYSTEM = "research/fixtures/incremental-dsfb/fold4_missing_terminal.system"
FIXTURE_INC_CANDIDATES = "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates"

EXPECTED_CAPTURE_RUNS = (
    "fold4_sparse_linear_cert",
    "fold4_missing_terminal_incremental_dsfb",
)

STAGES = [
    "environment_init",
    "input_validation",
    "decode",
    "semantics_normalise",
    "relationships_construct_canonicalise",
    "certificate_eliminate_reconstruct",
    "obstruction_discovery_search",
    "proof_emit",
    "kernel_init_adjudicate",
    "evidence_serialise_replay",
]

STAGE_DEFINITIONS = {
    "environment_init": "Process/tool environment start, argument and measurement setup, helper/runtime initialization before input work.",
    "input_validation": "Raw input loading and canonical framing/schema checks before decoding forms.",
    "decode": "Canonical input grammar decode into forms/matrix/system structures.",
    "semantics_normalise": "Canonical semantic rebuild/normalisation (matrix construction, atom universe and columns).",
    "relationships_construct_canonicalise": "Relationship graph/block/candidate-row construction and canonical ordering.",
    "certificate_eliminate_reconstruct": "Exact elimination / certificate vector extraction and scaling.",
    "obstruction_discovery_search": "Obstruction-directed candidate search / relationship discovery.",
    "proof_emit": "Canonical certificate/proof artefact emission and digest.",
    "kernel_init_adjudicate": "Adjudication/independent exact verification of the emitted artefact (not a HOL kernel claim).",
    "evidence_serialise_replay": "Evidence/certificate serialisation, write/read replay and digest checks.",
}

REQUIRED_TOOLS = [
    "perf",
    "flamegraph",
    "dhat",
    "heaptrack",
    "valgrind_cachegrind",
    "criterion",
    "tracing",
]

STAGE_STATUS = {"measured", "partial", "not_applicable", "unmeasured"}
METRIC_STATUS = {"measured", "unmeasured", "not_applicable"}
STAGE_NUMERIC_FLOATS = ("wall_s", "cpu_user_s", "cpu_sys_s")
STAGE_NUMERIC_INTS = (
    "peak_rss_kb",
    "rss_kb",
    "allocations",
    "alloc_bytes",
    "deallocations",
)

HEX64 = re.compile(r"^[0-9a-f]{64}$")
CAP_SUMMARY_RE = re.compile(
    r"cap\.sh: group=(\d+) rc=(-?\d+) sampled_group_peak_rss_kb=(\d+) "
    r"max_process_vmhwm_kb=(\d+) elapsed_s=([0-9.]+)"
)


class LifecyclePerfError(RuntimeError):
    pass


# ---------------------------------------------------------------------------
# Deterministic helpers
# ---------------------------------------------------------------------------


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_text(text: str) -> str:
    return sha256_bytes(text.encode("utf-8"))


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def canonical_json(document: object) -> str:
    return json.dumps(document, indent=2, sort_keys=True) + "\n"


def read_text(root: Path, rel: str) -> str:
    path = root / rel
    if not path.is_file():
        raise LifecyclePerfError(f"missing required input: {rel}")
    return path.read_text(encoding="utf-8")


def read_json(root: Path, rel: str) -> dict:
    try:
        document = json.loads(read_text(root, rel))
    except json.JSONDecodeError as error:
        raise LifecyclePerfError(f"invalid JSON in {rel}: {error}")
    if not isinstance(document, dict):
        raise LifecyclePerfError(f"{rel}: expected a JSON object")
    return document


def is_number(value: object) -> bool:
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and math.isfinite(float(value))
    )


def is_int(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise LifecyclePerfError(message)


def disable_core_dumps() -> None:
    try:
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    except (ValueError, OSError):
        pass


def run_command(
    command: list[str], cwd: Path, timeout: int = 600
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        command,
        cwd=str(cwd),
        capture_output=True,
        text=True,
        timeout=timeout,
        preexec_fn=disable_core_dumps,
    )


def parse_cap_summaries(stderr: str) -> list[dict]:
    summaries = []
    for match in CAP_SUMMARY_RE.finditer(stderr or ""):
        summaries.append(
            {
                "group": int(match.group(1)),
                "rc": int(match.group(2)),
                "sampled_group_peak_rss_kb": int(match.group(3)),
                "max_process_vmhwm_kb": int(match.group(4)),
                "elapsed_s": float(match.group(5)),
            }
        )
    return summaries


def relpath_or_str(path: Path, root: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return str(path)


# ---------------------------------------------------------------------------
# Tool availability probing (honest absence recording)
# ---------------------------------------------------------------------------


def probe_tool_availability(root: Path, workdir: Path) -> list[dict]:
    cargo_toml = ""
    cargo_path = root / "Cargo.toml"
    if cargo_path.is_file():
        cargo_toml = cargo_path.read_text(encoding="utf-8", errors="replace")

    entries: list[dict] = []

    def which_entry(tool: str, binary: str, absent_detail: str) -> None:
        found = shutil.which(binary)
        entries.append(
            {
                "tool": tool,
                "available": bool(found),
                "probe": f"shutil.which({binary!r})",
                "detail": found if found else absent_detail,
            }
        )

    which_entry(
        "perf",
        "perf",
        "absent: perf binary not found on PATH; no hardware/PMU cache-miss counters available",
    )

    flamegraph = shutil.which("flamegraph.pl")
    if not flamegraph:
        for candidate in (
            "/usr/local/bin/flamegraph.pl",
            "/usr/bin/flamegraph.pl",
            "/opt/flamegraph/flamegraph.pl",
        ):
            if Path(candidate).is_file():
                flamegraph = candidate
                break
    entries.append(
        {
            "tool": "flamegraph",
            "available": bool(flamegraph),
            "probe": "shutil.which('flamegraph.pl') + common install paths",
            "detail": flamegraph
            if flamegraph
            else "absent: flamegraph.pl not found; no flamegraph artefact produced",
        }
    )

    dhat_bin = shutil.which("dhat")
    entries.append(
        {
            "tool": "dhat",
            "available": bool(dhat_bin) or ("dhat" in cargo_toml),
            "probe": "shutil.which('dhat') + Cargo.toml dependency scan",
            "detail": dhat_bin
            if dhat_bin
            else (
                "absent: no dhat binary on PATH and no dhat dependency in Cargo.toml"
                if "dhat" not in cargo_toml
                else "dhat referenced in Cargo.toml"
            ),
        }
    )

    which_entry(
        "heaptrack",
        "heaptrack",
        "absent: heaptrack binary not found on PATH; no heaptrack allocation profile available",
    )

    # Cachegrind: probe by actually attempting it on /bin/true (valgrind may be
    # present but fail on the host loader, as recorded in XCII.737).
    valgrind_bin = shutil.which("valgrind")
    cachegrind_entry = {
        "tool": "valgrind_cachegrind",
        "available": False,
        "probe": "valgrind --tool=cachegrind --cachegrind-out-file=/dev/null /bin/true (under tools/cap.sh)",
        "detail": "absent: valgrind binary not found on PATH",
    }
    if valgrind_bin:
        version = run_command([valgrind_bin, "--version"], root, timeout=30)
        version_text = (version.stdout or version.stderr).strip().splitlines()
        version_line = version_text[0] if version_text else "valgrind"
        cap = root / "tools/cap.sh"
        if cap.is_file():
            command = [
                str(cap),
                "--timeout",
                "60",
                "1G",
                "--",
                valgrind_bin,
                "--tool=cachegrind",
                "--cachegrind-out-file=/dev/null",
                "/bin/true",
            ]
        else:
            command = [
                valgrind_bin,
                "--tool=cachegrind",
                "--cachegrind-out-file=/dev/null",
                "/bin/true",
            ]
        try:
            attempt = run_command(command, root, timeout=90)
            summaries = parse_cap_summaries(attempt.stderr)
            effective_rc = (
                summaries[-1]["rc"] if summaries else attempt.returncode
            )
            stderr_lines = [
                line.strip()
                for line in (attempt.stderr or "").splitlines()
                if line.strip() and not line.startswith("cap.sh:")
            ]
            preferred = [
                line
                for line in stderr_lines
                if any(
                    token in line
                    for token in (
                        "Unrecognised instruction",
                        "Illegal instruction",
                        "SIGILL",
                        "failed",
                        "error",
                    )
                )
            ]
            chosen = preferred[0] if preferred else (stderr_lines[-1] if stderr_lines else "")
            excerpt = chosen[:200]
            cachegrind_entry = {
                "tool": "valgrind_cachegrind",
                "available": effective_rc == 0 and attempt.returncode == 0,
                "probe": "valgrind --tool=cachegrind --cachegrind-out-file=/dev/null /bin/true (under tools/cap.sh)",
                "detail": (
                    f"{version_line}: cachegrind probe succeeded"
                    if effective_rc == 0 and attempt.returncode == 0
                    else f"{version_line}: probe failed rc={effective_rc} ({excerpt or 'no stderr'}); no cache-miss metric claimed"
                ),
            }
        except (subprocess.TimeoutExpired, OSError) as error:
            cachegrind_entry["detail"] = f"{version_line}: probe error {error}; no cache-miss metric claimed"
    entries.append(cachegrind_entry)

    criterion_bin = shutil.which("criterion")
    entries.append(
        {
            "tool": "criterion",
            "available": bool(criterion_bin) or ("criterion" in cargo_toml),
            "probe": "shutil.which('criterion') + Cargo.toml dependency scan",
            "detail": criterion_bin
            if criterion_bin
            else (
                "absent: no criterion binary on PATH and no criterion dependency in Cargo.toml"
                if "criterion" not in cargo_toml
                else "criterion referenced in Cargo.toml"
            ),
        }
    )

    tracing_bin = shutil.which("tracing")
    entries.append(
        {
            "tool": "tracing",
            "available": bool(tracing_bin) or ("tracing" in cargo_toml),
            "probe": "shutil.which('tracing') + Cargo.toml dependency scan",
            "detail": tracing_bin
            if tracing_bin
            else (
                "absent: no tracing binary on PATH and no tracing dependency in Cargo.toml; probe uses std::time/Instant and /proc measurement"
                if "tracing" not in cargo_toml
                else "tracing referenced in Cargo.toml"
            ),
        }
    )

    # Supporting environment tools (recorded for completeness).
    rustc_bin = shutil.which("rustc")
    rustc_detail = "absent: rustc not found on PATH"
    if rustc_bin:
        completed = run_command([rustc_bin, "--version"], root, timeout=30)
        rustc_detail = (completed.stdout or completed.stderr).strip() or rustc_bin
    entries.append(
        {
            "tool": "rustc",
            "available": bool(rustc_bin),
            "probe": "rustc --version",
            "detail": rustc_detail,
        }
    )

    cap_path = root / "tools/cap.sh"
    entries.append(
        {
            "tool": "cap_sh",
            "available": cap_path.is_file(),
            "probe": "filesystem check tools/cap.sh",
            "detail": "tools/cap.sh present" if cap_path.is_file() else "absent: tools/cap.sh missing",
        }
    )

    return entries


# ---------------------------------------------------------------------------
# Capture mode
# ---------------------------------------------------------------------------


def capture_run(
    root: Path,
    workdir: Path,
    probe_rel: str,
    run_id: str,
    mode: str,
    positional: list[str],
    outputs: list[tuple[str, str, str]],
    inputs: list[str],
    description: str,
    tool_under_test: str,
) -> dict:
    cap = root / "tools/cap.sh"
    probe_path = relpath_or_str(workdir / "lifecycle_perf_probe", root)
    command = [
        relpath_or_str(cap, root) if cap.is_file() else "cap.sh",
        "--timeout",
        "120",
        "2G",
        "--",
        probe_path,
        mode,
        *positional,
    ]
    for _name, flag, out_rel in outputs:
        command.extend([flag, out_rel])
    completed = run_command(command, root, timeout=180)
    summaries = parse_cap_summaries(completed.stderr)
    cap_summary = summaries[-1] if summaries else None
    if completed.returncode != 0:
        raise LifecyclePerfError(
            f"probe run {run_id} failed rc={completed.returncode}: {completed.stderr[-500:]}"
        )
    if cap_summary is not None and cap_summary["rc"] != 0:
        raise LifecyclePerfError(
            f"probe run {run_id} cap child rc={cap_summary['rc']}: {completed.stderr[-500:]}"
        )
    try:
        probe_doc = json.loads(completed.stdout)
    except json.JSONDecodeError as error:
        raise LifecyclePerfError(f"probe run {run_id} produced invalid JSON: {error}")
    if probe_doc.get("schema") != PROBE_SCHEMA:
        raise LifecyclePerfError(
            f"probe run {run_id} schema mismatch: {probe_doc.get('schema')!r}"
        )
    if probe_doc.get("mode") != mode:
        raise LifecyclePerfError(
            f"probe run {run_id} mode mismatch: {probe_doc.get('mode')!r}"
        )
    output_records = []
    for name, _flag, out_rel in outputs:
        out_path = root / out_rel if not Path(out_rel).is_absolute() else Path(out_rel)
        if not out_path.is_file():
            raise LifecyclePerfError(f"probe run {run_id} missing output {out_rel}")
        output_records.append(
            {
                "name": name,
                "sha256": sha256_file(out_path),
                "bytes": out_path.stat().st_size,
            }
        )
    input_records = []
    for rel in inputs:
        path = root / rel
        if not path.is_file():
            raise LifecyclePerfError(f"missing fixture input {rel}")
        input_records.append(
            {
                "path": rel,
                "sha256": sha256_file(path),
                "bytes": path.stat().st_size,
            }
        )
    return {
        "id": run_id,
        "description": description,
        "tool_under_test": tool_under_test,
        "inputs": input_records,
        "argv": command,
        "command": " ".join(shlex.quote(part) for part in command),
        "rc": completed.returncode,
        "cap_summary": cap_summary,
        "probe": probe_doc,
        "outputs": output_records,
        "stderr": completed.stderr,
    }


def capture_main(root: Path, workdir: Path, out_capture: Path | None) -> int:
    workdir.mkdir(parents=True, exist_ok=True)
    rel_workdir = relpath_or_str(workdir, root)

    free_result = run_command(["free", "-g"], root, timeout=30)
    df_result = run_command(["df", "-h", str(root)], root, timeout=30)
    resource_preflight = {
        "free_g": free_result.stdout.strip(),
        "df_h": df_result.stdout.strip(),
    }

    tool_availability = probe_tool_availability(root, workdir)

    cap = root / "tools/cap.sh"
    if not cap.is_file():
        raise LifecyclePerfError("tools/cap.sh is required for capped capture")
    probe_output = f"{rel_workdir}/lifecycle_perf_probe"
    build_command = [
        relpath_or_str(cap, root),
        "--timeout",
        "300",
        "4G",
        "--",
        "rustc",
        "--edition",
        "2021",
        "-O",
        PROBE_SOURCE_REL,
        "-o",
        probe_output,
    ]
    build = run_command(build_command, root, timeout=360)
    build_summaries = parse_cap_summaries(build.stderr)
    build_summary = build_summaries[-1] if build_summaries else None
    if build.returncode != 0:
        raise LifecyclePerfError(
            f"probe compile failed rc={build.returncode}: {build.stderr[-1000:]}"
        )
    if build_summary is not None and build_summary["rc"] != 0:
        raise LifecyclePerfError(f"probe compile cap child rc={build_summary['rc']}")

    sparse_cert = f"{rel_workdir}/fold4.cert"
    sparse_run = capture_run(
        root,
        workdir,
        probe_output,
        "fold4_sparse_linear_cert",
        "sparse",
        [FIXTURE_SPARSE],
        [("certificate", "--cert-out", sparse_cert)],
        [FIXTURE_SPARSE],
        "sparse_linear_cert adaptive exact solve on committed fold4.system",
        "tools/sparse_linear_cert.rs",
    )

    inc_cert = f"{rel_workdir}/fold4_missing_terminal.cert"
    inc_evidence = f"{rel_workdir}/fold4_missing_terminal.evidence.json"
    incremental_run = capture_run(
        root,
        workdir,
        probe_output,
        "fold4_missing_terminal_incremental_dsfb",
        "incremental",
        [FIXTURE_INC_SYSTEM, FIXTURE_INC_CANDIDATES],
        [
            ("certificate", "--cert-out", inc_cert),
            ("evidence", "--evidence-out", inc_evidence),
        ],
        [FIXTURE_INC_SYSTEM, FIXTURE_INC_CANDIDATES],
        "incremental_dsfb obstruction-directed search and certificate extraction on committed fold4_missing_terminal fixture",
        "tools/incremental_dsfb.rs",
    )

    included_hashes = []
    for rel in INCLUDED_SOURCES:
        path = root / rel
        if not path.is_file():
            raise LifecyclePerfError(f"missing included source {rel}")
        included_hashes.append(
            {"path": rel, "sha256": sha256_file(path), "bytes": path.stat().st_size}
        )
    rustc_version = "unknown"
    for entry in tool_availability:
        if entry["tool"] == "rustc":
            rustc_version = entry["detail"]

    document = {
        "schema": CAPTURE_SCHEMA,
        "task": TASK,
        "receipt": RECEIPT,
        "tool": {
            "probe_source": PROBE_SOURCE_REL,
            "probe_source_sha256": sha256_file(root / PROBE_SOURCE_REL),
            "probe_source_bytes": (root / PROBE_SOURCE_REL).stat().st_size,
            "included_sources": included_hashes,
            "rustc_version": rustc_version,
        },
        "tool_availability": tool_availability,
        "resource_preflight": resource_preflight,
        "build": {
            "command": " ".join(shlex.quote(part) for part in build_command),
            "argv": build_command,
            "rc": build.returncode,
            "cap_summary": build_summary,
            "stderr": build.stderr,
        },
        "runs": [sparse_run, incremental_run],
    }

    capture_path = out_capture or (root / DEFAULT_CAPTURE_REL)
    capture_path.parent.mkdir(parents=True, exist_ok=True)
    capture_path.write_text(canonical_json(document), encoding="utf-8")
    print(
        f"lifecycle_perf_receipt: capture=ok path={relpath_or_str(capture_path, root)} "
        f"runs={len(document['runs'])} tools_absent="
        f"{sum(1 for e in tool_availability if e['tool'] in REQUIRED_TOOLS and not e['available'])}"
    )
    return 0


# ---------------------------------------------------------------------------
# Build mode: derive deterministic receipt from committed inputs
# ---------------------------------------------------------------------------


def provenance_entry(root: Path, rel: str, role: str) -> dict:
    path = root / rel
    if not path.is_file():
        raise LifecyclePerfError(f"missing provenance input: {rel}")
    return {
        "path": rel,
        "role": role,
        "sha256": sha256_file(path),
        "bytes": path.stat().st_size,
    }


def unmeasured_fields_for_stage(stage: dict) -> list[dict]:
    fields = []
    reasons = {
        "cpu_user_s": "not recorded per stage by the reused XCII.721 profile",
        "cpu_sys_s": "not recorded per stage by the reused XCII.721 profile",
        "peak_rss_kb": "not recorded per stage by the reused XCII.721 profile",
        "rss_kb": "not recorded per stage by the reused XCII.721 profile",
        "allocations": "not counted per stage by the reused XCII.721 profile",
        "alloc_bytes": "not counted per stage by the reused XCII.721 profile",
        "deallocations": "not counted per stage by the reused XCII.721 profile",
    }
    for field in STAGE_NUMERIC_FLOATS + STAGE_NUMERIC_INTS:
        if stage.get(field) is None:
            fields.append(
                {
                    "field": field,
                    "reason": reasons.get(
                        field, "not measured for this stage; no value is guessed"
                    ),
                }
            )
    return fields


def xcii721_stage(
    stage: str,
    components: list[str],
    buckets: dict,
    method: str,
    profile_rel: str,
) -> dict:
    missing = [name for name in components if name not in buckets]
    if missing:
        raise LifecyclePerfError(f"XCII.721 bucket(s) missing for {stage}: {missing}")
    values = [buckets[name] for name in components]
    if not all(is_number(v) and v >= 0 for v in values):
        raise LifecyclePerfError(f"XCII.721 bucket value not a non-negative number for {stage}")
    wall = round(sum(float(v) for v in values), 9)
    entry = {
        "stage": stage,
        "status": "partial",
        "wall_s": wall,
        "cpu_user_s": None,
        "cpu_sys_s": None,
        "peak_rss_kb": None,
        "rss_kb": None,
        "allocations": None,
        "alloc_bytes": None,
        "deallocations": None,
        "method": method,
        "sources": [f"{profile_rel}#buckets.{name}" for name in components],
        "unmeasured": [],
        "reason": None,
    }
    entry["unmeasured"] = unmeasured_fields_for_stage(entry)
    return entry


def not_applicable_stage(stage: str, reason: str) -> dict:
    return {
        "stage": stage,
        "status": "not_applicable",
        "wall_s": None,
        "cpu_user_s": None,
        "cpu_sys_s": None,
        "peak_rss_kb": None,
        "rss_kb": None,
        "allocations": None,
        "alloc_bytes": None,
        "deallocations": None,
        "method": "not applicable",
        "sources": [],
        "unmeasured": [],
        "reason": reason,
    }


def make_metric(
    metric: str,
    value,
    unit: str,
    status: str,
    source: str,
    method: str,
    reason: str | None = None,
) -> dict:
    return {
        "metric": metric,
        "value": value,
        "unit": unit,
        "status": status,
        "source": source,
        "method": method,
        "reason": reason,
    }


def build_xcii721_run(root: Path, profile: dict, profile_md: str) -> dict:
    buckets = profile.get("buckets")
    if not isinstance(buckets, dict) or not buckets:
        raise LifecyclePerfError("XCII.721 profile missing buckets")
    required_buckets = [
        "environment_startup_and_helper_loading",
        "shell_validation_before_build",
        "guard_invocation",
        "manifest_pre_kernel",
        "hol_define_from_elf",
        "hol_arm_mk_exec_rule_instruction_decode",
        "hol_validation_goal_setup_total",
        "hol_goal_intro_digitize",
        "compile_sealed_mli",
        "compile_sealed_ml",
        "link_sealed_exe",
        "hol_tactic_total",
        "kernel_final_residual_verdict_serialization",
        "evidence_transcript_echo_cat",
        "post_kernel_evidence_manifest_binding",
        "post_kernel_shell_before_adjudicator",
        "adjudicator_replay",
    ]
    missing = [name for name in required_buckets if name not in buckets]
    if missing:
        raise LifecyclePerfError(f"XCII.721 profile missing bucket(s): {missing}")

    stages: list[dict] = []
    stages.append(
        xcii721_stage(
            "environment_init",
            ["environment_startup_and_helper_loading"],
            buckets,
            "reused XCII.721 timed bucket environment_startup_and_helper_loading (environment/helper loading before proof work); sum of one measured bucket",
            PROFILE_JSON_REL,
        )
    )
    stages.append(
        xcii721_stage(
            "input_validation",
            ["shell_validation_before_build", "guard_invocation", "manifest_pre_kernel"],
            buckets,
            "reused XCII.721 shells validation/guard/manifest pre-kernel bucket sum (derived from measured buckets, rounded 9 decimals)",
            PROFILE_JSON_REL,
        )
    )
    stages.append(
        xcii721_stage(
            "decode",
            ["hol_define_from_elf", "hol_arm_mk_exec_rule_instruction_decode"],
            buckets,
            "reused XCII.721 ELF define + ARM instruction decode buckets (derived sum)",
            PROFILE_JSON_REL,
        )
    )
    stages.append(
        xcii721_stage(
            "semantics_normalise",
            ["hol_validation_goal_setup_total", "hol_goal_intro_digitize"],
            buckets,
            "reused XCII.721 HOL validation goal setup + digitize buckets (derived sum)",
            PROFILE_JSON_REL,
        )
    )
    stages.append(
        not_applicable_stage(
            "relationships_construct_canonicalise",
            "reused XCII.721 sealed-check proof profile does not construct/canonicalise a relationship system",
        )
    )
    stages.append(
        not_applicable_stage(
            "certificate_eliminate_reconstruct",
            "reused XCII.721 sealed-check proof profile is not a sparse linear certificate solve; no certificate elimination/reconstruction stage is present",
        )
    )
    stages.append(
        not_applicable_stage(
            "obstruction_discovery_search",
            "reused XCII.721 sealed-check proof profile performs no obstruction/candidate discovery search",
        )
    )
    stages.append(
        xcii721_stage(
            "proof_emit",
            [
                "compile_sealed_mli",
                "compile_sealed_ml",
                "link_sealed_exe",
                "hol_tactic_total",
            ],
            buckets,
            "reused XCII.721 sealed helper compile/link + timed tactic proof construction buckets (derived sum, rounded 9 decimals; hol_tactic_total includes its sub-buckets and this stage is not summed with them elsewhere)",
            PROFILE_JSON_REL,
        )
    )
    stages.append(
        xcii721_stage(
            "kernel_init_adjudicate",
            ["kernel_final_residual_verdict_serialization"],
            buckets,
            "reused XCII.721 kernel final residual verdict serialization bucket; full kernel proof checking is inside hol_tactic_total/environment spans; external adjudicator replay is counted under evidence_serialise_replay",
            PROFILE_JSON_REL,
        )
    )
    stages.append(
        xcii721_stage(
            "evidence_serialise_replay",
            [
                "evidence_transcript_echo_cat",
                "post_kernel_evidence_manifest_binding",
                "post_kernel_shell_before_adjudicator",
                "adjudicator_replay",
            ],
            buckets,
            "reused XCII.721 transcript echo, post-kernel manifest binding, post-kernel shell and adjudicator replay buckets (derived sum)",
            PROFILE_JSON_REL,
        )
    )

    gc = profile.get("gc_stats", {})
    cpu = profile.get("cpu_time_lines", {})
    caps = profile.get("cap_summaries", {})
    if not isinstance(gc, dict) or not isinstance(cpu, dict) or not isinstance(caps, dict):
        raise LifecyclePerfError("XCII.721 profile missing gc_stats/cpu_time_lines/cap_summaries")
    kernel_cap = caps.get("kernel")
    compile_cap = caps.get("compile_ml")
    if not isinstance(kernel_cap, dict) or not isinstance(compile_cap, dict):
        raise LifecyclePerfError("XCII.721 profile missing kernel/compile cap summaries")
    for key in ("max_process_vmhwm_kb", "elapsed_s"):
        if not is_number(kernel_cap.get(key)) or not is_number(compile_cap.get(key)):
            raise LifecyclePerfError(f"XCII.721 cap summary missing numeric {key}")
    for key in ("first_minor_words", "last_minor_words", "first_major_words", "last_major_words", "probes", "peak_heap_words", "peak_top_heap_words"):
        if not is_int(gc.get(key)):
            raise LifecyclePerfError(f"XCII.721 gc_stats missing integer {key}")
    for key in ("sum_user_s", "max_user_s", "simulation_sum_user_s", "simulation_max_user_s", "count", "simulation_count"):
        if not is_number(cpu.get(key)):
            raise LifecyclePerfError(f"XCII.721 cpu_time_lines missing numeric {key}")

    outer_match = CAP_SUMMARY_RE.search(profile_md)
    if not outer_match:
        raise LifecyclePerfError("XCII.721 receipt missing outer cap.sh summary line")
    outer_rc = int(outer_match.group(2))
    if outer_rc != 0:
        raise LifecyclePerfError(f"XCII.721 outer cap summary rc={outer_rc}, expected 0")
    outer_sampled = int(outer_match.group(3))
    outer_max = int(outer_match.group(4))
    outer_elapsed = float(outer_match.group(5))

    metrics = [
        make_metric(
            "kernel_peak_rss_kb",
            kernel_cap["max_process_vmhwm_kb"],
            "KiB",
            "measured",
            f"{PROFILE_JSON_REL}#cap_summaries.kernel.max_process_vmhwm_kb",
            "XCII.721 capped kernel process VmHWM",
        ),
        make_metric(
            "kernel_cap_elapsed_s",
            kernel_cap["elapsed_s"],
            "seconds",
            "measured",
            f"{PROFILE_JSON_REL}#cap_summaries.kernel.elapsed_s",
            "XCII.721 capped kernel process elapsed wall",
        ),
        make_metric(
            "compile_peak_rss_kb",
            compile_cap["max_process_vmhwm_kb"],
            "KiB",
            "measured",
            f"{PROFILE_JSON_REL}#cap_summaries.compile_ml.max_process_vmhwm_kb",
            "XCII.721 capped compile process VmHWM",
        ),
        make_metric(
            "outer_cap_elapsed_s",
            outer_elapsed,
            "seconds",
            "measured",
            f"{PROFILE_MD_REL}#outer-cap-summary",
            "XCII.721 outer capped wrapper elapsed wall from receipt verbatim",
        ),
        make_metric(
            "outer_peak_rss_kb_max_process_vmhwm",
            outer_max,
            "KiB",
            "measured",
            f"{PROFILE_MD_REL}#outer-cap-summary",
            "XCII.721 outer capped wrapper max_process_vmhwm_kb from receipt verbatim",
        ),
        make_metric(
            "outer_peak_rss_kb_sampled_group",
            outer_sampled,
            "KiB",
            "measured",
            f"{PROFILE_MD_REL}#outer-cap-summary",
            "XCII.721 outer capped wrapper sampled_group_peak_rss_kb from receipt verbatim",
        ),
        make_metric(
            "hol_gc_minor_words_delta",
            gc["last_minor_words"] - gc["first_minor_words"],
            "words",
            "measured",
            f"{PROFILE_JSON_REL}#gc_stats",
            "XCII.721 last_minor_words - first_minor_words",
        ),
        make_metric(
            "hol_gc_major_words_delta",
            gc["last_major_words"] - gc["first_major_words"],
            "words",
            "measured",
            f"{PROFILE_JSON_REL}#gc_stats",
            "XCII.721 last_major_words - first_major_words",
        ),
        make_metric(
            "hol_gc_probe_count",
            gc["probes"],
            "probes",
            "measured",
            f"{PROFILE_JSON_REL}#gc_stats.probes",
            "XCII.721 GC probe samples",
        ),
        make_metric(
            "hol_peak_heap_words",
            gc["peak_heap_words"],
            "words",
            "measured",
            f"{PROFILE_JSON_REL}#gc_stats.peak_heap_words",
            "XCII.721 peak heap words",
        ),
        make_metric(
            "hol_peak_top_heap_words",
            gc["peak_top_heap_words"],
            "words",
            "measured",
            f"{PROFILE_JSON_REL}#gc_stats.peak_top_heap_words",
            "XCII.721 peak top heap words",
        ),
        make_metric(
            "cpu_time_sum_user_s",
            cpu["sum_user_s"],
            "seconds",
            "measured",
            f"{PROFILE_JSON_REL}#cpu_time_lines.sum_user_s",
            "XCII.721 sum of timed tactic line user CPU",
        ),
        make_metric(
            "cpu_time_max_user_s",
            cpu["max_user_s"],
            "seconds",
            "measured",
            f"{PROFILE_JSON_REL}#cpu_time_lines.max_user_s",
            "XCII.721 max timed tactic line user CPU",
        ),
        make_metric(
            "cpu_time_simulation_sum_user_s",
            cpu["simulation_sum_user_s"],
            "seconds",
            "measured",
            f"{PROFILE_JSON_REL}#cpu_time_lines.simulation_sum_user_s",
            "XCII.721 sum of simulation line user CPU",
        ),
        make_metric(
            "cpu_time_line_count",
            cpu["count"],
            "lines",
            "measured",
            f"{PROFILE_JSON_REL}#cpu_time_lines.count",
            "XCII.721 timed tactic CPU line count",
        ),
        make_metric(
            "cache_misses",
            None,
            "events",
            "unmeasured",
            f"{PROFILE_JSON_REL}#not-instrumented",
            "XCII.721 profile has no cache-miss counter",
            "no cache-miss instrumentation in XCII.721; perf/cachegrind unavailable or failed on capture host",
        ),
    ]

    return {
        "id": "xcii721_sealed_check_profile_reuse",
        "kind": "reused_committed_profile",
        "description": "Reused committed XCII.721 sealed-check profile buckets and cap summaries; no new HOL/kernel run was executed for this receipt.",
        "tool": "tools/profile_sealed_check.py (XCII.721 committed profile reused read-only)",
        "inputs": [
            {
                "path": PROFILE_JSON_REL,
                "sha256": sha256_file(root / PROFILE_JSON_REL),
                "bytes": (root / PROFILE_JSON_REL).stat().st_size,
            },
            {
                "path": PROFILE_MD_REL,
                "sha256": sha256_file(root / PROFILE_MD_REL),
                "bytes": (root / PROFILE_MD_REL).stat().st_size,
            },
        ],
        "stages": stages,
        "metrics": metrics,
        "resource": {
            "status": "measured",
            "source": f"{PROFILE_MD_REL}#outer-cap-summary; {PROFILE_JSON_REL}#cap_summaries",
            "outer_cap_elapsed_s": outer_elapsed,
            "outer_peak_rss_kb_max_process_vmhwm": outer_max,
            "kernel_peak_rss_kb": kernel_cap["max_process_vmhwm_kb"],
            "compile_peak_rss_kb": compile_cap["max_process_vmhwm_kb"],
        },
        "notes": [
            "Stage wall components are non-additive spans across process boundaries; no total-speedup or budget claim is derived.",
            "Per-stage CPU/RSS/allocation fields are explicitly unmeasured for this reused profile; only wall bucket sums are derived.",
            "hol_gc_* word counts are an allocation proxy recorded by the XCII.721 GC probes, not per-stage allocator counts.",
        ],
    }


def convert_probe_stage(
    stage: dict,
    source_prefix: str,
    index: int,
) -> dict:
    if not isinstance(stage, dict):
        raise LifecyclePerfError(f"probe stage {index} is not an object")
    name = stage.get("stage")
    if name not in STAGES:
        raise LifecyclePerfError(f"probe stage {index} unknown stage {name!r}")
    status = stage.get("status")
    if status not in STAGE_STATUS:
        raise LifecyclePerfError(f"probe stage {name}: invalid status {status!r}")
    result = {
        "stage": name,
        "status": status,
        "wall_s": stage.get("wall_s"),
        "cpu_user_s": stage.get("cpu_user_s"),
        "cpu_sys_s": stage.get("cpu_sys_s"),
        "peak_rss_kb": stage.get("peak_rss_kb"),
        "rss_kb": stage.get("rss_kb"),
        "allocations": stage.get("allocations"),
        "alloc_bytes": stage.get("alloc_bytes"),
        "deallocations": stage.get("deallocations"),
        "method": stage.get("method"),
        "sources": [f"{source_prefix}.stages[{index}]"],
        "unmeasured": [],
        "reason": stage.get("reason"),
    }
    if status in ("partial", "unmeasured"):
        result["unmeasured"] = [
            {"field": field, "reason": stage.get("reason") or "not measured by probe"}
            for field in STAGE_NUMERIC_FLOATS + STAGE_NUMERIC_INTS
            if result.get(field) is None
        ]
    return result


def convert_probe_metric(
    metric: dict,
    source_prefix: str,
    index: int,
) -> dict:
    if not isinstance(metric, dict):
        raise LifecyclePerfError(f"probe metric {index} is not an object")
    status = metric.get("status")
    if status not in METRIC_STATUS:
        raise LifecyclePerfError(
            f"probe metric {metric.get('metric')!r}: invalid status {status!r}"
        )
    return {
        "metric": metric.get("metric"),
        "value": metric.get("value"),
        "unit": metric.get("unit"),
        "status": status,
        "source": f"{source_prefix}.metrics[{index}]",
        "method": metric.get("method"),
        "reason": metric.get("reason"),
    }


def build_probe_run(
    root: Path,
    capture_rel: str,
    run_index: int,
    run: dict,
) -> dict:
    if not isinstance(run, dict):
        raise LifecyclePerfError(f"capture run {run_index} is not an object")
    run_id = run.get("id")
    if not isinstance(run_id, str) or not run_id:
        raise LifecyclePerfError(f"capture run {run_index} missing id")
    if run.get("rc") != 0:
        raise LifecyclePerfError(f"capture run {run_id} has non-zero rc {run.get('rc')!r}")
    cap_summary = run.get("cap_summary")
    if isinstance(cap_summary, dict) and cap_summary.get("rc") not in (0, None):
        raise LifecyclePerfError(f"capture run {run_id} cap child rc={cap_summary.get('rc')}")
    probe = run.get("probe")
    if not isinstance(probe, dict):
        raise LifecyclePerfError(f"capture run {run_id} missing probe object")
    if probe.get("schema") != PROBE_SCHEMA:
        raise LifecyclePerfError(f"capture run {run_id} probe schema mismatch")
    probe_stages = probe.get("stages")
    if not isinstance(probe_stages, list):
        raise LifecyclePerfError(f"capture run {run_id} missing probe stages list")
    names = [item.get("stage") if isinstance(item, dict) else None for item in probe_stages]
    if names != STAGES:
        raise LifecyclePerfError(
            f"capture run {run_id} stages {names!r} do not match canonical lifecycle order"
        )
    source_prefix = f"{capture_rel}#runs[{run_index}].probe"
    stages = [
        convert_probe_stage(item, source_prefix, index)
        for index, item in enumerate(probe_stages)
    ]
    probe_metrics = probe.get("metrics")
    if not isinstance(probe_metrics, list) or not probe_metrics:
        raise LifecyclePerfError(f"capture run {run_id} missing probe metrics")
    metrics = [
        convert_probe_metric(item, source_prefix, index)
        for index, item in enumerate(probe_metrics)
    ]
    inputs = run.get("inputs")
    if not isinstance(inputs, list) or not inputs:
        raise LifecyclePerfError(f"capture run {run_id} missing inputs")
    verified_inputs = []
    for item in inputs:
        if not isinstance(item, dict) or not isinstance(item.get("path"), str):
            raise LifecyclePerfError(f"capture run {run_id} has malformed input record")
        path = root / item["path"]
        if not path.is_file():
            raise LifecyclePerfError(f"capture run {run_id} input missing: {item['path']}")
        digest = sha256_file(path)
        if digest != item.get("sha256"):
            raise LifecyclePerfError(
                f"capture run {run_id} input {item['path']} sha256 mismatch: "
                f"capture={item.get('sha256')} current={digest}"
            )
        if path.stat().st_size != item.get("bytes"):
            raise LifecyclePerfError(
                f"capture run {run_id} input {item['path']} byte size mismatch"
            )
        verified_inputs.append(
            {
                "path": item["path"],
                "sha256": digest,
                "bytes": path.stat().st_size,
            }
        )
    outputs = run.get("outputs")
    if outputs is not None and not isinstance(outputs, list):
        raise LifecyclePerfError(f"capture run {run_id} outputs is not a list")
    resource = probe.get("resource")
    if not isinstance(resource, dict):
        raise LifecyclePerfError(f"capture run {run_id} probe missing resource")
    for key in ("wall_s", "cpu_user_s", "cpu_sys_s"):
        require(
            is_number(resource.get(key)) and float(resource[key]) >= 0,
            f"capture run {run_id} probe resource missing/non-numeric {key}",
        )
    require(
        is_int(resource.get("peak_rss_kb")) and resource["peak_rss_kb"] >= 0,
        f"capture run {run_id} probe resource missing integer peak_rss_kb",
    )
    result = {
        "id": run_id,
        "kind": "measured_probe_run",
        "description": run.get("description")
        if isinstance(run.get("description"), str)
        else "measured standalone lifecycle probe run",
        "tool": (
            f"{PROBE_SOURCE_REL} + {run.get('tool_under_test')}"
            if isinstance(run.get("tool_under_test"), str)
            else PROBE_SOURCE_REL
        ),
        "command": run.get("command") if isinstance(run.get("command"), str) else None,
        "returncode": run.get("rc"),
        "inputs": verified_inputs,
        "outputs": outputs or [],
        "stages": stages,
        "metrics": metrics,
        "resource": {
            "status": "measured",
            "source": f"{capture_rel}#runs[{run_index}].probe.resource",
            "wall_s": resource.get("wall_s"),
            "cpu_user_s": resource.get("cpu_user_s"),
            "cpu_sys_s": resource.get("cpu_sys_s"),
            "peak_rss_kb": resource.get("peak_rss_kb"),
            "allocations": resource.get("allocations"),
            "alloc_bytes": resource.get("alloc_bytes"),
            "reallocations": resource.get("reallocations"),
            "cap_summary": cap_summary,
        },
        "notes": [
            "Stage wall time from Instant; CPU split from getrusage(RUSAGE_SELF); peak_rss_kb is process VmHWM at stage end (monotonic), rss_kb is current VmRSS.",
            "Allocation counts/bytes are counting-global-allocator deltas for the probe process including included tool modules.",
            "Cache misses are explicitly unmeasured; perf/cachegrind unavailable or failed on capture host.",
            "Isolated standalone-tool run on a committed logical fixture; not HOL Light/kernel timing and not a coverage/reserve/soundness claim.",
        ],
    }
    if result["command"] is None:
        raise LifecyclePerfError(f"capture run {run_id} missing command string")
    return result


def validate_capture(root: Path, capture: dict, capture_rel: str) -> None:
    if capture.get("schema") != CAPTURE_SCHEMA:
        raise LifecyclePerfError(
            f"capture schema mismatch: {capture.get('schema')!r} (expected {CAPTURE_SCHEMA})"
        )
    tool = capture.get("tool")
    if not isinstance(tool, dict):
        raise LifecyclePerfError("capture missing tool metadata")
    probe_source = tool.get("probe_source")
    if probe_source != PROBE_SOURCE_REL:
        raise LifecyclePerfError(f"capture probe_source mismatch: {probe_source!r}")
    probe_path = root / PROBE_SOURCE_REL
    if not probe_path.is_file():
        raise LifecyclePerfError(f"missing probe source {PROBE_SOURCE_REL}")
    if sha256_file(probe_path) != tool.get("probe_source_sha256"):
        raise LifecyclePerfError(
            "capture probe_source_sha256 does not match current tools/lifecycle_perf_probe.rs; recapture required"
        )
    included = tool.get("included_sources")
    if not isinstance(included, list) or not included:
        raise LifecyclePerfError("capture missing included_sources")
    included_paths = set()
    for item in included:
        if not isinstance(item, dict) or not isinstance(item.get("path"), str):
            raise LifecyclePerfError("capture included_sources entry malformed")
        path = root / item["path"]
        if not path.is_file():
            raise LifecyclePerfError(f"capture included source missing: {item['path']}")
        if sha256_file(path) != item.get("sha256"):
            raise LifecyclePerfError(
                f"capture included source {item['path']} sha256 mismatch; recapture required"
            )
        included_paths.add(item["path"])
    missing_sources = [rel for rel in INCLUDED_SOURCES if rel not in included_paths]
    if missing_sources:
        raise LifecyclePerfError(f"capture included_sources missing: {missing_sources}")
    build = capture.get("build")
    if not isinstance(build, dict) or build.get("rc") != 0:
        raise LifecyclePerfError("capture build metadata missing or non-zero rc")
    if isinstance(build.get("cap_summary"), dict) and build["cap_summary"].get("rc") != 0:
        raise LifecyclePerfError("capture build cap child rc is non-zero")
    runs = capture.get("runs")
    if not isinstance(runs, list):
        raise LifecyclePerfError("capture missing runs list")
    ids = tuple(run.get("id") if isinstance(run, dict) else None for run in runs)
    if ids != EXPECTED_CAPTURE_RUNS:
        raise LifecyclePerfError(
            f"capture runs {ids!r} do not match expected {EXPECTED_CAPTURE_RUNS!r}"
        )
    for run_index, run in enumerate(runs):
        if not isinstance(run, dict):
            raise LifecyclePerfError(f"capture run {run_index} is not an object")
        if run.get("rc") != 0:
            raise LifecyclePerfError(
                f"capture run {run.get('id')!r} has non-zero rc {run.get('rc')!r}"
            )
        caps = run.get("cap_summary")
        if isinstance(caps, dict) and caps.get("rc") not in (0, None):
            raise LifecyclePerfError(
                f"capture run {run.get('id')!r} cap child rc={caps.get('rc')!r}"
            )
        probe = run.get("probe")
        if not isinstance(probe, dict) or probe.get("schema") != PROBE_SCHEMA:
            raise LifecyclePerfError(
                f"capture run {run.get('id')!r} missing/mismatched probe schema"
            )
        stages = probe.get("stages")
        stage_names = (
            [item.get("stage") if isinstance(item, dict) else None for item in stages]
            if isinstance(stages, list)
            else None
        )
        if stage_names != STAGES:
            raise LifecyclePerfError(
                f"capture run {run.get('id')!r} probe stages do not match canonical order"
            )
        metrics = probe.get("metrics")
        if not isinstance(metrics, list) or not metrics:
            raise LifecyclePerfError(
                f"capture run {run.get('id')!r} probe metrics missing/empty"
            )
    availability = capture.get("tool_availability")
    if not isinstance(availability, list):
        raise LifecyclePerfError("capture missing tool_availability")
    validate_tool_availability(availability)
    if not isinstance(capture.get("resource_preflight"), dict):
        raise LifecyclePerfError("capture missing resource_preflight")


def validate_tool_availability(entries: list[dict]) -> None:
    require(isinstance(entries, list) and entries, "tool_availability must be a non-empty list")
    seen = set()
    for entry in entries:
        require(isinstance(entry, dict), "tool_availability entry must be an object")
        for key in ("tool", "available", "probe", "detail"):
            require(key in entry, f"tool_availability entry missing {key}")
        tool = entry["tool"]
        require(isinstance(tool, str) and tool, "tool_availability tool must be non-empty string")
        require(tool not in seen, f"duplicate tool_availability entry {tool}")
        seen.add(tool)
        require(isinstance(entry["available"], bool), f"tool {tool}: available must be bool")
        require(isinstance(entry["probe"], str) and entry["probe"], f"tool {tool}: empty probe")
        require(isinstance(entry["detail"], str) and entry["detail"], f"tool {tool}: empty detail")
    for required in REQUIRED_TOOLS:
        require(required in seen, f"tool_availability missing required tool {required}")


# ---------------------------------------------------------------------------
# Document validation (schema + semantic invariants; fail-closed)
# ---------------------------------------------------------------------------


def validate_stage(stage: object, where: str) -> None:
    require(isinstance(stage, dict), f"{where}: stage must be an object")
    required_keys = (
        "stage",
        "status",
        "wall_s",
        "cpu_user_s",
        "cpu_sys_s",
        "peak_rss_kb",
        "rss_kb",
        "allocations",
        "alloc_bytes",
        "deallocations",
        "method",
        "sources",
        "unmeasured",
        "reason",
    )
    for key in required_keys:
        require(key in stage, f"{where}: missing stage field {key}")
    name = stage["stage"]
    require(name in STAGES, f"{where}: unknown stage {name!r}")
    status = stage["status"]
    require(status in STAGE_STATUS, f"{where}: invalid stage status {status!r}")
    require(isinstance(stage["method"], str) and stage["method"], f"{where}: empty method")
    require(isinstance(stage["sources"], list), f"{where}: sources must be a list")
    for source in stage["sources"]:
        require(isinstance(source, str) and source, f"{where}: source must be non-empty string")
    require(isinstance(stage["unmeasured"], list), f"{where}: unmeasured must be a list")
    for entry in stage["unmeasured"]:
        require(isinstance(entry, dict), f"{where}: unmeasured entry must be object")
        require(
            isinstance(entry.get("field"), str) and entry["field"],
            f"{where}: unmeasured entry missing field",
        )
        require(
            isinstance(entry.get("reason"), str) and entry["reason"],
            f"{where}: unmeasured entry missing reason",
        )
    reason = stage["reason"]
    require(reason is None or (isinstance(reason, str) and reason), f"{where}: invalid reason")

    for field in STAGE_NUMERIC_FLOATS:
        value = stage[field]
        require(
            value is None or (is_number(value) and float(value) >= 0),
            f"{where}: {field} must be non-negative number or null",
        )
    for field in STAGE_NUMERIC_INTS:
        value = stage[field]
        require(
            value is None or (is_int(value) and value >= 0),
            f"{where}: {field} must be non-negative integer or null",
        )

    null_fields = [
        field
        for field in STAGE_NUMERIC_FLOATS + STAGE_NUMERIC_INTS
        if stage[field] is None
    ]
    if status in ("not_applicable", "unmeasured"):
        require(
            len(null_fields) == len(STAGE_NUMERIC_FLOATS) + len(STAGE_NUMERIC_INTS),
            f"{where}: {status} stage must have all numeric fields null",
        )
        require(
            isinstance(reason, str) and reason,
            f"{where}: {status} stage requires a non-empty reason",
        )
    elif status == "measured":
        require(not null_fields, f"{where}: measured stage has null fields {null_fields}")
        require(not stage["unmeasured"], f"{where}: measured stage must not carry unmeasured entries")
        require(reason is None, f"{where}: measured stage reason must be null")
        require(len(stage["sources"]) >= 1, f"{where}: measured stage requires a source")
    else:  # partial
        require(stage["wall_s"] is not None, f"{where}: partial stage requires measured wall_s")
        require(
            len(null_fields) >= 1,
            f"{where}: partial stage must have at least one null numeric field",
        )
        require(stage["unmeasured"], f"{where}: partial stage requires unmeasured entries")
        listed = {entry["field"] for entry in stage["unmeasured"]}
        for field in null_fields:
            require(
                field in listed,
                f"{where}: partial stage null field {field} is not listed in unmeasured",
            )
        require(len(stage["sources"]) >= 1, f"{where}: partial stage requires a source")


def validate_metric(metric: object, where: str) -> None:
    require(isinstance(metric, dict), f"{where}: metric must be an object")
    for key in ("metric", "value", "unit", "status", "source", "method", "reason"):
        require(key in metric, f"{where}: missing metric field {key}")
    require(
        isinstance(metric["metric"], str) and metric["metric"],
        f"{where}: metric name must be non-empty string",
    )
    require(isinstance(metric["unit"], str) and metric["unit"], f"{where}: empty unit")
    status = metric["status"]
    require(status in METRIC_STATUS, f"{where}: invalid metric status {status!r}")
    require(isinstance(metric["source"], str) and metric["source"], f"{where}: empty source")
    require(isinstance(metric["method"], str) and metric["method"], f"{where}: empty method")
    reason = metric["reason"]
    require(reason is None or (isinstance(reason, str) and reason), f"{where}: invalid reason")
    value = metric["value"]
    if status == "measured":
        require(value is not None, f"{where}: measured metric has null value")
        if isinstance(value, float):
            require(math.isfinite(value), f"{where}: measured float is not finite")
        require(
            isinstance(value, (int, float, bool, str)),
            f"{where}: measured metric value has unsupported type",
        )
        require(reason is None, f"{where}: measured metric must have null reason")
    else:
        require(value is None, f"{where}: {status} metric must have null value")
        require(
            isinstance(reason, str) and reason,
            f"{where}: {status} metric requires non-empty reason",
        )


def validate_document(document: object) -> None:
    require(isinstance(document, dict), "receipt document must be an object")
    required_top = (
        "schema",
        "task",
        "receipt",
        "generated_by",
        "lifecycle_stages",
        "stage_definitions",
        "tool_availability",
        "provenance",
        "runs",
        "required_metric_coverage",
        "integration",
        "limits",
        "honest_nulls",
    )
    for key in required_top:
        require(key in document, f"missing top-level field {key}")
    require(document["schema"] == SCHEMA, f"schema must be {SCHEMA}")
    require(document["task"] == TASK, f"task must be {TASK}")
    require(isinstance(document["receipt"], str) and document["receipt"], "receipt must be non-empty")
    require(document["generated_by"] == "tools/lifecycle_perf_receipt.py", "wrong generated_by")
    require(document["lifecycle_stages"] == STAGES, "lifecycle_stages must equal canonical stage list")
    definitions = document["stage_definitions"]
    require(isinstance(definitions, dict), "stage_definitions must be object")
    require(set(definitions) == set(STAGES), "stage_definitions keys must equal lifecycle stages")
    for stage in STAGES:
        require(
            isinstance(definitions[stage], str) and definitions[stage],
            f"stage definition empty for {stage}",
        )

    validate_tool_availability(document["tool_availability"])

    provenance = document["provenance"]
    require(isinstance(provenance, list) and provenance, "provenance must be non-empty list")
    seen_prov = set()
    for item in provenance:
        require(isinstance(item, dict), "provenance entry must be object")
        for key in ("path", "role", "sha256", "bytes"):
            require(key in item, f"provenance entry missing {key}")
        require(isinstance(item["path"], str) and item["path"], "provenance path empty")
        require(item["path"] not in seen_prov, f"duplicate provenance path {item['path']}")
        seen_prov.add(item["path"])
        require(isinstance(item["role"], str) and item["role"], "provenance role empty")
        require(
            isinstance(item["sha256"], str) and HEX64.match(item["sha256"]),
            f"provenance {item['path']} sha256 invalid",
        )
        require(
            is_int(item["bytes"]) and item["bytes"] >= 0,
            f"provenance {item['path']} bytes invalid",
        )

    runs = document["runs"]
    require(isinstance(runs, list) and runs, "runs must be non-empty list")
    seen_runs = set()
    for run_index, run in enumerate(runs):
        where = f"runs[{run_index}]"
        require(isinstance(run, dict), f"{where}: run must be object")
        for key in ("id", "kind", "description", "tool", "stages", "metrics", "resource", "notes"):
            require(key in run, f"{where}: missing run field {key}")
        run_id = run["id"]
        require(isinstance(run_id, str) and run_id, f"{where}: id empty")
        require(run_id not in seen_runs, f"duplicate run id {run_id}")
        seen_runs.add(run_id)
        require(
            run["kind"] in ("reused_committed_profile", "measured_probe_run"),
            f"{where}: invalid run kind {run['kind']!r}",
        )
        require(
            isinstance(run["description"], str) and run["description"],
            f"{where}: empty description",
        )
        require(isinstance(run["tool"], str) and run["tool"], f"{where}: empty tool")
        require(
            isinstance(run["notes"], list) and all(isinstance(n, str) and n for n in run["notes"]),
            f"{where}: notes must be list of non-empty strings",
        )
        stages = run["stages"]
        require(isinstance(stages, list), f"{where}: stages must be list")
        require(len(stages) == len(STAGES), f"{where}: stages must contain {len(STAGES)} entries")
        names = [item.get("stage") if isinstance(item, dict) else None for item in stages]
        require(names == STAGES, f"{where}: stages must be canonical lifecycle order")
        for stage_index, stage in enumerate(stages):
            validate_stage(stage, f"{where}.stages[{stage_index}]")
        metrics = run["metrics"]
        require(isinstance(metrics, list) and metrics, f"{where}: metrics must be non-empty list")
        seen_metrics = set()
        for metric_index, metric in enumerate(metrics):
            validate_metric(metric, f"{where}.metrics[{metric_index}]")
            metric_name = metric["metric"]
            require(
                metric_name not in seen_metrics,
                f"{where}: duplicate metric {metric_name}",
            )
            seen_metrics.add(metric_name)
        resource = run["resource"]
        require(isinstance(resource, dict), f"{where}: resource must be object")
        require(
            resource.get("status") in ("measured", "partial", "unmeasured"),
            f"{where}: invalid resource status",
        )
        require(
            isinstance(resource.get("source"), str) and resource["source"],
            f"{where}: resource source missing",
        )
        if "inputs" in run:
            require(isinstance(run["inputs"], list), f"{where}: inputs must be list")
            for inp in run["inputs"]:
                require(isinstance(inp, dict), f"{where}: input entry must be object")
                require(isinstance(inp.get("path"), str) and inp["path"], f"{where}: input path missing")
                require(
                    isinstance(inp.get("sha256"), str) and HEX64.match(inp["sha256"]),
                    f"{where}: input sha256 invalid",
                )
                require(is_int(inp.get("bytes")) and inp["bytes"] >= 0, f"{where}: input bytes invalid")

    coverage = document["required_metric_coverage"]
    require(isinstance(coverage, list) and len(coverage) >= 6, "metric coverage needs >= 6 entries")
    coverage_names = set()
    for entry in coverage:
        require(isinstance(entry, dict), "coverage entry must be object")
        for key in ("metric", "status", "where", "note"):
            require(key in entry, f"coverage entry missing {key}")
        require(entry["status"] in ("measured", "unmeasured", "not_applicable"), "bad coverage status")
        require(isinstance(entry["metric"], str) and entry["metric"], "coverage metric empty")
        require(entry["metric"] not in coverage_names, f"duplicate coverage metric {entry['metric']}")
        coverage_names.add(entry["metric"])
        require(isinstance(entry["where"], list), "coverage where must be list")
        require(isinstance(entry["note"], str) and entry["note"], "coverage note empty")
    for required_metric in (
        "allocation_counts",
        "cache_misses",
        "coefficient_bit_lengths",
        "matrix_density",
        "elimination_fill_in",
        "certificate_sizes",
    ):
        require(required_metric in coverage_names, f"coverage missing {required_metric}")

    integration = document["integration"]
    require(isinstance(integration, dict), "integration must be object")
    mc = integration.get("marginal_cost")
    require(isinstance(mc, dict), "integration.marginal_cost must be object")
    require(isinstance(mc.get("path"), str) and mc["path"], "integration marginal_cost path missing")
    require(isinstance(mc.get("schema"), str) and mc["schema"], "integration marginal_cost schema missing")
    require(
        isinstance(mc.get("sha256"), str) and HEX64.match(mc["sha256"]),
        "integration marginal_cost sha256 invalid",
    )
    exposure = integration.get("proof_exposure_log")
    require(isinstance(exposure, dict), "integration.proof_exposure_log must be object")
    require(
        isinstance(exposure.get("path"), str) and exposure["path"],
        "integration proof exposure path missing",
    )
    require(
        is_int(exposure.get("lines")) and exposure["lines"] >= 0,
        "integration proof exposure lines invalid",
    )
    sealed = integration.get("sealed_mode")
    require(isinstance(sealed, dict), "integration.sealed_mode must be object")
    require(isinstance(sealed.get("standalone_tools_only"), bool), "sealed_mode standalone_tools_only must be bool")
    require(
        isinstance(sealed.get("note"), str) and sealed["note"],
        "sealed_mode note missing",
    )

    for key in ("limits", "honest_nulls"):
        items = document[key]
        require(
            isinstance(items, list) and items and all(isinstance(x, str) and x for x in items),
            f"{key} must be a non-empty list of non-empty strings",
        )


# ---------------------------------------------------------------------------
# Build document
# ---------------------------------------------------------------------------


def build_document(root: Path) -> tuple[dict, str]:
    input_roles = [
        (TODO_REL, "task-queue"),
        (TODO_ARCHIVE_REL, "task-queue-archive"),
        (PROFILE_JSON_REL, "reused-profile-json"),
        (PROFILE_MD_REL, "reused-profile-receipt"),
        (marginal_cost_rel := MARGINAL_COST_REL, "marginal-cost-report"),
        (EXPOSURE_LOG_REL, "proof-exposure-log"),
        (SCHEMA_REL, "receipt-schema"),
    ]
    texts: dict[str, str] = {}
    provenance_by_path: dict[str, dict] = {}

    def add_provenance(rel: str, role: str) -> None:
        if rel in provenance_by_path:
            return
        provenance_by_path[rel] = provenance_entry(root, rel, role)

    for rel, role in input_roles:
        texts[rel] = read_text(root, rel)
        add_provenance(rel, role)

    todo_text = texts[TODO_REL] + "\n" + texts[TODO_ARCHIVE_REL]
    if TASK not in todo_text:
        raise LifecyclePerfError(f"{TASK} not found in TODO.md or archive")
    if "initial/stretch" not in todo_text:
        raise LifecyclePerfError("TODO.md/archive performance ambitions targets not found")

    schema_doc = json.loads(texts[SCHEMA_REL])
    try:
        schema_stages = [
            item["const"]
            for item in schema_doc["properties"]["lifecycle_stages"]["prefixItems"]
        ]
    except (KeyError, TypeError):
        raise LifecyclePerfError("receipt schema missing lifecycle_stages prefixItems")
    if schema_stages != STAGES:
        raise LifecyclePerfError(
            "receipt schema lifecycle_stages do not match tool STAGES constants"
        )

    capture_rel = DEFAULT_CAPTURE_REL
    capture = read_json(root, capture_rel)
    add_provenance(capture_rel, "probe-capture")
    validate_capture(root, capture, capture_rel)

    profile = json.loads(texts[PROFILE_JSON_REL])
    profile_md = texts[PROFILE_MD_REL]
    marginal_cost = json.loads(texts[MARGINAL_COST_REL])
    if marginal_cost.get("schema") != "tekmerion.marginal-cost/1":
        raise LifecyclePerfError(
            f"marginal-cost schema mismatch: {marginal_cost.get('schema')!r}"
        )

    exposure_text = texts[EXPOSURE_LOG_REL]
    exposure_lines = len([line for line in exposure_text.splitlines() if line.strip()])
    if exposure_lines != 0:
        raise LifecyclePerfError(
            f"proof exposure log must remain 0 lines, found {exposure_lines}"
        )

    run_xcii721 = build_xcii721_run(root, profile, profile_md)

    for index, run in enumerate(capture["runs"]):
        for inp in run.get("inputs", []):
            add_provenance(inp["path"], "probe-input-fixture")
    for included in capture["tool"]["included_sources"]:
        add_provenance(included["path"], "instrumentation-source")
    add_provenance(PROBE_SOURCE_REL, "instrumentation-source")

    runs = [
        run_xcii721,
        build_probe_run(root, capture_rel, 0, capture["runs"][0]),
        build_probe_run(root, capture_rel, 1, capture["runs"][1]),
    ]

    coverage = [
        {
            "metric": "allocation_counts",
            "status": "measured",
            "where": [
                "fold4_sparse_linear_cert stages[].allocations/alloc_bytes/deallocations",
                "fold4_missing_terminal_incremental_dsfb stages[].allocations/alloc_bytes/deallocations",
                "xcii721_sealed_check_profile_reuse metrics hol_gc_minor_words_delta/hol_gc_major_words_delta",
            ],
            "note": "counting-global-allocator deltas for the probe process in both measured runs; XCII.721 GC word deltas are a committed allocation proxy, not per-stage allocator counts",
        },
        {
            "metric": "cache_misses",
            "status": "unmeasured",
            "where": [],
            "note": "perf/heaptrack/DHAT/flamegraph absent on the capture host and valgrind Cachegrind fails on the host loader; the per-run cache_misses metric is explicitly unmeasured and no cache-miss value is claimed",
        },
        {
            "metric": "coefficient_bit_lengths",
            "status": "measured",
            "where": [
                "fold4_sparse_linear_cert metrics input_coefficient_bit_length_max, certificate_coefficient_bit_length_max/min, certificate_scale_bit_length",
                "fold4_missing_terminal_incremental_dsfb metrics input_coefficient_bit_length_max, certificate_coefficient_bit_length_max/min, certificate_scale_bit_length",
            ],
            "note": "exact bit lengths computed from canonical decimal ExactInt strings (no logarithm approximation)",
        },
        {
            "metric": "matrix_density",
            "status": "measured",
            "where": [
                "fold4_sparse_linear_cert metrics matrix_rows, matrix_cols, matrix_nnz, matrix_density",
            ],
            "note": "exact integer matrix_nnz / (matrix_rows * matrix_cols) from canonical MatrixSystem",
        },
        {
            "metric": "elimination_fill_in",
            "status": "measured",
            "where": [
                "fold4_sparse_linear_cert metrics solver, eliminations, fill_ins, fill_in_per_initial_nnz, pivots, primes_used, reconstruction_attempts",
            ],
            "note": "SolveStats from sparse_linear_cert solve_system(Algorithm::Auto); zero fill-in on the committed fold4 fixture is the actual measured value",
        },
        {
            "metric": "certificate_sizes",
            "status": "measured",
            "where": [
                "fold4_sparse_linear_cert metrics certificate_bytes, certificate_payload_bytes, certificate_digest, certificate_sha256",
                "fold4_missing_terminal_incremental_dsfb metrics certificate_bytes, certificate_payload_bytes, certificate_digest, certificate_sha256, evidence_json_bytes, evidence_json_sha256",
            ],
            "note": "emitted canonical certificate/evidence byte lengths and SHA-256 digests, with independent verifier replay",
        },
    ]

    integration = {
        "marginal_cost": {
            "path": MARGINAL_COST_REL,
            "schema": marginal_cost["schema"],
            "sha256": sha256_text(texts[MARGINAL_COST_REL]),
        },
        "proof_exposure_log": {
            "path": EXPOSURE_LOG_REL,
            "lines": exposure_lines,
        },
        "sealed_mode": {
            "standalone_tools_only": True,
            "note": "Instrumentation lives under tools/ and research/; it does not load sealed images, read human proof files, weaken sealed mode, or modify src/** or frozen artifacts.",
        },
    }

    document = {
        "schema": SCHEMA,
        "task": TASK,
        "receipt": RECEIPT,
        "generated_by": "tools/lifecycle_perf_receipt.py",
        "lifecycle_stages": STAGES,
        "stage_definitions": STAGE_DEFINITIONS,
        "tool_availability": capture["tool_availability"],
        "provenance": [provenance_by_path[path] for path in sorted(provenance_by_path)],
        "runs": runs,
        "required_metric_coverage": coverage,
        "integration": integration,
        "limits": [
            "The XCII.721 run reuses committed measurements only; no new HOL Light/kernel run was executed for this receipt and no HOL/kernel speedup is claimed.",
            "The two probe runs are isolated standalone-tool runs on committed logical fixtures (sub-millisecond to millisecond); they are not kernel, coverage, reserve or end-to-end performance claims.",
            "Stage wall times use Instant from probe main entry; CPU user/sys come from getrusage(RUSAGE_SELF) (process CPU from exec, which can include loader work before the first marker and may quantize to zero on sub-tick stages). Wall values are not summed into a cross-stage total or speedup claim.",
            "Peak RSS is per-process VmHWM at stage end (monotonic within the probe process); cap.sh group sampling can report 0 for sub-500ms processes, so probe VmHWM is used for measured-run peak RSS.",
            "Allocation counts/bytes are process-local counting-global-allocator deltas including included tool modules, not OS page-fault counts or allocator-internal metadata.",
            "Cache-miss counters are unmeasured: perf/flamegraph/DHAT/heaptrack are absent and valgrind Cachegrind fails on the host loader (SIGILL); no cache-miss value is claimed.",
            "XCII.721 stage wall components are non-additive spans across process boundaries; component provenance is recorded per stage and no additive total is asserted.",
            "No file under src/** was modified by the instrumentation; the probe reads committed exact_int.rs/linear_certificate.rs via #[path] only. No human proof file was read; proof exposure log remains 0 lines.",
        ],
        "honest_nulls": [
            "cache_misses: null with status=unmeasured for both probe runs and the reused XCII.721 profile (tools absent or failing on the capture host).",
            "XCII.721 per-stage cpu_user_s, cpu_sys_s, peak_rss_kb, rss_kb, allocations, alloc_bytes and deallocations are null with explicit unmeasured entries; only wall bucket sums are derived.",
            "probe run process cap.sh sampled_group_peak_rss_kb/max_process_vmhwm_kb may be 0 for sub-500ms runs (observed 0 in the committed capture); the probe's own VmHWM is recorded instead and the cap summary is retained verbatim.",
            "No external code or profiler was imported; no flamegraph/DHAT/heaptrack/Criterion/tracing artefact is claimed.",
        ],
    }

    validate_document(document)
    markdown = render_markdown(document)
    return document, markdown


# ---------------------------------------------------------------------------
# Markdown rendering (deterministic)
# ---------------------------------------------------------------------------


def fmt_stage_value(value, status: str) -> str:
    if value is None:
        return "N/A" if status == "not_applicable" else "unmeasured"
    if isinstance(value, float):
        return f"{value:.9g}"
    return str(value)


def fmt_metric_value(metric: dict) -> str:
    value = metric["value"]
    if value is None:
        return "N/A" if metric["status"] == "not_applicable" else "unmeasured"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, float):
        return f"{value:.9g}"
    return str(value)


def render_markdown(document: dict) -> str:
    lines: list[str] = []
    add = lines.append
    add("# Lifecycle performance receipt")
    add("")
    add(
        f"Task `{document['task']}` / receipt `{document['receipt']}`. Generated deterministically by "
        f"`{document['generated_by']}` from committed repository files only; no timestamps and no "
        "hand-entered measurement values."
    )
    add("")
    add(
        "Combines the reusable XCII.721 sealed-check profile with two measured standalone-tool "
        "lifecycle probe runs on committed fixtures. All ten lifecycle stages are emitted per run "
        "with explicit `measured`, `partial`, `not_applicable` or `unmeasured` status; missing values "
        "are `N/A` (not applicable) or `unmeasured`, never guessed. No HOL/kernel, coverage, reserve or "
        "soundness claim is made."
    )
    add("")
    add("## Lifecycle stages")
    add("")
    for stage in document["lifecycle_stages"]:
        add(f"- `{stage}` — {document['stage_definitions'][stage]}")
    add("")
    add("## Tool availability (honestly probed at capture time)")
    add("")
    add("| tool | available | probe | detail |")
    add("|---|---|---|---|")
    for entry in document["tool_availability"]:
        add(
            f"| `{entry['tool']}` | {'yes' if entry['available'] else 'no'} | "
            f"{entry['probe'].replace('|', '/')} | {entry['detail'].replace('|', '/')} |"
        )
    add("")
    add("## Provenance")
    add("")
    add("| path | role | bytes | sha256 |")
    add("|---|---|---:|---|")
    for item in document["provenance"]:
        add(f"| `{item['path']}` | {item['role']} | {item['bytes']} | `{item['sha256']}` |")
    add("")
    for run in document["runs"]:
        add(f"## Run `{run['id']}`")
        add("")
        add(f"- kind: `{run['kind']}`")
        add(f"- tool: {run['tool']}")
        add(f"- description: {run['description']}")
        if run.get("command"):
            add(f"- command: `{run['command']}`")
        if "returncode" in run:
            add(f"- returncode: `{run['returncode']}`")
        if run.get("inputs"):
            add("")
            add("| input | bytes | sha256 |")
            add("|---|---:|---|")
            for inp in run["inputs"]:
                add(f"| `{inp['path']}` | {inp['bytes']} | `{inp['sha256']}` |")
        resource = run["resource"]
        add("")
        add(
            f"Resource (`{resource['status']}`): source `{resource['source']}`"
            + (
                f"; wall_s={resource['wall_s']}, cpu_user_s={resource['cpu_user_s']}, "
                f"cpu_sys_s={resource['cpu_sys_s']}, peak_rss_kb={resource['peak_rss_kb']}"
                if "wall_s" in resource
                else ""
            )
        )
        add("")
        add("| stage | status | wall_s | cpu_user_s | cpu_sys_s | peak_rss_kb | rss_kb | allocations | alloc_bytes | method / reason |")
        add("|---|---|---:|---:|---:|---:|---:|---:|---:|---|")
        for stage in run["stages"]:
            method_or_reason = stage["method"]
            if stage.get("reason"):
                method_or_reason = f"{method_or_reason}; reason: {stage['reason']}"
            add(
                f"| `{stage['stage']}` | {stage['status']} | "
                f"{fmt_stage_value(stage['wall_s'], stage['status'])} | "
                f"{fmt_stage_value(stage['cpu_user_s'], stage['status'])} | "
                f"{fmt_stage_value(stage['cpu_sys_s'], stage['status'])} | "
                f"{fmt_stage_value(stage['peak_rss_kb'], stage['status'])} | "
                f"{fmt_stage_value(stage['rss_kb'], stage['status'])} | "
                f"{fmt_stage_value(stage['allocations'], stage['status'])} | "
                f"{fmt_stage_value(stage['alloc_bytes'], stage['status'])} | "
                f"{method_or_reason.replace('|', '/')} |"
            )
        add("")
        add("| metric | value | unit | status | method / reason |")
        add("|---|---:|---|---|---|")
        for metric in run["metrics"]:
            detail = metric["method"]
            if metric.get("reason"):
                detail = f"{detail}; reason: {metric['reason']}"
            add(
                f"| `{metric['metric']}` | {fmt_metric_value(metric)} | {metric['unit']} | "
                f"{metric['status']} | {detail.replace('|', '/')} |"
            )
        add("")
        for note in run["notes"]:
            add(f"- note: {note}")
        add("")
    add("## Required metric coverage")
    add("")
    add("| requested metric | status | where | note |")
    add("|---|---|---|---|")
    for entry in document["required_metric_coverage"]:
        where = "<br>".join(f"`{item}`" for item in entry["where"]) if entry["where"] else "—"
        add(
            f"| `{entry['metric']}` | {entry['status']} | {where} | "
            f"{entry['note'].replace('|', '/')} |"
        )
    add("")
    add("## Integration")
    add("")
    mc = document["integration"]["marginal_cost"]
    add(
        f"- marginal-cost report: `{mc['path']}` (schema `{mc['schema']}`, sha256 `{mc['sha256']}`); "
        "this receipt carries a parseable session footer for `tools/marginal_cost.py` and is refreshed alongside it."
    )
    exposure = document["integration"]["proof_exposure_log"]
    add(
        f"- proof exposure log: `{exposure['path']}` ({exposure['lines']} lines); no human proof access."
    )
    sealed = document["integration"]["sealed_mode"]
    add(f"- sealed mode: standalone_tools_only={str(sealed['standalone_tools_only']).lower()}; {sealed['note']}")
    add("")
    add("## Limits and honest nulls")
    add("")
    for limit in document["limits"]:
        add(f"- {limit}")
    for null in document["honest_nulls"]:
        add(f"- null: {null}")
    add("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Full lifecycle instrumentation and automatic performance receipts (T11.116.15)."
    )
    parser.add_argument("--root", default=str(ROOT_DEFAULT), help="repository root")
    parser.add_argument("--out-json", default=None)
    parser.add_argument("--out-md", default=None)
    parser.add_argument("--capture", action="store_true", help="run the real probe capture")
    parser.add_argument("--workdir", default=None, help="capture workdir")
    parser.add_argument("--out-capture", default=None, help="raw capture output path")
    parser.add_argument("--check", action="store_true", help="verify committed outputs are fresh")
    parser.add_argument("--validate", metavar="PATH", default=None, help="validate a receipt JSON")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()

    if args.validate is not None:
        path = Path(args.validate)
        if not path.is_absolute():
            path = root / path
        try:
            document = json.loads(path.read_text(encoding="utf-8"))
            validate_document(document)
        except (OSError, json.JSONDecodeError, LifecyclePerfError) as error:
            print(f"lifecycle_perf_receipt: REFUSED {error}", file=sys.stderr)
            return 1
        print(
            f"lifecycle_perf_receipt: validate=ok path={relpath_or_str(path, root)} "
            f"runs={len(document['runs'])} stages={len(document['lifecycle_stages'])}"
        )
        return 0

    if args.capture:
        workdir = Path(args.workdir) if args.workdir else (root / ".bench/t11111615/capture")
        if not workdir.is_absolute():
            workdir = root / workdir
        out_capture = Path(args.out_capture) if args.out_capture else None
        if out_capture is not None and not out_capture.is_absolute():
            out_capture = root / out_capture
        try:
            return capture_main(root, workdir, out_capture)
        except (LifecyclePerfError, subprocess.SubprocessError, OSError) as error:
            print(f"lifecycle_perf_receipt: REFUSED {error}", file=sys.stderr)
            return 1

    out_json = Path(args.out_json) if args.out_json else (root / DEFAULT_JSON_REL)
    out_md = Path(args.out_md) if args.out_md else (root / DEFAULT_MD_REL)
    if not out_json.is_absolute():
        out_json = root / out_json
    if not out_md.is_absolute():
        out_md = root / out_md
    try:
        document, markdown = build_document(root)
    except (LifecyclePerfError, json.JSONDecodeError, KeyError, TypeError, ValueError) as error:
        print(f"lifecycle_perf_receipt: REFUSED {error}", file=sys.stderr)
        return 1
    json_text = canonical_json(document)

    if args.check:
        drift = []
        if not out_json.is_file():
            drift.append(f"missing json output: {out_json}")
        elif out_json.read_text(encoding="utf-8") != json_text:
            drift.append(f"drift in json output: {out_json}")
        if not out_md.is_file():
            drift.append(f"missing md output: {out_md}")
        elif out_md.read_text(encoding="utf-8") != markdown:
            drift.append(f"drift in md output: {out_md}")
        if drift:
            for item in drift:
                print(f"lifecycle_perf_receipt: {item}", file=sys.stderr)
            return 1
        print(
            f"lifecycle_perf_receipt: check=ok runs={len(document['runs'])} "
            f"stages={len(document['lifecycle_stages'])} "
            f"json={relpath_or_str(out_json, root)} md={relpath_or_str(out_md, root)}"
        )
        return 0

    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_md.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(json_text, encoding="utf-8")
    out_md.write_text(markdown, encoding="utf-8")
    print(
        f"lifecycle_perf_receipt: wrote json={relpath_or_str(out_json, root)} "
        f"md={relpath_or_str(out_md, root)} runs={len(document['runs'])} "
        f"stages={len(document['lifecycle_stages'])}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
