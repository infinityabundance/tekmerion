# XCII.439 — recompute the x86 `madd` hand-choice count from the emitted answer

## 1. Status

The x86 `madd` construction record now carries the recomputation that XCII.438
§7.2 described but did not apply:

- `emitter_reproduces: true`;
- `hand_choices.count: 0`;
- 18 per-item states: **13 derived**, **5 no longer needed**, **0 still
  hand-supplied**.

The 18 historical choices are not removed.  They remain in
`hand_choices.premises` (12) and `hand_choices.terminal_stitch_facts` (6) as
input, and the new `hand_choices.items` array records the state and evidence
pointer for each one.  `hand_choices.count` is now the number of
`still_hand_supplied` items, not the historical array length; the migration is
written into the record as `hand_choices.migration`.

`independently_constructed` stays **false**, both at the top level and in
`claims`.  The closing and the inlined lemma library are hand-authored emitter
texts; XCII.438 proves the emitter applies them, not that they were
independently synthesised.

## 2. Environment

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- No network. No HOL invocation.
- Inputs reused, not rebuilt:
  - verdict transcript `.bench/xcii438/fixed438/verdict.transcript`;
  - emitter answer `.bench/xcii438/x86.emitter.answer`
    (sha256 `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`);
  - the committed adjudicator `target/debug/adjudicate`
    (sha256 `54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a`).
- Canonical state at write time:

```
base=a34713e0d7f1f7b95d6b4c250b50dc5f1274707e branch=staging remote=a34713e0d7f1f7b95d6b4c250b50dc5f1274707e worktree=dirty
```

## 3. The supplied verdict file

The `CheckedVerdict` was re-emitted from the XCII.438 sealed transcript by the
committed adjudicator.  This is not a HOL run: it reads the captured transcript,
the emitter answer and the independently prepared statement/object digests.

```
$ target/debug/adjudicate --theorem BIGNUM_MADD_CORRECT \
    --conclusion-sha256 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f \
    --object-sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 \
    --answer .bench/xcii438/x86.emitter.answer \
    --answer-digest ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 \
    --transcript .bench/xcii438/fixed438/verdict.transcript \
    --exit-code 0 --source x86.bignum_madd.BIGNUM_MADD_CORRECT \
    > .bench/xcii439/verdict.txt
$ echo $?
0
$ cat .bench/xcii439/verdict.txt
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
$ sha256sum .bench/xcii439/verdict.txt
5aa2932bc9883bf6f621dd1dc28ef3a47265bac8886098adb30600c7cc13bd44  .bench/xcii439/verdict.txt
```

The classification source is the item table in
`research/receipts/xcii438-emitter-closing.md` §7.2
(sha256 `576597d1e7ca2aeb39a42fd968d9569d341efd66251dde174d0d2c0512f0fc9f`).

## 4. The tool change

`tools/evidence_dimensions.py` gains

```
--recompute-construction-record PATH --verdict FILE --answer FILE
                                      [--classification FILE]
                                      [--evidence-dimensions-out PATH]
                                      [--hand-choices-out PATH]
```

and `tools/hand_choices.py` gains `--recompute RECORD` plus item-aware totals.

The recompute refuses **before writing** unless:

1. the verdict file carries a `CheckedVerdict` whose `conclusion_sha256` equals
   the record's expected conclusion (and the record's certificate conclusion);
2. its `answer_sha256` equals the sha256 of the supplied `--answer` file;
3. its `object_sha256` agrees with the record's object;
4. every one of the 18 historical items is classified exactly once as
   `derived`, `no_longer_needed` or `still_hand_supplied`;
5. every `derived` evidence pointer names at least one emitted lemma/fact that
   actually occurs in the supplied answer text.

A refusal prints the named reason and leaves the record byte-identical.  On
success the record is written atomically, `hand_choices.count` is the number of
`still_hand_supplied`, and the owned ledgers are regenerated: the construction
`hand-choices.csv` and the record's row in `evidence-dimensions.csv` (the other
255 rows are left untouched).

## 5. The run

```
$ python3 tools/evidence_dimensions.py \
    --recompute-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json \
    --verdict .bench/xcii439/verdict.txt \
    --answer .bench/xcii438/x86.emitter.answer \
    --classification research/receipts/xcii438-emitter-closing.md
recompute: wrote research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  task x86.bignum_madd.BIGNUM_MADD_CORRECT
  emitter_reproduces true
  hand_choices_count 0 of 18 items (derived=13, no_longer_needed=5, still_hand_supplied=0)
  verdict_answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  wrote research/axis-a/construction-records/hand-choices.csv
  wrote research/axis-a/evidence-dimensions.csv (x86.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible no->no)
$ echo $?
0
```

## 6. Refusal controls

A verdict that names a different answer is refused by name, and the record's
digest is unchanged:

```
$ python3 tools/evidence_dimensions.py \
    --recompute-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json \
    --verdict .bench/xcii439/verdict.answer-mismatch.txt \
    --answer .bench/xcii438/x86.emitter.answer \
    --classification research/receipts/xcii438-emitter-closing.md
recompute: refused verdict:answer-mismatch:verdict=0000000000000000000000000000000000000000000000000000000000000000:answer=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
$ echo $?
1
$ sha256sum -c .bench/xcii439/refusal.before.sha
research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json: OK
```

A verdict with a different conclusion is also refused:

```
$ python3 tools/evidence_dimensions.py \
    --recompute-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json \
    --verdict .bench/xcii439/verdict.conclusion-mismatch.txt \
    --answer .bench/xcii438/x86.emitter.answer \
    --classification research/receipts/xcii438-emitter-closing.md
recompute: refused verdict:conclusion-mismatch:verdict=1111111111111111111111111111111111111111111111111111111111111111:record=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
$ echo $?
1
$ sha256sum -c .bench/xcii439/refusal.before.sha
research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json: OK
```

## 7. Before and after

The before file was read from the commit that is the parent of this work
(`.bench/xcii439/before.json`, sha256
`d91d6e8a77efe24f3b1f4365b6184fa522dd35730c914afeba48e6036e068f2a`).  The
after file is the recomputed record (sha256
`528886cd950e4576758dea0b4758275030dc192e994f387f9d446258e3b61399`).

Key diff:

```diff
-  "emitter_reproduces": false,
+  "emitter_reproduces": true,
   "certificate": {
-    "answer_sha256": "28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7",
+    "answer_sha256": "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927",
   "sealed_verdict": {
-    "answer_sha256": "28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7",
+    "answer_sha256": "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927",
-    "source": "research/receipts/xcii403-madd-closure.md"
+    "source": "research/receipts/xcii438-emitter-closing.md",
+    "kernel_rc": 0,
+    "adjudicator_rc": 0
   "answer_binding": {
-    "sealed_verdict_answer_sha256": "28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7",
-    "differ": false,
+    "sealed_verdict_answer_sha256": "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927",
+    "differ": true,
+    "emitter_answer_sha256": "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927"
   "hand_choices": {
-    "count": 18,
+    "count": 0,
+    "count_basis": "items: number of still_hand_supplied",
+    "items": [ ... 18 objects ... ],
+    "migration": { ... }
```

The record records its own provenance:

```
recomputation:
  mode = tools/evidence_dimensions.py --recompute-construction-record
  verdict_file = .bench/xcii439/verdict.txt
  verdict_sha256 = 5aa2932bc9883bf6f621dd1dc28ef3a47265bac8886098adb30600c7cc13bd44
  answer_file = .bench/xcii438/x86.emitter.answer
  answer_sha256 = ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  classification_source = research/receipts/xcii438-emitter-closing.md
    sha256 = 576597d1e7ca2aeb39a42fd968d9569d341efd66251dde174d0d2c0512f0fc9f
  previous = {emitter_reproduces: false, hand_choices_count: 18,
              certificate_answer_sha256: 28dadd…}
  states = {derived: 13, no_longer_needed: 5, still_hand_supplied: 0}
  count = 0
```

### 7.1 The 18 item states

The evidence pointers are the XCII.438 §7.2 rows, verbatim.  The `markers`
column lists the backticked lemma/fact names the tool found in the emitted
answer; a `derived` item required at least one to be present.

| id | historical slot | state | evidence pointer | markers present |
|---|---|---|---|---|
| P0 | premise 0 | **derived** | closing `TOTAL_EQ` first premise discharged by `CONV_TAC NUM_REDUCE_CONV` (`PEQ1`); answer `TOTAL_EQ`=2, `MADD_PASS_CARRIES`=2 | TOTAL_EQ, CONV_TAC NUM_REDUCE_CONV, PEQ1, MADD_PASS_CARRIES |
| P1 | premise 1 | **derived** | `PEQ2` `CONV_TAC NUM_REDUCE_CONV` on `TOTAL_EQ` | PEQ2, CONV_TAC NUM_REDUCE_CONV, TOTAL_EQ |
| P2 | premise 2 | **derived** | `PEQ3` `CONV_TAC NUM_REDUCE_CONV` on `TOTAL_EQ` | PEQ3, CONV_TAC NUM_REDUCE_CONV, TOTAL_EQ |
| P3 | premise 3 | **derived** | inner `ENSURES_WHILE_PADOWN_TAC` recursion is emitted; closing selects the carry facts by shape (`findshape`, `carry_s4/5/6`), answer `findshape`=14 | ENSURES_WHILE_PADOWN_TAC, findshape |
| P4 | premise 4 | **derived** | answer `C4_OVERFLOW_ZERO_X86`=2, `C4_PREFIX_INDEX`=4 | C4_OVERFLOW_ZERO_X86, C4_PREFIX_INDEX |
| P5 | premise 5 | **derived** | outer `ENSURES_WHILE_UP_TAC` invariant from `positional.rs`; answer `ENSURES_WHILE_UP_TAC`=1 | ENSURES_WHILE_UP_TAC |
| P6 | premise 6 | **derived** | loop-rule pass split; answer `NESTED_PASS_TRANSPORT`=3, closing `SPLIT_GENERIC`=2 | NESTED_PASS_TRANSPORT, SPLIT_GENERIC |
| P7 | premise 7 | **derived** | answer `MADD_STORE_CARRY`=0, `STORE_FRAME_CARRY`=4 | STORE_FRAME_CARRY |
| P8 | premise 8 | **derived** | answer `MADD_SHIFT_CARRY`=0, `STORE_FRAME_SHIFT_CARRY`=4 | STORE_FRAME_SHIFT_CARRY |
| P9 | premise 9 | **derived** | answer `MADD_EXIT_TOP_BOUND_X`=4, `MADD_EXIT_SUM_BOUND`=4, `MADD_SHIFT_NO_TOP`=4 | MADD_EXIT_TOP_BOUND_X, MADD_EXIT_SUM_BOUND, MADD_SHIFT_NO_TOP |
| P10 | premise 10 | **derived** | answer `STORE_FRAME_CONSERVATION`=3, `CONSERV_STORE_FACTOR`=2 | STORE_FRAME_CONSERVATION, CONSERV_STORE_FACTOR |
| P11 | premise 11 | **derived** | answer `NESTED_CONSERVATION`=3, `CONSERV_CARRY_EXPAND`=2 | NESTED_CONSERVATION, CONSERV_CARRY_EXPAND |
| T1 | terminal 0 | **derived** | closing selects carry facts by shape (`findshape`/`carry_nm`), no `s14` name | findshape, carry_nm, s14 |
| T2 | terminal 1 | **no_longer_needed** | answer `N2eq`=0 | — |
| T3 | terminal 2 | **no_longer_needed** | answer `P8`/`P9`/`P10`=0; closing rebuilds via `CARRY2`/`CARRY3`/`CARRYM` | CARRY2, CARRY3, CARRYM |
| T4 | terminal 3 | **no_longer_needed** | answer `no_carry`=0 | — |
| T5 | terminal 4 | **no_longer_needed** | answer `MADD_EXIT_STORE_CONSERVATION`=0; replaced by `STORE_FRAME_CONSERVATION`=3 | STORE_FRAME_CONSERVATION |
| T6 | terminal 5 | **no_longer_needed** | not a chosen premise; the closing keeps local `SUBGOAL_THEN` and adds no invariant hypothesis | SUBGOAL_THEN |

Note on T1: the string `s14` does occur in the answer, but the claim is that the
closing does not select a **named** `s14` carry fact; the shape selectors
(`findshape`, `carry_nm`) are the evidence.  The tool accepts T1 as `derived`
because those selectors are present, and it records `s14` in `markers.present`
rather than hiding the occurrence.

The item table agrees with XCII.438 §7.2: **13 derived**, **5 no longer
needed**, **0 still hand-supplied**.  No count was typed: the tool summed the
states.

## 8. Ledgers

`research/axis-a/construction-records/hand-choices.csv` (new, written by the
tool):

```
task,emitter_reproduces,count,historical_premises,historical_terminal_stitch_facts,derived,no_longer_needed,still_hand_supplied,item_count,record_sha256
x86.bignum_madd.BIGNUM_MADD_CORRECT,true,0,12,6,13,5,0,18,528886cd950e4576758dea0b4758275030dc192e994f387f9d446258e3b61399
```

`research/axis-a/evidence-dimensions.csv`: exactly one data row changed (the
record's row; `git diff --numstat` is `1 1`).  The value of
`currently_reproducible` stays **no**; only its reason changes:

```
- no: the live emitter does not yet emit a candidate the sealed path accepts (T11.66.3b); current-emission.csv has no row for this task
+ construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:emitter_reproduces=true:emitted=ac6c4c0e…:audited=1e78c583…:exact-audited-answer-not-re-emitted
```

The value stays `no` because `currently_reproducible` asks whether the
**audited answer identity** was re-emitted.  The record's new answer is the
XCII.438 emitter answer `ac6c4c0e…`; the audit identity is `1e78c583…`.  The
sealed reproduction is recorded in the construction record, not silently
promoted to an exact-audited-answer claim.  `independently_constructed` also
stays `no`; its reason now names the construction record
(`method=hand-guided`).

A full `--historical-audit` regeneration to a temporary table reports
`construction_records 1 invalid 0` and the same three values and reasons for
the record's row (`currently_reproducible no`, `independently_constructed no`,
`currently_admissible no`), so the targeted row update matches the generator.
The dimension totals stay `yes=0 no=45 unknown=211` for both construction and
reproducibility.

`research/axis-a/coverage.csv` is untouched: 898 rows, 256 `official_accepted`
(the coverage row count stays 256/898).

## 9. Tests and lint

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --lib
test result: ok. 867 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.81s
cap.sh: group=2009752 rc=0 sampled_group_peak_rss_kb=391808 max_process_vmhwm_kb=369132

$ cargo test --offline --test evidence_lifecycle
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.66s

$ cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo test --offline --test receipt_lint
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s

$ cargo test --offline --test admissibility_guard
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo test --offline --test xcii218_sealed_targets
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.19s

$ python3 tools/evidence_dimensions.py --self-test
self-test ok: 72 cases

$ python3 tools/hand_choices.py --recompute research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
hand_choices: research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json: count 0 (unchanged)
```

The new test
`the_recompute_refuses_a_mismatched_verdict_and_succeeds_on_the_real_pair`
(in `tests/evidence_lifecycle.rs`) drives the tool with a temp copy of the
record and temp ledgers, asserts `emitter_reproduces: true` / `count: 0`, and
asserts a mismatched verdict is refused with the record unchanged.

`python3 tools/hand_choices.py` now prints:

```
hand_choices: research/axis-a/construction-records
x86 madd: 0  (13 derived + 5 no longer needed + 0 still hand-supplied of 18 historical items; historical 12 premises + 6 terminal-stitch facts; task x86.bignum_madd.BIGNUM_MADD_CORRECT)
TOTAL: 0 hand choices across 1 record(s) (13 derived, 5 no longer needed, 0 still hand-supplied; historical 12 premises + 6 terminal-stitch facts)
note: this counts chosen premises and terminal stitch facts, not proof size; a zero-hand-choice row is the level-3 claim.
```

`python3 tools/evidence_dimensions.py --check-construction-record …` reports:

```
emitter_reproduces yes
independently_constructed no construction-record:…:method=hand-guided:not-independently-constructed
currently_reproducible no construction-record:…:emitter_reproduces=true:emitted=ac6c4c0e…:audited=1e78c583…:exact-audited-answer-not-re-emitted
hand_choices_count 0
hand_choices_items 18 derived=13 no_longer_needed=5 still_hand_supplied=0
admitted 1
```

`python3 tools/receipt_lint.py`:

```
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 10. Files changed and git state

```
$ git --no-optional-locks status --short
 M research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
 M research/axis-a/evidence-dimensions.csv
 M tests/evidence_lifecycle.rs
 M tools/evidence_dimensions.py
 M tools/hand_choices.py
?? research/axis-a/construction-records/hand-choices.csv
?? research/receipts/xcii439-hand-choice-recompute.md

$ git --no-pager diff --stat
 .../x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json       |  387 +++++++++-
 research/axis-a/evidence-dimensions.csv                         |    2 +-
 tests/evidence_lifecycle.rs                                     |  149 +++-
 tools/evidence_dimensions.py                                    | 1015 ++++++++++++++++++++++++++-
 tools/hand_choices.py                                           |  185 ++++-
 5 files changed, 1680 insertions(+), 58 deletions(-)
```

Nothing was committed or pushed; the changes are in the worktree.

## 11. What remains, and why

1. **No independence claim.**  `independently_constructed` is false.  The
   closing and the inlined lemma library remain hand-authored emitter texts;
   the recomputation shows the emitter applies them, not that they were
   synthesised independently.  A verified withholding record is still absent.
2. **Only the record's ledger row is regenerated.**  A full
   `evidence-dimensions.csv` regeneration under the current debug emitter
   digest (`0c278680…`) would rewrite the 211 rows whose recorded census
   emitter is `c31578c0…` from `currently_reproducible=yes` to `unknown`.  That
   is an unrelated environment difference, so the tool regenerates the
   record's row only and leaves the other 255 rows untouched.  The audit
   identity for this task (`1e78c583…`) is not the emitter's answer
   (`ac6c4c0e…`), so the exact-audited-answer cell stays `no` with both
   digests named.
3. **Classification source.**  The states are read from the XCII.438 §7.2
   table.  If a reviewer disagrees with a state, the tool refuses rather than
   inventing a different count; the per-item states and evidence pointers are
   now in the record so a disagreement can name the item.
4. **Schema migration.**  `research/axis-a/construction-records/schema.json`
   was not edited (it is outside this task's write set).  Its prose still
   describes the legacy `count == len(premises) + len(terminal_stitch_facts)`
   basis, but it does not forbid additional properties, so the record still
   validates.  The extended contract is enforced in the tool by
   `_validate_hand_choice_items` and `_validate_recomputation`, and the record
   carries `hand_choices.migration` naming the changed basis.  A future edit of
   `schema.json` should say the same; no count was inferred from the stale
   prose.
5. **Other `madd` shapes.**  XCII.438 scopes the closing to decoded
   `VarArith::Madd` candidates and fails closed on a non-pass-carries residual.
   This receipt changes no emitter behaviour and did not re-run any other
   object.
