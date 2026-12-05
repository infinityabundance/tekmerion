# Evaluation tiers S1–S4 (T11.10.1)

This document declares the four evaluation tiers. Every claim must name the tier it
belongs to. The tiers are ordered by increasing independence from the material the
compiler was developed against; a result at one tier does not imply a result at the
next.

The five claims these tiers serve — coverage, dependency-closed assurance,
independent synthesis, generalisation, and frontier superiority — are separated in
[`../CLAIMS.md`](../CLAIMS.md). The sealed-evaluation machinery and manifest schema
are in [`tekmerion-sealed.md`](tekmerion-sealed.md). The withholding protocol is
[`withholding.json`](withholding.json).

> **Current status.** The **253** accepted answers belong to **S1**, with disclosed
> exposure. No S2, S3 or S4 evaluation has been run, and no result at those tiers is
> claimed. S1 completion never retroactively makes the public corpus unseen
> (T11.10.4).

## S1 — Public-corpus reconstruction

**What it is.** The 898 functional-correctness tasks of the pinned
`s2n-bignum-bench v1.1` corpus, reconstructed by the compiler after the corpus and
its reference proofs were visible during development. This is the tier of the
current 253 accepted answers.

### Admission conditions

1. The task set is the fixed public corpus at one pinned revision (898 tasks:
   463 ARM + 435 x86); the denominator is not changed.
2. One frozen compiler revision produces the answers; any answer the current tree
   cannot re-emit is `superseded`, not silently retained.
3. The unmodified official evaluator adjudicates every task; a task is accepted
   only on its own `OK`, with its object bytes bound.
4. **All** historical exposure is disclosed: which families and routines were used
   during development, the token-level similarity classification, and the
   construction-origin ledger (`generated` / `transplanted`), including every
   disclosed staged-proof port.
5. Every accepted answer carries a genuine-session dependency-closed replay
   (axiom mask exactly `{ETA_AX, SELECT_AX, INFINITY_AX}`, zero hypotheses) or is
   explicitly excluded.
6. S1 is labelled *retrospective*. It is never described as blind, held-out, or
   generalisation.

### Current status

- Coverage: `research/axis-a/coverage-summary.json` → `official_accepted: 253`,
  `total: 898`, `unsupported: 643`, `official_failure: 0` (28.17 %).
- Dependency closure: `research/receipts/xcii25-dependency-closed-replay.json` →
  `current_artefact_closure: {closed: 253, total: 253}`.
- Disclosed exposure: `README.md` records 71 text-ports, 67 ambiguous (`mixed`),
  115 text-structural (114 generated + one disclosed port), and a construction
  ledger of 209 generated / 44 transplanted / 0 unrecorded. It states that the
  tactics were developed with reference to the upstream proofs.
- So the current 253 are **S1, partial (253/898), with disclosed exposure**.

### What S1 completion would require

898/898 accepted under one frozen compiler, with the full exposure disclosure and a
genuine-session dependency-closed replay for every accepted answer. Even then the
result is S1: the corpus was visible during development.

## S2 — Sealed family transfer

**What it is.** Whole families are withheld during development. The evaluator — not
the compiler developer — selects the family, supplies the object bytes,
specifications and statuses, and holds the validation proofs. The compiler is
frozen (tag and digest recorded) before the run and is not modified per target.

### Admission conditions

1. The family was **not** used during development, and the project has not read its
   upstream proof text before the freeze. The reading history is part of the seal.
2. An external evaluator supplies the objects, specifications, per-target status,
   and validation proofs; the supplier identity and transfer record are evidence.
3. The engine is frozen by tag and digest before the run; the manifest, environment
   and configuration digests are recorded; the run is single-pass.
4. Validation proofs are hashed into the manifest and excluded from the
   construction working directory and every load path for the whole run
   (`tekmerion-sealed.md` §6).
5. Outcomes are recorded per task as `proved` / `refused` / `crashed`; "cannot
   prove" is never merged with "counterexample found".
6. Deliberately wrong binaries and specifications are included and expected to be
   `refused`.
7. An independent adjudicator (or kernel run) checks every emitted answer;
   `proved` from the harness is not a correctness claim until then.
8. The result names S2 in the same sentence as the number.

### Current status

Not run. The harness is built (`tools/sealed_bench.py`), the protocol is fixed
(`tekmerion-sealed.md`), and the self-test corpus is synthetic. No real withheld
family exists in the repository; `research/axis-a/sealed-results.csv` contains
only `synthetic=true` rows. No S2 result is claimed.

### What S2 would establish

That the frozen engine transfers to a family it was not developed against, with
the exposure controlled by an external party rather than disclosed after the fact.

## S3 — Post-freeze new binaries

**What it is.** The code is **new**, not merely unseen: an independent party (or a
script written before the freeze) supplies equivalent implementations of known
routines — renamed registers, rescheduled instructions, novel loop structures — and
the frozen compiler runs on the variant's bytes.

### Admission conditions

1. The variant objects are generated **after** the compiler freeze, by a party or
   script that did not tune them to the compiler. The generation script is frozen
   with the experiment.
2. Each variant is proved equivalent to the original before the compiler runs, using
   s2n-bignum's `ensures2`/`equiv.ml` in the genuine session (link T10.8.1). The
   equivalence proof is evidence about the variant; it is not a compiler result.
3. The frozen compiler consumes the variant's object bytes and specification with
   no project-specific source change after the freeze.
4. The transformations are declared in advance (register renaming, instruction
   rescheduling, loop restructuring) so a pass cannot be attributed to an
   undeclared change.
5. Per-task outcomes and independent adjudication follow the S2 rules.
6. The result names S3 in the same sentence as the number.

### Current status

Not run. No variant binaries, no equivalence proofs, and no post-freeze compiler
run exist. No S3 result is claimed.

### What S3 would establish

That the engine handles genuinely new machine-code arrangements, not merely a
routine name or family it has not been pointed at.

## S4 — External industrial routines

**What it is.** Routines supplied by an external industrial party, with no
project-specific source change: real deployment code, its specification, and a
withheld validation proof.

### Admission conditions

1. The objects and specifications come from the external party, with provenance
   (build, toolchain, deployment context) and the transfer recorded.
2. The project makes **no** routine-specific source change after the freeze; any
   needed change is a new freeze and a recorded decision.
3. The validation proof (or counterexample record) is supplied and withheld for the
   whole run.
4. The specification is the party's, not one rewritten by the project to fit the
   implementation; adequacy of the specification to intent is a separate obligation.
5. Outcomes, independent adjudication, and environment/resource accounting follow
   the S2 rules, with the industrial provenance stated.
6. The result names S4 in the same sentence as the number.

### Current status

Not run. No external industrial routine, specification or transfer record exists.
No S4 result is claimed.

### What S4 would establish

That the engine is useful on code it did not choose, against a specification it did
not write, with evidence an external party can audit.

## Tier discipline

- Every claim names its tier. "S1 with disclosed exposure" is not S2, S3 or S4.
- Completing S1 at 898/898 does not make the public corpus unseen, and does not
  confer independent synthesis, generalisation, or frontier superiority.
- The tier of a result is fixed before the run, by the supplier and freeze records,
  not assigned after the outcome is known.
- A refusal, a crash, or a negative result at any tier is a reportable result; it is
  not relabelled as a different tier or omitted.
