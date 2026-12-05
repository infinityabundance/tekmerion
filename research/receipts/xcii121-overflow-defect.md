# XCII.121 — the overflow channel and the defect operator

**Tasks.** T11.22.1 (explicit overflow channel), T11.23.4 (the defect operator) and
T11.23.5 (apply it to the real arm `madd` inner loop). The composed three-word
accumulator relation was `A' = A + x*y`; it is now `A' + B^3*q = A + x*y`, with `q`
a typed channel that survives unless a **checked** range condition eliminates it.
The defect operator `D_T F = F(s') - F(s)` is implemented over the typed linear
forms, solves `D_T F = Σ_j λ_j D_T G_j` exactly in `Z[B]`, and forms
`I = F - Σ_j λ_j G_j` with `D_T I = 0`. Applied to the real `madd` inner loop it
recovers `-B^3*q`, chooses the overflow channel with exact coefficient `-B^3`, and
states the range obligation `A + x*y < B^3`. The routine still refuses; the range
obligation is **stated, not proved**.

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          63           8           1          51          62
Swap:            125           0         125
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          64           7           1          51          60
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 62/3 G) = 12G` before and
`min(12G, 60/3 G) = 12G` after. Every build, test and clippy run went through
`tools/cap.sh 12G --`; every emit through `tools/cap.sh --timeout 300 4G --`, one
process at a time. Disk after the work:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  162G  88% /mnt/1tb_kingston
```

No network, no HOL rebuild, no proof ran. `.bench/` artefacts are not committed.

---

## 2. The explicit overflow channel (T11.22.1)

### 2.1 The exact relation

For a three-word window `A = w0 + B*w1 + B^2*w2` the composed `ADC` chain yields
`A' = A + x*y` because AArch64 `ADC` writes no outgoing carry. That is an artefact
of what the instruction *observes*, not of the arithmetic: with `A = B^3 - 1` and
`x*y = 1` the addition wraps and a carry leaves the window. The exact relation is

```
A' + B^3*q = A + x*y
```

and `q` is a real degree of freedom. The representation is typed:

- `OverflowChannel { label, weight }` names the channel and its positional
  exponent (`weight = 3` for a three-word window);
- `Quantity::Overflow(OverflowChannel)` is the channel in the linear system, so it
  has a coefficient in `Z[B]` and is never silently absent;
- `AccumulatorWindow` recovers the window from a per-iteration recurrence
  (`@0` entry, `@1` exit, contiguous positional weights `B^0..B^d`) and builds both
  `naive_relation()` (`A' = A + contribution`) and `true_relation()`
  (`A' + B^(d+1)*q = A + contribution`);
- `RangeCondition { lhs, exponent }` is the statement `lhs < B^exponent`;
  `RangeEvidence` distinguishes `Pending` (stated, not discharged) from `Checked`
  (a kernel-checked `CheckedTheoremId`); `Transition::eliminate_overflow` removes
  the term **only** for `Checked` evidence.

`CheckedTheoremId` gained a public mint
`from_checked_verdict(&CheckedVerdict)`. It is the only public constructor, so a
range condition cannot be marked proved by naming a string.

### 2.2 Tests

| Test | Assertion |
| --- | --- |
| `the_three_word_accumulator_carries_an_overflow_channel` | the window has three words; `true_relation = naive_relation + B^3*q`; the naive relation has no channel |
| `the_overflow_channel_is_not_dropped_without_a_range_proof` | a `Pending` condition leaves `B^3*q` in the relation; the defect of the naive relation is still `-B^3*q` |
| `a_proved_range_condition_eliminates_the_overflow_channel` | `Checked` evidence drops the term; the reduced relation is exactly the naive one |

---

## 3. The defect operator (T11.23.4)

### 3.1 Definition and exactness

A certified transition is a relation `R` over typed quantities plus the post-state
outputs it solves for:

```
R = R_out + R_in = 0,     R_out = Σ_{q in outputs} c_q * q.
```

For a candidate conservation expression `F = F_out + F_in`, let `α` be the exact
scalar with `F_out = α * R_out`. The defect is

```
D_T F = F(s') - F(s) = F_in - α * R_in = F_in + α * rhs,
rhs = R_out - R = -R_in.
```

Thus `D_T R = 0`. The accumulator relation that drops the overflow is
`F = R - B^3*q`, and

```
D_T F = D_T R - D_T(B^3*q) = 0 - (+B^3*q) = -B^3*q.
```

`Transition::difference` also provides the literal two-state `F(s') - F(s)` by
renaming `@0` to `@1`.

The derivation step is `Transition::correct`:

1. `d = D_T F`;
2. offer corrections `G_j` with `d_j = D_T G_j`;
3. solve `d = Σ_j λ_j d_j` over `Z[B]` by triangular back-substitution, using
   exact polynomial division only (a non-divisible pivot is a typed refusal, never
   a rounded coefficient);
4. form `I = F - Σ_j λ_j G_j` and check `D_T I = 0` (linearity makes it zero, and
   the check is replayed from the data).

`CorrectionCertificate` records `F`, `d`, the offered `G_j`, the coefficients `λ_j`,
the corrector `Σ λ_j G_j`, the invariant `I`, and the residual; `check(&Transition)`
replays all of it.

### 3.2 Completeness objective (a theorem to prove, not a claim)

The solver is exact for a **triangular** correction basis — the natural basis from
the dependency graph (the overflow channel and the product contribution). It does
not decide the general completeness question. The objective is recorded here as a
theorem to prove, not asserted:

> **Completeness objective.** Let `M` be the matrix whose columns are the defect
> vectors `D_T G_j` over the finite quantity basis of the dependency graph. The
> derivation step finds `λ` with `D_T F = Σ_j λ_j D_T G_j` exactly when `λ` solves
> `M λ = d`; a completeness result must show that `M` has a left inverse (or that
> the residual lies in `ker M`) on the class of transitions the decoder admits.
> Equivalently, the corrected invariant is the canonical representative of `F` in
> the quotient by `im D_T` only if `im D_T` is known to be exactly the span of the
> `D_T G_j`; that is the statement `M λ = 0 ⇒ λ = 0` over the finite basis, and it
> is **not proved here**.

### 3.3 Tests

| Test | Assertion |
| --- | --- |
| `the_defect_of_a_conserved_expression_is_zero` | `D_T R = 0` for the exact relation; `difference` names the post-state window |
| `the_defect_of_the_accumulator_without_overflow_is_minus_b_cubed_q` | `D_T F = -B^3*q`; evaluated at `B = 2^64` the coefficient is exactly `-2^192` |
| `the_defect_operator_recovers_the_overflow_correction` | the chosen set is the overflow channel, `λ = -B^3` (coeffs `[0,0,0,-1]`), `I = R_sum_true`, `D_T I = 0`, certificate replays |

---

## 4. Applied to the real arm `madd` inner loop (T11.23.5)

### 4.1 The composed inner relation

`compose_body` on the decoded inner loop (counter `X10`) gives the naive
per-iteration relation

```
2 EXP 64^2*x8@1 + x6@1 + 2 EXP 64*x7@1
  = x11@0*x12@0 + x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0
```

and `sum_over_bound` sums it over the decoded bound `N`:

```
x6@N + 2 EXP 64*x7@N + 2 EXP 64^2*x8@N
  = x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + (SUM k < N. x11@0*x12@0)
```

The defect operator on this summed relation produces (verbatim from the emit):

```
defect `(-2 EXP 64^3)*(SUM k < N. q)`,
chosen correction overflow with exact coefficient -2 EXP 64^3,
corrected invariant `x6@N + 2 EXP 64*x7@N + 2 EXP 64^2*x8@N + 2 EXP 64^3*(SUM k < N. q) = x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + (SUM k < N. x11@0*x12@0)`,
range obligation `x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + x11@0*x12@0 < 2 EXP 64^3` (stated, not proved).
```

That is exactly `D_T F = -B^3*q`, the correction `λ = -B^3`, and
`I = F + B^3*q` with `D_T I = 0`.

### 4.2 The `madd` outcome

The problem was retrieved into `.bench/xcii121/madd/wd/` and emitted with the
final binary (capped). The emit exits `1`, produces **no** `answer.txt`, and prints
one REFUSED line (sha256 of stderr `0611a9960b7c77ed6f351f1b9dca6bd69866db4311465e7f611646b3edb98c9f`):

```
REFUSED at close: "arm.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd (phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the inner loop recurrence (counter ?) must be summed over its own bound before it can compose with the outer loop; the inner body (counter X10) composes per iteration to `2 EXP 64^2*x8@1 + x6@1 + 2 EXP 64*x7@1 = x11@0*x12@0 + x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0` and sums over its decoded bound to `x6@N + 2 EXP 64*x7@N + 2 EXP 64^2*x8@N = x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + (SUM k < N. x11@0*x12@0)` (summed over the decoded counter X10 (down, 4 CFG block(s)): the register-window recurrence telescopes; the schoolbook positional weight and the outer composition are not part of this sum); the defect operator finds the missing overflow: defect `(-2 EXP 64^3)*(SUM k < N. q)`, chosen correction overflow with exact coefficient -2 EXP 64^3, corrected invariant `x6@N + 2 EXP 64*x7@N + 2 EXP 64^2*x8@N + 2 EXP 64^3*(SUM k < N. q) = x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + (SUM k < N. x11@0*x12@0)`, range obligation `x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + x11@0*x12@0 < 2 EXP 64^3` (stated, not proved). The inner recurrence (counter X10) is now summed over its own decoded bound (T11.21.7); the missing composed fact is the composition of that sum with the outer loop: the register-carried accumulator words as channels across the two loops and the schoolbook positional weight B^(i+j), which the register-level sum does not itself carry. The 64x64->128 product is not the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
```

Because the routine refuses, `combine-answer-and-setup.py` / `run-answers.sh`
were not run: there is no judge file and no `PROFILE` line to quote, and no judge
`OK` is claimed.

**Next precise obstruction.** The overflow channel is now typed and the corrected
invariant is exact, but the register-level inner sum is not yet composed with the
**outer** loop: the register-carried accumulator words (`X6/X7/X8`) as channels
across the two loops and the schoolbook positional weight `B^(i+j)`. The range
obligation below is the other open fact.

---

## 5. Is the range obligation proved or merely stated?

**Stated, not proved.** No range obligation was discharged in this task. The only
`Checked` range verdict used anywhere is a synthetic token in
`a_proved_range_condition_eliminates_the_overflow_channel`, which exercises the
gate; it is not a proof of the `madd` condition.

It is also **not** derivable from the routine's preconditions and decoded loop
bound alone. The decoded bound gives the counter `X10`, its direction (`down`) and
the CFG cycle region; it says nothing about the magnitude in the window. The
routine's `m+n <= p`-style precondition bounds the *total* result width, but the
per-step obligation is `A + x*y < B^3` on the partial window, which requires an
inductive bound on `A` (a "no carry beyond the top word" invariant) carried through
the outer loop. That bound is not generated here. The obligation is therefore
recorded as pending, and it must not be assumed because the routine is believed
correct.

---

## 6. Non-regression

### 6.1 Six anchors byte-identical

Rebuilt `target/debug/emit` and `target/debug/emit_x86`, then re-emitted all six
answers from `.bench`, one capped process at a time, into `.bench/xcii121/anchors/`:

```
$ sha256sum .bench/xcii121/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt          376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt          376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt          372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt          376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt  373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt  377206
```

Each is `cmp`-identical to `.bench/xcii117/anchors/`:

```
arm_add byte-identical
arm_sub byte-identical
x86_add byte-identical
x86_sub byte-identical
x86_add_windows byte-identical
x86_sub_windows byte-identical
```

### 6.2 Full suite

```
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline
...
test result: ok. 46 passed; 0 failed; 0 ignored;    (tools_arith_derive)
...
test result: ok. 6 passed; 0 failed; 1 ignored;     (doc tests)
cap.sh: group=… rc=0
```

Aggregate over every test invocation: **1158 passed, 0 failed, 7 ignored**; rc = 0;
no `FAILED` line and no `panicked at`. The ledger test `axis_a_ledger` ran,
including `accepted_count_matches_the_verdict_csvs ... ok`, so the ledger is
untouched at **253 accepted**. The six new tests all pass:

```
test a_proved_range_condition_eliminates_the_overflow_channel ... ok
test the_defect_of_a_conserved_expression_is_zero ... ok
test the_defect_of_the_accumulator_without_overflow_is_minus_b_cubed_q ... ok
test the_overflow_channel_is_not_dropped_without_a_range_proof ... ok
test the_three_word_accumulator_carries_an_overflow_channel ... ok
test the_defect_operator_recovers_the_overflow_correction ... ok
```

### 6.3 Clippy

```
$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.04s
cap.sh: group=1472715 rc=0 sampled_group_peak_rss_kb=1679488 max_process_vmhwm_kb=715748
```

rc = 0, no warning.

### 6.4 Diff

```
$ git diff --stat
 CHANGELOG.md                |  30 +++
 TODO.md                     |  31 ++-
 src/tools/arith_derive.rs   | 942 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 src/tools/emit.rs           |  66 ++++-
 tests/tools_arith_derive.rs | 278 ++++++++++++++++++-
 5 files changed, 1330 insertions(+), 17 deletions(-)
```

`src/tools/emit.rs` is wired only at the shared `Madd` refusal path (the defect
line); no renderer was added and no add/sub/pad anchor path changed. The large
`arith_derive.rs` addition is the typed channel/defect operator plus its tests.

---

## 7. What remains

- **Compose the inner sum with the outer loop** (schoolbook `B^(i+j)`), the next
  precise obstruction reported by the `madd` refusal.
- **Discharge the range obligation** `A + x*y < B^3` with an inductive window
  bound; until then the overflow channel survives in the invariant.
- **Prove the completeness objective** `Mλ = 0` over the finite correction basis
  (§3.2) rather than deciding it by the triangular solver alone.
- The ARM and x86 `bignum_madd` rows stay `superseded`. No answer was emitted and
  no judge `OK` is claimed.
