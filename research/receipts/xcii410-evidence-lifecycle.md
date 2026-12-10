# XCII.410 — regeneration preserves negatives and the lifecycle is replayed in order

**Status.** **Positive result (bookkeeping + validation).** Two defects are
closed at their root:

1. **T11.68.6** — regeneration no longer silently erases or promotes a known
   classification. Every generated cell now names the policy that produced it,
   and a disagreement with the committed authoritative row is written into the
   output as data: the dimension, the committed and regenerated values, the
   policy, the committed row's own reason, the regenerated reason, and whether
   the difference is a negative-preservation violation. A row-by-row regression
   test refuses a committed `no -> unknown`/`yes` or `yes -> no` that has no
   recorded policy difference.
2. **T11.68.7** — current status is no longer `events - reinstatement_events`.
   It is derived by replaying an ordered, validated event stream
   `S_{k+1} = Apply(S_k, E_k)`. A repeat of the lifecycle
   (accept → supersede → reinstate → supersede) now ends `superseded`; the set
   subtraction reported it as current. Illegal transitions are refused.

The 256th row (`x86.bignum_madd.BIGNUM_MADD_CORRECT`) is the worked case: the
generator does not reproduce its committed `no/no/no` from the same sources, so
all three differences are recorded with a named policy and a reason, and the
regression test passes on the tree because the differences are data.

**Date.** 10 December 2026. **Queue items.** T11.68.6, T11.68.7.

`free -g` before the runs: `available 58` GB (≥ 3 × 8G). Every run below went
through `tools/cap.sh 8G`.

## 1. The two defects

**A. Regeneration erased or upgraded known negatives.** The historical
regeneration in XCII.407 reported
`independently_constructed yes=0 no=44 unknown=212` and
`currently_admissible yes=256 no=0 unknown=0`, while the committed authoritative
row for the 256th row says `independently_constructed=no`,
`currently_reproducible=no`, `currently_admissible=no`. The generator was
applying a different (weaker) policy without recording it.

**B. Supersession was set subtraction.** `events - reinstatement_events` cannot
represent repeated lifecycles. With accept → supersede → reinstate → supersede,
a reinstatement exists in the set, so subtraction said "not superseded" even
though the last transition was a supersession.

## 2. Policy fields in the schema (T11.68.6)

The generated table gains four columns beyond the dimension values and reasons:

| column | value |
|---|---|
| `construction_policy` | `withholding-protocol-v1` |
| `admission_policy` | `reviewer-conjunction-v1` |
| `reproducibility_policy` | `emission-census-v1` |
| `policy_differences` | JSON array of recorded differences (empty when none) |

Each `policy_differences` entry has the shape

```json
{
 "dimension": "independently_constructed",
 "committed": "no",
 "regenerated": "unknown",
 "policy": "withholding-protocol-v1",
 "authoritative_reason": "<the committed row's reason, verbatim>",
 "generated_reason": "<the reason this run produced>",
 "note": "<the policy's definition>",
 "regression": true
}
```

The generator reads the committed table
`research/axis-a/evidence-dimensions.csv` (read-only) before writing its own
output, so the difference is against the authoritative source, not against the
run's own output. `--check-dimensions PATH` re-reads both tables and applies the
negative-preservation rule:

* a committed `no` that becomes `unknown` or `yes` is a regression;
* a committed `yes` that becomes `no` is a regression;
* a committed `yes` that becomes `unknown` is allowed (an unavailable input is
  honestly less certain, never a promotion);
* a regression is allowed only when the regenerated row carries a
  `policy_differences` entry for that dimension with a non-empty policy and
  reason.

## 3. The worked 256th-row comparison

Committed authoritative row (read, not edited):
`research/axis-a/evidence-dimensions.csv`, `x86.bignum_madd.BIGNUM_MADD_CORRECT`.

| dimension | committed | regenerated | policy | recorded as |
|---|---|---|---|---|
| `historically_accepted` | yes | yes | `frozen-official-eval-v1` | match |
| `valid_proof` | yes | yes | `official-accepted-and-dependency-closed-v1` | match |
| `dependency_closed` | yes | yes | `dependency-closed-mask-1-2-3-v1` | match |
| `artifact_bound` | yes | yes | `artifact-binding-sha256-v1` | match |
| `statement_bound` | yes | yes | `specification-derived-statement-v1` | match |
| `revoked` | no | no | `ordered-evidence-lifecycle-v1` | match |
| `currently_reproducible` | no | unknown | `emission-census-v1` | regression, reason recorded |
| `independently_constructed` | no | unknown | `withholding-protocol-v1` | regression, reason recorded |
| `currently_admissible` | no | yes | `reviewer-conjunction-v1` | regression, reason recorded |

The committed reasons are carried verbatim into the entries, and the policy
notes state why the generator cannot reproduce them from its inputs:

* `currently_reproducible`: the committed row treats the absence of a current
  emission as a known negative ("the live emitter does not yet emit a candidate
  the sealed path accepts"); `emission-census-v1` treats a missing emission row
  as `unknown`, and a recorded mismatch as `no`.
* `independently_constructed`: the committed row was classified
  "hand-guided/templated" by XCII.406; `coverage.csv` records
  `construction = generated:research/receipts/xcii403-madd-closure.md`, and
  `withholding-protocol-v1` does not infer hand-guidance from a coverage row, so
  it returns `unknown`. Turning this into a first-class `hand-guided` record is
  T11.68.8, not a silent reclassification here.
* `currently_admissible`: the committed row was held `no` because no strict
  bound observation exists; `reviewer-conjunction-v1` does not require a bound
  observation as a conjunct, so it returns `yes`. The generator records the
  difference rather than adopting the stricter rule silently.

The remaining 211 differences are `currently_reproducible yes -> unknown` on
rows whose recorded emitter digest is stale relative to the emitter built now;
each is recorded with `policy=emission-census-v1`. The run summary is
`policy_differences 212 rows 3 negative-preservation` (211 rows with one
non-regression difference, plus the 256th row with three regressions).

## 4. The regression test

`tests/evidence_lifecycle.rs`:

* `regenerated_dimensions_preserve_authoritative_negatives` regenerates the table
  in historical mode to a temp file and runs `--check-dimensions` against the
  committed authoritative CSV. It asserts success, `policy_regressions 0`, and
  that the 256th row's `independently_constructed no->unknown` and
  `currently_admissible no->yes` differences are present.
* `a_synthetic_no_to_yes_promotion_is_refused` writes a one-row authoritative
  table with `independently_constructed=no` and a regenerated table with `yes`
  and an empty `policy_differences`; the checker exits non-zero and names
  `demo.SYNTHETIC_CORRECT:independently_constructed:no->yes:no-policy-difference`.
* `a_recorded_policy_difference_allows_the_change` is the same promotion with a
  named policy and reason and asserts success, so the check is not vacuous.

`--check-dimensions` on the regenerated tree table:

```
$ tools/cap.sh --timeout 480 8G -- python3 tools/evidence_dimensions.py \
    --check-dimensions /tmp/t1168-new.csv
rows 256
dimensions_checked 2304
policy_differences_recorded 214
allowed_transitions 0
policy_regressions 0
policy-difference x86.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible no->unknown policy=emission-census-v1 regression=True
policy-difference x86.bignum_madd.BIGNUM_MADD_CORRECT independently_constructed no->unknown policy=withholding-protocol-v1 regression=True
policy-difference x86.bignum_madd.BIGNUM_MADD_CORRECT currently_admissible no->yes policy=reviewer-conjunction-v1 regression=True
cap.sh: group=438378 rc=0 sampled_group_peak_rss_kb=25032 max_process_vmhwm_kb=30524
```

## 5. Ordered lifecycle replay (T11.68.7)

`research/receipts/supersession-events.json` is extended to schema
`tekmerion.supersession-events/4` by an appended `lifecycle_events` array. The
existing `events`, `reinstatement_events` and `identity_events` arrays are
unchanged (verified equal to `HEAD`). The ordered stream for the real task is

```
accept    proposed  -> accepted    research/receipts/xcii58-official-eval-madd-shifts.csv
supersede accepted  -> superseded  research/receipts/xcii81-superseded-madd.md
reinstate superseded-> accepted    research/receipts/xcii403-madd-closure.md
```

Each event binds `task`, `artifact` (plus `artifact_sha256`), `event`,
`previous_state`, `new_state`, `receipt` and `policy`. `replay_lifecycle_events`
requires the declared previous state to equal the replayed state and the
`(previous, new)` pair to be one of
`accept: proposed->accepted`, `supersede: accepted->superseded`,
`reinstate: superseded->accepted`; anything else is refused. A schema `/4`
document without `lifecycle_events` is refused; an older document falls back to
the legacy subtraction only so it still loads.

**Repeated lifecycle (the defect).** A synthetic four-event stream
accept → supersede → reinstate → supersede:

```
$ tools/cap.sh --timeout 300 8G -- python3 tools/evidence_dimensions.py \
    --replay-events /tmp/.../four.json
  demo.SYNTHETIC_CORRECT: superseded
schema tekmerion.supersession-events/4
events 4
accepted_states 0
superseded_states 1
refused 0
cap.sh: group=438447 rc=0 sampled_group_peak_rss_kb=26164 max_process_vmhwm_kb=31348
```

Set subtraction on the same four steps would report "not superseded" because a
reinstatement exists; the replay reports `superseded`.

**Illegal transition.** accept → reinstate (a reinstatement of a task that is
not superseded) is refused:

```
$ tools/cap.sh --timeout 300 8G -- python3 tools/evidence_dimensions.py \
    --replay-events /tmp/.../bad.json
  demo.SYNTHETIC_CORRECT: accepted
schema tekmerion.supersession-events/4
events 2
accepted_states 1
superseded_states 0
  refuse event[1]:demo.SYNTHETIC_CORRECT:illegal-transition:reinstate:accepted->accepted
refused 1
cap.sh: group=438476 rc=1 sampled_group_peak_rss_kb=25160 max_process_vmhwm_kb=30740
```

**The real stream** still yields the 256th row accepted:

```
$ tools/cap.sh --timeout 480 8G -- python3 tools/evidence_dimensions.py \
    --replay-events research/receipts/supersession-events.json
x86.bignum_madd.BIGNUM_MADD_CORRECT: accepted
schema tekmerion.supersession-events/4
events 3
accepted_states 1
superseded_states 0
refused 0
cap.sh: group=438411 rc=0 sampled_group_peak_rss_kb=25852 max_process_vmhwm_kb=31972
```

The generator now derives `revoked` from this replay (`revoked: yes=0 no=256`),
matching the committed table; the refusal
`a superseded task is also marked accepted` is unchanged for a genuinely
superseded task.

## 6. Admission denominators

`--admit-strict` over `research/axis-a/observations`:

```
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py \
    --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 222
admitted 222
refused 0
engine_live_bytes mismatch=222 unknown=0 (construction pin retained; not a K_proof input)
cap.sh: group=436610 rc=0 sampled_group_peak_rss_kb=39360 max_process_vmhwm_kb=39632
```

The honest denominator is **222 / 255**, not 222 / 256. The observation
directory holds 256 task directories: **222** `observation.json` and **34**
`refusal.json`. One refusal is
`x86__bignum_madd__BIGNUM_MADD_CORRECT` (`no-audited-answer-identity`), the
256th row, which is outside the prior 255-row denominator.

The plain `--bound-observations` run still refuses on the pre-existing stale
engine binding (not a change in this task):

```
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py \
    --bound-observations research/axis-a/observations
refusing: engine binding is not fresh: audit engine_sha256=72dd940b... is stale (current ea4ed837...)
cap.sh: group=437630 rc=2 sampled_group_peak_rss_kb=25856 max_process_vmhwm_kb=31700
```

The historical analysis mode (the mode in which the supersession gate is
exercised) folds the same 222 records and lists all 256 rows:

```
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py \
    --historical-audit --out /tmp/t1168-bound-dim.csv \
    --evidence-keys-out /tmp/t1168-bound-keys.csv \
    --bound-observations research/axis-a/observations
rows 256
policy_differences 212 rows 3 negative-preservation
currently_reproducible: yes=0 no=44 unknown=212
independently_constructed: yes=0 no=44 unknown=212
currently_admissible: yes=256 no=0 unknown=0
revoked: yes=0 no=256 unknown=0
evidence_key: available=222 unavailable=34
bound_observations: used=222 unavailable=0 current_artifact_superseded=29
bindings: ... kernel=222/256 engine=222/256 configuration=222/256 observation=256/256 transcript=222/256 ...
cap.sh: group=437661 rc=0 sampled_group_peak_rss_kb=57600 max_process_vmhwm_kb=59244
```

## 7. Tests (exact, capped)

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test evidence_lifecycle
running 6 tests
test the_real_event_stream_leaves_bignum_madd_accepted ... ok
test a_synthetic_no_to_yes_promotion_is_refused ... ok
test the_repeated_lifecycle_ends_superseded ... ok
test an_illegal_lifecycle_transition_is_refused ... ok
test a_recorded_policy_difference_allows_the_change ... ok
test regenerated_dimensions_preserve_authoritative_negatives ... ok
test result: ok. 6 passed; 0 failed
cap.sh: group=436357 rc=0 sampled_group_peak_rss_kb=78732 max_process_vmhwm_kb=51632
```

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline \
    --test axis_a_ledger --test provenance_span --test xcii30_identity \
    --test withholding_protocol --test evidence_key
axis_a_ledger:    ok. 7 passed; 0 failed
provenance_span:  ok. 11 passed; 0 failed
xcii30_identity:  ok. 2 passed; 0 failed
withholding_protocol: ok. 3 passed; 0 failed
evidence_key:     ok. 4 passed; 0 failed
cap.sh: group=436508 rc=0 sampled_group_peak_rss_kb=81888 max_process_vmhwm_kb=138312
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline \
    --test checker_controls --test admissibility_guard --test xcii218_sealed_targets
checker_controls:      ok. 4 passed; 0 failed
admissibility_guard:   ok. 2 passed; 0 failed
xcii218_sealed_targets: ok. 5 passed; 0 failed
cap.sh: group=438159 rc=0 sampled_group_peak_rss_kb=102828 max_process_vmhwm_kb=76132
```

`tests/axis_a_ledger.rs` and `tests/provenance_span.rs` are the two tests that
read the event file; both still pass unchanged because the historical `events`
array is untouched. `tests/xcii30_identity.rs` reads the current-emission
identities and still passes.

## 8. Files changed

* `tools/evidence_dimensions.py` — policy registry and notes; ordered lifecycle
  replay and validation; `--check-dimensions` and `--replay-events` modes; the
  generated schema's policy columns and `policy_differences`; `revoked` now
  derived from the replay.
* `research/receipts/supersession-events.json` — schema `/4`, appended
  `lifecycle_events`; `events`, `reinstatement_events` and `identity_events`
  unchanged.
* `tests/evidence_lifecycle.rs` — the six regressions above.
* `TODO.md` — T11.68.6 / T11.68.7 marked done.
* this receipt.

No committed authoritative table (`research/axis-a/evidence-dimensions.csv`,
`coverage.csv`, `coverage-summary.json`), `src/**`, `research/specs/**`,
`research/sealed/**`, `research/CLAIMS.md`, `tools/montredc_check.ml` or a
target `proofs/<base>.ml` was modified.
