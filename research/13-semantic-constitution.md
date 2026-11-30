# 13 — Semantic Constitution (XI.E.1)

For each verification subject, what the semantics covers and what it deliberately does not. A
guarantee is scoped to exactly these rows; anything absent is a gap, not a silent assumption.

- **Date:** 2026-11-30
- **Companions:** `08-TNPS-SEMANTICS.md`, `12-eight-layers.md`, `assumptions.json`.

Legend: **modelled** = the semantics covers it and the checker uses it; **N/A** = the subject
cannot exhibit it; **gap** = not modelled, so no claim may depend on it.

## Subject 1 — the native word logic (`src/native/*`)

| Concern | Status | Note |
|---|---|---|
| Decoding | **modelled** | `Term`/`Cnf`/LRAT/certificate grammars (`08` §1) |
| Memory | **N/A** | no memory; terms are fixed-width words |
| Exceptions | **N/A** | no exceptions in the logic |
| Alignment | **N/A** | no addresses |
| Translation | **modelled** | deterministic Tseitin blast, closed by checked RUP/LRAT |
| Concurrency | **N/A** | single-threaded acceptance |
| Interference | **N/A** | no shared state in the acceptance relation |
| Initialisation | **N/A** | no mutable state |
| Termination | **modelled** | acceptance is a decidable traversal of a finite DAG |
| Timing | **N/A** | no timing property is claimed |
| Observation | **modelled** | the proposition derived by the named root step |

**Gap that matters:** there is **no instruction semantics** here. A native theorem is about a word
formula, not about a program's execution (IX.7/IX.14).

## Subject 2 — an s2n-bignum ARM routine (HOL Light)

| Concern | Status | Note |
|---|---|---|
| Decoding | **modelled** | `arm/proofs/arm.ml` instruction semantics, derived from the object bytes |
| Memory | **modelled** | aligned load/store over the routine's frame |
| Exceptions | **gap** | ARM exceptions are not modelled |
| Alignment | **modelled** | alignment is a proof obligation |
| Translation | **modelled** | word/bit-level semantics via `ARM_STEP_TAC` and the residue certificates |
| Concurrency | **N/A** | routines are sequential |
| Interference | **gap** | no other-thread/interrupt interference is modelled |
| Initialisation | **modelled** | input registers and memory are constrained by the precondition |
| Termination | **modelled** for straight-line routines; **gap** for loops |
| Timing | **gap** | constant time is *not* established by these proofs (sequential model) |
| Observation | **modelled** | final memory and registers appearing in `_CORRECT` |

## Subject 3 — x86

**Gap.** There is no structural x86 route (V7.12/V8.20). x86 claims are limited to the frozen
sealed replay set.

## Subject 4 — physical systems

**N/A.** No numerics/units/tolerance/uncertainty model exists. No claim about a physical system is
made.

## What this Constitution changes

It makes the word "correct" unusable without a subject. A theorem is correct *for the semantics in
this table*; every gap row is a place where a stronger claim would be unsupported. In particular:
no native instruction-level claim, no x86 structural claim, no constant-time claim, and no physical
claim may be read off any result in this repository.
