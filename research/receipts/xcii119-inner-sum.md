# XCII.119 — symbolic inner-loop summation over a decoded bound

**Tasks.** T11.21.7 (symbolic inner-loop summation) and T11.21.10 (ARM `madd`). A
per-iteration accumulator recurrence `after = before + contribution` is now summed
over a loop bound taken from the **decoded counter and its CFG cycle region**,
yielding `after_N = before_0 + Σ_{k<N} contribution_k` with the interior state
cancelling exactly in `Z[B]`. The `madd` inner loop (counter `X10`) now sums over
its decoded bound; the routine still refuses, and the next precise missing fact is
the **outer** composition and the schoolbook positional weight `B^(i+j)`, which the
register-level sum does not itself carry.

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          62           7           1          54          62
Swap:            125           0         125
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          60           9           1          54          65
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 62/3 G) = 12G`. Every build, test and clippy
run went through `tools/cap.sh 12G --`; every emit through
`tools/cap.sh --timeout 300 4G --`, one process at a time. Disk after the work:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  162G  88% /mnt/1tb_kingston
```

No network, no HOL rebuild, no proof ran, and `.bench/` artefacts are not committed.

---

## 2. The summation rule and its exactness

### 2.1 The bound is the decoded counter, not a constant

`LoopBound::from_decoded(steps, arch, counter, extent)` builds the CFG with
`cfg::build` and recovers the bound from:

- the **decoded counter** `counter` (HOL spelling, e.g. `X10`), advanced by a unit
  stride `add/sub r,r,#1` or `inc`/`dec`;
- the **CFG cycle region** that contains the update: `region_blocks` is the number
  of basic blocks on that loop's cycle; the loop must have a latch (a back edge).

The extent is a symbolic variable (`N`), never a literal. Three typed refusals:

| Refusal | Condition |
| --- | --- |
| `NoLoop { counter }` | the update is not on any CFG cycle (no backward branch), so there is no decoded bound |
| `NonMonotone { counter, detail }` | the counter is advanced by a non-unit or non-constant step |
| `CounterNotAdvanced { counter }` | the counter is never advanced in the slice |

### 2.2 The register recurrence and its telescope

A per-iteration relation is split by `split_front` into:

- **fronts** — a value base with exactly two *consecutive* SSA versions
  (`base@n`, `base@n+1`) whose `Z[B]` coefficients are exact negatives
  (`c_before + c_after = 0`, decided by `BasePoly::add`/`is_zero`). These are the
  accumulator window;
- **contribution** — every other term (the product atom, in the `madd` case).

`sum_over_bound` emits `after_N = before_0 + Σ_{k<N} contribution_k`, i.e. the
exit window at the symbolic bound, the entry window at `@0`, and the accumulated
contribution as one `ValueTerm::PartialSum` atom. For the `madd` inner body it is:

```
x6@N + B*x7@N + B^2*x8@N = x6@0 + B*x7@0 + B^2*x8@0 + (SUM k < N. x11@0*x12@0)
```

The telescope is exact: the interior state (`after` of iteration `k` = `before` of
iteration `k+1`) cancels in `Z[B]`, so summing two consecutive instances leaves
only the `@0`/`@2` boundaries and the two contributions. `telescope_iterations`
performs the same exact cancellation on an explicit finite list, refusing
(`InteriorNotCancelled`) any shared quantity whose coefficients do not sum to zero.

### 2.3 The certificate replays

`SummationCertificate::check()` re-derives everything from its own data:

1. the per-iteration **step** relation is re-split into fronts and contribution;
2. the **induction hypothesis** at `k` and the **telescoped result** at `N` are
   rebuilt and compared with `LinearEquation::same_as`;
3. two concrete consecutive instances are telescoped and the interior must vanish;
4. the side conditions hold: `LimbBase`, `InitialAccumulator` (every entry version
   survives in the result), `BoundMonotone` and `BoundBounded`.

`TelescopingCertificate::check()` recomputes the finite sum and confirms each
interior quantity appears in ≥2 iterations and is absent from the total.

---

## 3. The four tests

All in `tests/tools_arith_derive.rs`:

| Test | Assertion |
| --- | --- |
| `summation_telescopes_the_intermediate_accumulator` | a synthetic 2-iteration case: `x0@1`/`x1@1` cancel exactly; only the `@0`/`@2` boundaries and `p0`/`p1` survive with their `Z[B]` coefficients; the certificate replays |
| `the_inner_loop_bound_is_the_decoded_counter` | a decoded ARM inner loop plans to counter `X13`; `LoopBound::from_decoded` yields `counter = X13`, direction `down`, `extent = N` (symbolic), `region_blocks ≥ 1`, update at `0x14` |
| `the_summed_certificate_replays` | `sum_over_bound` on the `madd` inner recurrence: `x6@1` eliminated, `x6@N`/`x7@N`/`x8@N` present, one `PartialSum` atom with coefficient `-1`, cert `check() == Ok(())`, rendered relation contains `SUM k < N` |
| `an_unbounded_or_non_monotone_counter_is_refused` | a straight-line slice → `NoLoop`; a `sub x13,x13,#2` loop → `NonMonotone`; a never-advanced counter → `CounterNotAdvanced` |

Test tail (`cargo test --offline --test tools_arith_derive`):

```
running 30 tests
...
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

---

## 4. T11.21.10 — ARM `madd` attempt

The problem was retrieved into `.bench/xcii119/madd/wd/` and emitted twice with the
final binary (capped, one at a time). Both runs exit `1`, produce no `answer.txt`,
and print the same REFUSED line. The inner loop now sums; the routine still does
not close. Quoted verbatim:

```
REFUSED at close: "arm.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd (phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the inner loop recurrence (counter ?) must be summed over its own bound before it can compose with the outer loop; the inner body (counter X10) composes per iteration to `2 EXP 64^2*x8@1 + x6@1 + 2 EXP 64*x7@1 = x11@0*x12@0 + x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0` and sums over its decoded bound to `x6@N + 2 EXP 64*x7@N + 2 EXP 64^2*x8@N = x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + (SUM k < N. x11@0*x12@0)` (summed over the decoded counter X10 (down, 4 CFG block(s)): the register-window recurrence telescopes; the schoolbook positional weight and the outer composition are not part of this sum). The inner recurrence (counter X10) is now summed over its own decoded bound (T11.21.7); the missing composed fact is the composition of that sum with the outer loop: the register-carried accumulator words as channels across the two loops and the schoolbook positional weight B^(i+j), which the register-level sum does not itself carry. The 64x64->128 product is not the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
```

Two emits, refusals byte-identical:

```
$ cmp .bench/xcii119/madd/refuse1.txt .bench/xcii119/madd/refuse2.txt
refusals byte-identical
$ sha256sum .bench/xcii119/madd/refuse1.txt
32991ce5a6ab7d86a0ad822710c06bbb929f03dc35e6ebcc07b004e05bb1af29  refuse1.txt
$ wc -c .bench/xcii119/madd/refuse1.txt
1300
$ ls .../answer.txt
ls: cannot access '.../answer.txt': No such file or directory
```

Because the routine refuses, `combine-answer-and-setup.py` / `run-answers.sh` were
not run: there is no judge file and no `PROFILE` line to quote, and no judge `OK`
is claimed.

**Next precise obstruction.** The register-level inner sum is established. What
remains is composing that sum with the **outer** loop: the register-carried
accumulator words (`X6/X7/X8`) as channels across the two loops, and the
schoolbook positional weight `B^(i+j)` — the per-pass positional advance that the
register telescope does not encode. x86 `madd` still refuses earlier, at the
trimmed-constant exit offset (`ret` at `0x8e`, stated `pc + 0x84`, T11.21.8).

---

## 5. Non-regression

### 5.1 Six anchors byte-identical

Re-emitted from `.bench` with the final `target/debug/emit` / `target/debug/emit_x86`,
one capped process at a time, into `.bench/xcii119/anchors/`:

```
$ sha256sum .bench/xcii119/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   377206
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

### 5.2 Full suite

```
$ tools/cap.sh 12G -- cargo test --offline
...
test result: ok. 30 passed; 0 failed; 0 ignored;   (tools_arith_derive)
...
test result: ok. 6 passed; 0 failed; 1 ignored;    (doc tests)
cap.sh: group=... rc=0
```

Aggregate over every test invocation: **1142 passed, 0 failed, 7 ignored**; rc = 0;
no `FAILED` line and no `panicked at`. The ledger test `axis_a_ledger` ran, including
`accepted_count_matches_the_verdict_csvs` (`exactly 253 official_accepted rows`), so
the ledger is untouched at **253 accepted**.

### 5.3 Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.34s
cap.sh: group=... rc=0
```

rc = 0, no warning.

### 5.4 Diff

```
$ git diff --stat
 CHANGELOG.md                |  30 +++
 TODO.md                     |  43 ++--
 src/tools/arith_derive.rs   | 742 +++++++++++++++++++++++++++++++++++++++++++++++-
 src/tools/emit.rs           |  98 +++++----
 tests/tools_arith_derive.rs | 318 ++++++++++++++++++++++++++--
 5 files changed, 1160 insertions(+), 71 deletions(-)
```

Added lines: `src/tools/arith_derive.rs` +740/−2, `tests/tools_arith_derive.rs`
+303/−15, `src/tools/emit.rs` +59/−39. `src/tools/emit.rs` is wired only at the
shared `Madd` refusal path (it now reports the summed inner recurrence and the
sharpened obstruction); no renderer was added and no add/sub/pad anchor path
changed.

---

## 6. Precise scope of the summation

What is **covered**:

- a single accumulator-window recurrence `after = before + contribution` whose
  front is a value base with two consecutive SSA versions of opposite exact `Z[B]`
  coefficient, summed over a bound recovered from a decoded counter on a CFG cycle;
- the **register-level** telescope `after_N = before_0 + Σ_{k<N} contribution_k`;
- an exact, replayable certificate of that telescope, including a two-instance
  cancellation and the bound/initial side conditions.

What is **not claimed**:

- the schoolbook positional reading `P_{i,k} = Σ_{j<k} B^{i+j} a_i b_j` — the
  `B^(i+j)` positional weights, which depend on the outer index and a per-pass
  limb advance that the register relation does not carry (`PartialSum::outer` is
  `None`);
- composing the summed inner recurrence with the outer loop (the register-carried
  accumulator as channels across the two loops), or the positional interpretation
  of the outer induction;
- any general summation over an arbitrary recurrence or a nested pair at once.

This is deliberately the inner-loop shape `madd` actually uses, and no more.

---

## 7. What remains

- **T11.21.10 — outer composition.** Compose the summed inner recurrence with the
  outer loop: the register-carried accumulator words as channels, and the
  positional weight `B^(i+j)`.
- **T11.21.9 — DSFB-directed equation selection.** Which equations to compose is
  still the decoded chain, not a residual-directed choice.
- **T11.21.8 — x86 `madd` decode.** Still refuses at the trimmed-constant exit
  offset (`ret` at `0x8e`, stated `pc + 0x84`); not attempted here.
- **T11.21.4 — three certificate layers.** The algebraic/summation certificates
  replay; the semantic-lifting and inductive layers are not yet separate
  checkable objects.

The ARM and x86 `bignum_madd` rows stay `superseded`. No answer was emitted and no
judge `OK` is claimed.
