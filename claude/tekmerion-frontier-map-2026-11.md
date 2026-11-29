# Tekmerion frontier map (2026-11-28)

Where the public frontier stands on each axis Tekmerion competes on, where Tekmerion stands, and the
target. Every figure is sourced. Tekmerion's own figures come from receipts at 0.3.1 and later.

**Claim discipline for every line in this document and every future claim:** name the **axis**, the
**benchmark version**, the **accounting** (matched-session / strict / same-engine), and whether the
result is **in-sample or held-out** — in the same sentence.

## Axis A — automated proof synthesis on s2n-bignum-bench, functional correctness

**Public frontier**
- NeurIPS 2026 abstract: none of the original baselines solves any of the 864 functional-correctness
  (FC) tasks. The v1.1 snapshot (2,622 tasks) records the first five FC successes (Grok 4.6), all on
  the smallest tasks.
- The public leaderboard (last updated 2026-09-25) shows 0 FC for every entry. Best overall:
  GPT-5.3-Codex, 6.35 % Pass@1 and 10.26 % Pass@5 on the 2,301-task legacy set.

**Tekmerion:** 27/27 generated FC proofs accepted by upstream s2n-bignum's own build, plus an earlier
sealed judge run (9/9 x86). **First official evaluator result (2026-11-28, scaffold `e1c88a2`, v1.1
corpus, Pass@1): 36/898 FC = 4.009 %, all `OK` (18/463 ARM, 18/435 x86); 862 unsupported, reported.**
In-sample supported surface; the official run used the upstream simulation backend (the default calls
`inference_count`, absent upstream) and the benchmark's `cadical` for part of the surface. Receipt
`xliii-axis-a`.

**Target:** a sealed, official-evaluator, Pass@1 run over all **898 FC tasks** at the pin, with every
task reported including failures. Beating 5 is not the goal; the goal is a different order of
magnitude of FC coverage.
- Straight-line tasks are **75.17 %** of FC. Families: modular add/sub/neg/double/half across curves
  (ASC + flag characterisation), compare/select/copy, multiplication (column sums), Montgomery.
- Loop tasks (**~25 %**) need invariant synthesis; nobody has published FC loop proofs on this
  benchmark.
- Deterministic and zero-sample: Pass@1 = Pass@k by construction. State cost per task in the
  leaderboard's own fields.
- Check the benchmark's CHEATING and self-containment rules before submitting; confirm the support
  library is permitted.

## Axis B — proof cost against expert human proofs (Tekmerion's own axis)

**Public frontier:** none found for machine-code proofs. Related work elsewhere: ProofOptimizer (ICLR
2026) shortens Lean maths proofs by token length; GPT-f found shorter Metamath proofs.

**Tekmerion (0.3.1, matched-session, in-sample, statement-checked):** add 0.998×, neg 0.954×,
sub 0.731×. **Probe:** sub 0.533× with the two-sided borrow certificate; shipped on staging at
683,597 (0.5327×), and 0.6894× against the human proof on the same engine.

**Target:** make this a measured, published axis others must answer.
1. A per-task distribution over every FC task Tekmerion solves: matched, strict and same-engine (2×2)
   columns, with a held-out split sealed before search.
2. Arithmetic superiority on the same engine for every family (certificates replacing `BOUNDER_TAC`,
   `REAL_INTEGER_TAC`, `INT_ARITH_TAC`, `DECARRY` setup).
3. Release the harness and accounting rules (matched-session, the strict L7 ledger, the 2×2) as a
   benchmark track.

## Axis C — depth and scale of machine-code verification

**Public frontier:** AlphaProof Code (Google DeepMind, 2026-11-10). libsignal v0.105.4 compiled by
rustc 1.98.1 to a single AArch64 executable, about 140,000 instructions, proved against a 7,578-line
Lean ISA model; security properties (PQXDH, Triple Ratchet) over about 6.5 M lines of Lean and about
26,000 lines of structured specification; five people, four weeks.

**Tekmerion:** routine-level functional correctness on s2n-bignum's established ISA model.

**Target:** do not compete on lines of code; compete on depth per unit of trust and cost.
1. A full s2n-bignum top-level routine end to end, automatically (e.g. `curve25519_x25519` or
   `p256_scalarmulbase`, which upstream proves by hand), at matched-session cost at or below the
   human proof.
2. Report the trusted base as s2n-bignum's long-validated ISA model plus the HOL Light kernel, against
   a new 7,578-line model.
3. Report cost per instruction alongside.

## Axis D — proof-checker trust and checking cost

**Public frontier:** MM0 verifies historical `set.mm` in under 200 ms; Candle is a verified HOL Light
(down to the executing machine code); cake_lpr is a verified LRAT checker; HOLTrace reports an
experimental compressed-trace verifier for the Poincaré formalisation (7.6 h → 4 min, ≈114×,
explicitly unaudited).

**Tekmerion:** a Rust replay checker (provisional, not proved sound) replays three full machine-code
objects in about 3–4 s (IX.87: add 2.753 s / sub 4.364 s / neg 4.445 s).

**Target, in this order:** (1) a differential replay against HOL Light's own kernel; (2) Lean
soundness proofs for the certificate rules; (3) self-certification of the checker binary. Define the
ultimate assurance objective as `Exec(K_binary, c, g) = Accept ⇒ Valid_T(g)`, conditional on an
explicit execution environment, foundational theory and machine model.

## Axis E — end-to-end efficiency (generate + verify, cross-system)

**Public frontier:** CryptOpt (PLDI 2023) reports subsecond verified equivalence checking for
substantial cryptographic arithmetic (e.g. Curve25519 multiplication ≈290 ms; P-224 ≈2.16 s;
P-256 ≈1.07 s; P-384 ≈29.09 s; secp256k1 ≈1.78 s, averaged over ten platforms), with 20–40 h to
generate and verify the full experimental set. CoqCryptoLine reports certified ECC field-operation
benchmarks in about 6 minutes. CryptoLine's uncertified path is much faster; CoqCryptoLine attributes
≈93 % of runtime to its external SMT solver.

**Why this axis exists:** primitive-inference count is an intra-HOL-Light metric. It cannot be compared
across foundational systems. End-to-end cost is the cross-system metric, and it is the one that decides
whether the architecture is competitive outside HOL Light.

**Target:** reproduce CryptOpt / CryptoLine / CoqCryptoLine on the same artifacts and equivalent
theorem obligations on this host, then report `T_total = T_prepare + T_compile + T_emit + T_check`
separately, plus marginal cost per theorem in a persistent session. Do not claim a cross-system speed
comparison until the competitors' artifacts reproduce locally.

**Tekmerion's current position:** no end-to-end cross-system measurement exists. The HOL Light proof
construction is measured (inference counts and wall time); the native checker is provisional (≈3–4 s
per full object, IX.87).

## The assurance ladder

1. Generated proofs accepted by HOL Light.
2. Independent proof-object replay (provisional; not fully verified).
3. Formally specified native certificate calculus.
4. Verified parser and executable checker refinement.
5. Machine-code soundness theorem.
6. Independent assessment and qualification evidence.

## Sequence

1. **Axis A sealed official run on the full FC set** (fast; turns existing capability into a public
   frontier number).
2. **Axis B:** ship the borrow certificate, generalise flag characterisation to add/neg, held-out
   split.
3. **Axis A coverage expansion by family** (multiplication, Montgomery), then loops.
4. **Axis C:** one top-level routine end to end.
5. **Axis D:** kernel work in charter order.

## Orders-of-magnitude milestones (Axis B, sub)

| Milestone | Sub task inferences |
|---|---:|
| Harrison | 1,283,174 |
| Current staging | 683,597 |
| 2× | 641,587 |
| 3× | 427,724 |
| 5× | 256,634 |
| 10× | 128,317 |
| 100× | 12,831 |
| 1,000× | 1,283 |

The first threshold is arithmetic optimisation; later ones require state compilation, verified block
summaries, reusable schemas, and eventually more efficient computational checking. The later
thresholds are research ambitions, not demonstrated feasibility bounds.

## Reading list (priority order)

1. Fast, Verified Computation for HOL ITPs (2025) — avoiding expanded computation proofs.
2. Towards a Scalable Proof Engine (2024) — reflection and partial evaluation.
3. CryptOpt (2023) — efficient verified equivalence checking.
4. CoqCryptoLine (2023) — algebraic and range verification.
5. Candle (2025) — end-to-end native soundness.
6. Metamath Zero (2019) — compact high-speed proof representation.
7. HOLTrace (2026 results) — independent HOL proof checking.
8. Grammar-Compressed Proof Terms (2025) — proof supercompilation.
9. Myreen's proof-producing decompilation — machine-code semantic lifting.
10. AMulet 2.0 — multiplication certificates.
11. Islaris (2022) — ISA semantics and compositional reasoning.
12. AlphaProof Code (2026) — verification at industrial scale.
13. Verified Proof Checking, CakeML — certified decision-procedure implementations.
14. s2n-bignum-bench (2026) — external competitive evaluation.

## Non-negotiables

- Every claim names its axis, benchmark version, accounting, and in-sample/held-out status.
- Publish `T_total = T_prepare + T_compile + T_emit + T_check` separately, and marginal costs for
  persistent sessions.
- A frozen compiler on a held-out set: no per-task changes after a failure; preserve failures.
- Assurance and reproduction are permanent investments, not tasks to drop for benchmark performance.
