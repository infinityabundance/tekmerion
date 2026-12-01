# Research cycle — p521 guarded small-multiple close (and the strongest intended theorem)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Purpose:** one *completed* research cycle (Study → Design → Implement → Prove →
  Measure → Criticise → Reflect) around a single consequential mechanism, and a
  written statement of the strongest theorem Tekmerion intends to establish. This
  responds to the supervision panel: *complete one cycle, not twenty initiatives;
  write the strongest theorem before you can prove it; keep truth, evidence and
  execution distinct.*

## 0. The strongest theorem we intend (the target, not yet proved)

The end goal, in three separated layers, is:

```
Admit (b : bytes) (c : certificate) (s : spec) ⇒ Valid s
```

where `b` is the **actual executable subj ect**, `c` its certificate, `s` the exact
specification; `Valid` is defined against an **independently specified semantics**,
never against the checker. Working backwards, `Admit` decomposes into the five
notions the panel separated, and none implies another:

| Layer | Theorem shape | Current status |
|---|---|---|
| mathematical semantics | `Valid s` defined in a pure model | per-family certificates (this cycle: p521) |
| logical calculus | inference rules preserve truth | HOL Light kernel (trusted) |
| certificate checker | `Accepts c s ⇒ Deriv c s` | not built (certs not separate artefacts yet) |
| executable checker | running binary implements the checker | not built (TELOS.017) |
| assurance system | `Admit` decision stays justified as subjects evolve | registry has evidence; `Admit` not formalised |

**Honest reading:** 72/898 accepted proves *proof generation on a corpus*. It does
**not** prove the checker, and a sound checker would not generate these proofs.
Both are needed; neither substitutes for the other.

## 1. Study

p521 tripling spec: `n < p_521 ⟹ bignum(z,9) = (3·n) MOD p_521`, `p = 2^521−1`,
W=576. Two facts decide the mechanism: (i) the spec is **guarded** (`n < p`), and
(ii) `3n < 3p < 2^523 ≪ 2^576`, so the small multiple fits in one W-bit word.

## 2. Design

Because the input is already canonical, the high-modulus normaliser (`ref_norm`)
is unnecessary — and its theorem `TRIPLE_REF_VAL_WORD` is inapplicable here anyway
(its `2^(W-1) ≤ p` hypothesis fails: 2^575 > p). The right abstraction is the
**guarded raw route**: compose the already-proven `ref_add`/`ADD_REF_VAL` twice:

```
ref_add (word p) (ref_add (word p) x x) x ,  val x < p
  ⟹ value = ((2x mod p) + x) mod p = (3x) mod p
```

This is the *complement* of `ref_norm`: guarded specs use the raw composition,
unguarded specs use normalise-then-compose. One reusable insight, two instances.

## 3. Implement

- `tools/bridge_triple_ref.ml`: `TRIPLE_RAW_VAL_WORD` + `BRIDGE_TRIPLE_RAW_REF_TAC`
  (no `ref_norm`; `val x < p` taken from the guard, as `BRIDGE_HALF_REF_TAC` does).
- `emit.rs`: a guarded-triple post (`STRIP_TAC`, ends in the raw tactic) selected
  by `op == "triple" && !spec.guard.is_empty()`; the unguarded p256/p384 tactic
  path is unchanged (byte-identical tactics; only the shared support file grows).

## 4. Prove

`TRIPLE_RAW_VAL_WORD hyps=0` (kernel-checked; a *pure consequence* of `ADD_REF_VAL`
+ `TRIPLE_MOD_ADD`, no new axioms). Independently re-run by the orchestrator.

## 5. Measure

Official evaluator (`xcii2-official-eval-p521`, tracked 120 s budget): **ARM OK
(106.8 s), x86-alt OK (72.2 s), x86 non-alt FAIL** (`CSAT exit 10`, 27 s). Coverage
70 → 72; tripling 14/15.

## 6. Criticise (self-review before anyone else)

- **The one failure is real, not a timeout.** The non-alt x86 p521 shape
  (`adcx` doubling + `subq`/`movl $512`/`sbbq` fold) is not the plain
  add-then-subtract the two-`ref_add` model expects. Fixing it needs a shape-aware
  model of that specific fold — a *third* tripling sub-shape.
- **Headroom risk.** `arm.bignum_triple_p521` at 11.0% headroom is **fragile**; on
  a slower grader it could drop. The cost is the SAT slice, not the field — halving
  on the same curve is 6.6 s. This is exactly the case for the algebraic (non-SAT)
  close.
- **Solver-assisted.** This close is a SAT close (exit-127 confirmed family-wide);
  it is not proof-economy progress, only coverage.
- **The strongest theorem is untouched by this cycle.** No certificate artefact,
  no independent checker, no executable-correspondence step. This cycle is *proof
  generation*, one of five layers.

## 7. Reflect

What transferred: "p<=near the word top" and "p sparse/Mersenne" are **not** the
right axes for the tripling close — the **guard** is. The reusable rule is:
*guarded small-multiple ⇒ raw `ref_add` composition; unguarded ⇒ normalise first*.
That rule, not the p521 constant, is the contribution; it would have closed ARM and
x86-alt without knowing p521 at all. The lesson from the panel holds: prefer the
abstraction (guarded vs unguarded) over the case (this prime, that routine).

**Next cycle (highest leverage):** the **xfail shape** (x86 non-alt p521) and the
**D2 recogniser** share one need — a *shape-aware* accumulator model that captures
the `adcx`-doubling + `subq $512`/`sbbq` fold. That is the same machinery the
multiplication/Montgomery block needs (weighted-limb + dual-carry + range), so it
compounds; it is the right next single mechanism, ahead of any further per-op tactic.
