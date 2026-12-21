# T11.134.14 stage B — branch-53 carry-chain elimination experiment, bridge validation and bounded blocker

- **Task:** T11.134.14 stage B — exact bounded row-combination elimination experiment on the committed branch dumps; generic bridge binary-atom elimination with kernel certificate replay if the criterion is met; synthetic add/sub carry-chain fixtures; private witness and development target checks.
- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting HEAD `56c75ace5b821150ff030c13f884ae086f9365a1`.
- **Language and dependencies:** Rust, OCaml, JSON and Markdown. No new crate dependency, no network, no new axiom, no new trusted verdict path. No `.py` file was created, edited, renamed or deleted. Answer text was never read; `.bench/t1111185/emission/answer.txt` was passed only as `--pinned-answer` to the native diagnosis program as in the documented command. Protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`) were not touched.
- **Measurements:** `research/receipts/t11_134_14-measurements/stage_b/`.

## 1. Offline T11.127.1 experiment (native, bounded, exact)

### Implementation

- `src/tools/branch_explain.rs` adds the stage-B elimination modes (`rows_homogeneous`, `residual_affine`, `modular_closure`), bounded caps (`max_rounds`, `max_basis_per_round`, `max_new_rows_per_round`, `max_total_rows`, `max_basis_emitted`, `max_linear_atoms`, `max_linear_rows`), exact `BigInt`/rational arithmetic, propagation/fixed-row options, criterion verdict (`residual binary bad bitval count <= 2` or closed) and explicit `root_state_reconstruction` provenance.
- `src/bin/branch_elim.rs` is a native read-only CLI using the existing native module; no Python/subprocess is spawned.
- Acceptance tests: `tests/t11_134_14_branch_elim.rs` (4 tests) plus existing `tests/t11_134_14_branch_explain.rs` (6 tests).
- Dump SHA-256 values (`stage_b/dump_sha256_final.txt`):

```text
f1948bcb5d24789f2f6949ec0d39172f5d18d1f69559f6be4ad801d68092e6a0  research/receipts/t11_126_11-measurements/run11_dump.txt
f1948bcb5d24789f2f6949ec0d39172f5d18d1f69559f6be4ad801d68092e6a0  tests/fixtures/t11_131_7i/run11_dump.txt
6a46ce3cc2f992810f928ee207ba66a9037332c65200c0991bb7db491b0c519b  research/receipts/t11_126_11-measurements/branch19_dump.txt
682d10a5cf2957cf55b7d06fe7b7d2f9a3865aad1e42474c221fcc202fe39b78  tests/fixtures/t11_131_7i/run7_dump.txt
```

Both committed `run11_dump.txt` copies are byte-identical. The primary and fixture elimination outputs compare equal after removing `source.file`.

### Branch-53 iterative result (`run11_dump.txt`, header `n_atoms=295 n_rows=305 n_bounds=590 bad=16 split=12 forced=120 tag=split_refuse`)

Command (human output also saved in `stage_b/run11_rows_raw_round_zero_dump.human.txt`):

```bash
./target/debug/branch_elim --mode rows --round-zero-dump-residual --max-rounds 8 research/receipts/t11_126_11-measurements/run11_dump.txt
```

Actual table:

| Round | Residual binary bad bitvals | Bad atoms | Constant bad | Rows added | Basis | Relevant rows × columns (rank, left nullity) | Status |
|---:|---:|---:|---|---:|---:|---|---|
| 0 | 12 | 16 | false | 9 | 9 | 21 × 12 (rank 12, nullity 9) | `added_rows` |
| 1 | 6 | 10 | true | 4 | 4 | 10 × 6 (rank 6, nullity 4) | `added_rows` |
| 2 | 0 | 1 | false | 0 | — | — | `no_binary_residual_atoms` |

Actual criterion/result fields:

```json
"criterion": {
  "binary_threshold": 2,
  "closed": false,
  "met": true,
  "minimum_residual_binary_bad_count": 0,
  "statement": "residual binary bitval count <= 2 or branch closes (divisible residual / contradiction)"
},
"result": {
  "closed": false,
  "contradiction": false,
  "criterion_binary_met": true,
  "fixed_point_round": null,
  "minimum_residual_binary_bad_count": 0,
  "mode": "rows_homogeneous",
  "rounds_run": 3,
  "rows_added_total": 13,
  "termination": "no_binary_residual_atoms"
}
```

- All 9 round-0 and 4 round-1 combined basis rows have exact recomputation identity, zero projection on the target binary columns, verified integer normalization, and no integer-inconsistent combinations (`integer_inconsistent_combinations: 0`); exact multipliers and normalized terms are in `stage_b/run11_rows_raw_round_zero_dump.json`.
- **Criterion decision:** met on branch 53 (`12 -> 6 -> 0` residual binary bad bitvals; `<= 2`, minimum 0) with 13 exact combined rows. The branch does **not** close: one non-binary bad atom remains (`atom 63`, `&(val (word_and (word 4294967295) sum_s157))`, bounds `0..1`), constant good.

### Other committed dumps and modes

Actual results from the regenerated JSON files (`stage_b/experiment_summary_final.json`):

| Dump / mode | Rounds (binary bitvals; bad atoms) | Criterion met | Closed | Result |
|---|---|---|---|---|
| `run11` rows (default, no round-zero flag) | round 0: 6/10 → round 1: 0/1 | true | false | `no_binary_residual_atoms`, 4 rows added |
| `run11` rows `--include-nonbitval-binary` | 12/16 → 6/10 → 0/1 → 0/1 | true | false | fixed point at round 3, 16 rows added |
| `run11` rows `--include-propagation` | 12/16 → 6/10 → 0/1 | true | false | `no_binary_residual_atoms`, propagation contradiction false, 13 rows added |
| `run11` affine (`--mode affine --max-rounds 8`) | 12/16 → 7/27 → 6/30 → 7/32 | false | false | fixed point repeated residual; minimum 6 |
| `run11` modular (`--mode modular`) | — | false | false | `not_in_row_span_mod_candidate_modulus` |
| `branch19_dump.txt` rows (raw) | 12/13 → 3/4 | false | false | fixed point no new rows; minimum 3, 8 rows added |
| `branch19_dump.txt` affine | 12/13 → 5/14 → 6/13 | false | false | fixed point repeated residual; minimum 5 |
| `branch19_dump.txt` modular | — | false | false | `not_in_row_span_mod_candidate_modulus` |
| `tests/fixtures/t11_131_7i/run7_dump.txt` rows (raw) | 8/9 → 6/11 → 0/2 | true | false | `no_binary_residual_atoms`, 11 rows added |
| `tests/fixtures/t11_131_7i/run7_dump.txt` affine | 8/9 → 3/8 → 4/11 → 3/12 | false | false | fixed point repeated residual; minimum 3 |
| `tests/fixtures/t11_131_7i/run7_dump.txt` modular | — | false | false | `not_in_row_span_mod_candidate_modulus` |
| `tests/fixtures/t11_131_7i/run11_dump.txt` rows (raw) | 12/16 → 6/10 → 0/1 | true | false | identical to primary `run11` ignoring source path |

The branch-53 result is not universal: `branch19` stays at 3 residual binary bitvals after its fixed point, and affine/modular modes do not meet the criterion on any tested dump.

### Root-side reconstruction limit

`root_state_reconstruction.possible = false`. The dump records atoms, exact rows, bounds, recorded forced values, split/bad lists, the recorded residual and header tag. It does **not** record the branch index or earlier outer-split decisions, the original target/goal expression before the first outer split, decoded instruction mnemonics, which forced values came from split pins versus propagation, or the row/propagation state at the root. No root state or pre-first-split behavior was fabricated; the experiment analyses the committed branch snapshots only.

## 2. Bridge changes (`tools/bridge_fwd_mont.ml`, `FWD_WORD_STANDALONE` + refusal path)

Because the branch-53 offline criterion is met, a generic bounded elimination step was wired into the existing over-limit refusal path (`fwd_split_limit = 4` is unchanged; no over-limit split fallback was added).

- Generic caps: `fwd_elim_max_columns = 24`, `fwd_elim_max_rows = 128`, `fwd_elim_max_added = 32`, `fwd_elim_max_total_rows = 4096`, `fwd_elim_max_rounds = 6`. Any cap or verification failure returns no rows (fail-closed; original `FWD_SPLIT_LIMIT` refusal remains).
- Generic derived kernel lemma `FWD_ELIM_MUL_CANCEL`: `!k x y:int. ~(k = &0) /\ k * x = k * y ==> x = y`, proved from `INT_EQ_MUL_LCANCEL`; no new axiom.
- Generic exact rational RREF/nullspace over the target binary columns, primitive integer LCM/gcd scaling, kernel replay (`fwd_elim_combine_theorems`), and normalization/cancellation replay (`fwd_elim_normalize_row` using `INT_SUB_0`, `INT_RING`, `INT_MUL_RZERO`, `FWD_ELIM_MUL_CANCEL`). No target, modulus, literal or atom name is inspected.
- `try_binary_elimination` is invoked only in the existing over-limit refusal branches, after the existing bounded probe attempt and before the original split-limit failure. Added rows are replayed theorems; recursion uses the augmented row system.
- **Residual-base fix found during validation:** unit elimination is not confluent in its pivot order. Recomputing from the raw target form after adding the 9 derived rows still produced 12 residual binary atoms in the live bridge (the bridge recomputation path differs from the offline residual-reduction path). The bridge now captures the first residual at an elimination step in `elim_base_residual` and uses that equivalent base form for subsequent reductions in that branch; every `fwd_unit_elim` step remains an exact integer combination of rows, so the residual stays equivalent to the target modulo the accumulated rows. Branches that never eliminate keep the original target-form reduction. The existing instrumenter patch anchor line (`let residual = fwd_unit_elim target_form row_forms free_atoms in`) is preserved by shadowing the captured base as `target_form` inside `solve_residual`, so the native and prototype instrumentation patterns remain compatible without editing any `.py` file.
- `FWD_WC_TEL_2` / `FWD_WC_TEL_3`: **deferred, not removed.** Exact blocker: `tests/test_bridge_fwd_cert.py` asserts these identifiers in the structural word-code token list and driver token list (~lines 341/413). Removing the lemmas requires editing that `.py` test, which this brief forbids. The selftest script's existing token checks for these two lemmas remain; pending port T11.131.8 owns the Python test. `python3 -m unittest tests.test_bridge_fwd_cert` was **not** run and is not claimed to pass.

### Selftest additions and actual result

- `tests/bridge_fwd_cert_selftest.sh`: additional extracted-block token checks for `fwd_eliminate_binary_rows`, the five caps, `FWD_ELIM_MUL_CANCEL`, `fwd_elim_normalize_row`; explicit rejection of any HOL `Error:` line (the previous OK-marker grep could hide a later HOL error).
- `tests/bridge_fwd_cert_selftest_driver.ml` section 8: synthetic add/sub carry-chain fixtures for lengths 2–9, with and without a final select flag, checking elimination status, target-column zeroing, theorem/form agreement, bounded hypotheses, fixed split limit 4, column/row/added/total-row cap refusals, and primitive normalization with doubled rows.
- Actual final run (`stage_b/selftest_final2.out`; `free_before_selftest_final2.txt` showed 31 GiB available):

```text
cap.sh: preflight memory available_gb=31 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=270 failures=0)
cap.sh: group=901869 rc=0 sampled_group_peak_rss_kb=273688 max_process_vmhwm_kb=305460 elapsed_s=66.430
```

Command: `tools/cap.sh --timeout 300 4G -- bash tests/bridge_fwd_cert_selftest.sh`.

## 3. Private witness `dev_real_p384`

- Native diagnosis UTF-8 fix: `find_sim_matches` in `src/tools/tomont_memory_diagnosis.rs` now scans byte slices safely (`starts_with` / byte slicing) instead of panicking on a non-char-boundary slice; regression test `find_sim_matches_is_utf8_byte_safe` was merged into the existing test module and passes.
- `free_before_dev_real_p384_final.txt` showed 31 GiB available. Command (native binary; fresh workdir/out under `.bench/t11_134_14/`):

```bash
tools/cap.sh --timeout 900 4G -- target/debug/tomont_memory_diagnosis \
  --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_134_14/dev_real_p384_final2 --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_134_14/dev_real_p384_final2.json
```

Actual output (`stage_b/dev_real_p384_final.out`):

```text
cap.sh: preflight memory available_gb=31 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_134_14/dev_real_p384_final2.json
tomont_memory_diagnosis: peak_marker=bridge:combined rss_kb=240828 gc_live_words=13552476 gc_heap_words=15539391 unique_nodes=42108 total_nodes=160707 sharing_ratio=3.816543
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=886114 rc=0 sampled_group_peak_rss_kb=326336 max_process_vmhwm_kb=281584 elapsed_s=175.444
```

Verdict line (verbatim from `stage_b/dev_real_p384_final_summary.json`):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Summary (`stage_b/dev_real_p384_final_summary.json`): markers 320; `bridge:entry` 4; `bridge:done` 4; phase answer 579,630 B sha256 `2abf038df930dedcea86d6fdfce1577f0514c74545350e226b57716ea396f842`; patched answer 584,295 B sha256 `c5061e0646c0a3ac5bd660474753659ef2f2364f097dc4d9a0795056d59747ef`; max marker `gc_live_bytes` 158,982,208 (`phase:answer_start`); max marker `gc_alloc_bytes` 121,271,575,968 (`phase:answer_end`); max marker `rss_kb` 240,828 (`bridge:combined`); max marker `cg_peak_bytes` 364,056,576; `rss_summary.max_bytes` 336,986,112; `rss_summary.max_peak_bytes` 364,056,576; compile cap elapsed 7.262 s; transcript sha256 `a0d0c1981d0e01796dea88b513199098e803093a55587eb6ea8e7979640a503a`. Source `.bench/t11_134_14/dev_real_p384_final2.json` is 2,113,452 bytes (ignored; not copied here).

## 4. Development `tomont_p384` target run (bridge changed)

Because the bridge changed, the documented development target run was performed natively with a fresh `.bench/t11_134_14/run13` workdir/out, cap 8G, policy reserve, reserve 8G, inner timeout 2800, outer timeout 2850, wrapper timeout 3000, one proof run at a time. `free_before_dev_tomont_p384_run13.txt` showed 31 GiB available (requirement for 8G cap under the 3x rule: at least 24 GiB).

Command (same documented options as `research/receipts/t11_126_11-19th-branch-verdict.md`, replacing `python3 tools/tomont_memory_diagnosis.py` with `target/debug/tomont_memory_diagnosis`, fresh workdir/out; pinned answer path passed only as a flag and never opened):

```bash
tools/cap.sh --timeout 3000 8G -- target/debug/tomont_memory_diagnosis \
  --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_134_14/run13 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 2800 --outer-timeout 2850 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_134_14/run13.json
```

Actual wrapper output (`stage_b/dev_tomont_p384_run13.out`):

```text
cap.sh: preflight memory available_gb=31 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: TIMEOUT after 3000s; process group 908306 signalled (TERM then KILL)
cap.sh: group=908306 rc=124 sampled_group_peak_rss_kb=1630204 max_process_vmhwm_kb=1609804 elapsed_s=3001.034
```

Inner capture-log timeout line (verbatim from `.bench/t11_134_14/run13/capture.log` tail):

```text
cap.sh: TIMEOUT after 2800s; process group 909504 signalled (TERM then KILL)
cap.sh: group=909504 rc=124 sampled_group_peak_rss_kb=1135324 max_process_vmhwm_kb=1135324 elapsed_s=2801.101 rlimit_as=disabled
```

Actual outcome (`stage_b/dev_tomont_p384_run13_summary.txt`; `.bench/t11_134_14/run13.json` was not produced and there is no verdict):

```text
capture_log_bytes=548454588
bridge_entry=59
bridge_done=58
answer_exception=0
tactic_exception=0
verdict_lines=0
last_solve_residual_bad=TEK_MEM label=bridge:solve_residual:bad_nonempty:1
last_force_atom_rows=TEK_MEM label=bridge:solve_residual:force_atom:entry:299
max_marker_rss=984760
max_marker_wall_s=2768.89
```

- The prior committed development blocker at branch 53 (`FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)` at 2526.742 s in `research/receipts/t11_126_11-19th-branch-verdict.md`) no longer appears: `ANSWER_EXCEPTION` and `FWD_SPLIT_LIMIT` counts are 0 and the bridge advanced to 59 branch entries / 58 completions. The run then hit the documented inner 2800 s timeout while still working inside branch 59; there is no target verdict and no `run13.json`. Huge capture log (548,454,588 bytes) stays ignored under `.bench/` and is not copied into evidence.

## 5. Tests and repository checks

Actual final test commands and outputs:

```bash
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_134_14_branch_elim --test t11_134_14_branch_explain
```

```text
Running tests/t11_134_14_branch_elim.rs
running 4 tests
test t11_134_14_caps_are_bounded_and_fail_closed ... ok
test t11_134_14_run11_raw_rows_iteration_reaches_zero_binary_atoms ... ok
test t11_134_14_run11_default_rows_and_affine_and_modular_results ... ok
test t11_134_14_generic_dumps_and_both_run11_copies ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.32s

Running tests/t11_134_14_branch_explain.rs
running 6 tests
test t11_134_14_no_python_subprocess_in_explainer_and_no_stray_python_files ... ok
test t11_134_14_malformed_and_missing_dump_refuse_with_structured_error ... ok
test t11_134_14_branch53_dump_classifies_residual_bitvals_and_carry_chain ... ok
test t11_134_14_exact_linear_algebra_proposes_and_verifies_cancellation ... ok
test t11_134_14_generic_for_different_dumps ... ok
test t11_134_14_explainer_human_json_deterministic_and_existing_explain_unchanged ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s

cap.sh: group=1168648 rc=0 sampled_group_peak_rss_kb=559092 max_process_vmhwm_kb=396344 elapsed_s=53.219
```

Native diagnosis library unit tests (including the new UTF-8 safety test):

```bash
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --lib tomont_memory_diagnosis::tests
```

```text
running 4 tests
test tools::tomont_memory_diagnosis::tests::find_sim_matches_is_utf8_byte_safe ... ok
test tools::tomont_memory_diagnosis::tests::parses_tek_lines ... ok
test tools::tomont_memory_diagnosis::tests::compile_policy_appends_to_existing ... ok
test tools::tomont_memory_diagnosis::tests::rss_stage_attribution_splits_at_boundary ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1330 filtered out; finished in 0.00s
cap.sh: group=880978 rc=0 sampled_group_peak_rss_kb=4758812 max_process_vmhwm_kb=4778120 elapsed_s=50.944
```

Native build (final; dev profile codegen units 16, offline, capped):

```bash
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo build -j1 --offline --bin tomont_memory_diagnosis
```

```text
Finished `dev` profile [unoptimized] target(s) in 20.99s
cap.sh: group=878203 rc=0 sampled_group_peak_rss_kb=2741684 max_process_vmhwm_kb=2874128 elapsed_s=21.436
```

An earlier uncapped-codegen-unit attempt (`cargo build` without the 16-unit profile) hit `rustc-LLVM ERROR: out of memory` under the 8G cap (`cargo_build_final.out`, peak RSS 6,746,272 kB); the capped codegen-units=16 build above succeeded within the same 8G cap and was used for all final runs.

Repository checks:

- `./target/debug/schema_conformance --root . --json` (`stage_b/schema_conformance_final.json`): exit 0, `"ok":true`, `"breaking_changes":0`, `"additive_changes":0`, `"errors":[]`, `"schema_count":49`, baseline `./tests/t11_134_8_support/schema_baseline.json`. No schema baseline update was needed.
- `./target/debug/port_inventory --check` (`stage_b/port_inventory_final.out`): exit 0, `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516147 markdown_bytes=50997`.
- `./target/debug/receipt_lint` (`stage_b/receipt_lint_final.out`): exit 0, `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`. The new untracked receipts/measurement files are not scanned by this tool until staged; no claim is made that this new file was linted.
- `git --no-optional-locks status --porcelain -- '*.py'`: empty output (no Python file paths).
- `wc -l research/axis-a/proof-consultations.jsonl` (`stage_b/proof_consultations_lines_final.txt`):

```text
0 research/axis-a/proof-consultations.jsonl
```

- Free memory before/after heavy runs (`stage_b/free_*.txt`): 30–31 GiB available before the capped selftest/witness/target runs; 25 GiB available after work (`stage_b/free_after_final.txt`). Disk free after work: 39 GiB (`df -BG`, above the 3 GiB minimum).
- Evidence blob sizes: largest files under `research/receipts/t11_134_14-measurements/stage_b/` are `run11_affine.json` (118,330 B), `run11_rows_raw_domain.json` (89,871 B), `run11_rows_raw_round_zero_dump.json` (70,576 B). Every measurement/receipt blob is far below 8,388,608 bytes. The ignored `.bench/t11_134_14/run13/capture.log` (548,454,588 B) and `.bench/t11_134_14/dev_real_p384_final2.json` (2,113,452 B) are referenced by path and never committed as evidence.

## 6. Files changed or added by this stage

Modified:
- `src/tools/branch_explain.rs` (stage-B elimination modes, exact iterative experiment, bounded caps, root-state provenance)
- `src/tools/tomont_memory_diagnosis.rs` (UTF-8-safe `find_sim_matches` + regression test merged into existing test module)
- `tools/bridge_fwd_mont.ml` (generic bounded binary-atom elimination, kernel certificate replay, residual-base capture in over-limit refusal path)
- `tests/bridge_fwd_cert_selftest_driver.ml` (section 8 carry-chain fixtures 2–9 with/without select, cap refusals, normalization)
- `tests/bridge_fwd_cert_selftest.sh` (new token checks, explicit HOL `Error:` rejection)

Added:
- `src/bin/branch_elim.rs`
- `tests/t11_134_14_branch_elim.rs`
- `research/receipts/t11_134_14-branch53-bridge-experiment.md` (this receipt)
- `research/receipts/t11_134_14-measurements/stage_b/` (final JSON/out/txt evidence listed above)

## 7. Remaining blockers and unverified items

- **Branch 53 does not close:** residual binary bitvals reach 0 (criterion met), but one non-binary bad atom remains (`&(val (word_and (word 4294967295) sum_s157))`, bounds `0..1`), so the offline process ends at `no_binary_residual_atoms` with `closed=false`.
- **Development `tomont_p384` has no verdict:** with the updated bridge, branch 53 no longer refuses with `FWD_SPLIT_LIMIT`; the target reached 59 branch entries / 58 completions and was killed by the documented inner 2800 s timeout inside branch 59, so no `run13.json`/verdict exists. Increasing the timeout or continuing from branch 59 is not claimed or performed here.
- **`FWD_WC_TEL_2` / `FWD_WC_TEL_3` remain:** removal requires editing `tests/test_bridge_fwd_cert.py`, forbidden by the brief; pending port T11.131.8 owns that `.py` test. The Python unit test was not run and is not claimed green.
- **New untracked receipt not scanned by `receipt_lint` until staged**; the actual tool output above is reported as-is.
- **No root/pre-first-split reconstruction is possible** from the committed dumps; any such claim would be fabricated.
- **Python prototype instrumentation was not run;** the bridge line anchor it patches was preserved, and no `.py` file was modified.
