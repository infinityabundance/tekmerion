# T11.140.3 — General certified signed-product recovery (Karatsuba first application)

- **Date (Coordinated Universal Time):** 2026-12-29
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (HEAD recorded in `anchors_before.txt` / `anchors_after.txt`)
- **Status:** implementation, tests, kernel-lemma check and receipt; no git write operation was performed by this task.
- **Write set:** `src/tools/arith_derive/signed_product.rs` (new), `src/tools/arith_derive/normal_forms.rs`, `src/tools/arith_derive/relationship_discovery.rs`, `src/tools/arith_derive/mod.rs`, `tests/t11_140_signed_product_recovery.rs` (new), `tests/obstruction_relationships.rs`, `tests/xcii713_carry_bound_canonical.rs`, `tools/bridge_signed.ml`, `tools/bridge_signed_check.ml`, this receipt and `research/receipts/t11_140_signed_product_recovery_measurements/`.
- **Measurements:** `research/receipts/t11_140_signed_product_recovery_measurements/` (verbatim command outputs, anchors, memory readings, digests and file sizes). Every file in that directory is below 8,388,608 bytes (largest 784,608 bytes).

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; GMP means GNU Multiple Precision Arithmetic Library; GNU is the Free Software Foundation project name, not expanded here; IPCO means International Conference on Integer Programming and Combinatorial Optimization; VIPR means Verifying Integer Programming Results; MILP means mixed-integer linear programming; SHA-256 means Secure Hash Algorithm 256-bit; JSON means JavaScript Object Notation; ELF means Executable and Linkable Format; API means application programming interface; ABI means application binary interface; RAM means random-access memory; RSS means resident set size; KB means kilobyte; MB means megabyte; GiB means gibibyte; UTC means Coordinated Universal Time; x86 means the Intel x86-64 instruction set family.

## 0. Compliance and resources

- No Python interpreter (`python3` or `python`) was executed for any inspection, measurement, edit, build or verification, and no `.py` file was edited.
- No sealed-reserve target, held-out-marker target or locked proof tree (`.bench/s2n-bignum/*/proofs`) was read, unlocked or spent. The public development query/object for `arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT` and the public squaring analogue were used under `--develop`.
- Heavy commands ran one at a time under a 16 GiB cgroup cap with the validated reserve policy (`tools/cap_rss.sh --timeout ... --policy reserve 16G -- ...`) or a 4 GiB cap for the HOL Light checker. No cap was overridden.
- Memory readings: `free_before.txt` (total 125, used 85, free 15, available 40 GiB; disk 116 GiB), `free_before_bridge.txt` (available 38 GiB), `free_before_targeted.txt` and `free_before_targeted_nff.txt` (available 38 GiB), `free_after.txt` (available 37 GiB; disk 113 GiB). The reserve policy required `available >= cap + 8 GiB`; all runs reported `verdict=allow`.

## 1. Literature grounding

### 1.1 Accessed sources (2026-12-29)

- GNU Multiple Precision Arithmetic Library manual, §15.1.2 "Karatsuba Multiplication", `https://gmplib.org/manual/Karatsuba-Multiplication.html` (accessed 2026-12-29). It states the split form
  `x*y = (b^2+b)*x1*y1 - b*(x1-x0)*(y1-y0) + (b+1)*x0*y0`
  with `b = 2^(k*mp_bits_per_limb)`, explicitly says the term `(x1-x0)*(y1-y0)` "is best calculated as an absolute value, and the sign used to choose to add or subtract", and gives the squaring form `x^2 = (b^2+b)*x1^2 - b*(x1-x0)^2 + (b+1)*x0^2` where the middle term `(x1-x0)^2` "is now always positive".
- Wikipedia, "Karatsuba algorithm", `https://en.wikipedia.org/wiki/Karatsuba_algorithm` (accessed 2026-12-29). It records the Karatsuba–Ofman 1962 publication, the alternative signed form `z4 = (x1-x0)(y1-y0)`, and the sign-magnitude implementation strategy: compute `|z4| = |x1-x0| |y1-y0|` with a fixed-width multiplier, compute the sign of `z4` separately, and sum `z1 = z2 + z0 ± |z4|`.
- Wikipedia, "Toom–Cook multiplication", `https://en.wikipedia.org/wiki/Toom%E2%80%93Cook_multiplication` (accessed 2026-12-29). It describes the recursive `k`-part polynomial split/evaluate/interpolate/recombine scheme, identifies Karatsuba as Toom-2, and notes that evaluated values can be negative.
- K. K. H. Cheung, A. Gleixner, D. E. Steffy, "Verifying Integer Programming Results", arXiv:1611.08832v2, in IPCO 2017, pages 148–160, DOI `10.1007/978-3-319-59250-3_13`; `https://arxiv.org/abs/1611.08832` (accessed 2026-12-29). It motivates independently verifiable certificates for MILP results, a simple sequential statement format with a limited set of inference rules, and an independent verification tool (VIPR) that checks certificates without reproducing the solver.
- Wikipedia, "Cutting-plane method", `https://en.wikipedia.org/wiki/Cutting-plane_method` (accessed 2026-12-29). It describes Gomory's integer cuts derived from integer rounding of a simplex tableau row and the fact that a fractional relaxation optimum must be separated from integer feasible points by an integer cut.

### 1.2 Knowledge-based citations

- A. A. Karatsuba and Y. P. Ofman, "Multiplication of Many-Digital Numbers by Automatic Computers", Proceedings of the USSR Academy of Sciences, 145 (1962), 293–294; translation in Physics–Doklady 7 (1963), 595–596 (bibliographic data also surfaced by the accessed Karatsuba page).
- D. E. Knuth, *The Art of Computer Programming*, Volume 2: Seminumerical Algorithms, Section 4.3.3 (Karatsuba multiplication), cited by the accessed GMP manual page.
- R. E. Gomory, "Outline of an algorithm for integer solutions to linear programs", Bulletin of the American Mathematical Society, 64 (1958), 275–278; and R. E. Gomory, "Solving linear programming problems in integers", in *Combinatorial Analysis*, Proceedings of the Tenth Symposium in Applied Mathematics (1960), 211–215 (knowledge-based citation for integer rounding cuts).
- V. Chvátal, "Edmonds polytopes and a hierarchy of combinatorial problems", Discrete Mathematics, 4 (1973), 305–337 (knowledge-based citation for the Chvátal–Gomory integer rounding closure). The principle used here is that a rational Farkas combination certifies linear consequences over the rationals, while an integer conclusion can require integer rounding/congruence reasoning; hence the shared certifier keeps `find_certificate_with_budgets` exact over the rationals, requires exact supplied nonnegativity witnesses for bounds, and performs exact integer monomial/ring checks rather than floating-point or simulation inference.

## 2. Investigation on the permitted unoptimised `montmul_p256` development implementation

### 2.1 Public inputs and policy confirmation

The public development query and object resolve to:

```text
task:   arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT
query:  .bench/xcii712/classification/queries/arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT.txt
        09e150562961955d41864412391192e127455536e636a7d786890bb3b5a13248
object: .bench/s2n-bignum/arm/p256/unopt/bignum_montmul_p256_base.o
        b6e1538e092564ae7ef9d5b8d1746d0885610bacfedafde543d80e978f7c52d0
source: .bench/s2n-bignum/arm/p256/unopt/bignum_montmul_p256_base.S
        d429d466901e1249100a028bccb6a61ee5e618fa388ef73ab7577865211b6451
```

`investigation_inputs.txt` records `grep -c` = 0 for this task id in every `research/axis-a/sealed-reserve*.json` file (including `sealed-reserve.json` and `sealed-reserve-spent.json`) and records that the public query contains none of the default held-out markers (`25519`, `secp256k1`, `p256k1`, `sm2`). The squaring analogue `arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT` has the same zero sealed-reserve counts and no held-out marker (`investigation_montsqr_inputs.txt`).

### 2.2 Current emitter outcome (permitted development mode)

Command (run through the reserve-pattern cap):

```text
tools/cap_rss.sh --timeout 300 --policy reserve 16G -- \
  env -u TEKMERION_CAP_CGROUP_ONLY -u TEKMERION_CAP_CGROUP_REPO \
      -u TEKMERION_CAP_CGROUP_OWNER_PID CARGO_PROFILE_DEV_DEBUG=0 \
      CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
  target/debug/emit \
    --task arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT \
    --query .bench/xcii712/classification/queries/arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT.txt \
    --object .bench/s2n-bignum/arm/p256/unopt/bignum_montmul_p256_base.o \
    --theorem BIGNUM_MONTMUL_P256_UNOPT_CORRECT \
    --dev-object-root .bench/s2n-bignum/arm/p256/unopt \
    --develop --plan-only --lattice-preflight
```

Verbatim output (`emitter_unopt_p256_plan_only.out`):

```text
mem_policy: policy=reserve exclusive_host=0 cap_bytes=17179869184 cap_kb=16777216 available_bytes=40808611840 available_kib=39852160 available_gib=38.006 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=25769803776 required_available_kb=25165824 max_safe_cap_bytes=32218677248 max_safe_cap_gb=30 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/app-dev.zed.Zed@6d572ca93f7f4a14b434debe2261a37f.service cgroup_current_bytes=88387043328 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none
cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied (memory is enforced by the outer cgroup v2 memory.max)
ROUTE_REASON reason=montgomery-karatsuba-no-vector-product op=montmul limbs=4
REFUSED by structure: "arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-karatsuba-no-vector-product)
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2601117-i15182632.scope rss_cap_bytes=17179869184 rss_cap=16G rc=1 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=7569408 memory.peak_kb=7392 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=2601092 rc=1 sampled_group_peak_rss_kb=11608 max_process_vmhwm_kb=4464 elapsed_s=0.064 rlimit_as=disabled
rc=1
```

The same shape is refused for the permitted unoptimised squaring development object (`emitter_unopt_p256_montsqr_plan_only.out`):

```text
ROUTE_REASON reason=montgomery-karatsuba-no-vector-product op=montsqr limbs=4
REFUSED by structure: "arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT" (montsqr) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-karatsuba-no-vector-product)
```

For contrast, the already-supported public development fixture `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` still takes the word-carry route and returns `rc=0` (`emitter_montmul_p256_alt_fixture_plan_only.out`):

```text
ROUTE_SELECTION basis=conclusion class=montgomery
ROUTE_REASON reason=montgomery idiom=montgomery-word-carry op=mul almost=false product=1..101 reduction=62..101 correction=102..111 rotation=None..None selects=4 interface="t + m*n = 0 (mod 2^64) per word with m = t0*n' (mod 2^64); 2^L*t = x*y (mod p), t < 2*p; correction selects t or t-p"
PLAN_ONLY arch=arm task=arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT op=montmul out=unwritten
rc=0
```

### 2.3 Exact obstruction and missing signed-product facts

The refusal is produced in `src/tools/shape.rs::classify_mont_karatsuba`. After checking the limb count and the sign-magnitude cross (`cneg`/`csetm`/`cinv`/`eor`), it requires `has_vector_partial_product(steps)` (`rev64`/`uzp1`/`uzp2`/`uaddlp`/`usra`, or a vector-destination `mul`/`umlal`/`umull`). The unoptimised scalar `bignum_montmul_p256_base.o` uses the scalar `muldiffn` macro (`subs`/`cneg`/`csetm`/`mul`/`umulh`/`cinv`/`eor`) and has no vector partial-product relation, so the classifier returns `montgomery-karatsuba-no-vector-product` before any close.

The missing or unconnected facts are therefore:

1. the scalar Karatsuba product split `(a0 + B*a1)(b0 + B*b1) = P0 + B*(P0 + P2 + D) + B^2*P2` with the signed `D = (a1-a0)(b0-b1)`;
2. the signed differences `d_a = a1-a0`, `d_b = b0-b1` with absolute magnitudes `m_a = |d_a|`, `m_b = |d_b|`, borrow/sign bits `s_a`, `s_b` and the exact sign-magnitude relations `d = (-1)^s m` with `m >= 0`;
3. the sign masks `mask = (2^width - 1)*s` and conditional-negation value relations for the `cneg`/`eor`/`cinv` sign-register construction;
4. the exact expansion `D = a1*b0 + a0*b1 - a1*b1 - a0*b0` and the relation between the computed magnitude product and its mathematically correct sign `signed_magnitude_product = (-1)^(s_a xor s_b) * m_a * m_b`.

The emitter does not consume signed-product forms on this route. No emitter source was changed for this task.

## 3. Shared certified signed-product forms and production wiring

### 3.1 New module and first-class types

New production module `src/tools/arith_derive/signed_product.rs` (1994 lines, 72,225 bytes), registered as `mod signed_product;` and re-exported with `pub use signed_product::*;` in `src/tools/arith_derive/mod.rs`. It extends the existing normal-form and relationship architecture; it introduces no separate solver and no external dependency.

- **`ConditionalNegationForm`** — `width_bits`, exact `mask_constant = 2^width - 1`, `input`, `sign_bit`, `sign_complement`, `mask`, `masked` (a `SignedMonomial` `sign_bit*input`), `output`, optional word `wrap` and optional `range_complement`. Certified linear relations:
  `sign_bit + sign_complement = 1`; `mask = (2^width - 1)*sign_bit`; signed value `output = input - 2*masked` or word value `output + 2^width*wrap = input + mask - 2*masked + sign_bit`; optional range `output + range_complement = 2^width - 1`. Required supplied nonnegativity witnesses: `sign_bit`, `sign_complement`, and the word output/wrap/range atoms when present.
- **`SignedDifferenceForm`** — `d = x1 - x0` via `difference - minuend + subtrahend = 0`, `m = |d|` via the embedded conditional negation with `sign_bit` and `masked_magnitude = sign_bit*magnitude`, exact sign relation `difference - magnitude + 2*masked_magnitude = 0`, sign mask and bit-domain relations; supplied nonnegativity witness required for `magnitude` and both sign-bit atoms.
- **`SignedProductForm`** — factor roles `a0, a1, b0, b1`, two `SignedDifferenceForm`s, four declared product monomials `a1*b0`, `a0*b1`, `a1*b1`, `a0*b0`, `signed_product = d_a*d_b`, `magnitude_product = m_a*m_b`, `sign_and = s_a*s_b`, product sign bit/complement/mask and masked magnitude product, and the product conditional-negation output `signed_magnitude_product`. Certified relations (14): both difference forms (4 each), exact expansion `D - a1*b0 - a0*b1 + a1*b1 + a0*b0 = 0`, sign combination `s - s_a - s_b + 2*(s_a*s_b) = 0`, computed-sign equality `D - signed_magnitude_product = 0`, and the product conditional-negation relations (3). Supplied nonnegativity witnesses cover both magnitudes, both sign bits/complements, the product sign bit/complement and the magnitude product.
- **`KaratsubaReconstructionForm`** — `base_bits` with exact `base = 2^base_bits`, an embedded `SignedProductForm`, and `left_combined`, `right_combined`, `product`. Certified relations (17): the signed-product relations plus `left_combined = a0 + B*a1`, `right_combined = b0 + B*b1`, and `product - (1+B)*P0 - B*D - (B+B^2)*P2 = 0`. `P0 = a0*b0`, `P2 = a1*b1` and `D` are the shared signed-product monomials.

Every linear relation is certified by the existing exact span certifier: a local thin wrapper calls `certify_relation`, which calls `find_certificate_with_budgets(&semantics.facts, relation, budgets)` and returns `VerificationEvidence::ExactLinearSpan`. No concrete assignment is a premise. In addition, the module performs bounded exact monomial normalisation (`MAX_SIGNED_MONOMIAL_TERMS = 64`, `MAX_SIGNED_MONOMIAL_EXPONENT = 8`) to check the ring identities `(a1-a0)(b0-b1) = a1*b0 + a0*b1 - a1*b1 - a0*b0`, `(1-2s_a)(1-2s_b) = 1-2(s_a+s_b-2s_a s_b)`, and `(a0+B a1)(b0+B b1) = P0 + B*(P0+P2+D) + B^2*P2`; this is deterministic structural checking, not a solver.

First-class integration:

- `ArithmeticNormalForm` and `CertifiedNormalForm` gain `SignedDifference`, `ConditionalNegation`, `SignedProduct` and `KaratsubaReconstruction` variants, handled by the one core verifier `certify_normal_form` and `MachineSemantics::certify_normal_form`.
- `RelationshipClass::SignedProduct`, `RelationshipCandidate::SignedProduct { form }`, and `VerificationEvidence::CertifiedSignedProduct(Box<CertifiedSignedProduct>)` are handled by `MachineSemantics::verify_candidate` through `verify_signed_product_candidate`; the primary adopted relation is the exact expansion relation and the full composite certificate is attached as evidence.
- Generic recovery helpers: `MachineSemantics::certify_signed_difference`, `certify_conditional_negation`, `certify_signed_product`, `certify_karatsuba_reconstruction`, `recover_signed_product_forms`, and `RecoveredSignedProductForms::recover`; no family-specific duplication and no family/target/modulus/register/atom-name literal in the module (verified by a source-scan negative test).

Fail-closed refusals include wrong sign (`NotEntailed`/`FalseUnderFacts`), negative magnitude witness (`NegativeNonnegativityWitness`), missing witness (`MissingNonnegativityWitness`), missing mask/bit link (`NotEntailed`), width mismatch (`SignedFormWidthMismatch`), malformed mask/Base constant (`MalformedSignedConstant`), monomial/role mismatch (`MonomialMismatch`, `InvalidAtomRole`), empty atom (`EmptyAtom`), relation/atom budget stops (`StepBudgetExceeded`, `RelationNotCertified { reason: Budget(_) }`), invalid budgets and composed-form mismatch (`SignedFormMismatch`).

### 3.2 Kernel-certified relationship

Existing zero-hypothesis lemmas cited from `tools/bridge_signed.ml`: `BRIDGE_SIGN_MAGNITUDE_DIFF`, `BRIDGE_SIGN_MAGNITUDE_PRODUCT`, `BRIDGE_SIGN_REGISTER`, `BRIDGE_KARATSUBA_PRODUCT`. Four generic zero-hypothesis ring lemmas were added to `tools/bridge_signed.ml`:

```text
BRIDGE_SIGNED_PRODUCT_EXPANSION
  !(a0:real) (a1:real) (b0:real) (b1:real).
  (a1 - a0) * (b0 - b1) = a1 * b0 + a0 * b1 - a1 * b1 - a0 * b0
BRIDGE_SIGN_FACTOR_LINEAR
  !s m:real. (s = &0 \/ s = &1)
  ==> ((if s = &0 then m else --m) = (&1 - &2 * s) * m)
BRIDGE_SIGN_XOR_FACTOR
  !(s_a:real) (s_b:real).
  (&1 - &2 * (s_a + s_b - &2 * s_a * s_b)) =
  (&1 - &2 * s_a) * (&1 - &2 * s_b)
BRIDGE_KARATSUBA_RECONSTRUCTION
  !(B:real) (a0:real) (a1:real) (b0:real) (b1:real).
  (a0 + B * a1) * (b0 + B * b1) =
  a0 * b0 + B * (a0 * b0 + a1 * b1 + (a1 - a0) * (b0 - b1)) +
  B pow 2 * (a1 * b1)
```

`tools/bridge_signed_check.ml` prints the four new `hyps=0` lines. The checker ran under a 4 GiB cgroup cap using the readable benchmark-tree `arm/proofs/base.ml` copy under `.bench/s2n-bignum-bench/s2n-bignum` (identical SHA-256 `4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0` to the other readable copies; the locked `.bench/s2n-bignum/*/proofs` tree was not read). Verbatim key output (`bridge_signed_check.out`):

```text
INLINED lines=43894
COMPILED check.exe
RUN rc=0
BRIDGE_UMULL32_LIFT hyps=0
BRIDGE_SHL33_MOD hyps=0
BRIDGE_WORD_SPLIT32 hyps=0
BRIDGE_SQR2_DIAGONAL hyps=0
BRIDGE_SQR2_SPLIT hyps=0
BRIDGE_BORROW_TELESCOPE hyps=0
BRIDGE_BORROW_MAGNITUDE hyps=0
BRIDGE_KARATSUBA_RECOMBINE hyps=0
BRIDGE_KARATSUBA_RECOMBINE_POW2 hyps=0
BRIDGE_SIGN_MAGNITUDE_DIFF hyps=0
BRIDGE_SIGN_REGISTER hyps=0
BRIDGE_SIGN_MAGNITUDE_PRODUCT hyps=0
BRIDGE_KARATSUBA_PRODUCT hyps=0
BRIDGE_SIGNED_PRODUCT_EXPANSION hyps=0
BRIDGE_SIGN_FACTOR_LINEAR hyps=0
BRIDGE_SIGN_XOR_FACTOR hyps=0
BRIDGE_KARATSUBA_RECONSTRUCTION hyps=0
BRIDGE_SIGNED_CHECKS_DONE
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2594277-i15129586.scope rss_cap_bytes=4294967296 rss_cap=4G rc=0 memory.max=4294967296 memory.swap.max=0 memory.peak_bytes=2057121792 memory.peak_kb=2008908 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=2594252 rc=0 sampled_group_peak_rss_kb=1767916 max_process_vmhwm_kb=1601384 elapsed_s=80.586 rlimit_as=disabled
```

All 17 printed lemmas report `hyps=0` and the driver reaches `BRIDGE_SIGNED_CHECKS_DONE` with `RUN rc=0` (0 failures). New source hashes: `tools/bridge_signed.ml` `9a8eeec8a3f0994b8488cfe7a011961b3bf5d9b3e028b9b2ed102f764314a959`, `tools/bridge_signed_check.ml` `dc5747d28dc85a5494f9d2a31f5e4f5636e2b7a6441d040675a562f31aa9385e`. No refreeze was performed; `research/sealed/frozen.json` remains `840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107` in both `anchors_before.txt` and `anchors_after.txt`.

## 4. Tests

New integration file `tests/t11_140_signed_product_recovery.rs` (1378 lines, 49,774 bytes), 9 tests:

- `conditional_negation_certifies_signed_and_word_forms` — signed and word conditional negation, exact mask/value/range relations, concrete bit/orientation evaluations;
- `signed_difference_certifies_both_sign_orientations` — positive, negative and zero differences, exact `d = (-1)^b m`, mask and witness evidence;
- `signed_product_certifies_expansion_and_sign_relation` — 14 exact relations, expansion and sign-combination/signed-magnitude relations, mixed and both-negative concrete assignments, first-class relationship verification and adoption through `discover_relationships`;
- `karatsuba_reconstruction_certifies_polynomial_identity` — 17 exact relations, concrete reconstruction evaluation, recovery of both product and Karatsuba certified forms;
- `shared_certifier_reuses_forms_across_two_shapes` — 64-bit rectangular multiplication and 32-bit Montgomery-style product/reduction context (different widths, bases, role atoms and additional exact reduction/quotient facts), with one form record re-certified against reordered/extended semantics;
- `signed_forms_refuse_wrong_sign_and_missing_links` — wrong difference sign, wrong product sign, missing sign-mask relation, missing bit-domain relation, negative witness, missing witness, contradictory facts and empty-semantics pointwise refusal;
- `signed_forms_refuse_width_constant_and_role_mismatches` — width mismatch, width out of budget, malformed mask constant, malformed/zero Karatsuba base, swapped monomial operands, empty/duplicate atoms, mismatched embedded product, role collision;
- `signed_forms_are_bounded_deterministic_and_fail_closed_in_discovery` — relation and atom budget stops, invalid budgets, repeated-certification determinism, relationship `NotEntailed`/`FalseUnderFacts`, budget propagation and `InvalidCandidate`;
- `signed_product_module_has_no_target_modulus_or_register_literals` — source-scan negative control over `signed_product.rs`.

Module unit tests in `signed_product.rs` add three tests (mask constant, monomial rendering/matching, polynomial normalisation ring identities).

Commands and verbatim results (all capped):

New integration test (`new_test.out`):

```text
     Running tests/t11_140_signed_product_recovery.rs (target/debug/deps/t11_140_signed_product_recovery-af2499438fe02334)

running 9 tests
test conditional_negation_certifies_signed_and_word_forms ... ok
test karatsuba_reconstruction_certifies_polynomial_identity ... ok
test shared_certifier_reuses_forms_across_two_shapes ... ok
test signed_difference_certifies_both_sign_orientations ... ok
test signed_forms_are_bounded_deterministic_and_fail_closed_in_discovery ... ok
test signed_forms_refuse_width_constant_and_role_mismatches ... ok
test signed_forms_refuse_wrong_sign_and_missing_links ... ok
test signed_product_certifies_expansion_and_sign_relation ... ok
test signed_product_module_has_no_target_modulus_or_register_literals ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
```

Unit tests (`unit_tests.out`):

```text
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1394 filtered out; finished in 0.00s
```

Targeted affected tests with `--no-fail-fast` (`targeted_tests_nff.out`):

```text
     Running tests/obstruction_relationships.rs (target/debug/deps/obstruction_relationships-2232bf9e4abf8891)
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/t11_139_counterexample_refinement.rs (target/debug/deps/t11_139_counterexample_refinement-03354f9ef76ffe3c)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests/t11_139_shared_normal_forms.rs (target/debug/deps/t11_139_shared_normal_forms-a4363d2db1732948)
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
     Running tests/t11_140_signed_product_recovery.rs (target/debug/deps/t11_140_signed_product_recovery-af2499438fe02334)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
     Running tests/tools_arith_derive.rs (target/debug/deps/tools_arith_derive-1758427b530bf0b4)
test result: ok. 186 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.24s
     Running tests/xcii713_carry_bound_canonical.rs (target/debug/deps/xcii713_carry_bound_canonical-bb0c9708050097a9)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

`tests/t11_118_19_production_convergence.rs` has one pre-existing out-of-scope failure in the working tree, caused by the orchestrator's uncommitted `research/axis-a/coverage-summary.json` change from `official_accepted = 286` to `287`; the test hard-codes `286` at `tests/t11_118_19_production_convergence.rs:964`. This task did not edit `coverage-summary.json`, any admission/coverage ledger, or that test. Verbatim failure (`targeted_tests_nff.out`, also `out_of_scope_coverage_mismatch.txt`):

```text
     Running tests/t11_118_19_production_convergence.rs (target/debug/deps/t11_118_19_production_convergence-49e15cb9b35a6336)
test protected_evaluation_is_blocked_by_private_validation_and_coverage_is_unchanged ... FAILED
...
thread 'protected_evaluation_is_blocked_by_private_validation_and_coverage_is_unchanged' (2599194) panicked at tests/t11_118_19_production_convergence.rs:964:5:
assertion `left == right` failed
  left: 287
 right: 286
...
test result: FAILED. 8 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
```

The targeted run cap line (`targeted_tests_nff.out`) is:

```text
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2599054-i15192231.scope rss_cap_bytes=17179869184 rss_cap=16G rc=101 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=206479360 memory.peak_kb=201640 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=2599029 rc=101 sampled_group_peak_rss_kb=232328 max_process_vmhwm_kb=181328 elapsed_s=3.534 rlimit_as=disabled
```

## 5. Measured capability expansion and honest limits

- **Emitter capability:** no emitter source was changed. Current development plan-only emission for the permitted unoptimised `montmul_p256` and `montsqr_p256` objects still returns `REFUSED by structure ... reason=montgomery-karatsuba-no-vector-product`; the supported word-carry `montmul_p256_alt` fixture still returns `rc=0`. The measured number of newly emitted production rows is 0. The earlier 48-row estimate remains a research hypothesis, not an acceptance result.
- **Shared certifier capability:** the same `certify_normal_form`/`MachineSemantics` verifier and the same `RecoveredSignedProductForms` recovery helper accept and certify the signed-difference, conditional-negation, signed-product and Karatsuba forms in the abstract 64-bit rectangular multiplication shape and the 32-bit Montgomery-style product/reduction context, and reuse one form record against reordered/extended semantics. This is a mathematical/certificate capability expansion in `arith_derive`, not a coverage or admission claim.
- **Remaining blocker:** production wiring of the emitter route to recover the scalar signed differences, sign masks, conditional negations and product monomials from decoded/machine semantics and lower them into the shared signed-product forms. The existing `classify_mont_karatsuba` gate still requires a vector partial-product relation for this scalar object, and the scalar close is not emitted. Until that route consumes the shared forms, no coverage/admission row moves.
- **Shape coverage limit:** the cross-shape test covers rectangular 64-bit multiplication and a 32-bit Montgomery-style product/reduction context. A literal shared-operand Karatsuba square (`b0 = a0`, `b1 = a1`, with the two sign bits complementary) was not added as a separate form shape because the current role validation requires distinct factor/role atoms; Karatsuba square instances can use the same product identity with independent role copies. This is stated as a limit, not claimed as tested.
- **No refreeze and no coverage claim:** `research/sealed/frozen.json` still has SHA-256 `840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107`; the new bridge source hashes are recorded for the orchestrator's single refreeze. No coverage, admission, observation, expected-statement, artifact-binding, sealed-reserve or official-eval ledger was modified.

## 6. Lints and final checks

Verbatim outputs after adding this receipt are stored in `receipt_lint_research_receipts.out` and `receipt_lint_root.out`:

```text
$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ target/debug/receipt_lint .
receipt_lint: 0 offender(s), 2 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion
```

## 7. Files changed or added in the working tree (no git write)

Digests and sizes are recorded in `research/receipts/t11_140_signed_product_recovery_measurements/file_digests.txt`; source table:

| path | bytes | SHA-256 |
|---|---:|---|
| `src/tools/arith_derive/signed_product.rs` | 72225 | `f2149998908bca1b7f7f36f085bef88096e1566c1c682cfde329bce67527201f` |
| `src/tools/arith_derive/normal_forms.rs` | 113314 | `01eb91e32e677c38eae8c1d05f75016b448f4cadaee1ce8f31dc619f605e8fe7` |
| `src/tools/arith_derive/relationship_discovery.rs` | 74188 | `570408b9f1a46ead81e79424bf84a522adc0b8bffa2ff8293560431a959b2cf2` |
| `src/tools/arith_derive/mod.rs` | 23499 | `8a60b5c3ad651b54d8ac0c7460a9bb5b9a998a9948df473bc998d82460b03460` |
| `tests/t11_140_signed_product_recovery.rs` | 49774 | `76beb9073d3924320ea0928b86d15fbc127ea49f41700e3aef90ce2b09f3377e` |
| `tests/obstruction_relationships.rs` | 35096 | `c02a26b8f2dcf24e3a987a9887f35fefce31110696c58d8042903f06177368d5` |
| `tests/xcii713_carry_bound_canonical.rs` | 32180 | `6efb57a824e9787960caaf44c86c9ce5f5f16a0b40e70a569249c8d436e2f411` |
| `tools/bridge_signed.ml` | 13336 | `9a8eeec8a3f0994b8488cfe7a011961b3bf5d9b3e028b9b2ed102f764314a959` |
| `tools/bridge_signed_check.ml` | 2106 | `dc5747d28dc85a5494f9d2a31f5e4f5636e2b7a6441d040675a562f31aa9385e` |

All listed files are below 8,388,608 bytes. Measurement files are listed with sizes in `file_digests.txt`; the largest is `bridge_signed_check.out` at 784,608 bytes.

## 8. Anchors

`anchors_before.txt` and `anchors_after.txt` are stored in the measurement directory. Relevant values:

```text
$ git --no-pager rev-parse HEAD
1d047a7da92e012dd72ec894a718745e87b470cc
$ git --no-pager branch --show-current
staging
$ sha256sum research/sealed/frozen.json tools/bridge_signed.ml tools/bridge_signed_check.ml target/debug/emit target/release/emit
840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107  research/sealed/frozen.json
a5e0d8706a280700dbeb0262249f3c0cd77886ae09798adaf067b1a3c90c567d  target/debug/emit
8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75  target/release/emit
```

The `target/debug/emit` binary was rebuilt by the test build with the new library module but no emitter source was changed; `target/release/emit` is unchanged. `anchors_before.txt` records the pre-change bridge hashes (`b4e66259...`, `f53b94e4...`) and the same frozen manifest hash `840f5b0f...`.
