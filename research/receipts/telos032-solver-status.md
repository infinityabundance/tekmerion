# TELOS.032 — solver status of the tripling/halving closes (measured, corrected)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Question (external review):** the tripling/halving "reference-function" closes
  report very large inference counts (p256 tripling 230,908,994; p384 tripling
  585,870,159). Are they a SAT close, i.e. is the solver actually invoked, or is
  the cost kernel algebra labelled "algebraic, not SAT"?

## Answer: solver-assisted (verified). The solver is invoked.

The close ends in `BRIDGE_FINISH_KEEP_TAC`, which goes
`CSAT_REFUTE_GEN` → `LRAT_REFUTE_GEN` in `tools/csat_lib.ml`. The SAT step
**shells out to the `cadical` binary** (`csat_lib.ml`, `Sys.command "(cadical
--no-binary --lrat …)"`, failing with `CSAT: cadical did not report UNSAT,
exit …`), and only the LRAT refutation it writes is replayed in the kernel.
The large counts are the kernel replay of the SAT refutation, **not** pure algebra.

## Measured control (exit-127 shim), verbatim

Method: shadow `cadical` on `PATH` with a shim that exits 127, then run the
already-built p256 tripling proof (`.bench/dropin/arm/p256/bignum_triple_p256.native`,
the same artefact the `.correct` pipeline uses) from `.bench/dropin`, capped:

```
$ mkdir -p /tmp/shim127 && printf '#!/bin/sh\nexit 127\n' > /tmp/shim127/cadical && chmod +x /tmp/shim127/cadical
$ /tmp/shim127/cadical --version; echo $?
127
$ CAML_LD_LIBRARY_PATH=…/hol-light-stamp2/_opam/lib/stublibs \
  PATH=/tmp/shim127:/usr/bin:/bin tools/cap.sh 12G -- arm/p256/bignum_triple_p256.native
ANSWER_EXCEPTION: Failure("CSAT: cadical did not report UNSAT, exit 127")
Failed after (user) CPU time of 3.030881: Failure("CSAT: cadical did not report UNSAT, exit 127")
Fatal error: exception Failure("CSAT: cadical did not report UNSAT, exit 127")
(exit 2)
```

With the real solver absent the proof **fails**. Therefore tripling (and, by the
same `BRIDGE_FINISH_KEEP_TAC`, halving) are **solver-assisted**.

### Halving (second control, same method)

Running the built ARM p256 halving proof with `cadical` shadowed by the exit-127
shim fails identically:

```
ANSWER_EXCEPTION: Failure("CSAT: cadical did not report UNSAT, exit 127")
Failed after (user) CPU time of 1.481935
(exit 2)
```

So **all `ref_*` routes (tripling and halving) are solver-assisted**; the earlier
prose did not claim otherwise, and now both controls are recorded.

### Per-task labelling (coverage ledger)

The reviewer's requirement — *every `ref_*` acceptance carries solver-free or
solver-assisted* — is now enforced structurally. `research/axis-a/coverage.csv`
has a sixth `solver` column: **70 accepted = 1 solver-free + 69 solver-assisted**;
every non-accepted row is blank; the single solver-free route is
`arm.bignum_double_p25519` (D1 algebraic residue, `xcii1-doubling-cost-ledger`).
The test `every_accepted_task_carries_a_solver_label` refuses any unlabelled
acceptance or any second solver-free row.

## Consequences for the labels and the README

- `telos032-triple-close.md` / `telos032-half-close.md`: the route is a *reference
  function* whose final residue step is a **certified-SAT** close. The receipts now
  say so explicitly; they never claimed "not SAT" as a proof property, but this
  receipt removes any ambiguity.
- `README.md` solver split is already correct: **1 of 66 solver-free** (ARM
  Curve25519 doubling, the algebraic residue route), **65 solver-assisted**,
  including all 18 tripling/halving tasks.
- The 231M / 586M counts are the cost of *SAT replay*, consistent with the review's
  observation that this is "coverage at a very high cost". Taking these routes off
  SAT (the **D2 recogniser feeding `D2_RESIDUE_FOLD`**, and the multiplication
  column-sum certificate) is the real cost lever.

## Note on generalisation (already run, `xcii2-official-eval-heldout`)

The held-out test the review pre-registered was executed this session: the frozen
`ref_triple`/`ref_half` (decision `telos032-heldout-scope`, prior to verdicts) ran
on p256k1/sm2 — ARM triple+half and x86 half and x86 `_alt` triple **all OK**;
x86 non-alt dual-carry triple **FAIL** (CSAT/ADCX boundary). That is the first
held-out success of the route, and it is solver-assisted like its parents.
