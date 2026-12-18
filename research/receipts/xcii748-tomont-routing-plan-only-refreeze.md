# XCII.748 — T11.118.3 generic `tomont` spend routing, plan-only mode and single refreeze

T11.118.3 (P0). This receipt records the generic fix for the reserve3 emission
refusal (`not a bignum ... task` at `op_of`/`BIGNUM_OPS` in
`src/tools/emit.rs`), the new `--plan-only` emitter mode that exercises the
same route selection without writing an answer, the focused Rust/CLI tests,
the one-time refreeze after the source change, the identity-only 279-row
census, and the verification outputs.

**Result in one line:** the shared `BIGNUM_OPS` registry now admits `tomont`
generically (no modulus, limb count or task id in the routing change), the
existing parsed-conclusion `NatForwardMont` route selects `forward-mont` on
plan-only with rc=0 and no answer written, wrong/unknown operation tokens still
refuse, all tests pass, and the engine was refrozen once with release emitters
`3c644e6b...`/`ab32d706...`.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.118.3 (P0)
- Related: `research/receipts/xcii728-reserve3-cold-spend.md` (the refusal
  being repaired), `research/receipts/xcii727-sealed-clean-tomont-reclose.md`,
  `TODO.md` T11.118.3, decision 0010 (`16G` heavy cap)

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=bd6f5c4fc3bf3c69633c7dafb52f56fdb3363532 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

(Implementation commit `cefe6d15ebfd8cc402014d0a802b0600c2fc4ec3`; refreeze
commit `bd6f5c4fc3bf3c69633c7dafb52f56fdb3363532`.)

## 1. Routing fix and plan-only mode (`src/tools/emit.rs`)

Root cause: `emit_arm` derives the operation token from the task id through
`op_of`; `BIGNUM_OPS` lacked the token `tomont`, so the sealed jail command
(which passes `--task` and no `--op`) returned
`not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task`
before query parsing, disassembly, route planning or emission. The existing
constructor already selected its route from the parsed
`Conclusion::NatForwardMont` on both architectures; only the registry token was
missing.

Changes (`src/tools/emit.rs` sha256
`5a0bd739b33a6b92c624faacc96d4f54f00963079401b9215a570b4c77562b1f`, 2,043,250 B):

- Added `"tomont"` to the shared `BIGNUM_OPS` list. It is admitted for both
  `arm.` and `x86.` family ids and by the object-stem fallback
  `op_from_object`; no `p384`, `p521`, task id, modulus literal, limb count or
  register name appears in the registry/routing change.
- `op_of` refusal text now names `tomont` in its operation list.
- Added the `--plan-only` flag. It runs the same parse/build/route selection
  (including `ROUTE_SELECTION basis=conclusion class=...`), validates the
  accumulate calls and unknown-operation placeholder, prints
  `PLAN_ONLY arch=<arch> task=<task> op=<op> out=unwritten`, and returns 0
  without writing `--out` (or any other output). `--out` is optional under
  `--plan-only`; without it `--out is required` is unchanged.
- Routing remains by parsed conclusion class: `Conclusion::NatForwardMont`
  calls `emit_route_selection("forward-mont")` and the existing
  `post_text_forward_mont`/`BRIDGE_FWD_MONT_REF_TAC` close on both arches.

Plan-only on the public reserve3 query with the frozen release emitter:

```text
$ tools/cap.sh --timeout 120 4G -- ./target/release/emit \
    --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT \
    --query research/sealed/reserve3/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
    --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
    --theorem BIGNUM_TOMONT_P384_CORRECT \
    --plan-only --out .bench/t1111183/plan_only_public.answer
cap.sh: preflight memory available_gb=14 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=6 last=201
PLAN_ONLY arch=arm task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT op=tomont out=unwritten
cap.sh: group=2695850 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.026
answer_not_written=yes
```

## 2. Focused tests

Added unit tests in `src/tools/emit.rs` (`arm_registry_coverage_tests`):

- `tomont_is_admitted_generically_on_both_architectures` — synthetic
  `arm.bignum_tomont_devfam...` / `x86.bignum_tomont_devfam...` ids and
  `bignum_tomont_devfam.o` object stem resolve to `tomont`.
- `wrong_and_unknown_tomont_tokens_still_refuse` — `tomonts`, `tomontx`,
  `tomnot` and `notanoperation` are refused at `op_of`.
- `plan_only_is_a_flag_and_makes_out_optional` — CLI parse accepts
  `--plan-only` without `--out` and leaves `out` empty; normal mode still
  refuses missing `--out`.
- Existing `every_census_token_is_admitted` and
  `the_coverage_report_reconciles_with_the_csv` remain green after refreshing
  `research/axis-a/arm-registry-coverage.json` (recognised 295→300/463;
  census 18/18).

Added `tests/t111_118_3_tomont_routing.rs` (sha256
`6ff9caabe6c4942634ac6b60cb52253f7eeb2d90b3f6d3276c5d90c1e642d5a5`) with
four CLI tests using committed generic fixtures under
`tests/fixtures/tomont/` (`bignum_tomont_devfam.o` 808 B sha256
`04b3571a...`, `bignum_tomont_devfamx.o` 936 B sha256 `778f3bee...`, generic
`synthetic` queries with modulus `p_tomont_devfam`):

- `arm_plan_only_tomont_selects_forward_mont` and
  `x86_plan_only_tomont_selects_forward_mont` (rc=0,
  `ROUTE_SELECTION basis=conclusion class=forward-mont`,
  `ROUTE_REASON reason=forward-mont`, `PLAN_ONLY ... op=tomont`, no answer
  written, and the same route without `--out`).
- `unknown_and_prefix_tomont_like_operations_still_refuse` (non-zero,
  registry refusal `not a bignum`, no output).
- `wrong_explicit_operation_refuses` (`--op tomnot` cannot derive a family
  from the object, non-zero, no output).

Focused run rc=0:

```text
$ tools/cap_cargo.sh --timeout 1800 4G -- cargo test --offline --test t111_118_3_tomont_routing -- --nocapture
running 4 tests
test arm_plan_only_tomont_selects_forward_mont ... ok
test unknown_and_prefix_tomont_like_operations_still_refuse ... ok
test wrong_explicit_operation_refuses ... ok
test x86_plan_only_tomont_selects_forward_mont ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2610661 rc=0 sampled_group_peak_rss_kb=2920496 max_process_vmhwm_kb=2897336 elapsed_s=61.681
```

## 3. Refreeze / identity protocol (`src/**` changed)

Resource record before the capped work (available memory 14 GiB, so the 3×
preflight permits a 4 GiB cap; no cap fired):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         110          10           0           4          14
Swap:            125         125           0
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  100G  93% /mnt/1tb_kingston
```

- Release build: `tools/cap_cargo.sh --timeout 1800 4G -- cargo build --release --offline`,
  rc=0 (`Finished release profile in 1m 24s`, peak RSS 2,751,108 kB,
  log `.bench/t1111183/release_build.log`).
  - `target/release/emit` sha256
    `3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9`
    (6,174,872 B).
  - `target/release/emit_x86` sha256
    `ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1`
    (6,321,592 B).
  - `Cargo.lock` unchanged
    `1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1`;
    `src/tools/emit.rs` sha256
    `5a0bd739b33a6b92c624faacc96d4f54f00963079401b9215a570b4c77562b1f`.
- Deterministic double freeze (`tools/freeze_sealed_engine.py` under 4G cap,
  rc=0): `.bench/t1111183/frozen_run1.json` and `frozen_run2.json`
  byte-identical (`cmp` rc=0), sha256
  `38d6a0087251e865fb71dedda4eba52dc6b776f82f4dbafc88d4c75b452ca4e6`;
  `research/sealed/frozen.json` identical.
- `tools/frozen_artifact.py store`/`verify` (capped 4G, rc=0): new `.xz`
  artifacts
  `research/sealed/artifacts/sha256/3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9.xz`
  (stored 1,779,012 B, sha256
  `9ce285b857bfe030a69864d63decf19c5bdc538c5a1be1ec2e0377106af345cd`)
  and
  `research/sealed/artifacts/sha256/ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1.xz`
  (stored 1,807,512 B, sha256
  `28b6a6351e9b8d85dbfc7260e42ffd41158cce48f289056c57e0635c4017ca2a`);
  verify `verify=ok artifacts=2 store=research/sealed/artifacts`. Both are
  under 8,388,608 B.
- Debug emitters rebuilt: `target/debug/emit` sha256
  `f97eb8dba82a756fb2f80f004e6de11df75b9ea7c0fc31e80aa887ff547a5af1`,
  `target/debug/emit_x86` sha256
  `8e79057cf927136a71f81db91befd087bbbb016dee278274d9c49899d3c95ae5`
  (restored by `cargo build --offline` after the test runs, matching the
  census).
- Baseline `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`: both release and debug
  emitters produce sha256
  `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`,
  249,701 B (logs `.bench/t1111183/baseline_cmadd_{release,debug}.log`).
- 30-case non-regression: `total=30 diff=0` (log
  `.bench/t1111183/nonreg30.log`, capped 4G, rc=0).
- 279-row census refreshed (`tools/emission_census.py --tasks-file
  .bench/xcii700/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json
  --spent-manifest research/axis-a/disclosed-development-allowlist.json --out
  research/axis-a/current-emission.csv`, capped 4G, rc=0): before/after 279
  rows, task order identical, `emitted_sha256`, `audit_sha256`, `matches`,
  `emission_path`, `command` changed=0; matches before/after
  `{'yes': 233, 'no': 46}`; changed fields only `compiler_revision` (279, now
  `cefe6d15ebfd8cc402014d0a802b0600c2fc4ec3`), `emitter_sha256`,
  `emitter_bytes_sha256`, `emitter_source_sha256` (279; debug emitters,
  source identity
  `1c6d9b90b998b8dc00cdf55dcddae6d9177a9ed53fef6bb1e5c9f6ae868868fd`).
  `current-emission.csv` sha256
  `531670b39522a9e84bfc328c856c08985765405eca08e8fcade69b4a38d4f4a6`.
  cmadd emitted/audit `316f7887...`, madd emitted
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`.
- Construction-record identity refresh: `.bench/xcii700/refresh_construction_record_hashes.py`
  updated 5 existing accepted records' `src/tools/emit.rs` evidence digest to
  `5a0bd739...2b1f` and regenerated `hand-choices.csv`; the accepted ledger
  remains 7 records.
- `research/sealed/perf-gate-candidate-incremental-dsfb.json` `base_ref`
  advanced from `dee37e8d...` to the refreeze commit `bd6f5c4f...`.
- No second refreeze was performed after this fix.

## 4. Checks and tests

All Python tests use the capped wrapper; Rust builds/tests/clippy use
`tools/cap_cargo.sh --timeout 1800 4G -- cargo ...` (4G cap because available
memory was 14 GiB; the 3× preflight allowed 4 GiB and no cap fired).

- `tools/cap_cargo.sh --timeout 1800 4G -- cargo test --offline --no-fail-fast`:
  rc=0, all unit/integration/doc suites pass (`209` `test result: ok` blocks;
  doc-tests 8 passed, 1 ignored; log
  `.bench/t1111183/rust_test_final2.log`). The focused CLI test is above.
- `tools/cap_cargo.sh --timeout 1800 4G -- cargo clippy --all-targets --offline -- -D warnings`:
  rc=0 (log `.bench/t1111183/clippy.log`).
- `tools/cap.sh --timeout 1800 4G -- python3 -m unittest discover -s tests -p 'test_*.py'`:
  `Ran 434 tests in 72.595s`, `OK (skipped=1)`, rc=0 (log
  `.bench/t1111183/python_tests_final2.log`).
- `python3 tools/evidence_dimensions.py --check-dimensions
  research/axis-a/evidence-dimensions.csv`: `rows 279`,
  `dimensions_checked 2511`, `policy_differences_recorded 0`,
  `allowed_transitions 0`, `policy_regressions 0`;
  `evidence-dimensions.csv` sha256
  `35b6ae43c9aee5c1c869acdb6b26d795843551f6c33307a8d11e2ae158567ed6`.
- `python3 tools/current_evidence.py --check`: `BASE_ROWS 279`,
  `ACCEPTED_TASKS 279`, `RESOLVED_IDENTITIES 279`, `MISSING 0`,
  `REJECTIONS 0`.
- `sh tools/provenance_profiles.sh --check`: `OK: inference_profiles is fresh
  (29 measured, 249 unmeasured, 278 accepted)`.
- `python3 tools/arith_boundary.py --check`: `refusals=0`, `check=ok`
  (`emit_lines=45006 emit_bytes=2043250`).
- `python3 research/experiments/xcii708/report.py --check`: `report: OK`.
- `python3 tools/research_dashboard.py` / `--check`: accepted=279/898,
  unsupported=619, metrics match.
- `python3 tools/marginal_cost.py` / `--check`: `check=ok` after the final
  refresh (`accepted=279/898 windows=9 measured_receipts=60
  measured_kernel_sessions=2737 measured_elapsed_s=105424.339
  construction_linked_rows=5 unmeasured_rows=274 construction_records=7`).
- `python3 tools/coverage_frontier.py --check`: `OK (total=898 accepted=279
  unsupported=619 classified=619 capabilities=9)`.
- `python3 tools/lifecycle_perf_receipt.py --check`: `check=ok runs=3
  stages=10`.
- `python3 tools/performance_ambitions_report.py --check`: `check=ok metrics=6`.
- `python3 tools/receipt_lint.py`: `receipt_lint: 0 offender(s), 12 corrected
  receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`, rc=0.
- Proof-exposure log remains 0 lines (`research/axis-a/proof-consultations.jsonl`);
  no file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
  `.bench/toplevel-thms/*.ml` was opened, listed or hashed by this task.
- Blob check: all changed/new blobs are under 8,388,608 B (largest new blob is
  the 1,807,512 B stored artifact; this receipt is under 16 KiB).

## 5. Scope and honesty

This task fixes the CLI/emitter registry disagreement for the generic `tomont`
family and adds a non-writing plan-only route check. It does not spend a
reserve target, does not re-run the reserve3 attempt, does not create a
coverage/admission claim, and does not change `research/axis-a/sealed-reserve.json`
or `research/axis-a/sealed-reserve-spent.json`. No refreeze after this one is
made until the redo result is in; T11.118.4+ were not started.
