# XCII.264 — the standalone accumulator identity at arbitrary radix and arbitrary limb count

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `e20e7e1` (checked out; no commit, no branch, no push — the
  orchestrator commits).
- **Status:** kernel-checked on the existing stamped image (`.bench/hol-light-stamp3`); no
  rebuild, no re-freeze, no emitter change.
- **Result in one line:** `DIGIT_SPLIT`, `ACC_FOLD_RADIX` and `ACC_FOLD_N` all close with
  `hyps=0` and axiom stamp `[1; 2; 3]`; the check prints
  `===ACCUM_CLOSURE_GENERAL_OK===`. Both the arbitrary-radix and the arbitrary-limb
  statements landed (part 2 is **not** an open attempt).

## 1. The script

`tools/accum_closure_general_check.ml` (new; the existing
`tools/accum_closure_check.ml` is untouched). It is self-contained: it loads only the
standard `Library/words.ml` (for `bitval`/`BITVAL_CLAUSES`/`BITVAL_BOUND`) and nothing from
the project tree (not `tools/bridge.ml`, not `csat_lib.ml`, not the s2n-bignum base). The
natural-number ring normaliser `NUM_RING` is part of the HOL Light core image.

It proves:

### D0 — `DIGIT_SPLIT` (width-independent single-digit reassembly)

```
|- !B x y.
     0 < B /\ x + y < 2 * B
     ==> (x + y) MOD B + B * bitval (B <= x + y) = x + y
```

### D1 — `ACC_FOLD_RADIX` (arbitrary radix, two limbs)

```
|- !B h0 l0 Z b2 b3 s2 s3.
     0 < B /\
     h0 < B /\
     l0 < B /\
     Z < B /\
     b2 = bitval (B <= l0 + Z) /\
     b3 = bitval (B <= h0 + b2) /\
     s2 = (l0 + Z) MOD B /\
     s3 = (h0 + b2) MOD B
     ==> s2 + B * s3 + B EXP 2 * b3 = B * h0 + l0 + Z
```

This is the 64-bit `MADD_ACC_FOLD_STATEFREE` with `2 EXP 64` replaced by a parametric radix
`B`. Each digit is reassembled with `DIGIT_SPLIT`, and the two-limb identity is closed by the
ring normaliser (`ACC_FOLD_RADIX_ALG`, proved by `NUM_RING`).

### D2 — `ACC_FOLD_N` (arbitrary number of limbs)

```
|- !B n h s c cin.
     0 < B /\
     cin < B /\
     (forall k. k < n ==> h k < B) /\
     c 0 = cin /\
     (forall k. k < n ==> c (k + 1) = bitval (B <= h k + c k)) /\
     (forall k. k < n ==> s k = (h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n =
         nsum {k | k < n} (\k. B EXP k * h k) + cin
```

Proved by induction on `n` (the auxiliary `ACC_FOLD_N_AUX` fixes `B, h, s, c, cin` and
inducts on the limb count). The induction step uses the digit identity at the new index
(`s n + B * c (SUC n) = h n + c n`, from `DIGIT_SPLIT`), applies the prefix identity to
`k < n`, and folds one limb with `ACC_FOLD_STEP_ALG` (also `NUM_RING`). The carry entering the
new digit is below `2B`: at the first limb it is `cin < B`; at every later limb it is a
`bitval`, hence at most `1`, so `h n + c n < 2B`.

## 2. Verbatim kernel output

`free -g` recorded immediately before the run (AGENTS §7a):

```
total        used        free      shared  buff/cache   available
Mem:             125          42          64           0          17          82
Swap:            125          58          67
```

Command (one capped process, `--timeout 1800`):

```
tools/cap.sh --timeout 1800 6G -- bash -c 'cat tools/accum_closure_general_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
```

(`LINE_EDITOR=env` is required because `ledit` is absent on this host.)

The final successful run, stdout tail verbatim (the leading `#` are the OCaml toplevel
prompts; the preceding printed `val …` blocks are the theorem values but are elided here —
the three report lines and the marker are the decisive output):

```
DIGIT_SPLIT hyps=0 stamp=[1; 2; 3]
ACC_FOLD_RADIX hyps=0 stamp=[1; 2; 3]
ACC_FOLD_N hyps=0 stamp=[1; 2; 3]
val it : unit = ()
#   val it : unit = ()
#   val standard_mask : thm -> bool = <fun>
#           ===ACCUM_CLOSURE_GENERAL_OK===
val it : unit = ()
#
cap.sh: group=1678894 rc=0 sampled_group_peak_rss_kb=244900 max_process_vmhwm_kb=233008
```

Exit status `0`; `check_axioms ()` printed nothing (success). Every reported theorem carries
no hypotheses and exactly the three permitted axioms (`1 = ETA_AX`, `2 = SELECT_AX`,
`3 = INFINITY_AX`).

| theorem | hyps | axiom stamp |
|---|---:|---|
| `DIGIT_SPLIT` | 0 | `[1; 2; 3]` |
| `ACC_FOLD_RADIX` | 0 | `[1; 2; 3]` |
| `ACC_FOLD_N` | 0 | `[1; 2; 3]` |

`===ACCUM_CLOSURE_GENERAL_OK===`

### 2a. Development iterations (reported, not hidden)

The kernel check did not pass on the first attempt. The failures were real and are recorded
here:

1. **`seqapply: Length mismatch`** while defining `ACC_FOLD_RADIX`. The two `DIGIT_SPLIT`
   subproofs left the `0 < B /\ … < 2 * B` side condition open (`ASM_REWRITE_TAC` cannot
   discharge a conjunction of non-equational assumptions), so leftover subgoals desynchronised
   an enclosing `THENL`. Fixed by discharging the side condition with
   `CONJ_TAC THENL [FIRST_ASSUM ACCEPT_TAC; FIRST_ASSUM ACCEPT_TAC]`.
2. **`tryfind`** in `ACC_FOLD_RADIX`. `ASM_REWRITE_TAC` in the second-digit proof unfolded
   `b2` inside `h0 + b2`, so `DIGIT_SPLIT` was applied to `h0 + bitval (…)` instead of
   `h0 + b2`, and the bound hypothesis (stated over `b2`) did not match. Fixed by rewriting
   only the `s3` and `b3` hypotheses (targeted `REWRITE_TAC[ASSUME …]`) so the digit sum
   keeps `b2` as a variable.
3. **`typechecking error … k cannot have type num and num->num simultaneously`** /
   **`ACCEPT_TAC`** in `ACC_FOLD_N_AUX`. Several HOL quotations left the type of the induction
   variable `n` as a type variable (e.g. `h n < B` constrains only the *result* type of `h`),
   so the quoted subgoal did not match the (numeric) goal. Fixed by annotating
   `n`/`m` as `num` in those quotations.

The run in §2 is the run after these fixes. Only the final successful run is claimed as the
kernel evidence.

## 3. Scope

- **Arbitrary radix:** proven (`ACC_FOLD_RADIX`, parametric `B`).
- **Arbitrary limb count:** proven (`ACC_FOLD_N`, induction on `n`). Part 2 is **not** an
  open attempt; there is no residual goal.
- `src/tools/emit.rs`, `tools/bridge.ml`, the prelude, sealed artifacts and `.bench/` contents
  were **not** modified. The existing `tools/accum_closure_check.ml` was **not** modified.
- **No new target is claimed.** No sealed artifact, coverage row or freeze was changed.
- No existing test was weakened or deleted.

## 4. Acceptance commands

Run after §2 (same session):

```
tools/cap.sh 12G -- cargo test --offline --test xcii264_accum_general
# running 2 tests ... test result: ok. 2 passed; 0 failed; 0 ignored

tools/cap.sh 12G -- cargo test --offline
# rc=0; 0 lines containing FAILED; 176 `test result: ok` blocks

tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
# Finished `dev` profile ... rc=0

git --no-optional-locks status --short
# ?? research/receipts/xcii264-accum-general.md
# ?? tests/xcii264_accum_general.rs
# ?? tools/accum_closure_general_check.ml
git --no-pager diff --stat
# (empty: all three files are new; no existing file modified)
```

Only the three new files are added. `src/tools/emit.rs`, `tools/bridge.ml`, the prelude,
sealed artifacts and `.bench/` contents are byte-identical to `HEAD`. No commit and no push
were made.
