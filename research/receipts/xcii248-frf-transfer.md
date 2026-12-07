# XCII.248 — the first live FRF transfer experiment: the coarse family matches, the fine cause does not

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `6ab1365` (XCII.247: FRF hardening)
- Deliverable: build a second forensic ledger for the `madd` obstruction, replay the
  historical XCII.8 repair against it as a *transfer query*, and report the outcome
  honestly.
- **Plane: development-exposed exploration. NOT sealed. NOT a kernel claim. The
  trusted checker never reads this layer.**
- **Result, in one line: the coarse FRF family "disconnected arithmetic boundary
  variable" is shared by XCII.8 and XCII.238, but the fine causes differ — XCII.8
  was a lost flag/dependency relation, XCII.238 was a type under-constraint
  (`sum_s2 : ?word`) — so the historical repair (supply the missing equivalence)
  did NOT transfer. The Fact-Retention Framework's direct-loss trace flagged a
  real but non-causal loss for `madd`, which is the finding: FRF needs a
  typed-provenance/type-checking dimension, not only fact-retention tracing.**

## 1. The hypothesis under test

The reviewer's hypothesis:

> XCII.8 (P-521 signed-overflow: flag `b_0` disconnected from `bit_8(n_8)`) and the
> live `madd` obstruction (carry `c_2` disconnected from `B <= l0 + z_i`) share the
> coarse FRF signature "disconnected arithmetic boundary variable". Both implicate
> `ACCUMULATE_ARITH_TAC`. Therefore the historical repair (supply the missing
> equivalence) should transfer.

The tree says otherwise. XCII.242 instrumented the prologue accumulator close
unguarded and observed the failing step `n2`. The goal `n2` built was:

```
&2 pow 64 * &(bitval carry_s2) +
&((val:(?389321)word->num) (sum_s2:(?389321)word)) =
&(val (read X6 s0)) + ...
```

`sum_s2` is `?389321 word`, a *different* variable from the retained
`sum_s2 : int64`, so `FIRST_X_ASSUM MATCH_ACCEPT_TAC` could never match. Pinning
`(sum_s2:int64)`/`(sum_s3:int64)` closed the accumulator. The carry value was
already eliminated by `MOD_UNIQ`, and `MADD_ADC_CARRY` was emitted but unused — the
carry equivalence was never the blocker (`research/receipts/xcii242-prologue-link.md`
§1–2). Goal 0 then closed at XCII.243 via the pointer/index `csel` lemmas, and
goal 1 at XCII.245, which is where `madd` became `official_accepted`.

## 2. Queries run against the historical XCII.8 ledger

The historical ledger is the committed `research/forensics/xcii8-9.json` (XCII.8–9
replay). It was read, not modified.

- **Family member.** `D-XCII8-MISSING-FLAG` (status `diagnosed`): "the abstraction
  lost the relation between the signed-overflow flag and bit 8 of the top limb,
  leaving the seed carry unconstrained"; scope
  `failure-class: semantic-dependency-loss; one obligation`.
- **Second family member.** `D-XCII8-REPRESENTATION` (status `diagnosed`): the
  equivalent arithmetic form `1 - bitval(bit 8 n_8)` stayed SAT even with
  `TEKMERION_SLICE_CONTROL=full`; only the `~(bit 8 n_8)` form closed.
- **Direct-loss trace.** `trace_unavailable(ROTATION_SEED_FACT)` returns exactly the
  `ACCUMULATE_ARITH_TAC/SUBST_ALL_TAC` use for the P-521 `s9` obligation.
- **Deep trace.** `trace_unavailable_deep(ROTATION_SEED_FACT, [(fact, synonym)])`
  keeps `direct` at that one use; in the baseline fixture the seed is retained
  nowhere (`retained_elsewhere` empty, `derivable = false`). This is the same shape
  the `madd` carry link has (see §4): a required relationship retained nowhere.
- **Repair that worked.** The XCII.9 close supplied `~P <=> bit 8 v` from the
  rotation-seed lemma, then `BRIDGE_FINISH_KEEP_TAC` closed; the unmodified
  evaluator returned `OK` (`research/receipts/xcii9-x86-p521-triple-close.md` §4).

The transfer query asked: if the `madd` defect is the same *fine* cause, then the
carry equivalence — carved either as `carry_s2 <=> (2^64 <= l0 + z_i)` or the
synonym `c_2 <=> (B <= l0 + z_i)` — should be the missing relationship, and
supplying it should matter. The `madd` ledger (§3, §4) says the direct-loss trace
finds the carry equivalence lost, but the fine cause is upstream of it.

## 3. The new ledger — `research/forensics/xcii238-madd.json`

Built only through the `ForensicLedger` API, so it serialises deterministically
(object keys sorted by `BTreeMap`, collections in insertion order). Same schema
`tekmerion.forensics.v1`, `plane: exploration`, `trusted_checker: false`.

- **Assumption** `A-XCII238-MADD-PROLOGUE-KEEP` (class `implementation`): the
  prologue accumulator retention (`ARM_VACCSTEP_KEEP_TAC` per step plus the `n2`
  fold in `prologue_accumulator_close`) does not remove a relationship necessary
  for the remaining obligation, scoped to the ARM `bignum_madd` goal-0 obligation.
- **Use** (the transformation that produced the obstruction): named as
  `prologue accumulator close: ARM_VACCSTEP_KEEP_TAC per step then the n2 fold in
  prologue_accumulator_close` — the real transformation, not a guessed tactic.
  - `required_facts`: the carry equivalence and the typed `int64` digit equation.
  - `retained_facts`: the digit equation *as emitted* (`sum_s2 : ?word`) — and not
    the carry equivalence.
  - `discarded_facts`: the carry equivalence, and an explicit fact naming the type
    defect: "`sum_s2` was emitted with an invented type `?word` (e.g. `?389321
    word`) and could not match the retained `int64` digit equation".
- **Transfer-query use** (added so the deep trace can follow a synonym): requires
  the synonym `c_2 <=> (B <= l0 + z_i)` and retains nothing.
- **Defeaters**
  - `D-XCII238-FAMILY-DISCONNECTED-BOUNDARY` — **Diagnosed**, family-level, spans
    XCII.8 and XCII.238, documented family id
    `family:disconnected-arithmetic-boundary-variable`.
  - `D-XCII238-CARRY-EQUIV-BLOCKER` — **Refuted** via `refute_locally` against the
    recorded `XCII242 FAIL step=n2` failure; scope localised to the `madd` goal-0
    obligation, explicitly not a claim about every obligation.
  - `D-XCII238-TYPE-UNDERCONSTRAINT` — **LocallyResolved** (XCII.242, with goal 0/1
    by XCII.243/245); one obligation, explicitly **not** `UniversallyDischarged`.
  - `D-XCII238-CARRY-LEMMA-NECESSITY` — **Unknown**, no evidence: with the type
    correct, would the carry link still have been needed? `MADD_ADC_CARRY` was
    emitted but unused, so there is no observed failure either way.
- **Failure class** — `representation-incompatibility`, tied to
  `D-XCII238-TYPE-UNDERCONSTRAINT`. The real cause is a type/representation defect,
  so the closest existing class is recorded. **Limitation:** the enum's
  `RepresentationIncompatibility` was defined for "the backend cannot interpret the
  representation it arrives in" (XCII.9), while this defect is a *type variable*
  invented in the emitted term that cannot unify with the retained type. The enum
  has no dedicated typed-provenance class. Per the brief the enum was **not**
  changed; this mismatch is the limitation the experiment exposes.

XCII.247 rules respected: `UniversallyDischarged` never used; `Refuted` carries a
local scope and an on-record observed failure.

## 4. Cross-ledger comparison

| Dimension | XCII.8 (x86 P-521 triple) | XCII.238 (`arm.bignum_madd`) | Shared? | Transferable? |
|---|---|---|---|---|
| Coarse FRF signature | boundary variable disconnected from its defining relation (`b_0` vs `bit_8(n_8)`) | boundary variable disconnected from its defining relation (`c_2` vs `B <= l0 + z_i`) | **yes (family)** | n/a |
| Implicated tactic | `ACCUMULATE_ARITH_TAC` discards `(2^64 <= A) <=> carry_sN` via `SUBST_ALL_TAC` | `ARM_VACCSTEP_KEEP_TAC` per step then `ACCUMULATE_ARITH_TAC` retains the digit equation but not the boolean carry link | partially (both call `ACCUMULATE_ARITH_TAC`) | no |
| Fine cause | semantic dependency loss: the flag equivalence was discarded and the `ival` atom left uninterpreted | type under-constraint: `sum_s2` emitted as `?word`, so it cannot unify with the retained `int64` equation | **no** | **no** |
| Observed failure | SAT residual (CaDiCaL exit 10); probe supplying `E <=> bit 8 n_8` closes | `Failure("XCII242 FAIL step=n2")`; `n2` goal prints `sum_s2 : ?389321 word` | no | no |
| Repair that worked | supply `E <=> bit 8 n_8` (rotation-seed lemma), then re-run the SAT bridge | pin `(sum_s2:int64)`/`(sum_s3:int64)`, rewrite the `s16 -> s0` transport, fully instantiate `MADD_ACC_FOLD`; then XCII.243 pointer `csel` lemmas, XCII.245 goal-1 close | no | no |
| `FRF` direct-loss trace | one direct loss at `ACCUMULATE_ARITH_TAC` | one direct loss at the keep-step close | yes | signal fires, but is not causal for `madd` |
| Derived-elsewhere (`trace_unavailable_deep`) | `derivable = false` in the baseline | `retained_elsewhere` empty, `derivable = false` | yes (same shape) | supplying the synonym does not make it derivable |

## 5. Honest verdict

**The coarse family matched. The fine cause did not. The historical repair did not
transfer.**

The Fact-Retention Framework is a *fact-retention* tracer: it answers "was a
required relationship retained by the transformation?" For `madd` it correctly
answered **no** for the carry equivalence. But that answer was a false lead. The
`n2` step failed *before* it could use the carry link, because the emitted term
carried a fresh type variable `?word` that could not unify with the retained
`int64` equation. Supplying the missing equivalence would not have fixed `n2`.

This is exactly the case the reviewer's hypothesis predicted at the coarse level and
missed at the fine level. The experiment's value is to **narrow the diagnosis**: the
shared coarse signature is real, but the repair does not compose across incidents
unless the fine cause also matches. It also exposes a capability gap — FRF needs a
**typed-provenance / type-checking dimension** alongside fact-retention tracing, so
that a type variable that cannot unify with a retained type is flagged as the defect
rather than reported only as a missing fact.

## 6. What this does and does not establish

**Establishes (within its scope):**

- A second ledger for the `madd` obstruction, serialising deterministically through
  the `ForensicLedger` API.
- That XCII.8 and XCII.238 share the coarse "disconnected arithmetic boundary
  variable" family (documented family id), while their fine causes and repairs
  differ.
- That the FRF direct-loss trace flags a real but non-causal loss for `madd`:
  `trace_unavailable` reports the carry equivalence lost at the keep-step close,
  and `trace_unavailable_deep` follows a synonym but still finds the relationship
  retained nowhere (`derivable = false`).
- That the honest failure class for the `madd` defect is the closest existing
  class, `representation-incompatibility`, with the typed-provenance gap recorded.

**Does not establish:**

- A causal result. This is **one case**, retrospective, with no intervention on a
  live failing proof. It is not a controlled causal experiment.
- A kernel verdict. Nothing here is a checked theorem; it is exploration-plane
  bookkeeping outside the trusted checker.
- A sealed or held-out result. This is development-exposed and the corpus/receipts
  were read during development.
- That the carry equivalence would have been insufficient on its own. That is
  `D-XCII238-CARRY-LEMMA-NECESSITY`, status **Unknown**, with no evidence.

## 7. This is retrospective: `madd` was already closed

`arm.bignum_madd.BIGNUM_MADD_CORRECT` was already `official_accepted` before this
experiment. Per `research/axis-a/coverage-summary.json`, `official_accepted: 254`
of `total: 898` (the count includes `madd`, promoted by XCII.245; the superseded
`x86.bignum_madd` row is separate). The `coverage.csv` row is:

```
"arm.bignum_madd.BIGNUM_MADD_CORRECT","arm","madd","","official_accepted","solver-free","ported","generated:research/receipts/xcii245-zero-trip.md"
```

The XCII.245 receipt records the official evaluator returning judge `OK` with
`PROFILE arm.bignum_madd.BIGNUM_MADD_CORRECT 4.763 OK`. So this experiment does not
repair `madd`; it replays the already-recorded history against the historical
ledger.

## 8. Deliverables and tree

```
?? research/forensics/xcii238-madd.json      (deterministic ledger, 5156 bytes)
?? tests/xcii248_frf_transfer.rs             (5 active tests, 1 ignored generator)
?? research/receipts/xcii248-frf-transfer.md (this file)
```

`git --no-pager diff --stat` is empty: **no tracked file was modified**. In
particular `src/tools/forensics.rs`, `emit.rs`, `arith_derive`, coverage files, HOL
sources, the prelude and `.bench/` were untouched. No additive accessor was needed;
the XCII.247 API was sufficient.

Fixture sha256:

```
6f5733e6f16f9d78cba800200ec88ccf341275538037b18fdb4f5e95dc35d2a3  research/forensics/xcii238-madd.json
```

## 9. Resources

At task start (`AGENTS.md` §7a):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          45          55           0          24          80
Swap:            125          55          70
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  146G  89% /mnt/1tb_kingston
```

Available memory (80 G) is far above 3× the 12 G cap. Everything ran one process at
a time through `tools/cap.sh`; no cap fired.

## 10. Acceptance — exact commands and tails

**1. `tools/cap.sh 12G -- cargo test --offline --test xcii248_frf_transfer`**

```
running 6 tests
test regenerate_the_xcii238_madd_fixture ... ignored, fixture bootstrap: run only to regenerate research/forensics/xcii238-madd.json
test deep_trace_finds_the_direct_carry_loss_and_follows_the_synonym_once ... ok
test the_carry_hypothesis_is_refuted_locally_and_the_type_fix_is_not_universal ... ok
test the_use_retains_the_digit_equation_but_neither_the_carry_link_nor_the_type ... ok
test the_coarse_family_is_shared_but_the_fine_cause_is_not ... ok
test the_ledger_is_deterministic_and_matches_the_committed_fixture ... ok

test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1291765 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

**2. `tools/cap.sh 12G -- cargo test --offline --test xcii233_forensics`**

```
running 10 tests
test a_bare_prefix_cannot_discharge_and_a_partial_reference_is_refused ... ok
test a_local_repair_cannot_discharge_universally ... ok
test a_use_with_an_unknown_assumption_is_refused ... ok
test regenerate_the_xcii8_9_fixture ... ignored, fixture bootstrap: run only to regenerate research/forensics/xcii8-9.json
test refutation_is_local_and_countermodel_scoped ... ok
test refuted_requires_evidence_and_stale_does_not ... ok
test deep_trace_follows_equivalences_and_reports_derivability ... ok
test the_two_failure_classes_are_distinct ... ok
test trace_unavailable_finds_the_lost_flag_relationship ... ok
test the_ledger_is_deterministic ... ok

test result: ok. 9 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1291798 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

**3. `tools/cap.sh 12G -- cargo test --offline`** (aggregated)

```
test result: FAILED lines: 0
error[ lines: 0
test result: ok blocks: 167
total_passed=1596 total_failed=0 (ignored 9, including doc-tests)
cap.sh: group=1291839 rc=0 sampled_group_peak_rss_kb=267588 max_process_vmhwm_kb=237000
```

**4. `tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`**

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.06s
cap.sh: group=1295912 rc=0 sampled_group_peak_rss_kb=49076 max_process_vmhwm_kb=27744
```

**5. `git --no-optional-locks status --short` and `git --no-pager diff --stat`**

Captured before this receipt was written:

```
?? research/forensics/xcii238-madd.json
?? tests/xcii248_frf_transfer.rs
```

Final state, after this receipt was written:

```
$ git --no-optional-locks status --short
?? research/forensics/xcii238-madd.json
?? research/receipts/xcii248-frf-transfer.md
?? tests/xcii248_frf_transfer.rs

$ git --no-pager diff --stat
(empty)
```

## 11. Stop condition

Deliverables D1–D3 are present: the deterministic `madd` ledger, the active test
target plus ignored generator, and this receipt. Acceptance 1–5 ran with the tails
above. The honest outcome **contradicts the reviewer's transfer hypothesis at the
fine level**: the coarse family matched, the fine causes differed, and the
historical repair did not transfer. That is the expected result and is reported as
such.
