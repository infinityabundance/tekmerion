# Construction exposure — the eight Montgomery census targets

Task **T11.95.1** (receipt `research/receipts/xcii554-exposure-standard-verdict.md`).

This is the information-flow ledger for the eight sealed `montgomery_reduction` census targets (4 ARM `demont_*`, 4 x86 `demont*`). The question is not whether a target closes; it is whether the human proof was read or matched while its construction was developed. A target whose emitted ranges were matched against the hand proof is **development-exposed**, and a kernel check cannot repair that.

Machine-readable companion: `research/axis-a/construction-exposure.json` (same content, digest fields read from `research/sealed/population2/harness-manifest.json`).

## Classes

| class | meaning |
|---|---|
| `development-exposed` | A receipt states, or directly implies, that the emitted construction was checked against or shaped by the human proof. No sealed or independent-synthesis claim may be made from this target's output. |
| `candidate-clean` | No evidence that the human proof informed the construction. Still requires kernel checking; this ledger records none. |
| `unknown` | No positive evidence either way. Treated as not clean; no sealed claim may be made. |

**Rule.** An ARM hand-proof range match is exposure, not verification. A kernel-checked development-exposed target is still development-exposed: the kernel cannot un-see the human proof.

## Ledger

| task | arch | human proof consulted | exposure class | kernel-checked | object sha256 | query sha256 |
|---|---|---|---|---|---|---|
| `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | arm | **yes** | **`development-exposed`** | yes | `0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808` | `03917cf54006c80d628827777c3d3faea3adad709789579b0466bf454aab668f` |
| `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | arm | **yes** | **`development-exposed`** | no | `9c7c31bffef4cfbd526960b89e6e21630f5c84b0ccbf4b05b6d42ad6fd9916b7` | `d8e651356770a35eee5d0b969d4fbbb0f8963fa25b525170ee48f0a8a70e8fd6` |
| `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | arm | **yes** | **`development-exposed`** | no | `e20dadf0f93e557878315caabb99e681e88657f046e5e5a1c588bcf03addf5ea` | `79008415e336e1d43a82948ca868d5425438b98d3d643c2190d64436a8deffcb` |
| `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | arm | **yes** | **`development-exposed`** | no | `eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b` | `818bfdee158f8c40f01a9acf0d496f43c33db7fd24369470c1705102ee1f9aaf` |
| `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | x86 | **unknown** | **`unknown`** | no | `09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766` | `b974b1244c64bc3b0d60a4f9a965fa3fe31103d9737d0352cad4573cecf27f79` |
| `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | x86 | **unknown** | **`unknown`** | no | `e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f` | `5f79eed815e5a33414dcd50269054737cdd7d8773b965efe895e41c55d4eafe4` |
| `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | x86 | **unknown** | **`unknown`** | no | `6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014` | `7b2f4cd0dc1d80c99cec2e2fee3c70cdad82799807c57f7c211fb1bc4ae0a6f8` |
| `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | x86 | **unknown** | **`unknown`** | no | `b6a8b04421dd8e37a40f94645888247bd573bb509bd00cb595232d9c639200f0` | `245b7c77e1419c6ccd726e25e85d76d747ce1d9677f73f1f03462c3466d94dda` |

## Evidence

### `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` (arm)

- `human_proof_consulted`: **yes**; `exposure_class`: **development-exposed**; kernel-checked by the constructor: **yes**.
- `research/receipts/xcii552-montgomery-constructor.md` §2 62-63, 73-76: “The decoded slice is **straight-line**, 37 instructions over `0x94` bytes, exit at `0x90` (the `ret`), so `executed = 0x90/4 = 36` ... For the other ARM fixed-modulus targets the same rule gives `p256k1: span 0x68, exit 0x64, executed 25`; `p521: span 0x58, exit 0x54, executed 21`; `sm2: exit 0x90, executed 36`. Those match the hand proofs' `ARM_ACCSTEPS_TAC`/`ARM_STEPS_TAC` ranges exactly, but only p256 is kernel-checked in this task (§4, §6).”
  - Reading: The constructor's decoded instruction ranges are stated to match the hand proofs' step ranges exactly for the four ARM fixed-modulus targets. The construction was therefore calibrated against the human proofs.
- `research/receipts/xcii552-montgomery-constructor.md` §3 127-129: “The hand proof wraps its bound/congruence antecedent in `MATCH_MP_TAC(MESON[...])`. The constructor emits the **propositional tautology of the same implication** under `TAUT` instead, so the emitted answer contains **no `MESON`**.”
  - Reading: p256's emitted close is described as a deliberate replacement for the hand proof's antecedent construction, which is direct evidence that the p256 hand proof was read during development.
- Standard-path verdict (XCII.554): `status=checked conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808`.
  - The Montgomery constructor closes this target and the standard capture path now issues a CheckedVerdict for it. The target remains development-exposed; this verdict is an evidence-path check, not a sealed, independently synthesised claim.

### `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` (arm)

- `human_proof_consulted`: **yes**; `exposure_class`: **development-exposed**; kernel-checked by the constructor: **no**.
- `research/receipts/xcii552-montgomery-constructor.md` §2 62-63, 73-76: “The decoded slice is **straight-line**, 37 instructions over `0x94` bytes, exit at `0x90` (the `ret`), so `executed = 0x90/4 = 36` ... For the other ARM fixed-modulus targets the same rule gives `p256k1: span 0x68, exit 0x64, executed 25`; `p521: span 0x58, exit 0x54, executed 21`; `sm2: exit 0x90, executed 36`. Those match the hand proofs' `ARM_ACCSTEPS_TAC`/`ARM_STEPS_TAC` ranges exactly, but only p256 is kernel-checked in this task (§4, §6).”
  - Reading: The constructor's decoded instruction ranges are stated to match the hand proofs' step ranges exactly for the four ARM fixed-modulus targets. The construction was therefore calibrated against the human proofs.

### `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` (arm)

- `human_proof_consulted`: **yes**; `exposure_class`: **development-exposed**; kernel-checked by the constructor: **no**.
- `research/receipts/xcii552-montgomery-constructor.md` §2 62-63, 73-76: “The decoded slice is **straight-line**, 37 instructions over `0x94` bytes, exit at `0x90` (the `ret`), so `executed = 0x90/4 = 36` ... For the other ARM fixed-modulus targets the same rule gives `p256k1: span 0x68, exit 0x64, executed 25`; `p521: span 0x58, exit 0x54, executed 21`; `sm2: exit 0x90, executed 36`. Those match the hand proofs' `ARM_ACCSTEPS_TAC`/`ARM_STEPS_TAC` ranges exactly, but only p256 is kernel-checked in this task (§4, §6).”
  - Reading: The constructor's decoded instruction ranges are stated to match the hand proofs' step ranges exactly for the four ARM fixed-modulus targets. The construction was therefore calibrated against the human proofs.

### `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` (arm)

- `human_proof_consulted`: **yes**; `exposure_class`: **development-exposed**; kernel-checked by the constructor: **no**.
- `research/receipts/xcii552-montgomery-constructor.md` §2 62-63, 73-76: “The decoded slice is **straight-line**, 37 instructions over `0x94` bytes, exit at `0x90` (the `ret`), so `executed = 0x90/4 = 36` ... For the other ARM fixed-modulus targets the same rule gives `p256k1: span 0x68, exit 0x64, executed 25`; `p521: span 0x58, exit 0x54, executed 21`; `sm2: exit 0x90, executed 36`. Those match the hand proofs' `ARM_ACCSTEPS_TAC`/`ARM_STEPS_TAC` ranges exactly, but only p256 is kernel-checked in this task (§4, §6).”
  - Reading: The constructor's decoded instruction ranges are stated to match the hand proofs' step ranges exactly for the four ARM fixed-modulus targets. The construction was therefore calibrated against the human proofs.

### `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` (x86)

- `human_proof_consulted`: **unknown**; `exposure_class`: **unknown**; kernel-checked by the constructor: **no**.
- `research/receipts/xcii552-montgomery-constructor.md` §6 225-232: “**x86 is emitted, not checked.** ... It was **not** run through the kernel. The x86 `_alt` hands use a per-step `X86_STEPS_TAC [n]` with a `word_sub x (word_neg y)` rewrite and `TRY(ACCUMULATE_ARITH_TAC)` because of their `neg`/`cmov` steps, and the x86 return uses a trimmed `*_tmc` execution constant; those are the known open steps for x86.”
  - Reading: No receipt states that an x86 emitted range was matched against, or derived from, its hand proof, and none of the x86 targets was kernel-checked. The sentence describing the `_alt` hand proofs' shape does not say the constructor was calibrated to them, so consultation cannot be established either way: unknown, not clean.

### `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` (x86)

- `human_proof_consulted`: **unknown**; `exposure_class`: **unknown**; kernel-checked by the constructor: **no**.
- `research/receipts/xcii552-montgomery-constructor.md` §6 225-232: “**x86 is emitted, not checked.** ... It was **not** run through the kernel. The x86 `_alt` hands use a per-step `X86_STEPS_TAC [n]` with a `word_sub x (word_neg y)` rewrite and `TRY(ACCUMULATE_ARITH_TAC)` because of their `neg`/`cmov` steps, and the x86 return uses a trimmed `*_tmc` execution constant; those are the known open steps for x86.”
  - Reading: No receipt states that an x86 emitted range was matched against, or derived from, its hand proof, and none of the x86 targets was kernel-checked. The sentence describing the `_alt` hand proofs' shape does not say the constructor was calibrated to them, so consultation cannot be established either way: unknown, not clean.

### `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` (x86)

- `human_proof_consulted`: **unknown**; `exposure_class`: **unknown**; kernel-checked by the constructor: **no**.
- `research/receipts/xcii552-montgomery-constructor.md` §6 225-232: “**x86 is emitted, not checked.** ... It was **not** run through the kernel. The x86 `_alt` hands use a per-step `X86_STEPS_TAC [n]` with a `word_sub x (word_neg y)` rewrite and `TRY(ACCUMULATE_ARITH_TAC)` because of their `neg`/`cmov` steps, and the x86 return uses a trimmed `*_tmc` execution constant; those are the known open steps for x86.”
  - Reading: No receipt states that an x86 emitted range was matched against, or derived from, its hand proof, and none of the x86 targets was kernel-checked. The sentence describing the `_alt` hand proofs' shape does not say the constructor was calibrated to them, so consultation cannot be established either way: unknown, not clean.

### `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` (x86)

- `human_proof_consulted`: **unknown**; `exposure_class`: **unknown**; kernel-checked by the constructor: **no**.
- `research/receipts/xcii552-montgomery-constructor.md` §6 225-232: “**x86 is emitted, not checked.** ... It was **not** run through the kernel. The x86 `_alt` hands use a per-step `X86_STEPS_TAC [n]` with a `word_sub x (word_neg y)` rewrite and `TRY(ACCUMULATE_ARITH_TAC)` because of their `neg`/`cmov` steps, and the x86 return uses a trimmed `*_tmc` execution constant; those are the known open steps for x86.”
  - Reading: No receipt states that an x86 emitted range was matched against, or derived from, its hand proof, and none of the x86 targets was kernel-checked. The sentence describing the `_alt` hand proofs' shape does not say the constructor was calibrated to them, so consultation cannot be established either way: unknown, not clean.
- `research/receipts/xcii552-montgomery-constructor.md` §6 233-236: “`x86.bignum_demont` (and any other variable-length `demont`) contains a back-edge; `plan_mont_reduction` refuses it with `branch … inside the decoded fold (a loop …)`, then the ordinary typed refusal is returned.”
  - Reading: The loop target produces no constructor output to expose; the same unknown status applies and is moot for emission.

## Summary

| development-exposed | candidate-clean | unknown | consulted=yes | consulted=no | consulted=unknown | kernel-checked |
|---|---|---|---|---|---|---|
| 4 | 0 | 4 | 4 | 0 | 4 | 1 |

## Ruling

No target in this census is candidate-clean. The four ARM targets are development-exposed. The four x86 targets are unknown and must not be described as clean. The XCII.554 CheckedVerdict for arm.bignum_demont_p256 demonstrates the evidence path; it does not change the exposure class.

The x86 rows are `unknown`, not clean. The receipt describes the x86 `_alt` hand proofs’ tactic shape, but nowhere states that an x86 emitted range was derived from or matched against its hand proof, and no x86 target was kernel-checked. Absence of evidence is recorded as absence, not as cleanliness.
