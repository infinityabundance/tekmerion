#!/usr/bin/env python3
"""Select 12 sealed-pilot targets from the Axis A ledger (XCII.218 / T11.42.3).

The pilot needs targets that nobody on the team has read.  Local evidence cannot
prove that no one has read a routine, so this tool only narrows the pool: it
excludes the ops Tekmerion has already worked on and every op the receipts name,
then picks a deterministic cross-architecture sample from what remains.

Inputs
------
* ``research/axis-a/coverage.csv`` -- the 898-row Axis A ledger
  (``task,arch,op,family,status,solver,provenance,construction``).
* ``research/receipts/`` -- the receipts are used, as text only, to derive the
  "touched" op set and a per-op receipt-mention count.  The selection record
  (`research/receipts/xcii218-sealed-targets.md`) is excluded: it describes the
  sealed targets, so reading it as prior work would make the touched set
  self-referential and the manifest irreproducible.
* ``.bench/s2n-bignum/`` -- the local upstream tree.  A target is admissible only
  if its object (``<arch>/**/<basename>.o``) exists locally.  The upstream
  ``<arch>/proofs/<basename>.ml`` is hashed if present; its content is never
  inspected.

Selection rule
--------------
A row is a *candidate* when

    status != "official_accepted"
      and op not in touched_ops
      and a local object exists.

Then choose 6 ARM + 6 x86 with at least 6 distinct ops and no two rows sharing
an (op, family) pair.  Groups are ordered by

    (group has no canonical task, receipt_mentions(op), op, family)

where *canonical* means the task suffix does not start with ``LOCAL_`` and does
not contain ``_UNOPT_``.  Within a group and architecture the first row is chosen
by ``(not canonical, task)``.  The chosen rows are emitted sorted by task id.

Output
------
``research/sealed/targets.json`` (or ``--out``).  The file is byte-identical
across runs: every list is sorted and no timestamp is written.

Exit status is non-zero if a 6/6 selection cannot be made, so a shrunken pool is
reported rather than silently widened.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
COVERAGE = REPO / "research/axis-a/coverage.csv"
RECEIPTS = REPO / "research/receipts"
OBJECT_ROOT = REPO / ".bench/s2n-bignum"
DEFAULT_OUT = REPO / "research/sealed/targets.json"

# The selection receipt describes the sealed targets.  Reading it back as
# "prior work" would make the touched set self-referential: every selected op
# would become touched, so the manifest could never be reproduced.  It is a
# record of the selection, not evidence that anyone read a human proof, so it is
# excluded from the touched-set derivation.  Historical receipts are not.
SELECTION_RECEIPT = "research/receipts/xcii218-sealed-targets.md"

N_PER_ARCH = 6
MIN_DISTINCT_OPS = 6

ALNUM_TOKEN = re.compile(r"[A-Za-z0-9]+")
IDENT_TOKEN = re.compile(r"[A-Za-z0-9_]+")
TASK_REF = re.compile(r"(?:arm|x86)\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_rows() -> list[dict[str, str]]:
    with open(COVERAGE, newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle))


def load_receipts() -> list[dict[str, object]]:
    """Read every receipt as text; keep token sets, never expose the prose."""
    receipts = []
    paths = sorted(p for p in RECEIPTS.rglob("*") if p.is_file())
    for path in paths:
        if path.relative_to(REPO).as_posix() == SELECTION_RECEIPT:
            continue
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        alnum = {token.lower() for token in ALNUM_TOKEN.findall(text)}
        ident = {token.lower() for token in IDENT_TOKEN.findall(text)}
        name_alnum = {token.lower() for token in ALNUM_TOKEN.findall(path.name)}
        name_ident = {token.lower() for token in IDENT_TOKEN.findall(path.name)}
        receipts.append(
            {
                "path": path.relative_to(REPO).as_posix(),
                "alnum": alnum,
                "ident": ident,
                "name_alnum": name_alnum,
                "name_ident": name_ident,
                "task_refs": set(TASK_REF.findall(text)),
            }
        )
    return receipts


def derive_touched(rows: list[dict[str, str]], receipts: list[dict[str, object]]) -> set[str]:
    """The ops Tekmerion has already worked on, derived from the repository.

    Four sources, all deterministic:

    1. a coverage row with any of ``solver``/``provenance``/``construction`` set
       (these are the 253 retrospective answers);
    2. a coverage task id that appears in a receipt;
    3. a coverage object basename that appears as a whole identifier token in a
       receipt (``bignum_add`` matches ``bignum_add.ml`` but not ``bignum_add_p256``
       because ``_`` is part of the identifier);
    4. an op token that appears as a whole identifier token in a receipt filename
       (e.g. ``xcii18-official-eval-amontmul.csv`` names ``amontmul``).
    """
    content_ident: set[str] = set()
    name_ident: set[str] = set()
    referenced_tasks: set[str] = set()
    for receipt in receipts:
        content_ident |= receipt["ident"]  # type: ignore[operator]
        name_ident |= receipt["name_ident"]  # type: ignore[operator]
        referenced_tasks |= receipt["task_refs"]  # type: ignore[operator]

    touched: set[str] = set()
    base_to_ops: dict[str, set[str]] = defaultdict(set)
    for row in rows:
        op = row["op"]
        if row["solver"] or row["provenance"] or row["construction"]:
            touched.add(op)
        if row["task"] in referenced_tasks:
            touched.add(op)
        base_to_ops[row["task"].split(".")[1]].add(op)

    for base, ops in base_to_ops.items():
        if base.lower() in content_ident:
            touched |= ops

    for op in {row["op"] for row in rows}:
        if op.lower() in name_ident:
            touched.add(op)

    return touched


def receipt_mentions(op: str, receipts: list[dict[str, object]]) -> int:
    """Number of receipt files naming ``op`` as an alphanumeric token.

    ``_`` is a boundary here, so ``bignum_inv_p256`` counts as a mention of
    ``inv``.  This is an ordering preference only; it is never used to admit or
    reject a row.
    """
    needle = op.lower()
    count = 0
    for receipt in receipts:
        if (
            needle in receipt["alnum"]  # type: ignore[operator]
            or needle in receipt["name_alnum"]  # type: ignore[operator]
        ):
            count += 1
    return count


def is_canonical(row: dict[str, str]) -> bool:
    suffix = row["task"].split(".")[2]
    return not (suffix.startswith("LOCAL_") or "_UNOPT_" in suffix)


def resolve_object(arch: str, base: str) -> Path | None:
    """Pick the local object deterministically (prefer the non-``unopt`` copy)."""
    hits = sorted(
        (OBJECT_ROOT / arch).glob(f"**/{base}.o"),
        key=lambda p: (p.as_posix().count("/unopt/"), len(p.as_posix()), p.as_posix()),
    )
    return hits[0] if hits else None


def resolve_spec(arch: str, base: str) -> Path | None:
    direct = OBJECT_ROOT / arch / "proofs" / f"{base}.ml"
    if direct.is_file():
        return direct
    hits = sorted((OBJECT_ROOT / arch / "proofs").glob(f"**/{base}.ml"))
    return hits[0] if hits else None


def rel(path: Path | None) -> str | None:
    return path.relative_to(REPO).as_posix() if path is not None else None


def select(
    rows: list[dict[str, str]], touched: set[str], receipts: list[dict[str, object]]
) -> tuple[list[dict[str, object]], list[dict[str, object]], int, int, int]:
    candidates: list[dict[str, object]] = []
    for row in rows:
        if row["status"] == "official_accepted":
            continue
        if row["op"] in touched:
            continue
        base = row["task"].split(".")[1]
        obj = resolve_object(row["arch"], base)
        if obj is None:
            continue
        spec = resolve_spec(row["arch"], base)
        candidates.append(
            {
                "task": row["task"],
                "arch": row["arch"],
                "op": row["op"],
                "family": row["family"],
                "object": obj,
                "spec": spec,
                "canonical": is_canonical(row),
            }
        )

    groups: dict[tuple[str, str], dict[str, list[dict[str, object]]]] = defaultdict(
        lambda: {"arm": [], "x86": []}
    )
    for candidate in candidates:
        groups[(str(candidate["op"]), str(candidate["family"]))][str(candidate["arch"])].append(
            candidate
        )
    for group in groups.values():
        for arch in ("arm", "x86"):
            group[arch].sort(key=lambda c: (not bool(c["canonical"]), str(c["task"])))

    def group_is_canonical(key: tuple[str, str]) -> bool:
        return any(bool(c["canonical"]) for arch in ("arm", "x86") for c in groups[key][arch])

    order = sorted(
        groups,
        key=lambda key: (
            not group_is_canonical(key),
            receipt_mentions(key[0], receipts),
            key[0],
            key[1],
        ),
    )

    selected_arm: list[dict[str, object]] = []
    selected_x86: list[dict[str, object]] = []
    for key in order:
        if len(selected_arm) == N_PER_ARCH and len(selected_x86) == N_PER_ARCH:
            break
        can_arm = len(selected_arm) < N_PER_ARCH and bool(groups[key]["arm"])
        can_x86 = len(selected_x86) < N_PER_ARCH and bool(groups[key]["x86"])
        if not can_arm and not can_x86:
            continue
        if can_arm and can_x86:
            pick = "arm" if len(selected_arm) <= len(selected_x86) else "x86"
        elif can_arm:
            pick = "arm"
        else:
            pick = "x86"
        (selected_arm if pick == "arm" else selected_x86).append(groups[key][pick][0])

    selected = sorted(selected_arm + selected_x86, key=lambda c: str(c["task"]))
    candidate_count = len(candidates)
    candidate_arm = sum(1 for c in candidates if c["arch"] == "arm")
    candidate_x86 = candidate_count - candidate_arm
    return selected, candidates, candidate_count, candidate_arm, candidate_x86


def build_manifest(
    selected: list[dict[str, object]],
    candidates: list[dict[str, object]],
    touched: set[str],
    candidate_count: int,
    candidate_arm: int,
    candidate_x86: int,
    receipts: list[dict[str, object]],
) -> dict[str, object]:
    selected_tasks = {str(c["task"]) for c in selected}
    selected_keys = {(str(c["op"]), str(c["family"])) for c in selected}

    targets = []
    for candidate in selected:
        obj = candidate["object"]
        spec = candidate["spec"]
        assert isinstance(obj, Path)
        assert spec is None or isinstance(spec, Path)
        targets.append(
            {
                "task": candidate["task"],
                "arch": candidate["arch"],
                "op": candidate["op"],
                "family": candidate["family"],
                "object": rel(obj),
                "object_sha256": sha256_file(obj),
                "spec": rel(spec),
                "spec_sha256": sha256_file(spec) if spec is not None else None,
                "receipt_mentions": receipt_mentions(
                    str(candidate["op"]), receipts
                ),
                "excluded_reason": None,
            }
        )

    exclusions = []
    for candidate in sorted(candidates, key=lambda c: str(c["task"])):
        if str(candidate["task"]) in selected_tasks:
            continue
        key = (str(candidate["op"]), str(candidate["family"]))
        exclusions.append(
            {
                "task": candidate["task"],
                "arch": candidate["arch"],
                "op": candidate["op"],
                "family": candidate["family"],
                "excluded_reason": (
                    "duplicate_op_family" if key in selected_keys else "arch_quota_full"
                ),
            }
        )

    return {
        "generated_by": "tools/select_sealed_targets.py",
        "selection_rule": {
            "source": "research/axis-a/coverage.csv",
            "object_root": ".bench/s2n-bignum",
            "candidate": "status != 'official_accepted' AND op not in touched_ops AND local object exists",
            "per_arch": {"arm": N_PER_ARCH, "x86": N_PER_ARCH},
            "min_distinct_ops": MIN_DISTINCT_OPS,
            "unique_op_family": True,
            "preference": "group has a canonical task; then fewer receipt_mentions(op); then op; then family",
            "within_group": "first by (not canonical, task id)",
            "ordering": "targets sorted by task id",
            "touched_ops_rule": (
                "coverage rows with non-empty solver/provenance/construction, "
                "plus ops whose exact task id or object basename appears in research/receipts "
                "(excluding research/receipts/xcii218-sealed-targets.md, the selection record itself), "
                "plus ops whose token appears in a receipt filename"
            ),
            "receipt_mentions_rule": (
                "number of receipt files naming op as an alphanumeric token (case-insensitive); "
                "ordering preference only"
            ),
        },
        "touched_ops": sorted(touched),
        "candidate_count": candidate_count,
        "candidate_by_arch": {"arm": candidate_arm, "x86": candidate_x86},
        "targets": targets,
        "exclusions": exclusions,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        type=Path,
        default=DEFAULT_OUT,
        help=f"manifest path (default: {DEFAULT_OUT.relative_to(REPO)})",
    )
    args = parser.parse_args(argv)

    rows = load_rows()
    receipts = load_receipts()
    touched = derive_touched(rows, receipts)

    selected, candidates, candidate_count, candidate_arm, candidate_x86 = select(
        rows, touched, receipts
    )

    arm = sum(1 for c in selected if c["arch"] == "arm")
    x86 = len(selected) - arm
    ops = {str(c["op"]) for c in selected}
    families = {(str(c["op"]), str(c["family"])) for c in selected}

    if len(selected) != 2 * N_PER_ARCH or arm != N_PER_ARCH or x86 != N_PER_ARCH:
        print(
            f"select_sealed_targets: only {len(selected)} targets "
            f"(arm={arm}, x86={x86}); need {N_PER_ARCH}+{N_PER_ARCH}",
            file=sys.stderr,
        )
        return 2
    if len(ops) < MIN_DISTINCT_OPS:
        print(
            f"select_sealed_targets: only {len(ops)} distinct ops; "
            f"need at least {MIN_DISTINCT_OPS}",
            file=sys.stderr,
        )
        return 2
    if len(families) != len(selected):
        print("select_sealed_targets: duplicate (op, family) pair", file=sys.stderr)
        return 2

    manifest = build_manifest(
        selected, candidates, touched, candidate_count, candidate_arm, candidate_x86, receipts
    )
    text = json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=True) + "\n"

    out = args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(text, encoding="utf-8")

    print(
        f"selected {len(selected)} targets ({arm} arm + {x86} x86, "
        f"{len(ops)} distinct ops)"
    )
    print(
        f"candidates {candidate_count} (arm {candidate_arm}, x86 {candidate_x86}); "
        f"touched ops {len(touched)}"
    )
    print(f"manifest {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
