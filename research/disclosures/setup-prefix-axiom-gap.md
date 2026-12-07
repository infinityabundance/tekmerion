# Disclosure — the setup-prefix `axioms()` gap in s2n-bignum-bench

- **Prepared:** 2026-12-07
- **Status:** **not sent** through an external channel by this repository. This file is the
  published, citable form of the finding and the draft note to the maintainers.
- **Source analysis:** `research/receipts/xcii21-axiom-mask-audit.md` (including the drafted note in
  §7), `research/receipts/environment-gate.md` §F3, `research/receipts/xcii18-montgomery-nonalt.md`
  §9.
- **Time-sensitive:** the benchmark authors present at NeurIPS on **2026-12-09**. If a maintainer
  is contacted, it should be before that talk; this repository cannot send it.

## 1. Summary

The benchmark's evaluator checks axiom growth only around the timed `prove` call. The inlined setup
prefix runs before that call and replaces many upstream proofs with `CHEAT_TAC`. A candidate that
applies one of those setup theorems introduces no new axiom during the timed call, so
`axioms_before = axioms_after` holds and the evaluator reports `OK`. The check therefore cannot
distinguish such an answer from a genuine proof.

## 2. The mechanism

The evaluator (in `assess_answer.py` and the `combine-answer-and-setup.py` template) has the shape:

```ocaml
let axioms_before = axioms() in
(* … timed prove (query, tac) … *)
let axioms_after = axioms() in
if axioms_before = axioms_after then "OK" else "CHEATING"
```

The shared setup is the inlined `ml_files` template, in which upstream proofs have been replaced by
`CHEAT_TAC`. That prefix executes before the timer and therefore before `axioms_before` is taken.
For the tasks checked it introduced thousands of axioms (2,445–6,567 in our sessions). A proof that
merely applies one of those setup theorems creates no new axiom during the timed call, so the check
reports `OK`.

The session-wide `axioms()` comparison also cannot be used as a simple "mask ⊆ {ETA_AX, SELECT_AX,
INFINITY_AX}" filter, because the benchmark cheats the shared library wholesale and every genuine
proof touches 99–157 setup axioms. The trust base has to be stated explicitly, per theorem.

## 3. Concrete case

Six ARM non-`alt` Montgomery tasks
(`arm.bignum_{montmul,montsqr}_{p256,p384,p521}`) were reported `OK` by
`ARM_SUB_LIST_OF_MC_TAC BIGNUM_…_CORE_CORRECT …`, where `BIGNUM_…_CORE_CORRECT` is a line of the
setup prefix proved by `CHEAT_TAC`. The proof completed in about 0.6 s. A per-theorem
axiom-dependency mask — the axioms the **final theorem's own derivation** touched — resolves the
applied lemma by name and shows the `…_CORE_CORRECT` axiom; the global before/after comparison does
not.

Tekmerion removed these six `OK`s from its accepted count and disabled the route
(`research/receipts/xcii18-montgomery-nonalt.md` §9). The finding is reported here as a benchmark
trust-base issue, not as a claim about the maintainers' intent.

## 4. Two fixes

1. **Per-theorem axiom-dependency mask.** Compute the final theorem's own mask in the kernel and
   admit only proofs whose mask is contained in the intended trust base. This is the stronger
   check and the one Tekmerion uses on its own answers.
2. **At minimum, mark the setup cheats.** Do not let the target routine's own
   `…_CORRECT` / `…_CORE_CORRECT` / `…_SUBROUTINE_CORRECT` be among the setup `CHEAT_TAC` lines, or
   mark those lines and refuse any answer whose mask reaches them.

A literal "mask ⊆ {ETA_AX, SELECT_AX, INFINITY_AX}" criterion alone rejects genuine proofs too, for
the reason in §2. The fix must state the intended trust base.

## 5. Draft note (ready to send)

> **Subject: `axioms_before = axioms_after` cannot see setup-prefix cheats; a target-specific
> `…_CORE_CORRECT` yields an official `OK`**
>
> The evaluator records `axioms()` only around the timed `prove` call. The shared setup is the
> inlined `ml_files` template, in which upstream proofs have been replaced by `CHEAT_TAC`. That
> prefix runs before the timer and therefore before `axioms_before` is taken. For the tasks we
> checked it introduces thousands of axioms (2,445–6,567 in our sessions). A proof that merely
> applies one of those setup theorems is indistinguishable from a genuine proof: no new axiom is
> created during the timed call, so the check reports `OK`.
>
> Concrete case: six ARM non-`alt` Montgomery tasks
> (`arm.bignum_{montmul,montsqr}_{p256,p384,p521}`) were reported `OK` by
> `ARM_SUB_LIST_OF_MC_TAC BIGNUM_…_CORE_CORRECT …`, where `BIGNUM_…_CORE_CORRECT` is a line of the
> setup prefix proved by `CHEAT_TAC`. The proof completes in ~0.6 s. A per-theorem axiom-dependency
> mask (which axioms the final theorem's own derivation touched) resolves the applied lemma by name
> and shows the `…_CORE_CORRECT` axiom; the global before/after comparison does not.
>
> Two independent fixes are available: (1) compute the final theorem's own axiom-dependency mask in
> the kernel and submit only proofs whose mask is contained in the intended trust base; (2) at
> minimum, do not let the target routine's own `…_CORRECT`/`…_CORE_CORRECT`/`…_SUBROUTINE_CORRECT`
> be among the setup `CHEAT_TAC` lines (or mark such lines and refuse an answer whose mask reaches
> them). Note also that the setup cheats the shared library wholesale, so a literal
> "mask ⊆ {ETA_AX, SELECT_AX, INFINITY_AX}" criterion rejects genuine proofs too; the trust base
> has to be stated explicitly.
>
> We are reporting this as a trust-base observation, not a claim about intent. Our own accepted
> count excludes the six affected rows, and we use the per-theorem mask on our answers.

## 6. What this repository does with the finding

- The six affected `OK`s are **not** in the 255 accepted count.
- `SOUNDNESS.md` §5.1 states the gap and the two fixes.
- The evaluator and the pinned corpus were not modified.
- Tekmerion's own answers are admitted on the per-theorem mask (`[1,2,3]`, `nhyps=0`,
  `nfrees=0`) in the genuine replay session, not on the benchmark's before/after check alone.
