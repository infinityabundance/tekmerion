# XCII.552 — The plain Montgomery-reduction (`demont`) constructor

Task: **T11.94.3**. This receipt records a general constructor for the eight
sealed `montgomery_reduction` targets (4 ARM `demont_*`, 4 x86 `demont*`), the
single end-to-end kernel result it produced, its non-regression evidence, and
the exact boundary of what is and is not closed.

Files written: `src/tools/emit.rs` (the constructor + one unit test), this
receipt. Nothing else was modified; `tools/conservation_check.ml`,
`tools/montredc_check.ml`, `research/sealed/**` inputs, `Cargo.*`,
`.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**` and `proofs/**` were not
touched. `git status --short` at the end of the task:

```
 M src/tools/emit.rs
?? research/receipts/xcii552-montgomery-constructor.md
```

(`.bench/xcii552/**` is git-ignored scratch for the captures; it is not part of
the change.)

base=staging  commit not created  branch not switched

## 1. What was built

`src/tools/emit.rs` gains a typed constructor for
`ConstructiveShape::MontgomeryReduction { modulus, operand, factor }`:

* `MontReductionPlan` — the decoded plan: `arch`, `modulus`, `operand`,
  `factor_bits`, `limbs`, `executed`, `input_pointer`, `input_digits`.
* `plan_mont_reduction` — decodes the plan from the object + shape:
  * `limbs` from the parsed non-overlap result span (`(z,8 * 4)` → 4);
  * `factor_bits` from the shape's `2 EXP f` (a variable `2 EXP (64 * val k)`
    is refused);
  * requires `factor_bits = 64 * limbs`;
  * `executed = (exit - entry) / 4` on ARM (the return offset is an instruction
    boundary) and the count of instructions with `address < exit` on x86;
  * requires the instruction at the exit to be `ret` and every performed
    instruction to be non-branching.  A loop (a back-edge) is a **different
    decoded structure** and is refused by name — the plan is keyed on the
    decoded structure, never on the task id.
* `mont_reduction_tactic` — emits the kernel-checked simulation core and the
  arithmetic close (below).
* `build_mont_reduction_arm` / `build_mont_reduction_x86` — resolve the object
  (`policy.check_object`), build the plan, parse the spec, and return the
  `ArmInfo`/`X86Info`.

Both `build_arm_with_spec` and `build_x86_with_spec` dispatch to the constructor
**only** when `detect_constructive_shape` returns `MontgomeryReduction`; every
other constructive shape keeps the existing typed refusal.  This is why the
change cannot move any existing answer byte.

## 2. The decoded mapping (ARM p256, the target checked here)

Object `arm/p256/bignum_demont_p256.o` (sha256
`0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808`, the sealed
manifest digest).  Query sha256
`03917cf54006c80d628827777c3d3faea3adad709789579b0466bf454aab668f` (also the
sealed digest).  Both were supplied with `--object`/`--query`; the emitter read
neither a task-specific proof nor a specification path.

The decoded slice is **straight-line**, 37 instructions over `0x94` bytes, exit
at `0x90` (the `ret`), so `executed = 0x90/4 = 36`:

| decoded steps | role |
|---|---|
| 1–2 `ldp` | load the four input limbs into `X2..X5` |
| 3–34 (4 × 8: `lsl`/`subs`/`lsr`/`sbc`/`adds`/`adcs`/`adcs`/`adc`) | one per-limb rotate of the accumulator |
| 35–36 `stp` | store the four result limbs |
| 37 `ret` at `0x90` | not simulated (`executed = 36`) |

For the other ARM fixed-modulus targets the same rule gives
`p256k1: span 0x68, exit 0x64, executed 25`; `p521: span 0x58, exit 0x54,
executed 21`; `sm2: exit 0x90, executed 36`.  Those match the hand proofs'
`ARM_ACCSTEPS_TAC`/`ARM_STEPS_TAC` ranges exactly, but only p256 is kernel-checked
in this task (§4, §6).

## 3. The tactic

The emitted tactic (raw `--mode partial`, 1681 bytes, sha256
`f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638`):

```
MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`; `a:num`; `pc:num`] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
ENSURES_INIT_TAC "s0" THEN
BIGNUM_DIGITIZE_TAC "x_" `bignum_from_memory (x,4) s0` THEN
ARM_ACCSTEPS_TAC BIGNUM_DEMONT_P256_EXEC (1--36) (1--36) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN DISCH_TAC THEN
CONV_TAC(LAND_CONV BIGNUM_EXPAND_CONV) THEN ASM_REWRITE_TAC[] THEN
MATCH_MP_TAC(TAUT `((2 EXP 256 * t <= (2 EXP 256 - 1) * p_256 + a /\
(2 EXP 256 * t == a) (mod p_256) ==> t = (inverse_mod p_256 (2 EXP 256) * a) MOD p_256) /\
2 EXP 256 * t <= (2 EXP 256 - 1) * p_256 + a /\
(2 EXP 256 * t == a) (mod p_256) ==> t = (inverse_mod p_256 (2 EXP 256) * a) MOD p_256)`) THEN
CONJ_TAC THENL
[STRIP_TAC THEN CONV_TAC SYM_CONV THEN REWRITE_TAC[MOD_UNIQUE] THEN
CONJ_TAC THENL
[FIRST_X_ASSUM(MP_TAC o GEN_REWRITE_RULE I [GSYM NOT_LT]) THEN
UNDISCH_TAC `a < p_256` THEN REWRITE_TAC[p_256] THEN ARITH_TAC;
FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP(NUMBER_RULE
`(e * t == a) (mod p)
==> (e * i == 1) (mod p) ==> (i * a == t) (mod p)`)) THEN
REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN
REWRITE_TAC[p_256] THEN CONV_TAC NUM_REDUCE_CONV];
ALL_TAC] THEN
EXPAND_TAC "a" THEN
REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES; p_256] THEN
CONV_TAC(ONCE_DEPTH_CONV REAL_RAT_EQ_CONV) THEN REWRITE_TAC[] THEN
ONCE_REWRITE_TAC[REAL_ARITH `a:real <= b + c <=> a - c <= b`] THEN
CONV_TAC NUM_REDUCE_CONV THEN
ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
CONJ_TAC THENL [BOUNDER_TAC[]; REAL_INTEGER_TAC]
```

Every token above is either fixed (`C_ARGUMENTS`, `ARM_ACCSTEPS_TAC`, …) or read
from the decoded plan/shape (`exec`, `1--36`, `4`, `2 EXP 256`, `p_256`, `a`).
The `(1--36)` accumulator range marks every performed step; marking a
non-arithmetic step is inert because `ARM_*ACCSTEP_TAC` wraps
`ACCUMULATE_ARITH_TAC` in `TRY` (prelude, `ARM_VACCSTEP_TAC`).

The hand proof wraps its bound/congruence antecedent in `MATCH_MP_TAC(MESON[...])`.
The constructor emits the **propositional tautology of the same implication**
under `TAUT` instead, so the emitted answer contains **no `MESON`**
(`grep -c MESON` = 0 on both the raw tactic and the `--mode answer` artefact).

## 4. The kernel result (one target)

The sealed query/object were copied from `research/sealed/population2/queries/`
and the staged `.bench/s2n-bignum/arm/p256/` object.  Resources before the run:
`free -g` `Mem: 125 26 93 … available 97` (≥ 3× the 3 G cap); disk 58 G free
(≥ 5 G).  One HOL process at a time; the run cap was 3 G, timeout 600 s.

The tactic was applied on the stamped kernel (`ARM_MK_EXEC_RULE` over
`define_from_elf` of the sealed object, `x25_prelude_arm` + `x25_defs`), which
defines `p_256` and `inverse_mod`.  Verbatim tail of the verdict run:

```
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P256_CORRECT hyp=0 frees=0 axiom_mask=1,2,3
===END===
cap.sh: group=1896130 rc=0 sampled_group_peak_rss_kb=187396 max_process_vmhwm_kb=187396
```

So: **`===CLOSED===`, `status=checked`, `hyp=0`, `frees=0`,
`axiom_mask=1,2,3`** (the standard `[ETA_AX; SELECT_AX; INFINITY_AX]` mask).

Exactness note.  The standard capture driver was also run once in the same
manner and closed the goal, but it prints no `===VERDICT===` line, so its own
typed adjudicator labels it `Residual` even with an empty goal stack:

```
===RESIDUAL===
===CLOSED===
===END===
EMITTED_SUBGOALS=0
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":0,"verified_close":false}
cap.sh: group=1894675 rc=0 sampled_group_peak_rss_kb=187992 max_process_vmhwm_kb=187992
```

That run is the proof attempt (it closed at 0 subgoals).  The verdict run above
is a deterministic read-out of `stamp_of`/`hyp`/`frees` on the **same emitted
tactic**, not a re-search and not a retry of a failed attempt; there was no
failed run to retry.  No second target was attempted.

## 5. Non-regression

Proof that the change moves no existing answer.  The pre-change emitter is the
`target/release/{emit,emit_x86}` pair built before this task's edits; it still
refuses the demont target (`… no constructor is registered`) and produces the
golden madd answer, which is the control.

* **Standard x86 madd.** `emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT
  --mode answer` gives `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
  **169177 B**, from both the pre-change release binary and the post-change
  debug binary.
* **The 100 development sweep answers.** The 50 `schedule_reordering` + 50
  `instruction_substitution` xcii464 variants were re-emitted with the
  pre-change release emitter and with the post-change debug emitter and compared
  byte-for-byte:

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```

  (The `.bench/xcii500/{answer,base}` trees are older baselines that predate the
  current emitter; the comparison that establishes *non-regression of this
  change* is pre-change emitter vs post-change emitter, above.)
* **Tests.** `cargo test --offline --lib arith` → `342 passed; 0 failed`; the
  14 `constructive_shape_tests` → `14 passed` (including
  `arm_demont_is_a_typed_refusal_without_a_placeholder`, still valid because it
  tests `constructive_refusal` directly); the added
  `mont_reduction_tactic_is_structural_and_meson_free` → `1 passed`; the golden
  `the_default_madd_answer_is_byte_identical_without_the_baseline_flag` → `ok`.
* **Clippy.** `cargo clippy --offline --lib --bins -- -D warnings` and
  `cargo clippy --offline --all-targets -- -D warnings` both finish `rc=0` with
  no warnings.

All cargo/HOL runs went through `tools/cap.sh` (≤ 8 G for cargo, 3 G / 600 s
for the kernel).

## 6. The boundary

* **The reused core is not `MONT_BODY_STEP`.**  The receipt's proposed core
  (`MONT_BODY_STEP` in `tools/conservation_check.ml`) is the
  `bignum_montredc` **inner-loop** recurrence: its three hypotheses are the
  `DIVISION` decompositions of `z_k + c_k + h_k`, `q·m_k` and `s1 + low`, i.e.
  a `mul`/`umulh`/`adcs`/`adc`/`adds` body.  The eight census `demont*` objects
  are **straight-line per-limb folds** (`ldp`/shift-sub-add rotate/`stp`), not
  that loop; the `mul`/`umulh`/`q·m_k`/`s1` terms do not occur, so
  `MONT_BODY_STEP` does not instantiate.  The kernel-checked core the
  constructor actually reuses is the stamped prelude's accumulator fold
  (`ARM_ACCSTEPS_TAC` = `ARM_XACCSTEPS_TAC`, i.e. `ACCUMULATE_ARITH_TAC` /
  `DECARRY_RULE`) plus `MOD_UNIQUE` / `INVERSE_MOD_RMUL_EQ`.  This is the exact
  point where the task's stated plan and the decoded objects diverge, recorded
  rather than papered over.
* **One kernel result, one target.**  Only `arm.bignum_demont_p256` was
  kernel-checked.  `p256k1`, `p521`, `sm2` are decoded and routed by the same
  constructor but are not kernel-checked here.  `p521` digitises with
  `BIGNUM_LDIGITIZE_TAC` and closes with `BIGNUM_FROM_MEMORY_LT_P521` plus an
  `nsum` expansion, so it needs a separate emission branch; `p256k1` needs the
  hand proof's `mmlemma` multiplier rewrite before the same close.
* **x86 is emitted, not checked.**  `build_mont_reduction_x86` emits
  `X86_ACCSTEPS_TAC {exec} (1--{n}) (1--{n})` and the same `TAUT` close; the
  emitter decoded `x86.bignum_demont_p256_alt` (`executed = 59`, no `MESON`).
  It was **not** run through the kernel.  The x86 `_alt` hands use a per-step
  `X86_STEPS_TAC [n]` with a `word_sub x (word_neg y)` rewrite and
  `TRY(ACCUMULATE_ARITH_TAC)` because of their `neg`/`cmov` steps, and the
  x86 return uses a trimmed `*_tmc` execution constant; those are the known
  open steps for x86.
* **The loop targets still refuse.**  `x86.bignum_demont` (and any other
  variable-length `demont`) contains a back-edge; `plan_mont_reduction` refuses
  it with `branch … inside the decoded fold (a loop …)`, then the ordinary typed
  refusal is returned.  That is the family for which `MONT_BODY_STEP` /
  `MONT_FOLD_N` (and the induction over `k = 1..n-1`) are the right core, and it
  remains open.
* No `MachineSemanticCertified`, no benchmark row, no `CheckedVerdict` beyond the
  single `===VERDICT=== status=checked … axiom_mask=1,2,3` line above.  The
  theorem is scoped to its object and the stamped prelude.

## 7. Reproduction

```
# emit (the raw tactic; no MESON)
target/debug/emit \
  --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT \
  --query research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p256/bignum_demont_p256.o \
  --theorem BIGNUM_DEMONT_P256_CORRECT --mode partial --out .bench/xcii552/p256.tactic

# kernel check (one proof attempt; verdict read-out of the same tactic above)
tools/capture_emitted.sh --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT \
  --arch arm --mode partial \
  --object .bench/s2n-bignum/arm/p256/bignum_demont_p256.o \
  --query research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
  --cap 3G --timeout 600 --emit-bin target/debug/emit
```

The `===VERDICT===` line is printed by a capture built from the same template
as `tools/capture_emitted.sh` with one added read-out (the `.bench` scratch
capture at `.bench/xcii552/verify/capture.ml`): after the tactic closes the
stack it prints `hyp`, `frees` and `stamp_of (top_thm ())` in the
`tools/w1_hol_capture.ml` verdict format.  That is the standard
`report_structured` read-out, not a new proof tactic.
