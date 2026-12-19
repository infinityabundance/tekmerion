#!/usr/bin/env python3
"""T11.109.1 (XCII.678): static reserve classification from public query shape.

Reads ONLY:
  * research/axis-a/sealed-reserve.json  (active reserve ids)
  * research/axis-a/coverage.csv        (arch, op, family metadata)
  * .bench/problems.json                (public task statement 'query' strings)

It never opens a human proof (`.bench/s2n-bignum/**/proofs/*.ml`, any `.ml`,
any `validation_proof_path`), never invokes emit/emit_x86/guard, and emits
nothing outside its own output file when `--write` is passed. An audit hook
refuses any open under `.bench/s2n-bignum` or ending in `.ml` so an accidental
proof read fails closed rather than succeeding.

Classification is from the public query string alone. The only in-scope class
for the currently frozen constructors is the fixed-width x86 de-Montgomery /
inverse_mod reduction shape

    bignum_from_memory (z,L) s = (inverse_mod p (2 EXP (64*L)) * a) MOD p

matching the registered fixed-width MontgomeryReduction constructor proven at
x86 demont p256/p384/p384_alt. Every other public shape (forward tomont,
constant cmul, variable-length emontredc with `val k`, modinv, curve group /
point / scalar operations, ML-KEM / ML-DSA post-quantum operations, or
unrecognised) is out of scope for the current frozen constructors.

Output: research/experiments/xcii678/reserve-classification.json (deterministic;
sorted rows, no timestamp).
"""

from __future__ import annotations

import argparse
import contextlib
import csv
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
RESERVE = ROOT / "research/axis-a/sealed-reserve.json"
COVERAGE = ROOT / "research/axis-a/coverage.csv"
PROBLEMS = ROOT / ".bench/problems.json"
OUT = Path(__file__).resolve().parent / "reserve-classification.json"

# Classes, in the order they are tested. The first match wins.
CLASS_FIXED_WIDTH_X86_DEMONT = "fixed_width_x86_demont_inverse_mod"
CLASS_FORWARD_MONT = "forward_montgomery_conversion"
CLASS_CONSTANT_CMUL = "constant_multiply_mod"
CLASS_VARLEN_MONTREDC = "variable_length_montgomery_reduction"
CLASS_MODINV = "modular_inverse"
CLASS_CURVE = "curve_group_point_scalar"
CLASS_PQ_MLKEM = "post_quantum_mlkem"
CLASS_PQ_MLDSA = "post_quantum_mldsa"
CLASS_OTHER = "other_unrecognised"

ALL_CLASSES = (
    CLASS_FIXED_WIDTH_X86_DEMONT,
    CLASS_FORWARD_MONT,
    CLASS_CONSTANT_CMUL,
    CLASS_VARLEN_MONTREDC,
    CLASS_MODINV,
    CLASS_CURVE,
    CLASS_PQ_MLKEM,
    CLASS_PQ_MLDSA,
    CLASS_OTHER,
)

IN_SCOPE_CLASSES = {CLASS_FIXED_WIDTH_X86_DEMONT}

SELECTION_RULE = (
    "Among active reserve ids classified in-scope for a frozen constructor by "
    "public query shape alone, take all sorted by task id, up to 4 targets; "
    "if none, do not spend."
)
MAX_TARGETS = 4

RE_DEMONT = re.compile(
    r"inverse_mod\s+(p_\d+)\s*\(\s*2\s+EXP\s+(\d+)\s*\)\s*\*\s*a\s*\)\s*MOD\s+(p_\d+)"
)
RE_WORDS = re.compile(r"bignum_from_memory\s*\(\s*z\s*,\s*(\d+)\s*\)")
RE_FORWARD_MONT = re.compile(
    r"\(\s*2\s+EXP\s+\d+\s*\*\s*[a-z][a-z0-9_]*\s*\)\s*MOD\s+p_\d+"
)
RE_CMUL = re.compile(
    r"\(\s*val\s+c\s*\*\s*[a-z][a-z0-9_]*\s*\)\s*MOD\s+p_\d+"
)
RE_VARLEN = re.compile(r"2\s+EXP\s*\(\s*64\s*\*\s*val\s+k\s*\)")
RE_MODINV = re.compile(r"coprime\s*\(\s*a\s*,\s*b\s*\)")
RE_CURVE = re.compile(
    r"\b(group_mul|group_pow|group_carrier|represents_p\d+|represents2_p\d+|"
    r"affinepoint_p\d+|affinepointz_p\d+)\b"
)


_PROOF_GUARD_STATE = {"depth": 0, "violations": []}
_PROOF_GUARD_HOOK_INSTALLED = False


def _proof_open_hook(event: str, args: tuple) -> None:
    if event != "open" or _PROOF_GUARD_STATE["depth"] <= 0:
        return
    path = args[0]
    if not isinstance(path, (str, bytes, Path)):
        return
    text = path.decode("utf-8", "replace") if isinstance(path, bytes) else str(path)
    normalized = text.replace("\\", "/")
    if "/proofs/" in normalized or normalized.endswith(".ml") or "/.bench/s2n-bignum" in normalized:
        _PROOF_GUARD_STATE["violations"].append(normalized)
        raise PermissionError(f"classify_reserve: forbidden path open: {text}")


def _ensure_proof_open_hook() -> None:
    global _PROOF_GUARD_HOOK_INSTALLED
    if not _PROOF_GUARD_HOOK_INSTALLED:
        sys.addaudithook(_proof_open_hook)
        _PROOF_GUARD_HOOK_INSTALLED = True


def install_proof_open_guard() -> list[str]:
    """Fail closed if anything opens a proof or the benchmark object tree."""
    _ensure_proof_open_hook()
    _PROOF_GUARD_STATE["depth"] += 1
    return _PROOF_GUARD_STATE["violations"]


@contextlib.contextmanager
def proof_open_guard_scope():
    """Enable the proof-open guard only for the enclosed classification."""
    _ensure_proof_open_hook()
    _PROOF_GUARD_STATE["depth"] += 1
    try:
        yield _PROOF_GUARD_STATE["violations"]
    finally:
        _PROOF_GUARD_STATE["depth"] -= 1


def classify_query(arch: str, query: str) -> tuple[str, str]:
    """Return (query_shape_class, reason) from the public query string alone."""
    match = RE_DEMONT.search(query)
    if match:
        p_mod, exponent, p_out = match.group(1), int(match.group(2)), match.group(3)
        words_match = RE_WORDS.search(query)
        words = int(words_match.group(1)) if words_match else None
        expected = 64 * words if words is not None else None
        if p_mod == p_out and words is not None and exponent == expected:
            if arch == "x86":
                return (
                    CLASS_FIXED_WIDTH_X86_DEMONT,
                    "x86 fixed-width de-Montgomery shape "
                    f"(inverse_mod {p_mod} (2 EXP {exponent}) * a) MOD {p_out} "
                    f"at word count L={words}, exponent 64*L={expected}; "
                    "matches the registered fixed-width MontgomeryReduction constructor",
                )
            return (
                CLASS_FIXED_WIDTH_X86_DEMONT,
                "de-Montgomery inverse_mod shape but arch is not x86; the "
                "registered fixed-width constructor is x86-only, so out of scope",
            )
        return (
            CLASS_OTHER,
            f"inverse_mod shape but modulus/exponent/word count disagree "
            f"(p={p_mod}, out={p_out}, exponent={exponent}, words={words})",
        )

    if RE_FORWARD_MONT.search(query):
        return (
            CLASS_FORWARD_MONT,
            "forward Montgomery conversion shape (2 EXP N * a) MOD p; "
            "no frozen tomont constructor — out of scope",
        )
    if RE_CMUL.search(query):
        return (
            CLASS_CONSTANT_CMUL,
            "constant multiply-mod shape (val c * a) MOD p; the cmul route is "
            "not a frozen fixed-width de-Montgomery constructor — out of scope",
        )
    if RE_VARLEN.search(query) or ("val k" in query and "MOD" in query and "EMONTREDC" in query.upper()):
        return (
            CLASS_VARLEN_MONTREDC,
            "variable-length Montgomery reduction shape (val k / 2 EXP (64 * val k)); "
            "no frozen variable-length constructor — out of scope",
        )
    if RE_MODINV.search(query):
        return (
            CLASS_MODINV,
            "modular inverse shape (coprime(a,b) and a*z == 1 mod b); "
            "no frozen modular-inverse constructor — out of scope",
        )
    if RE_CURVE.search(query):
        return (
            CLASS_CURVE,
            "curve group/point/scalar operation shape (group_mul/group_pow/"
            "represents_pN); no frozen curve constructor — out of scope",
        )
    low = query.lower()
    if "mldsa" in low:
        return (
            CLASS_PQ_MLDSA,
            "post-quantum ML-DSA shape (NTT/reduce/pointwise-accumulate); "
            "no frozen lattice constructor — out of scope",
        )
    if "mlkem" in low or "num_of_wordlist" in low:
        return (
            CLASS_PQ_MLKEM,
            "post-quantum ML-KEM shape (NTT/basemul/tobytes/unpack/wordlist); "
            "no frozen lattice constructor — out of scope",
        )
    return (
        CLASS_OTHER,
        "public query shape not recognised by any registered frozen constructor",
    )


def build_classification(
    reserve_path: Path = RESERVE, reserve_record_path: str | None = None
) -> dict:
    reserve_raw = reserve_path.read_bytes()
    reserve = json.loads(reserve_raw.decode("utf-8"))
    tasks = reserve["tasks"]
    if tasks != sorted(tasks):
        raise SystemExit("reserve task list is not sorted")
    if reserve_record_path is None:
        try:
            reserve_record_path = reserve_path.resolve().relative_to(ROOT.resolve()).as_posix()
        except ValueError:
            reserve_record_path = str(reserve_path)

    with COVERAGE.open(encoding="utf-8", newline="") as handle:
        coverage = {row["task"]: row for row in csv.DictReader(handle)}

    problems_raw = PROBLEMS.read_bytes()
    problems = json.loads(problems_raw.decode("utf-8"))

    rows: list[dict] = []
    for task in tasks:
        meta = coverage.get(task)
        if meta is None:
            raise SystemExit(f"coverage metadata missing for {task}")
        entry = problems.get(task)
        if not isinstance(entry, dict) or not isinstance(entry.get("query"), str):
            raise SystemExit(f"public query missing in problems.json for {task}")
        query = entry["query"]
        arch = meta["arch"]
        shape_class, reason = classify_query(arch, query)
        in_scope = shape_class in IN_SCOPE_CLASSES and arch == "x86"
        excerpt = ""
        match = RE_DEMONT.search(query)
        if match:
            start = query.rfind("\n", 0, match.start()) + 1
            end = query.find("\n", match.end())
            if end == -1:
                end = len(query)
            excerpt = query[start:end].strip()
        else:
            for candidate in RE_FORWARD_MONT, RE_CMUL, RE_VARLEN, RE_MODINV, RE_CURVE:
                found = candidate.search(query)
                if found:
                    start = query.rfind("\n", 0, found.start()) + 1
                    end = query.find("\n", found.end())
                    if end == -1:
                        end = len(query)
                    excerpt = query[start:end].strip()
                    break
        rows.append(
            {
                "task": task,
                "arch": arch,
                "op": meta["op"],
                "family": meta["family"],
                "query_shape_class": shape_class,
                "in_scope": in_scope,
                "reason": reason,
                "query_sha256": hashlib.sha256(query.encode("utf-8")).hexdigest(),
                "query_bytes": len(query.encode("utf-8")),
                "query_excerpt": excerpt,
                "query_excerpt_sha256": hashlib.sha256(excerpt.encode("utf-8")).hexdigest(),
            }
        )

    counts_by_class: dict[str, int] = {}
    for row in rows:
        counts_by_class[row["query_shape_class"]] = counts_by_class.get(row["query_shape_class"], 0) + 1
    in_scope_ids = sorted(row["task"] for row in rows if row["in_scope"])
    selected_ids = in_scope_ids[:MAX_TARGETS]

    return {
        "schema": "tekmerion.xcii678.reserve-classification/v1",
        "generated_by": "research/experiments/xcii678/classify_reserve.py",
        "method": (
            "Static classification from public query shape alone: active reserve ids "
            "from research/axis-a/sealed-reserve.json, metadata (arch, op, family) from "
            "research/axis-a/coverage.csv, and public statements from the 'query' field "
            "of .bench/problems.json. No human proof file was opened or read; no "
            "emission/guard/emit tool was invoked."
        ),
        "reserve": {
            "path": reserve_record_path,
            "file_sha256": hashlib.sha256(reserve_raw).hexdigest(),
            "size": reserve["size"],
            "task_list_sha256": reserve["sha256"],
        },
        "problems": {
            "path": ".bench/problems.json",
            "file_sha256": hashlib.sha256(problems_raw).hexdigest(),
        },
        "coverage": {
            "path": "research/axis-a/coverage.csv",
            "file_sha256": hashlib.sha256(COVERAGE.read_bytes()).hexdigest(),
        },
        "classes": list(ALL_CLASSES),
        "in_scope_classes": sorted(IN_SCOPE_CLASSES),
        "counts": {
            "total": len(rows),
            "in_scope": len(in_scope_ids),
            "out_of_scope": len(rows) - len(in_scope_ids),
            "by_class": dict(sorted(counts_by_class.items())),
        },
        "selection_rule": SELECTION_RULE,
        "max_targets": MAX_TARGETS,
        "in_scope_ids_sorted": in_scope_ids,
        "selected_ids": selected_ids,
        "rows": rows,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="write reserve-classification.json")
    parser.add_argument("--out", default=str(OUT), help="output path")
    parser.add_argument(
        "--reserve",
        default=str(RESERVE),
        help="reserve JSON to classify (after the reserve2 spend, the pre-spend 36-task "
        "snapshot is research/axis-a/sealed-reserve-v2.json)",
    )
    parser.add_argument(
        "--record-reserve-path",
        default=None,
        help="path label to record in the output (default: --reserve as repo-relative)",
    )
    args = parser.parse_args(argv)

    with proof_open_guard_scope():
        document = build_classification(
            reserve_path=Path(args.reserve),
            reserve_record_path=args.record_reserve_path,
        )
    text = json.dumps(document, indent=2, sort_keys=True) + "\n"
    if args.write:
        destination = Path(args.out)
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(text, encoding="utf-8")
        print(f"wrote {destination.resolve().relative_to(ROOT.resolve()).as_posix()}")
    print("counts total={} in_scope={} out_of_scope={}".format(
        document["counts"]["total"],
        document["counts"]["in_scope"],
        document["counts"]["out_of_scope"],
    ))
    for name in sorted(document["counts"]["by_class"]):
        print(f"class {name} count={document['counts']['by_class'][name]}")
    print("in_scope_ids_sorted " + ",".join(document["in_scope_ids_sorted"]))
    print("selected_ids " + ",".join(document["selected_ids"]))
    print("classification_sha256 " + hashlib.sha256(text.encode("utf-8")).hexdigest())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
