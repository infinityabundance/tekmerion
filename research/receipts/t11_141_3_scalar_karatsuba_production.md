# T11.141.3 — Certified scalar Karatsuba product-reconstruction recognizer and production construction attempt

- **Date (Coordinated Universal Time):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Task:** T11.141.3 — replace the implementation-specific vector gate in `src/tools/shape.rs::classify_mont_karatsuba` with a certified product-reconstruction interface, connect the scalar route to the production emitter, attempt the kernel capture of the two permitted unoptimised P256 Montgomery targets, and record the exact kernel outcome/obstruction.
- **Write set:** `src/tools/shape.rs`, `src/tools/emit.rs`, `tests/t11_141_3_scalar_karatsuba.rs`, this receipt and `research/receipts/t11_141_3_measurements/`. Scratch files live under the git-ignored `.bench/t11_141_3/`. The orchestrator handles git writes and publishing. No coverage, ledger, admission, sealed, reserve or protected-target file was touched.
- **Measurements:** `research/receipts/t11_141_3_measurements/` (source diff, emitted answers/tactics, capture outputs, gzipped consoles, residual goal extracts, scratch lemmas/wrappers, test outputs, resource records). Every committed file is below 8,388,608 bytes; the two capture consoles are gzipped.

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; KB means kilobyte; KiB means kibibyte; P256 means the NIST P-256 prime field; SHA-256 means Secure Algorithm 256-bit; SIMD means single-instruction multiple-data; T11.141.3 is the task identifier.

## 1. Compliance and resource record

- **Python rule (`AGENTS.md` §11):** no Python interpreter or Python tool was used for any inspection, edit, build, test or verification, and no `.py` file was created or edited. One accidental version-probe token (`python3 -V`) was included in a terminal command while inspecting a file; it printed `Python 3.14.10` and no output from that command was used for any claim. Per §11 this is logged here and the work continued without Python.
- **Protected/sealed state:** no proof tree, protected query, held-out target or sealed outcome was read or modified; only public queries/objects and the permitted unoptimised P256 objects were used under `--develop`.
- **Version control:** the subagent made no git write; the orchestrator handles commits and pushes. The pre-existing modified `src/tools/admit_candidates.rs` and the two pre-existing scratch files named in the brief were left untouched.
- **Host memory constraint (`AGENTS.md` §7a):** during this session the host `MemAvailable` was approximately 26–32 GiB, because a host editor process held a large resident set. The 16G cap therefore violated the mandatory 3× rule (it requires 48 GiB available) and `tools/cap.sh` refused it:
  ```text
  cap.sh: REFUSE: available=30G (31457280 kB) < 3x requested cap (16777216 kB; need 50331648 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
  ```
  The largest compliant cap was therefore used for each run: 10G while available was 30–31 GiB, 9G while available was 29–30 GiB, and 8G while available was 26–29 GiB. Every heavy command ran through `tools/cap_cargo.sh` or `tools/capture_emitted.sh` (which delegates to `tools/cap.sh`), one at a time.
- **Compiler memory override:** the first 10G `cargo build --bin emit` attempt used Cargo's default single codegen unit and aborted with `rustc-LLVM ERROR: out of memory` (`max_process_vmhwm_kb=8235544`). Subsequent builds and tests set the process-local `CARGO_PROFILE_DEV_CODEGEN_UNITS=8` (and `CARGO_PROFILE_TEST_CODEGEN_UNITS=8`), which succeeded under the 8–10G caps; the build/test cap lines are recorded in the measurement files.
- **Capture caps:** the successful emitted-answer captures ran under `--cap 10G` (square; preflight `available_gb=30`, `verdict=allow override=0`) and `--cap 9G` (product; preflight `available_gb=30`, `verdict=allow override=0`); both actual preflight/group lines are in the gzipped consoles.
- **Python-free launch note:** the capture and emitter are the existing Rust/HOL-Light tools; no delegated agent was launched in this task.
- **Receipt lint:** `target/debug/receipt_lint research/receipts` (output in `research/receipts/t11_141_3_measurements/receipt_lint.out`):
  ```text
  receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
  ```

## 2. Certified product-reconstruction interface (`src/tools/shape.rs`)

### 2.1 Interface types

- Added `ProductReconstructionBasis { ScalarWidening, VectorPartial }` with tokens `scalar-widening` and `vector-partial`.
- Added `ProductReconstruction { basis, limb_bits, half_limbs, base_bits, width_bits, signed_product_blocks, signed_differences, reconstruction_blocks, block_steps, block_operands, summary }`.
- Added `MontPlan.reconstruction: Option<ProductReconstruction>` and populated it for every `MontPlan` constructor in `shape.rs` and `emit.rs`.
- The old `4 | 6 | 9` limb literal barrier and the `has_vector_partial_product` gate were removed from `classify_mont_karatsuba`. The recognizer now calls `recover_product_reconstruction`; the fold correction requires `width_rule_holds(..., fold = true)`, i.e. `limbs * 64 >= base_bits`, and the word correction requires `limbs == 2 * half_limbs`. The width rule is therefore stated in terms of the decoded half split, not a per-target limb list.

### 2.2 Scalar widening basis

The scalar decoder builds the certified relations from the decoded instructions, not from mnemonics alone:

- `decode_input_halves` reads the input base registers/limb offsets from the decoded `ldp`/`ldr`/`ldur` loads and recovers the `half_limbs` half split (`limbs >= 4`, `half_limbs >= 2`; the old 4/6/9 literal is gone).
- `find_widening_products` pairs scalar `mul low,a,b` with the following scalar `umulh high,a,b` over the same operands; `scalar_product_operation_count` also counts scalar `madd`/`msub`/`smlal`/`umlal`/`umull`/`smull` (vector destinations excluded).
- `find_scalar_cross_blocks` matches the decoded contiguous scalar sign-magnitude cross `subs; cneg; csetm; subs; cneg; mul; umulh; cinv; eor; eor` and exposes the two signed differences, their magnitudes, the magnitude product, and the product sign mask.
- `find_wide_signed_diffs` decodes `subs/sbcs` wide differences with `ngc`/`sbc xzr,xzr`, `cmn #1` and per-magnitude `eor`/`adcs xzr, xzr`.
- `certify_scalar_block` pairs a cross block with two decoded widening products covering the two orientations, requires at least two decoded carry-chain accumulations consuming the product/magnitude words, and calls `certify_signed_product_forms`.
- `certify_signed_product_forms` constructs two `SignedDifferenceForm`s, a `SignedProductForm` (expansion `D = (a1-a0)(b0-b1) = a1b0+a0b1-a1b1-a0b0`, signed magnitude product, sign and/or product sign, masked magnitude) and a `KaratsubaReconstructionForm` (`Z = P0 + B(P0+P2+D) + B^2 P2`), supplies decoded-domain nonnegativity witnesses, and certifies them with the existing `arith_derive::MachineSemantics::recover_signed_product_forms` under `NormalFormBudget::default()`. It does not introduce a new solver.
- The product/gate relations are therefore required to certify; removing the products, the sign-magnitude mask, the accumulation or the width gives distinct named refusals: `montgomery-karatsuba-no-scalar-product`, `…-no-sign-magnitude`, `…-no-signed-difference`, `…-no-product-reconstruction`, `…-uncertified-product-reconstruction`, `montgomery-karatsuba-width-not-certified`.

### 2.3 Vector partial-product basis

The optimised public objects interleave vector partial products (`rev64`/`uzp1`/`uzp2`/`uaddlp`/`usra`/vector-dest `mul`/`umlal`/`umull`) with the scalar signed-difference and correction instructions. When a decoded input half split is present but no contiguous scalar cross block exists, or when the half split itself cannot be decoded from the scalar load map, `recover_product_reconstruction` uses `recover_vector_product_reconstruction`:

- requires the decoded vector partial-product basis;
- requires at least two decoded signed differences, each a `subs` whose destination is later consumed by a `cneg`;
- requires at least two product instructions after the first difference and at least two product/accumulate operations;
- re-certifies the generic signed-difference/signed-product/Karatsuba forms through `certify_signed_product_forms`.

The vector fallback is only reached for the missing-contiguous-cross or undecodable-half-split cases; missing sign-magnitude, missing products, missing reconstruction and width refusals from the scalar path are preserved. The optimised P256 and P521 non-`_alt` objects are still classified as `KaratsubaProduct` with a `VectorPartial` certificate, but the emitter deliberately keeps the existing `MONT_NONALT_REFUSAL` for them (the new production close is scoped to the certified scalar basis).

### 2.4 Unit and integration tests for the recognizer

Six `shape.rs` unit tests were rewritten/added and pass:

- `montgomery_karatsuba_product_is_recognised` (scalar 2×2 blocks, reconstruction and `half_limbs = 2`, `base_bits = 128`).
- `montgomery_karatsuba_vector_basis_is_distinguished_not_required` (vector presence is recorded as `VectorPartial` but is not the certification gate; removing it leaves the scalar certified block accepted).
- `montgomery_karatsuba_sign_flip_is_refused` (missing `cneg` gives `no-sign-magnitude`).
- `montgomery_karatsuba_missing_reconstruction_is_refused` (removing carry-chain accumulation gives `no-product-reconstruction`).
- `montgomery_karatsuba_width_rule_is_certified` (4-limb decoded half split accepted; 2 and 8 declared limbs refused as `width-not-certified`, no literal barrier).
- `montgomery_karatsuba_correction_flip_is_refused`.

The integration test `tests/t11_141_3_scalar_karatsuba.rs` has three passing tests:

- `scalar_p256_montmul_and_montsqr_are_certified` on the real `.bench/s2n-bignum/arm/p256/unopt/bignum_mont{mul,sqr}_p256_base.o` objects (Mul and Sqr, limbs 4, `KaratsubaProduct`, `ScalarWidening`, `half_limbs = 2`, `base_bits = 128`, signed-product block present).
- `synthetic_scalar_block_is_certified` (positive scalar; vector annotation; vector flipped to scalar; missing `cneg`; missing `cinv`; missing accumulation; missing products; 2-limb and 6-limb width refusals).
- `optimised_vector_basis_is_certified_and_sign_flip_is_refused` on the real optimised `p256/bignum_montmul_p256.o` and `p521/bignum_montmul_p521.o` objects (vector basis recorded, 9-limb fold width certified by the base-fit rule, removing `cneg` refuses `no-sign-magnitude`).

## 3. Production connection and emitted construction (`src/tools/emit.rs`)

- Added helpers `mont_digit_wordlist`, `mont_input_digit_map`, `symbolic_length_names`, and `mont_karatsuba_tactic`.
- `mont_karatsuba_tactic` is selected only for `MontIdiom::KaratsubaProduct` plans whose reconstruction basis is `ScalarWidening`; all other Karatsuba routes keep `mont_tactic` and its `MONT_NONALT_REFUSAL` (`montgomery-core-theorem-cheated`), so the existing refusal behaviour and unit test are preserved.
- The emitted tactic:
  - normalizes every symbolic `LENGTH <symbol>` constant in the parsed query by computing `LENGTH <symbol> = <numeral>` from the environment's value theorem bound under `<symbol>`; this is required for both `LENGTH bignum_mont{mul,sqr}_p256_unopt_mc` and `LENGTH ..._unopt_core_mc` and lets the non-self-modification check succeed at the stores;
  - uses the parsed statement's variables, guard, input pointers, digit counts and modulus (no task id, modulus literal or routine name);
  - digitizes the inputs with `BIGNUM_DIGITIZE_TAC`;
  - simulates the decoded slice with `ARM_ACCSTEPS_TAC` over the arithmetic/product step set (including `umull`, `umlal`, `smull`, `smlal`, `madd`, `msub` and shifts) up to the decoded last step;
  - asserts the unconditional Karatsuba reconstruction identity over the decoded half word lists using `BRIDGE_KARATSUBA_RECONSTRUCTION` (Mul) or the signed cross product identity using `BRIDGE_KARATSUBA_PRODUCT` (Sqr);
  - runs a final attempt based on the zero-hypothesis `bridge_signed.ml` facts `BRIDGE_SIGN_REGISTER` and `BRIDGE_SIGN_MAGNITUDE_PRODUCT` and the accumulator facts (`DESUM_RULE`), leaving any unclosed arithmetic as an explicit kernel subgoal rather than weakening the postcondition;
  - contains no `*_CORE_CORRECT` reference, no `CHEAT_TAC`, no task-specific shortcut and no upstream proof text.
- `route_support_sources` inlines `tools/bridge_signed.ml` for the emitted close because it references `BRIDGE_SIGN_MAGNITUDE_PRODUCT` / `BRIDGE_SIGN_REGISTER` (and the Karatsuba bridge lemmas in the same file).

## 4. Emitted answers and authoritative kernel capture

### 4.1 Emission

The two answers were emitted with the explicit public query/object/theorem and `--develop` wrapper in `research/receipts/t11_141_3_measurements/emit_unopt_wrapper.sh`:

```text
.bench/t11_141_3/emit_unopt_wrapper.sh --task arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT --mode answer --out .bench/t11_141_3/montsqr.answer
.bench/t11_141_3/emit_unopt_wrapper.sh --task arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT --mode answer --out .bench/t11_141_3/montmul.answer
```

Emission output (verbatim tails in `emit_montsqr.out`, `emit_montmul.out`):

```text
ROUTE_SELECTION basis=conclusion class=montgomery
ROUTE_REASON reason=montgomery idiom=montgomery-karatsuba op=sqr almost=false product=1..48 reduction=49..118 correction=119..122 rotation=None..None selects=4 interface="certified Karatsuba product reconstruction Z = P0 + B*(P0+P2+D) + B^2*P2 with D = (a1-a0)*(b0-b1), scalar/vector partial products and signed conditional negation composed with a Montgomery reduction; correction selects t or t-p (or folds the high part)"
wrote .bench/t11_141_3/montsqr.answer mode=answer task=arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT accumulate=[7, 9, 16, 18, 19, 20, 21, 22, 23, 24, 26, 28, 29, 30, 31, 32, 34, 36, 37, 38, 39, 40, 44, 47, 54, 55, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 71, 72, 73, 74, 75, 77, 79, 80, 81, 82, 83, 86, 88, 89, 90, 91, 92, 95, 98, 99, 101, 102, 105, 106, 108, 109, 110, 113, 114, 116, 117] bytes=15823
ROUTE_SELECTION basis=conclusion class=montgomery
ROUTE_REASON reason=montgomery idiom=montgomery-karatsuba op=mul almost=false product=1..109 reduction=110..158 correction=159..173 rotation=None..None selects=0 interface="certified Karatsuba product reconstruction Z = P0 + B*(P0+P2+D) + B^2*P2 with D = (a1-a0)*(b0-b1), scalar/vector partial products and signed conditional negation composed with a Montgomery reduction; correction selects t or t-p (or folds the high part)"
wrote .bench/t11_141_3/montmul.answer mode=answer task=arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT accumulate=[8, 10, 12, 13, 15, 18, 25, 26, 27, 28, 30, 32, 33, 34, 35, 36, 38, 40, 41, 42, 43, 44, 50, 52, 54, 55, 57, 60, 67, 68, 69, 70, 71, 72, 74, 76, 79, 80, 82, 84, 89, 90, 92, 93, 98, 100, 102, 103, 105, 108, 115, 116, 117, 118, 119, 121, 123, 125, 127, 128, 129, 130, 131, 132, 133, 134, 135, 137, 139, 140, 141, 142, 143, 145, 147, 148, 149, 150, 151, 152, 153, 154, 157, 158, 161, 162, 163, 164, 166, 169, 170, 173] bytes=16106
```

Digests of the emitted answers/tactics (copied into `research/receipts/t11_141_3_measurements/`):

```text
4789de0c71aa69ace7c930444b72215718d40b8246c89f19ea47a9fd7ec7e46e  montsqr.answer  (15823 bytes)
00c743e6b8f6a2089ab80fdc6b02934ddc2a2266e04a17ff0fc1facc5d0e3c0d  montmul.answer  (16106 bytes)
```

### 4.2 Kernel capture: square

The capture used the existing driver with the scratch core lemma that defines `bignum_montsqr_p256_unopt_core_mc` as the `mk_sublist_of_mc` `(0, LENGTH unopt_mc - 4)` sublist and binds its value theorem and core exec rule (mirroring the benchmark setup's `mk_sublist_of_mc` binding). The exact command was:

```text
tools/capture_emitted.sh \
  --task arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT \
  --arch arm \
  --object .bench/s2n-bignum/arm/p256/unopt/bignum_montsqr_p256_base.o \
  --query .bench/xcii712/classification/queries/arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT.txt \
  --mode answer \
  --workdir .bench/t11_141_3/capture_montsqr \
  --mc-name bignum_montsqr_p256_unopt_mc \
  --exec-name BIGNUM_MONTSQR_P256_UNOPT_EXEC \
  --lemmas .bench/t11_141_3/arm_core_sqr_lemma.ml \
  --emit-bin .bench/t11_141_3/emit_unopt_wrapper.sh \
  --cap 10G --timeout 900
```

Actual result (verbatim files `capture_montsqr_run2.out`, residual extract `montsqr_residual_goal.txt`, gzipped console `capture_montsqr.emitted.console.gz`):

```text
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"eb6e18dd13d5260c4b005439b8f13877f6e02fdad4495cf51e7d04c3937c2af0","attempt":"f209294dd2b4a40c360a7b55cffa5b1344ce690863ceec2197773b9584fb9af6","subgoals":1,"snapshot_sha256":"d60f038b01b3436d43db7cb4bda3292e40f2e3b88e43662375a0c6fba79eabb3","snapshot_bytes":19441,"verified_close":false}
EMITTED_SUBGOALS=1
```

The simulation runs through state `s124` (the two final stores; `read PC s124 = word (pc + 496)`) and the single residual goal is exactly the Montgomery square postcondition with the machine words still expressed by their accumulator names:

```text
`val (if ~carry_s118 then sum_s113 else sum_s95) +
 2 EXP 64 * val (if ~carry_s118 then sum_s114 else sum_s108) +
 2 EXP 128 * val (if ~carry_s118 then sum_s116 else sum_s109) +
 2 EXP 192 * val (if ~carry_s118 then sum_s117 else sum_s110) =
 (inverse_mod p_256 (2 EXP 256) * a EXP 2) MOD p_256`
```

The residual context contains the complete simulated state facts and accumulator equations (e.g. `read X8 s124 = ...`, `read X9 s124 = ...`, `read (memory :> bytes64 ...) s124 = ...`, and the zero-hypothesis bridges), plus the asserted Karatsuba/product bridge identity. No `CORE_CORRECT`, `CHEAT_TAC` or postcondition weakening is present. Capture cap line (from the gzipped console):

```text
cap.sh: preflight memory available_gb=30 requested_cap_kb=10485760 required_available_kb=31457280 safety_factor=3 verdict=allow override=0
cap.sh: group=1585001 rc=0 sampled_group_peak_rss_kb=235512 max_process_vmhwm_kb=235512 elapsed_s=38.652
```

### 4.3 Kernel capture: product

Exact command (the product counterpart; core lemma `arm_core_mul_lemma.ml`):

```text
tools/capture_emitted.sh \
  --task arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT \
  --arch arm \
  --object .bench/s2n-bignum/arm/p256/unopt/bignum_montmul_p256_base.o \
  --query .bench/xcii712/classification/queries/arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT.txt \
  --mode answer \
  --workdir .bench/t11_141_3/capture_montmul \
  --mc-name bignum_montmul_p256_unopt_mc \
  --exec-name BIGNUM_MONTMUL_P256_UNOPT_EXEC \
  --lemmas .bench/t11_141_3/arm_core_mul_lemma.ml \
  --emit-bin .bench/t11_141_3/emit_unopt_wrapper.sh \
  --cap 9G --timeout 900
```

Actual result (verbatim `capture_montmul.out`, residual extract `montmul_residual_goal.txt`, gzipped console `capture_montmul.emitted.console.gz`):

```text
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"7d428b818bc57f9c19b4c786d3f1ed6e060d128a0034d5ac290b19228dd1b1d0","attempt":"1f33cf3fc0e78b0fbbf8ad9c7ea381fab87ad41c70b8fd9778f21ceac20c36ee","subgoals":1,"snapshot_sha256":"ed09c502c1d4e79512b732b305a817d3af31e4fe1575c8b1a8135c4943739965","snapshot_bytes":25354,"verified_close":false}
EMITTED_SUBGOALS=1
```

Residual goal after simulation through `s175` (`read PC s175 = word (pc + 700)`):

```text
`val sum_s166 +
 2 EXP 64 * val sum_s169 +
 2 EXP 128 * val sum_s170 +
 2 EXP 192 * val sum_s173 =
 (inverse_mod p_256 (2 EXP 256) * a * b) MOD p_256`
```

Capture cap line:

```text
cap.sh: preflight memory available_gb=30 requested_cap_kb=9437184 required_available_kb=28311552 safety_factor=3 verdict=allow override=0
cap.sh: group=1627198 rc=0 sampled_group_peak_rss_kb=320812 max_process_vmhwm_kb=320812 elapsed_s=74.352
```

### 4.4 Exploratory stronger square tail and exact next obstruction

A scratch-only stronger tail (not emitted in `emit.rs`; saved as `exploratory_sqr_desum_attempt.tactic`) was tried for the square with the decoded pre-correction `t = bignum_of_wordlist [sum_s95; sum_s108; sum_s109; sum_s110; sum_s111]` and the standard `EQUAL_FROM_CONGRUENT_MOD_MOD`/`MOD_CASES` correction shape from `MONT_P256_SQR_CLOSE`, using `ACCUMULATOR_ASSUM_LIST(STRIP_ASSUME_TAC o end_itlist CONJ o DESUM_RULE)` to expand the interleaved accumulator equations. The kernel result was:

```text
=== capture exit rc=0 ===
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"eb6e18dd13d5260c4b005439b8f13877f6e02fdad4495cf51e7d04c3937c2af0","attempt":"91fcbca2c9b387e7e91ebfd60bde93ef410840fd8993c5b1cb2866f85b114d5b","reason":"Failure(\"NO_TAC\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
```

Instrumented variants localised the failure to the pre-reduction bound proof `t < 2 * p_256` (the `BOUNDER_TAC` branch after `DESUM_RULE`). With `DESUM_RULE` the goal is a concrete real polynomial in the input words, product words and `bitval` carry bits; `BOUNDER_TAC` does not discharge it (its independent interval bounds are not used together with the word-product identities in the way the optimised `_alt` chain needs), and the congruence branch's `REAL_INTEGER_TAC` then also does not accept the unreduced interleaved accumulator equations. The next mathematical obstruction is therefore exact and named:

1. stage the interleaved scalar product block (`sum_s95`/`sum_s108`/`sum_s109`/`sum_s110`/`sum_s111`) and the `montreds`/`montrede` short reductions into explicit zero-hypothesis identities (the decoded word-list products and the p256 reduction recurrence), rather than one flat `DESUM_RULE` expansion;
2. prove `t < 2 * p_256` and `(2 EXP 256 * t == a EXP 2) (mod p_256)` from those staged facts;
3. prove `carry_s118 <=> t < p_256`, the csel selection `t MOD p_256`, and close with `EQUAL_FROM_CONGRUENT_MOD_MOD` and the inverse-mod relation.

This is research in progress: no `CheckedVerdict`, no hyp=0/frees=0/mask=[1,2,3] claim, and no coverage/ledger change is claimed.

## 5. Regression tests (all sequential, capped, one at a time)

Every command below used `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8` with the cap shown; the verbatim outputs are in `research/receipts/t11_141_3_measurements/`.

- Shape/emit Montgomery unit tests (`tools/cap_cargo.sh --timeout 600 8G -- cargo test --offline --lib montgomery`, file `lib_montgomery.out`):
  ```text
  running 57 tests
  test result: ok. 57 passed; 0 failed; 0 ignored; 0 measured; 1347 filtered out; finished in 0.53s
  ```
- Shared normal-form and arithmetic derivation unit tests (`--lib arith_derive`, file `lib_arith_derive.out`):
  ```text
  running 481 tests
  test result: ok. 481 passed; 0 failed; 0 ignored; 0 measured; 923 filtered out; finished in 3.26s
  ```
- Signed-product module unit tests (`--lib signed_product`, file `lib_signed_product.out`):
  ```text
  running 3 tests
  test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1401 filtered out; finished in 0.00s
  ```
- New T11.141.3 integration test (`--test t11_141_3_scalar_karatsuba`, file `test_t11_141_3_scalar_karatsuba.out`):
  ```text
  running 3 tests
  test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s
  ```
- Signed-product recovery integration test (`--test t11_140_signed_product_recovery`, file `test_t11_140.out`):
  ```text
  running 9 tests
  test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
  ```
- Shared normal forms integration test (`--test t11_139_shared_normal_forms`, file `test_t11_139.out`):
  ```text
  running 13 tests
  test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
  ```
- Real optimisation-object regression (`TEKMERION_REAL_OBJECTS=1 cargo test --offline --test structure_dispatch the_karatsuba_montgomery_recogniser_flips_on_a_real_object -- --ignored`, file `test_structure_real_object.out`):
  ```text
  running 1 test
  test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 37 filtered out; finished in 0.11s
  ```
- Full `structure_dispatch` default suite (`--test structure_dispatch`, file `test_structure_dispatch.out`):
  ```text
  running 38 tests
  test result: ok. 33 passed; 0 failed; 5 ignored; 0 measured; 0 filtered out; finished in 0.42s
  ```
- `emit` binary build (`CARGO_PROFILE_DEV_CODEGEN_UNITS=8 tools/cap_cargo.sh --timeout 300 8G -- cargo build --offline --bin emit`, file `build_emit.out`): exit 0; final `cap.sh: group=1661858 rc=0 ... elapsed_s=0.031` (incremental no-op).

All existing accepted Montgomery routes still emit: the unit test `the_accepted_montgomery_routes_still_emit` and `the_non_alt_montgomery_routes_are_refused_as_cheated_cores` are part of the 57 passing unit tests. No bridge `.ml` file was modified, so no bridge hash changed and no refreeze is needed.

## 6. Honest limits and next steps

- **No kernel closure yet.** Both permitted unoptimised P256 targets produce emitted tactics that simulate the full object slice in the kernel without exceptions and leave a single explicit residual goal; the outcome is `Residual`, `verified_close=false`, not `CheckedVerdict`. No hyp=0/frees=0/mask claim is made.
- **Montgomery arithmetic not yet staged.** The certified recognizer establishes the Karatsuba product-reconstruction relations, but the production close does not yet derive the `montreds`/`montrede` recurrence, the `t < 2 * p_256` bound and the modular congruence from those relations; the exploratory `DESUM_RULE` attempt gives `Failure("NO_TAC")` at the bound branch. This is the exact next obstruction listed in §4.4.
- **Product-reconstruction certificate scope.** The scalar certificate is built from decoded instruction patterns and re-certified through the shared `arith_derive::signed_product` forms; the certificate summary is a form-level certificate, not a machine-instruction-span lemma. The vector basis is a structural vector certificate plus form certification, not yet an instruction-span proof; it is not used by the new emitted close.
- **Scratch capture definitions.** The unoptimised queries name `bignum_mont{mul,sqr}_p256_unopt_core_mc`; the capture supplied the core constant through `arm_core_*_lemma.ml` using `mk_sublist_of_mc (0, LENGTH unopt_mc - 4)`, matching the benchmark setup's core-sublist binding pattern. This was necessary because the capture driver defines only the full object constant; no proof text was read.
- **Host memory.** The 16G cap could not be used because the host had 26–32 GiB available against the 48 GiB 3× requirement; the successful builds/tests used 8–10G with `CARGO_PROFILE_DEV_CODEGEN_UNITS=8`. A future run on a less loaded host should repeat the 16G cap as requested.
- **Next steps.** (1) Decode and stage the scalar product block word lists and short-reduction identities from the certified plan into dedicated zero-hypothesis subgoals; (2) close the square bound/congruence/correction tail with the existing `EQUAL_FROM_CONGRUENT_MOD_MOD`/`MOD_CASES` framework; (3) add the product correction (mask/and path) and repeat for `montmul`; (4) generalise the scalar recognizer beyond P256 only after the width rule and product blocks certify; (5) strengthen the vector certificate to an instruction-span relation before enabling a vector-basis close.
