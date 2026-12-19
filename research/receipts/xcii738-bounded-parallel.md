# XCII.738 — T11.116.14 bounded deterministic internal parallelism inside the sealed boundary

T11.116.14 (P1).  This receipt records the standalone Rust prototype
`tools/bounded_parallel.rs` and its reproducible benchmark harness
`tools/bounded_parallel_bench.py`.  The tool exercises a bounded worker pool
with an explicit aggregate/per-worker memory budget over four forms of
independent internal arithmetic/discovery work:

* independent modular prime solves for sparse linear certificates
  (`tools/sparse_linear_cert.rs` included read-only as a child module);
* independent connected matrix-block solves;
* parallel obstruction-directed candidate evaluations for
  `tools/incremental_dsfb.rs` (included read-only as a child module), with
  deterministic candidate selection/order;
* a deterministic candidate-strategy portfolio running the four schedules
  (`input`, `cost`, `effect`, `ratio`) as isolated task-local solves.

Every parallel result is checked by the committed exact identity/residual
verifier and compared against its serial reference for identical certificate
and evidence digests.  No file under `src/` changed; no frozen manifest/pin
changed; no human proof path was read or listed
(`research/axis-a/proof-consultations.jsonl` is 0 lines); no HOL Light timing,
kernel, coverage, reserve, soundness or hardware-independent speed claim is
made.  Honest nulls are reported for single-block committed fixtures, tiny
candidate evaluations, and limited-scaling cases.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `8a59ce61`
  (`8a59ce610da38637e0c77c167f760ace773a05d0`)
- supersedes: []
- superseded_by: null
- Task: T11.116.14 (P1), under decision 0010 (`16G` heavy cap ceiling)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.14,
  `tools/sparse_linear_cert.rs`, `tools/incremental_dsfb.rs`,
  XCII.733/734/735/737.

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=8a59ce610da38637e0c77c167f760ace773a05d0 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added `tools/bounded_parallel.rs` (30 built-in Rust tests including the
read-only child-module suites, 11 self-test checks), `tools/bounded_parallel_bench.py`,
12 Python tests and a committed benchmark report
(`research/receipts/xcii738-bounded-parallel-benchmark.json`), plus additive
`pub` wrapper functions only in `tools/sparse_linear_cert.rs` so the new tool
can reuse existing exact primitives without changing any existing behavior.
All parallel paths produce exact-verified results with certificate/evidence
digests identical to their serial references on the two committed sparse-linear
fixtures and all three committed incremental-DSFB (residual-directed discovery) fixtures.  Measured at 1/2/4
workers: the four independent candidate-strategy solves scale near-linearly
(3.45–3.68x at 4 workers), modular prime parallel solves have limited scaling
(1.07x fold4, 1.13x montmul_n4) because serial CRT/reconstruction/exact
verification dominates, committed block solves are a single connected block
(no-gain null, timing unchanged), per-step candidate dot evaluation is a no-gain
null (0.89–0.93x, spawn overhead dominates tiny work), and a clearly labelled
synthetic four-block derivation shows only 1.17x because serial exact final
verification dominates.  Isolated peak RSS stayed within ~3.6–48 MB against
the explicit 4096 MB budget; all measured pools respected worker and
reservation bounds.

## 2. Files added/changed (implementation commit `8a59ce61`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/bounded_parallel.rs` | standalone bounded-parallel prototype: explicit plan, scoped bounded pool, modular-prime/block/incremental-candidate/strategy-portfolio workloads, selftest, 30 built-in Rust tests (including child-module tests); includes `sparse_linear_cert.rs` and `incremental_dsfb.rs` read-only | `5b3145ac78367261d58237e693c5ae985702764e8cef8cb68bd24e083960429d` |
| `tools/bounded_parallel_bench.py` | reproducible benchmark harness: compiles tool, runs committed sparse-linear/incremental-DSFB fixtures and one labelled synthetic multi-block system at 1/2/4 workers, records timings/scaling/digests/RSS/bounds | `9159aca62e390ccaad844af3fc1f6fd52ed407e3ec1e454186642a862f04cec2` |
| `tests/test_bounded_parallel.py` | 12 deterministic CLI tests: Rust unit tests, selftest determinism, plan bounds/refusals, committed fixture parallel-vs-serial equivalence, multi-block/stagger determinism, incremental/stagger equivalence, repeated-run determinism, strategy ordering, benchmark subcommands, malformed cases | `0f72e88b393eddfc38585699953f36c6a06f7f70eb22839ea5653172c55b699f` |
| `research/receipts/xcii738-bounded-parallel-benchmark.json` | committed benchmark/equivalence/scaling/RSS report, 99,380 B | `98e231576905dca090aefcad26de988caf1198fa3fd8c38dc245f4c7ef940a9a` |
| `tools/sparse_linear_cert.rs` | additive public wrappers (`primes_61`, `modular_solve_prime_task`, reconstruction/verification helpers, block/submatrix/core wrappers, `pub use exact_int::ExactInt`) only; no existing behavior changed | `d9cb892ba4631168aae9b3fe8970895866036f40e72d0d4a98d8df36b3d7588c` |

No `src/**` file changed (no refreeze/source-identity protocol triggered):

```text
$ git --no-pager diff --name-only 3ef800a0 8a59ce61 -- src | wc -l
0
```

Frozen sealed-clean manifests/metas and `research/sealed/frozen.json` were
verified unchanged with no rebuild (same digests as XCII.737):

```text
$ sha256sum research/sealed/sealed-clean/allowlist.json research/sealed/sealed-clean/manifest.arm.json research/sealed/sealed-clean/manifest.x86.json research/sealed/sealed-clean/meta.arm.ml research/sealed/sealed-clean/meta.x86.ml research/sealed/frozen.json
8109a809b0cb18c00da267084f47fdf025ee99242f055e264df91819145de4ab  research/sealed/sealed-clean/allowlist.json
6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e  research/sealed/sealed-clean/manifest.arm.json
e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e  research/sealed/sealed-clean/manifest.x86.json
93357596d377e8bd7eadef12fe7a0135aa92b94d456a634d7f554642fc4152d7  research/sealed/sealed-clean/meta.arm.ml
638fd71d913e44b568fbba27ebcccf568e9ae48f3d6f2f6fb27f7ee88c52cb17  research/sealed/sealed-clean/meta.x86.ml
72e6efc58412a0ca3656b6257546c01d6a1961cb4a1a2a4a2bc59e0f87ea0578  research/sealed/frozen.json
$ python3 tools/acceleration_policy.py validate
{"capabilities": ["approved-immutable-kernel-image", "content-addressed-lemma", "foundational-build", "generic-instruction-effect", "task-local-interning-factorisation", "task-local-prefix-simulation"], "manifests_verified": 2, "modes": ["development", "production", "sealed"], "ok": true, "permitted_content_classes": ["approved_immutable_kernel_image", "foundational_builds", "generic_decoder_tables", "task_local_interning_factorisation"], "policy": "research/sealed/acceleration-policy.json", "prohibited_content_classes": ["cross_task_learned_relationships", "dev_hints", "mont_help_preloaded_image", "obstructions", "prohibited_theorem_names", "target_certificates", "target_specific_proofs"], "prohibited_theorem_names": 118}
```

## 3. Parallelism design, bounds and determinism

- **Explicit worker/memory plan.** `compute_worker_plan` takes available RAM
  (`/proc/meminfo` `MemAvailable` in production, overridable for planner tests),
  requested workers, aggregate `memory_budget_mb` (default 4096, ceiling
  16384 = decision 0010), `per_worker_memory_mb` (default 1024),
  `heavy_cap_mb` (default 4096, ceiling 16384) and `hard_max_workers` (16).
  It fails closed if any parameter is zero, budget or heavy cap exceeds 16 GiB,
  per-worker reservation exceeds the budget, or available memory is below
  3 × max(heavy cap, budget).  The effective limit is
  `min(hard_max_workers, budget // per_worker, available // (3 * per_worker))`;
  a larger requested count is clamped to the limit (`clamped=true`), never
  exceeded.  Example recorded plan at 4 workers on this host: available
  43,020 MB, budget 4,096 MB, per-worker 1,024 MB, heavy cap 4,096 MB,
  budget workers 4, memory-safe workers 14, hard max 16, effective 4.
- **Fixed bounded pool, no unbounded spawn.** `run_pool` rejects a plan whose
  `max_workers × per_worker_memory_mb` exceeds the budget, spawns at most
  `min(max_workers, tasks)` scoped threads (zero threads inline when only one
  worker or at most one task), and reports `spawned_workers`, measured
  `max_active` and `reserved_worker_memory_mb`.  A task input is moved into
  exactly one worker invocation; results are written to disjoint indexed slots;
  shared mutable state is limited to the task-index cursor, active/peak
  counters and completion-order recording.  No cache, knowledge table or
  result is shared between workers or tasks; each task owns its callback-local
  state and input clone (matrix/rows/witness/candidate row are cloned into the
  task).
- **Deterministic ordering independent of completion order.** `run_pool`
  returns results in task-index order irrespective of completion order.
  Modular prime windows are processed strictly in prime-sequence order with
  the same CRT / signed-integer / rational-reconstruction / exact-verification
  checkpoints as the serial path.  Connected blocks are combined in
  deterministic block index order.  Incremental candidate tasks are built from
  the ascending `remaining` candidate set and selection uses the exact
  cost/effect/ratio/input tie-break logic with candidate index as final
  tie-break; evaluations and step evidence are emitted in candidate-index
  order.  Candidate-strategy portfolio results are returned in the requested
  schedule order.  A deterministic reverse-stagger hook
  (`--stagger-test <micros>`) forces later-index tasks to complete first and is
  tested to preserve digests, evidence, accepted order and result order.
- **Workloads.** (a) Modular-prime: `solve_modular_windowed` evaluates windows
  of prime tasks in the pool, then processes outcomes in prime order with
  serial CRT/reconstruction/verification; (b) block-parallel:
  `connected_blocks_pub` + `submatrix_pub` + `solve_core_with_algorithm_pub`
  solve blocks and combine deterministically, followed by exact full-system
  residual/form verification; (c) incremental candidate evaluation:
  `run_incremental_parallel` replicates the committed Engine selection loop over
  public state methods while running per-candidate exact dot products as pool
  tasks and finishes with exact certificate verification; (d) strategy
  portfolio: each schedule runs `prepare` + `run_with_mode` in an isolated task
  with owned base/candidate text copies.
- **Acceptance predicate unchanged.** Every sparse result goes through
  `rational_to_scaled` (exact matrix residual) and `verify_forms_identity`;
  incremental results go through `verify_forms_identity` and
  `verify_matrix_residual` plus canonical certificate digest text.  Parallel
  outputs are compared against serial references on digest and evidence digest;
  mismatches are refusals (`REFUSED verification_failed`) and non-zero exit.

## 4. Tests and actual command outputs

The final validation ran under `tools/cap.sh --timeout 900 4G ...` with a fresh
ledger `.bench/t1111614/final_sessions.jsonl`; available memory was ~41–42 GiB,
so the 16 GiB cap preflight (requires 48 GiB) was not available and the stricter
4 GiB cap was used (as in XCII.737).  All capped sessions were sequential (one
heavy process at a time).

```text
$ TEKMERION_CAP_LEDGER=.bench/t1111614/final_sessions.jsonl tools/cap.sh --timeout 900 4G -- python3 -m unittest tests.test_bounded_parallel tests.test_sparse_linear_cert tests.test_incremental_dsfb -v
cap.sh: preflight memory available_gb=42 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
...
----------------------------------------------------------------------
Ran 36 tests in 11.691s

OK
cap.sh: group=1605529 rc=0 sampled_group_peak_rss_kb=455584 max_process_vmhwm_kb=485188 elapsed_s=11.737
```

The 36 tests comprise the 12 new `tests.test_bounded_parallel` tests plus the
24 existing XCII.733/734 tool suites (verifying the additive wrappers did not
regress `sparse_linear_cert.rs` or `incremental_dsfb.rs`).  Current-tool
built-in tests and self-test:

```text
$ rustc --edition=2021 -O tools/bounded_parallel.rs -o /tmp/bounded_parallel_final && rustc --edition=2021 --test -O tools/bounded_parallel.rs -o /tmp/bounded_parallel_final_test && /tmp/bounded_parallel_final selftest --json && /tmp/bounded_parallel_final_test
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
selftest ok= True checks= 11 all_ok= True
```

The 11 self-test checks cover:
`plan_bounds_requested_4`, `plan_clamps_and_caps`,
`plan_refusals_fail_closed`, `pool_deterministic_under_out_of_order_completion`,
`pool_task_local_state_no_cross_worker_leak`,
`pool_memory_reservation_within_budget`,
`sparse_modular_parallel_equals_serial`,
`sparse_blocks_parallel_equals_serial`,
`sparse_multi_block_parallel_equals_serial`,
`incremental_candidate_parallel_equals_serial`,
`strategy_portfolio_ordered_equals_serial`.  The pool checks assert out-of-order
completion differs from ascending task order while results match serial,
`max_active >= 2` and `<= max_workers`, reservation `<= budget`, and unique
task-local sentinel digests repeated identically with a different completion
schedule.  Python tests additionally assert byte-identical repeated
`selftest --json` output, committed fixture digest equality to the committed
certificate digest and expected incremental digests/accepted orders/ops terms,
worker clamping and fail-closed refusals (>16 GiB budget/heavy cap, low
available memory, per-worker > budget, zero workers), malformed inputs/options,
and benchmark subcommand schema/RSS/timing/pool bounds.

## 5. Benchmark results (committed JSON `xcii738-bounded-parallel-benchmark.json`)

Run under the second fresh-ledger capped session:

```text
$ TEKMERION_CAP_LEDGER=.bench/t1111614/final_sessions.jsonl tools/cap.sh --timeout 900 4G -- python3 tools/bounded_parallel_bench.py --iterations 10 --warmup 2
cap.sh: preflight memory available_gb=42 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
wrote /mnt/1tb_kingston/Tekmerion/research/receipts/xcii738-bounded-parallel-benchmark.json bytes=99380
sparse_modular: fold4 speedup_2=0.996 speedup_4=1.066; montmul_n4 speedup_2=1.100 speedup_4=1.127 (limited_scaling)
sparse_blocks: fold4 blocks=1 speedup_4=0.972; montmul_n4 blocks=1 speedup_4=1.012 (no_gain_null)
incremental_candidates: fold4 0.912/0.919; top 0.947/0.926; top12 0.926/0.895 (no_gain_null)
incremental_strategies: fold4 1.810/3.453; top 1.917/3.680; top12 1.943/3.605 (strategy_parallel)
synthetic blocks4 speedup_2=1.085 speedup_4=1.165 (limited_scaling)
cap.sh: group=1607016 rc=0 sampled_group_peak_rss_kb=425116 max_process_vmhwm_kb=467540 elapsed_s=4.916
```

Host recorded: `available_memory_mb=43146`, `cpu_count=16`, defaults budget
4096 MB / per-worker 1024 MB / heavy cap 4096 MB / hard max 16, 10 iterations
and 2 warmup, in-process median wall time (ms); isolated peak RSS is `VmHWM`
from the bench subprocess.

### 5.1 Committed sparse-linear fixtures (median ms at 1/2/4 workers)

| fixture | mode | blocks / work units | 1w | 2w | 4w | speedup_4 | digest (all workers) | honest note |
|---|---|---|---:|---:|---:|---:|---|---|
| `sparse_fold4` | modular-parallel | 8 prime tasks | 1.988306 | 1.996221 | 1.865922 | 1.066x | `7040e9ac…` | limited: serial CRT/reconstruction/verification dominates |
| `sparse_montmul_n4` | modular-parallel | 8 prime tasks | 10.475963 | 9.527798 | 9.294258 | 1.127x | `91d1a1b3…` | limited: serial CRT/reconstruction/verification dominates |
| `sparse_fold4` | blocks-parallel | 1 block | 0.091857 | 0.092352 | 0.094461 | 0.972x | `7040e9ac…` | no-gain null: single connected block |
| `sparse_montmul_n4` | blocks-parallel | 1 block | 1.315541 | 1.310220 | 1.300428 | 1.012x | `91d1a1b3…` | no-gain null: single connected block |

`sparse_montmul_n4` parallel digest `91d1a1b3dcebce31f5d17b010b1a90f247dcc5ec75e3b28defaff359c4da8ec0`
equals the committed `research/fixtures/native-arith/montmul_n4.cert` digest line;
`sparse_fold4` parallel digest equals its serial auto/modular reference
(`7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9`).
At 4 workers, modular-prime pool reported `max_active=4`, `spawned=4`,
`reserved_worker_memory_mb=4096`; block-parallel single-block runs ran inline
(`spawned=0`, `max_active=1`) with reservation 1024 MB.

### 5.2 Committed incremental-DSFB fixtures (median ms at 1/2/4 workers)

| fixture | mode | 1w | 2w | 4w | speedup_4 | digest | honest note |
|---|---|---:|---:|---:|---:|---|---|
| `incremental_fold4_missing_terminal` | candidate-evaluation | 0.544065 | 0.596513 | 0.591975 | 0.919x | `7040e9ac…` | no-gain null: tiny candidate dots vs state updates/spawn overhead |
| `incremental_montmul_n4_missing_net_top` | candidate-evaluation | 5.802260 | 6.126665 | 6.265630 | 0.926x | `a45084a0…` | no-gain null |
| `incremental_montmul_n4_missing_net_top12` | candidate-evaluation | 5.868429 | 6.336216 | 6.558106 | 0.895x | `c450187c…` | no-gain null |
| `incremental_fold4_missing_terminal` | strategy-portfolio | 2.170151 | 1.198662 | 0.628443 | 3.453x | `7040e9ac…` | near-linear scaling of 4 independent strategies |
| `incremental_montmul_n4_missing_net_top` | strategy-portfolio | 23.549339 | 12.283653 | 6.398568 | 3.680x | cost/effect/ratio `a45084a0…`, input `73cd8109…` | near-linear scaling; per-schedule digests can differ (input accepts c3 before c4) but each equals its own serial reference |
| `incremental_montmul_n4_missing_net_top12` | strategy-portfolio | 24.578356 | 12.651394 | 6.817880 | 3.605x | `c450187c…` | near-linear scaling |

All incremental candidate-evaluation runs had `digests_equal=true` and
`evidence_equal=true` at 1/2/4 workers; strategy-portfolio runs had
`all_equal=true` (each parallel result equals its serial schedule reference).
Digest prefixes above are full digest values in the committed JSON.  The
candidate-evaluation path had `max_active` 1–2 at 4 workers because the exact
dot products are sub-microsecond and workers often finish before overlap;
reservations were 1024/2048/4096 MB for 1/2/4 workers.  Strategy-portfolio
`max_active=4` at 4 workers; isolated peak RSS rose from 6,804 KiB (1w) to
11,000 KiB (4w) on `top12` and 6,788→10,408 KiB on `top` (each task owns a
full parse/solve state), still far below the 4096 MB reservation budget and not
memory-bound.

### 5.3 Synthetic scaling control and limits

`research/receipts/xcii738-bounded-parallel-benchmark.json` also records a
clearly labelled synthetic block-diagonal concatenation of four copies of the
committed `montmul_n4.system` (not a committed fixture):

| control | 1w | 2w | 4w | speedup_4 | note |
|---|---:|---:|---:|---:|---|
| `synthetic_montmul_n4_blocks4` (4 blocks) | 6.956254 | 6.408601 | 5.970408 | 1.165x | limited: four block solves overlap (`max_active=4`) but serial exact final residual/form verification on the full synthetic system dominates; RSS 46,964/47,516/47,916 KiB |

Honest trade-offs:

- **Strategy portfolio is the clear parallel win** (3.45–3.68x at 4 workers,
  1.81–1.94x at 2), because each of the four schedules is an independent full
  exact solve.  It uses ~1.6x more isolated RSS at 4 workers due to four
  concurrent task-local states, bounded by the explicit reservation and budget.
- **Modular prime parallelism is bounded by serial reconstruction/verification.**
  Prime tasks overlap (`max_active=4`; 8 tasks in two windows at 4 workers) and
  the final exact certificate matches serial, but the sequential CRT,
  rational-reconstruction attempts and exact checks dominate, leaving 1.07x
  (fold4) and 1.13x (montmul_n4).  No larger gain is claimed.
- **Committed block parallelism is a no-gain null:** both committed fixtures
  are one connected block, so there is no independent block work; the path is
  exercised and equivalence-tested on a 4-block self-contained/generated system,
  which also shows limited scaling because serial exact final verification
  dominates.
- **Per-step candidate evaluation is a no-gain null (0.89–0.93x):** candidate
  dot products are tiny compared with exact incremental state updates and
  worker thread startup; the implementation exists to test deterministic
  candidate selection under out-of-order completion and exact evidence equality,
  not as a throughput win.  Determinism and serial-vs-parallel evidence equality
  are verified by normal and reverse-stagger runs at 1/2/4 workers.
- **Memory:** measured isolated peak RSS is 3.6–48 MB across all runs, far below
  the explicit 4096 MB reservation budget; no memory-bound case was observed,
  and no claim of low absolute memory use is made for the synthetic control.

## 6. Pre-commit checks (actual outputs)

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
dashboard_check_rc=0
```

Blob-size check over the implementation paths (all below the 8,388,608-byte
limit; checked with the required `git ls-files -s | git cat-file --batch-check`
form after staging):

```text
130427 tools/sparse_linear_cert.rs
113902 tools/bounded_parallel.rs
99380 research/receipts/xcii738-bounded-parallel-benchmark.json
23919 tests/test_bounded_parallel.py
20261 tools/bounded_parallel_bench.py
```

Proof access/exposure (§4/§7):

```text
$ python3 tools/proof_access.py status
{"content_read": false, ... "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 7. Honest limits and scope

- **Standalone prototype, not a proved checker.** Exact equality over QQ
  against the committed identity/residual verifier is the acceptance predicate,
  but the parser, worker pool, modular/block/incremental wrappers and
  `exact_int.rs` are not mechanically verified; bugs in them could affect
  acceptance.  The tool is not wired onto the kernel verdict path and makes no
  G3/soundness claim.
- **Workloads are small committed fixtures plus one labelled synthetic control.**
  Timings are warm in-process medians on this host and are not a
  hardware-independent benchmark; thread scheduling/CPU count noise affects
  tiny-fixture timings (fold4 blocks/candidate-eval differences are within
  noise and are reported as null/no-gain, not wins).  The synthetic 4-block
  control is derived mechanically from a committed fixture and is labelled as
  synthetic.
- **Ordering determinism is by index collection and deterministic selection, not
  by thread scheduling.** Completion order is deliberately allowed to vary and
  is recorded; a reverse-stagger test forces non-ascending completion and
  verifies identical results/evidence.  Workers exchange no task knowledge and
  hold no cross-task state; the only shared structures are scheduling counters
  and disjoint output slots.
- **Memory budget is an explicit reservation/budget bound**, not a cgroup or
  per-thread OS limit; the outer `cap.sh` RLIMIT_AS remains the process cap.
  Measured RSS is recorded per isolated bench subprocess.
- **No external code/trusted dependency.** No external crate, GMP/FLINT/LinBox/
  M4RI code or proof artefact was imported or inspected; only committed
  `exact_int.rs` via the existing included tools is used read-only.  No
  coverage, reserve, admission, kernel, HOL Light or soundness claim is made;
  proof exposure log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=2 elapsed_s=16.653 max_session_s=11.737 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
