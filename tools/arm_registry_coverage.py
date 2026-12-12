#!/usr/bin/env python3
"""ARM operation-registry coverage (T11.91.2).

The ARM emitter admits a task id only if its operation token is in the registry
(`BIGNUM_OPS` plus the ARM-scoped sealed-census lists) consulted by `op_of` in
`src/tools/emit.rs`.  A task whose token is absent is refused at the registry
stage and never reaches structural analysis.

This tool reads the registry lists **from the Rust source** (never a hand-typed
copy), classifies every ARM row of the 898-row Axis A ledger
(`research/axis-a/coverage.csv`) by the same grammar `op_of` implements, and
marks the sealed refusal-census tasks.  It writes:

  * `research/axis-a/arm-registry-coverage.json` -- per-row detail + counts;
  * `research/axis-a/arm-registry-coverage.md`   -- the human table.

It makes no proof claim: `recognised` means the task id is admitted to the
emitter, not that a close exists and certainly not that a theorem was checked.

Usage:
    tools/arm_registry_coverage.py
    tools/arm_registry_coverage.py --registry-source /tmp/emit_before.rs
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
from pathlib import Path

PROTOCOL = "tekmerion-arm-registry-coverage"
VERSION = 1

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CSV = ROOT / "research" / "axis-a" / "coverage.csv"
DEFAULT_CENSUS = (
    ROOT / "research" / "sealed" / "population2" / "sealed-refusals-sealedguard2.json"
)
DEFAULT_REGISTRY = ROOT / "src" / "tools" / "emit.rs"
DEFAULT_JSON = ROOT / "research" / "axis-a" / "arm-registry-coverage.json"
DEFAULT_MD = ROOT / "research" / "axis-a" / "arm-registry-coverage.md"

# `const NAME: &[&str] = &[ ... ];`
CONST_RE = re.compile(
    r"const\s+([A-Z][A-Z0-9_]*)\s*:\s*&\[&str\]\s*=\s*&\[(.*?)\];", re.S
)
STRING_RE = re.compile(r'"([^"]*)"')

REGISTRY_NAMES = ("BIGNUM_OPS", "ARM_BIGNUM_OPS", "ARM_STEM_OPS")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def read_registry(source: Path) -> dict[str, list[str]]:
    """Parse the registry `&[&str]` constants out of the Rust source."""
    text = source.read_text(encoding="utf-8")
    found: dict[str, list[str]] = {}
    for match in CONST_RE.finditer(text):
        name = match.group(1)
        if name in REGISTRY_NAMES:
            found[name] = STRING_RE.findall(match.group(2))
    for name in REGISTRY_NAMES:
        found.setdefault(name, [])
    return found


def boundary(rest: str, op: str) -> bool:
    """`op_of`'s rule: the token is followed by `_` (a family) or `.` (the id)."""
    if not rest.startswith(op):
        return False
    return rest[len(op) : len(op) + 1] in ("_", ".")


def classify(task: str, registry: dict[str, list[str]]) -> tuple[str | None, str | None]:
    """Mirror `op_of`.  Return (registry_token, where) or (None, None)."""
    if ".word_" in task:
        return "word", "word"
    is_arm = task.startswith("arm.")
    at = task.find("bignum_")
    if at >= 0:
        rest = task[at + len("bignum_") :]
        for op in registry["BIGNUM_OPS"]:
            if boundary(rest, op):
                return op, "bignum_ops"
        if is_arm:
            for op in registry["ARM_BIGNUM_OPS"]:
                if boundary(rest, op):
                    return op, "arm_bignum_ops"
        return None, None
    if is_arm:
        after = task[len("arm.") :]
        base = after.split(".", 1)[0]
        for op in registry["ARM_STEM_OPS"]:
            if base == op or (base.startswith(op) and base[len(op) : len(op) + 1] == "_"):
                return op, "arm_stem_ops"
    return None, None


def candidate_token(task: str) -> str:
    """The token a missing row would have to register.

    A `bignum_<op>_<family>` id needs the leading `<op>`; a bare-stem id
    (`edwards25519_decode`, `p256_montjadd`) needs its whole stem, because that
    is the unit the stem registry matches.
    """
    _, _, rest = task.partition(".")
    stem = rest.split(".", 1)[0]
    if stem.startswith("bignum_"):
        return re.split(r"[_.]", stem[len("bignum_") :], maxsplit=1)[0]
    return stem


def csv_rows(path: Path) -> list[dict[str, str]]:
    with path.open(newline="", encoding="utf-8") as handle:
        reader = csv.DictReader(handle)
        return list(reader)


def build_report(csv_path: Path, registry_path: Path, census_path: Path) -> dict:
    registry = read_registry(registry_path)
    rows = [r for r in csv_rows(csv_path) if r["arch"] == "arm"]

    census: dict[str, dict] = {}
    if census_path.is_file():
        data = json.loads(census_path.read_text(encoding="utf-8"))
        for entry in data.get("tasks", []):
            if entry.get("arch") == "arm":
                census[entry["task"]] = entry

    detail: list[dict] = []
    by_csv_op: dict[str, int] = {}
    by_family: dict[str, int] = {}
    by_registry_op: dict[str, int] = {}
    missing_by_token: dict[str, int] = {}

    for row in sorted(rows, key=lambda r: r["task"]):
        task = row["task"]
        token, where = classify(task, registry)
        registered = token is not None
        cand = candidate_token(task)
        by_csv_op[row["op"]] = by_csv_op.get(row["op"], 0) + 1
        by_family[row["family"]] = by_family.get(row["family"], 0) + 1
        if registered:
            by_registry_op[token] = by_registry_op.get(token, 0) + 1
        else:
            missing_by_token[cand] = missing_by_token.get(cand, 0) + 1
        entry = {
            "task": task,
            "op": row["op"],
            "family": row["family"],
            "status": row["status"],
            "registered": registered,
            "registry_token": token,
            "registry_list": where,
            "candidate_token": cand,
            "in_census": task in census,
        }
        if task in census:
            entry["census_stage"] = census[task].get("stage", "")
            entry["census_reason"] = census[task].get("reason", "")
        detail.append(entry)

    recognised = sum(1 for r in detail if r["registered"])
    total = len(detail)
    census_rows = [r for r in detail if r["in_census"]]
    census_recognised = sum(1 for r in census_rows if r["registered"])
    census_missing = sorted(
        {r["candidate_token"] for r in census_rows if not r["registered"]}
    )

    return {
        "protocol": PROTOCOL,
        "version": VERSION,
        "generated_by": "tools/arm_registry_coverage.py",
        "sources": {
            "coverage_csv": str(csv_path.relative_to(ROOT)),
            "coverage_csv_sha256": sha256_file(csv_path),
            "registry_source": str(registry_path.relative_to(ROOT))
            if registry_path.is_relative_to(ROOT)
            else str(registry_path),
            "registry_source_sha256": sha256_file(registry_path),
            "census": str(census_path.relative_to(ROOT))
            if census_path.is_relative_to(ROOT)
            else str(census_path),
            "census_sha256": sha256_file(census_path) if census_path.is_file() else "",
        },
        "registry": {
            "bignum_ops": registry["BIGNUM_OPS"],
            "arm_bignum_ops": registry["ARM_BIGNUM_OPS"],
            "arm_stem_ops": registry["ARM_STEM_OPS"],
        },
        "summary": {
            "arm_rows": total,
            "recognised": recognised,
            "missing": total - recognised,
            "by_csv_op": dict(sorted(by_csv_op.items())),
            "by_registry_op": dict(sorted(by_registry_op.items())),
            "by_family": dict(sorted(by_family.items())),
            "missing_op_tokens": sorted(missing_by_token),
            "missing_by_op": dict(sorted(missing_by_token.items())),
            "census_rows": len(census_rows),
            "census_recognised": census_recognised,
            "census_missing_op_tokens": census_missing,
        },
        "rows": detail,
    }


def render_md(report: dict) -> str:
    s = report["summary"]
    reg = report["registry"]
    lines: list[str] = []
    lines.append("# ARM operation-registry coverage (T11.91.2)")
    lines.append("")
    lines.append(
        "Generated by `tools/arm_registry_coverage.py` from "
        "`research/axis-a/coverage.csv` and the registry lists read from "
        "`src/tools/emit.rs`. `recognised` means the task id is admitted to the "
        "emitter's operation registry; it does **not** mean a close exists or "
        "that any theorem was checked."
    )
    lines.append("")
    lines.append(f"- ARM rows: **{s['arm_rows']}**")
    lines.append(f"- Recognised: **{s['recognised']}/{s['arm_rows']}**")
    lines.append(f"- Missing: **{s['missing']}**")
    lines.append(
        f"- Sealed census rows recognised: **{s['census_recognised']}/"
        f"{s['census_rows']}**"
    )
    lines.append("")
    lines.append("```")
    lines.append(f"arm_registry_recognised {s['recognised']}/{s['arm_rows']}")
    lines.append("arm_missing_op_tokens: " + json.dumps(s["missing_op_tokens"]))
    lines.append(
        "census_registry_recognised {}/{}".format(
            s["census_recognised"], s["census_rows"]
        )
    )
    lines.append(
        "census_missing_op_tokens: " + json.dumps(s["census_missing_op_tokens"])
    )
    lines.append("```")
    lines.append("")
    lines.append("## Registry source")
    lines.append("")
    lines.append("| list | tokens |")
    lines.append("| --- | --- |")
    for key in ("bignum_ops", "arm_bignum_ops", "arm_stem_ops"):
        lines.append(
            "| `{}` | {} |".format(key, ", ".join(f"`{t}`" for t in reg[key]))
        )
    lines.append("")
    lines.append("## Recognised rows by registry token")
    lines.append("")
    lines.append("| token | rows |")
    lines.append("| --- | --- |")
    for token, count in s["by_registry_op"].items():
        lines.append(f"| `{token}` | {count} |")
    lines.append("")
    lines.append("## All ARM rows by ledger op")
    lines.append("")
    lines.append("| op | rows |")
    lines.append("| --- | --- |")
    for op, count in s["by_csv_op"].items():
        lines.append(f"| `{op}` | {count} |")
    lines.append("")
    lines.append("## Missing (unregistered) tokens")
    lines.append("")
    lines.append("| candidate token | rows |")
    lines.append("| --- | --- |")
    for token, count in s["missing_by_op"].items():
        lines.append(f"| `{token}` | {count} |")
    lines.append("")
    lines.append("## Sealed refusal-census tasks")
    lines.append("")
    lines.append("| task | ledger op | census stage | registered | registry token |")
    lines.append("| --- | --- | --- | --- | --- |")
    for row in report["rows"]:
        if not row["in_census"]:
            continue
        lines.append(
            "| `{}` | `{}` | {} | {} | {} |".format(
                row["task"],
                row["op"],
                row["census_stage"],
                "yes" if row["registered"] else "no",
                f"`{row['registry_token']}`" if row["registry_token"] else "—",
            )
        )
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--coverage-csv", type=Path, default=DEFAULT_CSV)
    parser.add_argument("--registry-source", type=Path, default=DEFAULT_REGISTRY)
    parser.add_argument("--census", type=Path, default=DEFAULT_CENSUS)
    parser.add_argument("--json", type=Path, default=DEFAULT_JSON)
    parser.add_argument("--md", type=Path, default=DEFAULT_MD)
    args = parser.parse_args()

    report = build_report(args.coverage_csv, args.registry_source, args.census)
    args.json.parent.mkdir(parents=True, exist_ok=True)
    args.json.write_text(json.dumps(report, indent=2, sort_keys=False) + "\n")
    args.md.write_text(render_md(report))

    s = report["summary"]
    print(f"arm_registry_recognised {s['recognised']}/{s['arm_rows']}")
    print("arm_missing_op_tokens: " + json.dumps(s["missing_op_tokens"]))
    print(
        "census_registry_recognised {}/{}".format(
            s["census_recognised"], s["census_rows"]
        )
    )
    print("census_missing_op_tokens: " + json.dumps(s["census_missing_op_tokens"]))
    print(f"wrote {args.json}")
    print(f"wrote {args.md}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
