# XCII.646 — five-round composition, split reduction, and tail multiply / borrow add-back for n25519

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `9fe1585b19d32cc3364b9a844792b7e1579e5897` (verified with
  `git rev-parse HEAD`; work left uncommitted).
- **Task:** T11.104.18 (P1) — wire `REDUCE_STEP_ARITH` into the n25519 route; strongest
  reachable kernel-checked arithmetic deliverable, honest naming of the remaining
  instruction-level lemma, no fake seal.
- **No commit, push, branch switch, tag or stash was made.**
- **Outcome in one line:** **Success on the arithmetic deliverable.** The extended
  `tools/n25519_reduce_check.ml` kernel-checks the general split-round lemma
  `REDUCE_SPLIT_ARITH`, the five-round Horner composition `FIVE_ROUND_ARITH` and its
  concrete curve25519-order instance `FIVE_ROUND_ARITH_25519`, the decoded shift-split
  lemmas `REDUCE0_SHIFT_SPLIT` / `REDUCE_SHIFT_SPLIT_LOW` /
  `REDUCE_SHIFT_SPLIT_TOPBIT`, the 128-bit-tail multiply `TAIL_MUL_ARITH`, the
  borrow-corrected add-back `BORROW_ADD_ARITH`, and the top-bit restore
  `TOP_RESTORE_ARITH` + `N0_BIT60`. Every printed theorem has mask `1,2,3` and no
  hypotheses (the hypotheses shown in each theorem statement are its quantified implications,
  not HOL hypotheses). `src/**` was **not** modified; no emitter answer exists and no sealed
  kernel adjudication was run.

## 1. Resource record

`git rev-parse HEAD` and branch state before any edit:

```
$ git rev-parse HEAD
9fe1585b19d32cc3364b9a844792b7e1579e5897
$ git --no-optional-locks status --short --branch
## staging...origin/staging [ahead 53]
```

`free -g` before the work (first command):

```
              total        used        free      shared  buff/cache   available
Mem:             125          27          50           0          49          97
Swap:            125          65          59
```

`free -g` immediately before the final official load check:

```
              total        used        free      shared  buff/cache   available
Mem:             125          27          49           0          49          97
Swap:            125          65          59
```

97 G available ≥ 3 × 12 G = 36 G, so no run was refused. Every HOL invocation ran
sequentially, one process at a time, through `tools/cap.sh` with a 12 G limit; no cap
fired. The final cap line is recorded verbatim in §4.

## 2. Files changed (only the permitted files)

- `tools/n25519_reduce_check.ml` — extended (+546 / −2): header residual note updated;
  existing eight theorems unchanged; added and stamped the lemmas below.
- `research/receipts/xcii646-n25519-five-round.md` — this receipt (new).
- `.bench/xcii646/**` — git-ignored scratch only (candidate/proof attempts and captured
  logs).

`src/**` was **not touched** (`src/tools/emit.rs` is unchanged). No generated dashboards or
CSVs, no `TODO.md`, `README.md`, `research/axis-a/**`, `research/sealed/**`, existing
receipts, or proof files under `.bench/s2n-bignum/**` / `.bench/ml_files/**` were modified.

## 3. Replay check (rerun, verbatim)

```
$ python3 tools/n25519_reduce_replay.py
OK: 200005 cases, fold(x*y+c) == (x*y+c) MOD n_25519
```

This is the same faithful word-level simulation of the object's `reduce0` once + `reduce`
four times; it remains evidence of which arithmetic function is intended, not part of the
trusted path.

## 4. Final load check (verbatim)

Command:

```
$ tools/cap.sh --timeout 900 12G -- sh -c 'cat tools/n25519_reduce_check.ml | .bench/hol-light-stamp3/hol.sh'
```

Full stdout (6701 lines, 309539 bytes) is in git-ignored
`.bench/xcii646/final.log`, sha256
`8e1dc359eb8665abd489e95c2bd0763dda30a80f27c64a797cf4684f3ef2be61`.
No `Exception:` or `Error:` line appears in that log. All 30 theorem mask lines are,
verbatim:

```
#   MOD_STEP axioms=1,2,3
#   MOD_ADD_SELF axioms=1,2,3
#   RING_HIGH axioms=1,2,3
#   RING_LOW axioms=1,2,3
#   ROUND_RING_ADD axioms=1,2,3
#   ROUND_RING_LOW axioms=1,2,3
#   REDUCE_STEP_ARITH axioms=1,2,3
#   REDUCE_STEP_ARITH_25519 axioms=1,2,3
#   MOD_STEP_L axioms=1,2,3
#   REDUCE_SPLIT_ARITH axioms=1,2,3
#   COND_SUB_MOD axioms=1,2,3
#   FIVE_ROUND_ARITH axioms=1,2,3
#   POW64_PRODUCTS axioms=1,2,3
#   FIVE_ROUND_ARITH_25519 axioms=1,2,3
#   TWO64_POS axioms=1,2,3
#   ADD_CARRY_COND axioms=1,2,3
#   TAIL_MUL_ARITH axioms=1,2,3
#   BORROW_ADD_ARITH axioms=1,2,3
#   TOP_RESTORE_ARITH axioms=1,2,3
#   N0_BIT60 axioms=1,2,3
#   POW2_POS axioms=1,2,3
#   POW2_SHIFT_FACTS axioms=1,2,3
#   POW2_60_192 axioms=1,2,3
#   POW2_16_252 axioms=1,2,3
#   POW2_60_16 axioms=1,2,3
#   POW2_64_252 axioms=1,2,3
#   N25519_TAIL_LIMBS axioms=1,2,3
#   REDUCE0_SHIFT_SPLIT axioms=1,2,3
#   REDUCE_SHIFT_SPLIT_LOW axioms=1,2,3
#   REDUCE_SHIFT_SPLIT_TOPBIT axioms=1,2,3
```

Final cap line, verbatim:

```
cap.sh: group=4027171 rc=0 sampled_group_peak_rss_kb=141540 max_process_vmhwm_kb=122692
```

Key new statements, verbatim from the same log:

```hol
val REDUCE_SPLIT_ARITH : thm =
  |- forall B d m q lo p n.
         1 < B /\
         0 < d /\
         n = B + d /\
         m = q * B + lo /\
         p = q * d /\
         p < n /\
         lo < p + n
         ==> (if lo < p then lo + n - p else lo - p) = m MOD n

val COND_SUB_MOD : thm =
  |- forall B d n q lo.
         1 < B /\ 0 < d /\ n = B + d /\ q * d < n /\ lo < q * d + n
         ==> COND_SUB d n q lo = (q * B + lo) MOD n

val FIVE_ROUND_ARITH : thm =
  |- forall B d n K M a1 a2 a3 a4 q0 lo0 q1 lo1 q2 lo2 q3 lo3 q4 lo4 r0 r1 r2 r3 r4.
         1 < B /\
         0 < d /\
         n = B + d /\
         q0 * B + lo0 = M /\
         q0 * d < n /\
         lo0 < q0 * d + n /\
         r0 = COND_SUB d n q0 lo0 /\
         q1 * B + lo1 = K * r0 + a1 /\
         q1 * d < n /\
         lo1 < q1 * d + n /\
         r1 = COND_SUB d n q1 lo1 /\
         q2 * B + lo2 = K * r1 + a2 /\
         q2 * d < n /\
         lo2 < q2 * d + n /\
         r2 = COND_SUB d n q2 lo2 /\
         q3 * B + lo3 = K * r2 + a3 /\
         q3 * d < n /\
         lo3 < q3 * d + n /\
         r3 = COND_SUB d n q3 lo3 /\
         q4 * B + lo4 = K * r3 + a4 /\
         q4 * d < n /\
         lo4 < q4 * d + n /\
         r4 = COND_SUB d n q4 lo4
         ==> r4 =
             (M * K * K * K * K + a1 * K * K * K + a2 * K * K + a3 * K + a4) MOD
             n

val FIVE_ROUND_ARITH_25519 : thm =
  |- forall M a1 a2 a3 a4 q0 lo0 q1 lo1 q2 lo2 q3 lo3 q4 lo4 r0 r1 r2 r3 r4.
         q0 * 2 EXP 252 + lo0 = M /\
         q0 * 27742317777372353535851937790883648493 <
         2 EXP 252 + 27742317777372353535851937790883648493 /\
         lo0 <
         q0 * 27742317777372353535851937790883648493 +
         2 EXP 252 +
         27742317777372353535851937790883648493 /\
         r0 =
         COND_SUB 27742317777372353535851937790883648493
         (2 EXP 252 + 27742317777372353535851937790883648493)
         q0 lo0 /\
         q1 * 2 EXP 252 + lo1 = 2 EXP 64 * r0 + a1 /\
         q1 * 27742317777372353535851937790883648493 <
         2 EXP 252 + 27742317777372353535851937790883648493 /\
         lo1 <
         q1 * 27742317777372353535851937790883648493 +
         2 EXP 252 +
         27742317777372353535851937790883648493 /\
         r1 =
         COND_SUB 27742317777372353535851937790883648493
         (2 EXP 252 + 27742317777372353535851937790883648493)
         q1 lo1 /\
         q2 * 2 EXP 252 + lo2 = 2 EXP 64 * r1 + a2 /\
         q2 * 27742317777372353535851937790883648493 <
         2 EXP 252 + 27742317777372353535851937790883648493 /\
         lo2 <
         q2 * 27742317777372353535851937790883648493 +
         2 EXP 252 +
         27742317777372353535851937790883648493 /\
         r2 =
         COND_SUB 27742317777372353535851937790883648493
         (2 EXP 252 + 27742317777372353535851937790883648493)
         q2 lo2 /\
         q3 * 2 EXP 252 + lo3 = 2 EXP 64 * r2 + a3 /\
         q3 * 27742317777372353535851937790883648493 <
         2 EXP 252 + 27742317777372353535851937790883648493 /\
         lo3 <
         q3 * 27742317777372353535851937790883648493 +
         2 EXP 252 +
         27742317777372353535851937790883648493 /\
         r3 =
         COND_SUB 27742317777372353535851937790883648493
         (2 EXP 252 + 27742317777372353535851937790883648493)
         q3 lo3 /\
         q4 * 2 EXP 252 + lo4 = 2 EXP 64 * r3 + a4 /\
         q4 * 27742317777372353535851937790883648493 <
         2 EXP 252 + 27742317777372353535851937790883648493 /\
         lo4 <
         q4 * 27742317777372353535851937790883648493 +
         2 EXP 252 +
         27742317777372353535851937790883648493 /\
         r4 =
         COND_SUB 27742317777372353535851937790883648493
         (2 EXP 252 + 27742317777372353535851937790883648493)
         q4 lo4
         ==> r4 =
             (M * 2 EXP 256 +
              a1 * 2 EXP 192 +
              a2 * 2 EXP 128 +
              a3 * 2 EXP 64 +
              a4) MOD
             (2 EXP 252 + 27742317777372353535851937790883648493)

val TAIL_MUL_ARITH : thm =
  |- forall q n0 n1 d p0 hi0 lo1 hi1 mid carry high.
         n0 < 2 EXP 64 /\
         n1 < 2 EXP 64 /\
         d = n0 + n1 * 2 EXP 64 /\
         q * n0 = p0 + hi0 * 2 EXP 64 /\
         p0 < 2 EXP 64 /\
         hi0 < 2 EXP 64 /\
         q * n1 = lo1 + hi1 * 2 EXP 64 /\
         lo1 < 2 EXP 64 /\
         hi1 < 2 EXP 64 /\
         mid = (hi0 + lo1) MOD 2 EXP 64 /\
         carry = (if mid < lo1 then 1 else 0) /\
         high = (hi1 + carry) MOD 2 EXP 64 /\
         hi1 + carry < 2 EXP 64
         ==> q * d = p0 + mid * 2 EXP 64 + high * 2 EXP 128

val BORROW_ADD_ARITH : thm =
  |- forall M B N lo p.
         0 < M /\ lo < B /\ B < N /\ N < M /\ p <= N
         ==> (if lo < p then ((lo + M - p) + N) MOD M else (lo - p) MOD M) =
             (if lo < p then lo + N - p else lo - p)

val TOP_RESTORE_ARITH : thm =
  |- forall b n0.
         (b = 0 \/ b = 1) /\ (n0 DIV 2 EXP 60) MOD 2 = 1
         ==> ((n0 * b) DIV 2 EXP 60) MOD 2 * 2 EXP 60 =
             (if b = 1 then 2 EXP 60 else 0)

val N0_BIT60 : thm = |- (6346243789798364141 DIV 2 EXP 60) MOD 2 = 1

val REDUCE0_SHIFT_SPLIT : thm =
  |- forall m0 m1 m2 m3 q lo.
         q = m3 DIV 2 EXP 60 /\
         lo =
         m3 MOD 2 EXP 60 * 2 EXP 192 + m2 * 2 EXP 128 + m1 * 2 EXP 64 + m0
         ==> q * 2 EXP 252 + lo =
             m0 + m1 * 2 EXP 64 + m2 * 2 EXP 128 + m3 * 2 EXP 192

val REDUCE_SHIFT_SPLIT_LOW : thm =
  |- forall m0 m1 m2 m3 m4 q lo.
         q = m4 * 16 + m3 DIV 2 EXP 60 /\
         lo =
         m3 MOD 2 EXP 60 * 2 EXP 192 + m2 * 2 EXP 128 + m1 * 2 EXP 64 + m0
         ==> q * 2 EXP 252 + lo =
             m0 +
             m1 * 2 EXP 64 +
             m2 * 2 EXP 128 +
             m3 * 2 EXP 192 +
             m4 * 2 EXP 256

val REDUCE_SHIFT_SPLIT_TOPBIT : thm =
  |- forall m0 m1 m2 m3 m4 q lo.
         m4 = 2 EXP 60 /\
         q + 1 = 2 EXP 64 /\
         lo =
         2 EXP 252 + m3 * 2 EXP 192 + m2 * 2 EXP 128 + m1 * 2 EXP 64 + m0
         ==> q * 2 EXP 252 + lo =
             m0 +
             m1 * 2 EXP 64 +
             m2 * 2 EXP 128 +
             m3 * 2 EXP 192 +
             m4 * 2 EXP 256
```

Supporting concrete facts also printed and stamped: `ADD_CARRY_COND`,
`N25519_TAIL_LIMBS` (`d = 6346243789798364141 + 1503914060200516822 * 2^64`, both
limbs `< 2^64`), `POW64_PRODUCTS`, `POW2_POS`, `POW2_SHIFT_FACTS` and its four conjuncts,
and `TWO64_POS`. `COND_SUB` is a definitional constant (no axiom added; its theorem is
`COND_SUB d n q lo = if lo < q*d then lo + n - q*d else lo - q*d`).

## 5. What the new arithmetic says, and the exact remaining residual

The five-round theorem is stated directly on the decoded Horner shape of the fold:

- `M` is the high four-limb input reduced by `reduce0`; its split is
  `q0 * 2^252 + lo0 = M`, split by `REDUCE0_SHIFT_SPLIT` and reduced by `COND_SUB`.
- For `i = 1..4`, `q_i * 2^252 + lo_i = 2^64 * r_{i-1} + a_i`, with
  `(a1,a2,a3,a4) = (r11,r10,r9,r8)` and the base `2^64` Horner recurrence.
- `FIVE_ROUND_ARITH_25519` concludes
  `r4 = (M*2^256 + a1*2^192 + a2*2^128 + a3*2^64 + a4) MOD n_25519`,
  i.e. the eight-limb value `(x*y + c)` mod `n_25519`, given the per-round split and
  bound hypotheses `q_i*d < n` and `lo_i < q_i*d + n` (where
  `d = 27742317777372353535851937790883648493`).

The two `reduce` split branches are exactly the two decoded top-bit cases:
`m4 < 2^60` gives `q = 16*m4 + (m3 DIV 2^60)` and canonical `lo`
(`REDUCE_SHIFT_SPLIT_LOW`); `m4 = 2^60` with `m3 < 2^60` gives the wrapped
`q + 1 = 2^64` and `lo = 2^252 + m3*2^192 + ...`
(`REDUCE_SHIFT_SPLIT_TOPBIT`). The `reduce0` branch is `REDUCE0_SHIFT_SPLIT`.
`TAIL_MUL_ARITH` covers the 128-bit tail multiply in 64-bit limbs
(`q*n0` / `q*n1`, `mid = (hi0+lo1) MOD 2^64`, carry test `mid < lo1`, high limb);
`BORROW_ADD_ARITH` covers the 256-bit borrow-selected subtraction followed by `+n` on
borrow modulo `2^256`; `N0_BIT60` + `TOP_RESTORE_ARITH` cover the top-limb `2^60`
restore from the bit-60 test of `N0 & mask`.

### Exact remaining instruction-level lemma (named, not faked)

The remaining gap is **only the x86 word-level simulation**, not new arithmetic. It must
plug into the emitter's `Conclusion::NatMulAddMod` refusal in
`src/tools/emit.rs`, function `build_x86_with_spec` (the block around lines 37432–37465
that currently emits the `REFUSED ... needs a per-round conditional modular-reduction
lemma` message). The required word-level lemma statement is:

1. **`SHLD_SHRD_DECODE` (word-level shift quotient/remainder):** for 64-bit limbs
   `m0..m4 < 2^64` with `m4 < 2^61` and the fold invariant
   `m4 < 2^60 \/ (m4 = 2^60 /\ m3 < 2^60)`, let
   ```
   q = ((((m4 * 16) MOD 2^64) + (m3 DIV 2^60)) +
        (2^64 - (m4 DIV 2^60))) MOD 2^64
   lo = ((m3 MOD 2^60) + (m4 DIV 2^60) * 2^60) * 2^192
        + m2 * 2^128 + m1 * 2^64 + m0
   ```
   (the arithmetic reading of `shld rbx,m3,4; shr m4,60; sub; shl m3,4; shrd m3,m4,4`
   with 64-bit wrap). Prove that this yields the hypotheses of
   `REDUCE_SHIFT_SPLIT_LOW` when `m4 < 2^60`, and of
   `REDUCE_SHIFT_SPLIT_TOPBIT` when `m4 = 2^60 /\ m3 < 2^60`.

2. **`SUB_SBB_BORROW_CHAIN` (64-bit word borrow chain):** for four 64-bit limbs
   `(l0,l1,l2,l3)` and `(p0,p1,p2,0)`, define `b0 = 0`,
   `b_{k+1} = bitval(l_k < p_k + b_k)` and word results
   `s_k = (l_k - p_k - b_k) MOD 2^64` for `k=0..2`, `s3 = (l3 - b3) MOD 2^64`.
   Prove that the assembled 256-bit value `s` equals `(lo - p) MOD 2^256` and
   `b4 = bitval(lo < p)`, feeding `BORROW_ADD_ARITH` (and its masked `+n` add/adc
   limb chain, with `mask = 2^64-1` iff `b4 = 1`), including `and %rbx,%rax` giving
   `b4 * 2^60` via `TOP_RESTORE_ARITH` and `N0_BIT60`.

3. **`MADD_LIMB_LOOP` (product+addend and store):** the 4x4 schoolbook product loop
   plus addend in `r8..r11` produces the eight limbs `r8..r15` whose value is
   `x*y + c`; the reduction then applies `reduce0(r15,r14,r13,r12)` followed by
   `reduce(r15..r11)`, `reduce(r14..r10)`, `reduce(r13..r9)`, `reduce(r12..r8)`
   and stores `r11:r10:r9:r8`. Prove this matches the `M`, `a1..a4` and `r0..r4`
   slots of `FIVE_ROUND_ARITH_25519`.

When those three word-level lemmas are available, the emitter can emit an answer for
`x86.bignum_madd_n25519` / `_alt` by chaining the existing product-plus-addend block to
`FIVE_ROUND_ARITH_25519` (with the split lemmas above and the bound hypotheses
`q_i*d < n_25519`, `lo_i < q_i*d + n_25519`) and each conditional round to the
`REDUCE_SPLIT_ARITH` value lemma. **This receipt does not claim that route is wired**:
`src/**` was untouched, no emitter answer was generated, and no sealed
`CheckedVerdict` was produced or attempted.

## 6. Working tree listing

```
$ git --no-optional-locks status --short
 M tools/n25519_reduce_check.ml
?? research/receipts/xcii646-n25519-five-round.md
```

(No commit, push, branch switch or tag was made; `.bench/xcii646/` is git-ignored.)
File hashes:

```
658f61e9b7fa75bd4ce9461cfb6ced60bbe2532532dc121553f61f0cfef32026  tools/n25519_reduce_check.ml
8e1dc359eb8665abd489e95c2bd0763dda30a80f27c64a797cf4684f3ef2be61  .bench/xcii646/final.log
```

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
