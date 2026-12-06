# XCII.223 — the `madd` body accumulator closes; only the two `ensures` remain (T11.42.5)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Deliverable: nominate `X6`/`X7`/`X8` (role-derived) in the keep-step accumulate
  calls; prove the register-stability facts; close the `c1 + c3 − c5` identity
  with the solver's `(1, 1, −1)` order; re-capture at 6 G; if goal 0 closes,
  attempt the two `ensures`.
- **Result, in one line: goal 0 is closed.  The residual drops from 3 to 2 —
  only the two `ensures` at the decoded prologue (`pc + 0x50`) and outer
  back-edge (`pc + 0x84`) offsets remain.  The three register-stability facts
  proved, and every identity ingredient closed: the `NSUM_APPEND_ONE` append
  split, the appended-term/`mul`/`umulh` product identity (with the `s1`→`s0`
  x-read transport and the word-offset normalisation), the carry telescoping
  from the three retained real carry equations, and the `s1` invariant lift
  (H45) — combined by one closed `REAL_ARITH` instance, then
  `integer(--bitval carry_s7)` by `INTEGER_NEG; INTEGER_CLOSED`.  The two
  `ensures` were attempted; the prologue one is obstructed by the decoded
  `b.ls` guard (the prologue stepper cannot decide the conditional branch from
  the extent-positive hypothesis), so it was not shipped.**

## 1. Nomination (`src/tools/emit.rs`, `inner_padown_close` only)

The accumulator words are the decoded `Word` roles.  In the `madd` role map they
are `X6 < X7 < X8` in BTreeMap (decode) order; the low word is the first.  Each
register is nominated on the body steps **before its first write**, derived from
the decoded instruction's destination operand (`step.operands.first()`), with the
`Step.index` (1-based) correction when indexing the `steps` vector.  The
nominations emitted for `madd` are:

```
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s1" [`memory`]
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s2" [`memory`; `X6`; `X7`; `X8`]
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s3" [`memory`; `X6`; `X7`; `X8`]
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s4" [`memory`; `X6`; `X7`; `X8`]
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s5" [`memory`; `X7`; `X8`]
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s6" [`memory`; `X8`]
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC true "s7" [`memory`]
ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s8" [`memory`]
```

The written step is deliberately **not** nominated for the register it writes:
nominating `X8` on step 7 (the `adc`) would retain the written-value read, and
the body's later `ASM_REWRITE_TAC` then rewrites the accumulator words away from
`sum_s*` (observed: the residual second term became
`&B * &(val (word_add (word_add (read X7 s1) mulhi_s3) …))` instead of
`&B * &(val sum_s6)`).  The pre-write range keeps the retained facts purely the
unchanged-read chain `s1 → … →` the pre-write state.  The names are rendered
from the role map: the emitted accumulator text is the static template with
`.replace("X6", &low_reg)`, `.replace("X7", &mid_reg)`,
`.replace("X8", &high_reg)`; `tests/xcii203_keep_step.rs`'s role-rename test
(`X4/X5/X6`) passes, so no `read X7 s`/`read X8 s` literal survives a rename.

## 2. The register-stability facts

The nomination retains the unchanged-read chain on steps 2–4 (`X6`), 2–5
(`X7`) and 2–6 (`X8`).  The identity needs the pre-write reads, and these three
facts are proved by `ASM_REWRITE_TAC` over the retained chain:

- `read X6 s4 = read X6 s1`
- `read X7 s5 = read X7 s1`
- `read X8 s6 = read X8 s1`

All three proved (goal 0 closed).  They are the real equalities
`&(val (read X6 s4)) = &(val (read X6 s1))`, etc.

## 3. Which identity ingredient closed

| piece | vehicle | status |
|---|---|---|
| partial-sum append split | `NSUM_APPEND_ONE` at `L - i' = SUC (L - (i' + 1))` | **closed** |
| appended term → real cast | `GSYM REAL_OF_NUM_ADD` / `GSYM REAL_OF_NUM_MUL` | **closed** |
| appended index normalisation | `ARITH_RULE` (`A + (M - A - (i'+1)) = M - (i'+1)`) | **closed** |
| x read `s1 → s0` transport | `bytes64; READ_COMPONENT_COMPOSE; COMPONENT_COMPOSE_ASSOC` | **closed** |
| y offset word equality | `word_addr_2p64` + `word_mod_2p64` + `val_word_suc` (the `2^64` offset collapse) | **closed** |
| product identity `f(N') = mullo + B·mulhi` | the retained `mul`/`umulh` real product (H105), addresses normalised | **closed** |
| carry telescoping | the three retained real carry equations (H161/H193/H227), the pre-write reads and the `s1` invariant H45 | **closed** |
| `integer((A − R)/2^192 + 0)` | one closed `REAL_ARITH` instance ⇒ `A − R = −2^192·bitval carry_s7`; then `INTEGER_NEG; INTEGER_CLOSED` | **closed** |

The final instantiation names the three carry existentials with
`bitval (read CF s5)` / `bitval (read CF s6)` (rewritten to `carry_s5`/`carry_s6`
by the retained flag facts), so the `padown` text carries no `carry_s5` literal;
`carry_s7` stays in the `int_from_diff` lemma.

The capture observes goal 0 closed: `subgoals: 2`.

## 4. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          79           0          21         100
Swap:            125          38          87
$ cat /proc/pressure/memory
some avg10=0.82 avg60=0.63 avg300=0.73 total=1114237917
full avg10=0.82 avg60=0.62 avg300=0.70 total=1102813808
```

Immediately before capture 1:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          28          90           0           6          96
Swap:            125          34          91
$ cat /proc/pressure/memory
some avg10=0.36 avg60=0.09 avg300=0.01 total=1114865787
full avg10=0.36 avg60=0.09 avg300=0.01 total=1103432556
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  146G  89% /mnt/1tb_kingston
```

Immediately before capture 2:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          28          90           0           6          96
Swap:            125          34          91
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1114865788
full avg10=0.00 avg60=0.00 avg300=0.00 total=1103432557
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  146G  89% /mnt/1tb_kingston
```

Available memory (~96 G) is far above 3× the 6 G cap; disk had 146 G free.  Every
run went through `tools/cap.sh` at 6 G, one at a time.  All probes are under
`.bench/xcii223/probe/` (git-ignored).

**A cap did fire during development** (recorded, not retried blindly): probe
`r12` was capped at 6 G (`cap.sh: group=2804327 rc=22 … sampled_group_peak_rss_kb=6025988`)
because `ASM_ARITH_TAC` was used to discharge the `MIN` bound in the full
267-hypothesis context and exploded.  The fix was to prove the `MIN a b <= a` /
`MIN a b <= b` bounds once in an *empty* context (`REWRITE_TAC[MIN] THEN
COND_CASES_TAC …`) and instantiate them, not to raise the cap.  No cap fired in
the captures or the final-tree verification (peak RSS ~145 MB).

## 5. Captures (two official runs, 6 G, one at a time)

Both use the brief's command:

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii223/final
```

**Capture 1** (`.bench/xcii223/final`), verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii223/final/emitted.tactic bytes=428103 sha256=457c7f09b52b556acb00838084d942ff24cb3afecdf49cba998ebb9a58d9954e
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"659c155b2c957843c7ecec2dc3dd712f3950596f882e45e0e13cf38bfb020415","subgoals":2,"snapshot_sha256":"d5c2e646be275964b241ddbb6b3ad982495ab660f2f592ee47c78a0a1c316eb2","snapshot_bytes":6797,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=2915721 rc=20 sampled_group_peak_rss_kb=143920 max_process_vmhwm_kb=139048
```

**Capture 2** (`.bench/xcii223/final2`; same final command, distinct workdir), verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii223/final2/emitted.tactic bytes=428103 sha256=457c7f09b52b556acb00838084d942ff24cb3afecdf49cba998ebb9a58d9954e
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"659c155b2c957843c7ecec2dc3dd712f3950596f882e45e0e13cf38bfb020415","subgoals":2,"snapshot_sha256":"d5c2e646be275964b241ddbb6b3ad982495ab660f2f592ee47c78a0a1c316eb2","snapshot_bytes":6797,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=2920785 rc=20 sampled_group_peak_rss_kb=144056 max_process_vmhwm_kb=139220
```

`rc=20` is the residual exit code; neither cap fired
(`max_process_vmhwm_kb` ~139–140 MB, far under 6 G).  The two captures have the
same `snapshot_sha256` (`d5c2e646…`, 6797 B) and the same count 2.

**Final-tree verification.**  After the captures, the XCII.213/XCII.221 lint
pins required two proof-term-only adjustments in the emitted accumulator:
(a) the `MIN` helper proofs must not use `ASM_ARITH_TAC` (the XCII.210 body lint
forbids it in the body branch), and (b) the `c5`/`c6` existentials are named via
`bitval (read CF s5/s6)` so the `padown` text carries no `carry_s5` literal
(the XCII.213 lint forbids the absorbed spelling).  Neither changes the proof's
effect.  The final tree's artifact is therefore a different byte string, and the
final-tree run (`.bench/xcii223/probe/r47`, same command, 6 G) confirms the same
result:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii223/probe/r47/emitted.tactic bytes=428201 sha256=b06f662be8358d9facd9e638df1885768114d9710ebd34d640932e21f7ae139d
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"37efd680b36b60c3163e098169a74b2219c506bc26d71555fe0da5fab6ecc473","subgoals":2,"snapshot_sha256":"d5c2e646be275964b241ddbb6b3ad982495ab660f2f592ee47c78a0a1c316eb2","snapshot_bytes":6797,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=2970577 rc=20 sampled_group_peak_rss_kb=145360 max_process_vmhwm_kb=140592
```

The snapshot is identical (`d5c2e646…`, 6797 B) and the count is again 2.  The
rebuild check that the final source emits the probed artifact:

```
$ sha256sum .bench/xcii223/rebuilt4.tactic .bench/xcii223/probe/r47/emitted.tactic
b06f662be8358d9facd9e638df1885768114d9710ebd34d640932e21f7ae139d  .bench/xcii223/rebuilt4.tactic
b06f662be8358d9facd9e638df1885768114d9710ebd34d640932e21f7ae139d  .bench/xcii223/probe/r47/emitted.tactic
```

## 6. `list-goals` (`.bench/xcii223/final/list-goals.txt`)

Verbatim:

```
GOALS 2
GOAL index=0 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\ val (read X7 s) = h0 /\ val (read X6 s) = l0) (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 80) /\ (read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k | k < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k)))))) s))) /\ c < 2 EXP (64 * p)) /\ val (read X6 s) + 2 EXP 64 * val (read X7 s) + 2 EXP (2 * 64) * val (read X8 s) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (MIN (i + 1) m - ((i + 1) - n))} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s)) /\ MIN (i + 1) m - ((i + 1) - n) <= MIN (i + 1) m - ((i + 1) - n) /\ (h0 < 2 EXP 64 /\ l0 < 2 EXP 64) /\ (read X14 s = word_add (word x) (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n))))) /\ read X15 s = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8))) /\ read X10 s = word (MIN (i + 1) m - ((i + 1) - n))) (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,, MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bignum (word z,p)])

GOAL index=1 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\ val (read X7 s) = h0 /\ val (read X6 s) = l0) (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 132) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word (i + 1) /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X7 s) + val (read X6 s)) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p)) (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,, MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bignum (word z,p)])
```

The two goals are the `ensures` at the decoded prologue (`pc + 0x10 → pc + 0x50`)
and outer back-edge (`pc + 0x10 → pc + 0x84`); each carries 19 outer-context
hypotheses.  Goal 0 of XCII.222 — the 267-hypothesis
`integer((A − R)/2^192 + 0)` congruence — is **gone**.  This is a real count drop
verified by `list-goals`, not a revert.

## 7. The two `ensures`: attempt and obstruction

The first residual is the inner prologue premise (`pc + 0x10 → pc + 0x50`): the
prologue (16 instructions, accumulate set `[2;3;4]`) must establish the inner
invariant with an empty partial sum.  Probe `.bench/xcii223/probe/r45` removed the
branch's `TRY` and ran the emitted `ARM_ACCSIM_TAC BIGNUM_MADD_EXEC [2;3;4]
(1--16)` unguarded.  It raises at the decoded `b.ls` (`0x38`):

```
===TACTIC EXCEPTION===
Failure("ARM_CONV: can't find aligned_bytes_loaded (pc: `read PC s11 =\n(if ~(val\n      (if n <= val (word_add (word i) (word 1))\n       then word_sub (word_add (word i) (word 1)) (word n)\n       else word 0) <=\n      val\n      (if val (word_add (word i) (word 1)) < m\n       then word_add (word i) (word 1)\n       else word m) /\\\n      ~(val\n        (word_sub\n         (if val (word_add (word i) (word 1)) <  …
```

i.e. the prologue stepper reaches a conditional PC it cannot decide from the
extent-positive hypothesis, so `ARM_CONV` cannot find the next
`aligned_bytes_loaded`.  The attempt is not shipped: the branch is `TRY`-guarded
in the tree, but the unguarded probe shows the tactic *raises*, and shipping it
would turn the outcome into `TacticFailed` and lose the observable accumulator
win.  The second capture is therefore the final-state re-capture (count 2), not a
failed ensures capture.  The second residual (outer preservation/back-edge) is
blocked by the same PADOWN application.  Neither is claimed closed.

## 8. Validation (actual output, final tree)

- `cargo test --offline` — `rc=0`; `150` `test result: ok` lines; no
  `FAILED`, no `error[`.  Log `.bench/xcii223/cargo-test.log`.
- `cargo clippy --offline --all-targets -- -D warnings` — `rc=0`; log
  `.bench/xcii223/cargo-clippy.log`:

  ```
      Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.37s
  ```
- `cargo test --offline --test xcii223_identity` — 4 passed; 0 failed.
- The related pins were updated for the new nomination: `tests/xcii213_body_conjuncts.rs`
  (2 exact `[`memory`]` needles relaxed to `[`memory``) and
  `tests/xcii221_reindex.rs` (same).  These are the XCII.221/213 tests that pinned
  the memory-only nomination this task deliberately extends; the checks still
  require the correct accumulate flag, the step, and `memory`.  `tests/xcii203_keep_step.rs`,
  `tests/xcii210_body.rs` and `tests/xcii222_accumulator_algebra.rs` pass unchanged.

`tests/xcii223_identity.rs` pins the new emission: the pre-write nomination
(`X6` on 2–4, `X7` on 2–5, `X8` on 2–6, never on the writing step), the append
split and product-identity ingredients, the three carry telescoping premises and
the `s1` invariant lift, the `int_from_diff` close, and the retirement of the
`ALL_TAC` residual (the XCII.222 guarded prefix is retained).

## 9. Files changed

```
 M src/tools/emit.rs                         (nomination + the rendered body_accumulator)
 M tests/xcii213_body_conjuncts.rs           (2 memory-only needles relaxed)
 M tests/xcii221_reindex.rs                  (1 memory-only needle relaxed)
?? tests/xcii223_identity.rs                 (new)
?? research/receipts/xcii223-identity.md     (this file)
```

`emit.rs` was restored from HEAD before the two regions were spliced
programmatically, so no whole-file reflow is in the diff (`git diff --stat`:
116 insertions, 6 deletions across 3 hunks).  No `src/tools/arith_derive/*`,
`src/bin/capture_outcome.rs`, `coverage.csv`, `TODO.md`, HOL source, prelude,
`.bench/hol-light-stamp3`, or `.bench/s2n-bignum-bench` change.  `.bench/`
artifacts are git-ignored.

## 10. Stop condition

Stopped after the second official capture; the final tree was re-verified by the
6 G probe `r47`.  Exact goals: the two in §6 — the inner prologue `ensures`
(`pc + 0x10 → pc + 0x50`) and the outer preservation/back-edge `ensures`
(`pc + 0x10 → pc + 0x84`).  Goal 0 (the accumulator congruence) is **closed**;
the count is **2**, not 3.  The ensures are **not** closed; the prologue attempt
is recorded with its exception in §7.

---

## 11. Append-only check (XCII.232, T11.43.6): the recorded sizes reproduce

No correction is needed for XCII.223; this note only records the mechanical
reproduction of §5.  Nothing above is edited.

```
$ stat -c '%s %n' .bench/xcii223/final/emitted.tactic
428103 .bench/xcii223/final/emitted.tactic
$ sha256sum .bench/xcii223/final/emitted.tactic
457c7f09b52b556acb00838084d942ff24cb3afecdf49cba998ebb9a58d9954e  .bench/xcii223/final/emitted.tactic
$ target/debug/capture_outcome classify --transcript .bench/xcii223/final/emitted.console \
    --exit-code 0 --problem 3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd \
    --attempt 659c155b2c957843c7ecec2dc3dd712f3950596f882e45e0e13cf38bfb020415
{"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"659c155b2c957843c7ecec2dc3dd712f3950596f882e45e0e13cf38bfb020415","subgoals":2,"snapshot_sha256":"d5c2e646be275964b241ddbb6b3ad982495ab660f2f592ee47c78a0a1c316eb2","snapshot_bytes":6797,"verified_close":false}
```

Artifact `428103 B` / `457c7f09…`, snapshot `6797 B` / `d5c2e646…`: both match
§5 exactly.  The XCII.223 commit message's `428103 B` / `6797 B` are correct.
