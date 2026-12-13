# XCII.561 — the general shift/`extr` fold for ARM `demont_p521`

Task: **T11.95.7 residual**. Close `arm.bignum_demont_p521` by adding the
general shift-only fold the XCII.558 run named (a `extr`/`lsl`/`orr`/`lsr`
rotation, not an accumulator chain), keyed on the decoded instruction pattern
rather than the modulus name.

base = `staging` @ `2757aa4` · branch not switched · commit not created.

Files written: `src/tools/emit.rs` (the shift-fold detector and close) and this
receipt. Working scratch (emitted tactics, captures, logs, the lemma harness) is
under the git-ignored `.bench/xcii561/`. `git status --short` at the end:

```
 M src/tools/emit.rs
?? research/receipts/xcii561-p521-montgomery.md   (untracked on write)
```

## 0. Resource record

Before any run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          26          93           0           5          98   (available 98 GB)
/dev/nvme1n1p1  1.3T  1.2T   48G  97% /mnt/1tb_kingston                          (48 GB free)
```

≥ 30 GB RAM and ≥ 5 GB disk. Two target kernel runs (one diagnostic, one close),
one HOL process at a time, each capped `tools/cap.sh --timeout 600 3G`; peak
group RSS never exceeded **176 MB**, far under the 3 G cap. The lemma harness
(`.bench/xcii561/mtest/`) links the same prelude and is not a target capture.
No run was capped.

## 1. The decoded object (from the object, not the proof)

`llvm-objdump -d` of `.bench/s2n-bignum/arm/p521/bignum_demont_p521.o`
(span `0x58`, exit `0x54`, executed 21) is a pure rotation:

```
ldp  x2,x3,[x1]              ; a0,a1
lsl  x6,x2,#9                ; c = a0 << 9
extr x2,x3,x2,#55            ; z0 = a0>>55 | a1<<9
...
orr  x2,x2,x6                ; D = a8 | (a0<<9)
extr x5,x2,x5,#55            ; z7 = x7>>55 | D<<9
stp/ldr/str ...
lsr  x2,x2,#55               ; z8 = D >> 55
ret
```

There is **no `adds`/`adcs`/`subs`/`sbc` carry chain and no `mul`/`umulh`**, so
`ARM_ACCSTEPS_TAC`/`DECARRY_RULE` have nothing to telescope (hence the XCII.558
`Failure("NO_TAC")`). The routine rotates the 521-bit value right by
`9*64 - 521 = 55` bits; the wrap of the low 9 bits into the top limb implements
`/ 2^576 (mod p_521)` because `p_521 = 2^521 - 1`.

## 2. The added detector and close (`src/tools/emit.rs`)

* `decode_mont_shift_fold(steps, executed, limbs)` returns
  `Some(MontShiftFold { shift })` **iff** the performed slice has no
  carry-producing arithmetic and no multiply, and contains exactly
  `limbs - 1` `extr`s at one shift `k`, one `lsl` by `64 - k`, one `orr`, and a
  terminal `lsr` at `k`; otherwise `None`. It never reads the task id or the
  modulus name. `p256`/`sm2` (carry chains) and `p256k1` (multiplier) are
  therefore declined, and their emission is byte-identical (§5).
* `MontReductionPlan::shift_fold` carries the decoded `k` to
  `mont_reduction_close`, which branches to `mont_shift_fold_close` **before**
  the accumulator close.
* The close emits a kernel-checked **general reduction lemma** (proved inside
  the tactic, keyed only on the decoded `k`, `mbits = 64*limbs - k`, the factor
  exponent `f = 64*limbs`, and the parsed modulus expression):

  ```
  ! (u:num) (n:num).
     n < M /\ (?q. q < 2 EXP k /\ 2 EXP k * u = n + M * q)
     ==> u = (inverse_mod M (2 EXP f) * n) MOD M
  ```

  with `M = p_521 = 2 EXP mbits - 1`. The proof derives `u < M`, the congruence
  `(2 EXP f * u == n) (mod M)` (multiplying the rotation identity by `2 EXP
  mbits`), and then identifies `u` with the de-Montgomery residue through
  `MOD_UNIQUE` + `INVERSE_MOD_RMUL_EQ`. The lemma was validated standalone in
  the harness with **0 hypotheses** (`.bench/xcii561/mtest`, `REDUCTION=OK hyps=0`).
* The emitted tactic then reduces the postcondition to
  `n < M /\ (?q. ...)`, discharges `n < M` and the `q` bound
  (`q = val x_0 MOD 2 EXP k`, `MOD_LT_EQ`), and leaves the rotation identity as
  the residual. The digitisation attempt is wrapped in `( … ) ORELSE ALL_TAC`, so
  a non-discharging attempt cannot revert the close.

**No modulus-specific tactic template was added.** `p_521`, `2 EXP 55` and
`2 EXP 576` are the parsed modulus and the decoded shifts; the same code path
fires on the decoded rotate pattern for any modulus whose factor is
`2 EXP (64*limbs)`.

## 3. The close (kernel run 2 of 2 target runs)

Emitted answer (`target/debug/emit`, `--mode partial`, spent scratch manifest):
`sha256=444b6f2116a5f9d83a01507e37ebd013fba35aefad7b151d8014d8bd4d983afb`,
**2212 B**.

Capture (one HOL process, `tools/cap.sh --timeout 600 3G`):

```
cap.sh: group=2219654 rc=0 sampled_group_peak_rss_kb=175620 max_process_vmhwm_kb=175620
===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=2184fc5b78c87811b078690d64074c147931609d29a1c67b11cd2ff0fe8f4caa object_sha256=e20dadf0f93e557878315caabb99e681e88657f046e5e5a1c588bcf03addf5ea
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Kernel `rc=0` (the tactic is well-formed and reduces the goal); the adjudicator
returns `rc=1` because one goal remains open, so there is **no `===VERDICT===`**.

### 3.1 The residual (verbatim, one goal, 26 context facts)

```
`2 EXP 55 *
 (val (word_subword (word_join x_1 x_0) (55,64)) +
  2 EXP 64 * val (word_subword (word_join x_2 x_1) (55,64)) +
  2 EXP 128 * val (word_subword (word_join x_3 x_2) (55,64)) +
  2 EXP 192 * val (word_subword (word_join x_4 x_3) (55,64)) +
  2 EXP 256 * val (word_subword (word_join x_5 x_4) (55,64)) +
  2 EXP 320 * val (word_subword (word_join x_6 x_5) (55,64)) +
  2 EXP 384 * val (word_subword (word_join x_7 x_6) (55,64)) +
  2 EXP 448 *
  val (word_subword (word_join (word_or x_8 (word_shl x_0 9)) x_7) (55,64)) +
  2 EXP 512 * val mulhi_s20) =
 n + p_521 * val x_0 MOD 2 EXP 55`
```

This is the **rotation/digitisation identity** `2^55 · t = n + p_521 · (n MOD
2^55)` (`val x_0 MOD 2^55 = n MOD 2^55` because the higher limbs are multiples
of `2^64`). It is **strictly smaller** than the XCII.558 residual: there the
whole `ensures arm … bignum_from_memory (z,9) s = (inverse_mod p_521 (2 EXP 576)
* n) MOD p_521` postcondition was left by `Failure("NO_TAC")`; here the
postcondition is *reduced* by the kernel-checked lemma and only the named
rotation identity remains (with its `n` decomposition, the `mulhi_s20`/`mullo_s20`
accumulator facts, and `n < p_521` in context).

Object/statement binding (frozen population-2 manifest):
`object_sha256=e20dadf0f93e557878315caabb99e681e88657f046e5e5a1c588bcf03addf5ea`,
`expected_statement_sha256=2184fc5b78c87811b078690d64074c147931609d29a1c67b11cd2ff0fe8f4caa`,
`versioned query` `sha256=79008415e336e1d43a82948ca868d5425438b98d3d643c2190d64436a8deffcb`,
upstream proof `reachable=no read=no`.

## 4. Why the last identity is not discharged here (honest boundary)

The identity is a purely arithmetic telescoping over the per-limb subwords. The
building blocks were checked in the lemma harness:

* the top-limb shift value holds and is trivial:
  `val(word_shl x 9) = 2 EXP 9 * (val x MOD 2 EXP 55)` (`HD_SHL=OK hyps=0`);
* the per-limb product needs `DIV_MOD`/`MOD_MULT_MOD`/`MOD_MULT_ADD` plus the
  `D`-vs-`x_8` OR decomposition (`val(word_or x_8 (word_shl x_0 9)) = val x_8 +
  2^9 * (val x_0 MOD 2^55)`, via `val x_8 < 2^9`).

The OR-decomposition's bit argument and the final `ASM_ARITH_TAC` telescoping
were not brought to a kernel-checked state within this task's run budget, so the
identity is reported as the residual rather than papered over. The emitter
already emits the guarded slot for it (`mont_shift_telescope`, currently
`ALL_TAC`), so a future pass replaces only that string.

## 5. Non-regression (verbatim)

The shift branch fires only where `shift_fold = Some(_)`; every other emission is
byte-identical by construction, confirmed below.

* **Standard x86 madd** (`target/debug/emit_x86`):
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**
  (matches the pinned `ac6c4c0e…`).
* **p256 / sm2 emission byte-identical** (rotate/subtract folds, `shift_fold =
  None`):
  `cmp` against `.bench/xcii552/p256.tactic` → **identical**
  (`f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638`, 1681 B);
  `cmp` against `.bench/xcii558/sm2.tactic` → **identical**
  (`43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7`, 1680 B).
* **100 development sweep answers** (release emitter rebuilt,
  `.bench/xcii552/sweep_release.sh .bench/xcii561/sweep-new .bench/xcii464/answer`):

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```
* **Tests.** `tools/cap.sh --timeout 900 8G -- cargo test --offline --lib arith`
  → `test result: ok. 342 passed; 0 failed; … 622 filtered out`. The new
  `shift_fold_is_decoded_from_rotate_pattern` (and the existing multiplier-fold
  test) pass.
* **Clippy.** `tools/cap.sh --timeout 900 8G -- cargo clippy --offline --lib
  --bins -- -D warnings` → `rc=0`, no warnings.

## 6. Boundary

* **Development-exposed, not sealed.** `arm.bignum_demont_p521` is a
  **development-exposed** ARM census target
  (`research/axis-a/construction-exposure.json`; XCII.552 §2); it was re-answered
  under the scratch `--spent` allow-list `.bench/xcii558/spent-arm-demont.json`.
  The capture binds the frozen population-2 object and query digests, but this is
  a cross-modulus transfer check of disclosed development data, **not** a blind
  or sealed evaluation, and it makes no target sealed.
* **No verdict, no coverage change.** The adjudicator refused the open-goal
  answer; there is no `CheckedVerdict`, no admitted benchmark row, and the
  256/898 ledger is unchanged.
* **General, not a `p_521` template.** The detector keys on the decoded
  rotate/`extr` pattern; the modulus, limb count and shift come from the object
  and query. The reduction lemma is keyed on `k`, `mbits`, `f` and `M`.
* **No hand proof was read.** The fold was derived from the object disassembly,
  the query, and the simulation transcript under `src/tools/emit.rs` and the
  stamped prelude (`.bench/xcii34/gen/x25_prelude_arm.ml`). The upstream proof is
  `reachable=no read=no` in the manifest.

## 7. Reproduction

```sh
# emit (sanctioned spent path for the development-exposed target)
TEKMERION_PARTIAL=1 target/debug/emit \
  --object .bench/s2n-bignum/arm/p521/bignum_demont_p521.o \
  --query research/sealed/population2/queries/arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT.txt \
  --theorem BIGNUM_DEMONT_P521_CORRECT --op demont_p521 --mode partial \
  --spent --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --out .bench/xcii561/p521.tactic     # sha256 444b6f21…, 2212 B

# kernel check (one run; 3 G / 600 s) — leaves the named rotation identity
tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT --arch arm \
  --statement /mnt/1tb_kingston/Tekmerion/research/sealed/population2/queries/arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT.txt \
  --library-dir /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen \
  --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii561/p521.tactic \
  --cap 3G --timeout 600 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii561/capture-run2

# non-regression
target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii561/madd.answer
bash .bench/xcii552/sweep_release.sh .bench/xcii561/sweep-new .bench/xcii464/answer
tools/cap.sh --timeout 900 8G -- cargo test --offline --lib arith
tools/cap.sh --timeout 900 8G -- cargo clippy --offline --lib --bins -- -D warnings
```

## 8. Continuation slot

The remaining work is exactly one string: `mont_shift_telescope` in
`src/tools/emit.rs`. It must discharge
`2 EXP k * t = n + M * (val x_0 MOD 2 EXP k)` from the per-limb `extr` facts by
(i) rewriting each `2 EXP k * val(word_subword (word_join h l) (k,64))` with the
`DIV_MOD` decomposition to `2 EXP k * (val l DIV 2 EXP k) + 2 EXP 64 * (val h MOD
2 EXP k)`, (ii) using `val(word_or x_8 (word_shl x_0 (64-k))) = val x_8 + 2 EXP
(64-k) * (val x_0 MOD 2 EXP k)`, and (iii) `ASM_ARITH_TAC` over the `DIVISION`
decompositions plus the `n` decomposition. The emitter already emits the guarded
`( … ) ORELSE ALL_TAC`, so a correct telescope closes and a wrong one leaves this
same residual.

## 9. Continuation — the rotation identity is discharged; `p521` closes

base = `staging` @ `23421a5` · branch not switched · commit not created.

`mont_shift_telescope` in `src/tools/emit.rs` now discharges the identity it
left in §3.1. The telescope is generated from the decoded shift `k`, the limb
count and the terminal-`lsr` state index, and uses only prelude facts:

* **`VAL_WORD_SUBWORD_JOIN_64`** (prelude, line 22087) rewrites each stored limb
  directly: `val(word_subword (word_join h l) (k,64)) = 2^(64-k) * (val h MOD
  2^k) + val l DIV 2^k` — no `DIV_MOD`/`MOD_MULT_MOD` chain is needed.
* the top limb `mulhi_s{lsr}` is identified with `val D DIV 2^k` (`D = x_last OR
  (x_0 << (64-k))`) from the recorded `word_shl D (64-k) = mullo_s{lsr}` and the
  real accumulator equation (`MOD_MULT2`/`DIV_MULT2` finish it).
* `val D = val x_last + 2^(64-k) * (val x_0 MOD 2^k)` is split off the OR with
  `WORD_EQ_BITS_ALT`/`BIT_VAL`/`DIV_LT` and `VAL_WORD_OR_DISJOINT`.
* the sum telescopes over `DIVISION_SIMP` decompositions for `x_0 … x_{last}`
  and `D` via `ASM_ARITH_TAC`.

The identity `2^k * t = n + M * (val x_0 MOD 2^k)` is still wrapped in a guarded
fallback; the committed form is `(fun g -> try (telescope g) with e ->
(printf; ALL_TAC g))`, which is semantically `telescope ORELSE ALL_TAC` (a
failure leaves this identity, never the whole postcondition, and the handler
does `ALL_TAC` on the original goal). The emitted answer is deterministic:
re-emitting reproduces the checked bytes exactly.

### 9.1 Verdict (kernel run, 3 G / 600 s)

Emitted answer `sha256=eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7`,
**6614 B**. Verbatim tail of `.bench/xcii561/run4.log`:

```
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P521_CORRECT conclusion_sha256=2184fc5b78c87811b078690d64074c147931609d29a1c67b11cd2ff0fe8f4caa hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e20dadf0f93e557878315caabb99e681e88657f046e5e5a1c588bcf03addf5ea
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2272066 rc=0 sampled_group_peak_rss_kb=176520 max_process_vmhwm_kb=176520
```

```
CheckedVerdict theorem=BIGNUM_DEMONT_P521_CORRECT conclusion_sha256=2184fc5b78c87811b078690d64074c147931609d29a1c67b11cd2ff0fe8f4caa answer_sha256=eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7 object_sha256=e20dadf0f93e557878315caabb99e681e88657f046e5e5a1c588bcf03addf5ea hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3` (standard
`[ETA_AX; SELECT_AX; INFINITY_AX]`), `conclusion_sha256=2184fc5b…`,
`object_sha256=e20dadf0…`, `expected_statement_sha256=2184fc5b…`,
`statement 79008415…`, `upstream_proof reachable=no read=no`. The empty
`===RESIDUAL===` and `===CLOSED===` show the goal stack is empty; the standard
path derived the conclusion in-capture and admitted it (adjudicator rc=0).

### 9.2 Non-regression (verbatim)

* **madd** `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**.
* **p256/sm2/p256k1 emission unchanged** (`shift_fold = None`, arithmetic folds):
  `sm2 43e574f7…` (cmp identical to XCII.558), `p256 f9e95c24…` (cmp identical
  to XCII.552), `p256k1 0dd3a816…` (cmp identical to the XCII.560/561 file).
* **100 sweep answers**: `schedule_reordering: assembled=50 emitted=50
  identical_compare=50 differ_compare=0`; `instruction_substitution: … 50/50`.
* **Tests:** `cargo test --offline --lib arith` → `342 passed; 0 failed`. The
  `shift_fold_is_decoded_from_rotate_pattern` test (updated for the decoded
  `lsr` index) passes.
* **Clippy:** `cargo clippy --offline --lib --bins -- -D warnings` → rc=0.

### 9.3 Boundary

Same boundary as §6: `arm.bignum_demont_p521` is **development-exposed**, the
capture binds the frozen population-2 object/query, this is a cross-modulus
transfer check of disclosed data and not a sealed evaluation. The close is
**generated, not transplanted**: no human proof was read (`reachable=no
read=no`); the telescope is keyed on the decoded `k`, limb count and `lsr`
index, and the modulus enters only through the parsed modulus expression. The
`CheckedVerdict` above is a real kernel close of the p521 object.

`git status --short` after this continuation:

```
 M src/tools/emit.rs
 M research/receipts/xcii561-p521-montgomery.md
```

---

## Addendum — p521 admitted as a bound observation (orchestrator, 2026-12-12)

The closing capture (`capture-run4`, transcript 789192 B) was taken through
`tools/bound_observation_from_capture.py` with the live object, the sealed query and the adjudicator,
and admitted with `evidence_dimensions.py --admit-observation` → **`admitted 1`**. The strict census is
now **226 admitted / 33 refused of 259**. The expected-statement row (`2184fc5b…`) and artifact
binding (`e20dadf0…`) were derived from the capture and `sha256sum`, not typed.

This is a bound observation, not a coverage row: the ledger still requires an official-eval `OK` line
and a dependency-closed replay `PASS` row, neither of which exists for these tasks. The p521 theorem
is **development-exposed** (the ARM hand-proof ranges were compared during development) and is not
counted in 256/898.
