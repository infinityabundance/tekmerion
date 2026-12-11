# XCII.515 — re-deriving the zero-trip carrier into the compare/back-edge symbols

Task: T11.90.14 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

This receipt reproduces schedule variants `035` and `036`, captures the exact goal at the
`Failure("hd")`, and closes them by re-deriving the zero-trip inner-pass carrier from the
post-branch (compare/back-edge) state so it is stated in the same canonical symbols as the
non-empty inner pass. Both now return `===CLOSED===` / `status=checked` / `hyp=0` / `frees=0`
/ `axiom_mask=1,2,3`. The standard `ac6c4c0e…`, the 39 checked schedules and the 50
substitution answers are **byte-identical** (the gate is a decoded shape that fires only on the
interleaved promotion schedule). No kernel lemma, arithmetic term, evidence table or frozen
statement is touched.

---

## 1. Reproduction and the exact goal at the `hd`

### 1.1 The failing goal

With the pass-carry terminal omitted (the appended `MADD_PASS_CARRIES` closing stripped from
the `035` answer, everything else byte-identical to the XCII.512 answer), the candidate leaves
**two** subgoals:

1. the body's `MADD_PASS_CARRIES` existential (the non-empty inner pass, 8 conjuncts) — handled
   by the appended closing;
2. the **zero-trip inner-pass equation** (one conjunct) — the leftover this task removes.

The zero-trip subgoal (`.bench/xcii515/sealed_035_nopass/verdict.transcript`, its conclusion):

```
2 EXP (64 * (i + 1)) *
 (2 EXP 64 *
  val
  (word_add (word_xor (read R15 z0) (read R15 z0))
  (word
  (bitval
   (2 EXP 64 <=
    h0 +
    bitval
    (2 EXP 64 <=
     val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) +
     l0))))) +
  val
  (word_add (read R14 z0)
  (word
  (bitval
   (18446744073709551616 <=
   val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s12) + l0))))) +
 read (memory :> bytes (word z,8 * p)) s19 +
 2 EXP (3 * 64) * nsum {r101 | r101 < i + 1} (\r101. 2 EXP (64*r101) * nsum … (\k1. c4 k1)) =
 c + nsum {r101 | r101 < i + 1} (\r101. 2 EXP (64*r101) * nsum … (\k1. bigdigit b … * bigdigit a …))
```

The simulated state is `s19`, the state **after the branch** (`0x83`), where the promotion copy
`mov %r15,%r14` (`0x80`) has run. The window that reaches it is the promoted window
`B·R14 + R13`; the carrier terms are `read R14 z0` (low) and `read R15 z0` (high), both read at
the zero-trip entry `z0` (the outer-body entry, where `R15 = c0`) and unfolded by the simulated
`xor %r15,%r15` (`0x22`) into `word_xor (read R15 z0) (read R15 z0)`.

### 1.2 Why that raises `hd`

The appended closing (`src/tools/arith_derive/pass_close.rs`, `fun (asl,w) ->`) destructures the
goal as an existential of at least eight `elt`s:

```ocaml
fun (asl,w) ->
   let _,body = strip_exists w in
   let conjs = conjuncts body in
   let bt  = lhs (el 0 conjs) in
   let b2t = lhs (el 1 conjs) in
   ...
```

`MADD_PASS_CARRIES` has eight conjuncts, so subgoal 1 produces them. The zero-trip subgoal is a
single equation: `conjuncts body` has one element, and `el 1 conjs` (`el` is `hd`-based in HOL
Light) raises `Failure("hd")`, which escapes `THEN` and reverts the whole proof. The transcript's
final residual is then the top-level `ensures` goal.

### 1.3 The canonical form the checked schedules already have

The same diagnostic point (`REWRITE_TAC[VAL_WORD_BITVAL]` immediately before the store-frame
`MATCH_MP_TAC`) for the already-checked `001` and `000` shows the canonical window the closing
expects — the high word is the plain `bitval` carry and the low word keeps `2 EXP 64`:

```
(2 EXP (64 * i) * 2 EXP 64) *
(2 EXP 64 *
 bitval (2 EXP 64 <= h0 + bitval (2 EXP 64 <= val(mem … s12) + l0)) +
 val (word_add (read R14 z0) (word (bitval (2 EXP 64 <= val(mem … s12) + l0))))) +
read (memory :> bytes (word z,8 * p)) s18 + … = …
```

`035` differs in exactly two ways, both introduced by the **interleaved promotion copy**:

| `035` carrier | canonical (`000`/`001`) |
| --- | --- |
| high word `val(word_add (word_xor (read R15 z0) (read R15 z0)) (word d2))` | `d2` |
| low word `bitval (18446744073709551616 <= …)` | `bitval (2 EXP 64 <= …)` |

The schedule difference is decoded, not a register name:

```
000/016:  add; adc r14; adc r15; mov r14,r13; add rsi; cmp;          mov r15,r14; jb
035–040:  add; adc r14; mov r14,r13; adc r15; add rsi; cmp;          mov r15,r14; jb
041:      add; adc r14; adc r15;              add rsi; cmp; mov r14,r13; mov r15,r14; jb
```

In `035–040` the low-word promotion copy `mov r14,r13` sits **between** the two zero-`adc`
shifts; the copy-propagation (XCII.510) then resolves the final window through that alias and
leaves the self-`xor`/numeral forms. `000`/`016` (`adc; adc; mov`) and `041` (both copies after
the compare) do not, so they already close and their bytes must be preserved.

---

## 2. The fix (`src/tools/emit.rs`)

### 2.1 Decoded-shape gate `interleaved_shift_copy`

A new predicate selects the class-B epilogue from the decoded stream alone: the unique base-only
read-modify-write store, then the two `adc reg,0` shifts, and a pure `mov reg,reg` **strictly
between** them. It names no routine, register, task or step count.

```rust
fn interleaved_shift_copy(steps: &[derive::Step], arch: &str, value_register: &str) -> bool
```

It returns `false` for ARM, for a missing store, for a copy after both shifts (`000`/`016`), and
for a copy before the first shift. Unit tests (`xcii515_zero_trip_carrier_tests`) pin all four.

### 2.2 Zero-trip carrier re-derivation

Inside `inner_padown_close_checked_with_code_bytes`, when the outer test point is the back-edge
(`reordered_outer`, XCII.512) **and** the epilogue is the interleaved shape, the zero-trip
final-state normalisation is extended so the carrier is re-derived into the compare/back-edge
symbols before the store-frame close:

```rust
let zero_carrier_rewrite = if reordered_outer
    && x86_rmw.as_ref().is_some_and(|rmw| {
        interleaved_shift_copy(steps, decoded_arch(steps), &rmw.value_register)
    }) {
    let limb: u128 = 1 << 64;
    format!(
        "SUBGOAL_THEN `{limb} = 2 EXP 64` (fun th -> REWRITE_TAC[th]) THENL \
         [ CONV_TAC NUM_REDUCE_CONV; ALL_TAC ] THEN \
         REWRITE_TAC[ADD_CLAUSES; SUB_REFL; WORD_XOR_REFL; VAL_WORD_0; WORD_ADD_0; VAL_WORD_BITVAL]"
    )
} else {
    "REWRITE_TAC[ADD_CLAUSES; SUB_REFL]".to_string()
};
```

It replaces the fixed `REWRITE_TAC[ADD_CLAUSES; SUB_REFL]` in the `zero_body`. `WORD_XOR_REFL`
turns the simulated `word_xor x x` into `word 0`, `WORD_ADD_0`/`VAL_WORD_0` reduce
`word_add (word 0) (word d2)` to `d2` (`VAL_WORD_BITVAL` then recovers the `bitval`), and the
`2 EXP 64` numeral identity aligns the low word with the closing's `2 EXP 64`. Every term is a
generic word rewrite; the literal `18446744073709551616` is the 64-bit word base `2 EXP 64`
that the x86 store-frame template already assumes.

After this the zero-trip goal is the canonical `B·d2 + (R14 z0 + d1)` window — the same symbols
as the non-empty inner pass — and the store-frame `STORE_FRAME_CONSERVATION` matches. Removing
the pass-carry terminal from the rebuilt `035` answer now leaves **one** subgoal (the body
existential); the zero-trip no longer survives.

No kernel lemma, arithmetic term, coefficient, evidence table or frozen statement is changed; the
gate is `false` on every other schedule, so their answer text is unchanged.

---

## 3. Digest comparison

Baseline: `/tmp/sweep_xcii512.json` (the immediate pre-task state). After:
`/tmp/sweep_xcii515.json`, emitted by the rebuilt `target/debug/emit_x86`.

```
$ tools/cap.sh 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 /tmp/sweep_xcii515.json
cap.sh: group=1243182 rc=0 sampled_group_peak_rss_kb=36848 max_process_vmhwm_kb=22408
```

Comparison:

```
schedule_reordering total 50 changed 6 [35, 36, 37, 38, 39, 40]
    ac6c4c0ed89f n=27  idx=[1,3,4,…,49]         (unchanged)
    0d4fe663c902 n=14  idx=[2,17,18,19,20,21,26,27,29,30,31,32,33,34]  (unchanged)
    eb10690b25c1 n=6   idx=[35,36,37,38,39,40]  (new)
    13ceb9020acd n=3   idx=[0,16,41]            (unchanged)
instruction_substitution total 50 changed 0 []
```

Interpretation:

* **The standard `ac6c4c0ed89f` is byte-identical** (169 177 B), re-admitted below.
* **The 39 checked schedule answers are byte-identical.** They are the 27 `ac6c4c0e…` members
  and the 12 recovered members: `000`, `016` (`13ceb9020acd`) and the ten checked `0d4fe663…`
  members. None of these indices is in the changed set.
* **All 50 substitution answers are byte-identical** (`changed 0`), so the 12 xor-only answers
  are unchanged.
* **The six changed answers are exactly the interleaved promotion group** `035–040`
  (`eb10690b25c1`, 170 165 B). `000`/`016`/`041` (whose copy is not interleaved) keep their
  `13ceb9020acd` bytes.

Per-variant emit digest (`.bench/xcii515/answers_new/`):

| variant | sha256 (12) | bytes |
| --- | --- | --- |
| 000, 016, 041 | `13ceb9020acd` | 169 985 |
| 035, 036, 037, 038, 039, 040 | `eb10690b25c1` | 170 165 |
| std | `ac6c4c0ed89f` | 169 177 |
| 001, 002, …, 031 | `ac6c4c0e…` / `0d4fe663…` | unchanged |

---

## 4. Kernel verdicts

Environment before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          52          62           1          12          72
Swap:            125          69          56
```

Availability gate: `72 GiB ≥ 3 × 3 G = 9 GiB`; disk ≥ 3 G. No cap fired and no OOM line appeared
(`sampled_group_peak_rss_kb` ≤ 41 652 in every run).

Command shape (xcii474 §10.4), one process at a time, fresh workdir:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/schedule_reordering_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_NNN.o \
    --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii515/answers_new/schedule_reordering_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii515/sealed_NNN
```

| variant | answer sha (12) | kernel verdict | `cap.sh` |
| --- | --- | --- | --- |
| **035** | `eb10690b25c1` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** | `group=1243946 rc=5 peak=39528` |
| **036** | `eb10690b25c1` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** | `group=1251467 rc=5 peak=39608` |
| 037 (out of scope) | `eb10690b25c1` | not checked — `Failure("dest_eq")` (unchanged class) | `group=1289916 rc=5 peak=41652` |
| std | `ac6c4c0ed89f` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** (admitted, rc=0) | `group=1258681 rc=0 peak=39664` |
| 031 (regression) | `0d4fe663c902` | **===CLOSED=== status=checked hyp=0 frees=0 axiom_mask=1,2,3** | `group=1265930 rc=5 peak=39640` |

`035`:

```
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=81c88d2cc3e7650399ecb43300150b09f99aa05512d61a015af21dcf24135603
```

`036`:

```
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=bba252b26524eed36120f59fb3bfb997c3a1c6712ae97abc0236dd3d44951f97
```

The `rc=5` is the strict adjudicator's `ObjectMismatch` identity refusal for a non-standard
object; the **kernel** verdict is `status=checked`. The standard uses the standard object and is
admitted (`rc=0`). `037` still raises `Failure("dest_eq")` (the T11.90.15 conditional-step class,
unaffected by this carrier change) — it is out of scope and not claimed.

**Schedule coverage: 41/50 checked** (was 39/50). `037–041` remain the `dest_eq`/conditional-step
class (T11.90.15).

---

## 5. Tests, clippy, and working tree

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 905 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=1288556 rc=0 sampled_group_peak_rss_kb=142200 max_process_vmhwm_kb=136204

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
cap.sh: group=1289534 rc=0 sampled_group_peak_rss_kb=100064 max_process_vmhwm_kb=59436

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
cap.sh: group=1289765 rc=0 sampled_group_peak_rss_kb=76456 max_process_vmhwm_kb=51724
```

The `905` is the prior `901` plus the four new `xcii515_zero_trip_carrier_tests`.

`git status --short`:

```
 M src/tools/emit.rs
?? research/receipts/xcii515-zero-trip-carrier.md
```

Only `src/tools/emit.rs` (this change) and this receipt are new/changed. Kernel work directories
and answers live under the git-ignored `.bench/xcii515/`. Nothing is committed or pushed.

---

## 6. Boundary

* **The gate is a decoded shape.** It is the interleaved promotion copy between the two zero-`adc`
  shifts after the unique read-modify-write store, combined with the XCII.512 back-edge test point.
  It names no routine, task, register or step count. The copy and its source are read from the
  decoded step stream (`X86RmwFootprint`, `is_register_copy_step`).
* **The standard and the 39 checked schedules are byte-identical** (`ac6c4c0ed89f`, the 27, the
  12 recovered), and the **50 substitution answers are byte-identical** — full-sweep digest
  comparison, and the standard and `031` were re-admitted/re-checked in the kernel.
* **No claim without a checked verdict.** `035` and `036` each carry a `status=checked` kernel
  verdict with `hyp=0`, `frees=0`, `axiom_mask=1,2,3`. `037–041` are not claimed; `037` was
  re-run and remains `Failure("dest_eq")`.
* **No kernel lemma, arithmetic term, evidence/frozen table or coefficient is touched.** The
  change is a tactic-text normalisation of the zero-trip carrier, emitted only on the interleaved
  shape.
