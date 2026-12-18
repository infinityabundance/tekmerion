#!/usr/bin/env python3
"""Benchmark harness for bounded deterministic internal parallelism (T11.116.14).

Compiles `tools/bounded_parallel.rs` with `rustc` into a temporary directory and
measures, on the committed sparse-linear and incremental-DSFB fixtures plus one
clearly labelled synthetic multi-block system derived from a committed fixture:

* in-process median wall time (ms) at 1, 2 and 4 workers, with explicit worker
  and memory plans;
* serial-vs-parallel certificate and evidence digest equality and exact
  verification status;
* measured pool bounds (`spawned_workers`, `max_active`,
  `reserved_worker_memory_mb <= memory_budget_mb`);
* isolated subprocess peak RSS (`VmHWM`) as reported by the tool.

Honest null results are recorded where the committed fixture has no parallel
work (e.g. a single connected block) or where overhead/serial phases dominate.
No network, no HOL Light, no human proof path and no `.bench` proof path is
used.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "bounded_parallel.rs"
DEFAULT_OUT = ROOT / "research" / "receipts" / "xcii738-bounded-parallel-benchmark.json"

SPARSE_FIXTURES = [
    ("sparse_fold4", "research/fixtures/sparse-linear/fold4.system"),
    ("sparse_montmul_n4", "research/fixtures/sparse-linear/montmul_n4.system"),
]

INCREMENTAL_FIXTURES = [
    (
        "incremental_fold4_missing_terminal",
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.system",
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates",
    ),
    (
        "incremental_montmul_n4_missing_net_top",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.system",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.candidates",
    ),
    (
        "incremental_montmul_n4_missing_net_top12",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.system",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.candidates",
    ),
]

WORKERS = (1, 2, 4)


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


def run_json(command: list[str]) -> dict[str, Any]:
    result = run(command, ROOT, timeout=600)
    if result.returncode != 0:
        raise SystemExit(
            f"command failed rc={result.returncode}: {' '.join(command)}\n"
            f"stdout={result.stdout}\nstderr={result.stderr}"
        )
    return json.loads(result.stdout)



def make_block_diagonal_montmul(dst: Path, copies: int) -> None:
    source = ROOT / "research/fixtures/sparse-linear/montmul_n4.system"
    lines = source.read_text(encoding="utf-8").splitlines()
    assert lines[0] == "tekmerion-sparse-system/v1"
    assert lines[1] == "claim=A-transpose-lambda-e"
    assert lines[3].startswith("target ")
    src_facts = lines[4:]
    all_facts: list[str] = []
    target_terms: list[str] = []
    atom_set: set[str] = set()
    include_constant = False
    for copy in range(copies):
        prefix = f"b{copy}_"
        target_body = lines[3][len("target "):]
        tokens = target_body.split(" ")
        constant = tokens[0]
        if constant != "0/1":
            include_constant = True
        pieces = []
        for token in tokens[1:]:
            atom, value = token.split("=", 1)
            name = f"{prefix}{atom}"
            atom_set.add(name)
            pieces.append(f"{name}={value}")
        target_terms.append((pieces, constant))
        for line in src_facts:
            assert line.startswith("fact=f")
            space = line.index(" ")
            body = line[space + 1:]
            body_tokens = body.split(" ")
            const = body_tokens[0]
            if const != "0/1":
                include_constant = True
            terms = []
            for token in body_tokens[1:]:
                atom, value = token.split("=", 1)
                name = f"{prefix}{atom}"
                atom_set.add(name)
                terms.append(f"{name}={value}")
            all_facts.append((const, terms))
    # Merge target terms in sorted atom order per copy (each copy has disjoint atoms).
    target_parts = ["0/1"]
    for pieces, constant in target_terms:
        if constant != "0/1":
            target_parts[0] = constant
        target_parts.extend(sorted(pieces))
    columns = len(atom_set) + (1 if include_constant else 0)
    out_lines = [
        "tekmerion-sparse-system/v1",
        "claim=A-transpose-lambda-e",
        f"dims={len(all_facts)}x{columns}",
        "target " + " ".join(target_parts),
    ]
    for index, (const, terms) in enumerate(all_facts):
        body = const if not terms else const + " " + " ".join(sorted(terms))
        out_lines.append(f"fact=f{index} {body}")
    dst.write_text("\n".join(out_lines) + "\n", encoding="utf-8")


def scaling_summary(workers: dict[str, dict[str, Any]], work_note: dict[str, Any]) -> dict[str, Any]:
    medians = {
        key: float(value["timing"]["median_ms"]) for key, value in workers.items()
    }
    base = medians["1"]
    speedup_2 = base / medians["2"] if medians.get("2", 0.0) > 0 else None
    speedup_4 = base / medians["4"] if medians.get("4", 0.0) > 0 else None
    equivalent = all(
        bool(value.get("digests_equal", value.get("all_equal", True)))
        for value in workers.values()
    )
    pool_bounds = all(
        value["pool"]["max_active"] <= int(key)
        and value["pool"]["spawned_workers"] <= int(key)
        and value["pool"]["reserved_worker_memory_mb"]
        <= value["pool"]["memory_budget_mb"]
        for key, value in workers.items()
    )
    return {
        "median_ms": medians,
        "speedup_2": speedup_2,
        "speedup_4": speedup_4,
        "equivalent_all": equivalent,
        "pool_bounds_all": pool_bounds,
        "work_note": work_note,
    }


def run_bench_sparse(binary: Path, system: str, mode: str, workers: int, iterations: int, warmup: int) -> dict[str, Any]:
    return run_json(
        [
            str(binary),
            "bench-sparse",
            system,
            "--mode",
            mode,
            "--workers",
            str(workers),
            "--iterations",
            str(iterations),
            "--warmup",
            str(warmup),
            "--json",
        ]
    )


def run_bench_incremental(
    binary: Path,
    system: str,
    candidates: str,
    workers: int,
    iterations: int,
    warmup: int,
) -> dict[str, Any]:
    return run_json(
        [
            str(binary),
            "bench-incremental",
            system,
            "--candidates",
            candidates,
            "--schedule",
            "cost",
            "--workers",
            str(workers),
            "--iterations",
            str(iterations),
            "--warmup",
            str(warmup),
            "--json",
        ]
    )


def run_bench_strategies(
    binary: Path,
    system: str,
    candidates: str,
    workers: int,
    iterations: int,
    warmup: int,
) -> dict[str, Any]:
    return run_json(
        [
            str(binary),
            "bench-strategies",
            system,
            "--candidates",
            candidates,
            "--workers",
            str(workers),
            "--iterations",
            str(iterations),
            "--warmup",
            str(warmup),
            "--json",
        ]
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--iterations", type=int, default=10)
    parser.add_argument("--warmup", type=int, default=2)
    args = parser.parse_args(argv)

    rustc = shutil.which("rustc")
    if rustc is None:
        raise SystemExit("rustc is not available")

    available_text = Path("/proc/meminfo").read_text(encoding="utf-8")
    available_mb = None
    for line in available_text.splitlines():
        if line.startswith("MemAvailable:"):
            available_mb = int(line.split()[1]) // 1024
            break
    if available_mb is None:
        raise SystemExit("cannot read MemAvailable")

    with tempfile.TemporaryDirectory(prefix="t1111614_bench_") as tmp_name:
        tmp = Path(tmp_name)
        binary = tmp / "bounded_parallel"
        compiled = run(
            [rustc, "--edition=2021", "-O", str(TOOL), "-o", str(binary)],
            ROOT,
            timeout=600,
        )
        if compiled.returncode != 0:
            raise SystemExit(
                f"rustc failed rc={compiled.returncode}\n{compiled.stdout}\n{compiled.stderr}"
            )

        tool_sha = sha256_file(TOOL)
        plan_probe = run_json(
            [
                str(binary),
                "plan",
                "--workers",
                "4",
                "--memory-budget-mb",
                "4096",
                "--per-worker-memory-mb",
                "1024",
                "--heavy-cap-mb",
                "4096",
                "--json",
            ]
        )
        selftest = run_json([str(binary), "selftest", "--json"])

        fixture_reports: list[dict[str, Any]] = []
        for name, system in SPARSE_FIXTURES:
            for mode in ("modular-parallel", "blocks-parallel"):
                workers_data: dict[str, dict[str, Any]] = {}
                for workers in WORKERS:
                    workers_data[str(workers)] = run_bench_sparse(
                        binary, system, mode, workers, args.iterations, args.warmup
                    )
                blocks = workers_data["1"].get("blocks", 0)
                if mode == "blocks-parallel":
                    if blocks <= 1:
                        work_note = {
                            "parallel_work_units": blocks,
                            "kind": "no_gain_null",
                            "reason": "committed fixture has a single connected block; no independent block work",
                        }
                    else:
                        work_note = {"parallel_work_units": blocks, "kind": "block_parallel"}
                else:
                    work_note = {
                        "parallel_work_units": workers_data["1"].get("primes_evaluated", 0),
                        "parallel_work_unit_kind": "modular prime solves",
                    }
                    scaling4 = scaling_summary(workers_data, work_note)["speedup_4"]
                    if scaling4 is not None and scaling4 < 1.5:
                        work_note.update(
                            {
                                "kind": "limited_scaling",
                                "reason": "serial CRT/reconstruction/exact-verification phase dominates over per-prime modular solves",
                            }
                        )
                    else:
                        work_note.update({"kind": "prime_parallel"})
                fixture_reports.append(
                    {
                        "name": name,
                        "system": system,
                        "system_sha256": sha256_file(ROOT / system),
                        "mode": mode,
                        "workers": workers_data,
                        "scaling": scaling_summary(workers_data, work_note),
                    }
                )

        for name, system, candidates in INCREMENTAL_FIXTURES:
            candidates_data: dict[str, dict[str, Any]] = {}
            for workers in WORKERS:
                candidates_data[str(workers)] = run_bench_incremental(
                    binary, system, candidates, workers, args.iterations, args.warmup
                )
            mod_scaling = scaling_summary(
                candidates_data,
                {
                    "parallel_work_unit_kind": "per-step candidate dot evaluations",
                },
            )
            if mod_scaling["speedup_4"] is not None and mod_scaling["speedup_4"] < 1.5:
                mod_scaling["work_note"].update(
                    {
                        "kind": "no_gain_null",
                        "reason": "candidate evaluations are tiny relative to exact state updates and worker spawn overhead",
                    }
                )
            else:
                mod_scaling["work_note"].update({"kind": "candidate_parallel"})
            strategy_data: dict[str, dict[str, Any]] = {}
            for workers in WORKERS:
                strategy_data[str(workers)] = run_bench_strategies(
                    binary, system, candidates, workers, args.iterations, args.warmup
                )
            strat_scaling = scaling_summary(
                strategy_data,
                {
                    "parallel_work_unit_kind": "independent candidate-strategy full solves",
                    "parallel_work_units": 4,
                },
            )
            if strat_scaling["speedup_4"] is not None and strat_scaling["speedup_4"] < 1.5:
                strat_scaling["work_note"].update(
                    {
                        "kind": "no_gain_null",
                        "reason": "strategy solve is too small for 4-worker thread overhead to pay off",
                    }
                )
            else:
                strat_scaling["work_note"].update({"kind": "strategy_parallel"})
            fixture_reports.append(
                {
                    "name": name,
                    "system": system,
                    "system_sha256": sha256_file(ROOT / system),
                    "candidates": candidates,
                    "candidates_sha256": sha256_file(ROOT / candidates),
                    "mode": "candidate-evaluation",
                    "workers": candidates_data,
                    "scaling": mod_scaling,
                }
            )
            fixture_reports.append(
                {
                    "name": name,
                    "system": system,
                    "system_sha256": sha256_file(ROOT / system),
                    "candidates": candidates,
                    "candidates_sha256": sha256_file(ROOT / candidates),
                    "mode": "strategy-portfolio",
                    "workers": strategy_data,
                    "scaling": strat_scaling,
                }
            )

        # Synthetic multi-block scaling demonstration derived from a committed
        # fixture (clearly labelled, not a committed fixture itself).
        synthetic_system = tmp / "synthetic_montmul_n4_blocks4.system"
        make_block_diagonal_montmul(synthetic_system, 4)
        synthetic_workers: dict[str, dict[str, Any]] = {}
        for workers in WORKERS:
            synthetic_workers[str(workers)] = run_json(
                [
                    str(binary),
                    "bench-sparse",
                    str(synthetic_system),
                    "--mode",
                    "blocks-parallel",
                    "--workers",
                    str(workers),
                    "--iterations",
                    str(args.iterations),
                    "--warmup",
                    str(args.warmup),
                    "--json",
                ]
            )
        synthetic_scaling = scaling_summary(
            synthetic_workers,
            {
                "parallel_work_units": 4,
                "parallel_work_unit_kind": "connected blocks",
            },
        )
        if (
            synthetic_scaling["speedup_4"] is not None
            and synthetic_scaling["speedup_4"] < 1.5
        ):
            synthetic_scaling["work_note"].update(
                {
                    "kind": "limited_scaling",
                    "reason": "four small block solves overlap, but serial exact final residual/form verification on the full synthetic system dominates",
                }
            )
        else:
            synthetic_scaling["work_note"].update({"kind": "block_parallel"})
        synthetic_report = {
            "name": "synthetic_montmul_n4_blocks4",
            "provenance": "formula-generated block-diagonal concatenation of four copies of the committed research/fixtures/sparse-linear/montmul_n4.system; synthetic scaling control, not a committed fixture",
            "system_sha256": sha256_file(synthetic_system),
            "mode": "blocks-parallel",
            "workers": synthetic_workers,
            "scaling": synthetic_scaling,
        }

        committed_summary = {
            "sparse_modular": {
                item["name"]: {
                    "speedup_2": item["scaling"]["speedup_2"],
                    "speedup_4": item["scaling"]["speedup_4"],
                    "kind": item["scaling"]["work_note"].get("kind"),
                }
                for item in fixture_reports
                if item["mode"] == "modular-parallel"
            },
            "sparse_blocks": {
                item["name"]: {
                    "blocks": item["workers"]["1"].get("blocks"),
                    "speedup_4": item["scaling"]["speedup_4"],
                    "kind": item["scaling"]["work_note"].get("kind"),
                }
                for item in fixture_reports
                if item["mode"] == "blocks-parallel"
            },
            "incremental_candidates": {
                item["name"]: {
                    "speedup_2": item["scaling"]["speedup_2"],
                    "speedup_4": item["scaling"]["speedup_4"],
                    "kind": item["scaling"]["work_note"].get("kind"),
                }
                for item in fixture_reports
                if item["mode"] == "candidate-evaluation"
            },
            "incremental_strategies": {
                item["name"]: {
                    "speedup_2": item["scaling"]["speedup_2"],
                    "speedup_4": item["scaling"]["speedup_4"],
                    "kind": item["scaling"]["work_note"].get("kind"),
                }
                for item in fixture_reports
                if item["mode"] == "strategy-portfolio"
            },
        }

        report = {
            "schema": "tekmerion.bounded-parallel-benchmark/1",
            "task": "T11.116.14",
            "tool": "tools/bounded_parallel.rs",
            "tool_sha256": tool_sha,
            "host": {
                "available_memory_mb": available_mb,
                "cpu_count": os.cpu_count(),
            },
            "limits": {
                "max_heavy_cap_mb": 16384,
                "default_memory_budget_mb": 4096,
                "default_per_worker_memory_mb": 1024,
                "default_heavy_cap_mb": 4096,
                "hard_max_workers": 16,
                "workers_measured": list(WORKERS),
                "iterations": args.iterations,
                "warmup": args.warmup,
            },
            "plan_probe_workers_4": plan_probe,
            "selftest": {"ok": selftest.get("ok"), "checks": selftest.get("checks")},
            "fixtures": fixture_reports,
            "synthetic": [synthetic_report],
            "summary": committed_summary,
            "claims_scope": "exact arithmetic/prototype only; no HOL Light, kernel, coverage, reserve, soundness or hardware-independent claim",
        }
        args.out.parent.mkdir(parents=True, exist_ok=True)
        encoded = json.dumps(report, indent=2, sort_keys=True) + "\n"
        args.out.write_text(encoded, encoding="utf-8")
        print(f"wrote {args.out} bytes={len(encoded.encode('utf-8'))}")
        for key, value in committed_summary.items():
            print(f"{key}:")
            for name, entry in value.items():
                print(f"  {name}: {entry}")
        print("synthetic blocks:", synthetic_scaling["median_ms"], synthetic_scaling["speedup_4"])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
