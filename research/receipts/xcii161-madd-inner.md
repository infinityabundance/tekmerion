# XCII.161 — the inner `P*` bundle is decomposed, not closed (T11.29.6 / T11.26.1)

**Status: the inner `ENSURES_WHILE_PADOWN_TAC` antecedent is now applied with the
zero-trip split and a decoded simulation per ensure. Two of its five conjuncts
close in the sealed kernel — the side condition `0 < N_i` and the inner back
edge. The four remaining subgoals are the initial ensure (blocked at the decoded
`b.ls` by `ARM_CONV`), the body (a three-conjunct residual that is exactly the
`nsum`-append + accumulator algebra), the exit (the store is refused as a
self-modification update, and its target still needs the outer relation the
invariant does not carry), and the zero-trip pass (left as a named residual).
The close does not reach 0, so the evaluator is **not run** and no judge `OK` is
claimed; both `madd` rows stay `superseded`, the ledger is untouched at 253, and
the six published anchors are byte-identical.**

---

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g                        # before the captures
               total        used        free      shared  buff/cache   available
Mem:             125          85          34           0           6          39
Swap:            125         124           1

$ free -g                        # after the captures / final verification
               total        used        free      shared  buff/cache   available
Mem:             125          89          28           1           8          35

$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  148G  89% /mnt/1tb_kingston
```

Cap = `min(12G, available/3)` = **12G** (39G available at the start). Emission
and each anchor used 4G; every HOL capture ran through `tools/cap.sh` at 12G,
one proof at a time, no network, reusing the stamped kernel
`.bench/hol-light-stamp3` and the approved prelude `.bench/xcii34/gen` with no
rebuild. `.bench/` is git-ignored.

---

## 2. What changed (generated, not a template)

`src/tools/emit.rs` gains one generic helper, `inner_padown_close`, and
`assemble_madd_candidate` now passes it the decoded
`arith_derive::BodyDecomposition`. The helper renders, from the decoded ranges
and accumulate set, a split on `N_i = 0` and a simulation per ensure:

- prologue `pc+0x10 → pc+0x50`, `{prologue_len}` steps, decoded accumulate set;
- inner body `pc+0x50 → pc+0x70`, `{body_len}` steps, decoded accumulate set
  `[3;5;6;7]` (mul, adds, adcs, adc);
- back edge: the decoded `b.ne`, one step;
- exit: the `b.ne` not taken plus the epilogue, `{exit_len}` steps.

Every offset, count and set is read from `BodyDecomposition`; no routine name or
theorem participates. Each ensure is wrapped in `TRY` so a residual is reported
rather than swallowed. The emitted close (from the artifact) is:

```
(* XCII.161: split the zero-trip pass (N_i = 0) from the inner PADOWN rule *)
ASM_CASES_TAC `(MIN (i + 1) m) - ((i + 1) - n):num = 0` THENL
 [ (* zero-trip: the decoded b.ls skips the inner loop; the epilogue stores;
      left as a named residual *) ALL_TAC;
   ENSURES_WHILE_PADOWN_TAC `(MIN (i + 1) m) - ((i + 1) - n):num` `0`
     `pc + 0x50` `pc + 0x70`
     `\p:num s. ((<accumulator relation at progress p>) /\ (read X10 s = word p))
                /\ (read ZF s <=> p = 0)` THEN
   REPEAT CONJ_TAC THENL
    [ TRY (ASM_ARITH_TAC);                                       (* (side) 0 < N *)
      TRY (ARM_ACCSIM_TAC BIGNUM_MADD_EXEC [2;3] (1--16) THEN     (* (initial) *)
           ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; ADD_CLAUSES; MULT_CLAUSES]);
      TRY (X_GEN_TAC `i':num` THEN STRIP_TAC THEN VAL_INT64_TAC `i':num` THEN
           ARM_ACCSIM_TAC BIGNUM_MADD_EXEC [3;5;6;7] (1--8) THEN    (* (body) *)
           ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; SUB_REFL; ADD_CLAUSES; MULT_CLAUSES] THEN
           ASM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH]);
      TRY (X_GEN_TAC `i':num` THEN STRIP_TAC THEN VAL_INT64_TAC `i':num` THEN
           ARM_SIM_TAC BIGNUM_MADD_EXEC (1--1) THEN ASM_REWRITE_TAC[]);  (* (back) *)
      TRY (ARM_SIM_TAC BIGNUM_MADD_EXEC (1--5) THEN                 (* (exit) *)
           REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP; LOWDIGITS_CLAUSES] THEN
           ASM_REWRITE_TAC[LOWDIGITS_CLAUSES; ADD_CLAUSES]) ] ]
```

The PADOWN antecedent is no longer one opaque subgoal. Two conjuncts close; the
rest are named precisely (below).

---

## 3. The emitted artifact and the real residual

```
$ ../../target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .../answer.txt
ROUTE_REASON reason=madd-answer bytes=10979 count=p outer_head=pc + 0x10
             outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=10979 ...
$ sha256sum .../answer.txt
f6f0b2326f933169e6c453da752095d17b7f2d02ea32b6c044fa3fc79252bb32  378194 bytes
```

The bare generated tactic is 10979 bytes; the inlined answer is 378194 bytes
(the difference is the XCII.160 lemma library). The sealed capture against the
stamped kernel + genuine prelude, using the emitted artifact and no external
lemma file:

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii161/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 12G --timeout 1800 --workdir .bench/xcii161/capture_final
emitted tactic: .../emitted.tactic bytes=378194 sha256=f6f0b232...
=== capture exit rc=0 ===
===RESIDUAL===
4 subgoals (4 total)
EMITTED_SUBGOALS=4
```

### 3.1 Per-ensure outcome

| ensure | tactic | outcome |
|---|---|---|
| side `0 < N_i` | `TRY (ASM_ARITH_TAC)` in the `~(N_i = 0)` branch | **closed** |
| back edge `(pc+112, P i /\ Q i) → (pc+80, P i)` | `ARM_SIM_TAC EXEC (1--1)` | **closed** |
| initial `(pc+16, outer inv i) → (pc+80, inv at N_i)` | `ARM_ACCSIM_TAC EXEC [2;3] (1--16)` | **open** — `ARM_CONV` branch wall |
| body `(pc+80, inv (i'+1)) → (pc+112, inv i' /\ ZF)` | `ARM_ACCSIM_TAC EXEC [3;5;6;7] (1--8)` | **open** — 3-conjunct algebra |
| exit `(pc+112, inv 0 /\ ZF) → (pc+132, outer inv (i+1))` | `ARM_SIM_TAC EXEC (1--5)` | **open** — store refused; needs the outer relation |
| zero-trip `(pc+16, outer inv i) → (pc+132, outer inv (i+1))` under `N_i = 0` | `ALL_TAC` | **open** — named residual |

### 3.2 Initial ensure — exact exception

Run with the initial tactic not wrapped in `TRY` (`.bench/xcii161/capture_close1`),
the simulation runs cleanly to `s10` (the `subs x10,x12,x11` at `pc+0x34`) and
then the pinned `b.ls` at `pc+0x38` cannot be resolved, because after stepping
the conditional the next decode sees a conditional PC rather than `word X`:

```
===TACTIC EXCEPTION===
Failure("ARM_CONV: can't find aligned_bytes_loaded (pc: `read PC s11 =
(if ~(val (if n <= val (word_add (word i) (word 1)) then
             word_sub (word_add (word i) (word 1)) (word n) else word 0)
       <= val (if val (word_add (word i) (word 1)) < m then
               word_add (word i) (word 1) else word m) /\
       ~(val (word_sub (if val (word_add (word i) (word 1)) < m then
                          word_add (word i) (word 1) else word m)
                        (if n <= val (word_add (word i) (word 1)) then
                           word_sub (word_add (word i) (word 1)) (word n) else word 0))
         = 0))
  then word (pc + 116) else word (pc + 60))`)")
```

The empty-sum and accumulator facts at the initial head are not the obstruction;
the guard `N_i ≠ 0` is a `num` fact about `MIN`/`-`, and the register value at
`s10` is a word expression. Linking them (`val(word_sub (word x12) (word x11)) >
0` from `N_i > 0`) is the outstanding step. Note also that the decoded prologue
accumulate set renders as `[2;3]`, not `[2;3;4]`: the top word
`adc x8,xzr,xzr` (`pc+0x1c`) is filtered by `derive::is_self_carry_materialisation`,
so a true initial close must either include it or account for the top carry word
separately. This is recorded, not fixed here.

### 3.3 Body ensure — exact residual

The body simulation runs all eight steps (states `s0..s8`) and leaves one goal,
the post-body invariant in three conjuncts (verbatim; `2 EXP 64 =
18446744073709551616`, `2 EXP 128 = 340282366920938463463374607431768211456`):

```
`val (read X6 s8) +
 18446744073709551616 * val (read X7 s8) +
 340282366920938463463374607431768211456 * val (read X8 s8) =
 18446744073709551616 * h0 +
 l0 +
 val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. val (read (memory :> bytes64
            (word_add (word x) (word (8 * ((i + 1) - n + j))))) s8) *
      val (read (memory :> bytes64
            (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s8)) /\
 word_sub (word (i' + 1)) (word 1) = word i' /\
 ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)`
```

The first conjunct is the real step: the accumulator at `s8` must be identified
with the entry accumulator plus the appended product, and the prefix sum
`{j | j < N_i - i'}` split as `{j | j < N_i - (i'+1)}` plus the term at
`j = N_i - (i'+1)` (the machine's `x[(i+1)-n+j]·y[i-((i+1)-n+j)]`, computed by
the decoded `mul`/`umulh`/`adds`/`adcs`/`adc`). That is the `ACCUMULATE_MUL`/
`ACCUMULATE_ADC` value window plus the `nsum` append, i.e. missing algebra, not
plumbing. The other two conjuncts are pure word arithmetic.

### 3.4 Exit ensure — exact exception

Run with the exit tactic not wrapped in `TRY` (`.bench/xcii161/capture_close3`),
the `str x6,[x1,x9,lsl#3]` cannot be shown not to modify the program code:

```
===TACTIC EXCEPTION===
Failure("could not prove that updates will not modify the program code")
```

The invariant frame gives `ALL (nonoverlapping (word z,8 * p)) [word pc,148; …]`,
but the store region is the sub-block `(word z + 8*i, 8)` and the driver does not
derive the sub-region fact from `i < p`. Independently, the exit's *target* is the
outer invariant at `i+1`, whose additive relation is **not carried by `P`/`Q`**
(the inner invariant only carries the accumulator relation and `X10`), so even a
successful simulation cannot derive the outer `nsum` recurrence without threading
the outer relation through the inner invariant. Both are named in the residual.

### 3.5 Zero-trip ensure

With `N_i = 0` in the assumptions the remaining goal is the full
`ensures arm (pc+16, outer inv i) (pc+132, outer inv (i+1)) M`; the decoded
`b.ls` at `pc+0x38` is taken straight to `pc+0x74` and the epilogue stores the
low limb. It is deliberately left as a named residual, not simulated.

---

## 4. Six anchors byte-identical

Re-emitted by the live identity check (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY` = the six ids), asserted against
`research/receipts/xcii22-provenance-audit.json`:

```
$ sha256sum .bench/xcii161/anchors/*.txt                          bytes
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add          376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub          376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add          372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub          376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows  373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows  377206
```

All six match the published identities exactly.

---

## 5. Tests, clippy, ledger

```
$ tools/cap.sh --timeout 3000 12G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
104 suites, 0 `FAILED` lines, rc=0
cap.sh: group=3518797 rc=0 sampled_group_peak_rss_kb=2607456 max_process_vmhwm_kb=1391628

$ tools/cap.sh --timeout 1800 12G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo clippy \
    --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.73s
clippy rc=0

$ tools/cap.sh --timeout 600 12G -- cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`axis_a_ledger` still asserts exactly **253** `official_accepted` rows; the ledger
and aggregates are untouched. `tests/tools_derive.rs:the_emitted_accumulate_set_equals_the_decoded_set`
still passes (the inner set is `[3;5;6;7]`); the emitter carries no `fn madd_` and
no `BIGNUM_MADD` literal (the helper is generic).

---

## 6. Diff

```
$ git --no-pager diff --stat
 src/tools/emit.rs | 95 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
 1 file changed, 93 insertions(+), 2 deletions(-)
```

Only `src/tools/emit.rs` changes: the new generic `inner_padown_close`, its call
with the decoded decomposition, and the extra parameter on
`assemble_madd_candidate`. No ledger, `REPORT.md`, `.bench`, evaluator script,
object, tag or README is touched; no `.o` is committed.

---

## 7. What this does **not** prove

- **The inner `P*` bundle is not closed.** Two of five conjuncts close; four
  subgoals remain. The evaluator is not run, no judge `OK`, no `PROFILE`; both
  `madd` rows stay `superseded`, ledger 253.
- **The initial ensure is blocked at the decoded `b.ls`.** Resolving the symbolic
  branch against `N_i > 0` is the next step; the decoded prologue accumulate set
  also omits the `adc x8,xzr,xzr` top word (`[2;3]` vs the hand-set `[2;3;4]`).
- **The body residual is missing algebra.** The accumulator congruence and the
  one-term `nsum` append are not discharged.
- **The exit needs the outer relation in the invariant**, and its store needs the
  sub-region non-overlap fact; neither is a simulation step.
- **Scope.** ARM `madd`, base `B = 2^64`. x86 `madd` (T11.26.2) and family reuse
  (T11.27.7) are untouched.

---

## 8. Reproduce

```
$ free -g
$ tools/cap.sh --timeout 1200 12G -- cargo build --offline --bin emit
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii161/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii161/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
$ cd ../..
$ sha256sum .bench/xcii161/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
    # f6f0b232…  378194 bytes
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii161/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 12G --timeout 1800 --workdir .bench/xcii161/capture_final
    # EMITTED_SUBGOALS=4
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii161/anchors.txt \
    TEKMERION_XCII30_DUMP=.bench/xcii161/anchors \
    cargo test --offline --test xcii30_identity live_answers_match_the_audit_identities
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts (`.bench/xcii161/**`) are git-ignored.
