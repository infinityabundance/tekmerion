# Product-lattice development fixtures (T11.116.21 / XCII.742)

Private synthetic assembly fixtures for the standalone product-lattice
native recogniser `product_lattice` (`src/bin/product_lattice.rs`).  All files are generated
deterministically by `product_lattice_fixtures` (native; retired Python prototypes in `research/rust-port-deletions.json`) (no hand edits):

```sh
target/debug/product_lattice_fixtures          # write
target/debug/product_lattice_fixtures --check  # verify committed bytes
```

## Positive fixtures

| file | arch | shape | schedule / representation |
|---|---|---|---|
| `schoolbook_arm_n3.S` | arm64 | rectangular 3x3, full 6-limb output | schoolbook |
| `schoolbook_arm_n3_altreg.S` | arm64 | rectangular 3x3, transposed schedule, alternate register allocation | schoolbook |
| `schoolbook_arm_n4.S` | arm64 | rectangular 4x4, full 8-limb output | schoolbook |
| `comba_arm_n3.S` | arm64 | rectangular 3x3, diagonal accumulation with carry export | comba |
| `independent_carry_arm_n3.S` | arm64 | rectangular 3x3, disjoint row partials merged after last product | independent_carry |
| `interleaved_arm_n3.S` | arm64 | rectangular 3x3, mixed product order with per-term carry propagation | interleaved |
| `schoolbook_x86_n3.S` | x86_64 (Intel) | rectangular 3x3, full 6-limb output | schoolbook |
| `square_arm_n3.S` | arm64 | square 3 limbs, diagonal terms once + cross terms doubled via two additions | square / single_product_doubled |
| `square_ordered_arm_n3.S` | arm64 | square 3 limbs, ordered 3x3 products (both cross directions) | square / two_ordered_products |

The nine positive fixtures assemble cleanly with `clang --target=aarch64-linux-gnu`
(ARM) or `clang --target=x86_64-linux-gnu` (x86_64); object files are scratch
only and are not committed.  The recogniser also reads the existing committed
private Montgomery dev-corpus fixtures `research/dev-corpus/mont/bignum_madd_dev_n4.S`
and `bignum_montmul_dev_n4.S` .. `bignum_montmul_dev_n9.S` from the report
manifest; these are not duplicated here.

## Negative / adversarial fixtures (`negative/`)

| file | expected typed refusal |
|---|---|
| `malformed_missing_operand.S` | `MalformedInstruction` |
| `unsupported_mnemonic.S` | `UnsupportedMnemonic` |
| `unaligned_load.S` | `UnalignedLimbAccess` |
| `no_lattice_product.S` | `NoLatticeProduct` (constant multiplier only) |
| `incomplete_missing_term.S` | `IncompleteLattice` (one term omitted) |
| `duplicate_term.S` | `DuplicateTerm` |
| `missing_high_half.S` | `PartialProductWord` |
| `diagonal_only.S` | `IncompleteLattice` (non-rectangular set) |
| `mixed_families.S` | `MixedFamilies` |
| `noncontiguous_family.S` | `NonContiguousFamilyIndices` |
| `square_missing_double.S` | `NumericEquivalenceFailed` (cross terms not doubled) |
| `square_missing_cross.S` | `IncompleteLattice` (square missing a cross pair) |
| `adversarial_comment.S` | `IncompleteLattice` (comments ignored; code not a product) |
| `position_conflict.S` | `PositionConflict` (hi word accumulated at lo position) |

The measured recognition/equivalence report is
`research/receipts/xcii742-product-lattice-results.json`, checked by
`target/debug/product_lattice --check`.
