# XCII.678 — static reserve classification from public query shape (T11.109.1, Phase 1)

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit
`84b59dba7e3a9e0da6092d7e91d288789f340dd4`. No commit, push, tag, or branch switch
was made. This receipt covers **Phase 1 only**: static classification of the 36 active
reserve ids with no emission and no human proof read.

## 1. Method

Input files opened by `research/experiments/xcii678/classify_reserve.py`:

- `research/axis-a/sealed-reserve.json` — the 36 active reserve ids;
- `research/axis-a/coverage.csv` — `arch`, `op`, `family` metadata;
- `.bench/problems.json` — the public task statement (`query` field) only.

The script derives a query-shape class from the public query string alone and maps each
class to frozen-constructor scope: the registered fixed-width `MontgomeryReduction`
constructor on x86 (proven at x86 demont p256/p384/p384_alt) is in scope; forward
`tomont`, constant `cmul`, variable-length `emontredc`, modinv, curve group/point/scalar
ops, and ML-KEM/ML-DSA shapes are out of scope for the current frozen constructors.
No query matched `other_unrecognised`.

### No-proof / no-emission constraint and verification

- No `.bench/s2n-bignum/**/proofs/*.ml`, no `.ml` file, no `validation_proof_path`, and
  no `.bench/s2n-bignum` path was opened or read in Phase 1.
- `classify_reserve.py` installs a Python `sys.addaudithook` that raises on any `open`
  matching `/proofs/`, ending `.ml`, or `/.bench/s2n-bignum`.
  `test_proof_open_guard_fails_closed` passed (the hook refused an attempted `.ml` open).
- The classifier imports only `argparse`, `csv`, `hashlib`, `json`, `re`, `sys`,
  `pathlib`; it has no `subprocess`, no emitter/guard invocation, and no
  `sealed_refusal_census` call (`test_no_emission_or_census_commands` passed).
- No `emit`, `emit_x86`, `guard`, or `tools/sealed_refusal_census.py` was invoked on the
  reserve ids in Phase 1. No HOL/HOL Light process was started.
- Phase 1 wrote only its own artifacts under `research/experiments/xcii678/`.

## 2. Summary counts (derived from `reserve-classification.json`)

- Total classified: **36**
- In scope: **3**
- Out of scope: **33**
- By class:
  - `fixed_width_x86_demont_inverse_mod`: 3
  - `forward_montgomery_conversion`: 3
  - `constant_multiply_mod`: 2
  - `variable_length_montgomery_reduction`: 1
  - `modular_inverse`: 1
  - `curve_group_point_scalar`: 16
  - `post_quantum_mlkem`: 7
  - `post_quantum_mldsa`: 3
  - `other_unrecognised`: 0

In-scope ids sorted (verified, not assumed):

- `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT`
- `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT`
- `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT`

Selection rule written before any engine run (Phase 2 preregistration):

> Among active reserve ids classified in-scope for a frozen constructor by public query
> shape alone, take all sorted by task id, up to 4 targets; if none, do not spend.

## 3. Full 36-row classification table

`query_sha256` is the SHA-256 of the exact public `query` string from
`.bench/problems.json` (the full reason and query excerpt hashes are in
`reserve-classification.json`).

| # | task | arch | op | family | query_shape_class | in_scope | query_sha256 |
| ---: | --- | --- | --- | --- | --- | --- | --- |
| 1 | `arm.bignum_modinv.BIGNUM_MODINV_CORRECT` | arm | modinv |  | `modular_inverse` | no | `51324ab60de7f64e41244942ccded0c765e11a1093c5a57c4830a1ef235da784` |
| 2 | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | arm | tomont | p384 | `forward_montgomery_conversion` | no | `d3fe55e02cca77f2883440c6a8f77714061df4e24f65896b3817bcd68d1f73d5` |
| 3 | `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT` | arm | tomont | p521 | `forward_montgomery_conversion` | no | `409daea14f9559718b63637cb9b109365416ec8559459f3ae447627a8d36f3b9` |
| 4 | `arm.mldsa_intt.MLDSA_INTT_CORRECT` | arm | mldsa | intt | `post_quantum_mldsa` | no | `0dca2b102bbe78afe9f082f227be6ec24881bd0b359fac5d08a6580ce7102530` |
| 5 | `arm.mlkem_basemul_k3.MLKEM_BASEMUL_K3_CORRECT` | arm | mlkem | basemul_k3 | `post_quantum_mlkem` | no | `ea4dff3565e2a3306558a2040fe9f240ac63c1f209bb36f9b0b051c8d8a777e9` |
| 6 | `arm.mlkem_intt.MLKEM_INTT_CORRECT` | arm | mlkem | intt | `post_quantum_mlkem` | no | `36ee051f860e387e1f1f99066c8e22a1ac07829184664d78da37e8a60254a3b4` |
| 7 | `arm.mlkem_tobytes.MLKEM_TOBYTES_CORRECT` | arm | mlkem | tobytes | `post_quantum_mlkem` | no | `50d2bfff09611e839650892c169277750c612ad8e2fd9c1aab19a8842086cbbc` |
| 8 | `arm.p256_montjadd_alt.P256_MONTJADD_ALT_CORRECT` | arm | p256 | montjadd_alt | `curve_group_point_scalar` | no | `41c3449d9031e6f1e3a5682184f3c36bb8f860dc95b775ce086b130601f53471` |
| 9 | `arm.p256_montjmixadd_alt.P256_MONTJMIXADD_ALT_CORRECT` | arm | p256 | montjmixadd_alt | `curve_group_point_scalar` | no | `99a2be568fed82b76131bd2c40b2f1e2fd2e14807e662e328707e10c9c220e9b` |
| 10 | `arm.p256_montjscalarmul.P256_MONTJSCALARMUL_CORRECT` | arm | p256 | montjscalarmul | `curve_group_point_scalar` | no | `0313c1e1a5ba0cede607bc37ceb02b1e43a61a4613c7d219dfaaac7e18d29826` |
| 11 | `arm.p256_montjscalarmul_alt.P256_MONTJSCALARMUL_ALT_CORRECT` | arm | p256 | montjscalarmul_alt | `curve_group_point_scalar` | no | `16a3d701af449cd3060e91735e2be7913504e1fa83518072db5b9e2f2481a051` |
| 12 | `arm.p256_scalarmul.P256_SCALARMUL_CORRECT` | arm | p256 | scalarmul | `curve_group_point_scalar` | no | `0e4d2ea7397518d077c453e4ff6dca2f9db7774bd4711dbf2460f4078bd25bbb` |
| 13 | `arm.p384_montjadd_alt.P384_MONTJADD_ALT_CORRECT` | arm | p384 | montjadd_alt | `curve_group_point_scalar` | no | `c1d60b80d69df18ad9a4f9639f87cc83f089c7c0b51788be2868647ce8cd24ab` |
| 14 | `arm.p384_montjscalarmul.P384_MONTJSCALARMUL_CORRECT` | arm | p384 | montjscalarmul | `curve_group_point_scalar` | no | `4f6362f5dddf8eca272f6913785c8216bb4b9e543df71e0fa2d8a231d68223bf` |
| 15 | `arm.p521_jscalarmul.P521_JSCALARMUL_CORRECT` | arm | p521 | jscalarmul | `curve_group_point_scalar` | no | `19c841b94c78f9b10a9e436c71e3944776a4eda4587569a72d89c141b9d7bcdb` |
| 16 | `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` | x86 | cmul | p384 | `constant_multiply_mod` | no | `2d24bdb9a1142a222ce8a063184d3a5affdf76fbecd8882e66618c944b0f2991` |
| 17 | `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` | x86 | cmul | p521 | `constant_multiply_mod` | no | `7139010be34c6b7b5e5d594490029c1bb370f4ee5633d69fbaacde1cfed1bf46` |
| 18 | `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | x86 | deamont | p256_alt | `fixed_width_x86_demont_inverse_mod` | yes | `2bb79fe4e3975c596ed13645b73dc6085bebb7af67f0828a2e7f9b9f7ac34c9b` |
| 19 | `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | x86 | deamont | p384 | `fixed_width_x86_demont_inverse_mod` | yes | `0868d8fb0886a2e4868d52c55f85d72918824da0bc29f0c43a8c9df4c6562f94` |
| 20 | `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | x86 | deamont | p384_alt | `fixed_width_x86_demont_inverse_mod` | yes | `71bd6b58827fbee8677f64a335478aa7d2b92891c101ae7f831d551338e221fe` |
| 21 | `x86.bignum_emontredc_8n.BIGNUM_EMONTREDC_8N_CORRECT` | x86 | emontredc | 8n | `variable_length_montgomery_reduction` | no | `d496fcc07cb56b61056d2eeb1f0b32e4e24e483cc01a40e22eb1c9005ea13aa2` |
| 22 | `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | x86 | tomont | p384 | `forward_montgomery_conversion` | no | `5e676f7bf0c98055e76884d608d3d8cd3b6986b863758e4be21a45f9133b2335` |
| 23 | `x86.mldsa_pointwise_acc_l7.MLDSA_POINTWISE_ACC_L7_CORRECT` | x86 | mldsa | pointwise_acc_l7 | `post_quantum_mldsa` | no | `3543d2184a66ac98cd6dce8146f95160f7a155e46c844332f3e0e640fa83b150` |
| 24 | `x86.mldsa_reduce.MLDSA_REDUCE_CORRECT` | x86 | mldsa | reduce | `post_quantum_mldsa` | no | `7cb32a56a0ce8ecc14a804f5b106a0171f135f736f36e5b6de92238e004afc17` |
| 25 | `x86.mlkem_intt.MLKEM_INTT_CORRECT` | x86 | mlkem | intt | `post_quantum_mlkem` | no | `b73be742e6cb0f838e376af0c85ea03fa23cdf740701e2ea0f665533bd00340c` |
| 26 | `x86.mlkem_ntt.MLKEM_NTT_CORRECT` | x86 | mlkem | ntt | `post_quantum_mlkem` | no | `58384849583e3f9ea06455c5962d2eb06e17d2d90c01f2012dc06afe66feb686` |
| 27 | `x86.mlkem_tobytes.MLKEM_TOBYTES_CORRECT` | x86 | mlkem | tobytes | `post_quantum_mlkem` | no | `38f6aff5e26c73f2372d1f6d33bac3f97a9977cdbe42075e633a75ce188c1e95` |
| 28 | `x86.mlkem_unpack.MLKEM_UNPACK_CORRECT` | x86 | mlkem | unpack | `post_quantum_mlkem` | no | `c2083b40d6e814114c30092ed15f3668fa174d8a4008ffd8dbc758607fa70301` |
| 29 | `x86.p256_montjadd.P256_MONTJADD_CORRECT` | x86 | p256 | montjadd | `curve_group_point_scalar` | no | `ec181473a508d5ef3d112bc4bf88521ebb6366f8c9e3be0d4649b732f6f9e7e7` |
| 30 | `x86.p256_montjmixadd.P256_MONTJMIXADD_CORRECT` | x86 | p256 | montjmixadd | `curve_group_point_scalar` | no | `a42c48c0733960404821dbd644a525b37dc0e3e9e475eb7869f60848488053b2` |
| 31 | `x86.p256_scalarmul_alt.P256_SCALARMUL_ALT_CORRECT` | x86 | p256 | scalarmul_alt | `curve_group_point_scalar` | no | `0fe617df2631b171b26c368318db812d06bc5193060a4c0e9de2cd928ccc6ba2` |
| 32 | `x86.p256_scalarmulbase.P256_SCALARMULBASE_CORRECT` | x86 | p256 | scalarmulbase | `curve_group_point_scalar` | no | `1cb734e29a280d416cd4675f08713b163314e953c2fb6a6b0f003d72d306cf55` |
| 33 | `x86.p256_scalarmulbase_alt.P256_SCALARMULBASE_ALT_CORRECT` | x86 | p256 | scalarmulbase_alt | `curve_group_point_scalar` | no | `ea112b5bbbebae66a6b6fd0fec13dc65969a2b95586e7b8902dae26c93014df6` |
| 34 | `x86.p384_montjadd_alt.P384_MONTJADD_ALT_CORRECT` | x86 | p384 | montjadd_alt | `curve_group_point_scalar` | no | `89f8ec79336b3ffd8506ff02e97c842cc8bac8406fb6d2f5b31f8dd5e54529a6` |
| 35 | `x86.p521_jadd.P521_JADD_CORRECT` | x86 | p521 | jadd | `curve_group_point_scalar` | no | `90a2bf7b3a5e05524f77f26c447bbefa76b94565ee67e69035bdf0f066a5f6b4` |
| 36 | `x86.p521_jscalarmul_alt.P521_JSCALARMUL_ALT_CORRECT` | x86 | p521 | jscalarmul_alt | `curve_group_point_scalar` | no | `a6ee699a944b8135b70344c572376cdc87de3749c77a0148a8959043d0a57767` |

## 4. Digests

- `research/experiments/xcii678/classify_reserve.py` sha256
  `e161650a2dfb01f120ea69d4ac2d0ecba9fb1a7c85c739c98c54db84fd7b84a7`
- `research/experiments/xcii678/reserve-classification.json` sha256
  `f794402082d7676ddf8dce48d1809a2ed17345f4f759057018e1ec17a63d4b2a`
- `research/experiments/xcii678/test_classify_reserve.py` sha256
  `901db8b600779cd971fe39cf3ea36270109bc5a76d92f300efbbe8151fcd5b8f`
- `research/experiments/xcii678/README.md` sha256
  `05022bf2e77c28bfaecc7eed231a32d7a719f213ac2e29e93395e0f6e2670cff`

Test run (verbatim summary):

```text
python3 research/experiments/xcii678/test_classify_reserve.py -v
Ran 3 tests in 0.165s
OK
```

The classification JSON pins the pre-spend 36-task reserve bytes (file sha256
`8699a2a0dada0c3c667a85049fec9c265cfe9186e2dfbe9a7dcdc8604fe1dcf7`, task-list sha256
`56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac`), which were archived
byte-identically as `research/axis-a/sealed-reserve-v2.json` in Phase 2. The classifier
accepts `--reserve research/axis-a/sealed-reserve-v2.json --record-reserve-path
research/axis-a/sealed-reserve.json` to reproduce the exact JSON bytes after the spend.

## 5. Limits

- Static classification from public query shape alone; no human proof was opened and no
  emission/guard/census tool was invoked in Phase 1.
- In-scope mapping is a scope judgement for the current frozen constructors, not a proof
  claim and not a coverage or synthesis claim. The other 33 ids are out of scope for the
  current frozen constructors on public shape alone.
- No `TODO.md`, `README.md`, `CHANGELOG.md`, historical receipt, reserve1 file, or
  `research/sealed/frozen.json` was edited.
