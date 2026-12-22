# T11.136.1/.2 — two-value offset rewrite, quotient/remainder elimination columns, default refusal dumps, fresh witness and live target runs

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
`6a35d7a81f1739a06f3d9262d8f3cb4feea643cc`. Work is in the working tree for
orchestrator verification and publication. No commit, push, branch switch,
subagent, or protected-path access was performed in this task. No full kernel
verdict is claimed for the development `tomont_p384` target.

Raw evidence (new files with `t11_136_` names under
`research/receipts/t11_135_1-measurements/`): full selftest output
`t11_136_selftest_full_output.out`, extracted offline checks
`t11_136_offline_branch33_checks.txt`, selftest wrapper outputs
`t11_136_selftest_final.out` (also `_1`/`_2`/`_3` attempts), bridge-cert Rust
test output `t11_136_bridge_cert_tests_final.out`, bridge-cache and transaction
bridge tests `t11_136_bridge_cache_tests_final.out` and
`t11_136_transaction_bridge_test_final.out`, witness outputs
`t11_136_dev_real_p384_run{1,2,3,4}.out` and
`t11_136_dev_real_p384_run4_summary.json`, development target outputs
`t11_136_tomont_p384_run{1,2,3}.out`,
`t11_136_tomont_p384_run3_summary.json`,
`t11_136_tomont_p384_run3_markers.txt` and the default refusal dump
`t11_136_tomont_p384_run3_default_refusal_dump.txt`, plus governance outputs
`t11_136_{oracle_parity,port_inventory,port_acceptance,port_parity,port_inventory_check,port_acceptance_check,port_parity_check,schema_conformance,python_status,proof_consultations,free_final,df_final}*`.

## Files changed or created in the working tree

- `tools/bridge_fwd_mont.ml` — generic two-value offset-binary target
  selection before elimination, quotient/remainder column selection from
  structural linear defining rows, default refusal dumps on all refusal paths
  (including depth-level split refusals), safe fallback path creation and
  path guard; `fwd_unit_elim` moved into the extracted word block so the
  selftest can exercise the exact production reducer.
- `tests/bridge_fwd_cert_selftest_driver.ml` — new sections 10 and 11:
  offset two-value bounds/offset residual/target selection, quotient/remainder
  column detection and elimination, default refusal-dump path resolution,
  path guard, bounded writer, default fallback writer and error swallowing,
  and offline saved branch-33 row checks for `sum_s160`/`b` and
  `rem_32`/`quo_32` columns.
- `tests/bridge_fwd_cert_selftest.sh` — extracted-block token checks for the
  new helpers and default dump functions.
- `tests/t11_131_8d_batch/bridge_fwd_cert.rs` — new structural test
  `offset_two_value_qr_columns_and_default_dump_are_generic` plus generic
  forbidden-special-case checks for the new selector.
- `research/receipts/t11_135_1-measurements/t11_136_*` — raw measurements and
  the copied default refusal dump.
- `research/receipts/t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`
  — this receipt.
- `TODO.md` — T11.136.1, T11.136.2 and T11.135.1 progress notes updated
  honestly (boxes remain open; partial-run interpretation corrected).
- Regenerated parity trackers because the bridge source scan changed:
  `research/rust-port-inventory.json`, `research/rust-port-inventory.md`,
  `research/rust-port-acceptance-matrix.json`,
  `research/rust-port-acceptance-matrix.md`,
  `research/receipts/t11_131_9-parity-matrix.json`,
  `research/receipts/t11_131_9-parity-matrix.md`.

No `.py` file was created, edited, renamed or deleted. No new dependency was
added.

## 1. Generic implementation

### 1.1 Two-value offset rewrite before elimination

In `tools/bridge_fwd_mont.ml` (`FWD_WORD_STANDALONE`):

- `fwd_elim_two_value_bounds lo_opt hi_opt` and
  `fwd_elim_offset_base lo_opt hi_opt` classify any certified bound pair
  `[a, a+1]` using the existing exact numeric helper
  `fwd_cert_adjacent_base`; no atom name, target, modulus or literal is
  inspected, and wider/singleton/reversed/missing bounds are refused.
- `fwd_elim_binary_targets tbl bad_atoms` includes bitval atoms and every
  residual atom with certified width-one bounds, so an offset atom
  `x = a + b` enters the same general binary-row elimination as the 0..1
  carry columns before any split is planned. The existing numeric offset
  substitution helper `fwd_cert_offset_residual (k,c) a = (k, c + k*a)` and
  the kernel `FWD_INT_ADJACENT_CASES` theorem are reused; no new axiom or
  trusted rule was added.
- Split planning, `fwd_split_limit = 4`, the arithmetic guard, bounded
  certificate replay and fail-closed refusals are unchanged. A width-one
  atom is split only if its coefficient remains uncancelled after
  elimination.

### 1.2 Quotient/remainder columns in root/per-split elimination

- `fwd_elim_qr_column_atoms rows` structurally identifies columns of linear
  defining rows with constant zero, at least two nonzero terms, no bitval
  term, and a coefficient whose magnitude is an exact power of two greater
  than one on a non-bitval atom (the generic `sum = 2^k * q + r` /
  low-half-split shape). `fwd_elim_qr_targets rows bad_atoms` intersects
  those columns with the residual non-pinned bad atoms.
- `solve_residual` now orders `(bad_binary @ bad_qr)` with select flags last
  and feeds them to `fwd_eliminate_binary_rows` before split planning. The
  bounded caps (`max_columns=24`, `max_rows=128`, `max_added=64`,
  `max_total_rows=4096`, `max_rounds=6`) and fail-closed refusal remain
  unchanged.

### 1.3 Default refusal dumps

- `fwd_dump_refusal` now writes by default to
  `.bench/fwd_refusal_dump.txt` in the process working directory when
  `TEKMERION_FWD_DUMP` is unset or empty; the environment override is still
  honored. `fwd_dump_refusal_to` is the explicit-path core used by tests.
- The default writer creates a missing `.bench` parent in the current
  workdir (errors swallowed), the path guard refuses `.py`, `.ml`,
  `ml_files`, `toplevel-thms`, `s2n-bignum`+`proofs`,
  `research/axis-a/observations`, `answer.fed` and `answer.txt`, and all
  writer errors are swallowed. Sizes remain bounded by
  `fwd_dump_max_bytes = 6 * 1024 * 1024`, `fwd_dump_max_atoms = 4096`,
  `fwd_dump_max_rows = 4096`, `fwd_dump_max_terms = 1024`,
  `fwd_dump_max_expr = 4096`.
- Refusal paths wired: residual-not-divisible, word-op-refused,
  uncertifiable quotient atom, both split-limit refusal sites,
  force-failed, split-depth-limit (using a transaction-local closure of the
  last solve state), and split-bound literal/width-one failures.

## 2. Selftest and offline validation (actual outputs)

Command (`free -g` before: total 125, used 28, free 86, available 96 GiB;
above the 3×4G preflight):

```bash
tools/cap.sh --timeout 300 4G -- bash tests/bridge_fwd_cert_selftest.sh
```

Actual output (`t11_136_selftest_final.out`):

```text
cap.sh: preflight memory available_gb=96 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=339 failures=0)
cap.sh: group=3915310 rc=0 sampled_group_peak_rss_kb=275600 max_process_vmhw_kb=306592 elapsed_s=66.837
```

Full HOL-Light output was also captured (`t11_136_selftest_full_output.out`,
445,251 bytes) and the offline saved-row checks extracted
(`t11_136_offline_branch33_checks.txt`):

```text
OK offline33: sum_s160 bounds [2^32-1,2^32] are two-value offset
OK offline33: saved rows eliminate sum_s160 binary column
OK offline33: sum_s160 present in residual before reduction
OK offline33: offset-binary elimination removes sum_s160 from residual
OK offline33: offset residual rewrite keeps b coefficient and shifts constant
OK offline33: rem_32/quo_32(sum_s157) selected as quotient/remainder columns
OK offline33: residual rem/quo targets include both q and r only
OK offline33: dump quotient rows identify columns 268/286/280
OK offline33: general elimination cancels dump quotient/remainder columns
OK offline33: dump quotient/remainder columns present before reduction
OFFLINE33 qr_terms_before=3 qr_terms_after=1 added_rows=1
OK offline33: elimination plus unit reduction reduces quotient/remainder terms
```

Offline validation scope and limitation: this runs the shipped generic
helpers on saved branch-33 bound/row forms (atom 159 `&(val sum_s160)` bounds
`4294967295..4294967296` and dump rows 23/11; saved synthetic
`rem_32(sum_s157)`/`quo_32(sum_s157)` defining row and mask relation; actual
dump quotient rows 158/159/168/174 with columns 268/286/280). It shows the
offset-binary column is cancelled and removed from the residual, and that
quotient/remainder columns are selected and reduced (3 target terms to 1
after one added row); it is not a full 297-row branch-33 plug-in-kernel
closure and does not claim full residual divisibility or a kernel verdict.

## 3. Rust bridge tests (actual outputs)

```bash
tools/cap.sh --timeout 900 16G -- env CARGO_PROFILE_TEST_DEBUG=0 \
  CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 \
  cargo test -j1 --offline --test t11_131_8d_python_test_batch bridge_fwd_cert
```

Actual result (`t11_136_bridge_cert_tests_final.out`):

```text
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 178 filtered out; finished in 0.01s
cap.sh: group=3921002 rc=0 sampled_group_peak_rss_kb=28112 max_process_vmhwm_kb=30956 elapsed_s=0.062
```

Additional bridge-reading tests:

- `cargo test -j1 --offline --test t11_131_8b_python_test_batch bridge_cache_retention`:
  `9 passed; 0 failed; 76 filtered out` (`t11_136_bridge_cache_tests_final.out`).
- `cargo test -j1 --offline --test t11_131_8e_python_test_batch ocaml_source_level_retention_cleanup_present`:
  `1 passed; 0 failed; 248 filtered out` (`t11_136_transaction_bridge_test_final.out`).

Full bridge parse check with the stamped HOL camlp5 exited 0 (`PARSE_RC=0`).

## 4. Fresh private witness `dev_real_p384` (actual outputs)

Command (same documented private-witness command, fresh workdir/out):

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
  --workdir .bench/t11_136_1_2/dev_real_p384_run4 --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_136_1_2/dev_real_p384_run4.json
```

Actual final output (`t11_136_dev_real_p384_run4.out`):

```text
cap.sh: preflight memory available_gb=98 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_136_1_2/dev_real_p384_run4.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=239584 gc_live_words=14418123 gc_heap_words=15539393 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: tree_counters=outer_branches=4 branch_completions=4 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=3380036 rc=0 sampled_group_peak_rss_kb=332296 max_process_vmhwm_kb=286732 elapsed_s=175.269
```

Actual kernel verdict (`t11_136_dev_real_p384_run4_summary.json`, also verified
in the capture log):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Summary fields: `run.rc=0`, `run.wall_s=174.214`, emitter
`target/release/emit` sha256
`70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f`,
`rss_summary.max_peak_bytes=354607104`, `rss_summary.max_bytes=270757888`,
`transcript_sha256=b435f2f8795ee574ad332214d68520ac90e4fd963d2a4f825d17d00ec5a9d0a9`.
This is a checked kernel verdict for the private development witness, not a
sealed/admission result. Earlier `run1` (`t11_136_dev_real_p384_run1.out`)
also reached the same checked verdict; `run2`/`run3` were superseded compile
failures during in-progress bridge edits (OCaml compile errors in the
generated `sealed.ml`, not kernel results).

## 5. Development `tomont_p384` runs (actual outputs)

All runs used the authorized development cgroup policy (`--cap 8G --policy
reserve --reserve 8G`), one heavy process at a time, `-j1`; the pinned answer
was passed only as a flag and not read (`text_read=false` in the run
metadata). Timeouts were raised well above 2800 s: inner 5400 s, outer
5700 s, wrapper cap 6000 s.

Final run command (`run3`):

```bash
tools/cap.sh --timeout 6000 8G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit \
  --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_136_1_2/tomont_p384_run3 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 5400 --outer-timeout 5700 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_136_1_2/tomont_p384_run3.json \
  > research/receipts/t11_135_1-measurements/t11_136_tomont_p384_run3.out 2>&1
```

Actual output (`t11_136_tomont_p384_run3.out`):

```text
cap.sh: preflight memory available_gb=98 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=131985 out=.bench/t11_136_1_2/tomont_p384_run3.json
tomont_memory_diagnosis: peak_marker=bridge:prove_bound:1:4:exit rss_kb=1123832 gc_live_words=94327689 gc_heap_words=99510680 unique_nodes=0 total_nodes=0 sharing_ratio=0.0
tomont_memory_diagnosis: tree_counters=outer_branches=35 branch_completions=34 split_nodes=46 max_binary_atoms_per_branch=34
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=3644709 rc=1 sampled_group_peak_rss_kb=4512072 max_process_vmhwm_kb=4507592 elapsed_s=3330.831
```

Summary (`t11_136_tomont_p384_run3_summary.json`): `checked=false`,
`verdict_line=null`, `run.rc=5`, `run.wall_s=3285.918`, `tree_counters` as
above, `rss_summary.max_peak_bytes=1631498240`,
`rss_summary.max_bytes=1631363072`, `pinned_answer.text_read=false`.
Inner cgroup line (`t11_136_tomont_p384_run3_markers.txt`):
`memory.events.oom=0 memory.events.oom_kill=0`, `memory.peak_bytes=1631498240`,
`rlimit_as=8388608`, `rss_samples=3287`.

Exact blocker (capture log lines 154859–154861; also in
`t11_136_tomont_p384_run3_markers.txt`):

```text
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split atom &(bitval carry_s48) beyond 4 split levels")
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split atom &(bitval carry_s48) beyond 4 split levels")
```

Default refusal dump (no `TEKMERION_FWD_DUMP` set) was written in the capture
workdir at `.bench/t11_136_1_2/tomont_p384_run3/capture/.bench/fwd_refusal_dump.txt`
(41,940 bytes, sha256
`9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1`) and
copied to
`research/receipts/t11_135_1-measurements/t11_136_tomont_p384_run3_default_refusal_dump.txt`.
Header: `n_atoms=296 n_rows=292 n_bounds=592 bad=7 split=7 forced=81
tag=split_depth_limit`.

Earlier attempts: `run1` (`t11_136_tomont_p384_run1.out`) had wrapper elapsed
3192.981 s, same counters `outer_branches=35 branch_completions=34
split_nodes=46`, rc=5, and the same depth-limit blocker; it predated the
depth-limit default-dump wiring and produced no dump. `run2` had elapsed
3351.137 s, same counters and blocker, also before default-dump path creation
was fixed. `run3` is the final-code run with the default dump captured.

### Partial-run interpretation correction (item e)

The prior T11.135.1 receipt/progress wording that rooted elimination "cut the
development run from 59 to 33 branches" must not be read as a smaller total
proof tree or a collapse. Both the earlier run13 (59 entries, 58 completions,
timeout) and the later runs (33 or 35 entries) are incomplete partial
traversals: branches reached are not totals, both stopped partway (timeout or
fail-closed refusal), and no collapse occurred. The prior review note reports
roughly 48 s to 74 s per branch; in all cases the runs ended before a verdict.
This receipt records only the observed counters/wall times above and makes no
partial-total comparison. The `TODO.md` T11.135.1 progress note is corrected
accordingly.

## 6. Governance and resource checks (actual outputs)

- `./target/debug/receipt_lint research/receipts`: exit 0,
  `receipt_lint: 0 offender(s), 36 corrected receipt(s) in
  /mnt/1tb_kingston/Tekmerion/research/receipts` (`t11_136_receipt_lint.txt`,
  run after this receipt was written).
- `./target/debug/schema_conformance --root . --json`: exit 0, `"ok":true`,
  `breaking_changes:0`, `additive_changes:0`; plain output
  `schema_conformance: ok (108 schema(s), breaking=0, additive=0)`
  (`t11_136_schema_conformance.json`, `t11_136_schema_conformance.txt`).
- `./target/debug/oracle_parity --verify-freeze --root .`: exit 0, 29
  `ORACLE_FREEZE_OK` entries and `ORACLE_PARITY_FREEZE_OK
  manifest=research/rust-oracle-manifest.json
  manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe
  manifest_bytes=25306 oracles=29 bytes=1687612` (`t11_136_oracle_parity.txt`).
- `./target/debug/port_inventory --root . --write`:
  `PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794
  json_bytes=621516 markdown_bytes=51581`; then `--check`:
  `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794
  json_bytes=621516 markdown_bytes=51581`.
- `./target/debug/port_acceptance --root . --write`:
  `PORT_ACCEPTANCE_WRITE_OK rows=322 ported=29 retired=293 pending=0
  json_bytes=1162285 markdown_bytes=56278`; then `--check`:
  `PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0
  json_bytes=1162285 markdown_bytes=56278`.
- `./target/debug/port_parity --root . --write`:
  `PORT_PARITY_WRITE_OK rows=322 byte_identical=58 json_bytes=1025844
  markdown_bytes=70569`; then `--check`:
  `PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844
  markdown_bytes=70569`.
- `git --no-optional-locks status --porcelain -- '*.py'`: 0 lines
  (`t11_136_python_status.txt`).
- `wc -l research/axis-a/proof-consultations.jsonl`: `0`
  (`t11_136_proof_consultations.txt`).
- `free -g` final (`t11_136_free_final.txt`): total 125, used 27, free 86,
  available 97 GiB; disk 36 GiB available (`t11_136_df_final.txt`).

Unchanged invariants: `fwd_split_limit = 4`; arithmetic guard, bounded
certificate replay, existing kernel theorems only (no new axiom),
`FWD_INT_ADJACENT_CASES` reused; no protected path, answer text,
`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`,
or answer file was opened, listed, or modified; no `.py` edit; no protected
proof command run outside `tools/cap.sh`; no two proofs concurrent.

## 7. Limitations and blockers (explicit)

- **No development `tomont_p384` kernel verdict.** The final run ended
  `verdict_checked=False`, `run_rc=5` at the split-depth refusal
  `FWD_SPLIT_LIMIT: refusing to split atom &(bitval carry_s48) beyond 4 split
  levels` after 35 outer branch entries, 34 completions and 46 split nodes
  (partial traversal, not a tree total). The default refusal dump is
  captured; the fail-closed `fwd_split_limit=4` was not raised or bypassed.
- **Offline validation is bounded.** It demonstrates the new selection and
  elimination on saved branch-33 rows (sum_s160 column removed; rem/quo
  selected; actual dump quotient rows' target count reduced 3 to 1), not a
  full 297-row closure or a full modular closure; synthetic rem/quo atoms
  are an offline artifact already documented in the prior branch-33 receipt.
- **Private witness verdict scope.** `dev_real_p384` returned a checked kernel
  verdict (`P_TOMONT_REAL_P384_CORRECT`) on the final code; it is a private
  development witness, not a sealed/admission verdict.
- **Default dump destination is workdir-relative.** In the live capture the
  process working directory is the capture workdir, so the default dump is
  `<capture>/.bench/fwd_refusal_dump.txt`; `TEKMERION_FWD_DUMP` still
  overrides it and the path guard protects excluded paths.
- **Parity artifacts regenerated.** The port inventory/acceptance/parity
  trackers changed because the bridge source scan changed (file count/rows
  unchanged at 322; byte-identical 58); their checks are green above.
