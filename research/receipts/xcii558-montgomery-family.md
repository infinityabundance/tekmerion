# XCII.558 — the Montgomery constructor across the ARM `demont` family (sm2, p256k1, p521)

Task: **T11.95.7**. Extend the plain de-Montgomery constructor
(`ConstructiveShape::MontgomeryReduction` in `src/tools/emit.rs`) from
`arm.bignum_demont_p256` (XCII.552/554) to the remaining three ARM census
targets, and kernel-check `sm2` first, then `p256k1` and `p521`.

base = `staging` @ `6600dd2`  ·  commit not created  ·  branch not switched.

Files written: this receipt only. **`src/**` was not modified** — the existing
general constructor already emits a closing tactic for `sm2`, and the two other
targets fail at the arithmetic close for the structural reasons named in §5. No
modulus-specific tactic template was added. All working scratch (emitted
tactics, captures, spent allow-list) lives under the git-ignored `.bench/xcii558/`.
`git status --short` at the end of the task:

```
(clean — no tracked file changed)
```

## 0. Resource record

Before any run:

```
Mem:             125          28          85           0          12          97   (available 97 GB)
/dev/nvme1n1p1  1.3T  1.2T   48G  97% /mnt/1tb_kingston                          (48 GB free)
```

≥ 30 GB RAM and ≥ 5 GB disk. Three kernel captures, one HOL process at a time,
each capped `tools/cap.sh --timeout 600 3G`. Peak group RSS never exceeded
188 MB, far under the 3 G cap; no run was capped.

## 1. Admission of the targets (why a scratch spent allow-list)

`sm2`, `p256k1` and `secp256k1` are **default held-out path markers**
(`src/tools/guard.rs`, `DEFAULT_HELD_OUT = ["25519","secp256k1","p256k1","sm2"]`),
so `emit` in `develop` mode refuses the `/arm/sm2/…` and `/arm/secp256k1/…`
objects by name before decoding. Sealed-eval is not usable at this HEAD: the
population-2 freeze (`f59117ff…`) no longer matches `tools/` (XCII.554 and later
touched `tools/sealed_capture*.sh`), so `verify_freeze` refuses.

The targets are **development-exposed** (their hand-proof accumulator ranges were
compared during development — `research/axis-a/construction-exposure.json`;
XCII.552 §2). The sanctioned admission for disclosed development data is the
`--spent` mode ("answering it again is no longer a blind evaluation",
`src/tools/guard.rs` header). It was used with a **scratch, git-ignored**
allow-list `.bench/xcii558/spent-arm-demont.json`: `decision` cites
`research/receipts/`, and each id carries a per-id reason naming the exposure
class. Proof text stays unreadable in every mode. This is **not** a sealed-eval
and does **not** make any target sealed.

The standard capture path (`tools/sealed_capture.sh`, XCII.554) then binds the
object and statement digests from the frozen **population-2 harness manifest**
(`research/sealed/population2/harness-manifest.json`), so the verdict's
`object_sha256` is the manifest's frozen digest, not a value read from a copied
path. `--plan-only` for sm2 (no kernel):

```
task=arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
statement=…/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT.txt sha256=818bfdee158f8c40f01a9acf0d496f43c33db7fd24369470c1705102ee1f9aaf
object=…/arm/sm2/bignum_demont_sm2.o sha256=eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b
expected_source=sealed-manifest (conclusion derived in capture)
expected_object_sha256=eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b
```

## 2. The constructor as emitted (no source change)

`plan_mont_reduction` decodes each fold from the object + parsed shape and emits
the same kernel-checked accumulator core and `MOD_UNIQUE`/`INVERSE_MOD_RMUL_EQ`
close as for p256. Nothing here is keyed on the task id or the modulus name; the
modulus definition, operand, factor exponent, limb count and executed count all
come from the query/object.

| target | decoded shape (from object/query) | emitted tactic (bytes / sha256) |
|---|---|---|
| `sm2` | 4 limbs, `2 EXP 256`, `BIGNUM_DIGITIZE_TAC`, exit `0x90`, executed 36 | 1680 B `43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7` |
| `p256k1` | 4 limbs, `2 EXP 256`, exit `0x64`, executed 25 | 1707 B `30f8d2fa88128078a480ba3e1fbe722ae2a54b971809b5a476519c38da9cccd0` |
| `p521` | 9 limbs, `2 EXP 576`, exit `0x54`, executed 21 | 1681 B `099134a502ce842b944c6f2be11da124d4360e39a8f39cd23728d25086467990` |

All three are straight-line folds (every performed instruction non-branching,
`ret` exactly at the exit), so `plan_mont_reduction` admits them; the difference
that decides their fate is the **opcode mix**, not the modulus (§5).

## 3. sm2 — CLOSED (kernel run 1 of 3)

`tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh --task arm.bignum_demont_sm2… --arch arm --statement …/arm.bignum_demont_sm2…txt --library-dir .bench/xcii34/gen --answer .bench/xcii558/sm2.tactic --cap 3G --timeout 600 --workdir .bench/xcii558/capture-sm2`

Verbatim tail of `.bench/xcii558/sm2.run.log`:

```
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_SM2_CORRECT conclusion_sha256=ed04e9e978a07bd8e4af94712a9ab293be7074c41e23b8a36da4abd5b49e1f38 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2032082 rc=0 sampled_group_peak_rss_kb=187348 max_process_vmhwm_kb=187348
===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=ed04e9e978a07bd8e4af94712a9ab293be7074c41e23b8a36da4abd5b49e1f38 object_sha256=eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b
…
CheckedVerdict theorem=BIGNUM_DEMONT_SM2_CORRECT conclusion_sha256=ed04e9e978a07bd8e4af94712a9ab293be7074c41e23b8a36da4abd5b49e1f38 answer_sha256=43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7 object_sha256=eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

So: **`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`** (the standard
`[ETA_AX; SELECT_AX; INFINITY_AX]` mask), `conclusion_sha256=ed04e9e9…`,
`object_sha256=eb49bce1…` (the manifest's frozen sm2 object). The standard path
derived the conclusion in-capture, bound it to the frozen query
(`818bfdee…`), and **admitted** it (`adjudicator rc=0`). The sm2 close reuses the
p256 core unchanged — the p256-shaped fold (4 limbs, `ldp`/rotate-subtract/`stp`)
transfers across the modulus.

## 4. p256k1 and p521 — simulated, close fails with `NO_TAC` (runs 2 and 3)

Both folds **symbolically execute in full** under `ARM_ACCSTEPS_TAC` (every
performed state `s1…sN` is reached), and both then raise an opaque close-stage
`Failure("NO_TAC")`, leaving the original goal unchanged.

### p256k1 (run 2)

```
Stepping to state s1 … Stepping to state s25
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
1 subgoal (1 total)

`forall z x a pc.
     nonoverlapping (word pc,104) (z,8 * 4)
     ==> ensures arm … bignum_from_memory (z,4) s =
                   (inverse_mod p_256k1 (2 EXP 256) * a) MOD p_256k1 …`
===END===
cap.sh: group=2034529 rc=0 sampled_group_peak_rss_kb=177844 max_process_vmhwm_kb=177844
```

### p521 (run 3)

```
Stepping to state s1 … Stepping to state s21
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
1 subgoal (1 total)

`forall z x n pc.
     nonoverlapping (word pc,88) (z,8 * 9) /\
     (x = z \/ nonoverlapping (x,8 * 9) (z,8 * 9))
     ==> ensures arm … bignum_from_memory (z,9) s =
                   (inverse_mod p_521 (2 EXP 576) * n) MOD p_521 …`
===END===
cap.sh: group=2036677 rc=0 sampled_group_peak_rss_kb=176012 max_process_vmhwm_kb=176012
```

Both captures were then **refused by the adjudicator** (`adjudicator rc=1,
kernel rc=0`) because the tactic did not close — a reported negative, not a
verdict. No `===VERDICT===` line was produced for either.

## 5. Why p256k1 and p521 need general cores (decoded structure, from the object)

The object disassembly (read from the `.o`, not the human proof) shows three
different algorithms behind the same postcondition:

* **p256 / sm2** — per-limb **rotate-and-subtract** fold
  (`lsl/subs/lsr/sbc/adds/adcs/adcs/adc`): a carry-propagating add/sub chain.
  `ARM_ACCSTEPS_TAC` + `DECARRY_RULE` + `BOUNDER_TAC` close it. ✅
* **p256k1** — **multiply-and-reduce** fold using the special prime:
  `mul x7,…` / `umulh x8,…` with `x7` the Montgomery multiplier constant and
  `x8 = 0x1000003d1 (= 2^32 + 977)`, then `subs/sbcs/sbc` borrow chain, `stp`,
  `ret`. The accumulator *simulates* the `mul`/`umulh` steps (`ACCUMULATE_MUL`,
  `pth_mul_hi/lo`), but the close does not turn the resulting
  `2^64·h + l = x·y` facts into the single congruence `2^256·t ≡ a (mod p_256k1)`
  that `DECARRY_RULE`/`BOUNDER_TAC` consume; it raises `NO_TAC`. This is exactly
  the "`mmlemma` multiplier rewrite" the XCII.552 §6 boundary predicted: the
  generic analogue is a **multiplier-congruence rewrite keyed on the decoded
  constants**, not a `p_256k1` template.
* **p521** — **shift-only** fold: `extr … #55`, `lsl #9`, `orr`, `lsr #55`
  (`n >> 55` with the low-`9`-bit wrap that implements reduction by `2^576` for
  `p = 2^521 − 1`), `stp`, `ret`. There is **no carry chain**, so the
  accumulator close has no add/sub telescope to reduce; the hand proof instead
  digitises differently (`BIGNUM_LDIGITIZE_TAC`) and closes with a
  `BIGNUM_FROM_MEMORY_LT_P521` + `nsum` expansion. The generic fix is a
  **shift-fold close keyed on the decoded shift/wrap structure**, again not a
  modulus name.

No such general core was implemented here: an emit-side fix cannot be justified
without a kernel run to verify it, and the 3-run budget was spent obtaining the
real result for all three targets. Making an unverified edit to `src/tools/emit.rs`
and presenting it as working would violate the "no claim without a receipt"
rule; the residuals are therefore named and left open rather than papered over.

## 6. Non-regression

No source change ⇒ every answer is byte-identical by construction; the checks
below confirm it.

* **Standard x86 madd.** `target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer` →
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**
  (matches the pinned `ac6c4c0e…`).
* **The 100 development sweep answers.** `.bench/xcii552/sweep_release.sh` re-emitted
  the 50 `schedule_reordering` + 50 `instruction_substitution` xcii464 variants
  with `target/release/emit_x86` and compared byte-for-byte against the current
  baseline `.bench/xcii464/answer`:

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```
* **Tests.** `tools/cap.sh --timeout 900 8G -- cargo test --offline --lib arith` →
  `test result: ok. 342 passed; 0 failed; … 620 filtered out`.
* **Clippy.** `tools/cap.sh --timeout 900 8G -- cargo clippy --offline --lib --bins -- -D warnings` → `rc=0`, `Finished … (cached)`, no warnings.

## 7. Labels and boundary

* **sm2 is a cross-modulus transfer result, not a sealed claim.** The ARM census
  `demont_*` targets are **development-exposed** (`research/axis-a/construction-exposure.json`):
  their hand-proof accumulator ranges were compared during development. The
  CheckedVerdict above shows the general constructor reproduces the sm2 fold on
  the frozen sm2 object with `hyp=0`, `frees=0`, `axiom_mask=1,2,3`; it does
  **not** show the answer was independently synthesised against an unconsulted
  target, and it does not change sm2's exposure class.
* The admitted-observation gate is untouched: `tools/bound_observation_from_capture.py`
  still refuses a target with no independently prepared `expected-statements.csv`
  row, so sm2 does not silently enter the axis-a observation index. This close
  is scoped to its object and the stamped prelude; no `MachineSemanticCertified`,
  no benchmark row, no sealed-census verdict.
* **p256k1 and p521 are reported negatives.** Their folds simulate completely and
  fail only at the arithmetic close (`NO_TAC`). The missing pieces are the two
  **general** cores described in §5 (multiplier-congruence close; shift/digitisation
  close). No `p_256k1`/`p_521`-specific tactic template was added, per the brief.
* The reused core is still the stamped prelude accumulator
  (`ARM_ACCSTEPS_TAC` = `ARM_XACCSTEPS_TAC` → `ACCUMULATE_ARITH_TAC`/`DECARRY_RULE`)
  plus `MOD_UNIQUE`/`INVERSE_MOD_RMUL_EQ`; `MONT_BODY_STEP` does not apply to these
  straight-line folds (XCII.552 §6), unchanged here.

## 8. Reproduction

```sh
# admission for the disclosed development targets (scratch, git-ignored)
# .bench/xcii558/spent-arm-demont.json lists the three ids with reasons.

# emit (sm2)
TEKMERION_PARTIAL=1 target/debug/emit \
  --object .bench/s2n-bignum/arm/sm2/bignum_demont_sm2.o \
  --query research/sealed/population2/queries/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT.txt \
  --theorem BIGNUM_DEMONT_SM2_CORRECT --op demont_sm2 --mode partial \
  --spent --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --out .bench/xcii558/sm2.tactic

# kernel check via the standard capture path (one run; 3 G / 600 s)
tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT --arch arm \
  --statement research/sealed/population2/queries/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT.txt \
  --library-dir .bench/xcii34/gen \
  --answer .bench/xcii558/sm2.tactic \
  --cap 3G --timeout 600 --workdir .bench/xcii558/capture-sm2

# p256k1 and p521: same invocation with the corresponding object/query/theorem;
# both produce ===TACTIC EXCEPTION=== Failure("NO_TAC") at the close (§4).

# non-regression
target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii558/madd.answer
bash .bench/xcii552/sweep_release.sh .bench/xcii558/sweep-new .bench/xcii464/answer
tools/cap.sh --timeout 900 8G -- cargo test --offline --lib arith
tools/cap.sh --timeout 900 8G -- cargo clippy --offline --lib --bins -- -D warnings
```
