# XCII.650 — extract reusable arithmetic primitives from `PASS_CLOSE_TACTIC` (T11.103.8 + T11.104.16)

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `e60cef430d71ef5d6348029ad292329c1a889645` at dispatch (verified with `git rev-parse HEAD`; no commit, push, branch switch, tag or stash was made)
- **Deliverable:** progressively remove the hand-authored tactic text from `src/tools/arith_derive/pass_close.rs` (791 lines) by extracting the reusable mathematical primitives into a typed module and assembling `PASS_CLOSE_TACTIC` from them, with the emitted x86 `bignum_madd` answer byte-identical (`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, 169177 B).
- **Result in one line:** 14 routine-independent HOL Light arithmetic primitives now live in `src/tools/arith_derive/pass_close_primitives.rs` behind named `pub const`s, a typed `PassClosePrimitive` enum and a reusable `render_bindings`; `pass_close.rs` assembles the tactic from their single-source macros; `tools/hand_choices.py` reports `PASS_CLOSE_TACTIC` at **394 lines** (was **791**), while the routine-specific text count honestly stays **1** (the remaining shape selectors / term destructuring / `TOTAL_EQ` wiring is still routine-specific; the extracted primitives are recorded separately with `routine_specific=false` and `independently_derived=false`). The emitted answer is byte-identical and `nonreg.py` reports `total=30 diff=0`.

No `TODO.md`, `README.md`, `research/sealed/**`, committed dashboard/CLAIMS by hand, or existing receipts were modified. The construction record was rewritten only through the sanctioned `tools/evidence_dimensions.py --recompute-construction-record` path. Scratch lives under git-ignored `.bench/xcii650/**`.

## 0. Resource record

`free -g` at dispatch:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          25          87           0          13         100
Swap:            125          74          51
```

Every heavy command ran through `tools/cap.sh`; no HOL proof build was needed; no cap fired.

## 1. Extraction layout

`src/tools/arith_derive/pass_close_primitives.rs` (new, 583 lines) holds the 14 reusable lemmas as `macro_rules! ..._text` literals (single source of truth), with named `pub const` strings derived from those macros:

`MADD_PASS_CARRIES`, `MOD_DIV_ID`, `MOD_DIV_SPLIT` (the `sft_opt` split lemma), `PARTIAL_SUM_BOUND`, `CARRY2`, `CARRY3`, `CARRYM`, `TOTAL_EQ`, `CS6_ZERO`, `P_TOTAL_BOUND`, `SPLIT_GENERIC`, `MIN_LE_L`, `MIN_LE_R`, `WORD_P64`.

The module also exports the typed `PassClosePrimitive` enum (`ALL`, `name`, `binding`, `text`) and `render_bindings(&[PassClosePrimitive]) -> String` for reusable composition. Tests in the module check that every primitive is a standalone `let ... prove ... in` block, that the named constants equal the macro texts, that a subset can be recombined, and that `PASS_CLOSE_TACTIC` starts with the rendered primitive prelude and has the pinned SHA-256 `7860ce2c7af926cf7837fb85b2d46ea69315c1db989a8ac533059a1fd786ffe5` (30879 bytes).

`src/tools/arith_derive/pass_close.rs` (now 598 lines) keeps only the routine-specific glue (shape selectors, term destructuring, `total_tac`, the final driver and the diagnostic wrapper), and assembles `PASS_CLOSE_TACTIC` / `PASS_CLOSE_TACTIC_DIAGNOSTIC` with `concat!` from the primitive macros. The public API is unchanged (`PASS_CLOSE_TACTIC: &str`, `PASS_CLOSE_TACTIC_DIAGNOSTIC: &str`, `append_to_assembled_answer`). `mod.rs` adds the module declaration and re-exports `PassClosePrimitive` and `render_bindings`.

## 2. `tools/hand_choices.py` — before and after

Before the extraction (dispatch state, 791-line source):

```console
$ python3 tools/hand_choices.py
hand_choices: research/axis-a/construction-records
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
  hand-authored: PASS_CLOSE_TACTIC (src/tools/arith_derive/pass_close.rs, 791 lines, keyed on VarArith::Madd, routine-specific; evidence src/tools/arith_derive/pass_close.rs, src/tools/emit.rs:34360-34367 (Conclusion::VariableArith { form: VarArith::Madd, .. }))
  historical: 12 premises + 6 terminal-stitch facts retained as input (18 items; 13 derived + 5 no longer needed + 0 still hand-supplied)
TOTAL: 1 hand choice(s) across 1 record(s) (1 routine-specific hand-authored text + 0 still hand-supplied historical items; 13 derived, 5 no longer needed; historical 12 premises + 6 terminal-stitch facts)
note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present.
```

After the extraction and sanctioned record recompute:

```console
$ python3 tools/hand_choices.py
hand_choices: research/axis-a/construction-records
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
  hand-authored: PASS_CLOSE_TACTIC (src/tools/arith_derive/pass_close.rs, 394 lines, keyed on VarArith::Madd, routine-specific; evidence src/tools/arith_derive/pass_close.rs, src/tools/emit.rs:34360-34367 (Conclusion::VariableArith { form: VarArith::Madd, .. }))
  historical: 12 premises + 6 terminal-stitch facts retained as input (18 items; 13 derived + 5 no longer needed + 0 still hand-supplied)
TOTAL: 1 hand choice(s) across 1 record(s) (1 routine-specific hand-authored text + 0 still hand-supplied historical items; 13 derived, 5 no longer needed; historical 12 premises + 6 terminal-stitch facts)
note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present.
```

The routine-specific text line count fell **791 → 394**; `line_start`/`line_end` moved **29–652 → 67–460** in the record. The total hand-choice count stays `1` because the remaining routine-specific wrapper text is still used by the emitter and is not independently derived; the extracted primitives are recorded in `hand_authored_texts` as `PASS_CLOSE_PRIMITIVES` (`kind=text`, `source=src/tools/arith_derive/pass_close_primitives.rs`, `lines=341`, `line_start=23`, `line_end=363`, `routine_specific=false`, `independently_derived=false`, `used_by_emitter=true`) and are not counted. `word_p64` is now a `kind=decision` entry under `PASS_CLOSE_PRIMITIVES`.

Sanctioned record recompute output:

```console
$ python3 tools/evidence_dimensions.py --recompute-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json --verdict .bench/xcii439/verdict.txt --answer .bench/xcii438/x86.emitter.answer --classification research/receipts/xcii438-emitter-closing.md --attach-evidence research/evidence/x86.bignum_madd research/evidence/x86.bignum_madd/MANIFEST.json
recompute: wrote research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  task x86.bignum_madd.BIGNUM_MADD_CORRECT
  emitter_reproduces true
  hand_choices_count 1 = 1 routine-specific hand-authored text(s) + 0 still_hand_supplied of 18 historical items (derived=13, no_longer_needed=5)
  hand_authored_text PASS_CLOSE_TACTIC source=src/tools/arith_derive/pass_close.rs lines=394 keyed_on=VarArith::Madd routine_specific=true
  hand_authored_text PASS_CLOSE_PRIMITIVES source=src/tools/arith_derive/pass_close_primitives.rs lines=341 keyed_on=reusable routine_specific=false
  verdict_answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  evidence_bundle research/evidence/x86.bignum_madd/MANIFEST.json sha256=c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3 files=6
  wrote research/axis-a/construction-records/hand-choices.csv
  wrote research/axis-a/evidence-dimensions.csv (x86.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible no->no)
```

Recorded source regions updated in `tools/evidence_dimensions.py`:

```text
PASS_CLOSE_LINES = 598
PASS_CLOSE_LINE_START = 67
PASS_CLOSE_LINE_END = 460
PASS_CLOSE_PRIMITIVES_SOURCE_LINES = 583
PASS_CLOSE_PRIMITIVES_LINE_START = 23
PASS_CLOSE_PRIMITIVES_LINE_END = 363
```

## 3. Emitted answer byte-identity

```console
$ tools/cap.sh --timeout 300 8G -- target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii650/x86_madd.answer --object .bench/s2n-bignum/x86/generic/bignum_madd.o --query .bench/xcii349/queries/x86.bignum_madd.BIGNUM_MADD_CORRECT.txt
...
wrote .bench/xcii650/x86_madd.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=4172924 rc=0 sampled_group_peak_rss_kb=63356 max_process_vmhwm_kb=66716
$ sha256sum .bench/xcii650/x86_madd.answer .bench/xcii438/x86.emitter.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii650/x86_madd.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii438/x86.emitter.answer
$ wc -c .bench/xcii650/x86_madd.answer .bench/xcii438/x86.emitter.answer
169177 .bench/xcii650/x86_madd.answer
169177 .bench/xcii438/x86.emitter.answer
$ cmp .bench/xcii650/x86_madd.answer .bench/xcii438/x86.emitter.answer && echo byte_identical
byte_identical
```

## 4. Census, dimensions and dashboard refresh

```console
$ tools/cap.sh --timeout 1800 12G -- cargo build --offline
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 15.90s
cap.sh: group=4156921 rc=0 sampled_group_peak_rss_kb=5732012 max_process_vmhwm_kb=3953268

$ tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py --tasks-file .bench/xcii649/tasks_census.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
...
  x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT emitted=1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3 audit=1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3 matches=yes emitter=355e21910856107933ff7fe1afe866635194d4acb3f9d02ae40a002b3b25b049
cap.sh: group=4158675 rc=0 sampled_group_peak_rss_kb=336132 max_process_vmhwm_kb=191032

$ grep "x86.bignum_madd.BIGNUM_MADD_CORRECT" research/axis-a/current-emission.csv
x86.bignum_madd.BIGNUM_MADD_CORRECT,standard,ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927,1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278,no,target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii349/x86.bignum_madd.BIGNUM_MADD_CORRECT.answer.txt --object .bench/s2n-bignum/x86/generic/bignum_madd.o --query .bench/xcii349/queries/x86.bignum_madd.BIGNUM_MADD_CORRECT.txt,e60cef430d71ef5d6348029ad292329c1a889645,355e21910856107933ff7fe1afe866635194d4acb3f9d02ae40a002b3b25b049,355e21910856107933ff7fe1afe866635194d4acb3f9d02ae40a002b3b25b049,98ccf4feb846e995bac6c90de419a0c3f077d79babea1eba19d41c4fac9ec3a7

$ tools/cap.sh --timeout 1800 12G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 274
  changed 0
  emitter_source_sha256 98ccf4feb846e995bac6c90de419a0c3f077d79babea1eba19d41c4fac9ec3a7
cap.sh: group=4168959 rc=0 sampled_group_peak_rss_kb=32472 max_process_vmhwm_kb=35132

$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (14756 bytes), research/dashboard.json (28056 bytes), updated research/CLAIMS.md metrics block; accepted=274/898 unsupported=624
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=274/898, unsupported=624; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

The `x86.bignum_madd.BIGNUM_MADD_CORRECT` census row's `emitted_sha256` is unchanged (`ac6c4c0e…`); its `matches=no` and audit digest are unchanged from HEAD, and only the emitter/source identity columns and compiler revision moved with the rebuilt source.

## 5. Tests and checks

```console
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --lib arith
...
running 386 tests
test result: ok. 386 passed; 0 failed; 0 ignored; 0 measured; 641 filtered out; finished in 2.02s
cap.sh: group=4150711 rc=0 sampled_group_peak_rss_kb=42796 max_process_vmhwm_kb=25956

$ tools/cap.sh --timeout 900 12G -- cargo test --offline --lib arith_derive::pass_close
running 7 tests
test tools::arith_derive::pass_close::tests::the_closing_is_compiled_in_and_fail_closed ... ok
test tools::arith_derive::pass_close_primitives::tests::named_constants_are_the_primitive_texts ... ok
test tools::arith_derive::pass_close::tests::the_diagnostic_closing_is_the_wrapped_original ... ok
test tools::arith_derive::pass_close_primitives::tests::every_primitive_is_a_standalone_let_proof ... ok
test tools::arith_derive::pass_close_primitives::tests::the_tactic_pins_the_exact_primitive_text ... ok
test tools::arith_derive::pass_close::tests::the_splice_replaces_the_final_close_paren ... ok
test tools::arith_derive::pass_close_primitives::tests::primitives_can_be_recombined_and_rendered_in_order ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 1020 filtered out; finished in 0.00s
cap.sh: group=4145436 rc=0 sampled_group_peak_rss_kb=4306660 max_process_vmhwm_kb=4700696

$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test evidence_lifecycle
running 25 tests
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.68s
cap.sh: group=4169212 rc=0 sampled_group_peak_rss_kb=8192316 max_process_vmhwm_kb=5511524

$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test tools_emit
running 18 tests
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
cap.sh: group=4172495 rc=0 sampled_group_peak_rss_kb=119524 max_process_vmhwm_kb=121876

$ tools/cap.sh --timeout 900 8G -- python3 .bench/xcii589/nonreg.py
...
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
...
total=30 diff=0
cap.sh: group=4172731 rc=0 sampled_group_peak_rss_kb=99924 max_process_vmhwm_kb=84516

$ python3 tools/test_research_dashboard.py
........
----------------------------------------------------------------------
Ran 8 tests in 3.078s

OK
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=274/898, unsupported=624; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/current_evidence.py --check
BASE_ROWS 274
EVENTS_APPLIED 160
REJECTIONS 0
ACCEPTED_TASKS 274
RESOLVED_IDENTITIES 274
MISSING 0
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 6. Files changed

- `src/tools/arith_derive/pass_close_primitives.rs` (new): typed reusable primitives, named constants, `render_bindings`, tests.
- `src/tools/arith_derive/pass_close.rs`: assembles `PASS_CLOSE_TACTIC` / diagnostic from the primitives; routine-specific wrapper retained; docs updated.
- `src/tools/arith_derive/mod.rs`: module declaration and exports (`PassClosePrimitive`, `render_bindings`).
- `tools/evidence_dimensions.py`: pinned line/region constants and regenerated inventory template (`PASS_CLOSE_TACTIC` 394 lines, reusable `PASS_CLOSE_PRIMITIVES` entry, relocated `WORD_P64` decision, updated decision line ranges).
- `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json` and `research/axis-a/construction-records/hand-choices.csv`: regenerated via the sanctioned `--recompute-construction-record` path.
- `research/axis-a/current-emission.csv`: regenerated via `tools/emission_census.py`.
- `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`: regenerated via `python3 tools/research_dashboard.py`.
- `tests/evidence_lifecycle.rs`: updated inventory assertions to the new entry count (7) and 394-line routine-specific region.
- `research/receipts/xcii650-pass-close-primitives.md` (this receipt).
