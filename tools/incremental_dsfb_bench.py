#!/usr/bin/env python3
"""Benchmark harness for the incremental DSFB residual-intelligence prototype
(T11.116.12 / XCII.734).

Compiles `tools/incremental_dsfb.rs` (and `tools/native_arith_check.rs` for an
independent certificate replay) with `rustc` into a temporary directory and
records, for the committed logical fixtures under
`research/fixtures/incremental-dsfb/`:

* an end-to-end obstruction-directed run with exact final verification, its
  accepted/rejected candidate trace, isolated CLI peak RSS (`VmHWM`), and an
  independent `native_arith_check.rs` replay of the emitted certificate;
* in-process timings (min/median/mean/p95/max, milliseconds) and operation
  counts for the incremental engine versus the prototype's full-recomputation
  mode (which rebuilds the complete RREF/nullspace residual state from all rows
  after each accepted relationship);
* exact certificate digest equality between the incremental and full modes.

No network, no HOL Light, no human proof path and no `.bench` proof access.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "incremental_dsfb.rs"
NATIVE_CHECK = ROOT / "tools" / "native_arith_check.rs"
DEFAULT_OUT = ROOT / "research" / "receipts" / "xcii734-incremental-dsfb-benchmark.json"

SYSTEMS = [
    (
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.system",
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates",
        "derived from committed fold4.system dropping f10; decoy + dependent candidates",
    ),
    (
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.system",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.candidates",
        "derived from committed montmul_n4.system dropping f116..f123; one dropped relation stays irrelevant",
    ),
    (
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.system",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.candidates",
        "derived from committed montmul_n4.system dropping f112..f123; 12-step addition sequence",
    ),
]


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command: list[str], cwd: Path, timeout: int = 600) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        command,
        cwd=str(cwd),
        capture_output=True,
        text=True,
        timeout=timeout,
    )


def parse_peak_rss(stderr: str) -> int | None:
    match = re.search(r"peak_rss_kb=(\d+)", stderr)
    if match:
        return int(match.group(1))
    return None


def benchmark_one(
    tool_bin: Path,
    native_bin: Path | None,
    system_rel: str,
    candidates_rel: str,
    provenance: str,
    iterations: int,
    warmup: int,
) -> dict[str, object]:
    system_path = ROOT / system_rel
    candidates_path = ROOT / candidates_rel
    if not system_path.is_file():
        raise SystemExit(f"missing committed fixture {system_rel}")
    if not candidates_path.is_file():
        raise SystemExit(f"missing committed candidates {candidates_rel}")

    with tempfile.NamedTemporaryFile(suffix=".cert", delete=False) as handle:
        cert_path = Path(handle.name)
    cert_path.unlink(missing_ok=True)
    try:
        run_result = run(
            [
                str(tool_bin),
                "run",
                str(system_path),
                "--candidates",
                str(candidates_path),
                "--schedule",
                "cost",
                "--out",
                str(cert_path),
                "--json",
            ],
            cwd=ROOT,
            timeout=600,
        )
        if run_result.returncode != 0:
            raise SystemExit(
                f"run failed for {system_rel}: rc={run_result.returncode}\n"
                f"{run_result.stdout}\n{run_result.stderr}"
            )
        run_json = json.loads(run_result.stdout)
        cert_sha = sha256_file(cert_path)
        native_check: dict[str, object] | None = None
        if native_bin is not None:
            native = run(
                [str(native_bin), "verify", str(cert_path)],
                cwd=ROOT,
                timeout=120,
            )
            native_check = {
                "returncode": native.returncode,
                "stdout": native.stdout.strip(),
                "stderr": native.stderr.strip(),
            }
        bench_result = run(
            [
                str(tool_bin),
                "bench",
                str(system_path),
                "--candidates",
                str(candidates_path),
                "--schedule",
                "cost",
                "--iterations",
                str(iterations),
                "--warmup",
                str(warmup),
                "--json",
            ],
            cwd=ROOT,
            timeout=600,
        )
        if bench_result.returncode != 0:
            raise SystemExit(
                f"bench failed for {system_rel}: rc={bench_result.returncode}\n"
                f"{bench_result.stdout}\n{bench_result.stderr}"
            )
        bench_json = json.loads(bench_result.stdout)
    finally:
        cert_path.unlink(missing_ok=True)

    return {
        "system": system_rel,
        "candidates": candidates_rel,
        "system_sha256": sha256_file(system_path),
        "candidates_sha256": sha256_file(candidates_path),
        "provenance": provenance,
        "cols": run_json["cols"],
        "base_rows": run_json["base_rows"],
        "initial_rank": run_json["initial_rank"],
        "initial_nullspace_dim": run_json["initial_nullspace_dim"],
        "initial_in_span": run_json["initial_in_span"],
        "accepted": run_json["accepted"],
        "rejected_irrelevant": run_json["rejected_irrelevant"],
        "steps": len(run_json["steps"]),
        "final_rank": run_json["final_rank"],
        "final_nullspace_dim": run_json["final_nullspace_dim"],
        "run_ops": run_json["ops"],
        "certificate": {
            "digest": run_json["certificate"]["digest"],
            "sha256_file": cert_sha,
            "scale": run_json["certificate"]["scale"],
            "nonzero_coeffs": run_json["certificate"]["nonzero_coeffs"],
            "fact_count": run_json["certificate"]["fact_count"],
            "payload_bytes": run_json["certificate"]["payload_bytes"],
            "residual_rows": run_json["certificate"]["residual_rows"],
            "forms_terms_checked": run_json["certificate"]["forms_terms_checked"],
            "verified": run_json["certificate"]["verified"],
        },
        "isolated_cli_peak_rss_kb": parse_peak_rss(run_result.stderr),
        "independent_native_arith_check": native_check,
        "in_process_bench": {
            "iterations": iterations,
            "warmup": warmup,
            "certificate_digests_equal": bench_json["certificate_digests_equal"],
            "certificate_success": bench_json["certificate_success"],
            "accepted_incremental": bench_json["accepted_incremental"],
            "accepted_full_recompute": bench_json["accepted_full_recompute"],
            "incremental": bench_json["incremental"],
            "full_recompute": bench_json["full_recompute"],
            "speedup_median": bench_json["speedup_median"],
            "ops_reduction_factor": bench_json["ops_reduction_factor"],
            "process_peak_rss_kb": bench_json["process_peak_rss_kb"],
        },
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--iterations", type=int, default=8)
    parser.add_argument("--warmup", type=int, default=1)
    args = parser.parse_args()

    rustc = shutil.which("rustc")
    if rustc is None:
        raise SystemExit("rustc not available")
    with tempfile.TemporaryDirectory(prefix="t1111612_") as tmp:
        tmpdir = Path(tmp)
        tool_bin = tmpdir / "incremental_dsfb"
        compile_result = run(
            [rustc, "--edition=2021", "-O", str(TOOL), "-o", str(tool_bin)],
            cwd=ROOT,
            timeout=300,
        )
        if compile_result.returncode != 0:
            raise SystemExit(compile_result.stderr)
        native_bin: Path | None = tmpdir / "native_arith_check"
        native_compile = run(
            [rustc, "--edition=2021", "-O", str(NATIVE_CHECK), "-o", str(native_bin)],
            cwd=ROOT,
            timeout=300,
        )
        if native_compile.returncode != 0:
            raise SystemExit(native_compile.stderr)
        native_digest = sha256_file(NATIVE_CHECK)

        results = []
        for system_rel, candidates_rel, provenance in SYSTEMS:
            iterations = args.iterations
            if "net_top12" in system_rel:
                iterations = min(iterations, 8)
            results.append(
                benchmark_one(
                    tool_bin,
                    native_bin,
                    system_rel,
                    candidates_rel,
                    provenance,
                    iterations,
                    args.warmup,
                )
            )

    document = {
        "schema": "tekmerion.incremental-dsfb-benchmark/1",
        "task": "T11.116.12",
        "receipt": "XCII.734",
        "tool": "tools/incremental_dsfb.rs",
        "tool_sha256": sha256_file(TOOL),
        "native_arith_check_path": "tools/native_arith_check.rs",
        "native_arith_check_sha256": native_digest,
        "measurement_note": (
            "in_process_bench timings are from the tool's own Instant-based bench subcommand "
            "with the stated warmup/iterations.  incremental is the task-local RREF/nullspace "
            "restriction/residual-propagation engine; full_recompute is this prototype's own "
            "baseline mode that rebuilds the complete state from all rows after each accepted "
            "relationship.  isolated_cli_peak_rss_kb is VmHWM of one solve subprocess including "
            "process startup and input parsing.  No HOL/kernel timing is measured or claimed."
        ),
        "systems": results,
        "honest_nulls": [
            "no HOL Light or kernel timing is measured or claimed",
            "full_recompute is this prototype's internal rebuilding baseline, not a historical committed solver",
            "no parallel timing, cache-miss counter or allocator instrumentation is claimed",
            "base fixtures with zero relationship additions are not speed-benchmarked because incremental and full recomputation both perform one build",
            "task-local state means no cross-task cache or learned relationship transfer is measured or claimed",
        ],
    }
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(document, indent=2, sort_keys=False) + "\n", encoding="utf-8")
    print(f"wrote {out_path} ({out_path.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
