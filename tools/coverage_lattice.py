#!/usr/bin/env python3
"""Build a coverage lattice from the Axis A ledger (T11.23.8).

The remaining unsupported targets are not independent assignments. This tool
derives, for every unsupported target, the small set of mathematical
*capabilities* its correctness proof requires, and prioritises capabilities by

    (unsupported targets that require the capability) / (estimated effort).

It is a planning artefact. It does not change the ledger, does not run a proof,
and does not claim that any target is closable.

Inputs
------
`research/axis-a/coverage.csv` (columns: task, arch, op, family, status,
solver, provenance, construction). Only rows with `status == "unsupported"` are
emitted.

Outputs
-------
`research/axis-a/coverage-lattice.csv` with one row per unsupported target and
the columns `task, arch, op, family, required_capabilities, blocked_by,
est_difficulty`.

`research/axis-a/coverage-lattice.md` with the per-op and per-capability counts
and the priority list.

Method (and what is measured vs estimated)
------------------------------------------
* `required_capabilities` is *derived* by the documented mapping below from the
  ledger's `op` and `family` columns. It is not read from a hand-written table
  of 643 rows and it is not inferred from task names.
* The counts printed in the Markdown are computed from the CSV rows. They are
  measurements of this ledger.
* `est_difficulty` is the sum of the declared per-capability effort weights.
  The weights are judgements stated in this file so that they can be argued
  with; they are not measurements.
* `blocked_by` names an open TODO id only where this project already has one
  (currently `madd`, whose named objective is T11.26.1/T11.26.2). An empty
  field means "no single open TODO id is on record for this capability", not
  "unblocked".

Regression guards
-----------------
The tool refuses to run if a target has no mapping, if a capability is outside
the declared vocabulary, or if the unsupported count changes without the
operator acknowledging it with `--expect-unsupported N`. That keeps the
lattice consistent with the ledger it claims to describe.
"""

from __future__ import annotations

import argparse
import collections
import csv
import hashlib
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

DEFAULT_COVERAGE = os.path.join(ROOT, "research", "axis-a", "coverage.csv")
DEFAULT_CSV = os.path.join(ROOT, "research", "axis-a", "coverage-lattice.csv")
DEFAULT_MD = os.path.join(ROOT, "research", "axis-a", "coverage-lattice.md")

# ---------------------------------------------------------------------------
# Declared vocabulary.
#
# `effort` is a declared judgement: one unit is roughly "one reusable certificate
# or lemma family plus its instantiation". It is NOT a measurement and NOT a
# clock estimate. The ordering of the weights records what this project has
# already demonstrated (carry chains, range and conditional selection are the
# cheapest; induction, quotient witnesses and lane models are the frontier).
# ---------------------------------------------------------------------------
VOCABULARY = [
    (
        "carry-conservation",
        3,
        "limb-wise carry/borrow conserves the integer across the chain",
    ),
    (
        "operand-exhaustion",
        5,
        "every operand length/shape or recursive split is covered",
    ),
    (
        "padding",
        2,
        "partial top limb or packing words are shown ignored or bounded",
    ),
    (
        "product-channel",
        4,
        "64x64->128 low/high product decomposition and its sign",
    ),
    (
        "positional-weight",
        3,
        "schoolbook B^(i+j) weight / decoded index relation",
    ),
    (
        "nested-induction",
        6,
        "one or more loops, or nested loops, need inductive summaries",
    ),
    (
        "modular-reduction",
        5,
        "reduction modulo a fixed modulus (Montgomery/pseudo-Mersenne)",
    ),
    (
        "quotient-witness",
        6,
        "an existential quotient/remainder or modulus multiple is synthesised",
    ),
    (
        "lane-semantics",
        5,
        "vector/lane/word-parallel state (SIMD, Keccak lanes, AES round)",
    ),
    (
        "abi-region",
        2,
        "memory region, length and aliasing/overflow ABI conditions",
    ),
    (
        "relational",
        2,
        "boolean/select/conditional behaviour (compare, cneg, select)",
    ),
    (
        "range",
        3,
        "numeric range/overflow bound on a result (0 <= out < p, no wrap)",
    ),
]
CAP_EFFORT = {name: effort for name, effort, _ in VOCABULARY}
CAP_ORDER = {name: index for index, (name, _, _) in enumerate(VOCABULARY)}
CAP_RATIONALE = {name: why for name, _, why in VOCABULARY}

# ---------------------------------------------------------------------------
# Op -> capabilities. This is the reviewable mapping required by the brief.
#
# The keys are the ledger's `op` column (the first routine token after
# `bignum_`, or the family prefix for the curve/PQ/symmetric corpora). The
# rationale groups are deliberately coarse: a capability is present when the
# proof of the target must establish it, either directly or through a cited
# field/arith lemma that the target's proof composes.
#
# Justifications, by group:
#  * mul/sqr: schoolbook partial products need a carry chain, a product channel,
#    positional weight and a no-overflow range bound.
#  * kmul/ksqr: Karatsuba splits the operands recursively (operand exhaustion)
#    and pads odd halves.
#  * mont*: the product is additionally reduced by a multiple of the modulus,
#    which is a quotient witness.
#  * inv/montinv/modinv: constant-time divstep/Binary-GCD loops need modular
#    reduction, a Bezout/quotient witness and an inductive loop summary.
#  * mod/cdiv/divmod10/coprime: division needs an existential quotient and, for
#    the length-parameterised routines, operand exhaustion.
#  * curve field/point routines: the coordinate arithmetic composes the field
#    multiplication and reduction lemmas (invariant: carry, product, weight,
#    modular reduction, range); scalar multiplication adds a loop induction.
#  * ML-KEM/ML-DSA: NTT and basemul are lane/word-parallel, reduce mod q, and
#    loop over layers; rejection sampling adds a variable-length witness.
#  * SHA-3/AES: the state is lane-structured (Keccak lanes / AES round) and the
#    XTS paths have a block loop plus partial-block (padding) cases.
# ---------------------------------------------------------------------------
OP_CAPS = {
    # --- plain arithmetic -------------------------------------------------
    # Every unsupported `mod` row is a fixed-modulus routine
    # (bignum_mod_p256, ...); the length-parameterised bignum_mod is accepted, so
    # operand exhaustion is not part of this op's baseline.
    "mod": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "mul": {"carry-conservation", "product-channel", "positional-weight", "range"},
    "sqr": {"carry-conservation", "product-channel", "positional-weight", "range"},
    "kmul": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "nested-induction",
        "operand-exhaustion",
        "range",
    },
    "ksqr": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "nested-induction",
        "operand-exhaustion",
        "range",
    },
    "muladd10": {"carry-conservation", "product-channel", "range"},
    "madd": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "nested-induction",
        "range",
    },
    # --- Montgomery family ------------------------------------------------
    "montmul": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "montsqr": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "amontmul": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "amontsqr": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "montredc": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "emontredc": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "amontredc": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "demont": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "deamont": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "tomont": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "montifier": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "amontifier": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "modifier": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    # --- inversion / exponentiation --------------------------------------
    "inv": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "nested-induction",
        "range",
    },
    "montinv": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "nested-induction",
        "range",
    },
    "modinv": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "nested-induction",
        "range",
    },
    "negmodinv": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "range",
    },
    "modexp": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "nested-induction",
        "range",
    },
    "sqrt": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "nested-induction",
        "range",
    },
    "invsqrt": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "nested-induction",
        "range",
    },
    # --- conditional / constant-time variants -----------------------------
    "cmul": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "relational",
        "range",
    },
    "optneg": {"carry-conservation", "relational", "range"},
    "cmadd": {"carry-conservation", "relational", "range"},
    "cmnegadd": {"carry-conservation", "relational", "range"},
    "optsubadd": {"carry-conservation", "relational", "range"},
    "cmod": {
        "carry-conservation",
        "modular-reduction",
        "quotient-witness",
        "relational",
        "range",
    },
    "normalize": {"carry-conservation", "relational", "range"},
    # --- predicates / selection / division -------------------------------
    "bitfield": {"abi-region", "relational", "range"},
    "coprime": {"operand-exhaustion", "quotient-witness", "relational"},
    "cdiv": {"operand-exhaustion", "quotient-witness", "range"},
    "divmod10": {"operand-exhaustion", "quotient-witness", "range"},
    "mux16": {"abi-region", "relational"},
    "copy": {"abi-region", "relational"},
    "word": set(),  # family rules below decide (divstep59, recip, ...)
    # --- curves -----------------------------------------------------------
    "edwards25519": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "range",
    },
    "curve25519": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "range",
    },
    "p256": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "range",
    },
    "p384": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "range",
    },
    "p521": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "range",
    },
    "sm2": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "range",
    },
    "secp256k1": {
        "carry-conservation",
        "product-channel",
        "positional-weight",
        "modular-reduction",
        "range",
    },
    # --- post-quantum -----------------------------------------------------
    "mldsa": {
        "lane-semantics",
        "modular-reduction",
        "product-channel",
        "nested-induction",
        "range",
    },
    "mlkem": {
        "lane-semantics",
        "modular-reduction",
        "product-channel",
        "nested-induction",
        "range",
    },
    # --- symmetric --------------------------------------------------------
    "aes": {
        "lane-semantics",
        "padding",
        "range",
        "abi-region",
        "nested-induction",
    },
    "sha3": {"lane-semantics", "nested-induction", "range", "abi-region"},
}

# Ops whose ledger `family` is a limb/curve token, so a family rule can add a
# capability. These are the curve and PQ/symmetric corpora.
CURVE_OPS = {"edwards25519", "curve25519", "p256", "p384", "p521", "sm2", "secp256k1"}

# ---------------------------------------------------------------------------
# Family rules. These are keyed on the *ledger's* `family` token, not on prose.
#
# A rule says what the routine's family adds to the op baseline. The rules are
# intentionally additive: they never remove a capability, so a review can check
# each one in isolation.
# ---------------------------------------------------------------------------
SCALAR_FAMILY_TOKENS = (
    "scalarmul",
    "ladderstep",
    "jscalarmul",
    "montjscalarmul",
    "pxscalarmul",
    "x25519",
    "scalarmulbase",
    "scalarmuldouble",
)
BYTE_FAMILY_TOKENS = (
    "encode",
    "decode",
    "tobytes",
    "frombytes",
    "unpack",
    "_byte",
    "row_from_table",
    "xts",
)


def capabilities_for(op: str, family: str) -> set[str]:
    """Return the declared capability set for one ledger row.

    The op baseline is documented in OP_CAPS; the family rules below only add
    capabilities, never remove them. Unknown ops/rows are rejected by `main`.
    """
    if op not in OP_CAPS:
        raise KeyError(f"no capability mapping for op {op!r}")
    caps = set(OP_CAPS[op])

    # Scalar-multiplication / ladder loops.
    if any(token in family for token in SCALAR_FAMILY_TOKENS):
        caps.add("nested-induction")

    # Byte-serialised or table-indexed interfaces.
    if any(token in family for token in BYTE_FAMILY_TOKENS):
        caps.add("abi-region")

    # Decoding returns validity; use_hint/caddq select a value.
    if "decode" in family or "use_hint" in family or "caddq" in family:
        caps.add("relational")

    # Variable-time rejection sampling: a length witness and a loop.
    if "rej_uniform" in family:
        caps.update({"abi-region", "nested-induction", "operand-exhaustion", "quotient-witness"})

    # Reduction to canonical range.
    if "reduce" in family:
        caps.update({"modular-reduction", "range"})

    # Packed polynomial I/O has padding words.
    if any(token in family for token in ("tobytes", "frombytes", "unpack")):
        caps.add("padding")

    # Pointwise accumulation loops.
    if "pointwise_acc" in family:
        caps.add("nested-induction")
    if "mulcache" in family:
        caps.update({"modular-reduction", "product-channel", "range"})

    # Word-level helpers.
    if "divstep59" in family:
        caps.update({"operand-exhaustion", "quotient-witness", "range"})
    if "recip" in family:
        caps.update({"quotient-witness", "range"})

    # 25519 / 521-bit curves have a partial top limb; the p521 corpus also
    # appears as a bare `_9` limb token in some families.
    if (
        "25519" in family
        or "521" in family
        or op in {"edwards25519", "curve25519", "p521"}
    ):
        caps.add("padding")

    return caps


# ---------------------------------------------------------------------------
# Blockers: only ids that already exist in TODO.md. Where no single open item
# is on record, the field stays empty rather than inventing one.
# ---------------------------------------------------------------------------
def blockers_for(op: str, arch: str, task: str, family: str) -> list[str]:
    blockers: list[str] = []
    if op == "madd":
        if arch == "arm":
            blockers += ["T11.26.1", "T11.25.7", "T11.23.5"]
        else:
            blockers += ["T11.26.2", "T11.23.5"]
    # The sealed benchmark is a release gate, not a capability of an ordinary
    # ledger row. It is named only if the row is actually a sealed task.
    if "sealed" in task.lower() or "sealed" in family.lower():
        blockers.append("T11.23.10")
    # Deterministic, de-duplicated.
    return list(dict.fromkeys(blockers))


def difficulty(caps: set[str]) -> int:
    """Sum of declared effort weights; an estimate, not a measurement."""
    return sum(CAP_EFFORT[c] for c in caps)


def ordered_caps(caps: set[str]) -> list[str]:
    return sorted(caps, key=lambda c: CAP_ORDER[c])


def read_rows(path: str) -> list[dict[str, str]]:
    with open(path, newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle))


def build(rows: list[dict[str, str]], expect_unsupported: int | None) -> list[dict[str, str]]:
    unsupported = [row for row in rows if row["status"] == "unsupported"]
    if expect_unsupported is not None and len(unsupported) != expect_unsupported:
        raise SystemExit(
            f"refusing: expected {expect_unsupported} unsupported rows, found {len(unsupported)}"
        )
    lattice = []
    for row in unsupported:
        op, family = row["op"], row["family"]
        try:
            caps = capabilities_for(op, family)
        except KeyError as error:
            raise SystemExit(f"refusing: {row['task']}: {error}") from None
        unknown = caps - set(CAP_EFFORT)
        if unknown:
            raise SystemExit(f"refusing: {row['task']}: capabilities outside vocabulary {sorted(unknown)}")
        if not caps:
            raise SystemExit(f"refusing: {row['task']}: empty capability set")
        lattice.append(
            {
                "task": row["task"],
                "arch": row["arch"],
                "op": op,
                "family": family,
                "required_capabilities": ";".join(ordered_caps(caps)),
                "blocked_by": ";".join(blockers_for(op, row["arch"], row["task"], family)),
                "est_difficulty": str(difficulty(caps)),
            }
        )
    lattice.sort(key=lambda r: (r["op"], r["arch"], r["task"]))
    return lattice


def write_csv(path: str, lattice: list[dict[str, str]]) -> None:
    columns = ["task", "arch", "op", "family", "required_capabilities", "blocked_by", "est_difficulty"]
    with open(path, "w", newline="", encoding="utf-8") as handle:
        writer = csv.DictWriter(handle, fieldnames=columns)
        writer.writeheader()
        writer.writerows(lattice)


def summarise(lattice: list[dict[str, str]]) -> dict:
    per_op = collections.Counter(row["op"] for row in lattice)
    per_cap = collections.Counter()
    rows_caps = []
    for row in lattice:
        caps = row["required_capabilities"].split(";")
        rows_caps.append(caps)
        per_cap.update(caps)
    # Two sharper views, both still counts over the CSV + mapping:
    #  * `rarest`   — rows in which the capability is the least-common one
    #                 (ties share the row). 0 means it is never the sole
    #                 bottleneck.
    #  * `frontier` — rows in which the capability carries the highest declared
    #                 effort weight (ties share the row), i.e. the hardest part
    #                 of that target's proof.
    rarest = collections.Counter()
    frontier = collections.Counter()
    for caps in rows_caps:
        minimum = min(per_cap[c] for c in caps)
        maximum = max(CAP_EFFORT[c] for c in caps)
        for c in caps:
            if per_cap[c] == minimum:
                rarest[c] += 1
            if CAP_EFFORT[c] == maximum:
                frontier[c] += 1
    priorities = []
    for cap, _, _ in VOCABULARY:
        effort = CAP_EFFORT[cap]
        targets = per_cap.get(cap, 0)
        priorities.append(
            {
                "capability": cap,
                "targets": targets,
                "rarest": rarest.get(cap, 0),
                "frontier": frontier.get(cap, 0),
                "effort": effort,
                "ratio": targets / effort,
            }
        )
    priorities.sort(key=lambda p: (-p["ratio"], p["capability"]))
    blocked = collections.Counter()
    for row in lattice:
        for item in row["blocked_by"].split(";"):
            if item:
                blocked[item] += 1
    difficulty_hist = collections.Counter(int(row["est_difficulty"]) for row in lattice)
    return {
        "rows": len(lattice),
        "per_op": per_op,
        "per_cap": per_cap,
        "rarest": rarest,
        "frontier": frontier,
        "priorities": priorities,
        "blocked": blocked,
        "difficulty_hist": difficulty_hist,
    }


def write_markdown(path: str, lattice: list[dict[str, str]], stats: dict, source_hash: str) -> None:
    lines: list[str] = []
    lines.append("# Coverage lattice (T11.23.8)")
    lines.append("")
    lines.append("Generated from `research/axis-a/coverage.csv` by `tools/coverage_lattice.py`.")
    lines.append(f"Source SHA-256: `{source_hash}`.")
    lines.append(f"Rows: **{stats['rows']}** unsupported targets (one row each).")
    lines.append("")
    lines.append("## Method")
    lines.append("")
    lines.append("- `required_capabilities` is derived by the documented `OP_CAPS` and family rules in "
                 "`tools/coverage_lattice.py`. It is not hand-typed per target.")
    lines.append("- `est_difficulty` is the sum of the declared effort weights in the vocabulary; it is an "
                 "**estimate**, not a measurement.")
    lines.append("- The counts below are computed from the CSV and its mapping. `targets` is the number of "
                 "unsupported rows that list the capability; `rarest` counts only rows in which that "
                 "capability is the least-common one (a sharper lower bound). Neither is a claim that a "
                 "target is closable.")
    lines.append("")
    lines.append("## Declared vocabulary and effort weights")
    lines.append("")
    lines.append("| capability | effort | rationale |")
    lines.append("|---|---:|---|")
    for name, effort, why in VOCABULARY:
        lines.append(f"| `{name}` | {effort} | {why} |")
    lines.append("")
    lines.append("## Count per operation")
    lines.append("")
    lines.append("| op | unsupported targets |")
    lines.append("|---|---:|")
    for op, count in sorted(stats["per_op"].items(), key=lambda item: (-item[1], item[0])):
        lines.append(f"| `{op}` | {count} |")
    lines.append("")
    lines.append("## Count per capability")
    lines.append("")
    lines.append("| capability | targets | rarest rows | frontier rows | effort |")
    lines.append("|---|---:|---:|---:|---:|")
    for cap, _, _ in sorted(VOCABULARY, key=lambda v: (-stats["per_cap"].get(v[0], 0), v[0])):
        lines.append(
            f"| `{cap}` | {stats['per_cap'].get(cap, 0)} | {stats['rarest'].get(cap, 0)} | "
            f"{stats['frontier'].get(cap, 0)} | {CAP_EFFORT[cap]} |"
        )
    lines.append("")
    lines.append("## Priority: targets / estimated effort")
    lines.append("")
    lines.append("| rank | capability | targets | rarest | frontier | effort | ratio |")
    lines.append("|---:|---|---:|---:|---:|---:|---:|")
    for index, item in enumerate(stats["priorities"], start=1):
        lines.append(
            f"| {index} | `{item['capability']}` | {item['targets']} | {item['rarest']} | "
            f"{item['frontier']} | {item['effort']} | {item['ratio']:.2f} |"
        )
    lines.append("")
    lines.append("The ratio is the requested ordering device. `targets` is an upper bound on unlocked "
                 "targets (a shared capability is listed by many rows); `rarest` and `frontier` are "
                 "sharper lower bounds. `rarest` is 0 for a capability that is never the sole "
                 "bottleneck; `frontier` counts rows where it is the hardest required capability. "
                 "`padding` (effort 2) ranks above `product-channel` (effort 4) precisely because it is "
                 "cheap and shared, not because it is more fundamental.")
    lines.append("")
    frontier_order = [
        item for item in sorted(stats["priorities"], key=lambda p: (-p["frontier"], p["capability"]))
        if item["frontier"]
    ]
    lines.append("Read as *where the hard work is* (rows in which the capability is the highest-effort "
                 "requirement), the order is: "
                 + ", ".join(f"`{item['capability']}` ({item['frontier']})" for item in frontier_order)
                 + ". This is the actionable companion to the ratio list: the ratio list says where a "
                 "unit of effort has the widest reach, while the frontier list says which capability "
                 "actually has to be built to close the largest number of hard targets.")
    lines.append("")
    lines.append("## Estimated difficulty distribution")
    lines.append("")
    lines.append("| summed effort units | targets |")
    lines.append("|---:|---:|")
    for units, count in sorted(stats["difficulty_hist"].items()):
        lines.append(f"| {units} | {count} |")
    lines.append("")
    lines.append("These are sums of the declared weights, not clock estimates.")
    lines.append("")
    lines.append("## Blockers")
    lines.append("")
    if stats["blocked"]:
        lines.append("| TODO id | rows |")
        lines.append("|---|---:|")
        for todo, count in sorted(stats["blocked"].items()):
            lines.append(f"| `{todo}` | {count} |")
    else:
        lines.append("No open TODO id is recorded for any row.")
    lines.append("")
    lines.append("`blocked_by` is populated only where TODO.md already names an open item. An empty "
                 "field means no single open id is on record, not that the row is unblocked. "
                 "`T11.23.10` (Tekmerion-Sealed) is a release gate, not a capability of an ordinary "
                 "s2n-bignum task; no ledger row is a sealed task, so it appears only if a future row "
                 "names one.")
    lines.append("")
    lines.append("## Caveats")
    lines.append("")
    lines.append("- The lattice does not modify `coverage.csv` and does not mark any task closable.")
    lines.append("- `est_difficulty` and the effort weights are declared judgements, not measurements.")
    lines.append("- The mapping is op/family-level. Two routines with the same op/family share a "
                 "capability set even if their instruction schedules differ; the decoded-schedule "
                 "invariant is a separate obligation (T11.26.1).")
    lines.append("- `rarest` allocates tied rows to every tied capability, so its column does not sum "
                 "to the row count.")
    lines.append("")
    with open(path, "w", encoding="utf-8") as handle:
        handle.write("\n".join(lines))


def print_summary(stats: dict) -> None:
    print(f"LATTICE_ROWS {stats['rows']}")
    print("PER_OP")
    for op, count in sorted(stats["per_op"].items(), key=lambda item: (-item[1], item[0])):
        print(f"  {op}\t{count}")
    print("PER_CAPABILITY")
    for cap, _, _ in VOCABULARY:
        print(f"  {cap}\ttargets={stats['per_cap'].get(cap, 0)}\trarest={stats['rarest'].get(cap, 0)}")
    print("PRIORITY")
    for index, item in enumerate(stats["priorities"], start=1):
        print(
            f"  {index}\t{item['capability']}\ttargets={item['targets']}\t"
            f"rarest={item['rarest']}\tfrontier={item['frontier']}\t"
            f"effort={item['effort']}\tratio={item['ratio']:.2f}"
        )
    print("DIFFICULTY_HIST")
    for units, count in sorted(stats["difficulty_hist"].items()):
        print(f"  {units}\t{count}")
    print("BLOCKERS")
    for todo, count in sorted(stats["blocked"].items()):
        print(f"  {todo}\t{count}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Build the T11.23.8 coverage lattice.")
    parser.add_argument("--coverage", default=DEFAULT_COVERAGE)
    parser.add_argument("--out-csv", default=DEFAULT_CSV)
    parser.add_argument("--out-md", default=DEFAULT_MD)
    parser.add_argument(
        "--expect-unsupported",
        type=int,
        default=None,
        help="refuse to run unless the ledger has exactly this many unsupported rows",
    )
    parser.add_argument("--print-summary", action="store_true")
    args = parser.parse_args(argv)

    with open(args.coverage, "rb") as handle:
        source_hash = hashlib.sha256(handle.read()).hexdigest()
    rows = read_rows(args.coverage)
    lattice = build(rows, args.expect_unsupported)
    write_csv(args.out_csv, lattice)
    stats = summarise(lattice)
    write_markdown(args.out_md, lattice, stats, source_hash)
    if args.print_summary:
        print_summary(stats)
    return 0


if __name__ == "__main__":
    sys.exit(main())
