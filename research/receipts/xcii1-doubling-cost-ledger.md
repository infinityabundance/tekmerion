# XCII.1 — doubling cost ledger (solver-assisted vs solver-free)

- **Date:** 2026-12-01
- **Source:** the recorded `.bench/dropin/{arm,x86}/<dir>/bignum_double_<curve>.correct` runs.
  Strict counts are the run's `STAMP_INFERENCES`; wall times are its `Running time:` line (the HOL
  proof-session time, not emit time). These are the recorded runs; the D2–D4 proofs were not
  re-executed for this ledger — that is the reviewer's flagged gap and is stated, not hidden.

## Ledger

| arch | curve | class | close | solver | strict inferences | wall (s) |
|---|---|---|---|---|---|---|
| arm | p25519 | D1 | residue (`BRIDGE_ADD_REF_ALG_TAC`) | **solver-free** | 2,236,913 | 25 |
| arm | p256 | D2 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 69,816,321 | 35 |
| arm | p384 | D2 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 120,987,915 | 43 |
| arm | sm2 | D2 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 68,898,901 | 34 |
| arm | p256k1 | D3 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 53,752,710 | 32 |
| arm | p521 | D4 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 104,971,459 | 42 |
| x86 | p25519 | D1 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 64,636,859 | 59 |
| x86 | p256 | D2 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 47,170,891 | 57 |
| x86 | p384 | D2 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 83,689,408 | 63 |
| x86 | sm2 | D2 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 52,687,523 | 58 |
| x86 | p256k1 | D3 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 56,401,289 | 56 |
| x86 | p521 | D4 | `BRIDGE_ADD_REF_TAC` → CSAT | solver-assisted | 104,657,008 | 67 |

## What this establishes, and what it does not

- **11 of 12 doubling acceptances are solver-assisted.** Only ARM Curve25519 (D1) closes on the
  solver-free algebraic residue route. The rest use `BRIDGE_ADD_REF_TAC`, i.e. CSAT = cadical +
  LRAT replay. They are valid proofs, but their cost is SAT cost, and they are labelled accordingly.
- The magnitudes (≈47M–121M strict) are consistent with the add routes on the same curves
  (107.9M–422.0M): doubling on the reference route is not cheaper than addition on it.
- This is **coverage at SAT cost**, not proof economy.

## The second pass (stated, not claimed)

A **D2 algebraic close** — the folded additive chain plus the two-sided borrow certificate selecting
the corrected value — would take the p256/sm2/p384 routes from tens of millions of strict inferences
to roughly the D1 order (~1M) and remove the solver. It would serve both `double` and `add` on those
curves. That is the next proof-economy lever; it is not implemented here.

## Executed this session (for the record)

- Extracted the above from the committed `.correct` files: `grep STAMP_INFERENCES` and
  `Running time:` per file.
- Unified the x86 semantics tables (see `research/receipts/xcii1-hardening.md` follow-up): one
  canonical `x86_semantics`, no `x86_doubling_semantics` drift.

## Why the D2 algebraic close is not a small composition (measured 2026-12-01)

The folded residue close `ADD_RESIDUE_FOLD` (`tools/bridge.ml:6136`) carries the premise
`2 * p <= E` (checked in `bridge_add_residue_plan`, `bridge.ml:6334`). Against the actual limb base
`E = 2^(64*limbs)`:

| curve | limbs | E | p < E | 2p <= E |
|---|---|---|---|---|
| p25519 | 4 | 2^256 | yes | **yes** |
| p521 | 9 | 2^576 | yes | **yes** |
| p256 | 4 | 2^256 | yes | **no** |
| p384 | 6 | 2^384 | yes | **no** |
| p256k1 | 4 | 2^256 | yes | **no** |
| sm2 | 4 | 2^256 | yes | **no** |

For p256/p384/p256k1/sm2 the sum `M + N` (with `M, N < p`) can exceed `E`, so the chain's top
carry `c8` is live and the correction is a **two-sided** subtract: the written value is `S - p` (mod E)
selected when `c8` or `!borrow`, else `S`. `ADD_RESIDUE_FOLD` assumes `c8 = 0` throughout (it derives
`~c8` from `M + N < E`, exactly the `2*p <= E` case) and its correction is an *add-constant* telescope,
not a subtract-with-borrow one. So a D2 algebraic close needs **(i)** a new kernel lemma in which
`c8` may be `1`, the correction is `Z = (S - p) MOD E`, and the selector is `c8 \/ ~borrow`; and
**(ii)** a recogniser for the subtract-modulus chain and its borrow flag (`bridge_sub_borrow_condition`
exists for the sub task and is the reuse target). This is a new mechanism, not a route tweak — the CSAT
route (`BRIDGE_ADD_REF_TAC`) accepts these today because it carries the wrap constraint that the residue
close's premise rules out. p521 (D4) has `2p <= E` but is refused on *shape* (threshold/mask), a separate
obstruction.

This bounds the economy work: the D2 close is worth ~47M–121M → ~1M strict inferences on 6 tasks, but
its cost is a new wrap-handling lemma, not a small composition. Recorded here so the next attempt starts
from the right premise rather than the `2*p <= E` one.

**Update (2026-12-01): the wrap lemma is proven.** `D2_RESIDUE_FOLD`, kernel-checked with 0 hypotheses,
now exists in `tools/bridge_d2.ml` (kept separate from `bridge.ml` per the LXXIII precedent, so no
recorded digest moves). Verified verbatim by `tools/bridge_d2_check.ml` (`D2_RESIDUE_FOLD hyps=0`). The
remaining work is the **recogniser** that folds the subtract-with-borrow telescope and applies this lemma
in place of `ADD_RESIDUE_FOLD` when `2*p > E`, then re-proving the 6 tasks under it. Until then the
ledger above stands unchanged. Receipt: `research/receipts/xcii1-d2-residue-lemma.md`.
