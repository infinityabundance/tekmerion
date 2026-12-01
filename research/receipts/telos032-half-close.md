# TELOS.032 — ARM halving closes for p256, p384, p521 (reusable reference route)

> **Solver status (measured 2026-12-01):** this close is **solver-assisted** — it ends
> in `BRIDGE_FINISH_KEEP_TAC` → `CSAT_REFUTE_GEN` → shells out to `cadical`. See
> `telos032-solver-status.md` (the p256 tripling control: exit-127 shim ⇒ proof fails).

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Scope:** the reusable halving reference route and three machine-code
  correctness theorems that prove end-to-end under the capped `-j1` build:
  `arm.bignum_half_p256`, `arm.bignum_half_p384`, `arm.bignum_half_p521`.
- **Not claimed here:** official acceptance (the official evaluator has not yet
  run on these three); x86 halving; p256k1/sm2 (held-out guard).

## 1. The route

The halving spec is **guarded** — `n < p ==> written = (inverse_mod p 2 * n) MOD p`
— and the machine computes `h = (n + (if ODD n then p else 0)) DIV 2`. The
already-proven `HALF_RESIDUE` (`tools/bridge_half.ml`) gives
`h = (n * ((p+1) DIV 2)) MOD p`, and for odd `p` `(p+1) DIV 2 = inverse_mod p 2`
(`INVERSE_MOD_2`).

New file `tools/bridge_half_ref.ml` (kernel-checked, all `hyps=0`):
`ref_half`, `DIV2_EVEN`, `DIV2_ODD_ADD`, `ODD_POS`, `INVERSE_MOD_2`,
`AND_NEG_ONE`, `VAL_AND_NEG_LSB`, `VAL_HALF_PW`, `HALF_REF_VAL_WORD`,
`BRIDGE_HALF_REF_TAC`. The value lemma is faithful:

```
HALF_REF_VAL_WORD:
  !p (x:W word). 0<p /\ ODD p /\ 1<p /\ p < 2^dimindex(:W) /\ val x < p
    ==> val(ref_half (word p) x) = (inverse_mod p 2 * val x) MOD p
```

### `ref_half` is shift-first (a measured faithfulness point)

A naive `word_ushr (word_add x pw) 1` is **not** faithful for a high modulus
(p256, p384): `n + p` can exceed `2^W`, the machine keeps a 5th carry word that a
`W`-bit `word_add` drops, and the shifted result is off by `2^(W-1)`. The faithful
single-word model shifts first and adds half the modulus under the low-bit mask:

```
ref_half pw x =
  word_add (word_ushr x 1)
    (word_and (word_neg (word_and x (word 1)))
              (word_add (word_ushr pw 1) (word 1)))
```

For odd `p` this equals `(x + (if ODD x then p else 0)) DIV 2` as a `W`-bit word
for every `x`, so the SAT finish is a straight word identity with **no**
`2^(W-1) <= p` assumption — which is why the sparse-modulus **p521** (9 limbs,
`W=576`) closes too, even though p521 tripling did not (see
`telos032-triple-close.md` §5).

### `tools/bridge_half_compat.ml` (a real upstream-rebinding defect)

`arm/proofs/base.ml` does `loadt "common/for_hollight.ml"`, which **re-binds**
`ODD_DOUBLE` to `!n. ~ODD (2*n)` — the opposite of HOL's standard
`!n. ODD (SUC (2*n))`. `tools/bridge_half.ml`'s `EVEN_NOT_SUC2` rewrites with the
standard statement, so in the full word environment its proof stops. The compat
file re-proves the standard `ODD_DOUBLE` immediately before `bridge_half.ml` is
inlined (`route_support_sources` order: compat → bridge_half → bridge_half_ref).
It is inert after that point and only affects halving answers; `bridge.ml`,
`bridge_half.ml`, and `csat_lib.ml` are unedited.

## 2. End-to-end machine-code correctness (capped, `-j1`, one build at a time)

Pipeline: `.bench/half-ref/run_half_pipeline.sh <fam>` (emit → `dropin assemble
--stamp` → `stmt_check inject half` → `tools/cap.sh 12G -- make -j1 -B HOLDIR=.bench/hol-light-stamp2 <fam>/bignum_half_<fam>.correct` → `stmt_check verdict half`).
Re-run by the orchestrator after the generating subagent returned (rule 6):

```
arm.bignum_half_p256: MAKE_RC 0  STATEMENT_OK aconv=1 hyps=0 axioms=3  STAMP_INFERENCES 14802431  cap peak ~2.10 GB
arm.bignum_half_p384: MAKE_RC 0  STATEMENT_OK aconv=1 hyps=0 axioms=3  STAMP_INFERENCES 28625023  cap peak ~2.11 GB
arm.bignum_half_p521: MAKE_RC 0  STATEMENT_OK aconv=1 hyps=0 axioms=3  STAMP_INFERENCES 36278432  cap peak ~2.10 GB
```

All three `STATEMENT_CHECK_COMPLETE`; axioms are the standard HOL Light
infinity/choice/eta. `hyps=0` = no per-theorem hypothesis beyond the spec's guard.

## 3. Tests / lint (orchestrator-run)

```
cargo test --test tools_emit 14/14 (incl. arm/x86 byte-identity), obligations 64/64, axis_a_ledger 3/3
cargo clippy --all-targets -D warnings clean; cargo fmt --check clean
```

## 4. Boundaries (recorded, not hidden)

- **p256k1, sm2:** held-out guard (`DEFAULT_HELD_OUT`), refused by the emitter.
- **x86 halving:** wired in the grammar/`post_text_entry`/`ref_entry` but not
  built or evaluated here.
- **Official acceptance:** all three passed the s2n-bignum-bench evaluator
  (`eval-20261201_191139`, tracked 120 s budget): `OK`, PROFILE 2.710 s / 4.962 s
  / 6.564 s; `half-results.csv` `OK,3`; judge files `OK`; errlogs empty. A
  confirmation run `eval-20261201_191442` gave the same. Receipt
  `research/receipts/xcii2-official-eval-half.{csv,md}`. Coverage 52 -> **55/898**.
