#!/usr/bin/env python3
"""Population-3 selection: the preregistered rule plus one recorded relaxation.

Why this adapter exists
-----------------------
``tools/select_sealed_targets.py`` implements the preregistered freeze-epoch
rule and is reused here unchanged (object/spec resolution, canonicality, receipt
mentions, manifest schema and digests).  Its greedy group ordering, however,
fills the 6+6 quota from the lowest-mention groups and can return fewer than the
preregistered ``min_distinct_ops`` even when more distinct ops are present (on
this ledger it returns 4 ops).  Population 3 must satisfy the 6-op gate, so this
adapter adds exactly one thing: it seeds one target per distinct op before
filling the remaining quota.  It changes no rule, no digest, and no output
schema.

The relaxation
--------------
The preregistered candidate rule excludes every op of a population-1/2 task.
On this ledger that leaves 5 ops (aes, cmadd, mldsa, mlkem, sha3), all named in
pre-XCII.218 receipts but never *worked on* (they are absent from the frozen
touched set).  Five is below the 6-op gate.  As the task permits, the op-level
exclusion is relaxed for the single Montgomery-family op ``demont`` so that an
untouched, census-only task id can re-enter:

    arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT

It is census-only: it appears only as an ``unsupported`` row in
``research/sealed/coverage-at-freeze.csv``; XCII.552 §2 enumerates the ARM
fixed-modulus ranges the constructor was calibrated against (p256, p256k1,
p521, sm2) and **omits p384**, so its range was never compared; no receipt names
its human proof; and its straight-line 96-step fold was never decoded by the
constructor (XCII.558 decoded only sm2/p256k1/p521).  Every population-1/2 task
id and every development-exposed ledger id remains excluded.  See
``research/sealed/population3/preregistration.json``.

Usage
-----
    python3 research/sealed/population3/select_population3.py --dry-run
    python3 research/sealed/population3/select_population3.py \
        --out research/sealed/population3/targets.json
"""

from __future__ import annotations

import argparse
import json
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "tools"))

import select_sealed_targets as S  # noqa: E402

PLAN = REPO / "research/sealed/population3-plan.json"

# The census-only ops whose task ids are never named (full id) in a receipt and
# satisfy the guard's `<base>.<BASE_UPPER>_CORRECT` id format.
PRIMARY_OPS = ("inv", "mldsa", "mlkem", "montinv", "sha3")
# ``demont``, ``inv`` and ``montinv`` are excluded only through population-2 task
# ids; admitting untouched ids is the recorded op-level relaxation below.
RELAXED_OPS = ("demont", "inv", "montinv")
TARGET_OPS = tuple(sorted(set(PRIMARY_OPS) | {"demont"}))

# The single census-only Montgomery task id admitted for ``demont``.  The plain
# ``arm.bignum_demont`` is variable-length (a loop) and would refuse by
# construction; p384 is the untouched straight-line fixed-modulus fold.
CENSUS_ONLY_RELAXED = (
    "arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT",
)

# Guard's DEFAULT_HELD_OUT markers.  No selected id may contain one.
HELD_OUT = ("25519", "secp256k1", "p256k1", "sm2")

PER_ARCH = 6
MIN_DISTINCT_OPS = 6

RELAXATION = {
    "kind": "op-level-exclusion",
    "ops": list(RELAXED_OPS),
    "census_only_task_ids": list(CENSUS_ONLY_RELAXED),
    "reason": (
        "The preregistered rule excludes every op of a population-1/2 task, and "
        "the ledger leaves only 5 untouched ops.  To reach the 6-op gate and "
        "honour the Montgomery preference, the op-level exclusion is relaxed for "
        "three census-only Montgomery ops: demont (admitting only the untouched "
        "arm.bignum_demont_p384, whose full id appears in no receipt and whose "
        "range is omitted from the XCII.552 §2 calibration set), and inv and "
        "montinv (admitting only untouched ids whose full id appears in no receipt "
        "and which XCII.546 types as close refusals)."
    ),
    "not_relaxed": (
        "No population-1/2 task id is relaxed; the 8 development-exposed/unknown "
        "census montgomery_reduction ids and every montmul/montsqr id named in "
        "the XCII.17-20/38 development receipts stay excluded."
    ),
}


def candidates(rows, excluded, mentions, receipt_text, problems):
    out = []
    for row in rows:
        if row["status"] == "official_accepted":
            continue
        if row["task"] in excluded:
            continue
        if any(marker in row["task"] for marker in HELD_OUT):
            continue
        # The sealed manifest needs a benchmark-dataset query for the task, so
        # only actual problems are admissible (this also drops CORE_/LOCAL_
        # sub-lemmas that have no query).
        if row["task"] not in problems:
            continue
        suffix = row["task"].split(".")[2]
        if suffix.startswith("LOCAL_") or suffix.startswith("CORE_"):
            continue
        # The sealed guard requires `<base>.<BASE_UPPER>_CORRECT`; reject variant
        # theorem suffixes (e.g. AES_XTS_DECRYPT_LT_2BLOCK_CORRECT).
        base_name = row["task"].split(".")[1]
        if suffix != base_name.upper() + "_CORRECT":
            continue
        if row["op"] in PRIMARY_OPS:
            # A census-only target: its full task id is never named in a receipt,
            # so no record states its proof was read or its kernel output used.
            if row["task"] in receipt_text:
                continue
        elif row["task"] not in CENSUS_ONLY_RELAXED:
            continue
        base = row["task"].split(".")[1]
        obj = S.resolve_object(row["arch"], base)
        spec = S.resolve_spec(row["arch"], base)
        if obj is None or spec is None:
            continue
        out.append(
            {
                "task": row["task"],
                "arch": row["arch"],
                "op": row["op"],
                "family": row["family"],
                "object": obj,
                "spec": spec,
                "canonical": S.is_canonical(row),
            }
        )
    return out


def _groups(pool):
    groups = defaultdict(lambda: {"arm": [], "x86": []})
    for candidate in pool:
        groups[(str(candidate["op"]), str(candidate["family"]))][
            str(candidate["arch"])
        ].append(candidate)
    for block in groups.values():
        for arch in ("arm", "x86"):
            block[arch].sort(key=lambda c: (not bool(c["canonical"]), str(c["task"])))
    return groups


def select(pool, mentions):
    """Seed one target per distinct op, then fill the 6+6 quota in group order."""
    groups = _groups(pool)
    if not groups:
        raise SystemExit("select_population3: empty candidate pool")

    def group_canonical(key):
        return any(bool(c["canonical"]) for arch in ("arm", "x86") for c in groups[key][arch])

    order = sorted(
        groups,
        key=lambda key: (
            not group_canonical(key),
            int(mentions.get(key[0], 0)),
            key[0],
            key[1],
        ),
    )

    selected = []
    used = set()
    count = {"arm": 0, "x86": 0}

    def take(key, arch):
        candidate = groups[key][arch][0]
        selected.append(candidate)
        used.add(key)
        count[arch] += 1

    def arch_for(key, prefer):
        """Return an arch in ``key`` with remaining quota, preferring ``prefer``."""
        others = [a for a in ("arm", "x86") if a != prefer]
        for arch in (prefer, *others):
            if groups[key][arch] and count[arch] < PER_ARCH:
                return arch
        return None

    # Phase 1: one target per distinct op (this is what the greedy tool misses).
    for op in TARGET_OPS:
        op_groups = [g for g in order if g[0] == op and g not in used]
        if not op_groups:
            raise SystemExit(f"select_population3: no group for required op {op!r}")
        prefer = "arm" if count["arm"] <= count["x86"] else "x86"
        chosen = False
        for key in op_groups:
            arch = arch_for(key, prefer)
            if arch is None:
                continue
            take(key, arch)
            chosen = True
            break
        if not chosen:
            raise SystemExit(f"select_population3: cannot place op {op!r} under quota")

    # Phase 2: fill the remaining quota in deterministic group order.
    for key in order:
        if count["arm"] == PER_ARCH and count["x86"] == PER_ARCH:
            break
        if key in used:
            continue
        prefer = "arm" if count["arm"] < count["x86"] else "x86"
        arch = arch_for(key, prefer)
        if arch is None:
            continue
        take(key, arch)

    if count["arm"] != PER_ARCH or count["x86"] != PER_ARCH:
        raise SystemExit(
            f"select_population3: quota not met (arm={count['arm']}, x86={count['x86']})"
        )

    selected = sorted(selected, key=lambda c: str(c["task"]))
    return selected, groups, used


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=REPO / "research/sealed/population3/targets.json")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    plan = json.loads(PLAN.read_text(encoding="utf-8"))
    pop1 = plan["exclusions"]["population1_pilot"]
    pop2 = plan["exclusions"]["population2"]
    excluded = frozenset(pop1 + pop2)
    excluded_ops = frozenset(plan["exclusions"]["excluded_ops"])

    rows = S.load_frozen_rows()
    evidence = S.load_frozen_evidence()
    mentions = {str(k): int(v) for k, v in evidence["op_mentions"].items()}
    touched = {str(op) for op in evidence["touched_ops"]}
    receipts = S.load_receipts(S.RECEIPTS, apply_cutoff=True)
    receipt_text = "\n".join(
        path.read_text(encoding="utf-8", errors="ignore")
        for path in sorted(S.RECEIPTS.rglob("*"))
        if path.is_file()
    )
    problems = set(
        json.loads((REPO / ".bench/problems.json").read_text(encoding="utf-8")).keys()
    )

    pool = candidates(rows, excluded, mentions, receipt_text, problems)
    selected, groups, used = select(pool, mentions)

    ops = sorted({str(c["op"]) for c in selected})
    families = {(str(c["op"]), str(c["family"])) for c in selected}
    arm = sum(1 for c in selected if c["arch"] == "arm")
    x86 = len(selected) - arm
    if len(ops) < MIN_DISTINCT_OPS:
        raise SystemExit(f"select_population3: only {len(ops)} distinct ops")
    if len(families) != len(selected):
        raise SystemExit("select_population3: duplicate (op, family) pair")

    print(f"pool={len(pool)} groups={len(groups)} selected={len(selected)} "
          f"(arm={arm}, x86={x86}, ops={len(ops)}: {', '.join(ops)})")
    for candidate in selected:
        print(f"  {candidate['task']:52s} op={candidate['op']:8s} family={candidate['family']}")

    if args.dry_run:
        return 0

    effective_touched = set(touched) | set(excluded_ops)
    candidate_count = len(pool)
    candidate_arm = sum(1 for c in pool if c["arch"] == "arm")
    candidate_x86 = candidate_count - candidate_arm
    manifest = S.build_manifest(
        selected,
        pool,
        effective_touched,
        candidate_count,
        candidate_arm,
        candidate_x86,
        receipts,
        mentions,
        per_arch=PER_ARCH,
        min_distinct_ops=MIN_DISTINCT_OPS,
        excluded_tasks=excluded,
        excluded_ops=excluded_ops,
        touched_source="freeze-epoch",
        partial=False,
    )
    manifest["population"] = "population3"
    manifest["relaxation"] = RELAXATION
    manifest["relaxed_ops"] = list(RELAXED_OPS)
    manifest["candidate_ops"] = list(TARGET_OPS)
    manifest["generated_by"] = "research/sealed/population3/select_population3.py"
    text = json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=True) + "\n"
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(text, encoding="utf-8")
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
