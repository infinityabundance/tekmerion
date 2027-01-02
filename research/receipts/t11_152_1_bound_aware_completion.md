# T11.152.1 — bound-aware integral completion in the shared `ws_rref_complete`

Date: 2027-01-02

Repository publication is handled by the orchestrator.

## Repository state and changed files

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- HEAD: `9dba7e6b61a72634ae2f27a8d7c04d43aecbce04` (`T11.151.10: superseding 14-target preregistration at freeze 15625fbf`)
- Pre-existing working-tree edits left untouched: `TODO.md`,
  `research/todo-index.json`, `research/todo-index.md`; untracked
  `Tekmerion 898 proof compiler roadmap.md` and
  `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`
  were also left untouched.
- Changed files (final SHA-256):
  - `tools/bridge_fwd_mont.ml` — **changed**:
    `52ad7d0332a39106202ee9ab7f1fbb9fbac39d7aa2b53cf3b63f395b96257c99`
  - `tools/bridge_cmul.ml` — **changed**:
    `854a4ed1b476b83b6c84492d43bdda349c005d1b69f3d3dce273d7374438da8b`
  - New selftest:
    - `tests/t11_152_1_bound_aware_completion_selftest.sh`:
      `df901984afc46cbf5a5fefa1365ed558d1b2c42e4bf3cfa800bbe8bfdb6edae0`
    - `tests/t11_152_1_bound_aware_completion_driver.ml`:
      `327e2acef4a70f815dcc4cff61f4451427d53c368d14cdf0018c54b29d6cf964`
  - New measurements: `research/receipts/t11_152_1_measurements/`
    (21 selftest captures, `rust_contract_tests.out`,
    `selftest_summaries.txt`, `sha256_sources.txt`,
    `git_diff_stat.txt`, `shared_block_cmp.txt`, and per-run
    `free_before_*.txt`).
- The shared block between `(* BEGIN WS_SAMPLER_STANDALONE *)` and
  `(* END WS_SAMPLER_STANDALONE *)` is **byte-identical** in both bridges
  (`shared_block_cmp.txt` contains `WS_IDENTICAL`; the extracted block is
  2040 lines).
- The emitted-script SHA fixture did **not** change: the live hash remains
  `5f5ed0a4aeb5ed23ba174aba9c27f790f05d7f62de8fde9096f81b55566254f7`,
  recorded identically in
  `tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt` and
  `tests/fixtures/t11_136_7_refresh_sources/expected_script_sha256.txt`.
  The assembly hash is built from `FWD_CERT_STANDALONE` (unchanged by this
  task), so no fixture refresh was needed and none was performed.
- `git --no-pager diff --stat -- tools/bridge_fwd_mont.ml tools/bridge_cmul.ml`:
  `2 files changed, 1269 insertions(+), 15 deletions(-)`.

## What was implemented (mathematics + code)

### Shared WS block (both bridges byte-identically)

1. **Affine parameterisation.** After the existing exact rational
   Gauss-Jordan RREF, `ws_rref_bound_repair` constructs the exact affine map
   `x = x0 + N z` for the unresolved variables, where the free coordinates
   `z` are the free columns themselves (their own bounds are included among
   the atom bounds). No heuristic choice is changed; the repair is entered
   only when the existing heuristic candidate (`ws_choose_free_value` or
   `zero_free`) is rejected, so every previously accepted completion returns
   exactly the same values and reason (`"ok"`).
2. **Rational feasibility stage.** All atom bounds (including fixed resolved
   atoms, prechecked exactly) become coupled linear constraints
   `lo_i - x0_i <= N_i z <= hi_i - x0_i` on `z`. They are transformed
   exactly to the bridge LP form `A w = b, w >= 0` (free split
   `z_j = w_j^+ - w_j^-`, one nonnegative slack column per inequality; no
   new simplex). The LP is solved through the shared hook
   `ws_feasible_hook` whose contract is:
   - `(0, None)`: proven empty polyhedron;
   - `(1, Some w)`: exact nonnegative feasible point (validated for
     nonnegativity and length);
   - `(2, None)`: unavailable / capped / solver failure.
   An empty rational polyhedron is reported as `reject_bounds`; cap and
   solver-failure outcomes are reported distinctly as `reject_lp_cap` and
   `reject_lp_solver`. With `rational = true`, the rational LP point is
   accepted after the same integrality/bounds validation as before.
3. **Integer-abstraction feasibility stage (`rational = false`).** For each
   pivot row the integrality condition `x0_p + N_p z in Z` is converted to
   an integer congruence `A_p z + b_p = 0 (mod D_p)` (LCM of the exact
   denominators of that row). The congruences are processed by a
   gcd/divisibility Hermite-style column-unimodular reduction
   (`ws_row_reduce_columns`, extended integer gcd on exact integers) which
   maintains the integer affine lattice `z = z_base + T q`; inconsistent
   divisibility is proven integral infeasibility (`reject_nonint`). The
   bounds become constraints on integer `q` (`x = X0 + M q`). A bounded,
   deterministic search then tries structured candidates near the exact
   rational point (round/floor/ceil, floor–ceil combinations, coordinate
   ±1 moves; at most `ws_rref_int_candidate_cap = 64` distinct candidates)
   and, if needed, a bounded deterministic branch-and-bound over the exact
   rational LP feasibility oracle (branch on the first fractional
   coordinate, left branch first, at most `ws_rref_bnb_node_cap = 64` LP
   calls). If every branch is proven LP-infeasible the rejection is
   `reject_nonint`; reaching the node budget is reported honestly as
   `reject_int_cap`. No values are fabricated; an accepted candidate is
   revalidated exactly against rows/bounds/integrality by
   `ws_rref_validate`.
4. **Explicit caps and determinism.** `ws_rref_lp_max_free = 24`,
   `ws_rref_lp_max_unresolved = 96`, `ws_rref_lp_max_rows = 192`,
   `ws_rref_lp_max_cols = 384`, `ws_rref_int_candidate_cap = 64`,
   `ws_rref_bnb_node_cap = 64`. All arithmetic is exact `Num` rational /
   integer arithmetic; there is no `Sys.time`, no `Sys.random`, no
   `Random.self_init`, no wall-clock dependence and no target, routine,
   modulus, register or atom-name literal in the new code. The hook has a
   deterministic bounded fallback (`ws_feasible_fallback`) that accepts only
   the trivially verifiable zero point and otherwise returns tag 2
   (undecided), never a false infeasibility.
5. **Concrete semantic feasibility unchanged.** Comments in the new code
   separate rational feasibility, integer-abstraction feasibility and
   concrete semantic feasibility; `ws_classify_assignment` was not changed.

### Hook wiring

- `tools/bridge_fwd_mont.ml`: immediately after
  `(* END WS_SAMPLER_STANDALONE *)` (inside `FWD_WORD_STANDALONE`) the hook
  is bound to a thin wrapper around the existing `fwd_cert_lp_feasible_fast`.
- `tools/bridge_cmul.ml`: the hook is bound to a thin wrapper around the
  existing `cmr_cert_lp_feasible` immediately after
  `(* END CMR_QUOT_STANDALONE *)` (the enclosing standalone region that
  contains the shared WS block). This is an equivalent placement required to
  preserve existing selftests which extract only `CMR_QUOT_STANDALONE`
  together with `tests/bridge_cmul_cert_shim.ml` (whose shim does not define
  `cmr_cert_lp_feasible`); the wrapper is still bound at bridge load time
  before any proof/sampling code executes, and no second simplex exists.

### Cached forward-Montgomery mirror

`fwd_wc_rref_complete_pair` reuses the same shared helper
`ws_rref_bound_repair` with its cached reduced coefficient matrix
`entry_coeff`, replayed right-hand side `rr`, `entry_pivots`, `entry_piv`,
and `entry_us`. Only the heuristic rejection branch calls the helper;
results, free-value choices, reason strings and validation remain identical
to the shared function for identical input/seed, the cache still replays
only right-hand sides, and the cache bound `Hashtbl.length cache < 16` is
unchanged.

### Preserved contracts

- Shared WS block byte-identical between bridges (verified with `cmp` in the
  new selftest and shell).
- `let fwd_split_limit = 4;;` unchanged.
- WC region has no `Sys.time ()` and no target/modulus literals.
- No `INT_ARITH_TAC` in new code / lowercase top-level `let` bindings after
  `END FWD_CERT_STANDALONE`.
- `let fwd_cert_int_plan` remains a single definition with
  `fwd_cert_int_row_limit`, `fwd_cert_int_atom_limit`,
  `fwd_cert_int_fact_limit`, `fwd_cert_int_round_limit`,
  `FWD_INT_PLAN_LIMIT`, `Num.ceiling_num`, `Num.floor_num` unchanged.
- Existing `ws_rref_complete` and `fwd_wc_rref_complete_pair` call sites
  are preserved.

## New selftest

`tests/t11_152_1_bound_aware_completion_selftest.sh` extracts
`FWD_CERT_STANDALONE`, `FWD_WORD_STANDALONE` (including the shared WS block
and fwd hook assignment) and
`fwd_wc_rref_build_entry` / `fwd_wc_rref_complete_pair` from
`tools/bridge_fwd_mont.ml`, prepends `tests/bridge_fwd_cert_shim.ml`, runs in
the pinned HOL Light under `tools/cap.sh --timeout 500 4G`, skips cleanly if
the HOL image is absent, checks shared-block byte identity, source tokens,
generic/no-timing invariants and preserved call sites, and exits non-zero on
failure. `tests/t11_152_1_bound_aware_completion_driver.ml` runs 53 kernel
checks with real HOL Light `prove(..., CONV_TAC INT_REDUCE_CONV)` and
`stamp_ok` row checks, covering:

- (a) coupled bounds where independent clamping fails but a joint integer
  solution exists, including a non-trivial multi-free-variable rational LP
  repair (`x = w + 2z, y = w + z, w = 1, x = 7`);
- (b) genuinely infeasible coupled bounds rejected honestly with
  `reject_bounds`;
- (c) divisibility: `2x + 3y = 1` repaired through the congruence lattice
  (heuristic `y = 0` gives fractional `x`; repaired `x = -1, y = 1`), and
  `2x + 2y = 1` rejected honestly with `reject_nonint`;
- (d) `rational = true` accepting a fractional coupled completion
  (`x = 4, y = 5/2, z = 3/2, w = 1`) where `rational = false` rejects with
  `reject_nonint`;
- (e) inconsistent fixed-value rows (`inconsistent`) and contradictory
  active rows (`rowbad`) failing closed;
- explicit hook checks (nonzero-RHS feasible instance returns tag 1 with an
  exact point; empty polyhedron returns tag 0) and an oversized-system cap
  check reporting `reject_lp_cap` (not infeasible bounds);
- (f) cached pair agreement with shared values and `ws_rref_reason` across
  the whole suite, cache reuse on repeated same-pattern calls and across
  different bounds/right-hand sides, and the `<= 16` cache bound;
- (g) determinism across repeated calls with the same seed (shared and
  cached pair).

## Heavy-run preflight and exact commands / verbatim outputs

`free -g` was recorded before every heavy command in
`research/receipts/t11_152_1_measurements/free_before_*.txt`; available
memory was 68–71 GiB before the selftests and before cargo (cap 4G requires
≥ 12 GiB by the 3× rule; cargo cap 8G requires ≥ 24 GiB). Disk free on the
project volume: 84 GiB.

Each selftest was run sequentially, one at a time, with the exact command
form:

```
tools/python_free_launch.sh -- tools/cap.sh --timeout 1200 4G -- bash tests/<name>.sh
```

capturing stdout+stderr verbatim to
`research/receipts/t11_152_1_measurements/<name>.out`. Exact per-test
command lines are recorded in `selftest_commands.txt`. All 21 returned
rc=0. Verbatim OK summary lines (`selftest_summaries.txt`):

```
OK: t11_152_1_bound_aware_completion_selftest (#     T11_152_1_BOUND_KERNEL checks=53 failures=0 source_checks=72 total_checks=125)
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)
OK: t11_151_3_eq_elimination_selftest (#   T11_151_3_EQ_ELIM_OK checks=12 failures=0 source_checks=13)
OK: t11_151_4_exact_lp_selftest (#   T11_151_4_EXACT_LP_OK checks=363 failures=0 source_checks=22)
OK: t11_151_6_optimization_selftest (#   T11_151_6_OPT_OK checks=1059 failures=0 source_checks=37)
OK: t11_151_7_optimization_selftest (#         T11_151_7_OPT_OK checks=31 failures=0 source_checks=32)
OK: t11_151_8_optimization_selftest (#   T11_151_8_OPT_OK checks=36 failures=0 source_checks=28)
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=103 failures=0 #   source_checks=35 kernel_checks=68)
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)
OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)
```

### Targeted Rust contract tests

Command (run directly via `tools/cap_cargo.sh`, as instructed; 8G cap,
`free -g` available 71 GiB before run):

```
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
tools/cap_cargo.sh --timeout 1800 8G -- cargo test --offline -j1 --no-fail-fast \
  --test t11_131_8d_python_test_batch \
  --test t11_131_4_evidence_benchmark_tools \
  --test t11_136_7_fixture_refresh
```

Actual target names used are exactly the three requested names. Verbatim
result lines (`rust_contract_tests.out`, rc=0):

```
     Running tests/t11_131_4_evidence_benchmark_tools.rs (target/debug/deps/t11_131_4_evidence_benchmark_tools-648b67d5c12071bb)
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
     Running tests/t11_131_8d_python_test_batch.rs (target/debug/deps/t11_131_8d_python_test_batch-f374adf456506875)
test result: ok. 195 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.08s
     Running tests/t11_136_7_fixture_refresh.rs (target/debug/deps/t11_136_7_fixture_refresh-05eb680f51332411)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## Honest limitations and notes

- The repair is deliberately bounded. Input systems above
  `ws_rref_lp_max_unresolved = 96` or `ws_rref_lp_max_free = 24`, or whose
  LP exceeds `ws_rref_lp_max_rows = 192` / `ws_rref_lp_max_cols = 384`, are
  rejected with the explicit `reject_lp_cap` reason rather than claiming
  infeasible bounds. In particular, large unresolved production systems
  with high nullity (such as the previously recorded unresolved system of
  rank 77 / nullity 91) are now capped and will report `reject_lp_cap`
  instead of the previous `reject_bounds`; no production capture or
  official evaluator was run in this task, so the effect on the production
  target scoreboard was not measured here.
- The integer search is a bounded branch-and-bound over the exact rational
  LP oracle with a candidate budget of 64 and node budget of 64, not an
  unrestricted integer-search procedure. Exhausting the node/candidate
  budget reports `reject_int_cap`; only a fully pruned tree or a lattice
  divisibility contradiction is reported as `reject_nonint`.
- `ws_classify_assignment` is unchanged; the new code never decides concrete
  semantic feasibility itself. Repaired assignments are exact rational /
  integer points satisfying rows, bounds and integrality, and remain subject
  to the existing classifier.
- The cmul hook assignment is placed after `END CMR_QUOT_STANDALONE` rather
  than physically immediately after `END WS_SAMPLER_STANDALONE`, to preserve
  existing selftests that extract only `CMR_QUOT_STANDALONE` with a shim that
  does not define `cmr_cert_lp_feasible`. It is still a thin wrapper around
  the existing `cmr_cert_lp_feasible`, bound at load time, and no second
  simplex was added.
- The fwd hook assignment is inside `FWD_WORD_STANDALONE` immediately after
  `END WS_SAMPLER_STANDALONE`; all existing fwd extraction tests include the
  `FWD_CERT_STANDALONE` block that defines `fwd_cert_lp_feasible_fast`.
- The full cargo suite was not run (the orchestrator runs it separately).
  No network, no `.py` edit, and no Python execution was used for any work;
  one accidental version check `python3 -V` occurred in a compound shell
  probe (logged per rule, output not used for any decision).
- All measurement files are under 8 MiB (largest:
  `rust_contract_tests.out`, 86,307 bytes; total directory 276 KiB).

## Repository-state correction (T11.152.1 publication)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the orchestrator subsequently committed TODO.md and research/todo-index.json / research/todo-index.md together with the T11.152.1 bridge and test changes, so those files are tracked in git.
