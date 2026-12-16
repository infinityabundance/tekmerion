# XCII.684 — mechanical shape-tested reserve selection (T11.110.1)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `021bf30a08beaa408012c0843c384944f1f68246`
- **Scope:** Canonical witness table, fail-closed scope module, future reserve3 selector, recheck of the current 33 active reserve ids, and tests. No human proof file was opened or read. No reserve spend was made. No git commit, push, tag, or branch switch was performed.

## 1. Rule and method

A reserve id is in scope only if the frozen constructor has a kernel-checked success on at least one exposed target or private/dev-corpus routine of the same typed query shape. A recognised shape without such a witness is out of scope; an emitted answer, a residual, or a statement shape is not a witness.

- `research/axis-a/reserve-shape-witnesses.json` records, per typed query-shape class, the concrete witnesses with task, routine, source class, arch, theorem, exact `===VERDICT=== status=checked ...` line, cited receipt path, receipt SHA-256, and evidence pointer. Classes with no witness record an empty witness list and an explicit reason.
- `tools/reserve_scope.py` validates each witness fail-closed: cited receipt must exist, match its recorded SHA-256, contain the cited checked verdict line verbatim as a receipt line, match the theorem, have `verdict=checked`, `hyp=0`, `frees=0`, `axiom_mask`, `object_sha256`, and an allowed source class (`exposed` or `private_dev_corpus`). Missing, emitted-only, residual-only, non-checked, digest-mismatched, or proof-path receipts are rejected.
- `filter_in_scope`, `select_reserve`, and `require_witnesses` apply the rule mechanically. `select_reserve` takes sorted in-scope ids up to a cap and never returns an id without a valid witness; `require_witnesses` raises `ScopeError` for any unwitnessed id.
- `research/sealed/reserve3/select_reserve3.py` is the new future selector. Its `require_scope_module()` guard checks that `tools/reserve_scope.py` is the loaded module and exposes the required scope functions; `build_selection` refuses to select/spend without a valid witness and `build_targets` refuses when the selected list is empty. Historical reserve1/reserve2 selectors were not modified.

## 2. Witness table

Only `fixed_width_x86_demont_inverse_mod` has witnesses. All other classes used by the 36 reserve ids have zero witnesses.

### `fixed_width_x86_demont_inverse_mod`

| task | source | theorem | receipt | conclusion_sha256 |
| --- | --- | --- | --- | --- |
| `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | exposed | `BIGNUM_DEAMONT_P256_ALT_CORRECT` | `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` | `68e3e3d2e4976008ba8779b943157b87420b1837eb2fd5e13248a44138e9adcd` |
| `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | exposed | `BIGNUM_DEAMONT_P384_CORRECT` | `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` | `cdb201a841bfa085ff3d47101d54ce4ec61a42a7060e0a93f87b1a98182283da` |
| `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | exposed | `BIGNUM_DEAMONT_P384_ALT_CORRECT` | `research/receipts/xcii681-x86-deamont-dis-ch-tac.md` | `5e3c34696a5e0b6ee1e726b2483907f8b6f2f26b6ca7772859cd42b320c9c0dc` |
| `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | exposed | `BIGNUM_DEMONT_P384_CORRECT` | `research/receipts/xcii668-p384-admission.md` | `3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b` |
| `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | exposed | `BIGNUM_DEMONT_P384_ALT_CORRECT` | `research/receipts/xcii668-p384-admission.md` | `5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508` |
| `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | exposed | `BIGNUM_DEMONT_P256_ALT_CORRECT` | `research/receipts/xcii570-x86-montgomery.md` | `daec79b7c6eb1de7b518fa2a9259bbc801f1c34d6fe393698d91c6528ce04578` |

The three `deamont` targets are also admitted in `research/receipts/xcii682-deamont-admission.md`; the p256_alt demont target is admitted in `research/receipts/xcii571-x86-coverage.md`. The witness file records the admission receipt digests too.

### Other classes — no witness

- `forward_montgomery_conversion`: no kernel-checked success of forward tomont shape; coverage has 0 accepted tomont rows, no checked observation/receipt target, dev-corpus mont is de-Montgomery.
- `constant_multiply_mod`: no kernel-checked cmul witness; coverage 0 accepted cmul rows, no checked observation/receipt target, no dev-corpus routine.
- `variable_length_montgomery_reduction`: no kernel-checked emontredc witness. The checked private dev-corpus variable-length mod routines (XCII.608/609/610) are digit-serial `x MOD n`, not the emontredc Montgomery-reduction shape with `2 EXP (64 * val k)`.
- `modular_inverse`: no bignum-array modinv witness. The two accepted `word_negmodinv` rows are single-word modulo `2 EXP 64`, a different typed query shape.
- `curve_group_point_scalar`: no kernel-checked p256/p384/p521 group/point/scalar witness.
- `post_quantum_mlkem`: no kernel-checked ML-KEM witness.
- `post_quantum_mldsa`: no kernel-checked ML-DSA witness.
- `other_unrecognised`: no reserve id and no witness.

Search evidence command output recorded verbatim:

```text
coverage_rows 898 official_accepted 279
accepted_contains tomont 0
accepted_contains cmul 0
accepted_contains emontredc 0
accepted_contains modinv 2
accepted_contains jntt 0
accepted_contains jadd 0
accepted_contains jscalarmul 0
accepted_contains scalarmul 0
accepted_contains montjadd 0
accepted_contains montjscalarmul 0
accepted_contains mlkem 0
accepted_contains mldsa 0
observation_transcripts_with_checked_verdict 223
receipt_checked_theorem_tokens 53
receipt_checked_contains TO 0 []
receipt_checked_contains CMUL 0 []
receipt_checked_contains EMONTREDC 0 []
receipt_checked_contains MODINV 0 []
receipt_checked_contains MLKEM 0 []
receipt_checked_contains MLDSA 0 []
receipt_checked_contains P256_MONTJ 0 []
receipt_checked_contains P384_MONTJ 0 []
receipt_checked_contains P521_J 0 []
```

## 3. Recheck of the current 33 active reserve ids

Command and output:

```text
$ python3 research/experiments/xcii684/recheck_reserve_scope.py --write
wrote research/experiments/xcii684/reserve-scope-recheck.json
counts total=33 witness_present=0 witness_absent=33 in_scope=0 out_of_scope=33
class constant_multiply_mod count=2
class curve_group_point_scalar count=16
class forward_montgomery_conversion count=3
class modular_inverse count=1
class post_quantum_mldsa count=3
class post_quantum_mlkem count=7
class variable_length_montgomery_reduction count=1
in_scope_ids_sorted
selected_ids
spend_permitted false
spend_statement no reserve spend is permitted until a frozen constructor has a kernel-checked witness for a remaining typed query shape; no spend is made
recheck_sha256 1bf8d406abcdb45e85e46cd7883067a7b0f21ec6bdeccfd789d05eb85f592efb
```

Result: **0 of 33 active reserve ids have a valid kernel-checked same-shape witness; 0 are in scope; no reserve spend is permitted and no spend is made.**

Full 33-row summary (also in `research/experiments/xcii684/reserve-scope-recheck.json`, which carries each row's reason):

| # | task | arch | op | family | shape class | witness | in_scope |
| ---: | --- | --- | --- | --- | --- | --- | --- |
| 1 | `arm.bignum_modinv.BIGNUM_MODINV_CORRECT` | arm | modinv |  | `modular_inverse` | no | no |
| 2 | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | arm | tomont | p384 | `forward_montgomery_conversion` | no | no |
| 3 | `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT` | arm | tomont | p521 | `forward_montgomery_conversion` | no | no |
| 4 | `arm.mldsa_intt.MLDSA_INTT_CORRECT` | arm | mldsa | intt | `post_quantum_mldsa` | no | no |
| 5 | `arm.mlkem_basemul_k3.MLKEM_BASEMUL_K3_CORRECT` | arm | mlkem | basemul_k3 | `post_quantum_mlkem` | no | no |
| 6 | `arm.mlkem_intt.MLKEM_INTT_CORRECT` | arm | mlkem | intt | `post_quantum_mlkem` | no | no |
| 7 | `arm.mlkem_tobytes.MLKEM_TOBYTES_CORRECT` | arm | mlkem | tobytes | `post_quantum_mlkem` | no | no |
| 8 | `arm.p256_montjadd_alt.P256_MONTJADD_ALT_CORRECT` | arm | p256 | montjadd_alt | `curve_group_point_scalar` | no | no |
| 9 | `arm.p256_montjmixadd_alt.P256_MONTJMIXADD_ALT_CORRECT` | arm | p256 | montjmixadd_alt | `curve_group_point_scalar` | no | no |
| 10 | `arm.p256_montjscalarmul.P256_MONTJSCALARMUL_CORRECT` | arm | p256 | montjscalarmul | `curve_group_point_scalar` | no | no |
| 11 | `arm.p256_montjscalarmul_alt.P256_MONTJSCALARMUL_ALT_CORRECT` | arm | p256 | montjscalarmul_alt | `curve_group_point_scalar` | no | no |
| 12 | `arm.p256_scalarmul.P256_SCALARMUL_CORRECT` | arm | p256 | scalarmul | `curve_group_point_scalar` | no | no |
| 13 | `arm.p384_montjadd_alt.P384_MONTJADD_ALT_CORRECT` | arm | p384 | montjadd_alt | `curve_group_point_scalar` | no | no |
| 14 | `arm.p384_montjscalarmul.P384_MONTJSCALARMUL_CORRECT` | arm | p384 | montjscalarmul | `curve_group_point_scalar` | no | no |
| 15 | `arm.p521_jscalarmul.P521_JSCALARMUL_CORRECT` | arm | p521 | jscalarmul | `curve_group_point_scalar` | no | no |
| 16 | `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` | x86 | cmul | p384 | `constant_multiply_mod` | no | no |
| 17 | `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` | x86 | cmul | p521 | `constant_multiply_mod` | no | no |
| 18 | `x86.bignum_emontredc_8n.BIGNUM_EMONTREDC_8N_CORRECT` | x86 | emontredc | 8n | `variable_length_montgomery_reduction` | no | no |
| 19 | `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | x86 | tomont | p384 | `forward_montgomery_conversion` | no | no |
| 20 | `x86.mldsa_pointwise_acc_l7.MLDSA_POINTWISE_ACC_L7_CORRECT` | x86 | mldsa | pointwise_acc_l7 | `post_quantum_mldsa` | no | no |
| 21 | `x86.mldsa_reduce.MLDSA_REDUCE_CORRECT` | x86 | mldsa | reduce | `post_quantum_mldsa` | no | no |
| 22 | `x86.mlkem_intt.MLKEM_INTT_CORRECT` | x86 | mlkem | intt | `post_quantum_mlkem` | no | no |
| 23 | `x86.mlkem_ntt.MLKEM_NTT_CORRECT` | x86 | mlkem | ntt | `post_quantum_mlkem` | no | no |
| 24 | `x86.mlkem_tobytes.MLKEM_TOBYTES_CORRECT` | x86 | mlkem | tobytes | `post_quantum_mlkem` | no | no |
| 25 | `x86.mlkem_unpack.MLKEM_UNPACK_CORRECT` | x86 | mlkem | unpack | `post_quantum_mlkem` | no | no |
| 26 | `x86.p256_montjadd.P256_MONTJADD_CORRECT` | x86 | p256 | montjadd | `curve_group_point_scalar` | no | no |
| 27 | `x86.p256_montjmixadd.P256_MONTJMIXADD_CORRECT` | x86 | p256 | montjmixadd | `curve_group_point_scalar` | no | no |
| 28 | `x86.p256_scalarmul_alt.P256_SCALARMUL_ALT_CORRECT` | x86 | p256 | scalarmul_alt | `curve_group_point_scalar` | no | no |
| 29 | `x86.p256_scalarmulbase.P256_SCALARMULBASE_CORRECT` | x86 | p256 | scalarmulbase | `curve_group_point_scalar` | no | no |
| 30 | `x86.p256_scalarmulbase_alt.P256_SCALARMULBASE_ALT_CORRECT` | x86 | p256 | scalarmulbase_alt | `curve_group_point_scalar` | no | no |
| 31 | `x86.p384_montjadd_alt.P384_MONTJADD_ALT_CORRECT` | x86 | p384 | montjadd_alt | `curve_group_point_scalar` | no | no |
| 32 | `x86.p521_jadd.P521_JADD_CORRECT` | x86 | p521 | jadd | `curve_group_point_scalar` | no | no |
| 33 | `x86.p521_jscalarmul_alt.P521_JSCALARMUL_ALT_CORRECT` | x86 | p521 | jscalarmul_alt | `curve_group_point_scalar` | no | no |

Reserve3 selector output:

```text
$ python3 research/sealed/reserve3/select_reserve3.py
selected_task_ids
in_scope_ids_sorted
spend_permitted false
spend_statement no reserve spend is permitted until a frozen constructor has a kernel-checked witness for a remaining typed query shape; no spend is made
```

## 4. Tests — verbatim

```text
$ python3 tests/test_reserve_scope.py -v
test_current_33_active_reserve_ids_have_zero_in_scope (__main__.ReserveScopeCurrentReserveTests.test_current_33_active_reserve_ids_have_zero_in_scope) ... ok
test_reserve3_selector_uses_scope_module_and_refuses_unwitnessed (__main__.ReserveScopeCurrentReserveTests.test_reserve3_selector_uses_scope_module_and_refuses_unwitnessed) ... ok
test_emitted_only_residual_and_missing_witnesses_rejected (__main__.ReserveScopeWitnessTests.test_emitted_only_residual_and_missing_witnesses_rejected) ... ok
test_recognised_shape_without_witness_is_out_of_scope (__main__.ReserveScopeWitnessTests.test_recognised_shape_without_witness_is_out_of_scope) ... ok
test_valid_kernel_witness_is_accepted (__main__.ReserveScopeWitnessTests.test_valid_kernel_witness_is_accepted) ... ok
test_verdict_line_must_be_a_receipt_line (__main__.ReserveScopeWitnessTests.test_verdict_line_must_be_a_receipt_line) ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.268s

OK
```

These cover: (a) recognised shape with no kernel-checked witness rejected; (b) valid witness accepted; (c) emitted-only, residual, missing receipt, missing verdict line, and digest-mismatch witnesses rejected; (d) current 33 active reserve ids verified with 0 in scope, plus reserve3 selector guard/refusal.

## 5. Digests

```text
1bf8d406abcdb45e85e46cd7883067a7b0f21ec6bdeccfd789d05eb85f592efb  research/experiments/xcii684/reserve-scope-recheck.json
bc4579d12b08f58bfeec26bc5b272c743c15deb5abad86e60356050ddabc1ebb  research/axis-a/reserve-shape-witnesses.json
5d57f46b20bae9588638e79962e7ac8bbbbb896ab2a77c83bfe30590b03a02e0  tools/reserve_scope.py
```

## 6. Changed files

- `research/axis-a/reserve-shape-witnesses.json` (new canonical witness table)
- `tools/reserve_scope.py` (new fail-closed scope module)
- `research/sealed/reserve3/select_reserve3.py` (new future selector)
- `research/sealed/reserve3/README.md` (new)
- `research/experiments/xcii684/recheck_reserve_scope.py` (new)
- `research/experiments/xcii684/reserve-scope-recheck.json` (new)
- `research/experiments/xcii684/README.md` (new)
- `tests/test_reserve_scope.py` (new)
- `research/receipts/xcii684-reserve-shape-rule.md` (new, this file)

## 7. Limits

- Witness search was over existing canonical records (coverage ledger, observation verdict transcripts, receipts, dev-corpus manifests/receipts). A success recorded only in an uncommitted scratch artifact was not treated as a witness; none was invented.
- The only witnessed shape class is `fixed_width_x86_demont_inverse_mod`, and all three reserve2 ids of that class are already spent, so the current active 33 contain zero in-scope ids. No reserve spend was made.
- The witness validator checks the cited receipt line and digest, not a fresh HOL run; the underlying kernel checks are the cited XCII.570/668/681 receipts and XCII.571/668/682 admissions.
- The reserve3 selector's `--hash-specs` path would open proof files if selected; it is not invoked in this zero-selection state and must run under `tools/proof_access.py unlock-run` with a logged exposure record if a future witness-backed selection needs spec hashing.
- No `TODO.md`, `README.md`, `CHANGELOG.md`, historical receipt, reserve1/reserve2 selector, or `.bench/problems.json` was edited.
