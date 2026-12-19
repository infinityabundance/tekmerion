# XCII.734 — T11.116.12 incremental DSFB (residual-directed discovery) residual intelligence

T11.116.12 (P0).  This receipt records the standalone Rust prototype
`tools/incremental_dsfb.rs` for task-local incremental exact linear algebra and
obstruction-directed candidate selection: incremental RREF rank updates,
canonical right-nullspace restriction `{N z : r^T N z = 0}`, sparse target
residual propagation, candidate scoring by `r^T v != 0` against the exact
normalized obstruction witness, rejection of zero-dot candidates before row
reduction, dependency-directed partial recomputation, deterministic cost-aware
candidate scheduling, exact certificate extraction and exact final verification
against the full original system.  No file under `src/` changed; no frozen
manifest/allowlist/meta pin changed; no human proof path was read or listed
(`research/axis-a/proof-consultations.jsonl` is 0 lines); no coverage, reserve,
HOL Light timing, soundness or kernel-speed claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `c81e4d0a`
  (`c81e4d0a7c2c5815cc1ca116efdbf8a5df812896`)
- supersedes: []
- superseded_by: null
- Task: T11.116.12 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.12,
  `tools/sparse_linear_cert.rs`, `src/tools/arith_derive/linear_certificate.rs`,
  `src/tools/arith_derive/relationship_discovery.rs`,
  `src/tools/arith_derive/relational_canonical.rs`, XCII.630/687/733.

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=c81e4d0a7c2c5815cc1ca116efdbf8a5df812896 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added a standalone task-local incremental exact linear-algebra prototype
(`tools/incremental_dsfb.rs`) with a reproducible benchmark harness
(`tools/incremental_dsfb_bench.py`), three committed logical fixtures derived
mechanically from committed `fold4.system`/`montmul_n4.system`, 13 Rust unit
tests and 12 Python CLI tests.  Every accepted certificate is extracted from
incremental basis combinations and re-verified exactly against the original
full system (base facts plus accepted relationship rows); every derived fixture
certificate is independently replayed by `native_arith_check.rs`.  On the
longest committed logical fixture (`montmul_n4_missing_net_top12`, `12`
accepted relationships) the incremental engine used `3715` total terms and
`124` row reductions versus `41132` terms and `1534` row reductions for full
recomputation, with median in-process times `5.777 ms` versus `56.017 ms`
(`9.70x`) and identical certificate digests.

## 2. Files added/changed (implementation commit `c81e4d0a`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/incremental_dsfb.rs` | standalone incremental exact RREF/nullspace/residual engine, obstruction-directed candidate scheduler, exact final verifier, strict parsers, CLI (`run`, `replay`, `bench`), 13 Rust tests; includes `exact_int.rs` read-only via `#[path]` | `28b11aa0f07f2cc24e3be57e9f675b37ff1e6b50928971dc7f9bd3fafe92aff2` |
| `tools/incremental_dsfb_bench.py` | reproducible benchmark/equivalence harness (compiles tool and `native_arith_check.rs`, measures isolated `VmHWM`, in-process timings and operation counts) | `146ec53a4004823e87a556893318b2860f7692ff7c21adc9da60b563ace6edb5` |
| `tests/test_incremental_dsfb.py` | 12 deterministic CLI tests: fixtures, schedules, replay equivalence, obstruction/irrelevant rejection, inconsistent/dependent rows, malformed inputs, tampered certificate, bench counts, task-local determinism | `e2d5fe98e218c0aabd0ba1d944a91a028c95397972857bf879a49815d708841e` |
| `research/fixtures/incremental-dsfb/fold4_missing_terminal.system` | fold4 base (`10x26`) with original `f10` dropped | `366056b2d3b253d9be9c4d1b4e6b94af47bb601a4e39e7010b44c691d6e93768` |
| `research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates` | dropped `f10` plus atom/zero/dependent decoys | `4a98a7707278dd35d402fccc222d656dec35bb76f13ab524367797bfd444eb84` |
| `research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.system` | montmul_n4 base (`116x218`) with original `f116..f123` dropped | `08c7340a1823b1b1ff3a2cabd78a2d7f46cfdde504db2beefb423c9d6930e5b5` |
| `research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.candidates` | dropped rows plus `q_3`/duplicate/zero decoys; one dropped relation remains irrelevant | `419405c1cf36888022d8ca61ad3f247da8821cae54e90d2abbed83808c1f77ce` |
| `research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.system` | montmul_n4 base (`112x212`) with original `f112..f123` dropped | `becab6c08fab3a73eef05ecc6f7e1340c26d8251a19d6542a391e8aef2997b99` |
| `research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.candidates` | dropped rows plus decoys; 12-step addition sequence | `2b636869ad1f8214be749ce3adf13c06eed7dd59eec84480b0405d90c275f728` |
| `research/fixtures/incremental-dsfb/README.md` | fixture provenance and expected selection behavior | `e871e4ca7aed02b845c0217316daf272e908707b6bd2a3bb44242a8abb5e6d14` |
| `research/receipts/xcii734-incremental-dsfb-benchmark.json` | committed benchmark/equivalence/independent-check report, 15,837 B | `dc42dfd7a47f4dfb492865123f1e7363df1e7fa36a8154b00e5b1c591076d09c` |

No `src/**` file changed (no refreeze/source-identity protocol triggered):

```text
$ git --no-pager diff --name-only e90f3b14 c81e4d0a -- src | wc -l
0
```

Frozen sealed-clean manifests/metas and `research/sealed/frozen.json` were
verified unchanged with no rebuild:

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

## 3. Incremental algorithm and exactness boundary

- **Task-local state.**  An `IncrementalState` owns only: column count, RREF
  basis rows (each normalized with pivot `1` and an exact rational combination
  over original rows), canonical right-nullspace basis vectors (ordered by
  leading free column), sparse target residual `res = e - projection_rowspace`,
  original row list, operation counters and a version counter.  There is no
  global mutable state and no cross-task cache.
- **Incremental rank/RREF update.**  To add row `r^T`, reduce it against the
  current RREF basis.  Zero residue means dependent (recorded with its exact
  combination, rank/nullspace unchanged).  Otherwise the smallest residue
  column is the new pivot; normalize the residue, eliminate that new pivot
  only from basis rows containing it (dependency-directed partial update),
  and insert the new row at the sorted pivot position.  Every basis row stores
  its exact combination over original rows, so a dependent row reports its
  exact combination and the basis can reproduce itself.
- **Incremental nullspace restriction.**  The canonical nullspace basis `N` is
  updated by `Null(A + r^T) = {N z : r^T N z = 0}`.  For the new pivot `p`,
  `new_row[free_lead]` equals `(r^T N_lead)/(r^T N_p)`; each other nullspace
  vector is updated as `N_j <- N_j - (w_j / w_p) N_p` only when `w_j != 0`,
  and `N_p` is dropped.  Zero-coefficient vectors are left unchanged.
- **Sparse residual propagation.**  The target residual is maintained as a
  sparse vector; adding a pivot row updates it as
  `res <- res - res[p] * R_new` only when `res[p] != 0`.  Its value at a
  canonical free column equals `e^T N_lead`.
- **Obstruction witness and candidate scoring.**  An obstruction witness is the
  first canonical nullspace vector with nonzero target dot, normalized so
  `A v = 0` and `e^T v = 1` over exact rationals; its exactness is rechecked
  against the original rows before each step.  Each remaining candidate row
  `r^T` is scored by sparse exact `r^T v`; `r^T v = 0` candidates are recorded
  `irrelevant` and rejected before row reduction or solve.  A selected
  candidate with `r^T v != 0` is independent by exactness and is added one at
  a time; the witness is recomputed from the updated state.
- **Cost-aware deterministic scheduling.**  `input`, `cost` (lowest positive
  explicit cost, then largest `|r^T v|`, then lowest candidate id), `effect`
  (largest `|r^T v|`, then lowest cost/id) and `ratio` (exact comparison of
  `|r^T v| / cost`) are deterministic.  All tie-breaks are total orders on
  candidate ids and exact rationals.
- **Certificate extraction and exact final verification.**  When target
  residual is zero, target is reduced against the final RREF basis; combining
  the resulting basis coefficients with each basis row's original-row
  combination gives exact rational `lambda`.  Denominators are cleared to a
  positive integer `D` and integer `mu`; the final system is base facts plus
  accepted relationship rows in acceptance order.  The accepted certificate is
  verified by (i) rebuilding the final sparse rows from the final forms and
  checking they equal the incremental original rows, (ii) exact scaled form
  identity `D*target = sum mu_i fact_i` over QQ, (iii) exact sparse matrix
  residual `D*e - A^T mu = 0` over all columns, and (iv) canonical payload
  SHA-256.  Any failure is a typed `verification_failed` refusal.  The
  standalone `native_arith_check.rs` independently replays every emitted
  certificate in the benchmark.  For the committed base fixtures with zero
  candidates, the emitted `montmul_n4` certificate is byte-for-byte identical
  to committed `research/fixtures/native-arith/montmul_n4.cert`
  (`33e004aff18a04e61dcae6198c2be7cd9e2a5b569094b969ca5a2c1f51f1932e`).
- **Replay equivalence and trust boundary.**  `replay` adds supplied rows in
  order (including dependent/zero rows) and after each addition compares the
  incremental RREF basis, nullspace basis and target residual against a fresh
  full recomputation from all original rows.  `bench --mode full_recompute`
  rebuilds the entire state from all rows after each accepted relationship as
  the comparison baseline.  This is a standalone prototype under `tools/`, not
  a G3-proved checker and not wired onto the kernel verdict path; arithmetic
  reuses committed `exact_int.rs` read-only.  No HOL process was run.

## 4. Tests and actual command outputs

Built-in Rust unit tests (13 passed) and Python CLI tests (12 passed, run under
`tools/cap.sh --timeout 600 16G` with the session ledger):

```text
$ tools/cap.sh --timeout 600 16G -- python3 -m unittest tests.test_incremental_dsfb -v
test_adversarial_malformed_inputs_are_refused ... ok
test_bench_subcommand_reports_fewer_incremental_operations ... ok
test_committed_fixture_base_solves_and_montmul_cert_byte_identical ... ok
test_cost_aware_schedule_and_deterministic_output ... ok
test_derived_fixtures_obstruction_selection_and_native_verification ... ok
test_inconsistent_target_refused_with_witness_and_dependent_row ... ok
test_obstruction_elimination_and_irrelevant_candidate_rejected ... ok
test_rank_nullspace_changes_incremental_vs_full_recomputation ... ok
test_replay_base_fixture_certificate_matches_run_digest ... ok
test_rust_unit_tests_pass ... ok
test_tampered_certificate_is_rejected_by_independent_verifier ... ok
test_task_local_no_cross_task_state_between_runs ... ok

----------------------------------------------------------------------
Ran 12 tests in 3.031s

OK
cap.sh: group=1437546 rc=0 sampled_group_peak_rss_kb=303244 max_process_vmhwm_kb=313528 elapsed_s=3.076
```

Test coverage includes: the committed `fold4`/`montmul_n4` base systems (target
already in span, montmul certificate byte-identical to the committed cert);
all three derived fixtures with obstruction selection, rejected irrelevant
decoys (`r^T v = 0`), exact final verification and independent native replay;
a small obstruction-elimination fixture verifying irrelevant independent rows
are rejected before row reduction (`row_reductions = 2`); replay over
independent/duplicate/zero/linear-combination rows with incremental-versus-full
RREF/nullspace/residual equality at every step; inconsistent target refusal
with exact witness and forced dependent additions; cost-versus-input schedule
determinism and output repeatability; exact payload digest verification and
tampered-certificate rejection by the independent verifier; 28 malformed system
and candidate variants (CRLF, missing newline, wrong header/claim/dims, blank
line, bad fact/candidate ids, noncanonical rationals, unsorted/duplicate atoms,
zero coefficient tokens, negative zero, zero/leading-zero/negative costs, count
mismatch, missing form, double space, missing file, unknown schedule/option);
bench operation-count reduction and timing sanity; task-local no-cross-task
isolation across repeated CLI invocations.

## 5. Benchmark and incremental-versus-full comparison

All measurements were produced by `tools/incremental_dsfb_bench.py` under
`tools/cap.sh --timeout 600 16G` (available memory recorded before run:
`Mem: total 125 used 75 free 1 shared 0 buff/cache 46 available 49` GiB;
preflight `available_gb=49 requested_cap_kb=16777216
required_available_kb=50331648 verdict=allow`) and are committed in
`research/receipts/xcii734-incremental-dsfb-benchmark.json`.  In-process
timings are the tool's `Instant` runs (8 iterations, warmup 1) for the
incremental engine versus the prototype's full-recomputation mode; isolated
RSS is `VmHWM` from one `run` subprocess per fixture (includes process startup
and parsing).  `full_recompute` is this prototype's own rebuilding baseline,
not a historical committed solver.

| logical fixture (derived from committed system) | base `rows x cols` | accepted / rejected irrelevant | steps | incremental median ms | full-recompute median ms | speedup | incremental terms / row reductions | full terms / row reductions | ops factor |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `fold4_missing_terminal` (from `fold4.system`) | `10 x 26` | `[2]` / `3` | 1 | 0.461 | 0.793 | 1.72x | 220 / 11 | 397 / 21 | 1.80x |
| `montmul_n4_missing_net_top` (from `montmul_n4.system`, dropped `f116..f123`) | `116 x 218` | `[1,7,8,6,5,2,4]` / `48` | 7 | 5.671 | 35.361 | 6.24x | 3617 / 123 | 25539 / 956 | 7.06x |
| `montmul_n4_missing_net_top12` (from `montmul_n4.system`, dropped `f112..f123`) | `112 x 212` | 12 accepted / `101` | 12 | 5.777 | 56.017 | 9.70x | 3715 / 124 | 41132 / 1534 | 11.07x |

All three fixture certificate pairs have identical incremental and
full-recompute digests; all isolated `native_arith_check.rs` replays return
`0` with `VERIFIED kind=scaled-linear-identity ...`, and isolated CLI RSS is
`3084` / `4256` / `4316` KiB for the three derived fixtures.  The exact
per-fixture certificate digests and operation dictionaries are in the
committed benchmark JSON (`systems[].certificate`, `systems[].in_process_bench`).

Honest scope: these are isolated prototype timings against committed logical
fixtures derived from real committed systems; **no HOL Light or kernel speedup
claim is made**.  The operation-count reduction is measured against the
prototype's own `full_recompute` mode, which rebuilds the whole RREF/nullspace
state from all rows after each accepted relationship; no historical baseline,
parallel timing, cache-miss counter or allocator instrumentation is claimed.
The base fixtures themselves with zero relationship additions are not
speed-benchmarked (both modes perform one build), and task-local state means no
cross-task cache or relationship transfer is measured or claimed.  `null`
fields are explicit and nothing unmeasured is imputed.

## 6. Resource record, proof access, lint, dashboard and blob sizes

Capped sessions from `.bench/t1111612/sessions.jsonl` (one test session, one
benchmark-harness session; both under `tools/cap.sh 16G`; one heavy process at
a time):

```text
$ python3 tools/session_budget.py --ledger .bench/t1111612/sessions.jsonl
kernel_sessions=2 elapsed_s=5.654 max_session_s=3.076 nonzero_rc=0
```

Final benchmark cap output:

```text
cap.sh: preflight memory available_gb=49 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
wrote research/receipts/xcii734-incremental-dsfb-benchmark.json (15837 bytes)
cap.sh: group=1437889 rc=0 sampled_group_peak_rss_kb=316688 max_process_vmhwm_kb=315676 elapsed_s=2.578
```

No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
`.bench/toplevel-thms/*.ml` was read, listed or used; no HOL run was performed.
`research/axis-a/proof-consultations.jsonl` is `0` lines.  `src/**` diff is
empty and the frozen manifest/pin digests match the prior XCII.733 values.

Pre-commit checks (actual; run on the receipt/TODO/dashboard tree before the
receipt commit; marginal-cost refresh follows in its own commit as in prior
receipts):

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
limit):

```text
$ git ls-files -s -- TODO.md research/DASHBOARD.md research/dashboard.json research/receipts/xcii734-incremental-dsfb.md tools/incremental_dsfb.rs tools/incremental_dsfb_bench.py tests/test_incremental_dsfb.py research/fixtures/incremental-dsfb research/receipts/xcii734-incremental-dsfb-benchmark.json | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done | sort -rn
1969638 TODO.md
112297 tools/incremental_dsfb.rs
67223 research/dashboard.json
41143 research/DASHBOARD.md
29466 tests/test_incremental_dsfb.py
22351 research/receipts/xcii734-incremental-dsfb.md
15837 research/receipts/xcii734-incremental-dsfb-benchmark.json
11852 research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.system
11503 research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.system
11216 tools/incremental_dsfb_bench.py
2651 research/fixtures/incremental-dsfb/README.md
1923 research/fixtures/incremental-dsfb/fold4_missing_terminal.system
1297 research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.candidates
900 research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.candidates
286 research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates
```

## 7. Honest limits and scope

- **Standalone prototype, not a proved checker.**  Exact replay over QQ is the
  acceptance predicate, but the parser, incremental RREF/nullspace algorithms,
  scheduling and `exact_int.rs` are not mechanically verified; a bug in them
  could affect acceptance.  The tool is not wired onto the kernel verdict path
  and makes no G3/soundness claim.
- **Exact candidate elimination is only against the chosen obstruction
  witness.**  A candidate with `r^T v = 0` is rejected for the current witness
  because it cannot remove that exact witness; it remains available for later
  witnesses after another relationship shrinks the nullspace.  This is
  obstruction-directed selection, not a claim that every rejected candidate is
  globally useless.
- **Incremental state is RREF/nullspace, not a general sparse LU/factorisation
  update.**  The prototype stores sparse rows and exact rational vectors; it
  makes no performance claim against dense or modular solvers and no general
  dynamic-matrix inverse update claim.  `full_recompute` is an internal
  comparison mode, not a historical baseline.
- **Only logical fixtures are benchmarked.**  The benchmark systems are
  mechanically derived from committed `fold4.system`/`montmul_n4.system` by
  dropping facts and supplying relationship candidates; no HOL process, human
  proof file or `.bench` proof tree is touched.
- **No coverage/reserve/HOL speed claim.**  No coverage cell, admission,
  reserve population, trusted base, frozen manifest or kernel semantics
  changed; proof exposure log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=2 elapsed_s=5.654 max_session_s=3.076 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
