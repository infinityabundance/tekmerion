# XLV — Axis A: the 862 unsupported tasks ranked by family

- **Date:** 2026-11-29
- **Branch:** `staging`
- **Input:** the official evaluator's own coverage table, `.bench/xliii-axisA/logs/coverage-fc.csv`
  (scaffold `e1c88a2`, corpus v1.1, 898 functional-correctness tasks).
- **Tool:** `src/bin/axis_a_families.rs` (Rust; no Python), 5 unit tests.
- **Output:** `research/axis-a/families.csv` —
  `sha256 69a2111f88fb88dde1905bfb8693f7210ec111dff6b166bba21cb7561d542a40`.
- **Result:** **898 tasks, 36 solved, 862 unsupported, 47 classified families.** The 36 are exactly
  `{add, sub, neg} × {p25519, p256, p256k1, p384, p521, sm2} × {arm, x86}`; every *plain* routine in
  those three families is solved, and the only unsupported routines in them are the
  **generic variable-length** `bignum_add` / `bignum_sub` (3 tasks each, both architectures).

## 1. What is measured and what is judged

- **Measured**: `unsupported`, `solved`, `routines`, `arms` — counted from the coverage table. The
  unit test re-counts `(36, 862)` from the file and fails if it does not match.
- **Judged**: `tier`, `weight`, `rationale` — a triage ordering device. `priority = unsupported ×
  weight` is *not* a prediction of what a mechanism will unlock; it is a way to order families so the
  cheap ones are examined first.

## 2. The ranking (full table in `research/axis-a/families.csv`)

| family | unsupported | solved | routines | priority |
|---|---:|---:|---:|---:|
| bignum/mod | 75 | 0 | 62 | 225 |
| bignum/montmul | 51 | 0 | 24 | 102 |
| bignum/montsqr | 51 | 0 | 24 | 102 |
| bignum/mul | 46 | 0 | 38 | 92 |
| bignum/byte-order | 28 | 0 | 12 | 84 |
| bignum/demont | 26 | 0 | 26 | 78 |
| bignum/inv | 36 | 0 | 14 | 72 |
| bignum/sqr | 35 | 0 | 29 | 70 |
| curve/edwards25519 | 54 | 0 | 30 | 54 |
| curve/p521 | 48 | 0 | 16 | 48 |
| bignum/bits | 16 | 0 | 16 | 48 |
| bignum/predicate | 16 | 0 | 16 | 48 |
| bignum/tomont | 15 | 0 | 15 | 45 |
| bignum/triple | 15 | 0 | 15 | 45 |
| bignum/compare | 14 | 0 | 10 | 42 |
| bignum/conditional | 14 | 0 | 14 | 42 |
| bignum/cmul | 20 | 0 | 20 | 40 |
| bignum/double | 12 | 0 | 12 | 36 |
| bignum/half | 10 | 0 | 10 | 30 |
| bignum/select | 8 | 0 | 8 | 24 |
| bignum/cm | 6 | 0 | 6 | 18 |
| bignum/opt-arith | 6 | 0 | 6 | 18 |
| bignum/add | 3 | 12 | 14 | 9 |
| bignum/sub | 3 | 12 | 14 | 9 |
| bignum/neg | 0 | 12 | 12 | 0 |

(The table continues to 47 families in the CSV: `curve/{p256,p384,sm2,curve25519,secp256k1,mlkem,mldsa,word}`,
`aes`, `sha3`, `common`, and the small bignum families.)

## 3. What the split says

1. **The solved surface is one recogniser class.** All 36 are the three carry-chain operations across
   six moduli and two architectures. That is a strength (one mechanism, 36 tasks) and a warning (the
   coverage is narrow).
2. **`bignum/add`, `bignum/sub`, `bignum/neg` are fully covered except for the generic routine.** The
   three remaining tasks in each are `bignum_add` / `bignum_sub` without a width suffix — the
   variable-length loop routines. They are the frontier, not an oversight in the recogniser.
3. **`bignum/mod` is 75 tasks but 62 distinct routines**, so it is not one recogniser. It mixes
   `modadd`, `modsub`, `moddouble`, `modoptneg`, `cmod`, `cdiv`, … Each sub-shape needs its own
   treatment; the count is not a single-mechanism payoff.
4. **The conditional/constant-time variants are a real class**: `optneg` (14), `cmul` (20),
   `cm`/`opt-arith` (6 each). They are the solved shapes behind a select, which is exactly the
   "predicate and selection" second rung of the coverage ladder.
5. **Montgomery multiplication and squaring are the largest single certificate opportunity**:
   `montmul` 51 + `montsqr` 51 + `redc` 9 + `montredc` 2 + `montifier` 2 = 115 tasks, and `mul`/`sqr`
   another 81. One column-identity certificate family would serve all of them.

## 4. Milestones implied by the counts (targets, not predictions)

| target | tasks | coverage | composition |
|---|---:|---:|---|
| current | 36 | 4.009 % | add/sub/neg |
| + conditional/select | 62 | 6.904 % | + `conditional` (14), `opt-arith` (6), `cm` (6) |
| + byte-order | 90 | 10.022 % | + `byte-order` (28) |
| + mul/sqr/Montgomery | 286 | 31.848 % | + `montmul` 51, `montsqr` 51, `mul` 46, `sqr` 35, `redc` 9, `montredc` 2, `montifier` 2 |

`bignum/mod` (75) is deliberately absent from the milestone column: 62 distinct routines make it a
bucket, not a mechanism. These are sums of counted tasks, not predictions that the mechanisms will
close them. The receipt labels them as targets for that reason.

## 5. Certificate yield, so far

`Y = ΔN_proved / ΔN_mechanisms`:

- The three carry-chain operations are **one recogniser class** and yield **36** tasks: 36 per
  mechanism class.
- The borrow certificate and the residue close are **two** mechanisms and yield **0** new tasks: they
  reduced cost on a task that was already solved. A cost mechanism can have zero coverage yield, and
  saying so is the point of separating Axis A from Axis B.
- The first mechanism with a positive, attributable yield will be whichever new family is closed
  first; the family table above is the denominator's candidate list.

## 6. Not established

- The weighting is a judgement; the counts are not.
- The coverage table is the previous evaluator run (upstream backend, part-SAT). A portable-backend
  rerun (`XLI.3.2`) may move the 36 only if the emitted tactics change; it cannot move the 862.
- No claim is made that a listed family is closeable by the current compiler. The ranking orders
  investigation; it does not assert feasibility.
