#!/usr/bin/env python3
"""Benchmark harness for the adaptive exact sparse linear-certificate engine
(T11.116.11 / XCII.733).

Compiles `tools/sparse_linear_cert.rs` with `rustc` into a temporary directory
and records, for committed fixtures and two deterministic synthetic stress
fixtures:

* exact equivalence against the committed current finder
  (`linear_certificate::find_certificate`) through `equiv`;
* in-process timings (min/median/mean/p95/max, milliseconds) and fill-in /
  elimination / prime counts through `bench`;
* isolated-process peak RSS (`VmHWM`) from a single `solve` subprocess per
  solver; the legacy current-path finder is not exposed as an isolated CLI
  solve, so its isolated memory entry is an explicit `null` with a reason.

No network, no HOL Light, no human proof path and no `.bench` proof access.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "sparse_linear_cert.rs"
NATIVE_CHECK = ROOT / "tools" / "native_arith_check.rs"
DEFAULT_OUT = ROOT / "research" / "receipts" / "xcii733-sparse-linear-benchmark.json"

COMMITTED_FIXTURES = [
    "research/fixtures/sparse-linear/montmul_n4.system",
    "research/fixtures/sparse-linear/fold4.system",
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


def parse_kv(output: str) -> dict[str, str]:
    result: dict[str, str] = {}
    for token in output.split():
        if "=" in token:
            key, value = token.split("=", 1)
            result[key] = value
    return result


def parse_peak_rss(stderr: str) -> int | None:
    match = re.search(r"peak_rss_kb=(\d+)", stderr)
    if not match:
        return None
    return int(match.group(1))


def make_synthetic_systems(tmpdir: Path) -> list[dict[str, object]]:
    """Write two deterministic synthetic systems (formula-generated, no RNG)."""
    systems: list[dict[str, object]] = []

    # Synthetic large sparse: n=120, banded plus sparse long-range jumps.
    n = 120
    facts: list[dict[str, int]] = []
    for i in range(n):
        terms: dict[str, int] = {
            f"x{i}": 2,
            f"x{(i + 1) % n}": -1,
        }
        if i % 4 == 0:
            key = f"x{(i * 7 + 3) % n}"
            terms[key] = terms.get(key, 0) + 3
        if i % 5 == 0:
            key = f"x{(i * 11 + 5) % n}"
            terms[key] = terms.get(key, 0) - 2
        facts.append({k: v for k, v in terms.items() if v})
    lambdas = [((i * 7) % 5) - 2 for i in range(n)]
    target: dict[str, int] = {}
    for coefficient, fact in zip(lambdas, facts):
        for atom, value in fact.items():
            target[atom] = target.get(atom, 0) + coefficient * value
    target = {k: v for k, v in target.items() if v}
    atoms = sorted(set(target) | set().union(*(set(f) for f in facts)))

    def fmt_int(d: dict[str, int]) -> str:
        fields = ["0/1"]
        for atom in sorted(d):
            value = d[atom]
            if value:
                fields.append(f"{atom}={value}/1")
        return " ".join(fields)

    lines = [
        "tekmerion-sparse-system/v1",
        "claim=A-transpose-lambda-e",
        f"dims={len(facts)}x{len(atoms)}",
        "target " + fmt_int(target),
    ]
    for index, fact in enumerate(facts):
        lines.append(f"fact=f{index} " + fmt_int(fact))
    path = tmpdir / "synthetic_sparse_120.system"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    systems.append(
        {
            "name": "synthetic_sparse_120",
            "path": path,
            "provenance": "formula-generated deterministic sparse system (n=120, banded + long jumps)",
            "expected_lambda_sha256": None,
        }
    )

    # Synthetic rational dense-ish: n=20, coefficients with denominators 2..7.
    n = 20
    facts_rat: list[dict[str, tuple[int, int]]] = []
    state = 0x1234_5678_9ABC_DEF0

    def next_mod(modulus: int) -> int:
        nonlocal state
        state = (state * 6364136223846793005 + 1442695040888963407) & ((1 << 64) - 1)
        return (state >> 33) % modulus

    for i in range(n):
        terms_rat: dict[str, tuple[int, int]] = {}
        for j in range(n):
            if next_mod(5) == 0:
                continue
            denominator = 2 + next_mod(6)
            numerator = (next_mod(7) - 3) or 1
            g = abs(math.gcd(numerator, denominator))
            terms_rat[f"x{j}"] = (numerator // g, denominator // g)
        if not terms_rat:
            terms_rat[f"x{i}"] = (1, 1)
        facts_rat.append(terms_rat)
    lambdas_rat = [((next_mod(5) - 2) or 1, 1 + next_mod(3)) for _ in range(n)]
    from fractions import Fraction

    target_frac: dict[str, Fraction] = {}
    for (num, den), fact in zip(lambdas_rat, facts_rat):
        coefficient = Fraction(num, den)
        for atom, (fn, fd) in fact.items():
            target_frac[atom] = target_frac.get(atom, Fraction(0)) + coefficient * Fraction(fn, fd)
    target_rat = {
        atom: (value.numerator, value.denominator)
        for atom, value in target_frac.items()
        if value
    }
    atoms_rat = sorted(set(target_rat) | set().union(*(set(f) for f in facts_rat)))

    def fmt_rat(d: dict[str, tuple[int, int]]) -> str:
        fields = ["0/1"]
        for atom in sorted(d):
            num, den = d[atom]
            if num:
                fields.append(f"{atom}={num}/{den}")
        return " ".join(fields)

    lines = [
        "tekmerion-sparse-system/v1",
        "claim=A-transpose-lambda-e",
        f"dims={len(facts_rat)}x{len(atoms_rat)}",
        "target " + fmt_rat(target_rat),
    ]
    for index, fact in enumerate(facts_rat):
        lines.append(f"fact=f{index} " + fmt_rat(fact))
    path = tmpdir / "synthetic_rational_20.system"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    systems.append(
        {
            "name": "synthetic_rational_20",
            "path": path,
            "provenance": "formula-generated deterministic rational system (n=20, LCG coefficients with denominators 2..7)",
            "expected_lambda_sha256": None,
        }
    )
    return systems


def benchmark_system(
    tool: Path,
    system_path: Path,
    display_path: str,
    synthetic: bool,
    iterations: int,
    warmup: int,
) -> dict[str, object]:
    # Dimensions/nnz from a solve summary or bench JSON; use bench JSON itself.
    solvers = "auto,markowitz,bareiss,modular,dense,legacy"
    if synthetic and "sparse_120" in display_path:
        # Explicit Markowitz on the 120x120 stress system is intentionally
        # measured with one iteration (it is the slow comparison baseline).
        bench_iterations = 1
        bench_warmup = 0
    else:
        bench_iterations = iterations
        bench_warmup = warmup
    bench_result = run(
        [
            str(tool),
            "bench",
            str(system_path),
            "--solvers",
            solvers,
            "--iterations",
            str(bench_iterations),
            "--warmup",
            str(bench_warmup),
            "--json",
        ],
        cwd=ROOT,
        timeout=600,
    )
    if bench_result.returncode != 0:
        raise SystemExit(
            f"bench failed for {display_path}: {bench_result.stdout}\n{bench_result.stderr}"
        )
    bench = json.loads(bench_result.stdout)

    equivalence: list[dict[str, object]] = []
    for solver in ("auto", "markowitz", "bareiss", "modular"):
        equiv = run(
            [str(tool), "equiv", str(system_path), "--solver", solver],
            cwd=ROOT,
            timeout=600,
        )
        entry: dict[str, object] = {
            "solver": solver,
            "returncode": equiv.returncode,
            "output": equiv.stdout.strip(),
        }
        if equiv.returncode == 0:
            entry["fields"] = parse_kv(equiv.stdout.split(" ", 1)[1] if " " in equiv.stdout else "")
        else:
            entry["stderr"] = equiv.stderr.strip()
        equivalence.append(entry)

    isolated_rss: dict[str, object] = {}
    for solver in ("auto", "markowitz", "bareiss", "modular", "dense"):
        with tempfile.NamedTemporaryFile(suffix=".cert", delete=False) as handle:
            cert_path = Path(handle.name)
        try:
            solved = run(
                [
                    str(tool),
                    "solve",
                    str(system_path),
                    "--solver",
                    solver,
                    "--out",
                    str(cert_path),
                ],
                cwd=ROOT,
                timeout=600,
            )
            if solved.returncode == 0:
                verified = run(
                    [str(tool), "verify", str(cert_path), "--system", str(system_path)],
                    cwd=ROOT,
                    timeout=600,
                )
                isolated_rss[solver] = {
                    "peak_rss_kb": parse_peak_rss(solved.stderr),
                    "verified": verified.returncode == 0,
                    "certificate_sha256": sha256_file(cert_path),
                }
            else:
                isolated_rss[solver] = {
                    "peak_rss_kb": None,
                    "verified": False,
                    "error": solved.stderr.strip(),
                }
        finally:
            cert_path.unlink(missing_ok=True)
    isolated_rss["legacy"] = {
        "peak_rss_kb": None,
        "reason": "legacy current-path finder is in-process only in `bench`; it is not exposed as an isolated CLI solve, so no isolated RSS is claimed",
    }

    return {
        "system": display_path,
        "sha256": sha256_file(system_path),
        "rows": bench["rows"],
        "cols": bench["cols"],
        "nnz": bench["nnz"],
        "in_process_bench": {
            "warmup": bench["warmup"],
            "iterations": bench["iterations"],
            "process_peak_rss_kb": bench["process_peak_rss_kb"],
            "results": bench["results"],
        },
        "equivalence_to_committed_path": equivalence,
        "isolated_cli_solve": isolated_rss,
        "honest_nulls": [
            "legacy isolated peak_rss_kb is null: legacy finder is only measured in-process",
        ],
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default=str(DEFAULT_OUT))
    parser.add_argument("--iterations", type=int, default=10)
    parser.add_argument("--warmup", type=int, default=1)
    args = parser.parse_args()

    rustc = shutil.which("rustc")
    if rustc is None:
        raise SystemExit("rustc not available")
    with tempfile.TemporaryDirectory(prefix="t1111611_") as tmp:
        tmpdir = Path(tmp)
        tool_bin = tmpdir / "sparse_linear_cert"
        compile_result = run(
            [rustc, "--edition=2021", "-O", str(TOOL), "-o", str(tool_bin)],
            cwd=ROOT,
            timeout=300,
        )
        if compile_result.returncode != 0:
            raise SystemExit(compile_result.stderr)
        native_bin = tmpdir / "native_arith_check"
        native_compile = run(
            [rustc, "--edition=2021", "-O", str(NATIVE_CHECK), "-o", str(native_bin)],
            cwd=ROOT,
            timeout=300,
        )
        if native_compile.returncode != 0:
            raise SystemExit(native_compile.stderr)
        native_digest = sha256_file(NATIVE_CHECK)

        systems: list[dict[str, object]] = []
        for rel in COMMITTED_FIXTURES:
            path = ROOT / rel
            if not path.is_file():
                raise SystemExit(f"missing committed fixture {rel}")
            systems.append(
                {
                    "name": path.stem,
                    "path": path,
                    "display": rel,
                    "synthetic": False,
                }
            )
        for entry in make_synthetic_systems(tmpdir):
            systems.append(
                {
                    "name": entry["name"],
                    "path": entry["path"],
                    "display": entry["name"] + ".system",
                    "synthetic": True,
                    "provenance": entry["provenance"],
                }
            )

        results: list[dict[str, object]] = []
        independent_checks: list[dict[str, object]] = []
        for entry in systems:
            display = str(entry["display"])
            synthetic = bool(entry["synthetic"])
            if synthetic and "sparse_120" in display:
                iterations = 1
                warmup = 0
            elif synthetic:
                iterations = 3
                warmup = 1
            else:
                iterations = args.iterations
                warmup = args.warmup
            result = benchmark_system(
                tool_bin,
                Path(entry["path"]),
                display,
                synthetic,
                iterations,
                warmup,
            )
            if "provenance" in entry:
                result["provenance"] = entry["provenance"]
            results.append(result)
            if not synthetic and native_compile.returncode == 0:
                with tempfile.NamedTemporaryFile(suffix=".cert", delete=False) as handle:
                    cert_path = Path(handle.name)
                try:
                    solved = run(
                        [
                            str(tool_bin),
                            "solve",
                            str(entry["path"]),
                            "--solver",
                            "auto",
                            "--out",
                            str(cert_path),
                        ],
                        cwd=ROOT,
                        timeout=600,
                    )
                    if solved.returncode == 0:
                        verified = run(
                            [str(native_bin), "verify", str(cert_path)],
                            cwd=ROOT,
                            timeout=60,
                        )
                        independent_checks.append(
                            {
                                "system": display,
                                "native_arith_check_returncode": verified.returncode,
                                "native_arith_check_stdout": verified.stdout.strip(),
                                "certificate_sha256": sha256_file(cert_path),
                            }
                        )
                finally:
                    cert_path.unlink(missing_ok=True)

    document = {
        "schema": "tekmerion.sparse-linear-benchmark/1",
        "task": "T11.116.11",
        "receipt": "XCII.733",
        "tool": "tools/sparse_linear_cert.rs",
        "tool_sha256": sha256_file(TOOL),
        "native_arith_check_path": "tools/native_arith_check.rs",
        "native_arith_check_sha256": native_digest,
        "measurement_note": (
            "in_process_bench timings are from the tool's own Instant-based bench subcommand "
            "with the stated warmup/iterations; isolated_cli_solve peak_rss_kb is VmHWM "
            "reported by a separate single-solve subprocess (includes process startup and "
            "input parsing).  No HOL/kernel timing is measured or claimed."
        ),
        "systems": results,
        "independent_native_checks": independent_checks,
    }
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(document, indent=2, sort_keys=False) + "\n", encoding="utf-8")
    print(f"wrote {out_path} ({out_path.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
