# XCII.116 — exact polynomial coefficients and a structural discharge

**Task.** T11.21.1 (P0) and T11.21.5. `BasePoly` coefficients were `Vec<i64>` with
ordinary integer arithmetic, so `(2^32)^2` wrapped and a checker could accept an
identity true modulo `2^64` but false over ℤ. `ZeroCarryWitness` recorded
`kernel_checked = false` on the typed-obligation path, so pending and discharged
initialisation were distinguished by a boolean rather than by the type.

**Outcome in one line.** Coefficients are now exact `ExactInt`s (arbitrary
precision); the four adversarial tests pass in debug and release; `Discharge` is a
two-variant type (`CheckedByKernel` / `PendingInProof`) and `Established` cannot be
built without naming one. `src/tools/emit.rs` was not touched, all six anchors are
byte-identical, the full suite is green, clippy is clean, and the ledger is
unchanged at 253 accepted.

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          59           2           1          61          65
Swap:            125           0         125
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          60           6           1          57          65
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 65/3 G) = 12G`. Every build, test and
clippy run went through `tools/cap.sh 12G --`; every emit through
`tools/cap.sh --timeout 300 4G --`, one at a time. Disk:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  163G  88% /mnt/1tb_kingston
```

No network, no HOL rebuild, no proof ran.

---

## 2. T11.21.1 — exact coefficients

### 2.1 The integer representation

`src/tools/arith_derive.rs` gains `ExactInt`, a minimal signed arbitrary-precision
integer:

```rust
pub struct ExactInt {
    negative: bool,
    limbs: Vec<u64>, // little-endian, no trailing zero limb
}
```

The representation is canonical: zero has no limbs and is never negative, and
`limbs` never has a trailing zero limb. Operations are exact, with no wrapping or
checked-width fallback:

| operation | implementation |
|---|---|
| `add` / `sub` | sign-aware magnitude add/subtract |
| `neg` | flips the sign; zero stays zero |
| `mul` | schoolbook `u64`×`u64` with a `u128` accumulator and carry propagation |
| `cmp` (`Ord`) | sign first, then magnitude length, then limb comparison |
| `is_zero` | `limbs.is_empty()` |
| `to_string` (`Display`) | repeated division of the magnitude by `10^19`, chunks zero-padded to 19 digits |
| `gcd` / `div_exact` | binary long division; `None` when the division is inexact |

`BasePoly` now stores `Vec<ExactInt>`; its `add`, `neg`, `scale` and `mul` use the
exact operations, and its `content`, `divide_exact` and `as_constant` are exact
too. `compose` divides the multiplier pair by the exact gcd and
`EliminationCertificate::check` compares exact coefficient values. There is no
`i64` coefficient path left.

`madd`'s `B^2 = 2^128` is representable: `B` is `ExactInt::from_u128(1 << 64)` and
`B.mul(&B)` produces `2^128` exactly. The alternative (checked fixed-width with a
typed refusal) was not needed because arbitrary precision was chosen.

### 2.2 The four tests

They live in the library unit-test module so the requested command runs them under
both profiles. Every test name below appears in both tails.

`cargo test --offline --lib arith_derive` (debug):

```
running 10 tests
test tools::arith_derive::tests::a_chain_without_a_carry_is_refused ... ok
test tools::arith_derive::tests::b_squared_is_two_to_the_128 ... ok
test tools::arith_derive::tests::a_polynomial_larger_than_i64_round_trips_through_the_certificate ... ok
test tools::arith_derive::tests::an_established_carry_names_its_discharge_and_omits_c_0 ... ok
test tools::arith_derive::tests::a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness ... ok
test tools::arith_derive::tests::the_square_of_two_to_the_thirty_two_is_exact ... ok
test tools::arith_derive::tests::conflicting_forms_are_refused ... ok
test tools::arith_derive::tests::an_adcs_lifts_to_the_add_recurrence ... ok
test tools::arith_derive::tests::unestablished_retains_c_0 ... ok
test tools::arith_derive::tests::the_composed_coefficient_b_minus_one_is_exact ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 427 filtered out; finished in 0.00s
```

`cargo test --offline --release --lib arith_derive` (release):

```
running 10 tests
test tools::arith_derive::tests::a_chain_without_a_carry_is_refused ... ok
test tools::arith_derive::tests::a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness ... ok
test tools::arith_derive::tests::a_polynomial_larger_than_i64_round_trips_through_the_certificate ... ok
test tools::arith_derive::tests::an_established_carry_names_its_discharge_and_omits_c_0 ... ok
test tools::arith_derive::tests::b_squared_is_two_to_the_128 ... ok
test tools::arith_derive::tests::conflicting_forms_are_refused ... ok
test tools::arith_derive::tests::an_adcs_lifts_to_the_add_recurrence ... ok
test tools::arith_derive::tests::the_square_of_two_to_the_thirty_two_is_exact ... ok
test tools::arith_derive::tests::unestablished_retains_c_0 ... ok
test tools::arith_derive::tests::the_composed_coefficient_b_minus_one_is_exact ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 427 filtered out; finished in 0.00s
```

What each test pins:

- `the_square_of_two_to_the_thirty_two_is_exact` — `BasePoly::constant(1 << 32)`
  squared has decimal coefficient `18446744073709551616` (`2^64`), is nonzero and
  positive. In `i64` it wrapped to zero.
- `b_squared_is_two_to_the_128` — `B = 2^64`; `B*B` prints
  `340282366920938463463374607431768211456` (`2^128`); it also checks signed
  subtraction and ordering (`5 - 7 = -2`, `-3 < 2`).
- `the_composed_coefficient_b_minus_one_is_exact` — from the two-write composition,
  the shared carry's coefficient is the polynomial `[-1, +1]`; evaluated at
  `B = 2^64` it is `18446744073709551615` (`2^64 - 1`, larger than `i64::MAX`).
- `a_polynomial_larger_than_i64_round_trips_through_the_certificate` — a
  certificate with coefficient `2^128`, multiplied by `2`, replays exactly and the
  result coefficient prints `680564733841876926926749214863536422912` (`2^129`).

---

## 3. T11.21.5 — pending vs discharged is structural

`kernel_checked: bool` is gone. The witness carries:

```rust
pub enum Discharge {
    CheckedByKernel(CheckedTheoremId),   // a CheckedVerdict exists
    PendingInProof(ObligationId),        // the emitted proof carries the obligation
}

pub struct ZeroCarryWitness {
    obligation: ObligationId,
    discharge: Discharge,
    boundary: ProgramPointId,
    state: StateVersionId,
}
```

- `from_checked_verdict` builds `Discharge::CheckedByKernel(theorem_identity)`.
- `from_preamble_obligation` builds `Discharge::PendingInProof(obligation_id)`.
- `discharge()` returns the variant; `is_kernel_checked()` is
  `matches!(discharge, Discharge::CheckedByKernel(_))`.
- `theorem()` returns `Some(&CheckedTheoremId)` only for the kernel-checked
  variant.
- The payloads (`CheckedTheoremId`, `ObligationId`) have private constructors, and
  `ZeroCarryWitness` has private fields, so `InitialCarry::Established(witness)`
  cannot be forged without naming a discharge. The negative half is a
  `compile_fail` doctest on `InitialCarry` (and on `ZeroCarryWitness`); both ran
  and passed in the doc-test target.
- `InitialCarry::Established` omits `c_0` (both discharge variants are established);
  `InitialCarry::Unestablished` retains `c_0`.

Tests:

```
test a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness ... ok
test an_established_carry_names_its_discharge_and_omits_c_0 ... ok
test unestablished_retains_c_0 ... ok
```

The first asserts `!is_kernel_checked()`, `PendingInProof("initialization/preamble")`,
and `theorem().is_none()` for the preamble witness, then `CheckedByKernel` and
`theorem() == "PREAMBLE_ZERO_CONFIRMED"` for a witness minted from a real
`CheckedVerdict`, and that the two discharges are unequal. The second asserts an
`Established(PendingInProof)` witness omits `c_0`. The third asserts
`Unestablished` retains it.

The existing integration test `a_validated_witness_omits_the_initial_boundary`
still asserts `!preamble_witness().is_kernel_checked()`, and
`an_unvalidated_obligation_retains_the_initial_boundary` is the independent
`c_0`-retention check.

`src/tools/emit.rs` compiles unchanged: it calls
`ZeroCarryWitness::from_preamble_obligation` and
`InitialCarry::Established`, both of which kept their signatures. No call-site
change was forced.

---

## 4. Non-regression

### 4.1 Six anchors byte-identical

Rebuilt `target/debug/emit` and `target/debug/emit_x86`, then re-emitted all six
answers (one capped process at a time):

```
$ sha256sum .bench/xcii116/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

Each file is `cmp`-identical to the XCII.115 snapshot in `.bench/xcii115/anchors/`.

### 4.2 Full suite

```
$ tools/cap.sh 12G -- cargo test --offline
...
test result: ok. 6 passed; 0 failed; 1 ignored; ...   (doc tests, incl. both compile-fail doctests)
cap.sh: group=1196571 rc=0 ...
```

Aggregate over the 99 test invocations: **1131 passed, 0 failed, 7 ignored**; rc =
0; no `FAILED` line and no `panicked at`. The derived-invariant binary passed 19/19
(the six composition/certificate tests plus the pre-existing ones). The ledger
binary passed 7/7, including `accepted_count_matches_the_verdict_csvs`, so the
ledger is untouched at **253 accepted**.

### 4.3 Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.87s
cap.sh: group=1195822 rc=0 ...
```

rc = 0, no warning.

---

## 5. Diff

```
 CHANGELOG.md                |  22 ++
 TODO.md                     |  29 ++-
 src/tools/arith_derive.rs   | 796 +++++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 tests/tools_arith_derive.rs |  72 +++---
 4 files changed, 773 insertions(+), 146 deletions(-)
```

plus this receipt. `src/tools/emit.rs`, `src/tools/proof_ir.rs`, the ledger and
aggregates, `REPORT.md`, `.bench/**` contents, the evaluator/setup/objects, README
and tags were not touched. No `.o` file was committed.

---

## 6. What remains

- **T11.21.2 (P0) SSA versioning.** `compose_steps` still uses register names and
  carry labels as identities; the synthetic example distinguishes `c0/c1/c2`, but
  the real lifting path does not assign versions, so two reads of `CF` or two
  writes to `X4` are still conflated.
- **T11.21.3 (P0) `compose_body`.** It still returns `Missing(UnsupportedShape)`
  for a real body (it does detect a widening multiply first). The path decoded
  instructions → equations → composition is not yet executable end to end.
- **T11.21.4 (P0) Three certificate layers.** Only algebraic composition is
  certified. Semantic lifting (transition implies the equation) and the inductive
  step (the identity is preserved) remain constructed, not independently checked.
- **T11.21.6–T11.21.10.** The widening product channel, symbolic inner-loop
  summation, x86 `madd` decode, DSFB-directed selection, and closing `madd` remain
  open. Both `madd` rows stay `superseded`; no judge `OK` is claimed.
