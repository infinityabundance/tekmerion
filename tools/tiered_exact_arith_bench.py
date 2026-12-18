#!/usr/bin/env python3
"""Benchmark harness for tiered exact arithmetic and layout efficiency
(T11.116.13 / XCII.737).

Compiles `tools/tiered_exact_arith.rs` with `rustc` into a temporary directory
and records, for committed fixtures under `research/fixtures/sparse-linear/`
and `research/fixtures/incremental-dsfb/` plus deterministic small
representative systems:

* exact equivalence output from the tool's `verify` command;
* in-process timings (min/median/mean/p95/max, milliseconds) for integer,
  rational, arena/expression-DAG and matrix-layout benchmarks, together with
  exact result digests, layout storage bytes and adaptive dense/sparse choice;
* isolated-process peak RSS (`VmHWM`) per benchmark mode;
* an attempted cache-simulation measurement (honest `null` if the available
  tool cannot run on this host).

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
from fractions import Fraction
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "tiered_exact_arith.rs"
DEFAULT_OUT = ROOT / "research" / "receipts" / "xcii737-tiered-exact-arith-benchmark.json"

FIXTURES = [
    {
        "name": "sparse_fold4",
        "system": "research/fixtures/sparse-linear/fold4.system",
        "candidates": None,
        "provenance": "committed fold4.system (11x26, 43 structural nonzeros); integral certificate, largest coefficient 2^448",
    },
    {
        "name": "sparse_montmul_n4",
        "system": "research/fixtures/sparse-linear/montmul_n4.system",
        "candidates": None,
        "provenance": "committed montmul_n4.system (124x224, 420 structural nonzeros); integral certificate D=1",
    },
    {
        "name": "incremental_fold4_missing_terminal",
        "system": "research/fixtures/incremental-dsfb/fold4_missing_terminal.system",
        "candidates": "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates",
        "provenance": "committed incremental fixture: fold4 base (10x26) plus dropped f10 and decoy candidates",
    },
    {
        "name": "incremental_montmul_n4_missing_net_top",
        "system": "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.system",
        "candidates": "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.candidates",
        "provenance": "committed incremental fixture: montmul_n4 base (116x218) plus 11 candidates (including decoys)",
    },
    {
        "name": "incremental_montmul_n4_missing_net_top12",
        "system": "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.system",
        "candidates": "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.candidates",
        "provenance": "committed incremental fixture: montmul_n4 base (112x212) plus 12 candidates (including decoys)",
    },
]

ISOLATED_MODES = [
    "int_big",
    "int_tiered",
    "rat_norm",
    "rat_tiered",
    "rat_lazy_end",
    "rat_lazy_batch8",
    "baseline_forms",
    "arena",
    "layout_aos",
    "layout_soa",
    "layout_csr",
    "layout_csc",
    "layout_dense",
    "layout_adaptive",
    "matvec_fresh",
    "matvec_scratch",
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


def fmt_form(terms: dict[str, Fraction]) -> str:
    fields = ["0/1"]
    for atom in sorted(terms):
        value = terms[atom]
        if value:
            fields.append(f"{atom}={value.numerator}/{value.denominator}")
    return " ".join(fields)


def write_system(
    path: Path,
    facts: list[dict[str, Fraction]],
    target: dict[str, Fraction],
) -> None:
    atoms = sorted(set(target) | set().union(*(set(f) for f in facts)))
    lines = [
        "tekmerion-sparse-system/v1",
        "claim=A-transpose-lambda-e",
        f"dims={len(facts)}x{len(atoms)}",
        "target " + fmt_form(target),
    ]
    for index, fact in enumerate(facts):
        lines.append(f"fact=f{index} " + fmt_form(fact))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def linear_target(
    facts: list[dict[str, Fraction]],
    coefficients: list[Fraction],
) -> dict[str, Fraction]:
    target: dict[str, Fraction] = {}
    for coefficient, fact in zip(coefficients, facts):
        for atom, value in fact.items():
            target[atom] = target.get(atom, Fraction(0)) + coefficient * value
    return {atom: value for atom, value in target.items() if value}


def make_small_systems(tmpdir: Path) -> list[dict[str, object]]:
    systems: list[dict[str, object]] = []

    # Small dense integer (8x8, every cell nonzero): native fast paths and
    # adaptive dense layout.
    n = 8
    facts: list[dict[str, Fraction]] = []
    for i in range(n):
        terms: dict[str, Fraction] = {}
        for j in range(n):
            value = ((i * 5 + j * 3) % 9) - 4
            if value == 0:
                value = 1
            terms[f"x{j}"] = Fraction(value)
        facts.append(terms)
    coeffs = [Fraction((i % 5) - 2 or 1) for i in range(n)]
    path = tmpdir / "small_dense_int_8.system"
    write_system(path, facts, linear_target(facts, coeffs))
    systems.append(
        {
            "name": "small_dense_int_8",
            "path": path,
            "provenance": "formula-generated deterministic dense integer system (8x8, every cell nonzero, small coefficients)",
        }
    )

    # Small wide integer (4x4): coefficients fit signed i128 but not i64;
    # exercises i128 fast path and tiered Wide promotion.
    n = 4
    base = 1 << 70
    facts = []
    for i in range(n):
        terms: dict[str, Fraction] = {}
        for j in range(n):
            if (i + j) % 2 == 0:
                value = (base + i * (1 << 12) + j) * (1 if (i + j) % 4 == 0 else -1)
            else:
                value = -(1 << 80) + i * 97 - j * 13
            terms[f"y{j}"] = Fraction(value)
        facts.append(terms)
    coeffs = [Fraction((i % 3) - 1) for i in range(n)]
    path = tmpdir / "small_wide_int_4.system"
    write_system(path, facts, linear_target(facts, coeffs))
    systems.append(
        {
            "name": "small_wide_int_4",
            "path": path,
            "provenance": "formula-generated deterministic wide integer system (4x4, coefficients about 2^70..2^80, fit i128 not i64)",
        }
    )

    # Small sparse integer (16x16 banded): adaptive sparse layout.
    n = 16
    facts = []
    for i in range(n):
        terms = {
            f"z{i}": Fraction(2),
            f"z{(i + 1) % n}": Fraction(-1),
        }
        if i % 4 == 0:
            key = f"z{(i + 5) % n}"
            terms[key] = terms.get(key, Fraction(0)) + 1
        facts.append({k: v for k, v in terms.items() if v})
    coeffs = [Fraction(((i * 3) % 5) - 2 or 1) for i in range(n)]
    path = tmpdir / "small_sparse_int_16.system"
    write_system(path, facts, linear_target(facts, coeffs))
    systems.append(
        {
            "name": "small_sparse_int_16",
            "path": path,
            "provenance": "formula-generated deterministic sparse integer system (16x16, banded ~14% density)",
        }
    )

    # Small dense rational (8x8): denominators 2..7; delayed normalization.
    n = 8
    facts = []
    for i in range(n):
        terms = {}
        for j in range(n):
            numerator = ((i * 3 + j * 5) % 7) - 3
            if numerator == 0:
                numerator = 1
            denominator = 2 + ((i + j) % 6)
            terms[f"q{j}"] = Fraction(numerator, denominator)
        facts.append(terms)
    coeffs = [Fraction((i % 5) - 2 or 1, (i % 4) + 2) for i in range(n)]
    path = tmpdir / "small_rational_8.system"
    write_system(path, facts, linear_target(facts, coeffs))
    systems.append(
        {
            "name": "small_rational_8",
            "path": path,
            "provenance": "formula-generated deterministic rational system (8x8, reduced denominators 2..7, dense)",
        }
    )

    # Large multi-limb values (~2^200): precision-loss smoke test.
    big = 1 << 200
    facts = [
        {"a": Fraction(big + 1), "b": Fraction(1)},
        {"a": Fraction(1), "b": Fraction(big + 3)},
    ]
    target = linear_target(facts, [Fraction(3), Fraction(-2)])
    path = tmpdir / "small_large_int_2.system"
    write_system(path, facts, target)
    systems.append(
        {
            "name": "small_large_int_2",
            "path": path,
            "provenance": "formula-generated deterministic large integer system (2x2, coefficients around 2^200)",
        }
    )
    return systems


def run_verify(binary: Path, system: Path, candidates: Path | None) -> tuple[dict, str]:
    command = [str(binary), "verify", str(system), "--json"]
    if candidates is not None:
        command = [
            str(binary),
            "verify",
            str(system),
            "--candidates",
            str(candidates),
            "--json",
        ]
    result = run(command, ROOT, timeout=300)
    if result.returncode != 0:
        raise SystemExit(
            f"verify failed for {system}: rc={result.returncode}\n{result.stdout}\n{result.stderr}"
        )
    return json.loads(result.stdout), hashlib.sha256(result.stdout.encode("utf-8")).hexdigest()


def run_bench(
    binary: Path,
    system: Path,
    candidates: Path | None,
    iterations: int,
    warmup: int,
    only: str = "all",
) -> dict:
    command = [
        str(binary),
        "bench",
        str(system),
        "--iterations",
        str(iterations),
        "--warmup",
        str(warmup),
        "--only",
        only,
        "--json",
    ]
    if candidates is not None:
        command = [
            str(binary),
            "bench",
            str(system),
            "--candidates",
            str(candidates),
            "--iterations",
            str(iterations),
            "--warmup",
            str(warmup),
            "--only",
            only,
            "--json",
        ]
    result = run(command, ROOT, timeout=600)
    if result.returncode != 0:
        raise SystemExit(
            f"bench failed for {system} mode={only}: rc={result.returncode}\n"
            f"{result.stdout}\n{result.stderr}"
        )
    return json.loads(result.stdout)


def cache_metrics(binary: Path, system: Path) -> dict[str, object]:
    valgrind = shutil.which("valgrind")
    if valgrind is None:
        return {
            "available": False,
            "tool": None,
            "reason": "valgrind not present",
            "attempts": [],
        }
    version = run([valgrind, "--tool=cachegrind", "--version"], ROOT, timeout=60)
    version_line = (version.stdout or version.stderr).strip().splitlines()
    tool_desc = version_line[0] if version_line else "valgrind --tool=cachegrind"
    attempts = []
    metrics = None
    for mode in ("layout_csr", "layout_soa", "arena"):
        command = [
            valgrind,
            "--tool=cachegrind",
            "--cache-sim=yes",
            "--cachegrind-out-file=/dev/null",
            str(binary),
            "bench",
            str(system),
            "--iterations",
            "1",
            "--warmup",
            "0",
            "--only",
            mode,
            "--json",
        ]
        # Disable core dumps: a failed cachegrind attempt must not drop large
        # vgcore files into the repository root.
        result = run(
            ["sh", "-c", 'ulimit -c 0; exec "$@"', "sh", *command],
            ROOT,
            timeout=300,
        )
        attempt: dict[str, object] = {
            "mode": mode,
            "returncode": result.returncode,
        }
        if result.returncode == 0:
            parsed = {}
            patterns = {
                "i_refs": r"I refs:\s+([\d,]+)",
                "i1_misses": r"I1\s+misses:\s+([\d,]+)",
                "d_refs": r"D refs:\s+([\d,]+)",
                "d1_misses": r"D1\s+misses:\s+([\d,]+)",
                "ll_misses": r"LL\s+misses:\s+([\d,]+)",
            }
            for key, pattern in patterns.items():
                match = re.search(pattern, result.stderr)
                if match:
                    parsed[key] = int(match.group(1).replace(",", ""))
            attempt["metrics"] = parsed
            metrics = {"available": True, "tool": tool_desc, "system": str(system), "attempt": attempt}
        else:
            lines = [line.strip() for line in result.stderr.splitlines() if line.strip()]
            excerpt = next(
                (line for line in lines if "Unrecognised instruction" in line or "error" in line.lower()),
                lines[-1] if lines else "",
            )
            attempt["stderr_excerpt"] = excerpt
        attempts.append(attempt)
    if metrics is not None:
        metrics["attempts"] = attempts
        return metrics
    return {
        "available": False,
        "tool": tool_desc,
        "reason": "cachegrind did not complete on this host; no cache-simulation metric is claimed",
        "attempts": attempts,
    }


def ratios_for(bench: dict) -> dict[str, object]:
    modes = bench.get("modes", {})

    def median(mode: str) -> float | None:
        value = modes.get(mode)
        if not isinstance(value, dict):
            return None
        number = value.get("median_ms")
        return float(number) if isinstance(number, (int, float)) else None

    def ratio(numerator: str, denominator: str) -> float | None:
        a = median(numerator)
        b = median(denominator)
        if a is None or b is None or b <= 0.0:
            return None
        return a / b

    result: dict[str, object] = {
        # All entries are baseline_time / candidate_time: >1 means the
        # candidate is faster, <1 means the candidate is slower.
        "int_tiered_vs_big_speedup": ratio("int_big", "int_tiered"),
        "rat_lazy_end_vs_norm_speedup": ratio("rat_norm", "rat_lazy_end"),
        "rat_lazy_batch8_vs_norm_speedup": ratio("rat_norm", "rat_lazy_batch8"),
        "arena_vs_baseline_forms_speedup": ratio("baseline_forms", "arena"),
        "layout_csr_vs_aos_speedup": ratio("layout_aos", "layout_csr"),
        "layout_csc_vs_aos_speedup": ratio("layout_aos", "layout_csc"),
        "layout_csc_vs_soa_speedup": ratio("layout_soa", "layout_csc"),
        "layout_csr_vs_dense_speedup": ratio("layout_dense", "layout_csr"),
        "layout_adaptive_vs_dense_speedup": ratio("layout_dense", "layout_adaptive"),
        "matvec_scratch_vs_fresh_speedup": ratio("matvec_fresh", "matvec_scratch"),
    }
    if isinstance(modes.get("int_i64_checked"), dict) and modes["int_i64_checked"].get(
        "applicable"
    ):
        result["int_i64_checked_vs_tiered_speedup"] = ratio(
            "int_tiered", "int_i64_checked"
        )
    if isinstance(modes.get("int_i128_checked"), dict) and modes["int_i128_checked"].get(
        "applicable"
    ):
        result["int_i128_checked_vs_tiered_speedup"] = ratio(
            "int_tiered", "int_i128_checked"
        )
    return result


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--iterations", type=int, default=10)
    parser.add_argument("--warmup", type=int, default=2)
    args = parser.parse_args(argv)

    rustc = shutil.which("rustc")
    if rustc is None:
        raise SystemExit("rustc is not available")

    with tempfile.TemporaryDirectory(prefix="t1111613_bench_") as tmp_name:
        tmp = Path(tmp_name)
        binary = tmp / "tiered_exact_arith"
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
        fixture_reports = []
        for fixture in FIXTURES:
            system = ROOT / fixture["system"]
            candidates = ROOT / fixture["candidates"] if fixture["candidates"] else None
            if not system.is_file():
                raise SystemExit(f"missing fixture {system}")
            if candidates is not None and not candidates.is_file():
                raise SystemExit(f"missing candidates {candidates}")
            verify, verify_sha = run_verify(binary, system, candidates)
            bench = run_bench(binary, system, candidates, args.iterations, args.warmup, "all")
            isolated = {}
            for mode in ISOLATED_MODES:
                isolated_data = run_bench(binary, system, candidates, 1, 0, mode)
                isolated[mode] = {
                    "process_peak_rss_kb": isolated_data.get("process_peak_rss_kb"),
                    "mode": isolated_data.get("modes", {}).get(mode),
                }
            fixture_reports.append(
                {
                    "name": fixture["name"],
                    "system": fixture["system"],
                    "candidates": fixture["candidates"],
                    "system_sha256": sha256_file(system),
                    "candidates_sha256": sha256_file(candidates) if candidates else None,
                    "provenance": fixture["provenance"],
                    "verify": verify,
                    "verify_stdout_sha256": verify_sha,
                    "bench": bench,
                    "ratios": ratios_for(bench),
                    "isolated_peak_rss": isolated,
                }
            )

        small_reports = []
        for item in make_small_systems(tmp):
            path = item["path"]
            assert isinstance(path, Path)
            verify, verify_sha = run_verify(binary, path, None)
            bench = run_bench(binary, path, None, 20, 2, "all")
            small_reports.append(
                {
                    "name": item["name"],
                    "provenance": item["provenance"],
                    "system_sha256": sha256_file(path),
                    "verify": verify,
                    "verify_stdout_sha256": verify_sha,
                    "bench": bench,
                    "ratios": ratios_for(bench),
                }
            )

        fold4 = ROOT / "research/fixtures/sparse-linear/fold4.system"
        cache = cache_metrics(binary, fold4)

        report = {
            "schema": "tekmerion-tiered-exact-arith-report/1",
            "tool": "tools/tiered_exact_arith.rs",
            "tool_sha256": tool_sha,
            "harness": "tools/tiered_exact_arith_bench.py",
            "iterations": args.iterations,
            "warmup": args.warmup,
            "fixtures": fixture_reports,
            "small_systems": small_reports,
            "cache_metrics": cache,
            "notes": [
                "All timings are this tool's in-process Instant measurements in milliseconds; isolated_peak_rss_kb is VmHWM from one benchmark subprocess per mode.",
                "all results are exact and compared against the arbitrary-precision string-keyed baseline; see verify.equivalence and result digests.",
                "no external crate, trusted code, HOL process, human proof file or kernel/coverage/soundness claim is involved.",
            ],
        }

    out = args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(report, indent=2, sort_keys=True) + "\n"
    out.write_text(text, encoding="utf-8")
    print(f"wrote {out} bytes={len(text.encode('utf-8'))}")
    for item in fixture_reports + small_reports:
        bench = item["bench"]
        modes = bench["modes"]
        print(
            f"{item['name']}: rows={bench['rows']} cols={bench['cols']} nnz={bench['nnz']} "
            f"adaptive={bench['adaptive_choice']} "
            f"int_big={modes['int_big']['median_ms']:.6f}ms "
            f"int_tiered={modes['int_tiered']['median_ms']:.6f}ms "
            f"rat_norm={modes['rat_norm']['median_ms']:.6f}ms "
            f"rat_lazy_end={modes['rat_lazy_end']['median_ms']:.6f}ms "
            f"baseline_forms={modes['baseline_forms']['median_ms']:.6f}ms "
            f"arena={modes['arena']['median_ms']:.6f}ms "
            f"aos={modes['layout_aos']['median_ms']:.6f}ms "
            f"soa={modes['layout_soa']['median_ms']:.6f}ms "
            f"csr={modes['layout_csr']['median_ms']:.6f}ms "
            f"csc={modes['layout_csc']['median_ms']:.6f}ms "
            f"dense={modes['layout_dense']['median_ms']:.6f}ms "
            f"adaptive={modes['layout_adaptive']['median_ms']:.6f}ms "
            f"fresh={modes['matvec_fresh']['median_ms']:.6f}ms "
            f"scratch={modes['matvec_scratch']['median_ms']:.6f}ms "
            f"rss={bench['process_peak_rss_kb']}KiB"
        )
    print(
        f"cache_metrics available={cache.get('available')} reason={cache.get('reason')}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
