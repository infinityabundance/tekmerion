# T11.149.3 — Controlled ordering × equality-elimination configurations, countermodel toggle, structured query records and premise-relevance comparisons

Status: **development receipt**. Gated lossless structured certificate-search
query records, a minimal countermodel on/off diagnostic toggle and a gated
premise-relevance probe are implemented in `tools/bridge_cmul.ml`. The new
selftest and all required existing selftests pass on the final bridge. The
2×2 ordering × equality-elimination captures, the countermodel on/off pair and
the bounded premise-relevance probe were run sequentially on the permitted ARM
CMUL development targets with consistent CPU + wall measurements. No official
evaluator was run, no refreeze was performed and no admission claim is made.
Repository publication is handled by the orchestrator.

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, worktree HEAD
`0bc96505a5dbbee7cfb4abf968a01a30bdfd6797`. The two pre-existing untracked
files (`Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were
not touched. No Python interpreter was invoked or probed and no `.py` file was
edited. No protected, sealed, reserve or spent target was accessed.

## 1. Files changed

Modified:

| File | SHA-256 |
|---|---|
| `tools/bridge_cmul.ml` | `6d7a226b3a1d3b3591bbbb17810f2eca07134fb8ef653252700a7ba5b0af763e` |

New files:

| File | SHA-256 |
|---|---|
| `tests/t11_149_3_structured_query_selftest.sh` | `962eaee19c62887c52a1e7629c4ed5faa09fafb1f095a7bb6502e2f2397349cb` |
| `tests/t11_149_3_structured_query_selftest_driver.ml` | `54b2e3a61a087c909168e46d768746ac4a52987e42584d4ad3abe91fd5fa4618` |
| `tests/t11_149_3_cap1_bridge_cmul_quot.sh` | `54bcf2d5ef83d57d34d34dcee8e30d040357ffdab1174caf2bbab6cf7474d6e3` |
| `tests/t11_149_3_cap1_bridge_fwd_cert.sh` | `577c33529cf568cf62fee179d679a0fa6ada984a0ced471471bea2c21a6ccad4` |
| `tests/t11_149_3_cap1_t11_147_1.sh` | `a9a35b6e43f17ff38478dfe71a63b79a2324d8554504d058d4a14832228d3050` |
| `tests/t11_149_3_cap1_t11_148_1.sh` | `4570829a65e2e829bebac10338c648f2a13a42bca6fc88a09a51fb56ca3544b2` |
| `tests/t11_149_3_cap1_t11_148_2.sh` | `2432b047d4f03289d4ab4cf250b5ee418503dcf886d25e6c9c2b0018c372644a` |
| `tests/t11_149_3_cap1_t11_149_1.sh` | `47e72a3fa4b824b1dd72df7a9296d71fb5e739ab2019c94b3ccc19516b0b3809` |
| `research/receipts/t11_149_3_controlled_configurations_and_structured_queries.md` | this file |
| `research/receipts/t11_149_3_measurements/**` | hashes in `SHA256SUMS.txt` |

The six `tests/t11_149_3_cap1_*.sh` files are exact copies of the corresponding
existing selftests with only the inner `tools/cap.sh` memory argument changed
to `1G` (verified by `diff`: the only difference in each file is that single
`4G`/`2G` -> `1G` line); the originals were not edited. `tools/bridge_fwd_mont.ml`
was not modified.

`git diff --stat -- tools/bridge_cmul.ml` (stored at
`research/receipts/t11_149_3_measurements/git_diff_stat.txt`; full diff at
`research/receipts/t11_149_3_measurements/bridge_cmul_t11_149_3.diff`):

```
 tools/bridge_cmul.ml | 740 ++++++++++++++++++++++++++++++++++++++++++++++-----
 1 file changed, 678 insertions(+), 62 deletions(-)
```

## 2. Implementation

### 2.1 Gated lossless structured certificate-search query records (deliverable 1)

All record code is inside `CMR_CERT_STANDALONE` in `tools/bridge_cmul.ml` and
uses only OCaml/Num/HOL Light term primitives; no external tool is called.

- **Toggle:** `TEKMERION_CMR_QUERYLOG`. Unset/empty/`0`/`off`/`false`/`no`
  disables the facility (no file is opened, no record string is built, no
  sequence state advances; the selftest verifies disabled-mode inertness).
  `1`/`on`/`yes` selects `cmr_querylog.jsonl` in the current directory; any
  other value is a literal output path. The disabled default preserves every
  solver decision and proof term.
- **One JSON line per `cmr_cert_nonneg` certificate-search query** (650/1251/
  380/302 records in the instrumented runs below), streamed and flushed one at
  a time in deterministic query order (no in-memory accumulation; bounded by
  the query itself, never truncated). Fields:
  - `seq`, `kind`, `version`;
  - `goal_term` (canonical `string_of_term` of the negated-goal form passed to
    the certificate search) and `goal_form` / `negated_goal_form`;
  - `premises` (premise identities: ordered index + full conclusion term
    string) and `premise_count`;
  - `atoms` (stable canonical atom identifiers: terms sorted by canonical term
    string with deterministic index `0..m-1`), `atom_count`, and `solver_atoms`
    (the solver's canonical atom ids in its internal ordering, which together
    with the documented `matrix.layout` reconstructs the exact rational
    matrix);
  - `equalities` / `inequalities` (index, full premise term string and exact
    linear form with `const` and per-atom `coeff` as **full untruncated
    `Num.string_of_num` strings**);
  - `matrix` dimensions (`rows = m_atoms + 1`, `cols = 2*n_eq + n_ineq + 1`,
    and the column layout);
  - `lp_calls` and `lp_pivots` (completed simplex pivots summed over the LP
    solves of that query; `pivots_done` is incremented only after an actual
    basis update, so budget exhaustion reports zero completed pivots);
  - `elimination` (`enabled`, `status`, `rank`, `dependent`, `basis_rows`,
    `basis_cols`, `rows_before`, `cols_before`, `reduced_rows`,
    `reduced_cols`, `has_reduced`);
  - `cut_count`;
  - `outcome` (`certificate_found`, `rational_infeasible`, `inconclusive`),
    `outcome_detail`, and `base_outcome` (`found`, `found_elim`, `infeasible`,
    `infeasible_elim`, `inconclusive`);
  - `countermodel` (`enabled`, `checked`, `valid`);
  - `context_sha256`: a **SHA-256** digest (pure OCaml implementation in the
    bridge, verified against the standard empty/`abc`/pangram vectors in the
    new selftest) of a length-prefixed canonical serialisation of the complete
    query context (goal term, every premise term, canonical atom table, every
    equality/inequality term and exact form, goal and negated-goal forms).
- The existing `TEKMERION_CMUL_STATS=1`, `TEKMERION_CMR_ELIM_STATS=1` and
  `TEKMERION_CMR_DEBUG=1` switches and all T11.146–T11.149 features
  (`TEKMERION_CMR_ORDER`, `TEKMERION_CMR_EQ_ELIM`, `TEKMERION_CMR_GOALDIRECT`,
  `TEKMERION_CMR_WITNESS`, `TEKMERION_CMR_RETAIN`, `TEKMERION_CMR_EXCHANGE`,
  exact equality elimination, typed outcomes, countermodels, reduced cuts,
  premise selection, certified progress retention and dependency exchange) are
  preserved. Every certificate still replays through the existing exact
  rational replay and the kernel.

### 2.2 Toggles for the requested configurations (deliverable 2)

Existing toggles discovered and used unchanged:

- `TEKMERION_CMR_ORDER=legacy` restores the per-candidate
  `add -> none -> sub -> either` order; default/unset is `envelope`
  (`none -> add/sub -> either`) (T11.148.1).
- `TEKMERION_CMR_EQ_ELIM=off` (or `legacy`) disables equality elimination;
  default/unset is on (T11.148.1/T11.149.1).
- `TEKMERION_CMR_GOALDIRECT` default `ondemand` (T11.149.2);
  `TEKMERION_CMR_WITNESS=off`, `TEKMERION_CMR_RETAIN=off`,
  `TEKMERION_CMR_EXCHANGE=off` remain available and were left at their
  defaults for these measurements.
- `TEKMERION_CMR_DEBUG=1` debug logging, `TEKMERION_CMUL_STATS=1` summary
  statistics, `TEKMERION_CMR_ELIM_STATS=1` detailed elimination statistics.

Minimal new toggles added:

- `TEKMERION_CMR_COUNTERMODEL`: default on; the values `off`, `0`, `false` or
  `legacy` skip only the independent dual-assignment extraction/validation
  work (diagnostic; it never changed an outcome, a multiplier or a proof
  term). Used for the countermodel on/off pair in section 4.3.
- `TEKMERION_CMR_QUERYLOG`: structured query records (section 2.1).
- `TEKMERION_CMR_PREM_REL`: bounded premise-relevance probe (section 2.3).

No soundness was weakened: all decisions remain exact rational LP / CG cut /
HOL kernel checks; the new probe and record paths are diagnostic and default
off.

### 2.3 Gated bounded premise-relevance probe

Inside `CMR_GOALDIR_STANDALONE`, `TEKMERION_CMR_PREM_REL` (unset/empty/`0`/
`off`/`false`/`no` disabled; `1`/`on`/`yes` -> `cmr_prem_rel.jsonl`; otherwise a
literal path) enables a diagnostic probe for qualifying obligations with at
least `cmr_prem_rel_min_premises = 64` premises, bounded to
`cmr_prem_rel_max = 128` obligations per process. For the same goal it solves
three bundles, clearing the equality-basis/premise caches and resetting
diagnostic counters before each:

1. `full_premise`: all row, extra-fact and bound precursors
   (`cmr_q_all_cert_thms rows extra_facts tbl`);
2. `eqbounds`: row/equality premises plus bound-table theorems only, without
   extra facts (`cmr_q_all_cert_thms rows [] tbl`);
3. `selected`: the dependency-selected subset after equality elimination
   (`cmr_gd_elim_support` ids resolved against the full premise bundle).

Each bundle records its premise count, outcome (`success`/`failure`/`empty`),
certificate-search calls, LP calls, completed pivots and CPU time
(`Sys.time`). The production path is unchanged: it still runs its own search
and falls back to the full premise bundle; a failure with fewer premises
establishes nothing about the complete context. The probe is default off and
the probe capture closed with the same emitted tactic SHA-256 as the
corresponding default capture.

## 3. Kernel selftests (new selftest and required existing selftests)

All runs were sequential, one HOL Light process at a time, through
`tools/python_free_launch.sh -- tools/cap.sh ...`. Every preflight line printed
`verdict=allow`; available memory was 80–83 GiB (`free -g` files stored under
`research/receipts/t11_149_3_measurements/free_before_selftest_*.txt`).

### 3.1 New selftest

`tests/t11_149_3_structured_query_selftest.sh` extracts the
`CMR_CERT_STANDALONE` block verbatim, prepends
`tests/bridge_cmul_cert_shim.ml` and runs
`tests/t11_149_3_structured_query_selftest_driver.ml` in the HOL Light kernel
with `TEKMERION_CMUL_STATS=1`. It checks: SHA-256 standard vectors; initial
disabled-mode inertness (no file, no sequence/channel activity); exact
untruncated >200-digit coefficient preservation; canonical atom identifiers;
premise identities; equality/inequality/goal forms; matrix dimensions;
elimination rank/rows/cols; completed LP pivots; deterministic identical
`context_sha256` across repeated identical queries; outcome classes
`certificate_found`, `rational_infeasible` (reduced equality elimination
skipping the full rational solve), and `inconclusive` (simplex budget
exhaustion, zero completed pivots); countermodel on/off outcome invariance and
zero validation count when off; and re-disabling inertness. Every certificate
is kernel-checked (no hypotheses, bounded stamps, stacked implication, MP
reaches goal).

Exact command and verbatim result lines (`selftest_t11_149_3.out`):

```
$ free -g > research/receipts/t11_149_3_measurements/free_before_selftest_t11_149_3.txt
$ timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 500 1G -- \
    env T11_149_3_QLOG_SAVE=research/receipts/t11_149_3_measurements/selftest_t11_149_3_querylog_sample.jsonl \
      bash tests/t11_149_3_structured_query_selftest.sh \
    > research/receipts/t11_149_3_measurements/selftest_t11_149_3.out 2>&1
```

Verbatim (`selftest_t11_149_3.out`):

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=83 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
T11_149_3_CASE records=5 seq=5 outcome_classes=certificate_found,rational_infeasible,inconclusive
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=254392 max_process_vmhwm_kb=231424 elapsed_s=65.379
```

The saved sample
`research/receipts/t11_149_3_measurements/selftest_t11_149_3_querylog_sample.jsonl`
has 5 valid JSON lines (verified with `jq -e .`), covering
`certificate_found`, `rational_infeasible` and `inconclusive` (including the
full untruncated 201-digit coefficient string). The instrumented capture
querylogs (650, 1251, 380 and 302 records) were also all validated with
`jq -e .`.

### 3.2 Required existing selftests (plus the goal-directed block test)

Commands were executed by
`research/receipts/t11_149_3_measurements/run_selftests.sh` (sequential, outer
cap 1G; t11_142_1 outer cap 2G because its script hardcodes 2G). Each run
recorded `free -g` first. Exact command lines (output redirected to the named
`research/receipts/t11_149_3_measurements/selftest_*.out` file):

```
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env T11_149_3_QLOG_SAVE=research/receipts/t11_149_3_measurements/selftest_t11_149_3_querylog_sample.jsonl bash tests/t11_149_3_structured_query_selftest.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_149_2_goal_directed_branch_selftest.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_147_4_progress_retention_selftest.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_147_2_witness_filtering_selftest.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_149_3_cap1_t11_149_1.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_149_3_cap1_t11_148_2.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_149_3_cap1_t11_148_1.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_149_3_cap1_t11_147_1.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_149_3_cap1_bridge_fwd_cert.sh
timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- tools/cap.sh --timeout 500 1G -- env bash tests/t11_149_3_cap1_bridge_cmul_quot.sh
timeout 600 tools/python_free_launch.sh -- tools/cap.sh --timeout 500 2G -- bash tests/t11_142_1_goal_directed_selftest.sh
```

Verbatim result and cap lines:

| test | exact result line | exact cap line |
|---|---|---|
| `tests/t11_149_3_structured_query_selftest.sh` | `OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=254392 max_process_vmhwm_kb=231424 elapsed_s=65.379` |
| `tests/t11_149_2_goal_directed_branch_selftest.sh` | `OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=278144 max_process_vmhwm_kb=251784 elapsed_s=132.511` |
| `tests/t11_147_4_progress_retention_selftest.sh` | `OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=282496 max_process_vmhwm_kb=254488 elapsed_s=135.350` |
| `tests/t11_147_2_witness_filtering_selftest.sh` | `OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=275956 max_process_vmhwm_kb=247940 elapsed_s=135.838` |
| `tests/t11_149_3_cap1_t11_149_1.sh` (copy of `tests/t11_149_1_typed_outcomes_cut_reduction_selftest.sh`) | `OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=253160 max_process_vmhwm_kb=230260 elapsed_s=67.056` |
| `tests/t11_149_3_cap1_t11_148_2.sh` (copy of `tests/t11_148_2_equality_elimination_selftest.sh`) | `OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=259444 max_process_vmhwm_kb=236460 elapsed_s=64.270` |
| `tests/t11_149_3_cap1_t11_148_1.sh` (copy of `tests/t11_148_1_ordering_selftest.sh`) | `OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=275704 max_process_vmhwm_kb=250356 elapsed_s=132.218` |
| `tests/t11_149_3_cap1_t11_147_1.sh` (copy of `tests/t11_147_1_quotient_instrumentation_selftest.sh`) | `OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=273800 max_process_vmhwm_kb=250688 elapsed_s=66.049` |
| `tests/t11_149_3_cap1_bridge_fwd_cert.sh` (copy of `tests/bridge_fwd_cert_selftest.sh`) | `OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=284712 max_process_vmhwm_kb=325860 elapsed_s=73.341` |
| `tests/t11_149_3_cap1_bridge_cmul_quot.sh` (copy of `tests/bridge_cmul_quot_selftest.sh`) | `OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=279088 max_process_vmhwm_kb=255800 elapsed_s=67.423` |
| extra: `tests/t11_142_1_goal_directed_selftest.sh` | `OK: t11_142_1_goal_directed_selftest (#   T11_142_1_GOALDIR_OK checks=27 failures=0)` | `cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=265252 max_process_vmhwm_kb=241916 elapsed_s=64.345` |

Exact preflight lines are in each `selftest_*.out` file. No cap or timeout
fired; all runs exited 0.

## 4. Controlled capture measurements (deliverable 3)

Every capture was run sequentially, one at a time, through
`tools/python_free_launch.sh -- tools/cap.sh --timeout 800/950 2G -- ...`,
with `free -g` recorded before each run (`free_before_*.txt`; available memory
80–82 GiB, so `available >= 3*2G`; every preflight line printed
`verdict=allow override=0`). The capture command template is in
`research/receipts/t11_149_3_measurements/run_capture_one.sh`; every run used
the permitted ARM CMUL P256/P521 object and query files from `.bench`, the
`target/release/emit` emitter, `target/release/capture_outcome`, inner cap 2G
and inner timeout 600 s (timing) / 750 s (instrumented/premise probe).

Timing captures had **all instrumentation disabled** (`TEKMERION_CMR_DEBUG`,
`TEKMERION_CMUL_STATS`, `TEKMERION_CMR_ELIM_STATS`, `TEKMERION_CMR_QUERYLOG`
unset). Two timing figures are reported consistently:

- **inner elapsed** = the wall-clock `cap.sh` line printed by the inner run of
  `capture.exe` inside `capture_emitted.sh`;
- **outer wall/CPU** = the `bash` `time` line

  ```
  TIMEFORMAT="CAPTURE_TIMING real_s=%R user_s=%U sys_s=%S"; time tools/capture_emitted.sh ...
  ```

  measuring the whole capture (emit + context manifests + compile + run), plus
  the outer `cap.sh` wall line. `user_s + sys_s` is the whole-capture CPU
  time available on this host (`/usr/bin/time -v` is absent). Instrumented
  runs (`TEKMERION_CMR_DEBUG=1 TEKMERION_CMUL_STATS=1
  TEKMERION_CMR_ELIM_STATS=1 TEKMERION_CMR_QUERYLOG=<workdir>/qlog.jsonl`)
  were separate from the timing runs; their key console lines are in
  `*_console_key.txt` and their structured-record summaries in
  `*_qlog_summary.txt`. Raw console and querylog files live in the git-ignored
  `.bench/t11_149_3_*` workdirs; the committed evidence files are the capture
  outputs, console keys, querylog summaries and premise probe log (all under
  8 MB).

### 4.1 2×2 ordering × equality elimination — ARM CMUL P256

Every capture for P256 emitted the identical tactic:
`bytes=913300 sha256=046111746eb689559c33e478a595bf2566f2e9bb71c9ac75f517237694aa9214`,
verdict `===CLOSED===`. One verbatim block per configuration:

```
=== env_elim_on_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p256_env_elim_on_timing/emitted.tactic bytes=913300 sha256=046111746eb689559c33e478a595bf2566f2e9bb71c9ac75f517237694aa9214
===CLOSED===
cap.sh: group=3303 rc=0 sampled_group_peak_rss_kb=254684 max_process_vmhwm_kb=254684 elapsed_s=52.906
CAPTURE_TIMING real_s=95.880 user_s=95.595 sys_s=1.013
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1413888 max_process_vmhwm_kb=1393296 elapsed_s=95.889
=== leg_elim_on_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p256_leg_elim_on_timing/emitted.tactic bytes=913300 sha256=046111746eb689559c33e478a595bf2566f2e9bb71c9ac75f517237694aa9214
===CLOSED===
cap.sh: group=3313 rc=0 sampled_group_peak_rss_kb=281780 max_process_vmhwm_kb=281780 elapsed_s=63.415
CAPTURE_TIMING real_s=106.658 user_s=106.371 sys_s=1.036
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1477600 max_process_vmhwm_kb=1391844 elapsed_s=106.666
=== env_elim_off_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p256_env_elim_off_timing/emitted.tactic bytes=913300 sha256=046111746eb689559c33e478a595bf2566f2e9bb71c9ac75f517237694aa9214
===CLOSED===
cap.sh: group=3345 rc=0 sampled_group_peak_rss_kb=299488 max_process_vmhwm_kb=299488 elapsed_s=65.745
CAPTURE_TIMING real_s=109.198 user_s=108.865 sys_s=1.094
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1423764 max_process_vmhwm_kb=1391780 elapsed_s=109.207
=== leg_elim_off_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p256_leg_elim_off_timing/emitted.tactic bytes=913300 sha256=046111746eb689559c33e478a595bf2566f2e9bb71c9ac75f517237694aa9214
===CLOSED===
cap.sh: group=3317 rc=0 sampled_group_peak_rss_kb=324088 max_process_vmhwm_kb=324088 elapsed_s=157.860
CAPTURE_TIMING real_s=201.067 user_s=200.987 sys_s=1.422
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1481296 max_process_vmhwm_kb=1391908 elapsed_s=201.076
```

| ordering | eq elim | emitted sha256 | verdict | inner elapsed s | outer wall s | outer CPU user/sys s | cert_calls | lp_calls | failed_obligations | LP pivots | elim rank/pivots sum |
|---|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| envelope | on | `04611174…` | CLOSED | 52.906 | 95.880 | 95.595 / 1.013 | 650 | 946 | 2 | 34808 | 10193 |
| legacy | on | `04611174…` | CLOSED | 63.415 | 106.658 | 106.371 / 1.036 | 1251 | 1851 | 1 | 66972 | 19964 |
| envelope | off | `04611174…` | CLOSED | 65.745 | 109.198 | 108.865 / 1.094 | 650 | 946 | 2 | 94907 | 0 |
| legacy | off | `04611174…` | CLOSED | 157.860 | 201.067 | 200.987 / 1.422 | 1251 | 1851 | 1 | 334226 | 0 |

Structured records (instrumented runs) outcome classes and elimination
statistics:

| config | records | certificate_found | rational_infeasible | base found / found_elim / infeasible / infeasible_elim | elim success / reduced_infeasible / other | cm checked/valid |
|---|---:|---:|---:|---|---|---:|
| env+on | 650 | 32 | 618 | 12 / 20 / 0 / 618 | 20 / 618 / 12 not_applicable | 914 / 914 |
| leg+on | 1251 | 53 | 1198 | 13 / 40 / 0 / 1198 | 40 / 1198 / 1 inconsistent + 12 not_applicable | 1798 / 1798 |
| env+off | 650 | 32 | 618 | 32 / 0 / 618 / 0 | 0 / 0 / 638 disabled + 12 not_applicable | 914 / 914 |
| leg+off | 1251 | 53 | 1198 | 53 / 0 / 1198 / 0 | 0 / 0 / 1239 disabled + 12 not_applicable | 1798 / 1798 |

Verbatim representative key lines (all full lines are in the corresponding
`*_console_key.txt` and `*_qlog_summary.txt` files):

```
=== p256_env_elim_on_instr qlog summary
records=650
outcome:
     32 certificate_found
    618 rational_infeasible
lp_calls_sum=946
lp_pivots_sum=34808
elim_rank_sum=10193
cm_checked_sum=914
cm_valid_sum=914
=== p256_env_elim_on_instr console
CMR_GD_SUMMARY goal_queries=226 prop_proven=23 reduced_support=3 fallback=14 unsupported=0 prop_inconclusive=203 refused=186 budget=0 equality_splits=216 prem_before_sum=46381 prem_before_max=224 prem_reduced_calls=596 prem_reduced_sum=11941 prem_reduced_max=60 prem_full_calls=200 prem_full_sum=40956 prem_full_max=216 solver_actual_sum=52897 solver_actual_max=216 rows_sum=9800 extra_sum=4683 bounds_sum=32544 prop_calls=416 prop_support_sum=61 prop_support_max=21 cert_calls=650 cert_eq=10675 cert_ineq=40847 cert_atoms=19152 cert_rows=19802 cert_cols=62847 lp_calls=946 lp_rows=16193 lp_cols=75690 prop_seconds=0.365867 select_seconds=0.503565 solver_seconds=11.908085 q_seconds=13.261797 total_seconds=26.464785 allocated_bytes=81475340768
CMR_EQ_ELIM_SUMMARY attempts=638 ok=20 inconsistent=0 fallback=618 cache_hits=473 pivots=10193 rank_sum=10193 dependent_sum=482 fillin_sum=37879 max_coeff_chars=97 elim_seconds=0.186284 replay_seconds=0.002370
=== p256_leg_elim_on_instr qlog summary
records=1251
outcome:
     53 certificate_found
   1198 rational_infeasible
lp_calls_sum=1851
lp_pivots_sum=66972
elim_rank_sum=19964
cm_checked_sum=1798
cm_valid_sum=1798
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=30.788 candidates=40 candidate_attempts=1 failed_obligations=1 failed_obligation_cpu_s=0.148 bound_reuse=1 bound_fail_reuse=0 success_index=11 success_candidate=&(val sum_s23) success_strategy=either success_branches=either_neg,either_pos_lt,either_pos_ge
CMR_EQ_ELIM_SUMMARY attempts=1239 ok=40 inconsistent=1 fallback=1199 cache_hits=987 pivots=19920 rank_sum=19964 dependent_sum=982 fillin_sum=78537 max_coeff_chars=97 elim_seconds=0.374862 replay_seconds=0.007031
=== p256_env_elim_off_instr qlog summary
records=650
outcome:
     32 certificate_found
    618 rational_infeasible
lp_calls_sum=946
lp_pivots_sum=94907
elim_rank_sum=0
cm_checked_sum=914
cm_valid_sum=914
=== p256_leg_elim_off_instr qlog summary
records=1251
outcome:
     53 certificate_found
   1198 rational_infeasible
lp_calls_sum=1851
lp_pivots_sum=334226
elim_rank_sum=0
cm_checked_sum=1798
cm_valid_sum=1798
```

### 4.2 2×2 ordering × equality elimination — ARM CMUL P521

Every capture for P521 emitted the identical tactic:
`bytes=913336 sha256=95c2ae006c38d3e43eefcfaeb6c7ef5c28091a2e30e233ff47c529a98cda5b3f`,
verdict `===CLOSED===`. Verbatim blocks:

```
=== env_elim_on_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p521_env_elim_on_timing/emitted.tactic bytes=913336 sha256=95c2ae006c38d3e43eefcfaeb6c7ef5c28091a2e30e233ff47c529a98cda5b3f
===CLOSED===
cap.sh: group=3319 rc=0 sampled_group_peak_rss_kb=350952 max_process_vmhwm_kb=350952 elapsed_s=70.941
CAPTURE_TIMING real_s=114.306 user_s=112.352 sys_s=1.195
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1445664 max_process_vmhwm_kb=1394332 elapsed_s=114.315
=== leg_elim_on_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p521_leg_elim_on_timing/emitted.tactic bytes=913336 sha256=95c2ae006c38d3e43eefcfaeb6c7ef5c28091a2e30e233ff47c529a98cda5b3f
===CLOSED===
cap.sh: group=3433 rc=0 sampled_group_peak_rss_kb=342668 max_process_vmhwm_kb=342668 elapsed_s=68.636
CAPTURE_TIMING real_s=113.374 user_s=110.609 sys_s=1.277
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1413920 max_process_vmhwm_kb=1393400 elapsed_s=113.383
=== env_elim_off_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p521_env_elim_off_timing/emitted.tactic bytes=913336 sha256=95c2ae006c38d3e43eefcfaeb6c7ef5c28091a2e30e233ff47c529a98cda5b3f
===CLOSED===
cap.sh: group=3435 rc=0 sampled_group_peak_rss_kb=340296 max_process_vmhwm_kb=340296 elapsed_s=69.819
CAPTURE_TIMING real_s=114.605 user_s=113.536 sys_s=1.231
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1414092 max_process_vmhwm_kb=1393364 elapsed_s=114.614
=== leg_elim_off_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p521_leg_elim_off_timing/emitted.tactic bytes=913336 sha256=95c2ae006c38d3e43eefcfaeb6c7ef5c28091a2e30e233ff47c529a98cda5b3f
===CLOSED===
cap.sh: group=3315 rc=0 sampled_group_peak_rss_kb=354580 max_process_vmhwm_kb=354580 elapsed_s=68.052
CAPTURE_TIMING real_s=111.260 user_s=110.894 sys_s=1.037
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1489232 max_process_vmhwm_kb=1393436 elapsed_s=111.269
=== env_elim_on_cm_off_timing
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p521_env_elim_on_cm_off_timing/emitted.tactic bytes=913336 sha256=95c2ae006c38d3e43eefcfaeb6c7ef5c28091a2e30e233ff47c529a98cda5b3f
===CLOSED===
cap.sh: group=3311 rc=0 sampled_group_peak_rss_kb=348292 max_process_vmhwm_kb=348292 elapsed_s=66.503
CAPTURE_TIMING real_s=109.667 user_s=109.091 sys_s=1.010
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1414568 max_process_vmhwm_kb=1394056 elapsed_s=109.676
```

| ordering | eq elim | emitted sha256 | verdict | inner elapsed s | outer wall s | outer CPU user/sys s | cert_calls | lp_calls | failed_obligations | LP pivots | elim rank/pivots sum |
|---|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| envelope | on | `95c2ae00…` | CLOSED | 70.941 | 114.306 | 112.352 / 1.195 | 380 | 387 | 55 | 26387 | 5514 |
| legacy | on | `95c2ae00…` | CLOSED | 68.636 | 113.374 | 110.609 / 1.277 | 302 | 304 | 60 | 20397 | 4455 |
| envelope | off | `95c2ae00…` | CLOSED | 69.819 | 114.605 | 113.536 / 1.231 | 380 | 387 | 55 | 37603 | 0 |
| legacy | off | `95c2ae00…` | CLOSED | 68.052 | 111.260 | 110.894 / 1.037 | 302 | 304 | 60 | 32958 | 0 |

Structured records (instrumented runs):

| config | records | certificate_found | rational_infeasible | base found / found_elim / infeasible / infeasible_elim | elim success / reduced_infeasible / other | cm checked/valid |
|---|---:|---:|---:|---|---|---:|
| env+on | 380 | 47 | 333 | 2 / 45 / 18 / 315 | 45 / 315 / 20 not_applicable | 340 / 340 |
| leg+on | 302 | 41 | 261 | 2 / 39 / 0 / 261 | 39 / 261 / 2 not_applicable | 263 / 263 |
| env+off | 380 | 47 | 333 | 47 / 0 / 333 / 0 | 0 / 0 / 360 disabled + 20 not_applicable | 340 / 340 |
| leg+off | 302 | 41 | 261 | 41 / 0 / 261 / 0 | 0 / 0 / 300 disabled + 2 not_applicable | 263 / 263 |

Verbatim representative key lines (full files
`p521_*_instr_console_key.txt`, `p521_*_instr_qlog_summary.txt`):

```
=== p521_env_elim_on_instr qlog summary
records=380
outcome:
     47 certificate_found
    333 rational_infeasible
lp_calls_sum=387
lp_pivots_sum=26387
elim_rank_sum=5514
cm_checked_sum=340
cm_valid_sum=340
=== p521_env_elim_on_instr console
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=24.317 candidates=48 candidate_attempts=41 failed_obligations=55 failed_obligation_cpu_s=12.539 bound_reuse=0 bound_fail_reuse=1 success_index=18 success_candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) success_strategy=add success_branches=neg,pos
CMR_GD_SUMMARY goal_queries=122 prop_proven=4 reduced_support=2 fallback=10 unsupported=0 prop_inconclusive=118 refused=106 budget=2 equality_splits=55 prem_before_sum=34223 prem_before_max=293 prem_reduced_calls=277 prem_reduced_sum=9019 prem_reduced_max=64 prem_full_calls=116 prem_full_sum=32510 prem_full_max=289 solver_actual_sum=41529 solver_actual_max=289 rows_sum=4978 extra_sum=6007 bounds_sum=23252 prop_calls=241 prop_support_sum=54 prop_support_max=24 cert_calls=380 cert_eq=5681 cert_ineq=36092 cert_atoms=16127 cert_rows=16507 cert_cols=47834 lp_calls=387 lp_rows=10941 lp_cols=37169 prop_seconds=0.544041 select_seconds=0.917540 solver_seconds=21.563869 q_seconds=23.469649 total_seconds=40.737094 allocated_bytes=128098736432
CMR_EQ_ELIM_SUMMARY attempts=360 ok=45 inconsistent=0 fallback=315 cache_hits=239 pivots=5514 rank_sum=5514 dependent_sum=167 fillin_sum=27937 max_coeff_chars=311 elim_seconds=0.170309 replay_seconds=0.003606
=== p521_leg_elim_on_instr qlog summary
records=302
outcome:
     41 certificate_found
    261 rational_infeasible
lp_calls_sum=304
lp_pivots_sum=20397
elim_rank_sum=4455
cm_checked_sum=263
cm_valid_sum=263
CMR_DBG QUOT_SUMMARY close=QUOTIENT_STRATEGY_CLOSE elapsed_s=17.940 candidates=48 candidate_attempts=16 failed_obligations=60 failed_obligation_cpu_s=6.391 bound_reuse=1 bound_fail_reuse=30 success_index=17 success_candidate=&(val (word_subword (word_join sum_s38 sum_s36) (9,64))) success_strategy=sub success_branches=sub_lt,sub_ge
CMR_EQ_ELIM_SUMMARY attempts=300 ok=39 inconsistent=0 fallback=261 cache_hits=215 pivots=4455 rank_sum=4455 dependent_sum=106 fillin_sum=22397 max_coeff_chars=196 elim_seconds=0.131918 replay_seconds=0.004035
=== p521_env_elim_off_instr qlog summary
records=380
outcome:
     47 certificate_found
    333 rational_infeasible
lp_calls_sum=387
lp_pivots_sum=37603
elim_rank_sum=0
=== p521_leg_elim_off_instr qlog summary
records=302
outcome:
     41 certificate_found
    261 rational_infeasible
lp_calls_sum=304
lp_pivots_sum=32958
elim_rank_sum=0
```

Observation from the 2×2 tables (quoted values above): on P256 the measured
inner elapsed was lowest for envelope+equality-elimination-on (52.906 s) and
highest for legacy+equality-elimination-off (157.860 s); on P521 all four
configurations closed in 68.052–70.941 s inner with the same emitted tactic
SHA-256. Solver-call counts and pivots are configuration-dependent (for
example P256 LP pivots 34808 with envelope+on vs 334226 with legacy+off; P521
LP pivots 26387 vs 32958). Equality elimination skipped the full rational base
solve for every `base_outcome=infeasible_elim`/`found_elim` record (P256
env+on: 618 + 20 of 650 records; P521 env+on: 315 + 45 of 380 records; full
solver remained for 18 P521 `base_outcome=infeasible` records with no equality
elimination). All captures are single runs per configuration; no replicate
variance study was performed.

### 4.3 Countermodel on/off pair on the bounded ARM P521 branch workload

Same P521 target, default ordering/equality-elimination/goal-directed settings;
only `TEKMERION_CMR_COUNTERMODEL=off` differs in the off pair. Both closed with
identical emitted tactic SHA-256 `95c2ae00…` (bytes 913336).

| countermodel | inner elapsed s | outer wall s | outer CPU user/sys s | records | certificate_found | rational_infeasible | base outcome counts | lp_calls | LP pivots | elim rank sum | cm checked/valid |
|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|
| on (default) | 70.941 | 114.306 | 112.352 / 1.195 | 380 | 47 | 333 | 2/45/18/315 | 387 | 26387 | 5514 | 340 / 340 |
| off | 66.503 | 109.667 | 109.091 / 1.010 | 380 | 47 | 333 | 2/45/18/315 | 387 | 26387 | 5514 | 0 / 0 |

Verbatim off timing block (`p521_env_elim_on_cm_off_timing_capture.out`) and
verbatim off instrumented lines
(`p521_env_elim_on_cm_off_instr_console_key.txt` /
`p521_env_elim_on_cm_off_instr_qlog_summary.txt`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_149_3_p521_env_elim_on_cm_off_timing/emitted.tactic bytes=913336 sha256=95c2ae006c38d3e43eefcfaeb6c7ef5c28091a2e30e233ff47c529a98cda5b3f
===CLOSED===
cap.sh: group=3311 rc=0 sampled_group_peak_rss_kb=348292 max_process_vmhwm_kb=348292 elapsed_s=66.503
CAPTURE_TIMING real_s=109.667 user_s=109.091 sys_s=1.010
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1414568 max_process_vmhwm_kb=1394056 elapsed_s=109.676
=== off instr qlog summary
records=380
outcome:
     47 certificate_found
    333 rational_infeasible
base_outcome:
      2 found
     45 found_elim
     18 infeasible
    315 infeasible_elim
lp_calls_sum=387
lp_pivots_sum=26387
elim_rank_sum=5514
cm_checked_sum=0
cm_valid_sum=0
```

Honest reading: with countermodel off, 340 countermodel extractions/validations
were skipped (checked/valid 0 vs 340, all 340 valid when on), while every
outcome class, base outcome count, elimination status, LP call count, LP pivot
sum, elimination rank sum and the emitted tactic SHA-256 are identical. The
single-pair inner timing difference (70.941 s on vs 66.503 s off, -4.438 s) is
not separated from run-to-run variation by this design (there is one run per
arm and no replicate variance study), so no causal timing claim is made; the
decisive measured effect is the avoided validation work with unchanged
proofs. The records also quantify avoided full rational base solves from
equality elimination: P521 `base_outcome=infeasible_elim` = 315 and
`found_elim` = 45 (P256: 618 and 20), while 18 P521 `base_outcome=infeasible`
records had no equality elimination and therefore used the full rational
solve.

### 4.4 Premise relevance on actual slow ARM P521 branch obligations

The dedicated P521 capture ran with `TEKMERION_CMR_PREM_REL` enabled (default
configuration; bounded probe min 64 premises, max 128 obligations; inner
elapsed 94.343 s; outer wall 137.399 s, outer CPU 136.575 / 1.216 s; closed
with identical emitted tactic SHA-256 `95c2ae00…`).
It produced 122 probe records covering 13 obligation labels:
`cmr_q_none_r_ge` 40, `cmr_q_quiet` 43, `cmr_q_r_ge` 16, `cmr_q_none_r_lt` 4,
`cmr_q_pos` 4, `cmr_q_final_neg` 3, `cmr_q_final_pos` 3, `cmr_q_contra_neg` 2,
`cmr_q_contra_pos` 2, `cmr_q_neg` 2, `cmr_q_r_lt` 1, `cmr_q_wlt_neg` 1,
`cmr_q_wlt_pos` 1. Of these, 79 are non-quiet branch obligations and 61 are
the candidate-bound slow branch obligations (`cmr_q_none_r_ge`/`_r_lt`,
`cmr_q_r_ge`/`_r_lt`). The full probe log is
`research/receipts/t11_149_3_measurements/p521_premrel_prem_rel.jsonl` (valid
JSON, 280114 bytes), with aggregates in `p521_premrel_aggregate.txt`.

Verbatim aggregate outputs (`p521_premrel_aggregate.txt`):

```
--- all records
{
  "records": 122,
  "full": {
    "success": 16,
    "failure": 106,
    "cert_calls": 152,
    "lp_calls": 154,
    "pivots": 25920,
    "cpu_s": 20.87120599999999
  },
  "eqbounds": {
    "success": 13,
    "failure": 109,
    "cert_calls": 151,
    "lp_calls": 152,
    "pivots": 13279,
    "cpu_s": 4.949991000000001
  },
  "selected": {
    "success": 5,
    "failure": 113,
    "empty": 4,
    "cert_calls": 72,
    "lp_calls": 73,
    "pivots": 1453,
    "cpu_s": 0.3165919999999999
  }
}
--- non-quiet branch obligations (label != cmr_q_quiet)
{
  "records": 79,
  "full": {
    "success": 15,
    "failure": 64,
    "cert_calls": 87,
    "lp_calls": 89,
    "pivots": 15706,
    "cpu_s": 11.184188000000004
  },
  "eqbounds": {
    "success": 12,
    "failure": 67,
    "cert_calls": 86,
    "lp_calls": 87,
    "pivots": 7978,
    "cpu_s": 2.867293
  },
  "selected": {
    "success": 4,
    "failure": 71,
    "empty": 4,
    "cert_calls": 72,
    "lp_calls": 73,
    "pivots": 1453,
    "cpu_s": 0.2981039999999999
  }
}
--- crosstab full vs eqbounds vs selected
    106 false	false	false
      3 true	false	false
      8 true	true	false
      5 true	true	true
--- slow candidate-bound branch obligations (labels cmr_q_none_r_ge, cmr_q_none_r_lt, cmr_q_r_ge, cmr_q_r_lt)
{
  "records": 61,
  "full": {
    "success": 7,
    "failure": 54,
    "cert_calls": 61,
    "lp_calls": 63,
    "pivots": 10862,
    "cpu_s": 7.538325
  },
  "eqbounds": {
    "success": 7,
    "failure": 54,
    "cert_calls": 61,
    "lp_calls": 62,
    "pivots": 5661,
    "cpu_s": 2.0238730000000005
  },
  "selected": {
    "success": 1,
    "failure": 60,
    "empty": 0,
    "cert_calls": 61,
    "lp_calls": 62,
    "pivots": 1293,
    "cpu_s": 0.201573
  }
}
```

| population | bundle | success / failure / empty | cert_calls | lp_calls | pivots | CPU s |
|---|---|---:|---:|---:|---:|---:|
| all 122 | full | 16 / 106 / 0 | 152 | 154 | 25920 | 20.871 |
| all 122 | eqbounds | 13 / 109 / 0 | 151 | 152 | 13279 | 4.950 |
| all 122 | selected | 5 / 113 / 4 | 72 | 73 | 1453 | 0.317 |
| 79 non-quiet branch | full | 15 / 64 / 0 | 87 | 89 | 15706 | 11.184 |
| 79 non-quiet branch | eqbounds | 12 / 67 / 0 | 86 | 87 | 7978 | 2.867 |
| 79 non-quiet branch | selected | 4 / 71 / 4 | 72 | 73 | 1453 | 0.298 |
| 61 slow candidate-bound branch | full | 7 / 54 / 0 | 61 | 63 | 10862 | 7.538 |
| 61 slow candidate-bound branch | eqbounds | 7 / 54 / 0 | 61 | 62 | 5661 | 2.024 |
| 61 slow candidate-bound branch | selected | 1 / 60 / 0 | 61 | 62 | 1293 | 0.202 |

Reading: removing extra facts (`eqbounds`) never turned a full-bundle failure
into a success and preserved 13/16 (all) and 7/7 (slow candidate-bound) full
successes, while cutting pivots (25920→13279 overall; 10862→5661 slow
candidate-bound) and CPU time (20.871→4.950 s; 7.538→2.024 s). The
dependency-selected bundle after equality elimination was much cheaper
(1453 pivots, 0.317 s overall) but lost full-bundle successes (5 successes vs
16; crosstab: 11 full-success cases failed under `selected`, 3 under
`eqbounds`, and 0 cases succeeded with fewer premises while the full bundle
failed). Exactly as required, the production path retains the full-premise
fallback (`"production_full_fallback":true` in each probe record), so these
reduced-bundle failures are not evidence of non-entailment in the complete
context; the probe is diagnostic only and every production proof still
replays through the exact kernel checker.

## 5. Limitations and boundaries

- Only permitted ARM CMUL development targets (P256 and P521) were captured.
  The x86 `cmul_p521_alt` control was not run as part of this 2×2; no official
  evaluator, admission, sealed/reserve/spent target, or refreeze was involved.
- Timing runs are single-shot per configuration. Inner elapsed is the inner
  `capture.exe` wall time; outer wall and CPU are the whole capture
  (`emit` + manifests + compile + run). No per-proof phase CPU measurement was
  available; the countermodel on/off inner difference is not separable from
  run-to-run variance by this design.
- Instrumented runs (debug + statistics + structured query records) were run
  separately from the timing runs, as required; their console/querylog
  overhead is not part of the timing numbers. Raw querylogs (10–28 MB each)
  and debug consoles remain in the git-ignored `.bench/t11_149_3_*` workdirs;
  committed evidence consists of capture outputs, console key lines, querylog
  summaries (and the 7.4 KB selftest querylog sample), all below the 8 MB
  evidence limit.
- The premise-relevance probe is bounded (≥64 premises, ≤128 records per
  process) and diagnostic; its reduced bundles are not production decisions
  and a reduced-bundle failure establishes nothing about the complete context.
  The 122 P521 records include 43 quiet-pass and 79 non-quiet branch
  obligations (61 candidate-bound slow obligations); this is a bounded sample,
  not an exhaustive census of all obligations.
- `TEKMERION_CMR_COUNTERMODEL=off` only skips diagnostic dual
  extraction/validation; it does not change infeasibility classification,
  multipliers or proof terms (verified by identical outcomes, LP calls, pivots
  and emitted tactic SHA-256).
- All existing T11.146–T11.149 selftests and the shared WS sampler block in
  `tools/bridge_fwd_mont.ml` remain unchanged and passing; the bridge edit was
  confined to `tools/bridge_cmul.ml` and new `tests/t11_149_3_*` files.
