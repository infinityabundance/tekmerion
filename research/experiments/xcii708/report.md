# XCII.708 — RSA-sized width compact-certificate plan and compiler boundary

Task **T11.112.9**, receipt **XCII.708**. Deterministic output of
the native Rust `experiment_xcii708_report` tool. No coverage, synthesis,
kernel-proof or RSA-memory claim is made.

## Measured scaling (XCII.695, widths 4..9)

| n | verdict | cap | peak RSS (kB) | answer bytes | tactic lines | derived terms |
|---:|---|---|---:|---:|---:|---:|
| 4 | CheckedVerdict | 3G | 330,388 | 54416 | 1081 | 67 |
| 5 | CheckedVerdict | 3G | 513,564 | 56618 | 1093 | 94 |
| 6 | CheckedVerdict | 3G | 832,748 | 58749 | 1104 | 125 |
| 7 | CheckedVerdict | 3G | 1,325,380 | 61130 | 1115 | 160 |
| 8 | CheckedVerdict | 3G | 2,067,204 | 63761 | 1126 | 199 |
| 9 | CheckedVerdict | 6G | 3,274,308 | 66809 | 1140 | 242 |

Empirical log-log fit over widths 4..9: slope `2.828396` (R^2 `0.986621`). The 8->9 local exponent is `3.904718` (RSS ratio `1.583931`).

| step | RSS ratio | local exponent |
|---|---:|---:|
| 4 -> 5 | 1.554427 | 1.976785 |
| 5 -> 6 | 1.621508 | 2.651121 |
| 6 -> 7 | 1.591574 | 3.014735 |
| 7 -> 8 | 1.559707 | 3.328788 |
| 8 -> 9 | 1.583931 | 3.904718 |

### Why a fixed extrapolation is not a measurement

A fixed extrapolation is arithmetic from an empirical fit, not a measurement. The local exponent itself rises monotonically across the observed steps (1.976785, 2.651121, 3.014735, 3.328788, 3.904718), so the curve is not a fixed power law; there is only one closed run per width (no repeats/variance), the peak is a 0.5 s sampled group peak, width 9 used a 6G cap while widths 4..8 used 3G, and the family is synthetic only. Extrapolating to larger widths (including RSA-sized widths) would therefore be unmeasured.

Illustrative ratios only (explicitly **hypothetical, unmeasured**; not an
RSA memory prediction and not an absolute memory value):

| width | ratio vs n=9 (fitted slope) | ratio vs n=9 (local exponent 8->9) | status |
|---:|---:|---:|---|
| 10 | 1.347163 | 1.508933 | hypothetical_unmeasured_not_a_memory_prediction |
| 12 | 2.256193 | 3.075038 | hypothetical_unmeasured_not_a_memory_prediction |
| 16 | 5.090406 | 9.455861 | hypothetical_unmeasured_not_a_memory_prediction |

**RSA memory claim:** `None` (not made; no measured RSA memory data exists).

## Preloaded HOL image (XCII.706): load wall time only

| path | elapsed (s) | peak RSS (kB) |
|---|---:|---:|
| baseline committed helper load | 643.404 | 40,236 |
| preloaded image | 47.366 | 40,068 |

Elapsed ratio `13.583668` (`596.038` s saved). Peak RSS difference `-168` kB. Preloaded image removes helper-module load wall time only; the measured peak RSS is essentially unchanged (not a proof-memory reduction). XCII.706 compared one width-4 capture; only the ~620 s Mont_help helper evaluation is removed, the base prelude/defs startup remains.

## Compact per-limb certificate prototype (structural, not kernel proof)

Scope: structural/prototype certificate-data check; not a HOL Light kernel proof and not a measured RSA memory prediction.

| width | local steps | links | serialized bytes | lines | max live boundaries | retained derived theorems |
|---:|---:|---:|---:|---:|---:|---:|
| 4 (concrete) | 16 | 12 | 5391 | 36 | 1 | 0 |
| 5 (concrete) | 25 | 20 | 8549 | 53 | 1 | 0 |
| 6 (concrete) | 36 | 30 | 12389 | 74 | 1 | 0 |
| 7 (concrete) | 49 | 42 | 16989 | 99 | 1 | 0 |
| 8 (concrete) | 64 | 56 | 22333 | 128 | 1 | 0 |
| 9 (concrete) | 81 | 72 | 28411 | 161 | 1 | 0 |
| 10 (structural) | 100 | 90 | 35342 | 198 | 1 | 0 |
| 11 (structural) | 121 | 110 | 43119 | 239 | 1 | 0 |
| 12 (structural) | 144 | 132 | 51435 | 284 | 1 | 0 |
| 13 (structural) | 169 | 156 | 60773 | 333 | 1 | 0 |
| 14 (structural) | 196 | 182 | 70734 | 386 | 1 | 0 |
| 15 (structural) | 225 | 210 | 81242 | 443 | 1 | 0 |
| 16 (structural) | 256 | 240 | 92687 | 504 | 1 | 0 |

Refusal demonstrations:

- `refusal_carry_mismatch`: `chain 0 limb 0: carry shared_carry mismatch expected=1 found=2`
- `refusal_missing_link`: `chain 0: missing link 1->2`
- `refusal_modulus_mismatch`: `chain 0 limb 1: modulus relation modulus mismatch expected=4294967305 found=4294967307`
- `refusal_overbroad_link`: `chain 0: overbroad link 0->3 (must connect adjacent limbs)`
- `refusal_step_order`: `local step order is not canonical at index 1`
- `refusal_weight_mismatch`: `chain 0 limb 1: weight mismatch expected=1 found=2`

## Arithmetic boundary audit (`src/bin/arith_boundary.rs`)

Check: `ok`; refusals: `0`.

`src/tools/emit.rs`: lines `45068`, bytes `2056921`, raw string blocks `213` (`447199` B), opaque proof-string blocks `82` (`385893` B), `macro_rules!` `0`.

| dedicated module | lines | bytes | raw blocks | proof blocks | proof bytes | pub const &str | macro_rules |
|---|---:|---:|---:|---:|---:|---:|---:|
| `src/tools/arith_derive/mont_unguarded_primitives.rs` | 2537 | 117021 | 74 | 2 | 2394 | 76 | 74 |
| `src/tools/arith_derive/carry_graph.rs` | 2729 | 99844 | 0 | 0 | 0 | 0 | 0 |
| `src/tools/arith_derive/compact_certificate.rs` | 2061 | 77327 | 0 | 0 | 0 | 1 | 0 |
| `src/tools/arith_derive/cmadd_primitives.rs` | 683 | 28876 | 23 | 1 | 1249 | 22 | 23 |
| `src/tools/arith_derive/state_transition.rs` | 1794 | 65942 | 0 | 0 | 0 | 0 | 0 |
| `src/tools/arith_derive/pass_close_primitives.rs` | 583 | 24932 | 14 | 3 | 6404 | 14 | 14 |
| `src/tools/arith_derive/linear_certificate.rs` | 2945 | 111619 | 0 | 0 | 0 | 0 | 0 |
| `src/tools/arith_derive/check.rs` | 448 | 18107 | 0 | 0 | 0 | 0 | 0 |

All `arith_derive` files: `61` files, `84601` lines, `3338769` bytes, proof-string blocks `8`.

## Sources and digests

| path | role | bytes | sha256 |
|---|---|---:|---|
| `research/experiments/xcii695/scaling.json` | XCII.695 measured scaling | 30297 | `e7b2321bd4f87702d7f85538b9b82993e062bcd268234afc7c65bb8485b361da` |
| `research/receipts/xcii706-montmul-preloaded-image.md` | XCII.706 preloaded image timing | 25101 | `aaabaaa1163b3775dfdd9f930838c471fbed55216df230a693308466bf00caf6` |
| `research/experiments/xcii708/prototype-report.txt` | XCII.708 prototype output | 5057 | `f8f092f338b75d9fc330a34b46b0d8256ef22bd17b7447bd9f33d06c8589eaa0` |
| `tools/arith_boundary_baseline.json` | arithmetic boundary baseline | 14238 | `041689cb7ebe6e3c0c7054eda94739a6c4ca299be9aa9ab5a2798449e36ed8a3` |
