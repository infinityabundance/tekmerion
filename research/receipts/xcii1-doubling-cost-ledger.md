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
