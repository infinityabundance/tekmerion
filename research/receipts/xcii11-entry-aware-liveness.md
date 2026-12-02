# TCII.6 — entry-aware liveness: the four non-zero-entry ARM schoolbook proofs close on Tekmerion's own backend

- **Date:** 2026-12-02
- **Branch:** `staging`, base `3efb410` (working tree modified, not committed)
- **Scope:** `arm.bignum_{sqr,mul}_{6_12,8_16}_alt` (entry 4, 4, 16, 12 bytes), with
  `arm.bignum_{sqr,mul}_4_8_alt` (entry 0) as the byte-identity / regression control.
- **Result:** all six close with `TEKMERION_ARM_ACCSTEPS_TAC` **and liveness enabled**;
  the official evaluator returns `OK,6`. No task needs the upstream step set, and the
  `entry > 0 => ARM_ACCSTEPS_TAC` fallback is **removed**, not retained.
- **Answer fixtures unchanged.** `tests/tools_emit.rs` passes untouched; the two
  entry-zero schoolbook answers are byte-identical to their recorded hashes.

## 1. The four coordinates, and which conversion was wrong

| coordinate | meaning | source of truth |
|---|---|---|
| `ObjectOffset(u64)` | byte offset in the trimmed machine code; `0` is the first word | the query's `read PC s = word (pc + k)` |
| `InstructionIndex(usize)` | 1-based position in the decoded instruction sequence | the exec rule's `decode_ths` array, indexed by **byte offset**; every fourth slot is `Some` |
| `ExecutionStep(usize)` | 1-based ordinal of an executed instruction, `s1` = first after entry | `(end - entry) / 4` |
| proof-state identity | the opaque HOL term named `sN` | `ENSURES_INIT_TAC "s0"` then one term per step |

The emitted `TEKMERION_LIVENESS` folds `decode_ths` and numbers the compacted
instruction list `step = i + 1`, i.e. **decoded positions**. `TEKMERION_ARM_STEP_TAC`
reads the integer out of its `sname` argument and passes it to
`TEKMERION_ASSUMPTION_STATE_UPDATE_TAC`, so for non-zero entry the old code compared
two different coordinates:

```
decoded position of executed instruction k = entry/4 + k
old state label                            = k
```

The two coincide only when `entry = 0`.

### Why the wrong direction drops live facts

`lu` (last use) under-shift is *conservative*: a larger recorded last use keeps a fact
longer. The drop came from the **flag epoch table** `fdead`. `fdead(f, step)` is true
when no read of `f` occurs in `[step, next_write_of_f)`. Evaluating it at a *smaller*
decoded position can land inside an earlier epoch that is already dead, while the true
position is inside a live epoch of the same flag. Measured: the first executed
instruction of `sqr_6_12_alt` is decoded position 2, but the old label was `s1`; the
filter therefore consulted `fdead(flag:CF, 1)` (the prologue epoch) instead of
`fdead(flag:CF, 2)`, dropped live carry facts, left the upper output words as raw
memory reads, and `REAL_ARITH` reported `linear_ineqs: no contradiction` (the failure
recorded in `xcii5-armschoolbook-family.md` §6).

The fix chosen is to make the label the liveness coordinate: state `sN` now carries
the **decoded position** of the instruction it executes. No emitted preamble text
changed, so every entry-zero answer (which shares that preamble) is byte-identical.
The alternative — shifting the OCaml analysis by an entry offset passed from Rust —
would have changed the shared preamble and forced a re-record of all 18 ARM answer
fixtures for no gain.

## 2. The fix

`src/tools/emit.rs`:

- new types `ObjectOffset`, `InstructionIndex`, `ExecutionStep` and the total
  conversions `ObjectOffset::instruction`, `ExecutionStep::instruction`,
  `InstructionIndex::step_from`; off-byte-boundary and before-entry cases are `None`,
  not panics;
- `SchoolbookSpan::new` validates the queried `[entry, end)` span and returns it in
  decoded positions (`first = entry/4 + 1`, `last = entry/4 + executed`);
- `schoolbook_plan` keeps the accumulate set in decoded positions (no `i - entry/4`
  remap), filters it to `SchoolbookSpan`, and emits
  `(first -- last)` instead of `(1 -- executed)`;
- the `let simulation = if entry_steps > 0 { Upstream } else { backend }` branch is
  deleted: the schoolbook slice always uses `backend` (default Tekmerion).

The emitted call now reads, e.g. `TEKMERION_ARM_ACCSTEPS_TAC ... (2--100)`, and the
accumulate indices are object positions `3,4,6,...`, exactly the numbers
`TEKMERION_LIVENESS` assigned.

### Honest scope of the analysis

The analysis still covers the whole object, including instructions the slice does not
execute. That is safe in the direction that matters: prologue positions are below every
executed step and epilogue reads only raise `lu` / keep flag epochs live; `first_store`
is likewise a whole-object minimum (measured `1` for all six, which keeps memory facts).
No excluded instruction can make an executed step look *more* dead.

One assumption is shared with the old code and checked by the fixtures: `decode_ths` has
an entry at every 4-byte offset and every word of these objects decodes, so a compacted
decoded position equals the object word ordinal (`Step.index`). A word that failed to
decode would make `ARM_MK_EXEC_RULE` fail outright, so it cannot silently shift the
coordinate.

## 3. The test that would have caught it

`src/tools/emit.rs::backend_tests::a_non_zero_entry_labels_steps_by_decoded_position`
builds a synthetic 8-instruction decoded slice, enters at byte 16, and asserts the
plan is

```
first = 5, last = 7, accumulate = [5,6,7]
TEKMERION_ARM_ACCSTEPS_TAC EXEC [5;6;7] (5--7)
```

The old code emitted `[1;2;3] (1--3)` for the same slice, so the assertion fails under
the old indexing. `an_entry_at_the_object_start_keeps_the_ordinal_labels` is the control
(entry 0 => `1..5`, unchanged). `the_coordinate_conversions_round_trip_through_an_entry`
pins `ExecutionStep(1)` at entry 16 to decoded position 5 and an unaligned/negative
offset to rejection. `tests/structure_dispatch.rs` additionally runs the real committed
decoded fixtures for all six objects and asserts the emitted span is
`(entry_steps+1 -- entry_steps+executed)` and that the old `(1--executed)` span is
absent whenever `entry_steps > 0`.

## 4. Verification

`free -g` before the runs (GB):

```
total 125  used 38  free 54  shared 10  buff/cache 42  available 86
total 125  used 39  free 64  shared 10  buff/cache 32  available 86
total 125  used 38  free 77  shared  8  buff/cache 19  available 87
```

Available memory is above `3 x 12G` in every snapshot. Every allocating step ran through
`tools/cap.sh`; proof runs were one at a time.

### Build, clippy, tests (verbatim tail lines)

```
$ tools/cap.sh 12G -- cargo build --offline
   Compiling tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.79s
cap.sh: group=1533379 rc=0 sampled_group_peak_rss_kb=2046396 max_process_vmhwm_kb=514168

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.07s
cap.sh: group=1535836 rc=0 sampled_group_peak_rss_kb=1067452 max_process_vmhwm_kb=430684

$ tools/cap.sh 12G -- cargo test --offline            # full suite
TOTAL passed=829 failed=0 ignored=2                   # 84 `test result:` lines
cap.sh: group=1536421 rc=0 sampled_group_peak_rss_kb=3717680 max_process_vmhwm_kb=1647308
```

Targeted result lines:

```
$ tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 220 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
$ tools/cap.sh 12G -- cargo test --offline --test tools_emit
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
$ tools/cap.sh 12G -- cargo test --offline --test structure_dispatch
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
$ tools/cap.sh 12G -- cargo test --offline --test tools_derive
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

`tools_emit` (15/15) is the byte-identity check over the 18 ARM and 9 x86 answer
fixtures. It was not touched and no fixture was re-recorded.

## 5. Official evaluator (unmodified problem, setup and evaluator)

All six answers were emitted from the current tree (`--mode answer`, default backend),
retrieved with the bench's own `retrieve-problem.py`, combined and run one core at a
time. No evaluator file, problem statement, setup, or tracked timeout was edited.

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir xcii11-work --name <id>    # six
$ <repo>/target/debug/emit --task <id> --mode answer \
      --out xcii11-work/<id>/answer.txt                                    # six
$ tools/cap.sh --timeout 4200 12G -- python3 combine-answer-and-setup.py xcii11-work 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT: syntactic check PASSED
arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT: syntactic check PASSED
arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT: syntactic check PASSED
arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT: syntactic check PASSED
arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT: syntactic check PASSED
arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT: syntactic check PASSED
eval-20261202_040515
cap.sh: group=1503987 rc=0 sampled_group_peak_rss_kb=373144 max_process_vmhwm_kb=213268

$ tools/cap.sh --timeout 10800 12G -- bash run-answers.sh eval-20261202_040515 1
cap.sh: group=1504645 rc=0 sampled_group_peak_rss_kb=958792 max_process_vmhwm_kb=833588

$ python3 collect-verdicts.py eval-20261202_040515 xcii11-official-eval.csv
```

PROFILE lines (bench `prove` wall, seconds) and route actually emitted:

| task | entry_steps | backend | emitted span | PROFILE | verdict |
|---|---:|---|---|---:|---|
| `arm.bignum_sqr_4_8_alt` | 0 | `TEKMERION_ARM_ACCSTEPS_TAC` | `(1--49)` | 1.667 | OK |
| `arm.bignum_mul_4_8_alt` | 0 | `TEKMERION_ARM_ACCSTEPS_TAC` | `(1--71)` | 2.657 | OK |
| `arm.bignum_sqr_6_12_alt` | 1 | `TEKMERION_ARM_ACCSTEPS_TAC` | `(2--100)` | 5.402 | OK |
| `arm.bignum_mul_6_12_alt` | 1 | `TEKMERION_ARM_ACCSTEPS_TAC` | `(2--156)` | 8.791 | OK |
| `arm.bignum_sqr_8_16_alt` | 4 | `TEKMERION_ARM_ACCSTEPS_TAC` | `(5--170)` | 13.107 | OK |
| `arm.bignum_mul_8_16_alt` | 3 | `TEKMERION_ARM_ACCSTEPS_TAC` | `(4--274)` | 28.054 | OK |

Every run: `*.run.errlog` has 0 lines; every judge file contains exactly `OK`.

Verdict CSV body (verbatim from `collect-verdicts.py`; the temporary CSV was not
kept because it is outside the files this task may write):

```
Problem,Verdict
arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT,OK
arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT,OK
arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT,OK
arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT,OK
arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT,OK
arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT,OK
--,
SUMMARY,
OK,6
```

### Liveness was enabled, not silently unavailable

The official answer inlines the portable preamble (`TEKMERION_MEASURE = ref false`), so
its text does not print the liveness verdict. To show the filter actually ran, copies
of the two evaluator `.ml` programs were made under `.bench/.../xcii11-measure/` and the
**only** change was `let TEKMERION_MEASURE = ref false` -> `ref true` (no tactic,
query, judge or library change). Recompiled and re-run:

```
LEVER liveness on=1 instructions=102 first_store=1
TEKMERION_LIVE step=2 dropped=0 keys=
PROFILE arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT 5.332 OK

LEVER liveness on=1 instructions=175 first_store=1
TEKMERION_LIVE step=5 dropped=0 keys=
PROFILE arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT 13.873 OK
cap.sh: group=1515115 rc=0 sampled_group_peak_rss_kb=947700 max_process_vmhwm_kb=827004
```

`step=2` and `step=5` are exactly the decoded positions of the first executed
instructions of the entry-4 and entry-16 objects; under the old labelling they were
`step=1`. Both diagnostic judge files are `OK` (`xxd`: `4f4b`), 0-line errlogs. This is a
diagnostic copy, not the official verdict; the table above is from the untouched run.

## 6. Answer fixtures and byte identity

- `tests/tools_emit.rs` is untouched; `arm_answers_are_byte_identical` and
  `x86_answers_are_byte_identical` pass (15/15 in that target). No preamble text was
  changed, so all 18 committed ARM fixtures (add/sub/neg, entry 0) are byte-identical.
- Entry-zero schoolbook answers are byte-identical to the hashes in
  `xcii5-armschoolbook-family.md` §8:

  ```
  cc9ce3ae638885014de06250a341edfcddd3b802e61e66a0c3a9a5d870f584e9  sqr_4_8_alt
  c7991b9abbb90b4cddd4ad408e66a99b4050508f08fc593cffe378b5cf23e649  mul_4_8_alt
  ```

- The four non-zero-entry answers changed **by construction**: their state labels and
  accumulate indices are now decoded positions and they use
  `TEKMERION_ARM_ACCSTEPS_TAC` instead of `ARM_ACCSTEPS_TAC`. New hashes:

  ```
  b636fe090ce36c34d4d490628995dfb6f292ca43ad14d2b392b6e47ec205c352  sqr_6_12_alt
  9e60cac98d5c48abbaf01ae07a259bcf16e40d1506a92c318344b573833a0eac  mul_6_12_alt
  db066e4ff7831d7144368259662950351e3d29b59b39ca4547c051b1b4441de6  sqr_8_16_alt
  5a578533dff61fb731524e85ccdea9c17c8ff81e2aa8fe485f818d5977b320c8  mul_8_16_alt
  ```

  These four are not among the 27 committed answer fixtures, so no recorded fixture
  needed re-recording.

## 7. Files changed (SHA-256)

```
e990e1fa325feb2f65e588d7249e1e45f41bedd7d7435f6f82766ad6fada09e7  src/tools/emit.rs  (pre-rustfmt pass)
91872affb4026aad8ce35836d09ed6e879ad64062374f071ceabdc1faf38208c  src/tools/emit.rs  (final)
bb793b6f815d024f9d28e2fdcc14c9796a1be6c47eb2c1b79a809caf76cdb588  tests/structure_dispatch.rs
```

`src/tools/derive.rs`, `src/tools/shape.rs`, `tests/tools_emit.rs`, the evaluator,
`research/axis-a/**`, `Cargo.*` and `TODO.md` are unchanged. The committed decoded
fixtures are unchanged. `.bench/xcii11-*` artefacts are git-ignored scratch and are not
committed.

## 8. Honest limits

- **The liveness OCaml was not edited.** The defect was the coordinate the step tactic
  consumed; the fix aligns that coordinate with the analysis. The analysis still
  covers unexecuted prologue/epilogue instructions, which can only keep facts longer
  (see §2).
- **No task remains on the upstream fallback.** The conditional fallback is gone. The
  explicit user override `TEKMERION_SIM_BACKEND=upstream` still exists for all tasks;
  it was not used here.
- **Solver label by invocation.** The close path installed on the goal ends in
  `ACCUMULATOR_POP_ASSUM_LIST(... DECARRY_RULE) THEN ... REAL_ARITH_TAC`; no
  `CSAT`/`cadical` call is on it. `CSAT` does appear in the inlined library preamble
  (as in every answer); that is not an invocation on the path proved here.
- **Wall times** are the bench `PROFILE` values (`prove` only), not process wall time.
- This is a regression/repair result for six development-corpus tasks, not held-out
  generalisation and not a coverage claim.
