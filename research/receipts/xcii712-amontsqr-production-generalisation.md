# XCII.712 — typed almost-Montgomery square (`NatAMontSqr`) production generalisation (T11.113.4)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Base commit:** `b1d21bc6c0452f080d7584066c2eafa5b0a02a87` (short `b1d21bc6`)
- **State at write time (`tools/receipt_state.sh`):**

```text
base=b1d21bc6c0452f080d7584066c2eafa5b0a02a87 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** implement generic typed `Conclusion::NatAMontSqr` and parser
  support for the fixed-width almost-Montgomery square congruence, wire it
  through `montgomery_kind`, plan selection and the ARM/x86 word-carry closes,
  re-classify the 80 unsupported production Montgomery rows before/after,
  attempt one development-only sealed kernel capture, and refresh the sealed
  engine/evidence outputs required by the source change.
- **Outcome:** from the 14-row `unrecognised-postcondition-equality-shape`
  cluster, **4** ARM/x86 `_alt` word-carry rows now emit, **8** ARM non-`_alt`
  rows refuse with `montgomery-karatsuba-almost-unregistered` and **2** x86
  non-`_alt` rows with `montgomery-x86-almost-unregistered`; the other **66**
  rows are unchanged in refusal (0 emitted before, 4 emitted after). One
  development sealed kernel check (`arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`)
  returned `===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3`;
  no coverage, ledger cell, admission, held-out or official-evaluator claim is
  made.

No human proof file was opened or read; the locked proof tree stayed mode
`0000` and the exposure log stayed at 0 lines. Scratch lives under git-ignored
`.bench/xcii712/**`; the XCII.694 classifier and its outputs were preserved
byte-for-byte.

## 0. Resources, caps and limits

Final `free -g`, `df -h .` and proof-access status:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          38          57           0          28          87
Swap:            125          38          86
/dev/nvme0n1p1  1.3T  1.2T  112G  92% /mnt/1tb_kingston
```

Sealed-capture preflight before the one kernel run:

```text
mem_guard: available_gb=88 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=29 chosen_gb=8 verdict=allow reason=ok
cap.sh: preflight memory available_gb=88 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
```

Every cargo command ran through `tools/cap_cargo.sh` (6G), the kernel capture
through `tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh ...` (inner
`--cap 8G --timeout 900`), and every Python/heavy command through
`tools/cap.sh` with ledger `/mnt/1tb_kingston/Tekmerion/.bench/xcii712/sessions.jsonl`.
No cap fired and no timeout fired. One concurrent-tool clippy invocation
refused before launching with the heavy-session lock (`rc=75`, not appended to
the ledger); it was re-run alone and succeeded.

Proof tree locked and exposure log empty:

```text
$ python3 tools/proof_access.py status
"locked": true, "mode": "0000" for `.bench/s2n-bignum/arm/proofs`, `.bench/s2n-bignum/x86/proofs`, `.bench/ml_files`
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Harness ledger at write time:

```text
$ python3 tools/session_budget.py --ledger .bench/xcii712/sessions.jsonl
kernel_sessions=51 elapsed_s=784.292 max_session_s=241.073 nonzero_rc=12
```

The 12 nonzero ledger entries are corrected development runs, none a cap
firing: two compile `rc=101` sessions (a Rust type error and a parallel-edit
race), six `rc=1` direct-emitter invocations from a local shell path typo
(`bignum_bignum_*`), two `rc=1` direct invocations of the expected-refusal
non-`_alt` rows, the first full Rust suite `rc=101` before the construction
record hashes/census were refreshed (only `evidence_lifecycle` failed), and the
first full Python suite `rc=1` before the arithmetic-boundary baseline and
XCII.708 report were refreshed. All corrected runs are quoted below.

## 1. Typed `NatAMontSqr` and parser

`src/tools/emit.rs`:

- Adds `Conclusion::NatAMontSqr { operand: String, modulus: String }` with
  `modulus()` and kind `nat_amont_sqr`; the parsed conclusion is guard-free
  like the other Montgomery forms.
- `parse_nat_at`'s `== <inner>) (mod <p>)` congruence branch maps a classified
  `NatMontSqr` inner (`inverse_mod p R * x EXP 2`) to `NatAMontSqr`; the
  existing `NatMontMul` branch continues to map to `NatAMontMul`.
- `classify_nat_inner`'s `inverse_mod` branch now scans for the first
  top-level `*` (so a parenthesised factor such as `(2 EXP 256)` is not split
  at an inner `*`), normalizes whitespace in the tail, and requires the
  `inverse_mod` modulus token to equal the declared `(mod <p>)` modulus.
  Malformed/ambiguous/non-square/mismatched forms return `None` and are
  refused by `parse_spec`.
- `montgomery_kind` maps `NatAMontSqr` to `(shape::ModMulOp::Sqr, true)`.
- `shape::classify_mont`/`classify_mont_x86` already admitted the word-carry
  `Sqr, almost=true` plans; the missing pieces were the ordered routes and
  closes, added as four ported closes:
  `MONT_AMONTSQR_{P256,P384}_ALT_CLOSE` and
  `MONT_X86_AMONTSQR_{P256,P384}_ALT_CLOSE`.  They are selected structurally by
  `(MontIdiom::WordCarry, limbs 4|6, ModMulOp::Sqr, almost=true)` and
  substitute the reduced object's execution theorem (`AMONTSQR -> MONTSQR`).
  No task id, routine name, modulus literal or fixed-register branch is used.
  The non-`_alt` ARM Karatsuba and x86 `mulx`/almost shapes still stop at their
  named structural refusals; the ARM route fallback now returns the named
  `montgomery-close-unregistered` instead of an `unreachable!` panic, and a
  refusal never builds a tactic.
- The variable-length `amontsqr` constructive shape remains the existing
  `ConstructiveShape::AlmostMontgomerySquare` parse (the `64 * val k`
  exponent form), so its two rows keep their prior close-refusal token.

Typed tests added in `src/tools/emit.rs`/`src/tools/shape.rs` cover the
accepted congruence shape (including a wrapped line), the existing product
congruence disambiguation, malformed/non-square/ambiguous/mismatched-modulus
refusals, `montgomery_kind` `(Sqr,true)`, the ARM/x86 almost-square route
closes and the shape plan `(Sqr,almost)`.

Focused Rust test run (6G cap):

```console
$ TEKMERION_CAP_LEDGER=... tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline --lib montgomery -- --nocapture
running 50 tests
... (50 passed; 0 failed; 0 ignored; 1063/1070 filtered out)
test result: ok. 50 passed; 0 failed; 0 ignored; 0 measured; 1070 filtered out; finished in 0.00s
cap.sh: group=1408943 rc=0 sampled_group_peak_rss_kb=3042052 max_process_vmhwm_kb=3044520 elapsed_s=56.191
```

Included tests: `the_almost_montgomery_square_congruence_is_recognised`,
`malformed_or_ambiguous_almost_montgomery_shapes_are_refused`,
`the_almost_montgomery_square_routes_emit`,
`the_x86_montgomery_routes_emit_ported_closes`,
`the_almost_montgomery_variant_is_recorded`,
`montgomery_is_selected_from_the_conclusion_alone`.

## 2. Before/after 80-row classification

New `research/experiments/xcii712/classify_montmul_rows.py` (same 80-row scope,
same public query/object resolution and proof-open guard as XCII.694; outputs
under `.bench/xcii712/classification/**` so XCII.694 outputs stay untouched).
XCII.694 outputs verified unchanged:

```text
3661294917579fe721a16181e4952ab89f1670cbb79be3536bf3753f900e0c12  research/experiments/xcii694/classification.json
d492194e23327eeac7bb763a27df5a5e389c031dcf45fad63b11697a8ebee634  research/experiments/xcii694/classification.csv
```

Run (6G cap) and deterministic rerun:

```console
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 900 6G -- python3 research/experiments/xcii712/classify_montmul_rows.py
wrote research/experiments/xcii712/classification.json sha256=5045958b0d15c8bb18c70235278c584c371883a72dbfc5f951811bbf477f7bdf
wrote research/experiments/xcii712/classification.csv sha256=eeb878975a25419586c6227e0096f54b6b1e59be3df964d980ad6c59c8628a9a
rows=80 emitted=4 guard_refused=8 outcome=C
refusal_classes:
  close_refusal: 5
  emitted: 4
  op_registry_refusal: 1
  policy_guard_held_out: 8
  statement_parse_refusal: 1
  structure_refusal: 61
refusal_tokens:
  almost-montgomery-square-no-constructor: 2
  emitted: 4
  guard-held-out:sm2: 8
  montgomery-core-theorem-cheated: 12
  montgomery-karatsuba-almost-unregistered: 16
  montgomery-karatsuba-no-vector-product: 16
  montgomery-word-no-nprime-multiply: 4
  montgomery-x86-almost-unregistered: 4
  montgomery-x86-no-nprime-multiply: 4
  montgomery-x86-select-count: 4
  no-nonoverlapping-shape: 1
  op-token-not-registered: 1
  variable-length-modifier-no-close: 3
  x86-return-offset-mismatch: 1
decoded_idioms:
  montgomery-karatsuba: 12
  montgomery-word-carry: 4
  none: 64
dev_shape_matches=0 same_shape_kernel_constructor_true=0
cap.sh: group=1417141 rc=0 sampled_group_peak_rss_kb=331876 max_process_vmhwm_kb=186472 elapsed_s=19.444

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 900 6G -- python3 research/experiments/xcii712/classify_montmul_rows.py --check
check=ok rows=80
cap.sh: group=1417935 rc=0 sampled_group_peak_rss_kb=330776 max_process_vmhwm_kb=186364 elapsed_s=19.443
```

Before/after per-row regression (XCII.694 vs XCII.712):

```text
rows 80 80 changed 14
changed_tokens Counter({('unrecognised-postcondition-equality-shape', 'montgomery-karatsuba-almost-unregistered'): 8, ('unrecognised-postcondition-equality-shape', 'emitted'): 4, ('unrecognised-postcondition-equality-shape', 'montgomery-x86-almost-unregistered'): 2})
accepted_rows 22 missing_old 0 mismatch 0
```

Exact changes by task:

| task | before | after |
|---|---|---|
| `arm.bignum_montsqr_p256.{_CORE,_UNOPT_CORE,_UNOPT,}` (4) | `unrecognised-postcondition-equality-shape` | `montgomery-karatsuba-almost-unregistered` |
| `arm.bignum_montsqr_p384.{_CORE,_UNOPT_CORE,_UNOPT,}` (4) | `unrecognised-postcondition-equality-shape` | `montgomery-karatsuba-almost-unregistered` |
| `x86.bignum_montsqr_{p256,p384}` (2) | `unrecognised-postcondition-equality-shape` | `montgomery-x86-almost-unregistered` |
| `arm.bignum_montsqr_{p256_alt,p384_alt}` (2) | `unrecognised-postcondition-equality-shape` | `emitted` |
| `x86.bignum_montsqr_{p256_alt,p384_alt}` (2) | `unrecognised-postcondition-equality-shape` | `emitted` |

The other 66 rows keep their exact prior refusal token and non-emitted status.
The 22 accepted production Montgomery answers re-emitted by the new release
engine are byte-identical to the XCII.694 scratch answers (`mismatch 0`).

New experiment tests (`10` tests):

```console
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 900 6G -- python3 research/experiments/xcii712/test_classifier.py -v
test_accepted_production_answers_are_byte_identical_to_xcii694 ... ok
test_emitted_rows_are_typed_almost_montgomery_squares ... ok
test_every_refused_row_still_has_named_relation_and_exact_refusal ... ok
test_expected_refusal_token_distribution ... ok
test_full_regeneration_is_deterministic_and_byte_identical ... ok
test_kernel_capture_evidence_is_bound_and_checked ... ok
test_only_the_14_typed_almost_squares_changed_and_66_are_unchanged ... ok
test_proof_open_guard_fails_closed ... ok
test_representative_verbatim_outputs ... ok
test_scope_is_all_80_unsupported_mont_rows ... ok
----------------------------------------------------------------------
Ran 10 tests in 19.541s
OK
cap.sh: group=1459645 rc=0 sampled_group_peak_rss_kb=451924 max_process_vmhwm_kb=306876 elapsed_s=19.645
```

## 3. Sealed development kernel capture (one kernel only)

Target: `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`
(public object and public query; not held-out, not in a reserve manifest).
`research/experiments/xcii712/harness-manifest.json` binds the public query
digest and public object digest; no human proof path or content is included.
Command (ledger on; preflight `verdict=allow`):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii712/sessions.jsonl \
  tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT --arch arm \
  --statement /mnt/1tb_kingston/Tekmerion/research/experiments/xcii712/queries/arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.txt \
  --library-dir .bench/xcii34/gen \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_montsqr_p256_alt.o \
  --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii712/answers/arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.ans \
  --exec-ctor ARM_MK_EXEC_RULE \
  --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/experiments/xcii712/harness-manifest.json \
  --cap 8G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii712/sealed_arm_p256
```

Manifest/verdict evidence (workdir `.bench/xcii712/sealed_arm_p256/`;
transcript sha256 `770ac9cefa3e75ce25dc0aa2b030c8141d26ec8bb193b7a92d56091e3fe3abe6`,
answer sha256 `297b8d16062be1d9971a0bce10f7b892e930f4ed8e76cb5bd62fe80e6412c4fe`,
3,896 bytes):

```text
===VERDICT=== status=checked theorem=BIGNUM_AMONTSQR_P256_ALT_CORRECT conclusion_sha256=e26e0bbfadf31a0e183c3b5f01de85c57ddec1449ad6313f5383e49e564546c9 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e6733ba2e1e3e5026b3f8fc912f979d78da2842deecde335ff0e9a010e24103a
===RESIDUAL===
===CLOSED===
```

Manifest binding lines:

```text
expected_statement_source=sealed-manifest (conclusion derived in capture)
expected_statement_sha256=e26e0bbfadf31a0e183c3b5f01de85c57ddec1449ad6313f5383e49e564546c9
expected_object_sha256=e6733ba2e1e3e5026b3f8fc912f979d78da2842deecde335ff0e9a010e24103a
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_montsqr_p256_alt.ml reachable=no read=no
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii712/sealed_arm_p256/answer.fed sha256=297b8d16062be1d9971a0bce10f7b892e930f4ed8e76cb5bd62fe80e6412c4fe
```

Ledger entries for the inner kernel and outer wrapper both `rc=0`
(`34.692 s` / `35.534 s`, peak RSS ~218 MB; no cap/timeout).
`research/experiments/xcii712/kernel-capture.json` records these derived values
and is tested for binding consistency. This is a **development-only** kernel
check, not admission, coverage, held-out or official-evaluator evidence.

## 4. Refreeze, identity and derived outputs

Release build (no source change after it; hashes identical before/after
`cargo build --release --offline`):

```text
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
a95dc3b7a614a8b418d0fdab52e191967762335e0ab3421cb1fc34d46bbaed1e  target/release/emit
a7a5a772ccae9a99064253ca9368629a1e5c6e27caf3a0692892124a9817ce41  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6156360 target/release/emit
6303128 target/release/emit_x86
2392 Cargo.lock
```

Deterministic double freeze and artifact store/verify:

```text
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii712/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii712/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii712/frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii712/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp .bench/xcii712/frozen_run1.json .bench/xcii712/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ sha256sum .bench/xcii712/frozen_run1.json .bench/xcii712/frozen_run2.json
d8862c86c12a1282801b12067e4714375557eae65f687eb36b24cf0eb24b5f10  .bench/xcii712/frozen_run1.json
d8862c86c12a1282801b12067e4714375557eae65f687eb36b24cf0eb24b5f10  .bench/xcii712/frozen_run2.json
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=a95dc3b7a614a8b418d0fdab52e191967762335e0ab3421cb1fc34d46bbaed1e uncompressed=6156360 stored=1773208 path=research/sealed/artifacts/sha256/a95dc3b7a614a8b418d0fdab52e191967762335e0ab3421cb1fc34d46bbaed1e.xz
store: emit_x86 digest=a7a5a772ccae9a99064253ca9368629a1e5c6e27caf3a0692892124a9817ce41 uncompressed=6303128 stored=1801620 path=research/sealed/artifacts/sha256/a7a5a772ccae9a99064253ca9368629a1e5c6e27caf3a0692892124a9817ce41.xz
store=ok stored=2 total_store_bytes=63049064 budget_bytes=20971520
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=a95dc3b7a614a8b418d0fdab52e191967762335e0ab3421cb1fc34d46bbaed1e bytes=6156360 stored=1773208 path=research/sealed/artifacts/sha256/a95dc3b7a614a8b418d0fdab52e191967762335e0ab3421cb1fc34d46bbaed1e.xz
verify: emit_x86 ok digest=a7a5a772ccae9a99064253ca9368629a1e5c6e27caf3a0692892124a9817ce41 bytes=6303128 stored=1801620 path=research/sealed/artifacts/sha256/a7a5a772ccae9a99064253ca9368629a1e5c6e27caf3a0692892124a9817ce41.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Baseline cmadd unchanged and 30/30 non-regression unchanged:

```text
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --query .bench/xcii522/cmadd.statement.txt --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o --mode answer --out .bench/xcii712/baseline_original.answer
wrote .bench/xcii712/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
$ sha256sum .bench/xcii712/baseline_original.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii712/baseline_original.answer
$ ... tools/cap.sh --timeout 900 6G -- python3 .bench/xcii690/nonreg.py
... (30 lines all MATCH)
total=30 diff=0
cap.sh: group=1438475 rc=0 sampled_group_peak_rss_kb=199956 max_process_vmhwm_kb=180952 elapsed_s=5.714
```

Debug emitters and identity-only 279-row census refresh (all emitted/audit
digests, matches and commands unchanged; only `compiler_revision`,
`emitter_sha256`, `emitter_bytes_sha256`, `emitter_source_sha256` changed):

```text
$ ... tools/cap_cargo.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized] target(s) in 11.49s
$ sha256sum target/debug/emit target/debug/emit_x86
9583519410d75261be646801bbd485f2786dc9d5cb566a7e67d1b9a3dff9b498  target/debug/emit
c39136a3463888305e4445c66b52a9b5ed9df756ed2bf8a9bf7c947ae628e71a  target/debug/emit_x86
$ ... tools/cap.sh --timeout 3600 6G -- python3 tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision b1d21bc6c0452f080d7584066c2eafa5b0a02a87
emitter_source_sha256 f0e6b285dd018803b055198d03223cfb49c824112ba7a6fba6c1352094d9f957
...
before_rows 279 after_rows 279
task_order_identical True
emission_path changed=0
emitted_sha256 changed=0
audit_sha256 changed=0
matches changed=0
command changed=0
compiler_revision changed=279
emitter_sha256 changed=279
emitter_bytes_sha256 changed=279
emitter_source_sha256 changed=279
before_matches {'yes': 233, 'no': 46}
after_matches {'yes': 233, 'no': 46}
```

Source-boundary and construction-record maintenance:

- `tools/arith_boundary.py --write-baseline --commit b1d21bc6...` updated
  `tools/arith_boundary_baseline.json` to the freshly measured 82 opaque
  proof-string blocks / 385,893 B (four new almost-square closes, no new
  `macro_rules!`/foreign includes); decision 0006 carries an amendment table.
  `python3 tools/arith_boundary.py --check` prints `refusals=0 check=ok`.
- `python3 .bench/xcii700/refresh_construction_record_hashes.py` updated 5
  construction records for the new `src/tools/emit.rs` sha256
  (`2d813d99...`) and regenerated `hand-choices.csv`.
- `python3 research/experiments/xcii708/report.py` refreshed the XCII.708
  report for the new emit/baseline metrics; `--check` prints `report: OK`.

Derived checks:

```text
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 f0e6b285dd018803b055198d03223cfb49c824112ba7a6fba6c1352094d9f957
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ ... tools/cap.sh --timeout 600 6G -- sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (23910 bytes), research/dashboard.json (41876 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

Post-commit derived marginal-cost refresh (run after task commit `3827a048`,
which is the commit that introduces this receipt and the 51-session footer):

```text
$ python3 tools/marginal_cost.py
marginal_cost: accepted=279/898 windows=9 measured_receipts=41 measured_kernel_sessions=2407 measured_elapsed_s=100901.169 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=469391
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=42667
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=41 measured_kernel_sessions=2407 measured_elapsed_s=100901.169 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

## 5. Validation

Full Rust suite (6G cap, single build job/test thread; `fulltest.log`):

```text
$ ... tools/cap_cargo.sh --timeout 1800 6G -- cargo test --offline --no-fail-fast
rc=0
205 "test result: ok" suites; passed=2597 failed=0 ignored=9
cap.sh: group=1440697 rc=0 sampled_group_peak_rss_kb=434884 max_process_vmhwm_kb=407784 elapsed_s=54.476
```

Clippy (`-D warnings`, 6G cap):

```text
$ ... tools/cap_cargo.sh --timeout 1800 6G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized] target(s) in 13.33s
cap.sh: group=1439062 rc=0 sampled_group_peak_rss_kb=1321208 max_process_vmhwm_kb=1229336 elapsed_s=13.384
```

Full Python unittest suite (6G cap):

```text
$ ... tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 199 tests in 21.751s
OK (skipped=1)
cap.sh: group=1460407 rc=0 sampled_group_peak_rss_kb=236624 max_process_vmhwm_kb=234816 elapsed_s=21.809
```

## 6. Changed files

| path | change |
|---|---|
| `src/tools/emit.rs` | new `NatAMontSqr` conclusion/parser, modulus-checked inverse-mix parser, four almost-square closes/routes, named fallback refusal; 2,017,370 B, `sha256 2d813d99f4afaf3583318a5cb406e34a75e89f84302ea6e6af62054c540b6684` |
| `src/tools/shape.rs` | test for `(Sqr, almost)` classification; 370,733 B, `sha256 d6dc445a2c499dbacdd163b19d1a281eacce33051cd8f06b0b2553d18fbda4cf` |
| `research/experiments/xcii712/*` | new classifier, classification.json/csv, tests, README, public query/manifest, kernel-capture evidence |
| `research/sealed/frozen.json` | refreshed release engine digests, `sha256 d8862c86c12a1282801b12067e4714375557eae65f687eb36b24cf0eb24b5f10` |
| `research/sealed/artifacts/sha256/{a95dc3b7…,a7a5a772…}.xz` | new additive release artifacts (1,773,208 B / 1,801,620 B) |
| `research/axis-a/current-emission.csv` | identity-only 279-row census refresh, `sha256 6965d7cbbe399636a310618b152587b6b52978ae0e28bd7942b01439e77fd946` |
| `research/axis-a/construction-records/` | 5 record hashes + hand-choices regenerated for new emit.rs sha |
| `tools/arith_boundary_baseline.json` | amended baseline (82 blocks / 385,893 B), `sha256 041689cb7ebe6e3c0c7054eda94739a6c4ca299be9aa9ab5a2798449e36ed8a3` |
| `research/decisions/0006-compact-certificates-and-module-boundary.md` | amendment recording the amended baseline, `sha256 6b388b4caf5199b5ecb620962f1c531aa3b2beb086e14b5c1715756887992435` |
| `research/experiments/xcii708/report.{json,md}` | refreshed boundary metrics/report |
| `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md` | derived dashboard refresh |
| `TODO.md` | T11.113.4 marked done with receipt pointer, `sha256 b98ba44c65d7b12e380c081bd7fc2b157854301c853d22cabe5cb44112809785` |
| `research/receipts/xcii712-amontsqr-production-generalisation.md` | this receipt |

All changed/new files are below the 8,388,608-byte blob limit; the largest
tracked file touched is `src/tools/emit.rs` at 2,017,370 B and the largest new
evidence artifact is 1,801,620 B.

## 7. Honesty, limits and notes

- The four emitted answers are candidates only. One (ARM p256_alt) has a
  development sealed kernel check; the other three have no kernel check in
  this task. No official-evaluator run, sanctioned admission, coverage/ledger
  change or held-out claim was made. The 14 rows are public production shapes,
  not protected reserve targets; no reserve was spent.
- The ARM p384 and x86 p384 closes use the existing `mmlemma`/`mmlemma`
  conventions of their reduced close counterparts (ARM relies on the benchmark
  setup's `mmlemma`, x86 inlines the genuine local `mmlemma`), matching the
  accepted reduced closes; no new human proof text was read or copied.
- The variable-length `amontsqr` rows remain on the existing
  `almost_montgomery_square` constructive close refusal (unchanged); a future
  task can unify them if desired.
- Useful fix note: `tools/cargo_guard.sh` portability (commit `4564d0eb`)
  already removes the hard-coded `/mnt/...` path that previously caused the
  pre-existing `portability_scan` failure; no further portability change was
  needed here.
- No coverage claim, admission, synthesis claim, or official score is made.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=51 elapsed_s=784.292 max_session_s=241.073 nonzero_rc=12
<!-- END TEKMERION_HARNESS_SESSIONS -->
