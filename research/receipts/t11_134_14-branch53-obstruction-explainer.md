# T11.134.14 stage A — native branch-dump obstruction explainer for branch 53

- **Task:** T11.134.14 stage A — point `tekmerion explain` / obstruction diagnostics at the committed branch-53 dump, classify the 12 residual `bitval` atoms and carry chain, compute exact linear combinations cancelling carry columns, and check whether the explainer proposes a valid row combination that cancels the carries and select flag.
- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Scope limits:** diagnostic only, never on the verdict path. No OCaml file was edited; no HOL Light or proof build was run; `FWD_WC_TEL_2` / `FWD_WC_TEL_3` and `tools/bridge_fwd_mont.ml` were untouched. Stage B (bridge wiring and development `tomont_p384` run) remains.
- **Language and dependencies:** Rust, JSON and Markdown only. No new dependency. No `.py` file was created, edited, renamed or deleted. Protected paths were not opened or modified; `research/axis-a/proof-consultations.jsonl` has 0 lines (`research/receipts/t11_134_14-measurements/proof_consultations_lines.txt`).
- **Measurements:** `research/receipts/t11_134_14-measurements/`.

## Implementation

- New native module `src/tools/branch_explain.rs` (reuses the exact dump parser and rational/big-integer syntax from `src/tools/receipts_dfs.rs`; the parser now also retains the header key/value line, `bad` lines and bound-line count while existing `receipts_check53leaves` / `receipts_dfs53` outputs remain byte-identical for their regression fixtures). The explainer is bounded (`MAX_DUMP_BYTES = 16 MiB`, atom/row caps, bounded row/edge/member lists), deterministic, read-only, and never spawns a process.
- `tekmerion explain --branch-dump <path> [--format human|json|ndjson]` is wired in `src/bin/tekmerion.rs`, `cli_discovery.rs`, `cli_support.rs`, `cli_contract.rs` and `diagnostics.rs`. Existing `tekmerion explain <obstruction-id>` (`--dependencies`, `--search`) behavior is unchanged.
- Schema: additive optional `branch_obstruction` property in `schemas/tekmerion.obstruction-explanation.v1.json`; the document remains `tekmerion.obstruction-explanation/1` and includes a schema-valid `tekmerion.diagnostic/1` five-question diagnostic with code `TKM-O1002` (`mathematical_residual`). Baseline refreshed with `schema_conformance --write-baseline tests/t11_134_8_support/schema_baseline.json`; pre-write conformance reported the one optional property as an additive minor change and zero breaking changes.
- The explainer derives everything structurally from the parsed dump (atom expressions, bounds, rows, residual, bad and split lines); no atom-name special case table is used. Provenance labels distinguish read-directly counts/fields from derived classification and exact linear algebra.

## Branch-53 dump (run11) — actual result

`run11_dump.txt` SHA-256 `f1948bcb5d24789f2f6949ec0d39172f5d18d1f69559f6be4ad801d68092e6a0`, 44,739 bytes, header `n_atoms=295 n_rows=305 n_bounds=590 bad=16 split=12 forced=120 tag=split_refuse`.

- Residual binary `bitval` atoms (`12`): `carry_s156`, `carry_s125`, `carry_s106`, `carry_s94`, `carry_s63`, `carry_s46`, `carry_s45`, `carry_s42`, `carry_s34`, `carry_s30`, `carry_s33`, `carry_s32` (atom ids 66, 109, 136, 152, 196, 218, 220, 223, 234, 236, 237, 240), each classified `residual_binary_bitval_carry` with bounds `0..1`.
- Residual non-binary bad atoms (`4`): `&(val a_2)`, `&(val a_1)`, `&(val (word_ushr sum_s23 32))`, `&(val a_5)`.
- Carry graph (`base = 18446744073709551616 = 2^64`, derived as the most frequent magnitude > 1 on `bitval` terms in rows that also contain a unit `bitval` term) has directed carry-out -> carry-in links from those rows. Example links: atom 66 -> 68 on row 25; atom 218 -> 220 on row 92; atom 152 -> 154 and 155 on row 63; atom 234 -> 236 and 237 on row 99; atom 237 -> 240 on row 100. Each residual bitval carries its defining rows, counterpart atoms (`sum_s*`, `a_*`, mask/word-op expressions), out-links and in-links in the JSON.
- **Expected pattern check:** the residual binary atoms lie in **7 distinct carry components** with sizes `[9, 9, 6, 9, 9, 6, 9]`; `matches=false`. Branch 53 is therefore **not** one/two isolated 6-limb chains plus a select flag. The carry graph contains forks and spans several chain fragments (the residual components include 6- and 9-member components, not at most two 6-carry chains).
- **Select flags:** structurally detected one-hot pairs `x + y = 1` in rows 275 (`carry_s187` + `carry_s198`), 276 (`carry_s97` + `carry_s108`) and 277 (`carry_s37` + `carry_s48`). None of the 12 residual binary atoms belongs to a select-flag pair in this dump (`residual_select_flag_atoms = 0`).
- Decoded instruction mnemonics are not present in the dump and are reported as `unavailable` with that reason; the defining row structure and counterpart atom roles are reported instead.

## Exact carry-column linear algebra (run11)

- Matrix restricted to the residual carry columns: 21 relevant rows x 12 carry columns, exact rational rank `12`, left nullity `9`.
- Exact rational RREF of the transpose, scaled to primitive integer vectors, gives 9 homogeneous left-nullspace generators, all 9 emitted and exact-verified. Every combined row cancels all 12 carry columns and all 6 select-flag-pair columns (zero projection), and has exact recomputation `true`; 51 distinct atoms occur across the combined rows. Integer rounding normalisation (LCM denominators, coefficient gcd, constant divisibility) reports coefficient gcd `1`, constant divisible `true`, integer inconsistency `false` for each emitted basis row.
- **Residual cancellation proposal:** exact affine row combination over 35 relevant rows on 18 cancellation columns (12 residual carries plus the 6 select-flag-pair atoms), denominator `4294967296`, 10 nonzero row multipliers (full exact values in `run11_summary.json` and `run11_carry_linear_algebra.json`). Exact verification: scaled residual + combination identity `true`, all carry columns cancelled `true`, all select-flag columns cancelled `true`, remaining carry/select lists empty.
- **Does the proposal match the computed homogeneous basis?** `matches_computed_left_nullspace_basis = false` and `in_left_nullspace_of_carry_columns = false`: the proposal is an affine particular solution of `y^T M = -r_cols` (the residual carry/select projection is nonzero), while the 9-entry basis is the homogeneous kernel. The homogeneous basis itself also verifies as cancelling all carry and select-flag columns in combined rows.
- **Does the proposal close the branch?** No. The resulting residual has 38 terms; modulo the candidate modulus derived as the gcd of the recorded residual coefficients on non-bad atoms (the 384-bit p384 modulus `39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319`), it still has 27 bad atoms, 7 of them binary `bitval` atoms; the constant is divisible (`constant_bad=false`). The four original residual non-binary bad atoms remain among the 27.
- **Applying the 9 combined rows to the full row system** and running the same exact `unit_elim` as the offline model (free atoms derived from rows containing the non-`&(` input atom: `a_0..a_5`) gives 234 pivots, 80 rows remaining, 18 residual atoms; modulo the candidate modulus: 10 bad atoms, 6 binary `bitval` atoms (`carry_s182`, `carry_s192`, `carry_s179`, `carry_s190`, `carry_s178`, `carry_s198`). The 12 original residual binary atoms drop to 0 in the original residual set, but new bad binary bitvals remain, so the observed residual binary count is 6, not `<= 2`. Constant bad is `true`.
- Therefore the offline answer is: an exact row combination cancelling every residual carry column and every detected select-flag column exists and is verified; it is not the homogeneous basis combination; neither the residual affine cancellation nor the homogeneous-row unit-elimination application alone brings the residual to `<= 2` bad binary atoms on branch 53.

Actual JSON summary is stored in `research/receipts/t11_134_14-measurements/run11_summary.json`; the full basis, combined rows and exact multipliers are in `run11_carry_linear_algebra.json` and `run11_branch_obstruction_explanation.json`.

## Generic behavior on other committed dumps

- `branch19_dump.txt` (296 atoms, 264 rows, 592 bounds, bad 13, split 12, 12 residual binary bitval atoms, 1 non-binary `a_2`, 4 select-flag rows): 7 carry components with sizes `[6, 9, 9, 6, 9, 6, 9]`, expected pattern `matches=false`; 20 rows x 12 carry columns, rank 12, left nullity 8, basis dimension 8; proposal exact verified and cancels all carry and select-flag columns (`denominator=1`, 14 bad atoms mod modulus, 5 binary); basis application unit elimination leaves 3 original-residual binary atoms and 4 bad atoms total with constant bad `false`.
- `tests/fixtures/t11_131_7i/run7_dump.txt` (295 atoms, 301 rows, 590 bounds, bad 9, split 8, 8 residual binary bitval atoms, 1 non-binary `a_2`, 3 select-flag rows): 5 carry components with sizes `[9, 6, 9, 6, 9]`, expected pattern `matches=false`; 15 rows x 8 carry columns, rank 8, left nullity 7, basis dimension 7; proposal exact verified (`denominator=1`, 8 bad atoms, 3 binary); basis application leaves 6 binary bitvals, constant bad `true`.

## Tests and validation

Environment before work (`free_before.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          89          24           0          13          35
Swap:            125         125           0
```

Capped build command and result:

```bash
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion --bin schema_conformance --bin port_inventory --bin receipt_lint
```

```text
Finished `dev` profile [unoptimized + debuginfo] target(s) in 17.47s
cap.sh: group=127184 rc=0 sampled_group_peak_rss_kb=4458972 max_process_vmhwm_kb=4580028 elapsed_s=17.736
```

Required capped test command (new suite plus the required existing suites; full output `cargo_test_required_final.log`):

```bash
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_134_14_branch_explain --test t11_133_7_obstruction_intelligence --test t11_133_1_cli_discovery --test t11_133_4_ai_contract --test t11_134_8_hardening_schema_lifecycle --test t11_130_observability
```

```text
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.57s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.15s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.90s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.85s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.20s
cap.sh: group=164730 rc=0 sampled_group_peak_rss_kb=629824 max_process_vmhwm_kb=443732 elapsed_s=75.293
```

Parser regression suite (existing outputs unchanged; `cargo_test_parser_regression_final.log`):

```bash
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_131_7i_specs_receipts_discovery_tools
```

```text
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 25.82s
cap.sh: group=152672 rc=0 sampled_group_peak_rss_kb=55924 max_process_vmhwm_kb=34968 elapsed_s=26.058
```

Deterministic repeat check (`deterministic_check.txt`): two `explain --branch-dump ... --format json` runs compare byte-identical (`cmp` exit 0); file content is `deterministic-repeat-identical`.

New suite coverage (`tests/t11_134_14_branch_explain.rs`, 6 tests): branch-53 12 residual bitvals and structural carry links/expectation/select flags; exact basis, proposal, integer rounding, residual identity and basis-application counts; JSON schema plus five-question diagnostic, human output, determinism, unchanged research-failures `explain`, help/capabilities discovery; missing/malformed/mismatched dump and conflicting-option structured refusals; branch-19 and run-7 generic behavior; no Python/Command spawn in the explainer source.

Schema conformance after baseline update (`schema_conformance_final.txt`, full JSON in `schema_conformance_final.json`):

```bash
./target/debug/schema_conformance --root .
```

```text
schema_conformance: ok (49 schema(s), breaking=0, additive=0)
```

Port inventory check (`port_inventory_check_final.txt`):

```text
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516147 markdown_bytes=50997
```

Python file status (`python_files_status.txt`, command `git --no-optional-locks status --porcelain -- '*.py'` produced empty output).

Proof consultations line count (`proof_consultations_lines.txt`, command `wc -l research/axis-a/proof-consultations.jsonl`):

```text
0 research/axis-a/proof-consultations.jsonl
```

Free memory after work (`free_after.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          91          21           0          14          33
Swap:            125         125           0
```

Receipt lint (`receipt_lint_final.txt`; `./target/debug/receipt_lint`):

```text
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Blob sizes (`blob_sizes.txt`; largest entries shown, all under 8,388,608):

```text
181978 src/bin/tekmerion.rs
175774 src/tools/cli_discovery.rs
160054 tests/t11_134_8_support/schema_baseline.json
132323 research/receipts/t11_134_14-measurements/run11_carry_linear_algebra.json
117551 src/tools/branch_explain.rs
108701 research/receipts/t11_134_14-measurements/run11_branch_obstruction_explanation.json
103668 src/tools/cli_contract.rs
95421 research/receipts/t11_134_14-measurements/branch19_branch_obstruction_explanation.json
85082 research/receipts/t11_134_14-measurements/run7_branch_obstruction_explanation.json
66001 src/tools/receipts_dfs.rs
```

Threshold check over the measurement directory, new source/test files and this receipt (`find ... -size +8388607c -print | wc -l`, `blob_threshold_check.txt`):

```text
0
```

## Files changed or created

- New `src/tools/branch_explain.rs`, `tests/t11_134_14_branch_explain.rs`.
- Modified `src/tools/receipts_dfs.rs` (shared parser fields/visibility only; existing outputs unchanged), `src/tools/mod.rs`, `src/bin/tekmerion.rs`, `src/tools/cli_discovery.rs`, `src/tools/cli_support.rs`, `src/tools/cli_contract.rs`, `src/tools/diagnostics.rs`, `schemas/tekmerion.obstruction-explanation.v1.json`, `tests/t11_134_8_support/schema_baseline.json`.
- New `research/receipts/t11_134_14-branch53-obstruction-explainer.md` and `research/receipts/t11_134_14-measurements/` (JSON evidence, logs, free-memory/status/size files).

## Remaining for stage B

Bridge-side OCaml work, the T11.127.1 offline-before-split experiment against `tomont_p384`, wiring a general binary-atom elimination step if successful, removal of `FWD_WC_TEL_2`/`FWD_WC_TEL_3`, add/sub fixture chains of length 2–9 plus the private witness family, and the capped development `tomont_p384` run. This stage did not edit `tools/bridge_fwd_mont.ml`, did not run HOL Light, and did not touch `FWD_WC_TEL_2`/`FWD_WC_TEL_3`.
