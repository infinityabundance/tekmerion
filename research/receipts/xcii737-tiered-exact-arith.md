# XCII.737 — T11.116.13 tiered exact arithmetic and Rust memory/layout efficiency

T11.116.13 (P1).  This receipt records the standalone Rust prototype
`tools/tiered_exact_arith.rs` and its reproducible benchmark harness
`tools/tiered_exact_arith_bench.py`.  The tool compares exact integer/rational
representations and sparse-matrix layouts on the committed fixtures under
`research/fixtures/sparse-linear/` and `research/fixtures/incremental-dsfb/`
plus deterministic small representative systems: checked native `i64`/`i128`
paths, arbitrary-precision `ExactInt` (included read-only from
`src/tools/arith_derive/exact_int.rs`), a `Small(i64)/Wide(i128)/Big` tiered
integer enum, normalized big/tiered rationals, delayed rational normalization
(end and batch-8), interned expression DAGs/arena with compact atom and
coefficient IDs versus string-keyed `BTreeMap` forms, sparse AoS/SoA/CSR/CSC,
dense, adaptive dense/sparse switching, and reusable scratch buffers versus
per-operation output allocation.  Every result is exact and compared against
the arbitrary-precision string-keyed baseline; malformed inputs are refused.
No external crate or trusted code is imported; no file under `src/` changed;
no frozen manifest/pin changed; no human proof path was read or listed
(`research/axis-a/proof-consultations.jsonl` is 0 lines); no HOL Light timing,
coverage, reserve, kernel, soundness or cache-miss claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `710f13a5`
  (`710f13a538eb60abfaf14020b69af5ef451ad8dc`)
- supersedes: []
- superseded_by: null
- Task: T11.116.13 (P1), under decision 0010 (`16G` heavy cap ceiling)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.13,
  `tools/sparse_linear_cert.rs`, `tools/incremental_dsfb.rs`,
  `src/tools/arith_derive/exact_int.rs`, XCII.733/734/736.

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=710f13a538eb60abfaf14020b69af5ef451ad8dc branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added `tools/tiered_exact_arith.rs` (9 built-in Rust tests, strict parsers,
13 boundary self-test checks), `tools/tiered_exact_arith_bench.py`, 10 Python
tests and a committed benchmark report
(`research/receipts/xcii737-tiered-exact-arith-benchmark.json`).  All exact
result digests agree across representations and layouts on all five committed
fixtures (two sparse-linear plus three incremental-DSFB (residual-directed discovery) with candidates) and
five small representative systems.  Measured trade-offs are mixed and
reported honestly: checked native paths beat the tiered enum where applicable
(`int_i64_checked_vs_tiered_speedup` 1.414–1.442, `int_i128_checked_vs_tiered_speedup`
1.219–1.285 on small systems), the tiered enum loses to `ExactInt` on the
committed fixtures with multi-limb values (`int_tiered_vs_big_speedup`
0.659–0.786) but wins on small representative integer systems (1.802–2.531),
delayed rational normalization wins strongly on fixture rational workloads
(`rat_lazy_end_vs_norm_speedup` 13.752–28.971) yet loses on the small rational
8x8 system (0.031804 ms lazy-end vs 0.018795 ms tiered-normalized), and the
interned expression DAG/arena loses on the fixtures (0.205–0.431) while winning
on the small rational system (3.201) because string-keyed big-rational forms
are expensive there.  CSR uses the least compact sparse storage
(e.g. `3860` B vs `5040` B AoS/SoA and `111104` B dense on `montmul_n4`);
CSC/adaptive is modestly faster on the sparse fixtures; scratch reuse is a
small effect at these sizes (0.967–1.072).

## 2. Files added/changed (implementation commit `710f13a5`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/tiered_exact_arith.rs` | standalone tiered exact arithmetic/layout prototype, strict parsers, exact equivalence verifier, benchmark subcommand, self-test, 9 Rust tests; includes `exact_int.rs` read-only via `#[path]` | `1f04924b19487ac2bf7fc645ab05c9e90b9b5951e1c9bdc696f4d0a715082af8` |
| `tools/tiered_exact_arith_bench.py` | reproducible benchmark/equivalence harness (compiles tool, runs committed fixtures, incremental candidates and small representative systems, measures in-process timings, isolated `VmHWM`, attempts cachegrind) | `50003f3e1f8fb171c9fb6190d41685b2392259a9b5bf4caec3adafecbe653bb7` |
| `tests/test_tiered_exact_arith.py` | 10 deterministic CLI tests: Rust unit tests, promotion/overflow selftest, committed fixtures, incremental fixtures, small dense/wide/sparse/rational/large systems, deterministic verify, bench digests/RSS, malformed inputs/options | `235aaafc01db05eda963fc41598891abf5c04c0ab9976ace918edad7d1852759` |
| `research/receipts/xcii737-tiered-exact-arith-benchmark.json` | committed benchmark/equivalence/isolated-RSS report, 164,595 B | `7eaa2f9c7dd015f07b4092d9de8cf3005c999df133e18cf9662359ec610b1d00` |

No `src/**` file changed (no refreeze/source-identity protocol triggered):

```text
$ git --no-pager diff --name-only bdfb76c7 710f13a5 -- src | wc -l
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

## 3. Representations and layouts measured

- **Integer tiers.** `TieredInt = Small(i64) | Wide(i128) | Big(ExactInt)`
  with checked native operations and exact promotion on overflow; all
  constructors/operations canonicalize to the smallest fitting tier and fall
  back to the committed `ExactInt` limbs.  The tool also benchmarks checked
  native `i64`/`i128` paths directly (`int_i64_checked`/`int_i128_checked`)
  and reports `applicable: false` with a reason when an input seed exceeds the
  native range instead of silently wrapping.
- **Rationals.** Normalized arbitrary-precision (`BigRat` over `ExactInt`),
  normalized tiered (`TieredRat` over `TieredInt`), and delayed-normalization
  `LazyRat` (unreduced numerator/denominator, exact sign handling,
  normalization at the boundary or every 8 operations).  All modes produce the
  same canonical rational digest as the baseline.
- **Compact IDs, arena and interned expression DAGs.** Atom names are interned
  to sorted compact `u32` IDs; unique rational coefficients are interned into
  a shared coefficient arena (`interned_coefficients` 17–19 on the committed
  fixtures); forms are built as an interned expression DAG
  (`Zero/Constant/Atom/Term/Add/Sub/Scale`) with structural sharing and
  memoized exact evaluation, compared against string-keyed `BTreeMap` forms.
- **Matrix layouts.** Sparse AoS (`row,col,coeff`), SoA (parallel index
  arrays), CSR and CSC over compact coefficient IDs, dense `u32` cells, and an
  adaptive layout choosing dense when structural density is at least 25%
  (otherwise CSC for the `A^T x` operation).  The operation is exact sparse
  `A^T x` over `TieredRat` with deterministic column vector; every layout's
  digest is checked against the string-keyed big-rational baseline.
- **Scratch buffers.** Reusable `Vec<TieredRat>` output reset to zero before
  each operation versus fresh output allocation each operation; reused
  scratch is initialized to a non-zero sentinel in `verify` to catch missing
  resets.  Both paths are confirmed equal.

## 4. Tests and actual command outputs

The tool was compiled and tested under `tools/cap.sh --timeout 600 4G ...`;
the host reported `available_gb=44`, so the 16G ceiling preflight would refuse
(`44 < 48` GiB required by the 3x safety factor), and the stricter 4G cap was
used for both capped sessions (recorded in the session ledger).  Built-in Rust
tests: 9 passed.  Python tests: 10 passed.

```text
$ TEKMERION_CAP_LEDGER=.bench/t1111613/sessions.jsonl tools/cap.sh --timeout 600 4G -- python3 -m unittest tests.test_tiered_exact_arith -v
cap.sh: preflight memory available_gb=44 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
test_bench_native_paths_on_small_dense_system ... ok
test_bench_subcommand_timings_digests_and_peak_rss ... ok
test_committed_sparse_linear_fixtures_equivalent_and_deterministic ... ok
test_incremental_dsfb_fixtures_with_candidates ... ok
test_large_values_exact_equivalence ... ok
test_malformed_inputs_and_options_are_refused ... ok
test_rust_unit_tests_pass ... ok
test_selftest_promotions_overflow_and_no_precision_loss ... ok
test_small_systems_native_paths_and_adaptive_dense_sparse ... ok
test_verify_deterministic_across_runs_for_generated_rational ... ok

----------------------------------------------------------------------
Ran 10 tests in 3.063s

OK
cap.sh: group=1555154 rc=0 sampled_group_peak_rss_kb=308316 max_process_vmhwm_kb=334588 elapsed_s=3.108
```

Boundary self-test (promotion/overflow/no-precision-loss):

```text
$ tiered_exact_arith selftest --json
{"schema":"tekmerion.tiered-exact-arith-selftest/1","ok":true,"checks":13,"promotions":[{"label":"i64::MAX + 1","kind":"wide"},{"label":"i128::MAX + 1","kind":"big"}]}
```

Test coverage: Rust unit tests cover SHA-256, big/tiered rational agreement,
`i64::MAX+1`→`Wide`, `i64::MIN-1`→`Wide`, `i64::MAX*i64::MAX`→`Wide`,
`i128::MAX+1`→`Big`, exact division boundary `i64::MIN / -1` and refusal of
inexact/zero division, gcd boundaries, lazy-vs-normalized rational equality,
large multi-limb cancellation without precision loss, parser refusals, and
all-layout/arena equivalence.  Python tests verify committed sparse-linear and
incremental-DSFB fixtures (all `verify.equivalence.all_ok` and layout digests
equal to baseline), repeated `verify` stdout byte-identical, dense/wide/sparse/
rational/large representative systems, native `i64`/`i128` applicable digests,
adaptive dense on dense systems and CSC on sparse systems, benchmark timing
fields/digests/RSS, `--only` filtering, and 30 malformed system/candidate/
option cases refused with `REFUSED`.

## 5. Benchmark results (committed JSON `xcii737-tiered-exact-arith-benchmark.json`)

Run under the same capped session (10 iterations, 2 warmup; in-process median
wall time in ms; isolated peak RSS is `VmHWM` from one mode-only subprocess):

```text
$ TEKMERION_CAP_LEDGER=.bench/t1111613/sessions.jsonl tools/cap.sh --timeout 600 4G -- python3 tools/tiered_exact_arith_bench.py --iterations 10 --warmup 2
cap.sh: preflight memory available_gb=44 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
wrote /mnt/1tb_kingston/Tekmerion/research/receipts/xcii737-tiered-exact-arith-benchmark.json bytes=164595
... (per-fixture summary lines; see committed JSON for all fields)
cap.sh: group=1555443 rc=0 sampled_group_peak_rss_kb=306564 max_process_vmhwm_kb=336492 elapsed_s=2.441
```

### 5.1 Committed fixtures (median ms; exact digests agree for every mode)

| fixture | rows x cols | nnz | adaptive | int big/tiered ms | rat norm/tiered/lazy_end/lazy_b8 ms | arena/base ms | layouts aos/soa/csr/csc/dense/adaptive ms | fresh/scratch ms |
|---|---:|---:|---|---:|---:|---:|---:|---:|
| `sparse_fold4` | 11x26 | 43 | csc | 0.024601/0.031288 | 0.491592/0.471164/0.035747/0.198054 | 0.043341/0.018675 | 0.004223/0.003917/0.003902/0.003908/0.003903/0.003611 | 0.003807/0.003802 |
| `sparse_montmul_n4` | 124x224 | 420 | csc | 0.090900/0.137912 | 4.128510/3.987948/0.157684/1.698493 | 0.571341/0.126095 | 0.037525/0.035106/0.035652/0.034059/0.043591/0.034604 | 0.036227/0.034950 |
| `incremental_fold4_missing_terminal` | 14x26 | 48 | csc | 0.025999/0.033126 | 0.537017/0.509321/0.036803/0.221383 | 0.047870/0.019582 | 0.004954/0.004463/0.004619/0.004348/0.004478/0.004444 | 0.004438/0.004358 |
| `incremental_montmul_n4_missing_net_top` | 127x224 | 425 | csc | 0.092317/0.134992 | 4.023018/3.858176/0.138864/1.633557 | 0.591659/0.127899 | 0.037895/0.036403/0.036323/0.034103/0.045530/0.035927 | 0.036583/0.036132 |
| `incremental_montmul_n4_missing_net_top12` | 127x224 | 425 | csc | 0.094076/0.135587 | 4.148257/4.030803/0.218834/1.709233 | 0.604873/0.123866 | 0.037715/0.036498/0.035847/0.034449/0.043436/0.034590 | 0.035056/0.034414 |

All five fixtures: `verify.equivalence.all_ok=true`; `int_big_vs_tiered`,
`rational_big_vs_tiered_vs_lazy`, `arena_vs_baseline_forms`,
`layouts_vs_baseline`, `scratch_reuse_vs_fresh` all `true`; `int_i64_checked`
and `int_i128_checked` are `applicable=false` with reason `seed 0 does not fit
i64/i128` (fixture coefficients exceed i128).  Representative digest prefixes
from `verify` (full 64-hex digits in the JSON): `sparse_fold4` int
`6845eb823cb356f3`, rat `d0a1f775a199cf7c`, matvec `e54f45f20139e7d7`;
`sparse_montmul_n4` int `b49c4ade023cb7a9`, rat `7d1404f46ea71ee6`, matvec
`92644ec8e9e0576a`; incremental top12 int `1322e1aea3b6cdac`, rat
`7ef42804abc7bb40`, matvec `04f3c88089913b1c`.

### 5.2 Small representative systems

| system | rows x cols | nnz | adaptive | int big/tiered/i64/i128 ms | rat norm/tiered/lazy_end/lazy_b8 ms | arena/base ms | storage csr/csc/dense B | rss KiB |
|---|---:|---:|---|---|---:|---:|---:|---:|
| `small_dense_int_8` | 8x8 | 64 | dense | 0.011757/0.006523/0.004523/0.005310 | 0.122774/0.017593/0.016225/0.039669 | 0.023890/0.007704 | 548/548/256 | 3276 |
| `small_wide_int_4` | 4x4 | 16 | dense | 0.010765/0.004253/n/a/0.003311 | 0.077946/0.054101/0.007875/0.021590 | 0.009829/0.003051 | 148/148/64 | 3196 |
| `small_sparse_int_16` | 16x16 | 36 | csc | 0.008416/0.004574/0.003206/0.003752 | 0.076868/0.012068/0.011787/0.027892 | 0.024956/0.007599 | 356/356/1024 | 3312 |
| `small_rational_8` | 8x8 | 64 | dense | 0.012258/0.006673/0.004719/0.005435 | 0.208680/0.018795/0.031804/0.081963 | 0.030236/0.096791 | 548/548/256 | 3288 |
| `small_large_int_2` | 2x2 | 4 | dense | 0.002520/0.003792/n/a/n/a | 0.020743/0.021836/0.010479/0.014207 | 0.006147/0.002054 | 44/44/16 | 3156 |

All five small systems: `verify.equivalence.all_ok=true`.  Native paths are
applicable and digest-equal on dense/sparse (i64 and i128) and wide (i128
only); they are correctly non-applicable on the large 2x2 system.

### 5.3 Storage bytes, adaptive choice, DAG stats and isolated RSS

- `sparse_montmul_n4`: layout storage AoS `5040`, SoA `5040`, CSR `3860`,
  CSC `4260`, dense `111104`, adaptive `4260` bytes (adaptive chose `csc`,
  density `15120` ppm); DAG `970` nodes, `148` intern hits, `11640` node
  bytes.  Isolated peak RSS: baseline forms `3536` KiB, arena `6224` KiB,
  AoS `3524`, SoA `3528`, CSR `3500`, CSC `3564`, dense `3668`, adaptive
  `3540`, fresh `3520`, scratch `3532` KiB.
- `sparse_fold4`: storage AoS/SoA `516`, CSR `392`, CSC `452`, dense `1144`,
  adaptive `452` bytes (chose `csc`, density `150349` ppm); DAG `113` nodes,
  `14` intern hits, `1356` node bytes.  Isolated peak RSS `3100`–`3296` KiB
  across modes (arena `3296`, baseline forms `3152`, CSR `3104`).
- Incremental fixtures: top (`127x224`, `425` nnz) storage AoS/SoA `5100`, CSR
  `3912`, CSC `4300`, dense `113792`, adaptive `4300`; top12 same storage;
  fold4-terminal (`14x26`, `48` nnz) AoS/SoA `576`, CSR `444`, CSC `492`,
  dense `1456`, adaptive `492`.  DAG nodes `977`/`977`/`129`, hits
  `160`/`160`/`17`, node bytes `11724`/`11724`/`1548`.  Isolated RSS ranges
  `3120`–`6332` KiB; arena is consistently the highest (about `6.2–6.3` MiB on
  montmul-sized fixtures versus `3.5–3.6` MiB for sparse layouts).
- Adaptive selection chooses `csc` on all five committed fixtures (density
  `14939`–`150349` ppm) and on `small_sparse_int_16`, and `dense` only on the
  dense small systems (`small_dense_int_8`, `small_wide_int_4`,
  `small_rational_8`, `small_large_int_2`).
- Cache metrics: `valgrind --tool=cachegrind` 3.24.0 was attempted on the
  fold4 fixture for `layout_csr`, `layout_soa` and `arena`, but failed at the
  host loader with an unhandled AVX-512 instruction (`rc=132`); the committed
  JSON records `cache_metrics.available=false` and the attempts, and no
  cache-miss numbers are claimed.

### 5.4 Honest trade-offs

- **Enum tiering is not a free win.**  On the committed fixtures the
  coefficients are multi-limb, so the tiered enum pays tag/dispatch plus
  promotion checks and is slower than `ExactInt`
  (`int_tiered_vs_big_speedup` 0.659, 0.694, 0.684, 0.785, 0.786).  On the
  small representative integer systems it wins against Big (1.802–2.531), but
  the checked native `i64`/`i128` paths beat the enum where they apply
  (`int_i64_checked_vs_tiered_speedup` 1.414–1.442,
  `int_i128_checked_vs_tiered_speedup` 1.219–1.285): an enum containing i128
  loses to a direct i128 fast path as suspected.
- **Delayed rational normalization is workload-dependent.**  On fixture-derived
  rational workloads, delaying normalization until the end is 13.752–28.971x
  faster than normalizing every operation, and batch-8 is 2.426–2.482x faster.
  On `small_rational_8` the ordering reverses: tiered normalized is `0.018795`
  ms, lazy-end `0.031804` ms and lazy-batch8 `0.081963` ms because unreduced
  denominator growth outweighs saved gcds on small dense rational sums.  No
  blanket "lazy wins" claim is made.
- **Arena/interned DAG is memory- and workload-dependent.**  It shares
  repeated nodes (14–160 intern hits) and stores compact nodes, but on the
  fixtures its hash-map interning and evaluation allocations make it slower
  than string-keyed baseline forms (0.205–0.431x) and raise isolated RSS
  (e.g. `6224` vs `3536` KiB on `sparse_montmul_n4`).  It wins on
  `small_rational_8` (3.201x) where the baseline's string-keyed big-rational
  updates are relatively expensive.
- **Sparse layouts are close in time on small fixtures, clear in bytes.**
  CSR uses the fewest bytes (`3860` vs `5040` AoS/SoA on montmul).  CSC and
  adaptive are modestly faster than AoS/SoA on sparse montmul fixtures
  (`layout_csc_vs_aos_speedup` 1.095–1.139, `layout_csc_vs_soa_speedup`
  1.002–1.067), while dense is `1.212–1.267x` slower than CSR/adaptive on the
  committed montmul fixtures and uses `111104` B (`26x` CSR).  On tiny fold4
  the timings are dominated by fixed operation/allocator overhead
  (differences near noise).  Adaptive correctly avoids dense there.
- **Scratch reuse is small at these sizes.**  Reusing one output vector
  versus allocating per operation is 0.967–1.072x across systems; the
  correctness benefit (verified reset to non-zero sentinel) is established,
  but no large allocation effect is claimed.
- **No cache metric.**  Cachegrind cannot run on this host loader; only
  structural byte counts, isolated `VmHWM`, and wall-clock timings are
  claimed.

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
limit):

```text
$ git ls-files -s -- tools/tiered_exact_arith.rs tools/tiered_exact_arith_bench.py tests/test_tiered_exact_arith.py research/receipts/xcii737-tiered-exact-arith-benchmark.json | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done | sort -rn
164595 research/receipts/xcii737-tiered-exact-arith-benchmark.json
119238 tools/tiered_exact_arith.rs
23512 tests/test_tiered_exact_arith.py
21326 tools/tiered_exact_arith_bench.py
```

Proof access/exposure (§4/§7):

```text
$ python3 tools/proof_access.py status
{"content_read": false, ... "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 7. Honest limits and scope

- **Standalone prototype, not a proved checker.**  Exact equality over QQ
  against the `ExactInt` reference is the acceptance predicate, but parser,
  tiered arithmetic, lazy rational normalization, layouts and `exact_int.rs`
  are not mechanically verified; bugs in them could affect acceptance.  The
  tool is not wired onto the kernel verdict path and makes no G3/soundness
  claim.
- **Workloads are small fixtures and formula-generated reps.**  The committed
  fixtures are the real project fixtures; the small systems are deterministic
  formula-generated representatives, not a full solver workload or a
  historical baseline.  Timings are warm in-process medians on this host and
  are not a hardware-independent benchmark.
- **Measurement limitations.**  `VmHWM` is per isolated subprocess and includes
  parser/process startup, so byte differences smaller than process noise are
  not claimed as memory wins; scratch reuse and tiny-layout timing differences
  are within noise at these sizes.  Cachegrind failed on this host loader, so
  no cache-miss metric is reported.
- **No external code/trusted dependency.**  No external crate, GMP/FLINT/
  LinBox/M4RI code or proof artefact was imported or inspected; only committed
  `exact_int.rs` is included read-only.  No coverage, reserve, admission,
  kernel, HOL Light or soundness claim is made; proof exposure log remains
  0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=2 elapsed_s=5.549 max_session_s=3.108 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
