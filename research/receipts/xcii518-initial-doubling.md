# XCII.518 — folding the decoded `add d,d` doubling chain in the substituted inner-initial pointer close (T11.90.16, Piece A)

Task: T11.90.16 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.
Predecessor: XCII.517 (`research/receipts/xcii517-substitution-close.md`).

This receipt records Piece A of the XCII.517 boundary: the *inner-initial*
pointer subgoals of the two-operand address-build substitutions. It shows the
exact failing goals, the decoded-shape fold that closes them, the digest
comparison, the kernel verdicts, and the remaining boundary. It claims **no
checked verdict** for any variant the kernel did not return `status=checked` for
(none did).

Verdict up front: **the two inner-initial pointer subgoals close for 000 and
004.** Variant 000 drops from 3 subgoals to **1** (the inner-body accumulator,
Piece B); variant 004 drops from 2 subgoals to **1** (the same accumulator). The
standard `madd`, all 50 schedule answers, and the 12 xor-only substitution
answers are **byte-identical**. The address-build family changes (see §4 for the
22-vs-38 count).

---

## 0. Resource record

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          66          54           0           5          58
Swap:            125          77          47
$ df -h /mnt/1tb_kingston | tail -n 1
/dev/nvme1n1p1  1.3T  1.2T   76G  95% /mnt/1tb_kingston
```

Availability gate: `58 GiB ≥ 3 × 3 G = 9 GiB`; disk `76 G ≥ 3 G`. Every kernel
run was one process at a time under `tools/cap.sh --timeout 2400 3G --` and the
inner `sealed_capture.sh --cap 3G --timeout 2400`. The inner kernel peaked at
`557972 KiB` (000) and `616872 KiB` (004) — far below the 3 G cap. No cap fired,
no OOM.

---

## 1. The failing subgoals (verbatim, from the XCII.517 baseline)

The two inner-initial pointer subgoals as printed by the baseline residual
(`.bench/xcii517/sealed_000/verdict.transcript`, 3-subgoal residual). The
condition inside the clamp shows as `i + 1` here because the emitted close
re-ran `ASM_REWRITE_TAC[]` with `val (word_add (word i) (word 1)) = i + 1` before
failing; the goal the fold acts on carries the same clamp with `val (…)`.

**`x` pointer (subgoal 2):**

```
`word_add
 (word_add
  (word_add
   (word_add
    (if i + 1 < n
     then word 0
     else word_sub (word_add (word i) (word 1)) (word n))
   (if i + 1 < n
    then word 0
    else word_sub (word_add (word i) (word 1)) (word n)))
  (word_add
   (if i + 1 < n
    then word 0
    else word_sub (word_add (word i) (word 1)) (word n))
  (if i + 1 < n
   then word 0
   else word_sub (word_add (word i) (word 1)) (word n))))
 (word_add
  (word_add
   (if i + 1 < n
    then word 0
    else word_sub (word_add (word i) (word 1)) (word n))
  (if i + 1 < n
   then word 0
   else word_sub (word_add (word i) (word 1)) (word n)))
 (word_add
  (if i + 1 < n
   then word 0
   else word_sub (word_add (word i) (word 1)) (word n))
 (if i + 1 < n
  then word 0
  else word_sub (word_add (word i) (word 1)) (word n)))))
 (word x) =
 word_add (word x)
 (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n)))))`
```

**`y` pointer (subgoal 3):**

```
`word_add
 (word_add
  (word_add
   (word_add
    (word_add
     (word_sub (word_add (word i) (word 1))
     (if i + 1 < m then word_add (word i) (word 1) else word m))
    (word_sub (word_add (word i) (word 1))
    (if i + 1 < m then word_add (word i) (word 1) else word m)))
   (word_add
    (word_sub (word_add (word i) (word 1))
    (if i + 1 < m then word_add (word i) (word 1) else word m))
   (word_sub (word_add (word i) (word 1))
   (if i + 1 < m then word_add (word i) (word 1) else word m))))
  (word_add
   (word_add
    (word_sub (word_add (word i) (word 1))
    (if i + 1 < m then word_add (word i) (word 1) else word m))
   (word_sub (word_add (word i) (word 1))
   (if i + 1 < m then word_add (word i) (word 1) else word m)))
  (word_add
   (word_sub (word_add (word i) (word 1))
   (if i + 1 < m then word_add (word i) (word 1) else word m))
  (word_sub (word_add (word i) (word 1))
  (if i + 1 < m then word_add (word i) (word 1) else word m)))))
 (word y))
 (word 18446744073709551608) =
 word_add (word y)
 (word (8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608))`
```

The relevant in-scope facts at the close are the decoded clamp values:
`val (word_add (word i) (word 1)) = i + 1`, the `MIN` value of the clamp, and
`val (word_sub init_ta init_b) = (i + 1) - MIN (i + 1) m`. The doubling tree is
`word_add`-nested `d` leaves where `d` is the clamped index word
(`word_sub init_ta init_b` for `y`, the `cmovb` clamp `init_c` for `x`); the
`lea` close assumed the clean `word_add (word y/x) (word …)` form instead.

**Post-fix residual (000), 1 subgoal — the inner-body accumulator (Piece B):**

```
===RESIDUAL===
1 subgoal (1 total)
…
`val sum_s4 +
 18446744073709551616 * val sum_s5 +
 340282366920938463463374607431768211456 * val sum_s6 +
 6277101735386680763835789423207666416102355444464034512896 *
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. c4 j) =
 18446744073709551616 * h0 +
 l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j))`
```

Variant 004's post-fix residual is the same single accumulator subgoal.

---

## 2. Root cause

The substituted prologue simulates the two-operand address build
`mov d,index; add d,d ×3; add d,base[; add d,disp]` as a **nested `word_add`
doubling tree** over the clamped index word. The `init_pointer_x` /
`init_pointer_y` close assumed the clean `lea` word form
`word_add (word base) (word (8 * …))`; it established the clamp value facts and
relied on `ASM_REWRITE_TAC[]` to rewrite the index into place. That rewrite
cannot fold an `add d,d` tree, so both pointer subgoals stayed open (XCII.517
§6 Piece A).

---

## 3. The fold (generic; decoded shape only)

`src/tools/emit.rs`, the substituted-address branch of
`inner_padown_close_wide_… / inner_padown_close_checked_with_code_bytes`
(inside `x86_init_close`). A new `init_pointer_fold` string replaces the two
`init_pointer_y` / `init_pointer_x` arms of the substituted branch only; the
`lea` branch keeps the original strings byte-for-byte. It:

1. establishes the same decoded clamp value facts the `lea` close used
   (`val init_ta = i+1`, `val init_b = MIN …`, `val (word_sub init_ta init_b) =
   (i+1) - MIN …`, `val init_c = (i+1) - n`, `MIN - (MIN - ((i+1)-n)) = (i+1)-n`),
   for the pointer actually in the goal;
2. normalises the clamp comparison (`i+1 < m` iff `val init_ta < m`, likewise
   `n`), so the rewrite does not depend on an earlier `val → i+1` substitution;
3. proves the index word equals `word (2^n * index)`: `d = word (index)` from the
   established value fact (`WORD_VAL` + `VAL_EQ` + `MOD_LT`);
4. folds the `add d,d` tree and the base/displacement additions with
   `REWRITE_TAC[GSYM WORD_ADD; WORD_ADD_ASSOC]`, then
   `AP_TERM_TAC THEN ARITH_TAC` decides the resulting index arithmetic
   (`2^n copies = 2^n * index`).

The number of doublings is read off the goal by the rewrite, and the final
`ARITH_TAC` reduces the folded sum to `2^n * index`, so no task, routine,
register or step count is named. The two pointer folds are tried as
`( y-fold ORELSE x-fold ORELSE ASM_REWRITE_TAC[] )` **inside** the `THEN` right
operand, so a `lea`-form pointer (only one operand rewritten) still closes via
the original `ASM_REWRITE_TAC[]` with the value facts in scope. The emitted `y`
fold (from `.bench/xcii518/answers/000.answer`) is, verbatim (the trailing `…`
stands for the analogous `x`-pointer subgoal, elided):

```
(( SUBGOAL_THEN `word_sub ((word_add (word i) (word 1)):int64) (if val ((word_add (word i) (word 1)):int64) < m then ((word_add (word i) (word 1)):int64) else (word m):int64) = word ((i + 1) - MIN (i + 1) m)` (fun th -> REWRITE_TAC[th]) THENL [ SUBGOAL_THEN `(i + 1) - MIN (i + 1) m < 2 EXP 64` ASSUME_TAC THENL [ MATCH_MP_TAC(ARITH_RULE `(((i + 1) - MIN (i + 1) m):num) <= i + 1 /\ i + 1 < 2 EXP 64 ==> ((i + 1) - MIN (i + 1) m) < 2 EXP 64`) THEN CONJ_TAC THENL [ ARITH_TAC; ASM_REWRITE_TAC[] ]; ALL_TAC ] THEN REWRITE_TAC[GSYM VAL_EQ] THEN ASM_SIMP_TAC[VAL_WORD; DIMINDEX_64; MOD_LT]; ALL_TAC ] THEN REWRITE_TAC[GSYM WORD_ADD; WORD_ADD_ASSOC] THEN AP_TERM_TAC THEN ARITH_TAC ) ORELSE ( SUBGOAL_THEN `<cmovb clamp> = word ((i + 1) - n)` … ) ORELSE ASM_REWRITE_TAC[])
```

The fold-unique token `= word ((i + 1) - MIN (i + 1) m)` occurs in the 38
address-build answers and in **neither** the standard nor the xor-only answers.

---

## 4. Digest comparison

Baseline: current-HEAD emitter rebuilt from `git checkout -- src/tools/emit.rs`
(`.bench/xcii518/sweep_base.json`; it reproduces the XCII.517 digests exactly,
e.g. 000 `3d31459e…`). New: the folded emitter
(`.bench/xcii518/sweep_new.json`). Both by `.bench/xcii503/sweep.py` over the
frozen XCII.464 inputs.

```
schedule_reordering: total=50 changed=0
instruction_substitution: changed=38
  changed indices: [0, 1, 2, 3, 4, 5, 9, 10, 11, 12, 14, 16, 17, 18, 19, 20,
                    22, 23, 24, 25, 26, 27, 28, 32, 33, 35, 37, 38, 39, 40,
                    41, 42, 44, 45, 46, 47, 48, 49]
```

* **The standard x86 `madd` is byte-identical:**
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`
  (169,177 B), emitted with `--object .bench/s2n-bignum/x86/generic/bignum_madd.o
  --query .bench/xcii339/x86madd/query.txt`.
* **All 50 schedule answers are byte-identical** (`changed=0`); the digest
  distribution is unchanged: `ac6c4c0e… ×27, 0d4fe663… ×10, ace4b303… ×4,
  4ca472f4… ×4, 13ceb902… ×2, eb10690b… ×2, 7139899c… ×1`.
* **The 12 xor-only substitution answers are byte-identical** (indices
  `6,7,8,13,15,21,29,30,31,34,36,43`) — they have no `lea_to_movadd` site and
  take the `lea` branch.
* **The changed answers are exactly the address-build family**: the 38 variants
  whose manifest metadata contains a `lea_to_movadd` site. The brief said "22
  address-build answers may change"; 22 is the subset whose bytes changed under
  the XCII.517 pointer-fact addition. My fold rewrites the substituted
  inner-initial close for **every** two-operand build, so all 38 change. The 16
  additionally-changed indices are `2, 10, 14, 16, 22, 23, 27, 32, 33, 37, 38,
  39, 41, 42, 45, 48`; all 16 carry a `lea_to_movadd` site and are in the
  address-build family, and none is xor-only.

Selected before/after digests:

| idx | before (HEAD) | after (fold) | bytes |
| --- | --- | --- | --- |
| 000 | `3d31459ebc05c89b8039e53133de61fd480f47c58c0b882acb676b03a1c653f2` | `ea3e2e63d19d7bb1eca007ff43d52335cadd24e1d0d083882af4b63c5d832bee` | 171332→171975 |
| 004 | `03ec58cd0e37615450f2324cc035fe6c4711cafecc19b0ba9d081a877df072e5` | `c0afb41ce762cf461ba164e167d87d7c9ad90800d5ae703995d7f2b2aee3b096` | 170276→170919 |
| 006 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | 169234 |

---

## 5. Kernel verdict table

Sampled sequentially, one process at a time, under `3G`, timeout 2400:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
    --answer .bench/xcii518/answers/NNN.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii518/sealed_NNN
```

| # | class | kernel rc | verdict | residual |
| --- | --- | --- | --- | --- |
| 000 | two-operand address build (both pointers) | 0 | `MissingVerdict` | **1 subgoal**: inner-body accumulator only (Piece B) |
| 004 | two-operand address build (`x` pointer) | 0 | `MissingVerdict` | **1 subgoal**: inner-body accumulator only (Piece B) |

Verbatim tails:

```
=== 000 ===
===RESIDUAL===
1 subgoal (1 total)
…
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1634388 rc=0 sampled_group_peak_rss_kb=557972 max_process_vmhwm_kb=557972
cap.sh: group=1633906 rc=5 sampled_group_peak_rss_kb=39508 max_process_vmhwm_kb=6604

=== 004 ===
===RESIDUAL===
1 subgoal (1 total)
…
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1642040 rc=0 sampled_group_peak_rss_kb=616872 max_process_vmhwm_kb=616872
cap.sh: group=1641558 rc=5 sampled_group_peak_rss_kb=39556 max_process_vmhwm_kb=6160
```

Neither run printed `===CLOSED===`, `===VERDICT===`, or `status=checked` (grep
count 0). **No checked verdict is claimed.** Piece A only shrinks the residual;
it does not close the variant.

---

## 6. Required commands (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 911 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=1649418 rc=0 sampled_group_peak_rss_kb=2973908 max_process_vmhwm_kb=3060188

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=1650970 rc=0 sampled_group_peak_rss_kb=4189204 max_process_vmhwm_kb=3498840

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.40s
cap.sh: group=1653890 rc=0 sampled_group_peak_rss_kb=2607784 max_process_vmhwm_kb=1031152
```

The library suite is 911 passed (no test added or weakened); the tools suite is
171 passed. No test was weakened.

```
$ git --no-optional-locks status --short
 M research/axis-a/evidence-keys.csv
 M src/tools/emit.rs
?? research/receipts/xcii518-initial-doubling.md
```

`research/axis-a/evidence-keys.csv` was already modified before this task and
was not touched. The only task change is `src/tools/emit.rs` (the substituted
inner-initial fold); this new receipt is untracked. Kernel work and the two
sweep JSONs live under the git-ignored `.bench/xcii518/`.

---

## 7. Boundary and the exact remaining piece

* **Piece A is done.** The inner-initial pointer subgoals close for 000 and 004;
  the residual is exactly the inner-body accumulator conservation (Piece B,
  XCII.517 §6 Piece B). The standard, all 50 schedule answers, and the 12
  xor-only answers are byte-identical; the 38 address-build answers change as
  permitted (§4).
* **The fold is generic.** It names no routine, register, task or step count;
  the doubling count is read from the goal by the rewrite and the final
  `ARITH_TAC` reduces `2^n` copies to `2^n * index`. It reuses `WORD_VAL` /
  `VAL_EQ` / `VALID`-style `VAL_*` and `MOD_LT` for the value equation and
  `WORD_ADD` / `WORD_ADD_ASSOC` for the fold; the `MIN` arithmetic is the same
  `MADD_VAL_CSEL_MIN` / `MADD_VAL_CMOVB_SUB` / `MIN_LE_LEFT` block the `lea`
  close already used. No routine-specific proof text is added.
* **Piece B remains** (not attempted here): the inner-body `body_accumulator`
  `EQUAL_FROM_CONGRUENT_REAL` template still leaves the accumulator subgoal; it
  must be generalised to consume the derived pointer facts (or replaced by the
  `MADD_PASS_CARRIES`/`NESTED_PASS_STEP` shape close). This receipt claims no
  progress on it.
* **No claim without a checked verdict.** Neither sample closed, so none is
  claimed. Coverage is unchanged; this is mutation-variant robustness work, not
  independent synthesis, and no frozen or evidence table was touched.
