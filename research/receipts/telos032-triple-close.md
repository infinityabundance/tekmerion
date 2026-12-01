# TELOS.032 — ARM tripling closes for p256 and p384 (reusable reference route)

> **Solver status (measured 2026-12-01):** this close is **solver-assisted** — it ends
> in `BRIDGE_FINISH_KEEP_TAC` → `CSAT_REFUTE_GEN` → shells out to `cadical` and kernel-replays
> the LRAT refutation. With `cadical` shadowed by an exit-127 shim the proof fails
> (`CSAT: cadical did not report UNSAT, exit 127`); the 230,908,994 / 585,870,159 counts are
> SAT replay, not pure algebra. See `telos032-solver-status.md`.

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Scope of this receipt:** the *mechanism* (a reusable, family-agnostic reference
  route for the unguarded tripling postcondition), and two machine-code correctness
  theorems that now prove end-to-end under the capped, `-j1` build:
  `arm.bignum_triple_p256` and `arm.bignum_triple_p384`.
- **Not claimed here:** official-benchmark acceptance (the official evaluator has
  not yet been run on these two tasks); x86 tripling; p256k1/sm2 tripling (held-out
  guard, see §5); p521 tripling (sparse modulus — different route, see §5).

## 1. Why the existing refusal fired, and the fix

Doubling closes only because its postcondition is **guarded** —
`n < p ==> written = (2*n) MOD p` — so `emit` rewrites `2*n` to `n+n`
(`REWRITE_TAC[MULT_2]`) and calls `BRIDGE_ADD_REF_TAC`, which requires `x < p`
(from the guard). **The tripling spec is UNGUARDED**:
`bignum_from_memory (z,L) s = (3 * n) MOD p` for *every* `n < 2^(64*L)`. The
additive route cannot apply directly: `ref_add pw p p = p`, not `0`, once `n >= p`.

For a **high** modulus with `2^(W-1) <= p` (true for p256, p256k1, p384, sm2;
**false** for p521), every `x < 2^W` satisfies `x < 2*p`, so one conditional
subtract normalises the input:

```
ref_norm pw x = if word_ule pw x then word_sub x pw else x       (val = x MOD p)
ref_triple pw x = ref_add pw (ref_add pw (ref_norm pw x) (ref_norm pw x))
                            (ref_norm pw x)                       (val = (3*x) MOD p)
```

`ref_add`/`ADD_REF_VAL` (`tools/bridge.ml`) are reused unchanged; the new file
`tools/bridge_triple_ref.ml` adds only `ref_norm`, `ref_triple`, the two lemmas
that carry the `MOD` (`REF_NORM_VAL`, `TRIPLE_REF_VAL[_WORD]`), the helper
`TRIPLE_MOD_ADD`, and `BRIDGE_TRIPLE_REF_TAC` (a mirror of `BRIDGE_ADD_REF_TAC`
that destructures `(3 * B) MOD p` instead of `(m+n) MOD p`). `tools/bridge.ml`
and `tools/csat_lib.ml` are byte-identical (not edited).

The file is inlined after `tools/bridge.ml` only for a tripling tactic, via
`route_support_sources` keyed on `BRIDGE_TRIPLE_REF_TAC`, so every non-tripling
answer is byte-identical (`arm_answers_are_byte_identical`,
`x86_answers_are_byte_identical` pass).

## 2. New lemmas — kernel-checked, `hyps=0`

Standalone driver `.bench/triple-ref/run.sh` inlines `arm/proofs/base.ml`,
Cadical, `csat_lib.ml`, `bridge.ml`, `bridge_triple_ref.ml` and runs under
`tools/cap.sh 12G`. Verbatim stdout:

```
EXP_HALF hyps=0
REF_NORM_VAL hyps=0
TRIPLE_MOD_ADD hyps=0
TRIPLE_REF_VAL hyps=0
TRIPLE_REF_VAL_WORD hyps=0
TRIPLE_REF_CHECKS_DONE
```

The same lemmas are re-proved as part of every emitted answer (they are inlined),
so the two `STATEMENT_OK ... hyps=0` builds in §3 are an independent second
kernel check of them.

## 3. End-to-end machine-code correctness (capped, `-j1`, one build at a time)

Pipeline: `.bench/triple-ref/run_pipeline.sh <fam>` =
`emit --mode answer` → `dropin assemble --stamp` → `stmt_check inject triple` →
`tools/cap.sh 12G -- make -j1 -B HOLDIR=.bench/hol-light-stamp2 <fam>/bignum_triple_<fam>.correct`
→ `stmt_check verdict triple`. Re-run by the orchestrator after the generating
subagent returned (rule 6).

### ARM P-256 — `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT`

```
MAKE_RC 0
cap.sh: group=694517 rc=0 sampled_group_peak_rss_kb=2125128 max_process_vmhwm_kb=1907820
STAMP_INF_BEFORE 67705192
STAMP_INFERENCES 230908994
STATEMENT_OK task=arm.bignum_triple_p256 aconv=1 hyps=0 axioms=3
STATEMENT_AXIOM exists f. ONE_ONE f /\ ~ONTO f
STATEMENT_AXIOM forall P x. P x ==> P ((@) P)
STATEMENT_AXIOM forall t. (\x. t x) = t
STATEMENT_CHECK_COMPLETE task=arm.bignum_triple_p256
Running time: 65.000000 sec
```

### ARM P-384 — `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT`

```
MAKE_RC 0
cap.sh: group=700993 rc=0 sampled_group_peak_rss_kb=2105080 max_process_vmhwm_kb=1907376
STAMP_INFERENCES 585870159
STATEMENT_OK task=arm.bignum_triple_p384 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_triple_p384
```

The three axioms are the standard HOL Light foundation (infinity, choice, eta),
identical to every other accepted task; `hyps=0` means no per-theorem hypothesis
beyond the specification's own. p384 closing from the same, family-agnostic code
(no per-curve change) is the evidence that the route generalises across limb
counts (4 → 6), not a per-family special case.

## 4. Tests / lint (orchestrator-run)

```
cargo test --offline --test tools_emit       -> 14 passed (incl. arm/x86 byte-identity)
cargo test --offline --test obligations       -> 64 passed
cargo clippy --offline --all-targets -- -D warnings -> clean
cargo build --offline                         -> ok
```

## 5. Boundaries (recorded, not hidden)

- **p256k1, sm2 (ARM):** blocked by the repository's held-out guard
  (`guard.rs::DEFAULT_HELD_OUT = ["25519","secp256k1","p256k1","sm2"]`; markers can
  only be added, never removed). The emitter refuses before routing. They are
  structurally the same 4-limb high primes as p256, so the route should apply, but
  no closure is claimed without an observed build. Lifting the control is a scope
  decision (a spent manifest or an explicit decision record), not a code tweak.
- **p521:** sparse modulus; `2^(W-1) <= p` is false there (W=576, p≈2^521), so
  `TRIPLE_REF_VAL_WORD`'s third antecedent is unprovable and a `BRIDGE_TRIPLE_REF_TAC`
  build fails at `s3`. p521 needs the overflow-bit route the s2n-bignum reference
  proof uses; it is out of scope here.
- **x86 tripling:** not wired (`post_simulation_x86` has no triple path yet). The
  `build_x86` change admits `k==3` structurally but the downstream path errors
  loudly; no x86 tripling answer is claimed.

## 6. Coverage statement

Official benchmark coverage is now **50/898**, up from 48/898. The two tasks
above carry a real, independently reproduced `make`/`STATEMENT_OK` machine-code
correctness proof **and** passed the s2n-bignum-bench official evaluator
(`OK`, 41 s / 104 s, under the tracked 120 s budget): see
`research/receipts/xcii2-official-eval-triple.{csv,md}` and the canonical ledger
`research/axis-a/coverage.csv` (union of the `xcii1` 48 and `xcii2` 2 receipts).
