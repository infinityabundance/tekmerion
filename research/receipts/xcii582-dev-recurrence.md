# XCII.582 — the Montgomery quotient-witness identity as a certified recurrence (dev corpus, n = 4..9)

Task: settle the Montgomery quotient-witness identity on the **private development
corpus** `research/dev-corpus/mont/` at n = 4, 5, 6, 7, 8, 9, remove the
scratch-root workaround, and certify a general round recurrence. Repository
`/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting HEAD `b7d37e8`, tree
clean at start. **No commit, push, branch switch or tag was made. No subagent was
spawned. No human proof was read; no benchmark target was used for development.**

Writes: `src/tools/emit.rs`, `src/tools/guard.rs`,
`tests/xcii582_dev_object_root.rs`, this receipt, and `.bench/xcii582/**`
(git-ignored scratch). `research/dev-corpus/**`, `research/axis-a/**`,
`research/sealed/**`, `coverage.csv`, `TODO.md`, `.bench/s2n-bignum/**` and
`.bench/ml_files/**` were not written.

## 0. Resource record

Before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33          82           0          10          91
$ df -h /mnt/1tb_kingston | tail -1      # 42G avail (unchanged gate)
```

Every capture was one HOL process (`sealed_capture.sh` runs a single kernel),
`-j1`, under `tools/cap.sh`. The six **final** captures all ran with `--cap 3G
--timeout 900`; the measured peak resident set per width was 173–202 MB, far
under the cap. The wrapper line for each is in §4.

There was one measured 6G episode before the final fix: n = 9 with the
*unfiltered* DECARRY conjunction reached
`sampled_group_peak_rss_kb=2875344` and aborted under 3G
(`Fatal error: allocation failure during minor GC`, rc = 134); at 6G it peaked
`3311996` KB and still exceeded 1200 s. The cause was not memory demand but a
quadratic blow-up of `REAL_ARITH` over the `word`-valued (non-linear) accumulator
facts. Filtering the conjunction to its real linear equations (§1.4) removed the
blow-up: n = 9 then closed in **34 s** at **206 MB** under 3G. The final runs
therefore need no 6G allowance.

## 1. Mechanism

### 1.1 The telescope

Let `B = 2^64`, `n` the limb count, `C` the decoded special-prime constant
(`p = B^n − C`), and `m = C^(−1) (mod B)` the decoded multiplier. Each decoded
round carries the exact integer product

```
B * h_i + d_i = u_i * C          (pin: the `umulh` low word equals the reduced limb d_i)
```

and each subtract carries the borrow chain (`subs`/`sbcs`/`sbc`):

```
d_{i+1} = x_{i+1} − h_i − carry_i + B*carry_{i+1}
r_0     = u_0 − h_{n−1} − carry_{n−1} + B*carry_n
r_j     = u_j − carry_{n+j−1} + B*carry_{n+j}
```

with `carry_k = bitval(carry_s{k})`. Substituting the borrow chain into
`t = Σ B^j r_j` and `a = Σ B^i x_i` and using `l_i = d_i` telescopes every
interior borrow and every product, leaving exactly

```
B^n * t = a + p * q + B^(2n) * bitval(carry_last),
q = bignum_of_wordlist[u_0; …; u_{n−1}],  t = bignum_of_wordlist[r_0; …; r_{n−1}].
```

This was verified symbolically (exact `sympy`, `T = 2^64`, n = 4..7) before any
HOL work: `D − B^(2n)*carry_last` is in the span of the pinned product/borrow
equations, while `D` alone is not (matching XCII.560 §9.4's rank 16 vs 17).

### 1.2 Killing the terminal borrow

`t` is a stored `n`-limb value, so `t < B^n`. If `carry_last = 1` the telescope
gives `B^n * t = a + p*q + B^(2n) ≥ B^(2n)`, hence `t ≥ B^n` — a contradiction.
Since `bitval` is 0/1, `bitval(carry_last) = 0`. This is the mechanism the brief
asked for: the terminal borrow is derived as a concrete `0` from the result-word
bound, and the free `bitval carry_*` is eliminated.

### 1.3 The emitted close (keyed on the decoded fold, never the modulus name)

`decode_mont_multiplier_fold` now also records `terminal_carry = carry_s{k}` for
the **last** decoded `sub/subs/sbc/sbcs` step (the zero-subtract chain's final
`sbc`), through the same performed-slice scan that already recovered the
quotient limbs, result limbs and pins. No task id, object path or modulus string
is read.

The close then, after the existing low-word pins, emits (n = 4 excerpt; the
`…` are the four decoded limb lists):

```
SUBGOAL_THEN `2 EXP 256 * (val(sum_s20:int64) + 2 EXP 64 * val(sum_s21:int64) +
  2 EXP 128 * val(sum_s22:int64) + 2 EXP 192 * val(sum_s23:int64)) =
  (a + p_dev_n4 * bignum_of_wordlist[mullo_s9;mullo_s12;mullo_s15;mullo_s18]) +
  2 EXP 512 * bitval (carry_s23:bool)` ASSUME_TAC THENL
 [REWRITE_TAC[GSYM REAL_OF_NUM_EQ] THEN
  EXPAND_TAC "a" THEN
  REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES; p_dev_n4] THEN
  ACCUMULATOR_POP_ASSUM_LIST(fun ths ->
    let rs = List.filter (fun th -> is_eq (concl th) &&
      (type_of (lhand (concl th)) = `:real`)) ths in
    MP_TAC (end_itlist CONJ rs)) THEN
  REAL_ARITH_TAC;
  SUBGOAL_THEN `bitval (carry_s23:bool) = 0` ASSUME_TAC THENL
   [(* t < 2^256: the flat stored sum is the same wordlist value, bounded by the
      prelude's BIGNUM_FROM_WORDLIST_BOUND_GEN — no variable arithmetic *)
    SUBGOAL_THEN `val(sum_s20:int64) + … < 2 EXP 256` ASSUME_TAC THENL
     [SUBGOAL_THEN `val(sum_s20:int64) + … = bignum_of_wordlist[sum_s20;sum_s21;sum_s22;sum_s23]`
        SUBST1_TAC THENL [REWRITE_TAC[bignum_of_wordlist] THEN ARITH_TAC; ALL_TAC] THEN
      MATCH_MP_TAC BIGNUM_FROM_WORDLIST_BOUND_GEN THEN REWRITE_TAC[LENGTH] THEN ARITH_TAC;
      ALL_TAC] THEN
    MATCH_MP_TAC(ISPECL [`<stored t>`;`a:num`;`bignum_of_wordlist[…]:num`;`p_dev_n4:num`;`carry_s23:bool`]
      (prove(`! (t:num) (aa:num) (qq:num) (pp:num) (b:bool).
         t < 2 EXP 256 /\ 2 EXP 256 * t = (aa + pp * qq) + 2 EXP 512 * bitval b
         ==> bitval b = 0`,
       REPEAT GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
       REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES] THEN REPEAT STRIP_TAC THEN
       SUBGOAL_THEN `2 EXP 512 <= 2 EXP 256 * t` MP_TAC THENL
        [ASM_REWRITE_TAC[] THEN ARITH_TAC; ALL_TAC] THEN
       REWRITE_TAC[ARITH_RULE `2 EXP 512 <= 2 EXP 256 * t <=> 2 EXP 256 <= t`] THEN
       ASM_ARITH_TAC))) THEN
    CONJ_TAC THENL [FIRST_X_ASSUM ACCEPT_TAC; FIRST_X_ASSUM ACCEPT_TAC];
    MATCH_MP_TAC(ISPECL [`2 EXP 256 * (…)`;`a + p_dev_n4 * bignum_of_wordlist[…]`;`carry_s23:bool`]
      (prove(`! (A:num) (B:num) (b:bool).
         A = B + 2 EXP 512 * bitval b /\ bitval b = 0 ==> A = B`,
       REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES]))) THEN
    CONJ_TAC THENL [FIRST_X_ASSUM ACCEPT_TAC; FIRST_X_ASSUM ACCEPT_TAC]]]]) g) ORELSE ALL_TAC)]
```

The whole block stays inside `(… ) ORELSE ALL_TAC`, so a future target that does
not discharge still leaves the named identity as the residual rather than
reverting the postcondition.

Selection is by output mode: the certified recurrence is emitted for
`--mode answer` (the judged path the corpus kernel captures consume), while
`--mode partial` keeps the legacy close so the recorded ARM `demont` partial
goldens stay byte-for-byte identical. The *mechanism* is still keyed only on the
decoded fold structure; the mode is the audit boundary between the judged answer
and the historical partial candidates, not a modulus discriminator.

### 1.4 Why the conjunction is filtered

`ACCUMULATOR_POP_ASSUM_LIST` exposes both the real linear equations (the product
and borrow facts) and the `word`-valued facts (`word (K * val t) = l`, …). The
latter are not real-linear and made `REAL_ARITH`'s elimination blow up (memory and
time) at n = 9. Filtering to `is_eq` hypotheses whose left side has type `:real`
keeps exactly the 3n−1 linear equations (16 at n = 4; 26 at n = 9) — the same
system the rank analysis used — and the QE becomes fast and small.

### 1.5 Why this is linear and QE-certifiable

Unfolding the modulus to its numeral, distributing `&` over the num expression,
and presenting the accumulator conjunction as an implication makes the goal a
*closed* linear real formula with numeral coefficients (`&2 pow 64`, …). HOL's
`REAL_ARITH` decides it by quantifier elimination. (A stripped goal with the same
equations in the context instead falls to the incomplete linear prover and fails
with `linear_ineqs: no contradiction`; the closed form is required, and is what
the emitted tactic produces.)

## 2. The recurrence lemma and how it was certified

The certified object is the pair of closed lemmas instantiated per width inside
the emitted close:

```
MONT_LINEAR (per width):  (product ∧ borrow equations over the decoded real words)
   ==> B^n * t = (a + p*q) + B^(2n) * bitval(carry_last)      -- closed, REAL_ARITH (QE)

MONT_CARRY_ZERO (per width):
   t < B^n ∧ B^n * t = (a + p*q) + B^(2n) * bitval b  ==> bitval b = 0   -- BOOL_CASES + ARITH

MONT_FINISH (per width):
   A = B + B^(2n)*bitval b ∧ bitval b = 0  ==> A = B          -- ASM_REWRITE
```

Each is a `prove(…)` with **0 hypotheses**; the emitted tactic instantiates it by
`ISPECL` and discharges its premises from the live accumulator and the result
bound. Their composition is the round recurrence the brief names:

```
B*T_{i+1} = T_i + p*u_i    telescoped to    B^n * T_n = T_0 + p * Σ B^i u_i ,
```

with `T_0 = a`, `T_n = t`, `Σ B^i u_i = q`, certified by the kernel closure below.

## 3. Per-width verdict (n = 4..9)

All six private dev-corpus targets close with **0 hypotheses, 0 free variables,
axiom mask `[1;2;3]`** (the standard `[ETA_AX; SELECT_AX; INFINITY_AX]`) on
`conclusion_sha256` equal to the in-capture expected statement.

| n | C_n | terminal carry | emitted answer sha256 | bytes | verdict | hyp | frees | mask | peak RSS | wall |
|---|-----|----------------|-----------------------|-------|---------|-----|-------|------|----------|------|
| 4 | `0x100000009` | `carry_s23` | `0f873a8de4078e6a8235b6c3d835c2bea87b8794dcc406097a52ac8804e80993` | 8391 | checked | 0 | 0 | 1,2,3 | 177068 KB | 32 s |
| 5 | `0x10000000b` | `carry_s28` | `e958d3065c03a230e1b507002ca84643ffe2218cf7278e176c9e72ef4d96ff9a` | 8959 | checked | 0 | 0 | 1,2,3 | 185816 KB | 32 s |
| 6 | `0x10000000d` | `carry_s32` | `8a7820afc58b5680d313fe81227ed28d7baeb0e40f77c1f1d8f68400a490c378` | 9512 | checked | 0 | 0 | 1,2,3 | 189600 KB | 33 s |
| 7 | `0x10000000f` | `carry_s37` | `0cdda523537122f19cd30d85cbe8d7df2aaf01bd1c116ec0c77db104781e896a` | 10070 | checked | 0 | 0 | 1,2,3 | 191968 KB | 34 s |
| 8 | `0x100000011` | `carry_s41` | `afab3a12a03112fc9d5c0641f5f93ef48235417710e36562de438f8538f56f3a` | 10633 | checked | 0 | 0 | 1,2,3 | 195176 KB | 34 s |
| 9 | `0x100000013` | `carry_s46` | `5246160e9df830734dca6ad2f846146036634c9e6320b8c435d9e067cdb9d64e` | 11191 | checked | 0 | 0 | 1,2,3 | 206248 KB | 34 s |

(The terminal-carry name is the last zero-subtract's `carry_s{k}`, read from the
object; `k` grows by the extra round + chain step per limb.)

### Verdict lines (verbatim, one per width)

```
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_DEV_N4_CORRECT conclusion_sha256=0a4334b1eab0cfe0308b0c122690a82a6f7e3d580cd2fa8601226793adf5b309 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cb096323781707c52fa6eecf6bdfd36d031e495a5a73efb42d3aa25fc3baaa6a
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_DEV_N5_CORRECT conclusion_sha256=4bf36e3d39352f7b99bf716cbb3315a60f3219c0906ee43cf11df06f6fbd5170 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b0d39871230ee87177b8c1c097c7d9e13226dec6a7bf1bbf1c8ad7b815d9b596
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_DEV_N6_CORRECT conclusion_sha256=24c99f2640791c0b26399384e3d5b9793bd88bd5ef3bcf3de6ab2d8cf47c9c59 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=a3beb44eb433cbb73e66b5d5f237a0a8162e7a59656fd1cd2afc6372a4b4463c
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_DEV_N7_CORRECT conclusion_sha256=cb8fd8f44bf11d7ba4fdf145194d3de162bdea3ad734d8c8135f9a95667fa66a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ef0c4db6315de7bc20cfb63367247e6e5a197955150828951b9f84e48ddf3463
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_DEV_N8_CORRECT conclusion_sha256=e904ae905a6df4ad57839d456cb36de86ea2825ed33889b442c7a0af864188a0 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b4c704415a15a3e07eed10e064b28ace63f6b3cf4767cd7fd4215194870b84a8
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_DEV_N9_CORRECT conclusion_sha256=56efa721f2900b5f33cc3d9017128f9f74ab06592da1226330380e08bc8c8ef7 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b51271cb5c8de855de67aa56af8040eab2fc58d936867b7470d601ca57056e7d
```

`s1 … s{last}` stepped the whole executed fold for every width
(25, 31, 35, 41, 45, 51 steps); `===RESIDUAL===` is empty and `===CLOSED===`
is printed. There is no residual at any width.

## 4. Corpus emission old / new (the close changed, so every width changed)

Old = XCII.581 (`research/receipts/xcii581-dev-corpus.md` §5); new = this task.

| n | old sha256 / bytes | new sha256 / bytes |
|---|--------------------|--------------------|
| 4 | `fcb2e51b22abc806e98900ad8ba6c1c540d3cb7c64ff57eac3dfbd4cad5e0584` / 5862 | `0f873a8de4078e6a8235b6c3d835c2bea87b8794dcc406097a52ac8804e80993` / 8391 |
| 5 | `6278af9e28cfed41e6edd0c5525fc93dda6d11f1f51775674b305dacdb5ebc99` / 6224 | `e958d3065c03a230e1b507002ca84643ffe2218cf7278e176c9e72ef4d96ff9a` / 8959 |
| 6 | `8d54339a1bea919f2264252bfbb1c8a61136b4de1a20038fd8db4a5729809687` / 6574 | `8a7820afc58b5680d313fe81227ed28d7baeb0e40f77c1f1d8f68400a490c378` / 9512 |
| 7 | `9db25192dfe0d953cd5f19d7a4fc6613e09272ca3eead8f64975fd2a4194c4f0` / 6929 | `0cdda523537122f19cd30d85cbe8d7df2aaf01bd1c116ec0c77db104781e896a` / 10070 |
| 8 | `ce142ec5c4279e3404b5d86bc3c557f2010605a67f1ced3864fcd926ce06b386` / 7284 | `afab3a12a03112fc9d5c0641f5f93ef48235417710e36562de438f8538f56f3a` / 10633 |
| 9 | `7858c784908f32a7e2cc60edab24c86e355d7199cb99045a3ed587f6e1518f8b` / 7639 | `5246160e9df830734dca6ad2f846146036634c9e6320b8c435d9e067cdb9d64e` / 11191 |

The increase is the certified close (relation + bound + carry-zero + finish). The
mechanism is keyed on the decoded fold structure only; the emitted tactic text is
width-generic modulo the limb count, the decoded word names and `C`.

## 5. Non-regression (verbatim)

* **x86 `madd`** `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
  **169177 B** — matches.
* **Four ARM `demont` partial answers** (`target/release/emit`, `--mode partial`;
  `--spent` for the held-out ids) — all four **match**:

  ```
  p256    f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638  (1681 B)  MATCH
  p256k1  0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40  (5686 B)  MATCH
  sm2     43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7  (1680 B)  MATCH
  p521    eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7  (6614 B)  MATCH
  ```

  `p256k1` is a multiplier fold, so it *would* take the recurrence in `answer`
  mode; the gate is on `--mode partial`, and the recurrence is gated to
  `--mode answer`, so the partial candidate is byte-identical. The other three
  are rotate/`neg`/shift folds on the unchanged generic close.
* **x86 `demont_p256_alt`** `bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7`,
  **2054 B** — matches.
* **100-variant sweep** (`.bench/xcii570/sweep_debug.sh .bench/xcii582/sweep .bench/xcii464/answer`):

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```
* **Tests.** `cargo test --offline --lib arith` → `342 passed; 0 failed`.
  `cargo test --offline --lib constructive_shape_tests` → `21 passed; 0 failed`.
  `cargo test --offline --test xcii582_dev_object_root` → `4 passed; 0 failed`
  (allows an object under a declared dev root, refuses a path outside it, and
  refuses the flag in `sealed-eval` and `spent`).
* **Clippy.** `cargo clippy --offline --all-targets -- -D warnings` → `rc=0`.

## 6. The `--dev-object-root` allowance (workaround removed)

XCII.581 had to copy the private objects under a scratch repo root because the
guard restricted `--object` to `.bench/s2n-bignum`. `GuardPolicy` now carries an
optional `dev_object_root`; `--dev-object-root PATH` declares it, the emitter
adds it as an *additional* allowed root for `check_object`, and the policy
**refuses the flag outside `develop` mode** (both `sealed-eval` and `spent`
return `--dev-object-root is develop-only`). The six corpus emissions this task
were produced directly from `research/dev-corpus/mont/*.o` with
`--dev-object-root research/dev-corpus` — no scratch copy. Unit tests:
`tests/xcii582_dev_object_root.rs` (4 cases).

## 7. What transfers to secp256k1 / x86 p384, and what does not

* **Transfers:** the telescope, the terminal-borrow identification, the
  carry-zero bound and the filtered-real-equation QE are all keyed on the decoded
  round structure (stride, limb count, decoded constants `m`, `C`, terminal
  carry name) — none reads a modulus name or a task id. The same code decodes
  the shipped ARM `secp256k1` fold (identical 4-limb `mul`/`umulh` shape,
  `carry_s23`, same quotient/result wordlists as the n = 4 corpus object); in
  `answer` mode it selects the certified recurrence. The x86 bulk fold
  (`mont_quotient_witness_close`) is untouched and its `p384`/`p384_alt` answers
  are byte-identical (its obstruction — the `mov/shl 32/add` product `MOD`
  telescope — is a different one and is not addressed here).
* **Does not transfer yet:** the x86 `p384` bulk route still leaves the product
  `MOD`/`DIV` telescope open (XCII.576b/c); the recurrence here is about the ARM
  `mul/umulh` fold's borrow chain, not the x86 special-form REDC digits. p256,
  sm2 and p521 are rotate/`neg` folds and keep the generic close unchanged.
* **Held-out/benchmark status:** this is a *private dev-corpus* result. No
  benchmark target was kernel-run; the p256k1 change is an emission-only
  observation. No coverage row, sealed-census or `kernel_checked_by_constructor`
  claim is made.

## 8. Working tree

```
$ git --no-optional-locks status --short
 M src/tools/emit.rs
 M src/tools/guard.rs
?? tests/xcii582_dev_object_root.rs
?? research/receipts/xcii582-dev-recurrence.md

$ git --no-pager diff --stat
 src/tools/emit.rs  | 167 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 src/tools/guard.rs |  69 +++++++++++++++++++++++++++++++++++++++++++++++++++--
 2 files changed, 229 insertions(+), 7 deletions(-)
```

`.bench/xcii582/**` is git-ignored scratch (the six `answer_n*.tactic`, the six
`capture-n*/` transcripts, `arm-manifest-all.json`, the demont/madd/p256_alt
emission checks, the sweep, and the offline lemma probes). No commit or push.

All six kernel verdicts used the final answer bytes
(`0f873a8d…`, `e958d306…`, `8a7820af…`, `0cdda523…`, `afab3a12…`, `5246160e…`),
which are reproduced byte-for-byte by the final source after the mode split.

---

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentences "No commit or push" and "No commit or push." were true
when written and are not the current state; they are superseded by this appended
record. Checked with `git log` and `git ls-files`:

- The receipt itself is tracked: it entered the repository in commit `4f8e753`
  ("T11.99.7/T11.99.8: certify the general Montgomery recurrence on the private corpus").
- The work described above was committed; the historical negative claims keep
  their place (append-only).
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged.
