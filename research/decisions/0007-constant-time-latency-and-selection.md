# 0007 — Constant-time latency assumptions, fixed-latency selection, and loop control

- **Status:** Accepted (typed obligation/certificate extension + development-corpus
  kernel instance; no hardware constant-time claim, no benchmark admission)
- **Date:** 2026-12-17
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>`
- **Decision record:** `research/decisions/0007-constant-time-latency-and-selection.md`
- **Related receipts:** `research/receipts/xcii697-relational-constant-time.md`,
  `research/receipts/xcii710-constant-time-loop-select.md`
- **Related artifacts:** `src/tools/arith_derive/relational_ct.rs`,
  `tests/relational_ct.rs`, `research/dev-corpus/ct-loop/`,
  `research/experiments/xcii710/`

## Context

The XCII.697 instance (`bignum_demont_dev_n4`) is straight-line with no control
flow, so control-flow independence was almost free. The XCII.700 review asked
for (1) a real loop with secret-dependent selection (`cmov`/`csel`/mask)
treated honestly, (2) the fixed-latency policy for `mul`/`umulh` recorded as an
explicit named microarchitectural assumption (defeater), not a proved hardware
fact, and (3) a measured upstream baseline for event-trace infrastructure plus
automatic two-run event-trace theorem generation.

## Decision

1. **Selection is distinguished from control flow.** `relational_ct.rs`
   classifies fixed-latency data selection (`csel`/`csinc`/`csinv`/`csneg`/
   `cinc`/`cinv`/`cneg`/`cset`/`csetm` on ARM; `cmov*` and `set*` on x86)
   separately from true conditional branches. Secret-dependent selection is
   admitted only when the caller supplies the explicit
   `conditional-selection-independence` obligation and the instruction is
   fixed-latency under the explicit policy; otherwise a secret-flag select is
   refused as `SecretDependentFlagPath`. True secret-dependent branches
   (`b.*`/`cbz`/`cbnz`/`tbz`/`tbnz`, x86 `j*`/`loop*`), secret indirect
   control flow and secret flag-branch paths are still refused.

2. **Loops need an explicit public-loop-control obligation.** A direct branch
   whose decoded target is at or before its address is a loop branch and
   requires the `loop-control-independence` obligation and public
   classification of the loop counter/condition state. A secret loop counter or
   secret loop-branch flag is refused as `SecretDependentLoopBound`; a public
   loop counter/flags with the obligation is accepted and discharged.

3. **Hardware latency is a named assumption (defeater), never a proved fact.**
   `LatencyPolicy` carries named `defeaters`/`assumptions` records
   (`LatencyAssumption { mnemonic, assumption }`) and a
   `required_assumptions` set. When a decoded mnemonic is required to carry an
   assumption and none is supplied, certification refuses with
   `MissingLatencyAssumption`. Certificate rendering prints
   `latency-policy`, each `latency-assumption(<mnemonic>)` with the statement
   that it is a caller-supplied model assumption and **not proved from
   hardware**, and the required-assumption list. Existing `LatencyPolicy::new`
   callers keep the empty-assumption default (backward compatible).

4. **Hardware constant time is not proved.** The layer and the HOL Light
   prelude's `uarch_event` model establish instruction-sequence/memory-address/
   event-trace independence under the explicit fixed-latency model assumption.
   They do not prove that hardware executes `mul`, `umulh`, `csel`/`cmov`,
   memory loads or any other instruction in constant time. Microarchitectural
   effects (data-dependent timing, power/frequency side channels) remain
   outside scope, consistent with `SOUNDNESS.md` §A3.

5. **Upstream baseline is measured from public metadata, not prose.** The
   reproducible script `research/experiments/xcii710/upstream_baseline.py`
   counts query-level facts in the public `problems.json` metadata only.
   `SOUNDNESS.md` §A3 states that formal CT proofs exist for all functions used
   by AWS-LC; that sentence is not a count, and the public problem queries do
   not expose routine two-run CT theorems (`functional_correctness` queries
   with both `s1` and `s2` tokens = 0). The measured event-trace safety-spec
   surface is 830 of 898 functional-correctness queries exposing
   `MAYCHANGE [events]`; no claim that all 674/other upstream routines have
   verified two-run theorems is made.

6. **Event-trace theorem generation is a prototype.** The generator
   `research/experiments/xcii710/gen_event_trace.py` emits a deterministic HOL
   Light file from instance metadata, proves the `ensures` safety spec via
   `PROVE_SAFETY_SPEC_TAC`, and derives a generic two-run event-trace theorem
   from that safety theorem using the `prove_run` helper (matching precondition
   conjuncts against goal assumptions). It is verified on the existing XCII.697
   straight-line instance and on the new loop+select development instance. It is
   not a general benchmark admission or a claim about routines lacking metadata.

## Consequences and limits

- The new typed tests cover secret `csel`/`cmov` selection (accepted only with
  the explicit obligation), secret branches (still refused), public loop
  branches (accepted with public counter and loop obligation), secret loop
  bounds (refused), missing named latency assumptions (refused), and
  deterministic certificate rendering.
- The loop+select development instance is a private synthetic routine; its
  kernel-checked theorem is scoped to that routine and its fixed public trip
  count. Dynamic/secret loop bounds remain refused by the typed layer.
- No coverage/evidence ledger cell, benchmark admission, synthesis claim or
  hardware constant-time claim is made. The trusted base is unchanged: no new
  axiom or kernel change.
