# XCII.505 (T11.90.4) — gating the diagnostic wrapper and the entry-zero decision on the substituted-address shape

**Status: the standard x86 `bignum_madd` answer is byte-identical to the accepted
artifact again (`ac6c4c0e…`, 169177 B) and kernel-closes.** The fail-closed
`try … with TOTAL_GOAL_NOT_TERMINAL` diagnostic wrapper is emitted only for the
substituted-address shape (the decoded two-operand address rewrite); every other
shape (the standard `madd`, the xor-only substitutions, every schedule variant)
uses the original closing. The 12 xor-only and 50 schedule answers are
byte-identical to `766e53b`; the 38 address-substituted variants keep the
XCII.495 answers byte-for-byte; variant `000` still reaches the same named
residual.

> **Correction of record.** The brief's literal entry gate
> (`with_zero_entry(substituted_address && entry_words_zeroed_by_move_immediate(…))`,
> force `false` for every non-substituted shape) **does not** reproduce the
> artifacts. Measured, it breaks the standard `madd` (169234 B, `48e705c1…`),
> the whole schedule arm (0/50), 32 of the 38 address variants, and 2 of the 12
> xor-only variants — see §1.3. The gate that actually reproduces all four
> classes is `substituted_address || entry_words_zeroed_by_self_xor(…)`,
> x86-gated (see §1.2); it is what this receipt implements. The deviation is
> measured and stated, not hidden.

Everything below is from commands and files under `.bench/xcii505/`.

---

## 0. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          37          80           0           8          87
Swap:            125          74          51
```

Available 87 GiB ≥ 9 GiB. Disk: 79 G free. Every cargo/emit command ran through
`tools/cap.sh 8G`; each HOL run through `tools/cap.sh --timeout 2400 3G`, one
process at a time. A `766e53b` baseline emitter was built in an ignored worktree
`.bench/wt766` (removed after the measurements). `.bench/` is git-ignored.
Nothing committed or pushed.

---

## 1. The gate

### 1.1 The two changes

1. **Diagnostic wrapper** (`pass_close.rs`). The closing tactic is generated from
   one shared 600-line body by a small `pass_close_tactic!` macro. Two constants
   are produced from it:
   - `PASS_CLOSE_TACTIC` — the original, **without** the `try … with` wrapper,
     byte-identical to the pre-`540b5ac` constant (`git show 540b5ac^:…`).
   - `PASS_CLOSE_TACTIC_DIAGNOSTIC` — the same tactic with the fail-closed
     `try … with e -> print_string "TOTAL_GOAL_NOT_TERMINAL: …"; ALL_TAC`
     wrapper, byte-identical to the current (`540b5ac`) constant.
   `append_to_assembled_answer(answer, diagnostic)` selects the diagnostic form
   only when `diagnostic`, else the original. In `emit.rs` the splice site passes
   `answer_substituted_address(…)` (a re-decode of the same object via
   `disasm::disassemble` + `decoded_two_operand_address`), so the wrapper is
   emitted only for the substituted-address shape. The shared-body split was
   verified byte-for-byte before writing: `part1 + lead + part2 + tail` equals
   the current constant, and `part1 + part2 + ")\n"` equals the pre-`540b5ac`
   constant.

2. **Entry-boundary decision** (`emit.rs`, x86 madd branch):
   ```rust
   let entry_words = outer_rel.entry_words();
   if arch == "x86" && !entry_words.is_empty() {
       let entry_registers = roles.entry_word_registers(&entry_words);
       let substituted_address = arith_derive::decoded_two_operand_address(&steps);
       let self_xor = entry_registers.as_ref().is_some_and(|registers| {
           arith_derive::entry_words_zeroed_by_self_xor(&steps, registers)
       });
       outer_rel = outer_rel.with_zero_entry(substituted_address || self_xor);
   }
   ```
   The term is dropped (`zero = true`) for the substituted-address shape and for
   the standard self-xor prologue, and retained (`false`) for a non-substituted
   shape whose entry words are zeroed by a substituted `mov r, <zero>`. This is
   `entry_words_zeroed_by_self_xor`, a new predicate in `positional.rs` (unit
   test `the_self_xor_gate_matches_only_the_self_xor_prologue`). The block is
   x86-gated so the ARM `madd` decision (the earlier decoded one) is untouched.

### 1.2 Why this predicate, measured to the bytes

For each of the 100 frozen XCII.464 x86 variants and the standard object I
decoded the entry words (`r13`,`r14`), the three zeroing predicates, and whether
the target answer (baseline `766e53b`, or XCII.495 `after/` for the address
variants) drops or retains the entry term. The target is exactly:

```
drop  <=>  substituted_address  OR  entry_words_zeroed_by_self_xor
```

| class | count | `substituted_address` | target entry |
| --- | --- | --- | --- |
| standard `madd` | 1 | false | drop (self-xor true) |
| schedule_reordering | 50 | false | drop (self-xor true) |
| xor-only substitution | 12 | false | drop for {21,34} (both entry words self-xor); retain for the other 10 (an entry word became `mov r, 0`) |
| address substitution | 38 | true | drop (all) |

The 2 xor-only outliers are exactly the variants that left both entry words on
the standard `xor r,r` (e.g. `021` substitutes only `r15`, `034` substitutes
`rax`/`r10`/`r15`); the other 10 replaced at least one of `r13`/`r14` with
`mov r, 0`. The measured predicate reproduces that split; a blanket
`… && move_immediate` does not.

### 1.3 The brief's literal predicate is falsified

Built with `with_zero_entry(substituted_address && entry_words_zeroed_by_move_immediate(…))`
(the brief's item 2, verbatim) and swept over the same 100 variants:

```
x86 madd      : 48e705c1430463ffda38cde13a870385b4b3dd4d466c40333eecd7ee84b86dbd  (169234 B)
schedule      : 0/50  byte-identical to 766e53b
xor-only      : 10/12 byte-identical to 766e53b   (mismatch 21, 34)
address       : 6/38  byte-identical to XCII.495 after (only the 6 whose entry words are all-`mov`)
```

The standard answer differs from the accepted artifact by the entry term
`+ 2 EXP 64*h0 + l0` in the outer invariant: forcing `false` **retains** it,
whereas the accepted answer drops it. So the brief's "force false for
non-substituted shapes … restores the standard madd" is contradicted by the
artifact; the working gate is §1.2. No test or expectation was weakened to
reach this: the acceptance bytes are the arbiters.

---

## 2. Standard x86 `madd` digest and closure

| build | sha256 | bytes |
| --- | --- | --- |
| `766e53b` accepted artifact | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | 169177 |
| `deadfc8` / XCII.504 (`c2b2306e…`) | `c2b2306e5b5ba9c42b7e9002219156d9a7e63c5ae7a5696a773ca6091af2a1b5` | 169300 |
| **XCII.505 (this gate)** | **`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`** | **169177** |

```
$ sha256sum .bench/xcii505/x86.madd.answer research/evidence/x86.bignum_madd/answer.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii505/x86.madd.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  research/evidence/x86.bignum_madd/answer.answer
$ wc -c .bench/xcii505/x86.madd.answer
169177 .bench/xcii505/x86.madd.answer
$ diff research/evidence/x86.bignum_madd/answer.answer .bench/xcii505/x86.madd.answer && echo BYTE-IDENTICAL
BYTE-IDENTICAL
```

No remaining hunk. The `c2b2306e…`/`ac6c4c0e…` gap was the `pass_close.rs`
wrapper alone; gating it removes it.

---

## 3. Schedule / substitution comparison (100 emitted)

Sweep (`.bench/xcii503/sweep.py`) with the final `emit_x86`. Targets: the
`766e53b` baseline (built in `.bench/wt766`, which reproduces the accepted
standard artifact exactly) and the XCII.495 `after/` answers.

```
schedule == 766e53b:              50/50
xor-only == 766e53b:              12/12   {6,7,8,13,15,21,29,30,31,34,36,43}
address  == xcii495 after:        38/38
```

The 41 pre-existing schedule answers are a subset of the 50 schedule answers, so
all 41 are included. Variant `000` re-emitted by the final build is byte
identical to `after/000`:

```
5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02  .bench/xcii505/sub000.answer  (171060 B)
5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02  .bench/xcii495/after/000.answer
```

---

## 4. Kernel verdicts (`3G`, `--timeout 2400`, one at a time)

### 4.1 Standard `madd` — **CLOSED / ADMITTED**

```
$ tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement research/evidence/x86.bignum_madd/statement.query.txt \
    --library-dir .bench/xcii34/gen \
    --object research/evidence/x86.bignum_madd/object.o \
    --answer .bench/xcii505/x86.madd.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii505/sealed_std

===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
cap.sh: group=133051 rc=0 sampled_group_peak_rss_kb=39680 max_process_vmhwm_kb=6240
```

`hyp=0 frees=0 mask=[1,2,3]`, with the accepted answer digest. No
`TOTAL_GOAL_NOT_TERMINAL`, no `Failure("hd")`, no `MissingVerdict`.

### 4.2 Address-substituted variant `000` — named residual unchanged

```
$ tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_000.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_000.o \
    --answer .bench/xcii505/sub000.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii505/sealed_sub000

===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=140116 rc=5 sampled_group_peak_rss_kb=39668 max_process_vmhwm_kb=6216
```

The transcript carries the same named residual as XCII.495/XCII.504:
`TOTAL_GOAL_NOT_TERMINAL: Failure("hd")` then `===RESIDUAL===` (the inner-body
accumulator conservation `val sum_s4 + 2^64*val sum_s5 + … = 2^64*h0 + l0 + …`).
No checked verdict is claimed for any substitution variant.

---

## 5. Tests / clippy (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 893 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=126132 rc=0 sampled_group_peak_rss_kb=1943792 max_process_vmhwm_kb=1988492

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.10s
cap.sh: group=127674 rc=0 sampled_group_peak_rss_kb=6185516 max_process_vmhwm_kb=3790604

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.89s
cap.sh: group=127568 rc=0 sampled_group_peak_rss_kb=2730008 max_process_vmhwm_kb=1084596
```

893 lib (the 891 XCII.504 baseline + the pass_close diagnostic test + the
self-xor predicate test), 171 derive, clippy clean. No test was weakened; the two
new tests pin the wrapper split and the entry-shape predicate. `emit.rs`
`backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag`
also passes.

---

## 6. Boundary and honest interpretation

- **The accepted answer is restored, byte for byte.** The standard `madd` is
  `ac6c4c0e…` (169177 B), identical to `research/evidence/x86.bignum_madd/answer.answer`,
  and kernel-closes (`hyp=0 frees=0 mask=[1,2,3]`, ADMITTED).
- **All three variant classes are pinned.** Schedule 50/50 and xor-only 12/12 are
  byte-identical to `766e53b`; the 38 address-substituted variants are
  byte-identical to the XCII.495 `after/` answers. The 41 pre-existing schedule
  answers are inside the 50.
- **The brief's entry predicate is wrong, and that is recorded, not hidden.**
  `substituted_address && entry_words_zeroed_by_move_immediate` breaks the
  standard, the schedule arm, 32/38 address variants and 2/12 xor-only variants;
  the measured gate `substituted_address || entry_words_zeroed_by_self_xor`
  reproduces every target. The prior XCII.503 rationale ("the self-xor close
  requires the term retained") is contradicted by the accepted artifact, which
  drops it; the stale comment on
  `entry_words_zeroed_by_move_immediate` now points at XCII.505.
- **The diagnostic wrapper is gated, not removed.** The `try … with
  TOTAL_GOAL_NOT_TERMINAL` form remains, selected only for the substituted-address
  shape, so the substitution script still fails closed (no `X_GEN_TAC` crash) and
  reports the named residual instead of a crash.
- **Coverage unchanged.** No substitution variant is promoted to a checked
  verdict; `000` still REFUSES on the same inner-body accumulator-conservation
  residual. Coverage stays where it was (the standard `madd` is the same checked
  row).
- **ARM is untouched.** The entry re-decision is `arch == "x86"`-gated, so the
  ARM `madd` decision is the earlier decoded one.

---

## 7. Reproduction and `git status --short`

```
# standard and variants (ignored worktree for the baseline)
git worktree add --detach .bench/wt766 766e53b
(cd .bench/wt766 && tools/cap.sh 8G -- cargo build --offline --bin emit_x86)
tools/cap.sh 8G -- cargo build --offline --bin emit_x86
tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
                   --mode answer --out .bench/xcii505/x86.madd.answer
tools/cap.sh 8G -- python3 .bench/xcii503/sweep.py <emit_x86> .bench/xcii505/sweep_final.json
# kernel: the two sealed_capture.sh invocations in §4 (absolute --workdir)
git worktree remove --force .bench/wt766
```

At the end of the task:

```
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M src/tools/arith_derive/pass_close.rs
 M src/tools/arith_derive/positional.rs
 M src/tools/emit.rs
 M tools/evidence_dimensions.py
?? research/receipts/xcii502-evidence-migration.md
?? research/receipts/xcii503-zero-entry-gate.md
?? research/receipts/xcii504-madd-close-restore.md
?? research/receipts/xcii505-madd-byte-restore.md
```

The `research/axis-a/*`, `tools/evidence_dimensions.py` and the `xcii502`–`xcii504`
receipts are pre-existing changes not made by this task. This task changed only
`src/tools/emit.rs`, `src/tools/arith_derive/pass_close.rs`,
`src/tools/arith_derive/positional.rs` and this receipt; every artifact is under
git-ignored `.bench/`. Nothing was committed or pushed.
