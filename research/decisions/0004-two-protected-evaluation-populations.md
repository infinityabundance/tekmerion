# 0004 — Two complementary protected evaluation populations

- **Status:** Accepted (design and deterministic preregistered registry; no
  reserve spend)
- **Date:** 2026-12-17
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record
  drafted with agent assistance on 2026-12-17; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0004-two-protected-evaluation-populations.md`
- **Related decisions:** `research/decisions/0002-constructor-development-without-human-proofs.md`
  (no human-proof consultation; constructors developed from failure output,
  private corpus and mutated objects), `research/decisions/0003-hf-direct-canonical-sync.md`
  (publishing; unaffected)
- **Related receipts:** `research/receipts/xcii705-two-reserve-populations.md`
  (this decision's implementation receipt), `research/receipts/xcii684-reserve-shape-rule.md`
  (shape-tested witness rule), `research/receipts/xcii678-reserve-classification.md`
  (static public-statement classification), `research/receipts/xcii679-reserve2-run.md`
  and `research/receipts/xcii680-reserve2-kernel-check.md` (spent reserve2 ids)
- **Related artifacts:** `research/sealed/reserve-populations.json` (registry,
  schema `tekmerion.reserve-populations/v1`), `research/sealed/reserve-populations.md`
  (full protocol), `tools/reserve_populations.py`, `tests/test_reserve_populations.py`

## Context

The reviewer required two complementary protected evaluation populations:

- **Population A — supported specification shapes:** measure reliability and
  implementation generalisation on shapes already supported by the frozen
  constructor.
- **Population B — previously unsupported shapes:** measure mathematical
  discovery and algorithmic generalisation on shapes that were not supported.

Selecting only shapes already known to be supported would overestimate
Tekmerion's general reasoning capabilities; the two populations must be distinct
and reported separately. The remaining 33 protected reserve ids and the
shape-tested witness rule (XCII.684) must be preserved. No reserve id may be
spent until a kernel-checked same-shape witness exists.

## Decision

1. **Two disjoint, exhaustive, deterministic populations over the remaining 33
   protected reserve ids.** `research/sealed/reserve-populations.json`
   partitions all 33 ids exactly once. At v1 registration an id is assigned
   **A** iff the canonical witness table has a valid kernel-checked same-shape
   witness for its typed query shape and arch (`tools/reserve_scope.py`
   `evaluate_candidate` `in_scope=true`); otherwise it is assigned **B**.
   Assignments are frozen in the registry.

2. **Current honest state: A = 0/33, B = 33/33, no spend.** The only witnessed
   shape class is `fixed_width_x86_demont_inverse_mod`, whose three reserve ids
   were already spent in reserve2. None of the remaining 33 ids has a
   same-shape witness; all 33 are assigned B and held. `eligible_A=0`,
   `eligible_B=0`, `spendable_total=0`, `reserve_spent=false`. No supported id
   is fabricated and no reserve id, `targets.json`, spent record, coverage cell
   or reserve task list is modified.

3. **Population A follows the existing shape-tested witness rule and selection
   rule.** Eligibility requires `assigned_population == A` plus a valid
   kernel-checked same-shape witness on an exposed target or a private/dev
   corpus routine of the exact same typed query shape and arch (validated
   fail-closed by `tools/reserve_scope.py`; emitted answers, residuals,
   recognised shapes or missing witnesses do not qualify). Selection takes all
   eligible ids sorted lexicographically by task id, up to the preregistered
   batch cap of 4 targets per run; if none qualify, select and spend nothing.

4. **Population B is held under the current frozen constructors.** A B id cannot
   be spent now. It becomes eligible only after:
   - a constructor demonstrates a valid kernel-checked witness for the exact
     same typed query shape and arch on a **non-benchmark private/development
     instance**, recorded with `source_class=private_dev_corpus`,
     `human_proof_consulted=false`, a witness task/routine that is neither the
     reserve target itself nor any benchmark/reserve classification task, and
     the canonical fail-closed witness validation; and
   - a **separate Population B protocol** is preregistered and anchored
     (`tekmerion.reserve-population-b-protocol/v1`, pinned to the registry,
     reserve and task-list digests, with an anchor `.ots` file).
   Selection refuses without both. Consuming the reserve target as its own
   witness or consulting human proofs never creates B eligibility.

5. **No silent migration as capabilities grow.** Capability fields
   (`shape_supported_now`, `private_dev_witness_ready`, eligibility) are
   recomputed deterministically from the current witness table on refresh and
   `--check`, but each id's `assigned_population` and
   `shape_supported_at_registration` are frozen. A B id that later becomes
   supported is flagged `migration_blocked=true` and stays B; moving an id
   between populations requires a new versioned preregistration committed and
   anchored before any run.

6. **Attempt discipline and cap.** Lexicographic ordering; batch cap 4 per run
   (refused above 4); no retry; no cherry-picking; no rerun of spent ids; every
   selected row is reported including refusals/residuals/crashes/caps.

7. **Freeze, hash and anchor sequence with no post-anchor hash change.** The
   registry has no timestamp and no self-hash. The registry sha256 is computed
   externally and recorded in the receipt and in a separate deterministic
   preregistration file. That preregistration is fixed, hashed and OTS-anchored
   **before preflight and before any spend/run**; the anchored bytes are never
   edited or regenerated. Any source-digest change is a new freeze with a new
   preregistration file/hash and a new run; an existing `.ots` anchor is never
   overwritten. The ordered mtimes must show preregistration < `.ots` < reserve
   archive `.ots` < active/spent update < preflight stamp < results.

8. **Isolation, preflight and reporting.** Future runs use the existing jailed
   harness and must pass the preflight gates (blindness with explicit
   publicly-enumerated-reserve relaxation and no blindness claim, freeze
   identity, jail selftest, digest pins, reserve disjointness) and record
   `PREFLIGHT OK`; no network, no human-proof access, capped sequential
   processes. Results have separate `emitted` and `kernel_verdict` columns
   (`kernel_verdict=not-run` when no kernel check ran) and a `session_count`
   note (capped harness sessions, not just verdicts). Report A and B separately
   with their own denominators and session counts; never sum A+B into one rate;
   never pool held-out reserve with development-corpus results; do not claim
   algorithmic discovery without a recorded private/dev same-shape witness.

9. **Honest limits recorded.** Static classification uses public query strings
   only and never opens human proofs. Population B cannot demonstrate
   algorithmic discovery until an actual non-benchmark private/development
   same-shape witness exists; Population A cannot demonstrate reliability on
   remaining reserve ids until a witness-backed A selection runs. No reserve
   spend occurred; no coverage, synthesis or general-reasoning claim is made.

## Consequences

- `tools/reserve_populations.py` is the single deterministic registry/selection
  tool: `--write`, `--check`, `--select A`, `--select B --b-protocol PATH`.
  It validates 33 remaining ids and source digests, refuses drift/tamper,
  refuses B selection without the separate protocol and private/dev witness, and
  never mutates reserve, spent, targets or coverage state.
- The existing reserve3 selector and `tools/reserve_scope.py` remain in force
  and unmodified; the population registry consumes them.
- Population A spend is possible in principle only when a valid same-shape
  witness exists for an assigned A id (none today); a witness-backed run still
  needs a preregistered selection and `PREFLIGHT OK`.
- Population B remains held until a private/dev same-shape witness and a
  separately preregistered B protocol exist; neither is present at XCII.705.
- All 33 protected reserve ids remain intact and unspent.

## Evidence and receipts

- `research/receipts/xcii705-two-reserve-populations.md` — actual commands,
  counts, tests, before/after state checks, changed files and limits.
- `research/sealed/reserve-populations.json` — deterministic registry
  (sha256 `3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329`).
- `research/sealed/reserve-populations.md` — full protocol document.
- `tools/reserve_populations.py`, `tests/test_reserve_populations.py`.
- `research/axis-a/sealed-reserve.json`,
  `research/axis-a/sealed-reserve-spent.json`,
  `research/axis-a/reserve-shape-witnesses.json`,
  `research/experiments/xcii678/reserve-classification.json` — pinned inputs
  (unchanged).
