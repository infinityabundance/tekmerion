# T11.135.1 continuation — branch-33 obstruction capture and offline analysis

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD
`8c64e7033f40f31e163adb62a5de95ece940138c`. Work is in the current working
tree; nothing was committed or pushed in this task. This stage is capture and
offline analysis only: no kernel verdict is claimed and no bridge proof rule
was changed beyond the bounded diagnostic dump.

Measurement evidence: `research/receipts/t11_135_1-measurements/` (files with
the `branch33_` prefix added in this stage).

## Files changed or created in the working tree

- `tools/bridge_fwd_mont.ml` — added pure dump-formatting helpers
  `fwd_dump_flat` and `fwd_dump_num` inside `FWD_WORD_STANDALONE`, and a
  bounded, env-gated refusal-state writer (`fwd_dump_render`,
  `fwd_dump_refusal`, `fwd_dump_path_ok`) invoked at both `FWD_SPLIT_LIMIT`
  refusal sites in `solve_residual`. When `TEKMERION_FWD_DUMP` is unset or
  empty the writer is a no-op; every writer error is swallowed so the
  proof/verdict path is unchanged. Bounds: `fwd_dump_max_bytes = 6 * 1024 *
  1024`, `fwd_dump_max_atoms = 4096`, `fwd_dump_max_rows = 4096`,
  `fwd_dump_max_terms = 1024`, `fwd_dump_max_expr = 4096`. The path guard
  refuses `.py`/`.ml` destinations, protected `.bench` paths
  (`ml_files`, `toplevel-thms`, `s2n-bignum` + `proofs`), and answer paths
  (`answer.fed`, `answer.txt`). The `split` lines are the bad `bitval` atoms
  (`List.filter fwd_elim_term_is_bitval bad_atoms`), because
  `fwd_split_plan` returns an empty list in its `"refuse"` branch.
- `tests/bridge_fwd_cert_selftest.sh` — added `fwd_dump_flat fwd_dump_num` to
  the extracted word-block token check.
- `tests/bridge_fwd_cert_selftest_driver.ml` — added two formatting checks
  (newline flattening and exact rational text); checks increased from 276 to
  278.
- `research/receipts/t11_135_1-branch33-analysis.md` and
  `research/receipts/t11_135_1-measurements/branch33_*` — this receipt and
  raw outputs.

No `.py` file was created, edited, renamed or deleted.

## 1. Instrumentation and selftest

The dump uses the committed branch-dump text format parsed by
`src/tools/receipts_dfs.rs`/`src/tools/branch_explain.rs`: header
`n_atoms=... n_rows=... n_bounds=... bad=... split=... forced=... tag=...`,
then `atom i &(...)`, `row i c=... col:coeff ...`, `bound j atom value`,
`bad ...`, `split ...`, `forced atom value`, `residual c=... col:coeff ...`.
It writes the current `atoms` universe plus atoms referenced by the refusal
lists, `rows_acc` forms, `tbl_ref` lower/upper bounds, `bad_atoms`, the
refusal split atoms, `forced_acc` values, and the recorded `residual`.
No answer text or protected path is included.

Two instrumentation-only compile failures (4.2 s each) were fixed before the
recorded capture: an `_t` pattern binder rejected by this OCaml/HOL syntax
and a pair/triple mismatch in the forced-list adapter. A first successful
capture (elapsed 2513.951 s) wrote a 39,975-byte dump whose header had
`split=0` because the `fwd_split_plan` `"refuse"` result carries an empty
list; that capture was superseded after the dump split selection was fixed
to `bitval` atoms. The corrected capture below is the recorded evidence; the
superseded run is not used.

Final selftest command and actual output
(`branch33_selftest_final.out`; free before: `free_before_selftest_final.txt`
showed total 125, used 14, free 105, available 110 GiB):

```bash
tools/cap.sh --timeout 300 4G -- bash tests/bridge_fwd_cert_selftest.sh
```

```text
cap.sh: preflight memory available_gb=110 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=278 failures=0)
cap.sh: group=3865163 rc=0 sampled_group_peak_rss_kb=273960 max_process_vmhw_kb=305124 elapsed_s=66.793
```

The native diagnosis binary was rebuilt with the same profile flags used in
T11.135.1 (`branch33_build_diagnosis.out`):

```bash
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build -j1 --offline --bin tomont_memory_diagnosis
```

```text
Finished `dev` profile [unoptimized] target(s) in 6.68s
cap.sh: group=3510498 rc=0 sampled_group_peak_rss_kb=2653208 max_process_vmhwm_kb=2956812 elapsed_s=6.703
```

## 2. Corrected development `tomont_p384` capture

`free -g` before the corrected run (`branch33_free_before_dev_run.txt`):
total 125, used 14, free 105, shared 0, buff/cache 6, available 110 GiB;
disk 22 GiB available (`branch33_df_before_dev_run.txt`). The wrapper
3x preflight passed (`available_gb=110`, requested cap 8 GiB, required 24
GiB), so `tools/cap.sh --timeout 3000 8G --` was used. One heavy run at a
time; no proof build was concurrent; the pinned answer path was passed only
as a flag and not read (`pinned_answer.text_read=false` in
`branch33_dev_run_meta.txt`).

Exact command (wrapper stdout/stderr in `branch33_dev_run.out`):

```bash
TEKMERION_FWD_DUMP=/mnt/1tb_kingston/Tekmerion/.bench/t11_135_1_branch33/branch33_dump.txt \
tools/cap.sh --timeout 3000 8G -- target/debug/tomont_memory_diagnosis \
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
  --workdir .bench/t11_135_1_branch33/run_branch33_3 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 2800 --outer-timeout 2850 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_135_1_branch33/tomont_p384_branch33_run3.json
```

Actual wrapper / diagnosis output (`branch33_dev_run.out`):

```text
cap.sh: preflight memory available_gb=110 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=119172 out=.bench/t11_135_1_branch33/tomont_p384_branch33_run3.json
tomont_memory_diagnosis: peak_marker=bridge:prove_bound:1:5:exit rss_kb=1113924 gc_live_words=86212998 gc_heap_words=94476518 unique_nodes=0 total_nodes=0 sharing_ratio=0.0
tomont_memory_diagnosis: tree_counters=outer_branches=33 branch_completions=32 split_nodes=40 max_binary_atoms_per_branch=34
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=3688198 rc=1 sampled_group_peak_rss_kb=4075692 max_process_vmhwm_kb=4071232 elapsed_s=2502.363
```

Metadata (`branch33_dev_run_meta.txt`, read from the 442,351,842-byte ignored
JSON; not copied): `meta.run.rc=5`, `meta.run.wall_s=2461.229558944702`,
phase answer 591,964 bytes sha256
`a783106dec6af9bfbf9f37680fea09a11450616c0c70b093417e1a4f3b35adf8`,
patched answer 596,709 bytes sha256
`1d356c4261c5f40668949d20a438686b84015cd16be42782094a0dd30dad17f2`,
pinned answer sha256 `7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`
(`text_read=false`). No OOM: the inner capture line records
`memory.peak_bytes=1478684672`, `memory.events.oom=0`,
`memory.events.oom_kill=0` (`branch33_dev_run_meta.txt`).

Exact refusal (`branch33_capture_markers.txt`, capture log line 142046):

```text
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 5 residual binary atoms (limit 4)")
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 5 residual binary atoms (limit 4)")
```

Tree markers (`branch33_capture_markers.txt`): 119,172 `TEK_MEM` markers,
`bridge:entry=33`, `bridge:done=32`, `bridge:split:node=40`,
`max_marker_rss_kb=1113924`, capture log 282,532,776 bytes. The last branch
starts at capture-log line 141,279 and has the marker sequence

```text
bridge:entry
bridge:solve_residual:1 / bad_nonempty:2 / progressed:0:229 / tight:entry:229
bridge:solve_residual:2 / bad_nonempty:11 / progressed:0:257 / tight:entry:257
bridge:update_tbl:lo:entry / tight:entry:267
bridge:solve_residual:3 / bad_nonempty:10 / progressed:0:267 / tight:entry:267
bridge:update_tbl:lo:entry / tight:entry:268
bridge:solve_residual:4 / bad_nonempty:9 / progressed:0:268 / tight:entry:268
```

### Dump

The bounded dump was written at
`.bench/t11_135_1_branch33/branch33_dump.txt` (40,020 bytes, below the
8,388,608-byte limit) and copied to
`research/receipts/t11_135_1-measurements/branch33_dump.txt`
(sha256 `e757bc418ea2c5ba46608daa242161748eb39d001cb6a24dc0cffb8c768ab8f0`).

```text
n_atoms=297 n_rows=268 n_bounds=594 bad=9 split=5 forced=51 tag=split_refuse
atom 0 &a
```

Line counts match the header: 297 `atom`, 268 `row`, 594 `bound`, 9 `bad`,
5 `split`, 51 `forced`, 1 `residual`. `bad` and `split` atoms:

```text
bad 51 &(bitval carry_s182)
bad 59 &(bitval carry_s192)
bad 179 &(val sum_s192)
bad 58 &(bitval carry_s190)
bad 48 &(bitval carry_s178)
bad 256 &(val (word_sub (word 0) sum_s171))
bad 286 &(val (word_ushr (word_sub (word 0) sum_s171) 32))
bad 280 &(val (word_ushr sum_s173 32))
bad 63 &(bitval carry_s198)
split 51 &(bitval carry_s182)
split 59 &(bitval carry_s192)
split 58 &(bitval carry_s190)
split 48 &(bitval carry_s178)
split 63 &(bitval carry_s198)
```

The native explainer `./target/debug/tekmerion explain --branch-dump
research/receipts/t11_135_1-measurements/branch33_dump.txt --format json`
(`branch33_explain.json`) reports `schema=tekmerion.obstruction-explanation/1`,
`record_class=branch_dump`, `diagnostic_code=TKM-O1002`, counts atoms=297,
rows=268, bounds=594, bad=9, split=5, forced=51,
`residual_binary_bitval_atoms=5`, `residual_nonbinary_bad_atoms=4`,
`select_flag_rows=5`, `residual_select_flag_atoms=1`.

## 3. Offline branch-33 analysis

Tool: `./target/debug/branch_elim --mode joint
research/receipts/t11_135_1-measurements/branch33_dump.txt` (exact
BigInt/rational, no Python; outputs `branch33_joint.json`,
`branch33_joint.human.txt`, `branch33_joint.stderr`; compact summary in
`branch33_offline_summary.txt`).

### Residual structures, bounds, select pairs

- Initial residual (dump): 20 terms, constant
  `-57586096570152913696853144347337736837685688665951141154908598818306973875942119361644385057295214026716337191579547976762339370752220762224203732149966648922603520`,
  9 bad atoms, 5 bad binary bitvals.
- Bad-atom bounds from the dump (`branch33_dump.txt`):
  - `&(bitval carry_s182)`, `&(bitval carry_s192)`, `&(bitval carry_s190)`,
    `&(bitval carry_s178)`, `&(bitval carry_s198)`: `0..1`.
  - `&(val sum_s192)`: `0..18446744073709551615`.
  - `&(val (word_sub (word 0) sum_s171))`: `1..18446744073709551615`.
  - `&(val (word_ushr sum_s173 32))`: `0..4294967295`.
  - `&(val (word_ushr (word_sub (word 0) sum_s171) 32))`: `0..4294967295`.
- Select pairs: 5 structural one-hot rows at dump rows 224–228
  (`56:1 63:1 = 1`, `21:1 27:1 = 1`, `113:1 7:1 = 1`, `92:1 99:1 = 1`,
  `74:1 80:1 = 1`), 10 select atoms (`carry_s108`, `carry_s127`,
  `carry_s138`, `carry_s187`, `carry_s198`, `carry_s37`, `carry_s48`,
  `carry_s67`, `carry_s78`, `carry_s97`). Pair 225
  (`carry_s127`/`carry_s138`) is fixed/inactive (bounds 0 and 1); pairs
  224, 226, 227, 228 are active.
- Derived word rows in the offline tool: 18 entries / 24 added rows,
  `word_width=64`: 12 `quotient_remainder` entries (6 positive sums
  `sum_s113/s143/s173/s23/s53/s83` and 6 negated sums
  `word_sub (word 0) sum_s111/141/171/21/51/81`) and 6
  `low_half_mask_remainder` entries for masks
  `&(val (word_and (word 4294967295) sum_s127/s157/s187/s37/s67/s97))`,
  adding synthetic `rem_32`/`quo_32` atoms 1296–1319 with bounds
  `0..4294967295`. The dump itself already contains actual `word_subword`
  atoms 260–271 and live quotient rows (for example rows 159–177); the
  offline tool nevertheless added the synthetic rows/atoms (recorded as an
  offline-tool artifact; see §6).

### Joint elimination rounds (`branch33_joint.json`)

- `rows_summary`: initial dump rows 268, derived rows added 24,
  elimination rows added 5, final rows 297.
- Round 0: target columns 14 across 44 relevant rows; rank 14, left nullity
  30, basis dimension 30; basis emitted 30, combinations added 5, duplicates
  25, zero combinations 0, integer-inconsistent combinations 0,
  `combinations_capped=false`. Target columns are the 4 non-select bad
  bitvals (`carry_s182`, `carry_s192`, `carry_s190`, `carry_s178`) plus the
  10 select atoms (union 14; `carry_s198` is in select atoms).
- The 5 added rows (basis indices 0,1,2,28,29; new row ids 292–296) are all
  exactly recomputed and normalized (`exact_recomputation_identity=true`,
  `normalization_verified=true`, `lcm_denominators=1`,
  `integer_inconsistent=false`, `coefficient_gcd=1`):

| basis | new row | source dump rows and primitive multipliers | normalized terms |
|---:|---:|---|---|
| 0 | 292 | row 3 × `340282366920938463463374607431768211456` (2^128), row 4 × `18446744073709551616` (2^64), row 5 × 1 | 10 terms (`carry_s195`, `sum_s178/182/183/190/192/195`, `word_and 18446744073709551614 sum_s187`, `word_and 4294967295 sum_s187`, `word_xor ...`) |
| 1 | 293 | row 10 × `18446744073709551616`, row 11 × 1 | 7 terms (`carry_s183`, `sum_s160/162/179/180/182/183`) |
| 2 | 294 | row 13 × `18446744073709551616`, row 14 × 1 | 6 terms (`carry_s179`, `sum_s171/178/179`, `word_shl (word_sub 0 sum_s171) 32`, `word_subword (word_join sum_s173 (word_sub 0 sum_s171)) (32,64)`) |
| 28 | 295 | row 42 × 1, row 259 × `-18446744073709551616` | 3 terms (`carry_s126`, `sum_s127`, `word_not (word 0)`) |
| 29 | 296 | row 36 × 1, row 261 × `-18446744073709551616` | 4 terms (`carry_s137`, `sum_s126`, `sum_s127`, `sum_s138`) |

  Exact normalized coefficient vectors are in `branch33_joint.json`
  (`joint_elimination_rounds[0].combinations[].normalized_terms`).
- Round 1: status `no_bad_binary_atoms`; 0 bad binary atoms; 2 bad atoms
  remain, both synthetic:
  `&synthetic rem_32(sum_s157)` and `&synthetic quo_32(sum_s157)`;
  `constant_bad=false`, `divisible=false`.
- Result: `status=no_bad_binary_atoms`, `rounds_run=2`,
  `rows_added_total=5`, `final_residual_bad_atoms_count=2`,
  `final_residual_bad_binary_count=0`, `final_residual_constant_bad=false`,
  `criterion_met=true`, `unsplit_met=true`,
  `flag_split_criterion_met=true`.
- Full modular closure: `modular_closure_direct.available=true`,
  `closed=false`, `rows=297`, `basis_dimension=230`,
  `remainder_nonzero_count=1`, `row_reduction_failures=0`, status
  `not_in_row_span_mod_candidate_modulus` (remainder atom 1298, synthetic
  `rem_32(sum_s157)`).
- `pin_forcing_events=[]`; `--no-joint-pin-forcing` gives an identical
  result summary (`branch33_joint_no_pin_forcing.json`,
  `result_equal=0` against default).

### Select-flag split cases

All 8 active cases (4 active pairs × flag value 0/1) meet the offline
criterion: `flag_split_cases` entries 224, 226, 227, 228 each have value 0
and 1 with `criterion_met=true`, `final_residual_bad_binary_count=0`,
`final_residual_bad_count=2`, `constant_divisible_by_modulus=true`,
`zero_bad_binary_atoms=true`, `rows_added=0`, `rows_count=298`,
`elimination_rounds=1`, `pin_forcing_events=[]`. The residual in each case is
the same two synthetic atoms `rem_32(sum_s157)`/`quo_32(sum_s157)`. Full
modular closure in each active case is `closed=false`,
`basis_dimension=231`, `remainder_nonzero_count=1`, status
`not_in_row_span_mod_candidate_modulus`. Pair 225
(`carry_s138`/`carry_s127`) is inactive and recorded as
`skipped_fixed_pair`.

### Control / mode comparisons (same dump)

| run (`branch33_*`) | outcome | key numbers |
|---|---|---|
| `branch_elim --mode joint` | criterion met | target cols 14, relevant rows 44, rank 14, nullity 30, 5 rows added, 0 bad binary, 2 synthetic bad atoms, modular closure closed=false (basis 230, remainder 1) |
| `--mode joint --no-joint-word-rows` | criterion not met | `status=cap_columns`, target columns 48 (> 24), rows_added 0, bad binary 29, bad 43, constant bad true |
| `--mode joint --no-joint-pin-forcing` | criterion met | identical summary (5 rows added, 0 bad binary) |
| `--mode joint --no-joint-flag-splits` | unsplit criterion met; flag-split criterion not evaluated | `criterion.met=true`, `flag_split_criterion_met=false`, 5 rows added, 0 bad binary |
| `--mode rows` | fixed point, not closed | rounds 4, rows added 36, minimum residual binary bad count 1, `criterion_binary_met=true` (threshold ≤2), `closed=false` |
| `--mode affine` | not closed | 6 rounds, minimum binary bad 3, status `fixed_point_repeated_residual`, `criterion.met=false`, `closed=false` |
| `--mode modular` | not closed | initial 268 rows, 5 binary bad, 9 bad, constant bad true, `criterion.met=false`, `closed=false` |

### Why the live bridge stops at 5 bitvals (cap interaction)

The dump's rows 0–228 are the initial 229 rows (184 linearised rows,
40 forced rows 184–223, 5 one-hot select-pair rows 224–228). The last-branch
marker sequence shows `rows_acc` lengths at the four `solve_residual` calls:
229 → 257 → 267 → 268. The only row-adding path between `solve_residual:1`
and `solve_residual:2` is `try_binary_elimination` (no `progressed:1`,
no tight-bound update, no split; `tight:entry:229` is unchanged). Therefore
`solve_residual:1` added 28 elimination rows (dump rows 229–256), using 28
of `fwd_elim_max_added = 32` and leaving a remaining budget of 4. The two
later row increases are probe/forced restarts: `update_tbl` plus `tight`
from 257 to 267 (+10 forced rows, dump rows 257–266) and from 267 to 268
(+1 forced row, dump row 267); the dump's 51 forced entries are the 40
initial forced rows plus those 11 propagated rows.

At the final refusal state, the live primitive `fwd_eliminate_binary_rows`
would see the same relevant geometry as the offline joint round-0 analysis:
14 target columns, 44 relevant rows, rank 14, nullspace basis dimension 30
(above the remaining budget 4). `fwd_eliminate_binary_rows` has an
all-or-nothing check:

```text
else if List.length basis > max_added then ("cap_added", [])
```

so with remaining `budget = min 32 (32 - 28) = 4`, the raw basis length 30
triggers `cap_added` and returns no rows, before duplicate-row filtering
could identify that only 5 of those 30 combinations are new rows. Thus the
refusal is **not** a rank/nullity failure, a select-pair ordering failure,
or a missing combination: the select-pair detection/order is correct (5
pairs, 14 target columns ≤ 24, 44 relevant rows ≤ 128) and the 5 new rows
exist with exact integer multipliers. It is a cap interaction: 28 rows were
already added earlier in the branch, leaving budget 4, and the raw basis
check discards all 30 combinations; even a duplicate-filtering change would
need the total bounded added-row cap to accommodate 28 + 5 = 33 > 32.

## 4. Comparison with branch 19 / run7 (T11.135.1)

Committed comparison JSONs: `branch19_joint.json`, `run7_joint.json`,
`run11_joint.json` (from T11.135.1). All three meet the same offline
criterion (`criterion.met=true`, 0 bad binary atoms, constant divisible in
active flag splits, modular closure `closed=false`).

| dump | bad binary initially | target cols / relevant / rank / nullity | elimination rows added | final rows | final bad atoms | modular closure |
|---|---:|---|---:|---:|---|---|
| branch 33 (new) | 5 | 14 / 44 / 14 / 30 | 5 (offline; 28 already live) | 297 (268+24+5) | 2 synthetic | closed=false, basis 230, remainder 1 |
| branch 19 | 12 | round0 20 / 51 / 20 / 31; round1 10 / 34 / 10 / 24 | 32 (round1 bounded_row_cap) | 322 | 4 synthetic | closed=false, basis 237, remainder 2 |
| run7 | 8 | 14 / 39 / 14 / 25 | 25 | 350 | 4 synthetic | closed=false, basis 253, remainder 2 |
| run11 (branch 53) | 12 | 18 / 44 / 18 / 26 | 26 | 355 | 2 synthetic | closed=false, basis 258, remainder 1 |

Branch 33 has fewer residual bitvals than branch 19 at its dump, and its
offline joint round adds only 5 rows (within the 32 cap). Its live refusal
is specifically the interaction of the earlier 28-row round with the
remaining-budget raw-basis check, not the offline reduction geometry that
closed branch 19/run7/run11 under the diagnostic criterion.

## 5. Proposed generic next bridge step (for the next stage; not applied here)

No speculative bridge change was made. The offline evidence supports this
bounded, generic refinement for the next bridge stage:

1. In `fwd_eliminate_binary_rows`, keep the deterministic rational nullspace
   but do not reject the entire call when `List.length basis > max_added`.
   Iterate the basis in order, skip zero rows and rows proportional to any
   existing row or to a row added earlier in the same call, and admit new
   rows while the remaining bounded budget permits; report `cap_added` only
   for the portion actually truncated (or return the admitted partial rows
   with the cap status).
2. Make the bounded total added-row limit large enough for this generic
   branch progression: branch 33 already has 28 added rows and needs 5 more
   (33 total) with the current cap 32. A decision-recorded increase of
   `fwd_elim_max_added` (for example from 32 to 64) keeps the rule bounded
   (`fwd_elim_max_columns=24`, `fwd_elim_max_rows=128`,
   `fwd_elim_max_total_rows=4096`, `fwd_elim_max_rounds=6` unchanged) and has
   no atom-name, target, modulus or literal special case. Do not change
   `fwd_split_limit=4`.
3. Re-run the development capture after that change to verify the live
   residual closure. Offline criterion met is not a claim of full modular
   closure (`modular_closure_direct.closed=false`, and the offline residual
   contains synthetic quotient/remainder atoms); the live bridge's actual
   residual after adding the 5 rows in its own atom universe must be
   observed in a captured run.

## 6. Tests and governance (actual outputs)

### Rust tests

`branch33_rust_branch_tests.out` (free before: total 125, used 15, available
110 GiB):

```bash
tools/cap.sh --timeout 900 16G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_134_14_branch_elim --test t11_134_14_branch_explain
```

```text
t11_134_14_branch_elim: 6 passed; 0 failed
t11_134_14_branch_explain: 6 passed; 0 failed
cap.sh: group=3870672 rc=0 sampled_group_peak_rss_kb=599356 max_process_vmhwm_kb=397724 elapsed_s=74.503
```

`branch33_tomont_unit_tests.out` (free before: total 125, used 15, available
110 GiB):

```bash
tools/cap.sh --timeout 900 16G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --lib tomont_memory_diagnosis::tests
```

```text
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 1339 filtered out
cap.sh: group=3884379 rc=0 sampled_group_peak_rss_kb=2385016 max_process_vmhwm_kb=2517688 elapsed_s=6.254
```

### Governance and resource checks

- `./target/debug/schema_conformance --root . --json` exit 0:
  `schema_conformance: ok (50 schema(s), breaking=0, additive=0)`;
  JSON `ok=true`, `breaking_changes=0`, `additive_changes=0`, 50 schemas
  (`branch33_schema_conformance.json`, `branch33_schema_conformance.txt`).
- `./target/debug/port_inventory --check` exit 0:
  `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=539306 markdown_bytes=51091`
  (`branch33_port_inventory_check.txt`). No regeneration was needed.
- `./target/debug/port_acceptance --root . --check` exit 0:
  `PORT_ACCEPTANCE_CHECK_OK rows=322 ported=297 pending=25 json_bytes=1112175 markdown_bytes=68348`
  (`branch33_port_acceptance_check.txt`). No regeneration was needed.
- `git --no-optional-locks status --porcelain -- '*.py'`: 0 lines
  (`branch33_python_files_status.txt`).
- `wc -l research/axis-a/proof-consultations.jsonl`: `0`
  (`branch33_proof_consultations_lines.txt`).
- `git --no-optional-locks status --porcelain` summary is in
  `branch33_git_status.txt`: modified `tools/bridge_fwd_mont.ml`,
  `tests/bridge_fwd_cert_selftest.sh`,
  `tests/bridge_fwd_cert_selftest_driver.ml`; new receipt and `branch33_*`
  measurement files.
- Blob size check (`branch33_blob_sizes.txt`): largest file in the
  measurements directory is `run11_joint_no_word_rows.json` at 598,583 bytes
  and the largest `branch33_` file is `branch33_joint_no_word_rows.json` at
  391,820 bytes; `branch33_dump.txt` is 40,020 bytes;
  `over_8388607_count=0`. This receipt is well below 8,388,608 bytes.
- `./target/debug/receipt_lint` exit 0 (`branch33_receipt_lint_final.txt`):
  `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`.
- `free -g` final (`branch33_free_final.txt`): total 125, used 15, free 108,
  shared 0, buff/cache 2, available 110 GiB; disk 21 GiB available
  (`branch33_df_final.txt`).

## 7. Unverified / blocked items (explicit)

- No kernel verdict: the corrected development run refused at
  `FWD_SPLIT_LIMIT: refusing to split 5 residual binary atoms (limit 4)`
  after 33 outer branches, 32 completions and 40 split nodes.
- Offline criterion is met for the branch-33 dump (0 bad binary atoms and
  constant divisible by the candidate modulus in every active select-flag
  split case), but full residual divisibility/modular closure is not proved:
  `final_residual_divisible=false` and `modular_closure_direct.closed=false`
  (basis 230, remainder 1), with two synthetic `rem_32/quo_32(sum_s157)` bad
  atoms remaining. The same limitation is recorded for branch 19 and run7 in
  T11.135.1.
- The offline tool's derived-word-row pass created 24 synthetic rows/atoms
  even though the dump already contains actual `word_subword` atoms and live
  quotient rows; this is an artifact of the offline explainer and is
  recorded, not silently treated as a live bridge row set. The live bridge's
  actual residual after any cap fix is therefore not yet observed; the next
  stage must verify it by capture.
- No speculative bridge change (including raising `fwd_elim_max_added` or
  changing the cap check) was applied in this stage, per the scope.
- The superseded first successful capture (`split=0` dump) and the two
  instrumentation compile-attempt outputs remain only in ignored `.bench/`
  and are not part of the claim evidence; the corrected capture is the
  recorded one.
