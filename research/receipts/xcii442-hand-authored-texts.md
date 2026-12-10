# XCII.442 — count the x86 `madd` hand-authored closing text

## 1. Status

**Positive result (evidence accounting).** `tools/hand_choices.py` previously
reported `x86 madd: 0` because it counted only the 18 historical
premises/terminal facts (13 `derived`, 5 `no_longer_needed`).  It ignored the
712-line hand-authored closing template `PASS_CLOSE_TACTIC` in
`src/tools/arith_derive/pass_close.rs`, which the emitter splices only for
`VarArith::Madd`.

The record now carries a `hand_choices.hand_authored_texts` inventory and the
reported count is defined as:

> the number of routine-specific hand-authored texts used by the emitter that
> are not independently derived, plus the number of `still_hand_supplied`
> historical items.

The x86 `madd` row reports **1 routine-specific hand-authored text + 0
still-hand-supplied historical items**; the 18 historical items remain
unchanged underneath.  `independently_constructed` stays **false**, both at the
top level and in `claims`.

## 2. Environment

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- No network. No HOL invocation. No proof build.
- Canonical state at write time:

```
base=05ab9c8d7a56668b9120ef07e3050b650551f05f branch=staging remote=05ab9c8d7a56668b9120ef07e3050b650551f05f worktree=dirty
```

## 3. Before

Command:

```
python3 tools/hand_choices.py
```

Output (verbatim; `rc=0`):

```
hand_choices: research/axis-a/construction-records
x86 madd: 0  (13 derived + 5 no longer needed + 0 still hand-supplied of 18 historical items; historical 12 premises + 6 terminal-stitch facts; task x86.bignum_madd.BIGNUM_MADD_CORRECT)
TOTAL: 0 hand choices across 1 record(s) (13 derived, 5 no longer needed, 0 still hand-supplied; historical 12 premises + 6 terminal-stitch facts)
note: this counts chosen premises and terminal stitch facts, not proof size; a zero-hand-choice row is the level-3 claim.
```

The zero is the defect: the template is templated, not discovered, and it is
hand-authored.

## 4. After

Command:

```
python3 tools/hand_choices.py
```

Output (verbatim; `rc=0`):

```
hand_choices: research/axis-a/construction-records
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
  hand-authored: PASS_CLOSE_TACTIC (src/tools/arith_derive/pass_close.rs, 712 lines, keyed on VarArith::Madd, routine-specific; evidence src/tools/arith_derive/pass_close.rs, src/tools/emit.rs:34360-34367 (Conclusion::VariableArith { form: VarArith::Madd, .. }))
  historical: 12 premises + 6 terminal-stitch facts retained as input (18 items; 13 derived + 5 no longer needed + 0 still hand-supplied)
TOTAL: 1 hand choice(s) across 1 record(s) (1 routine-specific hand-authored text + 0 still hand-supplied historical items; 13 derived, 5 no longer needed; historical 12 premises + 6 terminal-stitch facts)
note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present.
```

## 5. The inventory

`hand_choices.hand_authored_texts` carries one counted `kind=text` entry and
five `kind=decision` entries that document choices inside it.  A decision
carries `part_of: PASS_CLOSE_TACTIC` and is never counted a second time.

| name | kind | source lines | evidence |
| --- | --- | --- | --- |
| `PASS_CLOSE_TACTIC` | text | 712 (const at 29–652) | the file + `src/tools/emit.rs:34360-34367` (`Conclusion::VariableArith { form: VarArith::Madd, .. }`) |
| `PASS_CLOSE_SHAPE_SELECTORS` | decision | 303–356 | `findshape` and the shape predicates |
| `PASS_CLOSE_WORD_P64` | decision | 253–259 | `WORD_P64` |
| `PASS_CLOSE_LHAND_RAND` | decision | 294–299 | `lhand`/`rand` term extraction |
| `PASS_CLOSE_W_TO_BW_RENAME` | decision | 256, 462 | goal variable `w`; read base `bw` |
| `PASS_CLOSE_NSUM_BRIDGE` | decision | 493–502 | `nsum` bridge |

Every entry is `routine_specific: true`, `independently_derived: false` and
`used_by_emitter: true`.  The counted set is the single `kind=text` entry.

The emit condition is the actual branch in the shipped emitter:

```
src/tools/emit.rs:34360-34367
        if matches!(
            &info.spec.conclusion,
            Conclusion::VariableArith {
                form: VarArith::Madd,
                ..
            }
        ) {
            text = arith_derive::append_to_assembled_answer(text);
        }
```

## 6. Tool changes

- `research/axis-a/construction-records/schema.json` gains
  `hand_choices.hand_authored_texts` (with `name`, `kind`, `source`, `lines`,
  `line_start`, `line_end`, `keyed_on`, `routine_specific`,
  `independently_derived`, `used_by_emitter`, `emit_condition`, `evidence`) and
  the `still_hand_supplied` / `routine_specific_hand_authored_texts` counts.
  The `count` description now states the new basis.
- `tools/hand_choices.py` validates the inventory, counts the routine-specific
  `kind=text` entries, and prints the two numbers explicitly.  It refuses an
  entry with no `source` or no `evidence` pointer and refuses a forged zero
  with `hand-authored-text-uncounted:<name>`.
- `tools/evidence_dimensions.py` derives the inventory from the answer and the
  committed 712-line source during `--recompute-construction-record`, writes it
  into the record, changes the reported count and regenerates the
  `hand-choices.csv` ledger (new
  `routine_specific_hand_authored_texts` column).  The record was updated by
  that tool, not by hand:

```
python3 tools/evidence_dimensions.py --recompute-construction-record \
  research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json \
  --verdict .bench/xcii439/verdict.txt \
  --answer .bench/xcii438/x86.emitter.answer \
  --classification research/receipts/xcii438-emitter-closing.md \
  --attach-evidence research/evidence/x86.bignum_madd \
  research/evidence/x86.bignum_madd/MANIFEST.json
```

Output (verbatim; `rc=0`):

```
recompute: wrote research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  task x86.bignum_madd.BIGNUM_MADD_CORRECT
  emitter_reproduces true
  hand_choices_count 1 = 1 routine-specific hand-authored text(s) + 0 still_hand_supplied of 18 historical items (derived=13, no_longer_needed=5)
  hand_authored_text PASS_CLOSE_TACTIC source=src/tools/arith_derive/pass_close.rs lines=712 keyed_on=VarArith::Madd routine_specific=true
  verdict_answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  evidence_bundle research/evidence/x86.bignum_madd/MANIFEST.json sha256=c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3 files=6
  wrote research/axis-a/construction-records/hand-choices.csv
  wrote research/axis-a/evidence-dimensions.csv (x86.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible no->no)
```

`research/axis-a/evidence-dimensions.csv` is byte-identical after the run (it
does not appear in the diff): the record selects the same `no` cells.
`research/axis-a/coverage.csv` is untouched: **898 rows, 256
`official_accepted`** (coverage stays **256/898**).

## 7. Refusal control: a forged zero

The committed record was copied to `/tmp/tekmerion-xcii442-forged/` and only
`hand_choices.count` was changed to `0`, leaving `PASS_CLOSE_TACTIC` in the
inventory.  Command and output (verbatim; `rc=1`):

```
hand_choices: ../../../tmp/tekmerion-xcii442-forged
hand_choices: FAIL: x86.bignum_madd.construction.json: hand-authored-text-uncounted:PASS_CLOSE_TACTIC
hand_choices: FAIL: 1 record(s) without a usable count
```

The forged zero is refused **by name**.  A companion control (carried by the
Rust test `a_general_template_proven_on_another_routine_does_not_add_to_the_count`)
sets every `routine_specific` flag to `false` and reports:

```
0 routine-specific hand-authored texts + 0 still-hand-supplied historical items
```

so a general template proven on another routine does not add to the count.  An
inventory entry with an empty `source` is refused as
`hand-authored-text-missing-source:PASS_CLOSE_TACTIC` (test
`an_inventory_entry_without_a_source_pointer_is_refused`).

## 8. Tests

Targeted suite, run through the memory cap:

```
tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle
```

Verbatim result:

```
running 22 tests
...
test the_hand_choices_tool_counts_the_routine_specific_closing ... ok
test a_forged_zero_with_a_routine_specific_text_is_refused_by_name ... ok
test a_general_template_proven_on_another_routine_does_not_add_to_the_count ... ok
test an_inventory_entry_without_a_source_pointer_is_refused ... ok
...
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.62s

cap.sh: group=2045462 rc=0 sampled_group_peak_rss_kb=316260 max_process_vmhwm_kb=290704
```

Full suite, run through the same cap:

```
tools/cap.sh 8G -- cargo test --offline
```

Result (`rc=0`):

```
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=2045740 rc=0 sampled_group_peak_rss_kb=11722180 max_process_vmhwm_kb=599112
```

Receipt lint:

```
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint self-test ok: 11 cases
```

## 9. Files changed

```
$ git status --short
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/construction-records/schema.json
 M research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
 M tests/evidence_lifecycle.rs
 M tools/evidence_dimensions.py
 M tools/hand_choices.py
?? research/receipts/xcii442-hand-authored-texts.md

$ git diff --stat
 research/axis-a/construction-records/hand-choices.csv           |   4 +-
 research/axis-a/construction-records/schema.json                |  80 ++++++-
 .../x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json       | 122 +++++++++-
 tests/evidence_lifecycle.rs                                     | 174 +++++++++++++-
 tools/evidence_dimensions.py                                    | 337 +++++++++++++++++++++++++---
 tools/hand_choices.py                                           | 260 ++++++++++++++++++---
 6 files changed, 894 insertions(+), 83 deletions(-)
```

The receipt is the new `??` entry; the six modified paths are the tool, schema,
record, ledger and test changes.  This task stopped at the worktree; the changes
remain for the next step.
