# XCII.146 — the `madd` outer-body tactic and the typed-to-state lowering (T11.26.1 / T11.7.1)

**Task.** XCII.140 left two subgoals open: the **outer-body simulation** (the
`forall i. i < p ==> ensures arm …` obligation of the outer loop) and the
**register/state lowering** of the typed positional invariant into HOL terms
(`x6@i` → `read X6 s`, the memory words → `bignum_from_memory`, the carried
endpoint `V = x7*B + x6`). This receipt implements the lowering as a general,
data-driven function, emits the outer-body tactic over the outer counter with
the **lowered** invariant, and attempts the close in the sealed environment
(stamp3, genuine prelude, upstream proof not read).

**Verdict: the lowering and the outer-body tactic are emitted; the close does
not complete.** The loop rule with the lowered invariant applies in the first
branch with **no tactic exception**, and the body prologue simulates to the
`b.ls` at `0x38`. The exact remaining goals are quoted in §4. The blocker is
**(a) a missing lowering rule** (the inner summary's operand index relation and
extent `N_k`) plus **(b) a tactic-application detail** (the branch split at
`0x38` before the inner summary). The mathematics (**c**) is not the blocker:
the `A < B^3` range replay is still `Proved`.

No `answer.txt` is produced, no judge `OK` is claimed, and both `madd` rows stay
`superseded`.

---

## 1. Environment

`free -g` before the work (AGENTS §7):

```
               total        used        free      shared  buff/cache   available
Mem:             125          43          72           0          10          82
Swap:            125          28          97
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          43          65           0          16          81
Swap:            125          27          97
```

Cap = `min(12 G, available/3) = min(12 G, 27 G) = 12 G`. Every build, test,
clippy, emission, anchor and capture run went through `tools/cap.sh`, one process
at a time: 8 G for cargo, 4 G for `emit`/anchors, 12 G for the two kernel
captures. No cap was raised mid-run; no HOL rebuild; no network.

Disk:

```
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.1T  152G  88% /mnt/1tb_kingston
```

---

## 2. The lowering (requirement 2)

`src/tools/arith_derive/positional.rs` adds a single translation from the typed
vocabulary to the HOL state vocabulary. It is driven by a **role map**, not by a
routine name:

| type | content |
|---|---|
| `ProgramPoint` | `Entry` / `Current` — which state a read denotes |
| `RegisterRole` | `Word{register}`, `Counter{register}`, `Pointer{pointer}`, `Limb{register,array,index}` |
| `ArrayRole` | `register`, `pointer`, `element_bytes`, `count`, `original` (the captured pre-overwrite value) |
| `StateRoleMap` | `state`, `entry_state`, the two maps, a flag map, and identifier `renames` |

The rules, each total over the typed terms:

| typed term | lowered expression |
|---|---|
| `ValueTerm::Name("x6@P")` (register role `Word{X6}`) | `val (read X6 s)` |
| `ValueTerm::Name("x6@0")` at `Entry` | `val (read X6 s0)` |
| `ValueTerm::Name("c")` (unbound, current) | `c` |
| `MemoryElement{array,index,fresh}` with `index = exponent` (fresh) | `bignum_from_memory(word z,p) s` |
| the same, not fresh, `ArrayRole::original = Some(c)` | `c` |
| the same, not fresh, no captured original | `bignum_from_memory(word z,p) s0` |
| `PartialSum/WeightedPartialSum` body register `x11` (role `Limb{x3}`) at binder `k` | `val (read (memory :> bytes64 (word_add (word x) (word (8 * k)))) s)` |
| `WeightedBoundary{name,bound}` | `2 EXP (64 * bound) * <lower name>` |
| `Product(left,right)` | `<lower left> * <lower right>` (`signed(…)` when signed) |

`lower_invariant_at(relation, contribution_bound, point)` places each sum by its
signed coefficient: the **destination** is the whole current array, the
**source** is the captured original (or an entry-state read), and the **carried**
endpoint and **contribution** sums range to `contribution_bound` (the loop
counter inside the loop, the extent at exit). The lowered outer invariant for
`madd` is therefore

```
2 EXP (64 * k) * (2 EXP 64*val (read X7 s) + val (read X6 s))
  + bignum_from_memory(word z,p) s
  = c + seq_sum (\x9. 2 EXP (64 * x9) *
       seq_sum (\k. (val (read (memory :> bytes64 (word_add (word x) (word (8 * k)))) s)
                   * val (read (memory :> bytes64 (word_add (word y) (word (8 * k)))) s))) N)
      k
```

The sign placement is the caller's: `lower_sum_at` returns the magnitude and
`lower_invariant_at` puts it on the side `PositionalSum::sign()` selects.

**Generality.** Nothing in the lowering names `madd`. The tests lower a
single-loop product shape (`mul`/`sqr`/`cmul`: destination + source + one
`WeightedPartialSum` contribution, no carried endpoint, no inner loop) with the
same rules, and changing the pointer in the role map changes the output. Only
the role map differs between families.

`src/tools/emit.rs` builds that role map from the decoded plan and statement:
the destination/operand arrays (pointer + span + captured `c`), the carried pair
and its promoted top word from `outer.propagated_carry()`, the outer counter,
and the inner phase's two `ldr` destinations mapped to the two operand arrays in
decoded order. No routine name participates.

---

## 3. The outer-body tactic (requirement 1)

`PositionalRelation::outer_body` emits the decoded loop rule with the **lowered**
invariant and decomposes the per-iteration body into the prologue arithmetic,
the inner summary (referenced once, not restated) and the epilogue arithmetic,
at body-relative simulator step numbers. Verbatim from `emit --mode answer`
(`.bench/xcii146/madd/emit.log`):

```
(* outer-body schedule: the loop rule over the decoded counter k bound p *)
ENSURES_WHILE_UP_TAC `p:num` `pc + 0x10` `pc + 0x84`
  `\k s. 2 EXP (64 * k) * (2 EXP 64*val (read X7 s) + val (read X6 s)) + bignum_from_memory(word z,p) s = c + seq_sum (\x9. 2 EXP (64 * x9) * seq_sum (\k. (val (read (memory :> bytes64 (word_add (word x) (word (8 * k)))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * k)))) s))) N) k`
(* body pc + 0x10 -> pc + 0x84, decoded instruction ranges prologue=(5--20), inner=(21--29), epilogue=(30--34) *)
(* prologue arithmetic: steps 5--20 consume the destination limb and establish the diagonal window *)
  ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30] (1--16)
(* inner summary: the emitted inner recursion, applied once *)
  (* inner accumulator recursion over the decoded diagonal b - a = (MIN (k + 1) m) - ((k + 1) - n) *)
  ENSURES_WHILE_PADOWN_TAC `(MIN (k + 1) m) - ((k + 1) - n):num` `0`
    `pc + 0x50` `pc + 0x70`
    `\i s. x6@i + 2 EXP 64*x7@i + 2 EXP 64^2*x8@i = x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + seq_sum (\k. (x11 k * x12 k)) N`
(* epilogue arithmetic: steps 30--34 store the low limb and rotate the carried pair *)
  ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30] (26--30)
(* close the body against the lowered invariant *)
  REWRITE_TAC[LOWDIGITS_CLAUSES; BIGNUM_FROM_MEMORY_STEP] THEN ASM_REWRITE_TAC[]
```

The prologue/inner/epilogue ranges are read from the decoded phases
(`outer.head_step`, `inner.head_step/tail_step`, `outer.test_step`); the
simulator step numbers are relative to the body's start (the inner summary is
`ENSURES_WHILE_PADOWN_TAC`, which is why the body is not a single straight-line
`ARM_ACCSTEPS_TAC`). The **inner summary is referenced once**; the inner proof is
not restated inside the outer body.

---

## 4. The close attempt (requirement 3)

Problem materialised locally (no network), exactly the brief's command:

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii146/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii146/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
emit_rc=1        answer.txt ABSENT
```

Because `answer.txt` is absent, `combine-answer-and-setup.py` and
`run-answers.sh` were correctly not run: there is nothing to combine or
evaluate. **No judge `OK`, no `PROFILE`, no answer size, no answer SHA.**

### 4.1 The loop rule with the lowered invariant applies

Sealed capture (stamp3 kernel `.bench/hol-light-stamp3`, approved genuine prelude
`.bench/xcii34/gen/x25_prelude_arm.cmx` + `x25_defs.cmx`, the machine code built
from the ELF, the goal from the retrieved statement; the upstream
`bignum_madd.ml` was **not read** and was not on the load path). Candidate
`.bench/xcii146/madd/candidate_outer.txt` is the generated opening plus the
emitted loop rule; transcript `.bench/xcii146/madd/capture_outer.outlog`.

```
===RESIDUAL===
2 subgoals (2 total)
```

There is **no `===TACTIC EXCEPTION===`**: the lowered invariant type-checks and
the rule applies. The exact body obligation (the object of requirement 1) is:

```
 (forall i.
      i < p /\ ~(i = p) /\ ~(p = 0) /\ 0 < p
      ==> ensures arm
          (\s.
               aligned_bytes_loaded s (word pc) bignum_madd_mc /\
               read PC s = word (pc + 16) /\
               2 EXP (64 * i) *
               (2 EXP 64 * val (read X7 s) + val (read X6 s)) +
               bignum_from_memory (word z,p) s =
               c +
               seq_sum
               (\x9.
                    2 EXP (64 * x9) *
                    seq_sum
                    (\k.
                         val
                         (read
                          (memory :>
                           bytes64 (word_add (word x) (word (8 * k))))
                         s) *
                         val
                         (read
                          (memory :>
                           bytes64 (word_add (word y) (word (8 * k))))
                         s))
                    N)
               i)
          (\s.
               aligned_bytes_loaded s (word pc) bignum_madd_mc /\
               read PC s = word (pc + 132) /\
               2 EXP (64 * (i + 1)) *
               (2 EXP 64 * val (read X7 s) + val (read X6 s)) +
               bignum_from_memory (word z,p) s =
               c +
               seq_sum (\x9. …) (i + 1))
          (MAYCHANGE …)) /\
```

The other three obligations are the init `pc → pc+16`, the back edge
`pc+132 → pc+16` (preserves the invariant), and the exit `pc+132 → pc+144` with
`bignum_from_memory(z,p) = lowdigits (a*b+c) p` and the binary terminal carry.

### 4.2 The body prologue simulates to the branch at `0x38`

A second capture (`.bench/xcii146/madd/candidate_body.txt`, transcript
`.bench/xcii146/madd/capture_body.outlog`) applies the same loop rule, splits the
conjunction, and on the body obligation runs the prologue arithmetic (the ten
instructions `0x10..0x34`, steps `1--10` of the body). **No exception.** The exact
goal reached is

```
eventually arm
 (\s'.
      (aligned_bytes_loaded s' (word pc) bignum_madd_mc /\
       read PC s' = word (pc + 132) /\
       2 EXP (64 * (i + 1)) *
       (2 EXP 64 * val (read X7 s') + val (read X6 s')) +
       bignum_from_memory (word z,p) s' =
       c + seq_sum (\x9. …) (i + 1)) /\
      (MAYCHANGE …))
 s0 s')
 s10
```

with the assumption `read PC s10 = word (pc + 56)` — i.e. the simulation stops
exactly at `0x38`, the `b.ls` that selects the zero-trip path. `6 subgoals (6
total)` are reported: the five outer obligations plus the zero-trip branch.

### 4.3 The exact blocker, by kind

- **(a) A missing lowering rule.** The inner summary is still the *typed*
  equation (`x11 k * x12 k`, `N`), not a lowered one. Its two load registers are
  lowered as limbs at the *same* binder `k`
  (`seq_sum (\k. x[k] * y[k]) N`), but the decoded inner loop walks the diagonal:
  `x` at `i + j` and `y` at `k - (i + j)`, with the extent `N_k = min(k+1,m) -
  max(0,k+1-n)`. The typed `PartialSum` carries the register-level product atom,
  not that index relation, so the inner invariant cannot yet be stated in the
  state vocabulary. This is the same "relates the abstract inner index to the
  decoded descending counter" gap XCII.140 named; it is now localised to the
  inner summary (the outer invariant *is* lowered).
- **(b) A tactic-application detail.** After `0x38` the body must be split into
  the zero-trip path (straight to the epilogue at `0x74`) and the inner-loop path,
  then the inner summary applied, then the epilogue. The emitted schedule names
  the ranges; the split itself is not yet emitted as a `THENL` on the branch
  condition. The body-relative step numbering (prologue `1--16`, epilogue
  `26--30`) is already correct for a straight-line simulator call.
- **(c) Mathematics.** Not the blocker. The corrected carried-window `A < B^3`
  still replays `Proved` (residue
  `3138550867693340381917894711603833208041954350195162480640`), the propagated
  carry is `V_k = 2 EXP 64*x7 + x6` with `V_{p-1} ∈ {0,1}` under `m+n ≤ p`, and
  the terminal bridge cites genuine lemmas.

---

## 5. Code change

| file | change |
|---|---|
| `src/tools/arith_derive/positional.rs` | `ProgramPoint`, `LoweringRefusal`, `RegisterRole`, `ArrayRole`, `StateRoleMap` with `lower_{name,value,state_read,expr,quantity,sum_at,positional_sum,carried,invariant}`; `BodyDecomposition`; `PositionalRelation::{outer_invariant, outer_body}` |
| `src/tools/emit.rs` | the `VarArith::Madd` arm builds the role map from the decoded plan/statement and emits `outer_body`; `KernelPlan` gains `outer_extent` (150 insertions, 1 deletion, confined to the arm) |
| `tests/tools_arith_derive.rs` | four tests (§6) |

`git diff --stat`:

```
 CHANGELOG.md                         |  24 ++
 TODO.md                              |  31 ++-
 src/tools/arith_derive/positional.rs | 703 +++++++++++++++++++++++++++++++++++++++-
 src/tools/emit.rs                    | 151 +++++++++++-
 tests/tools_arith_derive.rs          | 275 +++++++++++++++++++++-
```

No reformatting of `emit.rs`: the change is confined to the `madd` arm and the
`KernelPlan` literal, and no anchor path reaches either.

---

## 6. Tests and clippy

Four new tests:

| test | what it pins |
|---|---|
| `the_lowering_maps_registers_and_memory_to_state` | `x6@P` → `val (read X6 s)`, `x6@0` at entry → `val (read X6 s0)`, destination → `bignum_from_memory(word z,p) s`, overwritten source → `c`, inner product loads → `memory :> bytes64` reads |
| `the_lowering_is_general_over_a_single_loop_product` | a `mul`/`sqr`/`cmul` shaped relation lowers with the same rules; changing the pointer changes the text |
| `the_outer_body_uses_the_lowered_invariant_and_the_inner_summary` | the loop rule over `p`, the lowered invariant, prologue/inner/epilogue ranges, the inner summary referenced once |
| `the_lowering_refuses_an_unbound_array` | an unbound array token is refused, not silently rendered |

Targeted suite:

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 116 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Full suite (`.bench/xcii146/cargo-test.log`):

```
result_lines=104 passed=1250 failed=0 ignored=7
0 failed result lines
test accepted_count_matches_the_verdict_csvs ... ok
```

`accepted_count_matches_the_verdict_csvs` passes, so the ledger is untouched at
**253**.

Clippy:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.85s
cap.sh: group=2502752 rc=0 …
```

rc = 0, no warning.

---

## 7. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted,
one capped process at a time, into `/tmp/anchors146/` (nothing under
`.bench/s2n-bignum-bench` was written):

```
$ sha256sum /tmp/anchors146/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts.

---

## 8. What this does **not** prove

- **No kernel proof ran to completion and no answer was emitted.** `emit --mode
  answer` refuses at the close (`rc=1`), so `combine-answer-and-setup.py` /
  `run-answers.sh` were not run. No judge `OK`, no `PROFILE`, no answer
  size/SHA.
- **The body is not closed.** The prologue simulates to `0x38`; the branch split,
  the inner summary and the epilogue are not applied. The inner summary is still
  typed, not lowered (§4.3a).
- **`BIGDIGITSUM_WORKS` is cheated in the retrieve prefix** (`setup.ml:34498`,
  `CHEAT_TAC`); the terminal bridge relies on its genuine upstream proof
  (`common/bignum.ml`) present un-cheated in the approved prelude, and on the
  genuine core `NSUM` lemmas. The bridge itself was not run in this receipt.
- **Scope.** Base `B = 2^64`, `p` a 64-bit word count, equality case `m+n ≤ p`.
  Nothing is claimed for `m+n > p`.
- **Rows.** Both `madd` rows stay `superseded`; the ledger is untouched at 253;
  the six anchors and the full suite are the non-regression evidence.

## 9. Reproduce

```
$ free -g
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii146/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii146/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt  # rc=1, absent
$ .bench/xcii146/madd/capture.sh .bench/xcii146/madd/candidate_outer.txt   # 2 subgoals, no exception
$ .bench/xcii146/madd/capture.sh .bench/xcii146/madd/candidate_body.txt    # 6 subgoals, PC = pc+56
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
