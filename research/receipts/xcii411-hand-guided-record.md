# XCII.411 — the 256th row carries a hand-guided construction record

**Status.** **Positive result (evidence classification).** The 256th accepted row,
`x86.bignum_madd.BIGNUM_MADD_CORRECT`, now has a first-class, authenticated
**construction record** describing *how* the answer was built. The record is
additive: it makes `method = hand-guided` explicit, and it keeps the row's three
committed dimensions unchanged — `independently_constructed = no`,
`currently_reproducible = no`, `currently_admissible = no`. Regeneration now
reproduces all three from the record instead of recording three policy
differences, so the reviewer's objection is answered without touching
mathematical validity: the sealed `CheckedVerdict` is valid, and the record says
plainly that validity here does not imply autonomy.

**Scope.** `research/axis-a/construction-records/**`, `tools/evidence_dimensions.py`,
`tests/evidence_lifecycle.rs`, `TODO.md` (T11.68.8) and this receipt. The
authoritative `research/axis-a/evidence-dimensions.csv` is **not** edited: its
committed row stays as written, and regeneration now agrees with it.

**Date.** 10 December 2026. **Queue item.** T11.68.8 (P0).

## 1. The artifact

`research/axis-a/construction-records/schema.json` defines
`tekmerion.construction-record/1`. The one instance is
`research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`
(record sha256 `ef381c1bc6da6b16b74d657067f56d632d7f93d12dfcdbda3b78496dd48683b4`).

Its bound fields:

| field | value |
|---|---|
| `task` | `x86.bignum_madd.BIGNUM_MADD_CORRECT` |
| `method` | `hand-guided` |
| `independently_constructed` | `false` |
| `emitter_reproduces` | `false` |
| `object.sha256` | `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` |
| `statement.frozen_sha256` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` |
| `statement.expected_conclusion_sha256` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` |
| `certificate.answer_sha256` | `28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7` |
| `certificate.conclusion_sha256` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` |
| sealed verdict | `theorem=BIGNUM_MADD_CORRECT`, `status=ADMITTED`, `kernel_rc=0`, `adjudicator_rc=0`, `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]` |

Evidence, every file re-hashed by the tool:

| kind | path | sha256 |
|---|---|---|
| receipt | `research/receipts/xcii403-madd-closure.md` | `dfd60383e83e55a0728543b29b491196c085618bba184a44bb2856ecccdd290c` |
| harness | `tools/x86_madd_exit.capture.ml` | `ac012fe4e75b7269ccd53b63d326bd071742b132ae878107a4e99ae56fa7a56b` |
| receipt | `research/receipts/xcii401-madd-carrier.md` | `d263d75767e04ab69f3ca2aa461c46ccdab7e5d805bb3cbedf2bfcf31da669af` |
| emitter-attempt | `research/receipts/xcii405-madd-emitter.md` | `e050312b0e481dbad62401d1a4ad5581d077fdf2c8190a87dbaab84e8b7bf601` |
| observation-refusal | `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json` | `f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063` |

The hand choices recorded (as far as the receipts record them) are the twelve
premises of `MADD_EXIT_STORE_CONSERVATION`, verbatim from XCII.401 §4 (premises
0–11, each with its group and closing tactic), and six terminal stitch facts from
XCII.403 §1 (the shape-selected s14 carry fact; `N2eq'` via a conclusion-only
`CONV_RULE`; P8/P9/P10 at their exact instantiation; P10 via `no_carry`; premises
4 and 7 via the two named pass-zero equations; no added hypothesis and no widened
`TRY`). The receipts record the commit that carried the closure —
`a251ad7531a097599fc778e542cf19f3f9b4b928`, infinityabundance,
2026-12-09T22:30:19Z — not a separate session identifier; the record says exactly
that rather than inventing an attribution.

## 2. The two candidate answers

Item 4 of the brief: if the sealed verdict's `answer_sha256` differs from the
harness answer, record both and which one the record binds. Here they are the
same digest:

* harness answer (`answer.ml`, extracted from the committed harness): `28dadd58…`
* sealed `CheckedVerdict.answer_sha256`: `28dadd58…`

The record stores `answer_binding.harness_answer_sha256`,
`answer_binding.sealed_verdict_answer_sha256`, `differ=false` and
`binds=sealed_verdict_answer_sha256`; the bound answer is byte-identical to the
harness answer. A future re-adjudication that produces a different answer is
recorded the same way, with `differ=true` and the bound field named — no reader
has to infer which answer a record is about.

## 3. The tool change

`tools/evidence_dimensions.py` gains a `tekmerion.construction-record/1`
validator and loader. For every record it

* validates the schema id, task, method, the object/statement/certificate/
  conclusion digests, the sealed verdict's digests against the record's, both
  candidate answers and the bound one, the hand-chosen premises and terminal
  stitch facts, and an evidence list whose files it **re-hashes**;
* cross-checks the record's object and conclusion against
  `artifact-bindings.csv` and `expected-statements.csv` (a record never overrides
  a binding);
* derives `independently_constructed = no` for `hand-guided` (and for `emitter`
  / `transplanted`), and only allows `yes` for an `independent-synthesis` claim
  that still carries a verified withholding record;
* derives `currently_reproducible = no` when the emission census has no row and
  the record records `emitter_reproduces = false` against an `emitter-attempt`
  receipt (a known negative, not an absence);
* for a row carrying a record, adds the `construction_record_bound` conjunct to
  the reviewer conjunction: without a recomputed bound observation binding the
  record, `currently_admissible` is `no`.

New flags: `--construction-records DIR` (default
`research/axis-a/construction-records`) and `--check-construction-record PATH`.
The three policy notes (`withholding-protocol-v1`, `emission-census-v1`,
`reviewer-conjunction-v1`) now state exactly these rules.

`--check-construction-record` on the committed instance:

```
$ tools/cap.sh --timeout 600 8G -- python3 tools/evidence_dimensions.py \
    --check-construction-record \
    research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
construction_record x86.bignum_madd.BIGNUM_MADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  sha256 ef381c1bc6da6b16b74d657067f56d632d7f93d12dfcdbda3b78496dd48683b4
  method hand-guided
  object_sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
  statement_frozen_sha256 2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
  expected_conclusion_sha256 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
  answer_sha256 28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7
  conclusion_sha256 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
  answer_binding differs=false binds=sealed_verdict_answer_sha256
  emitter_reproduces no
  independently_constructed no construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:method=hand-guided:not-independently-constructed
  currently_reproducible no construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:emitter_reproduces=false;evidence=research/receipts/xcii405-madd-emitter.md
  hand_premises 12
  hand_terminal_stitch_facts 6
admitted 1
cap.sh: group=442244 rc=0 sampled_group_peak_rss_kb=28344 max_process_vmhwm_kb=33572
```

## 4. Regeneration reproduces the committed row

```
$ tools/cap.sh --timeout 600 8G -- python3 tools/evidence_dimensions.py \
    --historical-audit --out /tmp/t1168/regen.csv \
    --evidence-keys-out /tmp/t1168/keys.csv
rows 256
current_emission_rows 255
policy_differences 211 rows 0 negative-preservation
construction_records 1 invalid 0
currently_reproducible: yes=0 no=45 unknown=211
independently_constructed: yes=0 no=45 unknown=211
currently_admissible: yes=255 no=1 unknown=0
cap.sh: group=442213 rc=0 sampled_group_peak_rss_kb=29004 max_process_vmhwm_kb=34312
```

The 256th row's regenerated cells (read from `/tmp/t1168/regen.csv`):

| dimension | committed | regenerated | reason (regenerated) |
|---|---|---|---|
| `independently_constructed` | `no` | **`no`** | `construction-record:…:method=hand-guided:not-independently-constructed` |
| `currently_reproducible` | `no` | **`no`** | `construction-record:…:emitter_reproduces=false;evidence=research/receipts/xcii405-madd-emitter.md` |
| `currently_admissible` | `no` | **`no`** | `construction_record_bound=no;construction-record-not-bound-by-observation:…` |

`policy_differences` for the row is empty. The three pre-existing differences
(`currently_reproducible no->unknown`, `independently_constructed no->unknown`,
`currently_admissible no->yes`) are gone because the record supplies the true
classification. The other 211 recorded differences are unchanged
(`currently_reproducible yes->unknown` on stale-emitter rows; none are
negative-preservation violations).

```
$ tools/cap.sh --timeout 600 8G -- python3 tools/evidence_dimensions.py \
    --check-dimensions /tmp/t1168/regen.csv
rows 256
dimensions_checked 2304
policy_differences_recorded 211
allowed_transitions 0
policy_regressions 0
cap.sh: group=442276 rc=0 sampled_group_peak_rss_kb=28308 max_process_vmhwm_kb=33604
```

No line for `x86.bignum_madd.BIGNUM_MADD_CORRECT` appears: it is reproduced, not
recorded as a difference.

## 5. The promotion regression still refuses

Synthetic `no -> yes` with no recorded policy difference:

```
$ python3 tools/evidence_dimensions.py --check-dimensions /tmp/t1168/prom/regen.csv \
    --authoritative-dimensions /tmp/t1168/prom/auth.csv
rows 1
dimensions_checked 9
policy_differences_recorded 0
allowed_transitions 0
  refuse demo.SYNTHETIC_CORRECT:independently_constructed:no->yes:no-policy-difference
policy_regressions 1
rc=1
```

A record whose evidence bytes do not re-hash is refused as well (tested in
`a_construction_record_with_bad_evidence_is_refused`).

## 6. Tests and strict admission

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test evidence_lifecycle
running 8 tests
test the_real_event_stream_leaves_bignum_madd_accepted ... ok
test a_construction_record_with_bad_evidence_is_refused ... ok
test a_synthetic_no_to_yes_promotion_is_refused ... ok
test the_repeated_lifecycle_ends_superseded ... ok
test the_hand_guided_construction_record_is_valid ... ok
test a_recorded_policy_difference_allows_the_change ... ok
test an_illegal_lifecycle_transition_is_refused ... ok
test regenerated_dimensions_reproduce_the_hand_guided_row ... ok
test result: ok. 8 passed; 0 failed
cap.sh: group=441419 rc=0 sampled_group_peak_rss_kb=53996 max_process_vmhwm_kb=90216
```

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test axis_a_ledger
running 7 tests
test machine_readable_summary_agrees ... ok
test accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports ... ok
test ledger_has_all_898_functional_correctness_tasks ... ok
test every_accepted_task_carries_a_solver_label ... ok
test verdicts_supersede_failures_and_use_declared_statuses ... ok
test accepted_count_matches_the_verdict_csvs ... ok
test accepted_rows_declare_provenance_from_the_xcii22_audit ... ok
test result: ok. 7 passed; 0 failed
cap.sh: group=441987 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

```
$ tools/cap.sh --timeout 600 8G -- python3 tools/evidence_dimensions.py \
    --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 222
admitted 222
refused 0
engine_live_bytes mismatch=222 unknown=0 (construction pin retained; not a K_proof input)
cap.sh: group=441559 rc=0 sampled_group_peak_rss_kb=40308 max_process_vmhwm_kb=40760
```

The honest denominator is **222 / 255**. The observation directory holds 256 task
directories: 222 `observation.json` and 34 `refusal.json`; the 256th row is one of
the refusals (`no-audited-answer-identity`) and lies outside the prior 255-row
denominator. The construction record does not change that: the record binds
validity and method, not a `K_observation`.

Also green in this pass: `admissibility_guard` 2/2, `evidence_key` 4/4,
`withholding_protocol` 3/3, `checker_controls` 4/4.

## 7. Files and commit

* `research/axis-a/construction-records/schema.json` — the `tekmerion.construction-record/1` schema.
* `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json` — the instance.
* `tools/evidence_dimensions.py` — the validator/loader, the two dimensions derived from a
  record, the `construction_record_bound` admission conjunct, the policy notes, and
  `--check-construction-record` / `--construction-records`.
* `tests/evidence_lifecycle.rs` — the reproduction test updated to `no/no/no` with zero policy
  differences, plus the record-validity and bad-evidence tests.
* `TODO.md` — T11.68.8 marked done.
* `research/receipts/xcii411-hand-guided-record.md` — this receipt.

Commit: the `staging` commit that carries this receipt (see `git log`).

**Not claimed:** that the record makes the row independently constructed or
emitter-reproduced — it states the opposite; that a bound observation exists for
the 256th row — it does not, and the record is deliberately unbound until the
observation path can bind it without claiming autonomy; that the 222/255
denominator changed — it did not.
