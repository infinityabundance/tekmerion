# Baseline — the equal-budget 2×2 ablation (A0–A3)

This is a transcription of the measured ablation in
`research/receipts/xcii187-ablation.md`; the receipt is the authority, and the
numbers below are its §2 table. Nothing here is re-measured in this artefact.

**What it is.** A pre-registered 2×2 over two levers — the exponential ghost
(`W`) and monomial keys (degree-2) — run at one shared
`SearchBudget { max_steps: 4096 }` on the **same** decoded `outer`/`inner` `madd`
chain. **It is Rust-level: a `Candidate` is a proposal; no kernel runs.**

Source: `research/receipts/xcii187-ablation.md:64-111`.

## The 2×2

| arm | ghost | monomials | probe | outcome | status | path | residual directions | generators | budget |
|---|---|---|---|---|---|---|---|---|---|
| A0 `A0NoGhostNoMonomials` | off | off | XCII.175 pre-store remainder probe | `Obstruction` | `ProvenInconsistent` | `GreedyThenBareiss` | `Z_k`, `B^k*z_k`, `R` | — | 4096 |
| A1 `A1GhostNoMonomials` | on | off (1) | frame `discover_with` | `Unsupported` | — | — | `C_{k+1}*W`, `C_k*W` | — | 4096 |
| A2 `A2NoGhostMonomials` | off | on (2) | XCII.175 pre-store remainder probe | `Obstruction` | `ProvenInconsistent` | `GreedyThenBareiss` | `Z_k`, `B^k*z_k`, `R` | — | 4096 |
| A3 `A3GhostAndMonomials` | on | on (2) | frame `discover_with` | `Candidate { ResidualMonomial }` | `Solved` | `Greedy` | `C_{k+1}*W`, `C_k*W` | `C_k*W` | 4096 |

In the receipt's table `B^k*z_k` abbreviates the rendered weighted atom
`2 EXP (64 * x9) * x1[x9]` and `R` abbreviates the rendered deleted positional
sum; the verbatim strings are at `research/receipts/xcii187-ablation.md:83-102`.

## What the 2×2 shows

- Removing either lever removes the `ResidualMonomial` candidate:
  - no ghost (A0, A2) → `Obstruction` naming `{Z_k, B^k*z_k, R}`;
  - ghost but no monomials (A1) → `Unsupported` (a degree-2 key `C_{k+1}*W` is
    refused, not projected);
  - ghost + monomials (A3) → `Candidate`, generator `C_k*W`, potential `−C_k*W`,
    invariant `Z_k + C_k*W − S_k`.
- A0 and A2 are structurally identical: the monomial lever is consumed only by
  the frame path, so monomials without the ghost do nothing. That is itself the
  result — **monomials alone do not name the correction**
  (`research/receipts/xcii187-ablation.md:139-141`).

## Honest scope (from the receipt)

- It is a statement about the supplied representation and basis, **not** an
  impossibility proof (`research/receipts/xcii187-ablation.md:256-260`).
- It does **not** run the kernel; no HOL verdict, no evaluator `OK`, no ledger
  change (`:261`).
- `W*C` is Harrison's line-128 term, so the `madd` case validates the mechanism
  and is **not blind evidence** (`:262-263`).
- The no-ghost arms use the XCII.175 pre-store remainder probe, not the modern
  `discover_madd_remainder` (which would return `Candidate`); the difference is
  recorded, not hidden (`:113-141`).

## Reproduction

```
tools/cap.sh 12G -- cargo test --offline --test xcii187_ablation -- --nocapture --test-threads=1
```

(Also run by `reproduce.sh --skip-hol`.)
