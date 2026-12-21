# XCII.618 — `REDUCE_STEP_ARITH` kernel-checked in HOL Light

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `8ba0cb7` (starting HEAD at dispatch; work left uncommitted).
- **Task:** T11.104.10 — prove the n25519 conditional-round value lemma `REDUCE_STEP_ARITH`
  in core HOL Light, plus the `2 EXP 252` width-specialised corollary.
- **No commit, push, branch switch or tag was made.**
- **Outcome in one line:** **Success.** `REDUCE_STEP_ARITH` (generic in `B,d,n,m,q,lo,p`)
  and `REDUCE_STEP_ARITH_25519` kernel-check in `tools/n25519_reduce_check.ml` with no
  hypotheses and axiom mask `1,2,3`; the whole file's load check prints every lemma with
  mask `1,2,3`.

## 1. Resource record

`free -g` before the run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          24          65           0          36         101
Swap:            125          23         102
```

101 G available ≥ 3 × 3 G = 9 G, so the run was not refused. Every HOL invocation ran
sequentially, one process at a time, through `tools/cap.sh --timeout 900 3G -- ...`.
No cap fired; the final cap line is recorded verbatim in §4.

## 2. Files changed (only the permitted files)

- `tools/n25519_reduce_check.ml` — +152 / −8. Header residual note updated; added and
  stamped `ROUND_RING_ADD`, `ROUND_RING_LOW`, `REDUCE_STEP_ARITH`, and
  `REDUCE_STEP_ARITH_25519`. Existing `MOD_STEP`, `MOD_ADD_SELF`, `RING_HIGH`, `RING_LOW`
  unchanged.
- `research/receipts/xcii618-n25519-reduce-step.md` — this receipt (new).
- `.bench/xcii618/**` — git-ignored scratch only (proof attempts and captured output).

No other tracked file was modified.

## 3. Exact statements proved

```ocaml
let ROUND_RING_ADD = prove
 (`!q k B d n lo p r m:num.
     q = k + 1 /\ n = B + d /\ p = q * d /\
     m = q * B + lo /\ r + p = lo + n
     ==> m = k * n + r`, ...);;

let ROUND_RING_LOW = prove
 (`!q B d n lo p r m:num.
     n = B + d /\ p = q * d /\ m = q * B + lo /\ r + p = lo
     ==> m = q * n + r`, ...);;

let REDUCE_STEP_ARITH = prove
 (`!B d m q lo p n:num.
     1 < B /\ 0 < d /\ n = B + d /\
     q = m DIV B /\ lo = m MOD B /\ p = q * d /\ p < n
     ==> (if lo < p then lo + n - p else lo - p) = m MOD n`, ...);;

let REDUCE_STEP_ARITH_25519 = prove
 (`!m q lo p:num.
     q = m DIV (2 EXP 252) /\
     lo = m MOD (2 EXP 252) /\
     p = q * 27742317777372353535851937790883648493 /\
     p < 2 EXP 252 + 27742317777372353535851937790883648493
     ==> (if lo < p
          then lo + (2 EXP 252 + 27742317777372353535851937790883648493) - p
          else lo - p)
         = m MOD (2 EXP 252 + 27742317777372353535851937790883648493)`, ...);;
```

The generic statement is at least as general as requested (`1 < B`, `0 < d`, symbolic
`n = B + d`); the `m < 2^64*n` corpus bound is **not** needed and is not assumed. The
two helper lemmas split out the ring steps without subtraction in the quotient (the
borrow branch uses `q = k + 1`) so `NUM_RING` checks them; `SUB_ADD`, `MOD_UNIQ`,
`DIVISION`, `MOD_LT`/`MOD_EQ`/`MOD_UNIQ`, and symbolic `ARITH_RULE` close the proof.
HOL Light parses `lo + n - p` as `lo + (n - p)` because `-` binds tighter than `+`;
the proof matches the statement's actual parse.

## 4. Final load check (verbatim)

Command:

```
$ tools/cap.sh --timeout 900 3G -- sh -c 'cat tools/n25519_reduce_check.ml | .bench/hol-light-stamp3/hol.sh'
```

The command's stdout begins with the usual HOL Light loader banner; the theorem/stamp
portion and cap line are, verbatim:

```
val MOD_STEP : thm =
  |- forall n x y B. (x MOD n * B + y) MOD n = (x * B + y) MOD n
#   MOD_STEP axioms=1,2,3
val it : unit = ()
#           val MOD_ADD_SELF : thm = |- forall m n. (m + n) MOD n = m MOD n
#   MOD_ADD_SELF axioms=1,2,3
val it : unit = ()
#                   1 basis elements and 0 critical pairs
Translating certificate to HOL inferences
val RING_HIGH : thm =
  |- forall q B d lo p k n.
         p = q * d /\ lo = p + k /\ n = B + d ==> q * B + lo = q * n + k
#   RING_HIGH axioms=1,2,3
val it : unit = ()
#                     1 basis elements and 0 critical pairs
Translating certificate to HOL inferences
val RING_LOW : thm =
  |- forall q B d lo p r n.
         p = q * d /\ n = B + d /\ r + p = lo + n
         ==> q * B + lo + n = q * n + r
#   RING_LOW axioms=1,2,3
val it : unit = ()
#                               6 basis elements and 3 critical pairs
7 basis elements and 0 critical pairs
Translating certificate to HOL inferences
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
val ROUND_RING_ADD : thm =
  |- forall q k B d n lo p r m.
         q = k + 1 /\
         n = B + d /\
         p = q * d /\
         m = q * B + lo /\
         r + p = lo + n
         ==> m = k * n + r
#   ROUND_RING_ADD axioms=1,2,3
val it : unit = ()
#                   1 basis elements and 0 critical pairs
Translating certificate to HOL inferences
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
val ROUND_RING_LOW : thm =
  |- forall q B d n lo p r m.
         n = B + d /\ p = q * d /\ m = q * B + lo /\ r + p = lo
         ==> m = q * n + r
#   ROUND_RING_LOW axioms=1,2,3
val it : unit = ()
#                                                                                                                                                         1 basis elements and 0 critical pairs
Translating certificate to HOL inferences
0..0..solved at 2
0..0..2..solved at 5
0..0..2..6..14..70..279..1939..solved at 1953
0..0..solved at 2
0..0..solved at 2
0..0..1..8..26..49..solved at 224
0..0..2..solved at 5
0..0..2..solved at 5
0..0..1..2..5..9..solved at 21
0..0..solved at 2
0..0..solved at 2
0..0..3..solved at 6
0..0..2..4..8..solved at 23
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
val REDUCE_STEP_ARITH : thm =
  |- forall B d m q lo p n.
         1 < B /\
         0 < d /\
         n = B + d /\
         q = m DIV B /\
         lo = m MOD B /\
         p = q * d /\
         p < n
         ==> (if lo < p then lo + n - p else lo - p) = m MOD n
#   REDUCE_STEP_ARITH axioms=1,2,3
val it : unit = ()
#                                                             0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
0..0..solved at 2
val REDUCE_STEP_ARITH_25519 : thm =
  |- forall m q lo p.
         q = m DIV 2 EXP 252 /\
         lo = m MOD 2 EXP 252 /\
         p = q * 27742317777372353535851937790883648493 /\
         p < 2 EXP 252 + 27742317777372353535851937790883648493
         ==> (if lo < p
              then lo +
                   (2 EXP 252 + 27742317777372353535851937790883648493) - p
              else lo - p) =
             m MOD (2 EXP 252 + 27742317777372353535851937790883648493)
#   REDUCE_STEP_ARITH_25519 axioms=1,2,3
val it : unit = ()
#
cap.sh: group=1311289 rc=0 sampled_group_peak_rss_kb=131668 max_process_vmhwm_kb=113400
```

All eight theorems print `axioms=1,2,3`; `rc=0`.

## 5. Working tree listing

```
$ git --no-optional-locks status --short
 M tools/n25519_reduce_check.ml
?? research/receipts/xcii618-n25519-reduce-step.md
```

(No commit, push, branch switch or tag was made; `.bench/xcii618/` is git-ignored.)

## 6. Outcome / what remains

`REDUCE_STEP_ARITH` (generic in `B,d` with `n = B + d`, `p < n`) and the concrete
`REDUCE_STEP_ARITH_25519` at `B = 2^252` are now kernel-checked with no hypotheses and
axiom mask `1,2,3`. The two ring-step helpers `ROUND_RING_ADD` and `ROUND_RING_LOW` are
also kernel-checked. What remains outside this file (unchanged by this task) is the
five-round Horner composition using `MOD_STEP` and the instruction-level x86 simulation
of the reduction region; no emitter/source change was in scope for T11.104.10.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
