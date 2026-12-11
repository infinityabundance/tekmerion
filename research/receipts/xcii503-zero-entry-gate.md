# XCII.503 (T11.90.4, first half) — the zero-entry gate and the real regression

**Status: STOPPED at the brief's stop condition. The requested gate is implemented
and tested, but it is a behavioural no-op: the x86 `bignum_madd` answer is **not**
restored to `ac6c4c0e…`. The remaining diff is not the entry-boundary term; it is
the rest of commit `540b5ac` (body-conjunct reshaping + the fail-closed terminal
close), one half of which lives in `pass_close.rs`, which the brief forbids editing.**

No claim of a restored answer, no kernel verdict for a restored answer, and no
coverage change is made here. Everything below is from files and command output
under `.bench/xcii503/`.

---

## 0. Environment and resources

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          41          74           0          10          83
Swap:            125          68          56
```

Available 83 GiB ≥ 9 GiB, so the capped HOL runs were allowed. Disk: 80 G free on
the project volume. Every cargo command ran through `tools/cap.sh 8G`; every HOL
run through `tools/cap.sh --timeout 2400 3G`, one process at a time.

---

## 1. Bisect (verbatim digests)

| build | x86 madd answer sha256 | bytes |
| --- | --- | --- |
| `766e53b` (T11.89.24, parent) | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | 169177 |
| `deadfc8` = HEAD (post-`540b5ac`) | `a4ac6d62606436f3de260801ada06f395293964af2679e4670297377f2c43087` | 169404 |
| HEAD + requested gate (this task) | `a4ac6d62606436f3de260801ada06f395293964af2679e4670297377f2c43087` | 169404 |

`766e53b` was built in an ignored worktree `.bench/wt766` and reproduces the
accepted artifact `research/evidence/x86.bignum_madd/answer.answer` exactly
(`ac6c4c0e…`, 169177 B). HEAD reproduces the broken `a4ac6d…` (169404 B).

```
$ sha256sum .bench/xcii503/x86.madd.766e53b.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii503/x86.madd.766e53b.answer
$ sha256sum research/evidence/x86.bignum_madd/answer.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  research/evidence/x86.bignum_madd/answer.answer
$ sha256sum .bench/xcii503/x86.madd.head.answer
a4ac6d62606436f3de260801ada06f395293964af2679e4670297377f2c43087  .bench/xcii503/x86.madd.head.answer
$ sha256sum .bench/xcii503/x86.madd.fixed.answer
a4ac6d62606436f3de260801ada06f395293964af2679e4670297377f2c43087  .bench/xcii503/x86.madd.fixed.answer
```

---

## 2. The requested gate (implemented)

`540b5ac` added, in `src/tools/emit.rs` (`build_short`, ~L23913), a block that
resolved the typed entry tokens through the role map and called
`with_zero_entry(entry_zeroed)` **unconditionally**, forcing the entry term
**off** whenever `entry_words_zeroed` matched — whether the preamble used
`xor r, r` or `mov r, 0x0`.

The brief asks to gate this on the *substitution* idiom only. Implemented:

- `src/tools/arith_derive/positional.rs`: added
  `entry_words_zeroed_by_move_immediate(steps, words)`, which accepts only a
  `mov` / `movq` / `movabs*` of a decoded zero immediate into the resolved
  destination register. It extracts the existing literal-zero parser to a
  private `decoded_zero_immediate`, leaving `entry_words_zeroed`'s semantics
  unchanged for its other callers. `xor r, r` does **not** satisfy the new
  predicate.
- `src/tools/emit.rs`: the entry decision now only **forces a drop** when the
  move-immediate predicate holds; otherwise it **leaves the earlier decoded
  decision** (T11.53.2, taken before the block ran) intact instead of
  overwriting it with `with_zero_entry(false)`.

The "leave the earlier decision" detail matters: `outer_rel` is cloned from
`rel`, the relation that already carries the L23356 `with_zero_entry` decision.
Forcing `false` there is what actually retained the term and produced the
169461-byte answer; only forcing `true` for the substitution idiom is faithful
to "keep the previous behaviour".

### 2.1 Tests added (`positional.rs`, `xcii340_tests`)

- `a_self_xor_does_not_satisfy_the_move_immediate_gate` — `xor r, r` zeroes the
  words by `entry_words_zeroed` but not by the new predicate.
- `a_move_of_a_zero_immediate_satisfies_the_gate` — `mov r, 0x0` / `movq r, 0`.
- `a_move_of_a_nonzero_immediate_does_not_satisfy_the_gate`.

No test was weakened; `entry_words_zeroed`'s existing tests still pass.

---

## 3. Result: the gate is a behavioural no-op

Dumping all 50 schedule-reordering and all 50 instruction-substitution answers
with the `766e53b` build, the HEAD build, and the HEAD+gate build
(`.bench/xcii503/{base766,head,gate}.json`):

| arm | `766e53b` emitted | HEAD emitted | gate emitted | HEAD == gate |
| --- | --- | --- | --- | --- |
| schedule_reordering | 50/50 | 50/50 | 50/50 | **all 50 identical** |
| instruction_substitution | 50/50 | 50/50 | 50/50 | **all 50 identical** |

The gate changes **zero** answer digests versus HEAD. On the standard x86
`madd` it is also a no-op (`a4ac6d…` stays `a4ac6d…`). Therefore the gate
**does not restore `ac6c4c0e…`**, and it does not restore the 41 schedule / 12
xor-only baselines either:

| subset | byte-identical to `766e53b` |
| --- | --- |
| schedule, 41 manifest-emitted | **0 / 41** |
| schedule, all 50 | 0 / 50 |
| substitution, 12 xor-only | **0 / 12** |
| substitution, 38 mov (new behaviour) | kept: **38 / 38 match the XCII.495 `after/` answers** |

The 38 mov variants still emit exactly the XCII.495 "after" behaviour
(`gate == xcii495/after` for 50/50 indices, 38/38 mov variants), so the
substitution residual is unchanged (see §6).

---

## 4. The actual remaining diff — the entry term is not in it

`diff` of the `766e53b` answer against the HEAD answer has exactly six hunks:

```
1605c1605
1690c1690
1694c1694
1697c1697
2411a2412
2471c2472,2475
```

- **Outside the invariant (the decisive point).** The outer-invariant line that
  carries the entry boundary (answer line 956) is **identical** in `766e53b`
  and HEAD: both *omit* `2 EXP 64*h0 + l0`. Counting `2 EXP 64*h0 + l0`:

  ```
  766e53b: line 1441 (×2)          -- 2 occurrences
  HEAD:    line 1441 (×2)          -- 2 occurrences
  gate:    lines 956,1441(×3),1784 -- 5 occurrences   (only because the first,
          incorrect, "force false" gate retained the term)
  ```

  So the accepted answer and HEAD both **drop** the entry term; the brief's
  premise ("the accepted close was built against the retained term") is not
  what the artifact shows.

- **What the six hunks actually are** (all from `540b5ac`):
  - `emit.rs` body: the x86 body-conjunct selection was reshaped from a
    positional `THENL [ … ]` to a shape-matching
    `REPEAT CONJ_TAC THEN ( … ORELSE … ORELSE ALL_TAC)` chain
    (answer lines 1690/1694/1697), and `WORD_XOR_REFL; VAL_WORD_0` was added to
    the body rewrite set for every x86 shape (answer line 1605).
  - `pass_close.rs`: `PASS_CLOSE_TACTIC` now wraps the terminal extraction in a
    fail-closed `try … with e -> print_string "TOTAL_GOAL_NOT_TERMINAL: …";
    ALL_TAC` (answer lines 2411 and 2471). **This file is on the brief's
    forbidden list.**

The HEAD answer's non-closure is the fail-closed wrapper reporting the reshaped
body leaving a non-terminal goal. It is not an entry-term effect.

---

## 5. Kernel verdicts (controls, `3G`, `--timeout 2400`, one at a time)

**5.1 `ac6c4c0e…` (the `766e53b`/accepted artifact), frozen query + object.**
This confirms the *target* is valid and closes; it is **not** an output of the
current build.

```
$ free -g              # available 83 GiB before the run
$ tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement research/evidence/x86.bignum_madd/statement.query.txt \
    --library-dir .bench/xcii34/gen \
    --object research/evidence/x86.bignum_madd/object.o \
    --answer .bench/xcii503/x86.madd.766e53b.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir …/.bench/xcii503/sealed_baseline

===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT
  conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
  hyp=0 frees=0 axiom_mask=1,2,3
  object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
cap.sh: group=2648 rc=0 sampled_group_peak_rss_kb=39640 max_process_vmhwm_kb=8284
```

`hyp=0`, `frees=0`, mask `1,2,3` — the accepted artifact closes exactly as
recorded, with the frozen query and object.

**5.2 HEAD's `a4ac6d…` (same frozen query + object): does not close.**

```
TOTAL_GOAL_NOT_TERMINAL: Failure("hd")
Rejection: MissingVerdict { detail: Diagnostic { text:
  "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=17802 rc=5 sampled_group_peak_rss_kb=39696 max_process_vmhwm_kb=6184
```

**5.3 Substitution mov variant `000` (gate build, frozen XCII.464 query+object):
named residual unchanged.**

```
$ sha256sum .bench/xcii503/sub000.gate.answer
5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02  (171060 B)
# = .bench/xcii495/after/000.answer

TOTAL_GOAL_NOT_TERMINAL: Failure("hd")
===RESIDUAL===
`val sum_s4 +
 18446744073709551616 * val sum_s5 +
 340282366920938463463374607431768211456 * val sum_s6 +
 6277101735386680763835789423207666416102355444464034512896 *
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) =
 18446744073709551616 * h0 +
 l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))`
Rejection: MissingVerdict
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=10120 rc=5 sampled_group_peak_rss_kb=39904 max_process_vmhwm_kb=6268
```

This is byte-for-byte the XCII.495 residual: the inner-body accumulator
conservation. The substitution residual is named and unchanged; no `===CLOSED===`
or `status=checked` is claimed for any substitution variant.

---

## 6. Required test / clippy commands (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 889 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=4190277 rc=0 sampled_group_peak_rss_kb=2902664 max_process_vmhwm_kb=2972968

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=4191830 rc=0 sampled_group_peak_rss_kb=3619332 max_process_vmhwm_kb=3483688

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 14.43s
cap.sh: group=686 rc=0 sampled_group_peak_rss_kb=2022912 max_process_vmhwm_kb=1029952
```

889 lib (3 new gate tests), 171 derive, clippy clean. No test weakened.

---

## 7. Boundary and honest interpretation

- **The requested gate is implemented and precise, but insufficient.** It only
  forces the entry boundary off for `mov reg, <zero>`; it is byte-for-byte a
  no-op on the standard x86 `madd` and on all 100 variant answers. The standard
  answer stays `a4ac6d…` (169404 B), **not** `ac6c4c0e…` (169177 B).
- **The brief's root-cause attribution is falsified by the artifact.** The
  accepted answer `ac6c4c0e…` *drops* the entry term from the outer invariant
  (line 956 has no `2 EXP 64*h0 + l0`), and so does HEAD. The entry term is not
  among the six differing hunks. The regression is the rest of `540b5ac`: the
  x86 body-conjunct `THENL`→`ORELSE` reshape and `WORD_XOR_REFL` rewrite in
  `emit.rs`, plus the fail-closed `try … with` in `pass_close.rs`.
- **Byte-identity is unreachable under the allowed-file constraint.** The two
  `pass_close.rs` hunks are required to restore the exact `ac6c4c0e…` bytes, and
  `pass_close.rs` is forbidden by the brief. No adjustment of the expectation was
  made; this is reported as the remaining diff.
- **Substitution residual unchanged; coverage unchanged.** The 38 mov variants
  keep the XCII.495 behaviour (50/50 identical to `xc495/after`); variant `000`
  still reaches the same inner-body accumulator-conservation residual. No
  coverage change and no checked verdict for any variant.
- **Control kernel runs do not validate the current build.** `ac6c4c0e…` closes
  because it is the `766e53b`/accepted artifact, not because the current emitter
  reproduces it.

### Stop condition

The standard answer differs after the gate. Per the brief ("If the standard
answer still differs after the gate, stop and report the remaining diff rather
than adjusting the expectation"), the work stops here; nothing is committed or
pushed.

---

## 8. Reproduction and `git status --short`

```
# baseline and regression (ignored worktrees; frozen inputs)
git worktree add --detach .bench/wt766 766e53b
git worktree add --detach .bench/wt90  deadfc8
(cd .bench/wt766 && tools/cap.sh 8G -- cargo build --offline --bin emit_x86)
(cd .bench/wt90  && tools/cap.sh 8G -- cargo build --offline --bin emit_x86)
tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
                   --mode answer --out .bench/xcii503/x86.madd.fixed.answer
tools/cap.sh 8G -- python3 .bench/xcii503/sweep.py <emit_x86> <out.json>   # both arms
# kernel controls: the sealed_capture.sh invocations in §5
```

At the end of the task (`git status --short`; the two `research/axis-a` files,
`tools/evidence_dimensions.py` and `xcii502-evidence-migration.md` are pre-existing
changes not made by this task):

```
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M src/tools/arith_derive/positional.rs
 M src/tools/emit.rs
 M tools/evidence_dimensions.py
?? research/receipts/xcii502-evidence-migration.md
?? research/receipts/xcii503-zero-entry-gate.md
```

Only allowed files were changed by this task (`emit.rs`, `positional.rs`, this
receipt); every artifact is under git-ignored `.bench/`. Nothing was committed
or pushed.
