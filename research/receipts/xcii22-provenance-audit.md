# XCII.22 — provenance audit of the 121 accepted answers

**Scope.** The README's "no human proof text" line was not test-enforced. This
receipt makes it checkable, and separates *structural* coverage (the emitter
constructs the proof itself) from a *ported* body (verbatim text from the
upstream staged proof). Nothing here changes a verdict: every answer in this
table is the same accepted answer the official evaluator returned. The ledger
gains a `provenance` column; **no task is removed**.

Machine-readable companion: `research/receipts/xcii22-provenance-audit.json`
(one entry per accepted task, including the emitted answer's SHA-256).

## 1. Detector definition

Implementation: `tests/provenance_span.rs`; fixtures under
`tests/fixtures/provenance/`.

For an emitted answer the detector:

1. **isolates the applied proof body** — everything from the final `(fun g ->`
   (the library preamble inlined before it is ignored);
2. **normalises whitespace** — every run of whitespace collapses to one space,
   then the line is trimmed;
3. **drops trivial lines** — a line is trivial if it is blank, a comment
   (`(*…`, `*)…`, `*…`), a bare `THEN`/`(`/`)`/`);`/`;;`/`in`/`let`, or at most
   **8 characters** after normalisation;
4. **reports the longest common contiguous run** of significant lines against a
   single upstream proof under `.bench/s2n-bignum/{arm,x86}/proofs/`.

**Threshold: 15 consecutive non-trivial lines.** The decision is:

| class | rule |
|---|---|
| `ported` | run >= 15 against the upstream proof of *that same routine* |
| `structural` | run < 15 against every upstream proof |
| `mixed` | not a text-detector class: applied by XCII.28 to `arm.bignum_mul_4_8`, which the detector clears (own run 9) but whose main-tactic inference ratio (0.946) is neither a verbatim 1.000 nor a large de-port |
| `unknown` | could not be emitted, or a long span exists only with a different routine |

The task's own upstream proof is decisive. Upstream proofs share long generic
stages — every Montgomery answer also matches a `*_montj*` proof — so a foreign
match cannot cancel a port; the audit records the foreign run for transparency.

**Threshold margin.** The largest structural run is **13**;
the smallest ported run is **61**. The threshold
sits in a wide empty gap, so the classification is not threshold-sensitive in
this corpus. (XCII.22 originally measured the largest structural run as 10;
XCII.23 de-ported `arm.bignum_sqr_4_8` (run 13); XCII.24 de-ported
`arm.bignum_mul_4_8` (run 9 — the former largest port at 213 lines).)

## 2. The fixture test (hermetic)

`tests/fixtures/provenance/` holds **14** small normalised
excerpts (answer body and upstream counterpart) with SHA-256 digests in
`manifest.json`: 10 ported and 4 structural controls.
The test recomputes each digest and asserts the detector flags every ported pair
and clears every structural pair. Synthetic tests additionally prove the
detector flags a constructed 40-line verbatim span and clears a constructed
structural body. CI needs no `.bench`.

| fixture | class | excerpt run | answer SHA-256 | upstream SHA-256 |
|---|---|---:|---|---|
| `arm-mul-4-8` | ported | 66 | `f4b518e473cb50bdb2af7385acfbdcf20ea352b4d20050993f52d9b39065940d` | `70a54fdb1e3096beec56d0e71936e067c3151e9dbe4e32134dec9a027ce125ca` |
| `arm-mul-6-12` | ported | 66 | `834951a286095e6fdf22a0b40aa49dfe5f7864baaeb4d7ce707e3771ca67d926` | `40c430a3a307665945b92202d511f83e98e4f060b7f1e42b5c577cb3068a5397` |
| `arm-sqr-4-8` | ported | 28 | `15f67303ebe99faa613d357db2acb27e9f50394ff0348fc41328b76d0117c3a1` | `0355442b42e1ee5fb4b48ca760d03b9b1f67e190dc8db89835a2be246d5a2dd0` |
| `arm-montmul-p256-alt` | ported | 66 | `9f0df95c3da8cc709bc9c5b886229df194b8e332bcbbdea26355b3b45af40ab2` | `9de78e78ac68db67bfca0d79dec7efbb2cd55b3ad518d4cf4ff23e9df6eddf02` |
| `arm-montsqr-p521-alt` | ported | 66 | `3db561712f841031e6b2e67500a714badf9002e73ea198bf5a267ad7c2e52b57` | `31785d5a7262cf82553c914d1e26d3965360f909469d684d72b1db16f9a91bfe` |
| `arm-mul-p521-alt` | ported | 66 | `127cc4099b812572a7fd3085cdd83cafa7acef070980d47e1b27d4ab818500fc` | `29716a1c33217173f7297630241b55194d5ca5ed612ee0a9c6643b16af554997` |
| `arm-sqr-p256k1-alt` | ported | 66 | `125df9cf6ab495996cff4139ed92774525249c9216756d93c5dbfb203ef1f09f` | `a70489fb4466a3cb6b109eb5de5b3ea2670ff99a089c23683fe26fab7e78cf86` |
| `x86-montmul-p256` | ported | 62 | `9e475017e7555b11425c23edc2d0edacb36e2448d697c6835578788e86a1dc1b` | `505cf7db71ddd3fa8825024527262d2ee724562f577d195b8ed256ce8dbf872a` |
| `x86-montsqr-p521-alt` | ported | 66 | `9d4f93a221f38fefef4babb33ec591ca71ade3982016a74184895eb2be148db4` | `82bc15f80c8af329c3700ab4a82c9921bbbfcde793a9d8d40e674bf548f24f77` |
| `x86-amontmul-p384-alt` | ported | 66 | `ec6109f7971ddd1beb3a300928958a2171e5689dfd2352e19431414c5bcd3404` | `c9161aa4376c0b5aa2002b66187b756ff1ba676fb5319229c896d46600fc8512` |
| `arm-add-p256` | structural | 5 | `f3a41f75e9b3adb9a5cb22945d8f82f1bd50ecc8b54b5a17b03236e87f734ca1` | `7ee8f484692bbb1c14c4692abf262aab4a0f34de78ea3ed878cb67c96a910125` |
| `x86-neg-p256` | structural | 8 | `404182fb60e93f3de7183452b6fdbd52ee381d44137d27081dd499bdf75fd139` | `eea0d79f4c947bc344dd055f515f80fc12bc3835f6862114f5527eb75ff3f792` |
| `arm-triple-p521` | structural | 0 | `d138141312015c5e43f7726a6d1495a025f868d3b59aa443e8127394ff00b1f4` | `693c4059b32a8978b1b5309e1f5d7f8d2cd1c7596b985a46862a8349871ac548` |
| `x86-mul-8-16` | structural | 0 | `d368060d6d85762e4c120ca10581fe90319c6f6794ab642cd52b901d2750dace` | `7114422aba4b4bae84c6a47102ef3df4023225900cdd8a0083281890de535a73` |

The opt-in cross-check re-emits all accepted answers from the live tree and the
live corpus:

```
TEKMERION_REAL_OBJECTS=1 TEKMERION_AUDIT_JSON=research/receipts/xcii22-provenance-audit.json \
  cargo test --offline --test provenance_span real_objects_audit_matches_the_ledger -- --nocapture
```

It asserts, task for task, that the fresh classification equals the ledger's
`provenance` column. It reads `.bench` only and commits no object file.

## 3. What was run

```
cargo test --offline --test provenance_span
cargo test --offline --test axis_a_ledger
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
```

The audit emits each accepted task with the current tree via
`emit::build_arm` / `emit::build_x86` and `emit::inlined_answer`, under a spent
policy assembled from the disclosed `research/**` spent manifests (only to
permit already-accepted held-out tasks). Emission uses the live `.bench/s2n-bignum`
objects read-only.

## 4. Results

| provenance | count |
|---|---:|
| structural | 93 |
| ported | 27 |
| mixed | 1 |
| unknown | 0 |
| **accepted total** | **121** |

Ported: **27 / 121** accepted answers share a run of at least
15 significant lines with the upstream proof of the same routine.
That is **benchmark evidence, not autonomous synthesis**: the machine-checked
obligation is real, but the proof text was ported from the upstream development
proof, not constructed from scratch.

### Ported tasks (27)

- `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` (own run 71)
- `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` (own run 67)
- `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` (own run 89)
- `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` (own run 85)
- `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` (own run 189)
- `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` (own run 64)
- `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` (own run 84)
- `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` (own run 196)
- `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` (own run 166)
- `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` (own run 85)
- `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` (own run 146)
- `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` (own run 84)
- `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` (own run 167)
- `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` (own run 62)
- `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` (own run 71)
- `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` (own run 67)
- `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` (own run 99)
- `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` (own run 95)
- `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` (own run 91)
- `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` (own run 182)
- `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` (own run 194)
- `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` (own run 61)
- `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` (own run 69)
- `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` (own run 91)
- `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` (own run 84)
- `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` (own run 212)
- `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` (own run 187)

This is the disclosed set (ARM `bignum_mul_6_12`, the four
`MOD p` closes `bignum_{mul,sqr}_{p256k1,p521}_alt`, all ARM `_alt` Montgomery,
both ARM `AMONTMUL`, all x86 Montgomery, both x86 `AMONTMUL`) **plus one answer
the detector newly identified in XCII.22**: `arm.bignum_sqr_4_8` (then run 28).
The prior disclosure did not list it; the run was real (28 consecutive
significant lines from `bignum_sqr_4_8.ml`) and was reported rather than
suppressed. It has since been de-ported by XCII.23
(`research/receipts/xcii23-d-port-sqr48.md`): the regenerated close shares no
run above 13 and is now **structural**, so it is not in the list above. The
same route de-ported `arm.bignum_mul_4_8` in XCII.24
(`research/receipts/xcii24-d-port-mul48.md`): its run fell from 213 to 9, so the
text detector clears it. XCII.28 then measured its main-tactic inference ratio
and found **0.946** (below the ported value of 1.000), so it is neither a clean
port nor a clean structural close: it is now labelled **mixed**.

### Full table

`own run` is the longest common run against the task's own upstream proof;
`other run` is the longest run against any *different* upstream proof (an 8-line
index; `—` means no run of 8 or more). Both are counts of significant lines.

| # | task | arch | own upstream | own run | other run | provenance |
|---:|---|---|---|---:|---:|---|
| 1 | `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | arm | `arm/bignum_add_p25519.ml` | 3 | — | structural |
| 2 | `arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | arm | `arm/bignum_add_p256.ml` | 5 | — | structural |
| 3 | `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | arm | `arm/bignum_add_p256k1.ml` | 5 | — | structural |
| 4 | `arm.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | arm | `arm/bignum_add_p384.ml` | 5 | — | structural |
| 5 | `arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | arm | `arm/bignum_add_p521.ml` | 2 | — | structural |
| 6 | `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | arm | `arm/bignum_add_sm2.ml` | 5 | — | structural |
| 7 | `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | arm | `arm/bignum_double_p25519.ml` | 3 | — | structural |
| 8 | `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | arm | `arm/bignum_double_p256.ml` | 4 | — | structural |
| 9 | `arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | arm | `arm/bignum_double_p256k1.ml` | 3 | — | structural |
| 10 | `arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | arm | `arm/bignum_double_p384.ml` | 4 | — | structural |
| 11 | `arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | arm | `arm/bignum_double_p521.ml` | 3 | — | structural |
| 12 | `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | arm | `arm/bignum_double_sm2.ml` | 4 | — | structural |
| 13 | `arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | arm | `arm/bignum_half_p256.ml` | 4 | — | structural |
| 14 | `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | arm | `arm/bignum_half_p256k1.ml` | 2 | — | structural |
| 15 | `arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | arm | `arm/bignum_half_p384.ml` | 4 | — | structural |
| 16 | `arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | arm | `arm/bignum_half_p521.ml` | 3 | — | structural |
| 17 | `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | arm | `arm/bignum_half_sm2.ml` | 4 | — | structural |
| 18 | `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | arm | `arm/bignum_montmul_p256_alt.ml` | 71 | 27 | ported |
| 19 | `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | arm | `arm/bignum_montmul_p256_alt.ml` | 67 | 34 | ported |
| 20 | `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | arm | `arm/bignum_montmul_p384_alt.ml` | 89 | 28 | ported |
| 21 | `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | arm | `arm/bignum_montmul_p384_alt.ml` | 85 | 38 | ported |
| 22 | `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | arm | `arm/bignum_montmul_p521_alt.ml` | 189 | 57 | ported |
| 23 | `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | arm | `arm/bignum_montsqr_p256_alt.ml` | 64 | 34 | ported |
| 24 | `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | arm | `arm/bignum_montsqr_p384_alt.ml` | 84 | 38 | ported |
| 25 | `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | arm | `arm/bignum_montsqr_p521_alt.ml` | 196 | 57 | ported |
| 26 | `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | arm | `arm/bignum_mul_4_8.ml` | 9 | 9 | mixed |
| 27 | `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | arm | `arm/bignum_mul_4_8_alt.ml` | 2 | — | structural |
| 28 | `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | arm | `arm/bignum_mul_6_12.ml` | 166 | 18 | ported |
| 29 | `arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | arm | `arm/bignum_mul_6_12_alt.ml` | 2 | — | structural |
| 30 | `arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | arm | `arm/bignum_mul_8_16_alt.ml` | 2 | — | structural |
| 31 | `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | arm | `arm/bignum_mul_p256k1_alt.ml` | 85 | 29 | ported |
| 32 | `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | arm | `arm/bignum_mul_p521_alt.ml` | 146 | 68 | ported |
| 33 | `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | arm | `arm/bignum_neg_p25519.ml` | 3 | — | structural |
| 34 | `arm.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | arm | `arm/bignum_neg_p256.ml` | 4 | — | structural |
| 35 | `arm.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | arm | `arm/bignum_neg_p256k1.ml` | 4 | — | structural |
| 36 | `arm.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | arm | `arm/bignum_neg_p384.ml` | 4 | — | structural |
| 37 | `arm.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | arm | `arm/bignum_neg_p521.ml` | 3 | — | structural |
| 38 | `arm.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | arm | `arm/bignum_neg_sm2.ml` | 4 | — | structural |
| 39 | `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | arm | `arm/bignum_sqr_4_8.ml` | 13 | 13 | structural |
| 40 | `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | arm | `arm/bignum_sqr_4_8_alt.ml` | 5 | — | structural |
| 41 | `arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | arm | `arm/bignum_sqr_6_12.ml` | 10 | — | structural |
| 42 | `arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | arm | `arm/bignum_sqr_6_12_alt.ml` | 5 | — | structural |
| 43 | `arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | arm | `arm/bignum_sqr_8_16_alt.ml` | 5 | — | structural |
| 44 | `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | arm | `arm/bignum_sqr_p256k1_alt.ml` | 84 | 29 | ported |
| 45 | `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | arm | `arm/bignum_sqr_p521_alt.ml` | 167 | 66 | ported |
| 46 | `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | arm | `arm/bignum_sub_p25519.ml` | 5 | — | structural |
| 47 | `arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | arm | `arm/bignum_sub_p256.ml` | 5 | — | structural |
| 48 | `arm.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | arm | `arm/bignum_sub_p256k1.ml` | 5 | — | structural |
| 49 | `arm.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | arm | `arm/bignum_sub_p384.ml` | 5 | — | structural |
| 50 | `arm.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | arm | `arm/bignum_sub_p521.ml` | 3 | — | structural |
| 51 | `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | arm | `arm/bignum_sub_sm2.ml` | 5 | — | structural |
| 52 | `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | arm | `arm/bignum_triple_p256.ml` | 2 | — | structural |
| 53 | `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | arm | `arm/bignum_triple_p256k1.ml` | 2 | — | structural |
| 54 | `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | arm | `arm/bignum_triple_p384.ml` | 2 | — | structural |
| 55 | `arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | arm | `arm/bignum_triple_p521.ml` | 2 | — | structural |
| 56 | `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | arm | `arm/bignum_triple_sm2.ml` | 2 | — | structural |
| 57 | `x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | x86 | `x86/bignum_add_p25519.ml` | 7 | — | structural |
| 58 | `x86.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` | x86 | `x86/bignum_add_p256.ml` | 5 | — | structural |
| 59 | `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | x86 | `x86/bignum_add_p256k1.ml` | 5 | — | structural |
| 60 | `x86.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` | x86 | `x86/bignum_add_p384.ml` | 5 | — | structural |
| 61 | `x86.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` | x86 | `x86/bignum_add_p521.ml` | 2 | — | structural |
| 62 | `x86.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | x86 | `x86/bignum_add_sm2.ml` | 5 | — | structural |
| 63 | `x86.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | x86 | `x86/bignum_double_p25519.ml` | 4 | — | structural |
| 64 | `x86.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | x86 | `x86/bignum_double_p256.ml` | 2 | — | structural |
| 65 | `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | x86 | `x86/bignum_double_p256k1.ml` | 3 | — | structural |
| 66 | `x86.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | x86 | `x86/bignum_double_p384.ml` | 2 | — | structural |
| 67 | `x86.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | x86 | `x86/bignum_double_p521.ml` | 3 | — | structural |
| 68 | `x86.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | x86 | `x86/bignum_double_sm2.ml` | 2 | — | structural |
| 69 | `x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | x86 | `x86/bignum_half_p256.ml` | 2 | — | structural |
| 70 | `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | x86 | `x86/bignum_half_p256k1.ml` | 2 | — | structural |
| 71 | `x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | x86 | `x86/bignum_half_p384.ml` | 2 | — | structural |
| 72 | `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | x86 | `x86/bignum_half_p521.ml` | 3 | — | structural |
| 73 | `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | x86 | `x86/bignum_half_sm2.ml` | 2 | — | structural |
| 74 | `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | x86 | `x86/bignum_montmul_p256.ml` | 62 | 32 | ported |
| 75 | `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | x86 | `x86/bignum_montmul_p256_alt.ml` | 71 | 27 | ported |
| 76 | `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | x86 | `x86/bignum_montmul_p256_alt.ml` | 67 | 33 | ported |
| 77 | `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | x86 | `x86/bignum_montmul_p384.ml` | 99 | 46 | ported |
| 78 | `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | x86 | `x86/bignum_montmul_p384_alt.ml` | 95 | 28 | ported |
| 79 | `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | x86 | `x86/bignum_montmul_p384_alt.ml` | 91 | 36 | ported |
| 80 | `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | x86 | `x86/bignum_montmul_p521.ml` | 182 | 38 | ported |
| 81 | `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | x86 | `x86/bignum_montmul_p521_alt.ml` | 194 | 58 | ported |
| 82 | `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | x86 | `x86/bignum_montsqr_p256.ml` | 61 | 32 | ported |
| 83 | `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | x86 | `x86/bignum_montsqr_p256_alt.ml` | 69 | 33 | ported |
| 84 | `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | x86 | `x86/bignum_montsqr_p384.ml` | 91 | 46 | ported |
| 85 | `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | x86 | `x86/bignum_montsqr_p384_alt.ml` | 84 | 36 | ported |
| 86 | `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | x86 | `x86/bignum_montsqr_p521.ml` | 212 | 63 | ported |
| 87 | `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | x86 | `x86/bignum_montsqr_p521_alt.ml` | 187 | 58 | ported |
| 88 | `x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | x86 | `x86/bignum_mul_4_8.ml` | 2 | — | structural |
| 89 | `x86.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | x86 | `x86/bignum_mul_4_8_alt.ml` | 2 | — | structural |
| 90 | `x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | x86 | `x86/bignum_mul_6_12.ml` | 2 | — | structural |
| 91 | `x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | x86 | `x86/bignum_mul_6_12_alt.ml` | 2 | — | structural |
| 92 | `x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT` | x86 | `x86/bignum_mul_8_16.ml` | 2 | — | structural |
| 93 | `x86.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | x86 | `x86/bignum_mul_8_16_alt.ml` | 2 | — | structural |
| 94 | `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | x86 | `x86/bignum_neg_p25519.ml` | 3 | — | structural |
| 95 | `x86.bignum_neg_p256.BIGNUM_NEG_P256_CORRECT` | x86 | `x86/bignum_neg_p256.ml` | 8 | — | structural |
| 96 | `x86.bignum_neg_p256k1.BIGNUM_NEG_P256K1_CORRECT` | x86 | `x86/bignum_neg_p256k1.ml` | 8 | — | structural |
| 97 | `x86.bignum_neg_p384.BIGNUM_NEG_P384_CORRECT` | x86 | `x86/bignum_neg_p384.ml` | 4 | — | structural |
| 98 | `x86.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` | x86 | `x86/bignum_neg_p521.ml` | 3 | — | structural |
| 99 | `x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT` | x86 | `x86/bignum_neg_sm2.ml` | 4 | — | structural |
| 100 | `x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | x86 | `x86/bignum_sqr_4_8.ml` | 2 | — | structural |
| 101 | `x86.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | x86 | `x86/bignum_sqr_4_8_alt.ml` | 2 | — | structural |
| 102 | `x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | x86 | `x86/bignum_sqr_6_12.ml` | 2 | — | structural |
| 103 | `x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | x86 | `x86/bignum_sqr_6_12_alt.ml` | 2 | — | structural |
| 104 | `x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT` | x86 | `x86/bignum_sqr_8_16.ml` | 2 | — | structural |
| 105 | `x86.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT` | x86 | `x86/bignum_sqr_8_16_alt.ml` | 2 | — | structural |
| 106 | `x86.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | x86 | `x86/bignum_sub_p25519.ml` | 5 | — | structural |
| 107 | `x86.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` | x86 | `x86/bignum_sub_p256.ml` | 5 | — | structural |
| 108 | `x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT` | x86 | `x86/bignum_sub_p256k1.ml` | 5 | — | structural |
| 109 | `x86.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` | x86 | `x86/bignum_sub_p384.ml` | 5 | — | structural |
| 110 | `x86.bignum_sub_p521.BIGNUM_SUB_P521_CORRECT` | x86 | `x86/bignum_sub_p521.ml` | 3 | — | structural |
| 111 | `x86.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | x86 | `x86/bignum_sub_sm2.ml` | 5 | — | structural |
| 112 | `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | x86 | `x86/bignum_triple_p256.ml` | 2 | — | structural |
| 113 | `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` | x86 | `x86/bignum_triple_p256_alt.ml` | 2 | — | structural |
| 114 | `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | x86 | `x86/bignum_triple_p256k1.ml` | 2 | — | structural |
| 115 | `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | x86 | `x86/bignum_triple_p256k1_alt.ml` | 2 | — | structural |
| 116 | `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | x86 | `x86/bignum_triple_p384.ml` | 2 | — | structural |
| 117 | `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` | x86 | `x86/bignum_triple_p384_alt.ml` | 2 | — | structural |
| 118 | `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | x86 | `x86/bignum_triple_p521.ml` | 2 | — | structural |
| 119 | `x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT` | x86 | `x86/bignum_triple_p521_alt.ml` | 2 | — | structural |
| 120 | `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | x86 | `x86/bignum_triple_sm2.ml` | 2 | — | structural |
| 121 | `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | x86 | `x86/bignum_triple_sm2_alt.ml` | 2 | — | structural |

## 5. Ledger and reporting

`research/axis-a/coverage.csv` now has a 7th column, `provenance`
(`structural|ported|mixed|""`), filled for accepted rows from this audit and
empty otherwise. `coverage-by-op.csv` and `coverage-by-family.csv` remain
4-column aggregates regenerated from the ledger. `tests/axis_a_ledger.rs` pins
the header to 7 columns, requires a non-empty provenance exactly on accepted
rows, asserts the exact counts above, and checks the column task-for-task against
this receipt's JSON.

**Report, do not inflate.** The 27 ported acceptances stay in the ledger.
They are benchmark evidence that the toolchain can carry a real upstream proof
through the evaluator; they are not evidence of autonomous synthesis. If a
separate "no human proof text" claim is to be published, it must exclude these
27 tasks (or state the port explicitly).

## 6. Limitations

- The detector measures **contiguous verbatim lines**. A paraphrase, a renamed
  identifier on every line, or a reordering defeats it; a long machine-generated
  generic close could in principle match spuriously (none did above the
  threshold). A *renamed port* is therefore invisible to this detector; the
  inference-profile evidence in §7 is recorded for that case but, as XCII.27
  measured, it does not separate the ported and structural populations on this
  sample and is not used as a classifier.
- The `other run` column measures shared upstream structure, not an independent
  source; it is reported for transparency and does not drive classification when
  the task's own upstream proof is a long match.
- Runs shorter than 8 significant lines in *foreign* files are not measured; they
  are far below the 15-line decision threshold.
- Emission depends on the live `.bench` objects. A checkout without `.bench` can
  run every hermetic test but not the opt-in audit.
- Nothing in this audit re-evaluates the HOL Light obligations. Acceptance is the
  official evaluator's, recorded in the frozen `xcii*-official-eval-*.csv`
  receipts.

## 7. Inference-profile evidence (XCII.26 → XCII.28 main-tactic scope)

The contiguous-text detector is blind to a renamed port. XCII.26/27 measured the
de-ported closes with a stamped kernel at an after-`needs` scope. XCII.27 showed
that the emitted answer preamble (`ADD_MOD_LT`, the `BRIDGE_*` certificates,
local `prove` helpers) inflated that scope, so the profile could not separate the
populations.

XCII.28 moves the body stamp onto the measured theorem alone: the emitted answer
is bound by `let <task>_emitted_tactic = ( <answer> );;` before the body start,
so its eager helper proofs run before the counter is read; the theorem then runs
only its main tactic, and the trailing `_SUBROUTINE_CORRECT` block is excluded.
The full set of 29 ratios is in
`research/receipts/xcii28-main-tactic-count.md`.

The JSON `inference_profiles` block is generated by
`tools/provenance_profiles.sh` from the measurement run. Schema
`xcii28-main-tactic/v1`:

- one entry for each of the 121 accepted tasks: 29 measured entries in `tasks`
  plus an explicit 92-entry `unmeasured` list;
- 29 `measured: true` (27 `ported`, 1 `structural` = `arm.bignum_sqr_4_8`, and
  1 `mixed` = `arm.bignum_mul_4_8`), each with human/generated body totals,
  total ratio, per-rule counts and proportions, and the total-variation distance;
- 92 entries in `unmeasured`, explicitly without a profile claim.

Result. All 27 ported closes have a histogram distance at most 0.002823; the
mixed `mul_4_8` is 0.030153 and the structural `sqr_4_8` is 0.129538. With
`mul_4_8` no longer counted as structural, the smallest de-ported distance
exceeds the largest ported distance: the shape metric orders both de-ported
closes outside the ported range on this sample. The ratio orders the same way
(ported 0.999941–1.010496; mixed 0.946320; structural 2.496618). A guard is still
not shipped: the text detector remains the classifier and the de-ported sample is
small (`shipped_discriminator: false`).

`mul_4_8`'s **mixed** label is the XCII.28 reclassification; `sqr_4_8` remains
**structural**. The text threshold (`VERBATIM_THRESHOLD = 15`) is unchanged.
