# XCII.743 — T11.116.22 unified Montgomery calculus and operation/output-contract separation

T11.116.22 (P1). This receipt records the typed Montgomery calculus layer, the
separation of the seven Montgomery operators from the independent output
contract (guard, equality form, bounds and correction), the shared construction
core reusing the existing `scalar_calculus`, `mont_unguarded_primitives`,
`montgomery` and emitter routes, the before/after code metrics, the mandatory
`src/**` refreeze/identity protocol, unchanged re-emitted answers and the
kernel replay of a private `tomont-real` fixture. No human proof file was read
or listed (`research/axis-a/proof-consultations.jsonl` remains 0 lines), no
reserve target was spent, and no coverage, reserve or HOL/kernel speed claim is
made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, base commit `004c02127ed3caf704f09c15ae03a947997d916c` (this receipt precedes its commit)
- supersedes: []
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=004c02127ed3caf704f09c15ae03a947997d916c branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Resource record and limits

Before the heavy runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          42           0          24          67
Swap:            125          54          70
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  101G  93% /mnt/1tb_kingston
```

Every cargo/build/test/census/replay command ran sequentially through
`tools/cap.sh` or `tools/cap_cargo.sh` with a 16G cap (or a 4G cap for the
lightweight freeze/store/replay-simulation checks), one heavy process at a
time, with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11_116_22/sessions.jsonl`.
No cap fired. One `emission_census.py` invocation was refused by
`tools/cap.sh` before launch with `heavy-session lock busy` while a 4G freeze
command held the session lock; it was re-run alone and returned rc=0. Ledger
summary at write time:

```text
kernel_sessions=24 elapsed_s=579.474 max_session_s=246.983 nonzero_rc=0
```

Proof tree locked and exposure log empty (`python3 tools/proof_access.py
status` reports `locked: true`, `content_read: false`, roots mode `0000`;
`wc -l research/axis-a/proof-consultations.jsonl` is `0`). No proof build was
run; disk stayed above 100 GB free.

## 2. Shared typed model and construction core

New module `src/tools/arith_derive/mont_calculus.rs` (1,487 lines, 54,705
bytes, sha256
`e8bb68b2e6271d972dfee8b0f0710051a43fa7c68e740b0d1765d527d2942e17`) is
registered in `src/tools/arith_derive/mod.rs` and re-exported. It is generic:
no task id, modulus literal or machine register is a key; every role is a
decoded `Quantity`, the symbolic modulus is a `BasePoly`, and the width is a
validated `ScalarWidth`.

Operation side:

- `MontOperation` — the seven named operators (`MontMul`, `AMontMul`,
  `MontSqr`, `AMontSqr`, `ToMont`, `DeMont`, `DeAMont`) with stable operation
  tokens and `from_token`.
- `MontArithmetic` — the independent arithmetic semantics:
  `MontArithmeticKind::{Product, Square, ForwardConversion, Reduction}`, the
  radix-factor direction `MontFactor::{InverseRadix, Radix}`, and operand
  arity. `MontMul`/`AMontMul` share `Product`/`InverseRadix`/2;
  `MontSqr`/`AMontSqr` share `Square`/`InverseRadix`/1; `ToMont` is
  `ForwardConversion`/`Radix`/1; `DeMont`/`DeAMont` share
  `Reduction`/`InverseRadix`/1.
- `MontArithmetic::local_limb_relation` builds the shared
  `LocalLimbProductCarry` limb-product relation for product/square arithmetic
  and refuses a unary arithmetic or a distinct square operand by name.

Output side:

- `MontOutputContract` is a separate independent value with `MontGuard`
  (`Guarded`/`Unguarded`), `MontEqualityForm` (`Congruence`/`Canonical`),
  `MontBounds` (input guard bound, intermediate multiple bound, result bound)
  and `MontCorrection` (`None`/`ConditionalSubtract`/`ConditionalSelect`/
  `Fold`). `obligations()` enumerates the active
  `MontOutputObligation::{Guarded, Unguarded, Congruence, Canonical, Bounds,
  Correction}` kinds; `validate()` refuses inconsistent contracts (guarded
  without an input bound, unguarded with an input bound, canonical without a
  result bound, intermediate multiple below two, or a conditional correction
  multiple other than two).
- `MontOperation::preset_contract()` supplies the default contract for each
  operator, but callers pass a `MontOutputContract` separately; the same
  arithmetic operation can carry either valid contract.

Shared construction core:

- `MontProductRoles`, `MontReductionRoles`, `MontCorrectionRoles` and
  `MontCoreRoles` are generic decoded role bundles.
- `MontConstructionCore::build(operation, contract, roles)` validates the
  contract, builds the shared `LocalLimbProductCarry` (product/square only),
  builds the shared `QuotientRemainder` (all seven operations) and the shared
  `ConditionalCorrection` (iff the contract carries a correction obligation),
  and records the active obligations.
- `MontConstructionCore::recipe_for_contract(operation, contract)` selects the
  typed proof-producing unguarded recipe from the contract alone:
  `ConditionalSelect -> MontUnguardedRecipe::conditional_select()`,
  `ConditionalSubtract|Fold -> mask_carry()`; guarded contracts and contracts
  without a correction obligation are refused with named reasons.

Concrete reuse in existing production code:

- `src/tools/emit.rs` (`+41/-12`, file sha256
  `5c61f44648ffce1de2976c705068604f7145d8ac3b13275fb03bfb7e15fd7b8f`):
  `montgomery_operation` maps the parsed `Conclusion` to `MontOperation`;
  `montgomery_kind` derives `(ModMulOp, almost)` from
  `MontOperation::arithmetic()` and the preset contract's equality form; and
  `mont_reduction_close_unguarded` now builds the typed `MontOutputContract`
  (`DeAMont`, unguarded, canonical, bounded raw result, conditional
  correction selected from the decoded `x86_cmov`) and asks
  `MontConstructionCore::recipe_for_contract` for the recipe instead of the
  former boolean branch.
- `src/tools/arith_derive/montgomery.rs` (`-5` lines net): the
  `truncation_relation` and `product_split_relation` helpers now route through
  `MontOperation::MontMul.arithmetic().local_limb_relation(...)`; the
  `LocalLimbProductCarry::new` calls moved into the shared calculus module.
- `src/tools/arith_derive/mod_unguarded_primitives.rs` and
  `scalar_calculus.rs` were reused unchanged; their existing primitives lower
  the shared core and the pinned recipes.

Bridge-support analysis (not modified, to keep emitted answers byte-identical):

- `tools/bridge_fwd_mont.ml`: 1,108 lines, 47,997 bytes, sha256
  `f15bf34784cb51ac1f374c9b806dc23ba2b85d36af302732ae60da4187c438fe`, 64
  prefixed (`fwd_`/`FWD_`) definitions; unchanged.
- `tools/bridge_cmul.ml`: 1,623 lines, 68,304 bytes, sha256
  `afaba16b768fec63eb021aee018b44b63a0e617a3053c9ad252fca14175ff107`, 98
  prefixed (`cmr_`/`CMR_`) definitions; unchanged.
- 60 prefixed solver-primitive suffixes are shared between the two files
  (`solve_linear`, `propagate`, `try_row`, `rest_bounds`, `unit_elim`,
  `quotient`, `combine_theorems`, `prove_w_lt_p`, `WORD_CMP_RULES`,
  `MOD_UNIQ_CURRY`, ...; measured in the metrics JSON). Extracting a shared
  OCaml solver core is a future migration step, blocked here because both
  files are inlined into answers by `route_support_sources`/reachability and
  their bytes participate in answer hashes, construction-record evidence and
  the known hand-authored-text inventory; changing them requires
  re-verifying every private `tomont-real`/`cmul-real` answer and updating the
  construction-record ledger. No OCaml bridge file was modified.

## 3. Tests and before/after metrics

Reproducible tool: `tools/mont_calculus_metrics.py` (290 lines, sha256
`819898883e48ab3adcd7234a708fe38f5dc6cd200e61c57d5061c54794238905`), comparing
committed refs `599ad9f0f24cb1b4d5ee4428ea4d5797fe43fbec` (before) and
`d62af07959d704e5bdd433c97416f419cf8ffacd` (implementation consolidation).
Committed output: `research/receipts/xcii743-mont-calculus-metrics.json`
(20,162 bytes, sha256
`d852576eba7c6d1c67c97b39796a51c3a9705a7e125eea78907af73d01066dde`).

Measured code deltas:

```text
src/tools/arith_derive/mont_calculus.rs      0 -> 1487 lines (+1487, 54,705 bytes)
src/tools/arith_derive/mod.rs              576 ->  578 lines (+2)
src/tools/arith_derive/montgomery.rs      2645 -> 2640 lines (-5)
src/tools/arith_derive/mont_unguarded_primitives.rs 2535 -> 2535 lines (+0)
src/tools/emit.rs                        44884 -> 44913 lines (+29)
tests/t11_116_22_mont_calculus.rs            0 ->  533 lines (+533, 19,887 bytes)
consolidated modules (mod + montgomery + emit) 48105 -> 48131 lines (+26)
shared module public declarations/methods: 61
```

Measured reuse call sites (before -> after):

```text
montgomery.rs: LocalLimbProductCarry::new 2 -> 0; MontOperation:: 0 -> 1;
               local_limb_relation 0 -> 1
emit.rs:       MontUnguardedRecipe 4 -> 2; MontOperation:: 0 -> 5;
               MontConstructionCore 0 -> 1; MontOutputContract 0 -> 1;
               MontArithmetic 0 -> 2; recipe_for_contract 0 -> 1
```

The new integration test `tests/t11_116_22_mont_calculus.rs` (533 lines,
sha256
`39842204d3047ac9df5539d13ad3f4f8b321d8a0ee73f94ad8e32996c62bb5bd`)
instantiates the shared core for all seven operators at widths 32 and 64 with
generic decoded role names, checks equality with direct `QuotientRemainder`,
`ModularCongruence`, `LocalLimbProductCarry` and `ConditionalCorrection`
lowerings, verifies paired operations share arithmetic and differ only in
contract, checks the unguarded recipe selection/render against the pinned
templates, exercises the existing `EntryCancellation`/`montgomery.rs`
constructor path, and classifies committed dev-corpus queries
(`research/dev-corpus/mont/query_montmul_n4.txt`,
`research/dev-corpus/mont/query_dev_n4.txt`,
`research/dev-corpus/tomont/query_tomont_dev_n6.txt`,
`research/dev-corpus/tomont/query_x86_tomont_n6.txt`,
`research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt`) into the
matching operation/contract pairs.

Actual test outputs (all capped 16G, one at a time):

```text
$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --lib mont_calculus -- --nocapture
running 10 tests
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 1139 filtered out; finished in 0.00s
cap.sh: group=2267059 rc=0 sampled_group_peak_rss_kb=2883088 max_process_vmhwm_kb=2966268 elapsed_s=59.053

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_116_22_mont_calculus -- --nocapture
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2293074 rc=0 sampled_group_peak_rss_kb=3668592 max_process_vmhwm_kb=3666980 elapsed_s=70.497

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo clippy --all-targets --offline -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 17.18s
cap.sh: group=2305267 rc=0 sampled_group_peak_rss_kb=1864312 max_process_vmhwm_kb=1760968 elapsed_s=17.233

$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --no-fail-fast
all lib/integration/doc tests passed (doc-tests: 8 passed, 0 failed, 1 ignored); rc=0
cap.sh: group=2370098 rc=0 sampled_group_peak_rss_kb=383956 max_process_vmhwm_kb=519256 elapsed_s=55.116

$ tools/cap.sh --timeout 1200 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 408 tests in 53.011s
OK (skipped=1)
cap.sh: group=2381700 rc=0 sampled_group_peak_rss_kb=510952 max_process_vmhwm_kb=503896 elapsed_s=53.089
```

No proof-cost comparison is claimed: proof texts and emitted answers are
unchanged (§5), and no new kernel proof was generated.

## 4. Refreeze / identity protocol (`src/**` changed)

`src/tools/arith_derive/{mont_calculus,mod,montgomery}.rs` and
`src/tools/emit.rs` changed, so the mandatory refreeze protocol was performed.

- Release build: `tools/cap_cargo.sh --timeout 1800 16G -- cargo build
  --release --offline`, rc=0 (`cap.sh: group=2345301 rc=0
  sampled_group_peak_rss_kb=2943568 max_process_vmhwm_kb=2954016 elapsed_s=83.324`).
  - Before: `target/release/emit` sha256
    `5f5d7457c9f7f2900a12ba805d06ccfdfe6ad9fc34bb311b468b0bcc92900ce4`;
    `target/release/emit_x86` sha256
    `427d5f8fbc8f57bcf00fc7b6641dac54e4ed15d856992ae6344db667355b6bcc`.
  - After: `target/release/emit` sha256
    `1fd7e73575cfbdff0cbf7cd9a3733de888e7119245b672ebe361bd1852f10324`
    (6,175,352 B); `target/release/emit_x86` sha256
    `465e7133b2d25b6da4bce33cacd380934af4e7538b1484d0b7982a35ad5866c7`
    (6,321,848 B). `Cargo.lock` unchanged:
    `1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1`;
    `src/tools/emit.rs` sha256
    `5c61f44648ffce1de2976c705068604f7145d8ac3b13275fb03bfb7e15fd7b8f`.
- Debug build: `tools/cap_cargo.sh --timeout 1800 16G -- cargo build
  --offline`, rc=0 (`cap.sh: group=2348906 rc=0
  sampled_group_peak_rss_kb=3110716 max_process_vmhwm_kb=3266408 elapsed_s=17.448`);
  `target/debug/emit` sha256
  `af7bf67039246ae00614cc7510f1f2198cb9902e205300477f130a6afca913d9`
  (18,848,056 B), `target/debug/emit_x86` sha256
  `b4874625012ed83c7261ddfddf0ddd75c423f2258901846a261b4f07d1cbb93d`
  (19,244,152 B).
- Deterministic double freeze: `.bench/t11_116_22/frozen_run1.json` and
  `frozen_run2.json` byte-identical, sha256
  `20de5259b523c5a6efcf5ff517e73dab87eca9e8cbd9f3f468c213d7ee70ed73`;
  `research/sealed/frozen.json` identical.
- `tools/frozen_artifact.py store`/`verify` (capped 4G, rc=0): new `.xz`
  artifacts
  `research/sealed/artifacts/sha256/1fd7e73575cfbdff0cbf7cd9a3733de888e7119245b672ebe361bd1852f10324.xz`
  (stored 1,779,272 B, sha256
  `dfafd91b8ba556036a3852d6da92e6631ab629e119342fd041b3af7d90951a33`) and
  `research/sealed/artifacts/sha256/465e7133b2d25b6da4bce33cacd380934af4e7538b1484d0b7982a35ad5866c7.xz`
  (stored 1,807,152 B, sha256
  `ef1d0940dd78ad2be50497663601a434caa8c27631ffabc1b674f6982b1853dc`);
  `verify=ok artifacts=2 store=research/sealed/artifacts`. Both under
  8,388,608 B.
- 279-row census refreshed (`tools/cap.sh --timeout 1800 16G -- python3
  tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt
  --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest
  research/axis-a/disclosed-development-allowlist.json --out
  research/axis-a/current-emission.csv`, rc=0, ledger elapsed 246.983 s):
  before/after 279 rows; `task`, `emission_path`, `emitted_sha256`,
  `audit_sha256`, `matches`, `command` changed=0; matches before/after
  `{'yes': 233, 'no': 46}`; changed fields only `compiler_revision`,
  `emitter_sha256`, `emitter_bytes_sha256`, `emitter_source_sha256` (279
  each); compiler revision `599ad9f0f24cb1b4d5ee4428ea4d5797fe43fbec`;
  emitter source identity
  `5aeeb31b48035a90c63221257b2f8ac6354cb89311744b1af98bc7a87e1cae5b`.
- Because `src/tools/emit.rs` changed, the `src/tools/emit.rs` evidence
  `sha256` field was refreshed in the five construction records that list it
  (`x86.bignum_deamont_p256_alt`, `x86.bignum_deamont_p384`,
  `x86.bignum_deamont_p384_alt`, `x86.bignum_demont_p384`,
  `x86.bignum_demont_p384_alt`) from `f714791d…` to `5c61f446…`; no
  count/inventory/decision/prose cell changed; `hand-choices.csv` was
  regenerated deterministically via
  `evidence_dimensions._regenerate_hand_choices_ledger` (only the five
  `record_sha256` digests changed). `tools/hand_choices.py --records
  research/axis-a/construction-records` remains 3 hand choices across 7
  records (3 routine-specific hand-authored texts, 0 still-hand-supplied
  historical items; 47 derived, 5 no longer needed).
- `python3 tools/evidence_dimensions.py --refresh-emission
  research/axis-a/evidence-dimensions.csv`: `rows 279`, `changed 0`,
  `emitter_source_sha256 5aeeb31b…`; `--check-dimensions`: `rows 279`,
  `dimensions_checked 2511`, `policy_differences_recorded 0`,
  `allowed_transitions 0`, `policy_regressions 0`.
- The sealed performance gate candidate
  `research/sealed/perf-gate-candidate-incremental-dsfb.json` advanced its
  `base_ref` to `dee37e8d5a53dbbdd9139c9ed9a8c434ce17a8dd` in commit
  `1bbb907d`.
- Blob-size check for new blobs: `.xz` artifacts 1,779,272 B and 1,807,152 B,
  metrics JSON 20,162 B, receipt itself below 8,388,608 B; no evidence blob
  exceeds the 8 MiB limit.

## 5. Unchanged re-emitted answers and kernel replay of the private fixture

Re-emitted with the rebuilt debug emitter (`target/debug/emit` sha256
`af7bf670…`; `target/debug/emit_x86` sha256 `b4874625…`); all four answers are
byte-identical to the prior verified answers:

```text
45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2  .bench/t11_116_22/answers/p256_alt.answer    7323 B
2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491  .bench/t11_116_22/answers/p384.answer       25817 B
acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0  .bench/t11_116_22/answers/p384_alt.answer   25821 B
9c759dfca8826f02d94198804576dc34ff0465bfb63cf0ca9aea2dbdc1977824  .bench/t11_116_22/answers/bignum_tomont_real_p384.answer 428113 B
```

The first three match the prior `x86.bignum_deamont_*` answers in XCII.681/682
(`45fb3622…`, `2a78216c…`, `acab67c3…`); the fourth matches the private
`arm.bignum_tomont_real_p384` answer in XCII.727 (`9c759dfc…`, 428,113 B).
The private `tomont-real` p384 fixture was then kernel-replayed through the
unchanged sealed-clean cold runner (no preloaded image; `upstream_proof`
`reachable=no read=no`):

```text
$ tools/cap.sh --timeout 1200 16G -- python3 tools/sealed_clean_capture.py --mode cold \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --answer .bench/t11_116_22/answers/bignum_tomont_real_p384.answer \
  --image-dir .bench/sealed-clean/arm/image \
  --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --workdir .bench/t11_116_22/cold_arm_p384 \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --cap 16G --timeout 900
image_manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e
image_freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01
answer_sha256=9c759dfca8826f02d94198804576dc34ff0465bfb63cf0ca9aea2dbdc1977824
object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
cold_wall_s=42.067615
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
===RESIDUAL===
===CLOSED===
cap.sh: group=2358660 rc=0 sampled_group_peak_rss_kb=315644 max_process_vmhwm_kb=315644 elapsed_s=42.064
cap.sh: group=2357844 rc=0 sampled_group_peak_rss_kb=78524 max_process_vmhwm_kb=31268 elapsed_s=51.320
```

The conclusion digest `0a8ded2b…` and answer digest `9c759dfc…` match the
prior XCII.727 fixture, so the verified output is unchanged. This is a
development/private-fixture replay only; no coverage, reserve or admission
claim is made.

## 6. Remaining x86 `lg`/`adx` and n25519 instruction-level closure

Investigated from committed metadata/receipts and the existing focused test
`tools::arith_derive::carry_graph::tests::concrete_dev_adx_and_lg_are_single_chain_or_legacy`
(rc=0, run capped 16G):

- **x86 `adx` (dev corpus n=4):** decoded report is
  `carry-graph arch=x86 instructions=46 values=33 products=8 segments=7
  chains=2 clobbers=5`; the object has 4 `adcx`, 0 `adox`, 2 CF chains and 0 OF
  chains. `shape::classify_mulx_dual_carry` requires both `adcx` and `adox`
  and refuses with `dual-carry-missing-chain`; XCII.642 recorded the kernel
  capture refusing with `Failure("NO_TAC")`. The remaining closure is a
  single-CF/borrow-chain (and `sbb`) Montgomery-reduction instruction-level
  route plus recogniser admission of a single carry chain — not a dual-chain
  shape. No recogniser was weakened and no new close was invented here.
- **x86 `lg` (dev corpus n=4):** decoded report is
  `carry-graph arch=x86 instructions=44 values=25 products=0 segments=14
  chains=4 clobbers=32`; the object has 0 `mulx`, 0 `adcx`, 0 `adox`, 4
  `imul`, 4 one-operand `mul`, and `sbb` sequences. `classify_mulx_dual_carry`
  refuses it by `widen-multiply` (legacy `imul`/`mul`/borrow-chain fold, no
  dual CF/OF chain); XCII.642 also recorded `Failure("NO_TAC")` for the n=4
  capture. The exact remaining blocker is an instruction-level closure for
  this legacy widening-multiply/borrow-chain fold; the dual-carry recogniser is
  not a match and was not relaxed.
- **n25519:** the arithmetic route is kernel-checked in
  `tools/n25519_reduce_check.ml` (`REDUCE_STEP_ARITH`,
  `REDUCE_STEP_ARITH_25519`, `REDUCE_SPLIT_ARITH`, `FIVE_ROUND_ARITH`,
  `FIVE_ROUND_ARITH_25519`, `TAIL_MUL_ARITH`, `BORROW_ADD_ARITH`,
  `TOP_RESTORE_ARITH`; XCII.646), and the word-level replay re-ran here:
  `python3 tools/n25519_reduce_replay.py` ->
  `OK: 200005 cases, fold(x*y+c) == (x*y+c) MOD n_25519` (capped 4G, rc=0).
  The exact remaining instruction-level lemmas are the three named in
  XCII.646, with the `Conclusion::NatMulAddMod` plug point in
  `build_x86_with_spec`: `SHLD_SHRD_DECODE`, `SUB_SBB_BORROW_CHAIN`,
  `MADD_LIMB_LOOP`. No sealed verdict is claimed for `madd_n25519`.

## 7. Checks (verbatim summaries)

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=59 measured_kernel_sessions=2700 measured_elapsed_s=104837.710 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md

$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)

$ python3 tools/lifecycle_perf_receipt.py --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md

$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap

$ python3 research/experiments/xcii708/report.py --check
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md

$ python3 tools/arith_boundary.py --check
arith_boundary: refusals=0
arith_boundary: check=ok

$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0

$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0

$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify=ok artifacts=2 store=research/sealed/artifacts

$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)

$ python3 tools/hand_choices.py --records research/axis-a/construction-records
TOTAL: 3 hand choice(s) across 7 record(s) (3 routine-specific hand-authored texts + 0 still hand-supplied historical items; 47 derived, 5 no longer needed; historical 35 premises + 17 terminal-stitch facts)

$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

$ python3 tools/proof_access.py status
locked=true content_read=false (roots mode 0000)

$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 8. Commits and limits

Commits on `staging` for this task before this receipt:

```text
d62af079 T11.116.22: add unified Montgomery calculus and operation/output separation
dee37e8d T11.116.22: rebuild and refreeze sealed engine after Montgomery calculus consolidation
1bbb907d T11.116.22: advance sealed performance gate candidate base after refreeze
004c0212 T11.116.22: mark Montgomery calculus task done and refresh derived reports
```

Limits: this is a typed construction/obligation layer and reuse refactor, not a
new kernel proof of the Montgomery family; proof texts and answers are
unchanged. The OCaml bridge solver duplication (60 shared prefixed definitions)
is measured but not unified here because answer inlining/hash and
construction-record coupling require a separate verified migration. No
coverage, reserve, admission, HOL/kernel speed or independent-synthesis claim
is made.
