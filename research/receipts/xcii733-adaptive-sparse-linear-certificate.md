# XCII.733 — T11.116.11 adaptive exact sparse linear algebra engine for certificates

T11.116.11 (P0).  This receipt records the standalone prototype
`tools/sparse_linear_cert.rs` for certificate construction `A^T lambda = e`:
sparse Markowitz rational elimination, fraction-free Bareiss elimination,
modular elimination with CRT and rational reconstruction, adaptive solver
selection, connected-block decomposition, exact final verification of every
accepted certificate, and explicit typed refusals.  No file under `src/`
changed; no frozen manifest/allowlist/meta pin changed; no human proof path was
read or listed (`research/axis-a/proof-consultations.jsonl` is 0 lines); no
coverage, reserve, HOL Light timing, soundness or kernel-speedup claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `41067500`
  (`410675009d541cf31607438f48fd36264d743dd0`)
- supersedes: []
- superseded_by: null
- Task: T11.116.11 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.11,
  `src/tools/arith_derive/linear_certificate.rs`,
  `src/tools/arith_derive/exact_int.rs`, `tools/native_arith_check.rs`,
  XCII.730/731/732.

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=410675009d541cf31607438f48fd36264d743dd0 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added a standalone Rust exact sparse linear-certificate engine
(`tools/sparse_linear_cert.rs`), a reproducible benchmark harness
(`tools/sparse_linear_bench.py`), 12 deterministic Python tests plus 8 built-in
Rust unit tests, two committed canonical system fixtures, and a benchmark
report (`research/receipts/xcii733-sparse-linear-benchmark.json`).  On the
committed width-4 montmul fixture the canonical certificate is byte-for-byte
identical to XCII.730's committed `montmul_n4.cert`; all four solver paths
agree with the committed current path (`linear_certificate::find_certificate`)
on both committed fixtures; adaptive selection picks Markowitz for the two
committed fixtures and modular for larger predicted-fill stress systems; every
returned certificate is independently replayed by exact rational residual
checking and additional `native_arith_check.rs` verification.

## 2. Files added/changed (implementation commit `41067500`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/sparse_linear_cert.rs` | standalone adaptive exact sparse solver/verifier CLI (Markowitz, Bareiss, modular+CRT/rational reconstruction, dense baseline, block decomposition, exact verification, strict parsers, SHA-256, 8 Rust tests; includes `exact_int.rs` and `linear_certificate.rs` read-only via `#[path]`) | `9393b5fa23d7d18940cbfaed73fb7498e255930806f17393b793de64fbe324a8` |
| `tools/sparse_linear_bench.py` | reproducible benchmark/equivalence harness (compiles tool, measures in-process timings/fill-in and isolated CLI `VmHWM`) | `1ae577d12f881771012e8ee2c6df5b5ff027b4701fa70280e3cf95ac1ef7a499` |
| `tests/test_sparse_linear_cert.py` | 12 deterministic CLI tests: fixtures, small/medium/large sparse, rational/integer, blocks, inconsistent/obstructed, nonintegral/exhausted, adversarial certificate/system formats | `9e92e9cba48ebc61231198f4e2374c0aa1aedcbec8a19bbabca0bc3f3d7bae73` |
| `research/fixtures/sparse-linear/montmul_n4.system` | canonical system converted from committed XCII.730 `montmul_n4.cert` (`124x224`, `420` nnz) | `3b4b152fd1ad7492912c4e2f72e78abe1f206261e9b2b6a73e52031364e77bf8` |
| `research/fixtures/sparse-linear/fold4.system` | canonical `fold_facts(4)` fixture from committed `linear_certificate.rs` (`11x26`, `43` nnz, integral `D=1`, coefficients up to `2^448`) | `86df236d691b6d436aefd79af66742a185abedfe6a96a0ecf13babd0cc1636e3` |
| `research/fixtures/sparse-linear/README.md` | fixture provenance and expected identities | `d1a7ecb9ddd6f9c66f6c54a0cc70a94840ba581554c41152ee63bf57d9d449ee` |
| `research/receipts/xcii733-sparse-linear-benchmark.json` | committed benchmark/equivalence/independent-check report, 36,379 B | `9750115a3c04aada7d04cdfd17a51dc922fd9b05f4b05cdddf11efd8f06eaab1` |

No `src/**` file changed (no refreeze/source-identity protocol triggered):

```text
$ git --no-pager diff --name-only 943577a6 41067500 -- src | wc -l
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

## 3. Engine, algorithms and exactness boundary

- **System and certificate grammar.** Input is canonical LF-only ASCII
  `tekmerion-sparse-system/v1` with `claim=A-transpose-lambda-e`, explicit
  `dims=<facts>x<columns>` (checked against parsed columns), target form and
  contiguous `fact=f0..` forms.  Output is the canonical
  `tekmerion-native-arith-cert/v1` scaled identity `D * target = sum mu_i *
  fact_i` with SHA-256 payload digest; `solve` output for
  `montmul_n4.system` is byte-identical to the committed
  `research/fixtures/native-arith/montmul_n4.cert` (SHA-256
  `33e004aff18a04e61dcae6198c2be7cd9e2a5b569094b969ca5a2c1f51f1932e`).
- **Markowitz sparse rational elimination.** Exact rational sparse rows
  (`BTreeMap` over the shared atom/constant columns), forward elimination with
  Markowitz pivot selection minimising `(row_nnz - 1) * (col_nnz - 1)` over the
  active submatrix, exact back substitution, elimination/fill-in charging, and
  typed limit refusal.
- **Fraction-free Bareiss elimination.** Each equation row is scaled by the
  positive LCM of its rational denominators to an exact integer row; forward
  elimination with Markowitz pivot selection and exact division by the previous
  pivot at every update (including the RHS).  A failed exact division is a
  typed `exhausted` refusal, never a silently wrong answer.  Back substitution
  is exact rational.
- **Modular elimination + CRT/rational reconstruction.** Sparse elimination
  modulo 64 precomputed 61-bit primes, incremental CRT accumulation, a
  signed-integer candidate fast path plus rational reconstruction via extended
  Euclid with `|num|, den <= floor(sqrt(M/2))`.  Every candidate is passed
  through the same exact rational residual verifier before acceptance.  A
  rank-deficient/inconsistent reduction falls back to exact Markowitz; a
  candidate that does not verify keeps adding primes and stops with
  `exhausted` at `max_primes` (tested with `--max-primes 1` on a huge
  coefficient system: `REFUSED exhausted: stage=modular`, never a partial
  residue).
- **Adaptive choice and blocks.** Connected components of the bipartite
  fact/column graph are solved independently and reassembled (test fixture
  reports `blocks=2`).  `auto` runs a cheap structural Markowitz sparsity
  simulation and selects sparse Markowitz when the predicted update count is
  `<= 256` or `cols <= 8`, otherwise modular first with exact fallback.
  Bareiss and dense rational paths are explicitly selectable and benchmarked.
- **Independent exact final verification.** Every returned certificate is
  replayed both as `D * target - sum mu_i fact_i` directly from parsed forms
  and as row-wise sparse residual `D * e - A^T mu == 0` over QQ.  Failure of
  either refuses with `verification_failed`.  Typed refusals cover
  `inconsistent`, `nonintegral` (`--require-integral`), `exhausted`,
  `dimension_mismatch`, `malformed`, `non_canonical`, `digest_mismatch`,
  `unsupported_header`, `unsupported_claim`, `verification_failed`,
  `io_error`.
- **Trust boundary.** Standalone prototype under `tools/`, not a G3-proved
  checker and not wired onto the kernel verdict path.  Arithmetic reuses
  committed `exact_int.rs` read-only; the current finder
  `linear_certificate.rs` is included read-only only for `equiv`/`bench`
  comparison.  No HOL process was run.

## 4. Tests and actual command outputs

Built-in Rust unit tests (8 passed) and Python CLI tests (12 passed, run under
`tools/cap.sh --timeout 300 16G`):

```text
$ tools/cap.sh --timeout 300 16G -- python3 -m unittest tests.test_sparse_linear_cert -v
...
test_adversarial_corrupted_certificates_and_system_formats ... ok
test_block_decomposition_reports_two_blocks_and_exact_certificate ... ok
test_committed_montmul_fixture_is_byte_identical_and_equivalent ... ok
test_exhausted_limits_are_refusals_not_acceptances ... ok
test_fold4_fixture_equivalent_and_native_verified ... ok
test_inconsistent_and_obstructed_systems_refused ... ok
test_medium_and_large_sparse_systems_all_paths_agree ... ok
test_nonintegral_refusal_when_integrality_is_required ... ok
test_rational_input_system_certificate ... ok
test_rust_unit_tests_pass ... ok
test_single_prime_modular_speculation_is_refused_as_exhausted ... ok
test_small_rational_and_integer_systems ... ok

----------------------------------------------------------------------
Ran 12 tests in 4.034s

OK
cap.sh: group=1367987 rc=0 sampled_group_peak_rss_kb=336232 max_process_vmhwm_kb=353684 elapsed_s=4.078
```

Test coverage includes: committed montmul/fold4 fixtures with exact
equivalence to the current path (`same_scale=true same_coeffs=true
new_verified=true legacy_verified=true` for all of markowitz, bareiss, modular,
auto); small rational and integer systems; rational-coefficient input; medium
`20x20` and large `120x120` sparse systems with all paths emitting identical
certificates; block decomposition; inconsistent and obstructed systems
(including the real montmul system with net-top rows dropped, refused
`inconsistent`); nonintegral refusal; exhausted limits; single-prime modular
speculation refused; adversarial certificate corruption with digest resealed
(`verification_failed`), digest tampering, CRLF, missing newline, wrong
header/claim, dimension mismatch, malformed forms, unsorted atoms, unreduced
rationals, leading/negative-zero coefficients, unknown coefficient indices,
corrupted system formats and missing files; independent
`native_arith_check.rs` verification of generated certificates.

## 5. Benchmark and comparison with current committed path

All measurements were produced by `tools/sparse_linear_bench.py` under
`tools/cap.sh --timeout 900 16G` (available memory recorded before run:
`Mem: total 125 used 70 free 1 shared 0 buff/cache 51 available 54` GiB;
preflight `available_gb=54 required_available_kb=50331648 verdict=allow`), and
are committed in `research/receipts/xcii733-sparse-linear-benchmark.json`.
In-process timings are medians of the harness's `Instant` runs (10 iterations,
warmup 1 for committed fixtures; 1 iteration for the `120x120` stress system's
slow comparison; 3 iterations for rational stress).  `legacy` is the committed
current finder `linear_certificate::find_certificate`; `dense` is the
deliberately naive dense exact rational Gaussian-elimination baseline in the
tool.  Isolated RSS is `VmHWM` from one `solve` subprocess per solver
(includes process startup/parsing); `legacy` isolated RSS is an explicit
`null` because the committed finder is only measured in-process.

| system (`rows x cols`, nnz) | path | median ms | eliminations | fill-in | primes | isolated RSS KiB |
|---|---|---:|---:|---:|---:|---:|
| `montmul_n4.system` (224x124, 420) | auto (`auto:markowitz`) | 1.073 | 0 | 0 | 0 | 6172 |
| | markowitz | 0.873 | 0 | 0 | 0 | 6100 |
| | bareiss | 55.852 | 28347 | 0 | 0 | 6116 |
| | modular | 10.518 | 0 | 0 | 8 | 6160 |
| | dense baseline | 2.433 | 29539 | 0 | 0 | 6424 |
| | legacy current path | 18.675 | 5766 | 2974 | 0 | null |
| `fold4.system` (26x11, 43) | auto (`auto:markowitz`) | 0.057 | 0 | 0 | 0 | 3156 |
| | markowitz | 0.050 | 0 | 0 | 0 | 3172 |
| | bareiss | 0.206 | 233 | 0 | 0 | 3168 |
| | modular | 1.840 | 0 | 0 | 8 | 3180 |
| | dense baseline | 0.223 | 299 | 0 | 0 | 3176 |
| | legacy current path | 1.464 | 249 | 126 | 0 | null |
| `synthetic_sparse_120.system` (120x120, 294) | auto (`auto:modular`) | 1.110 | 543 | 232 | 1 | 4772 |
| | markowitz | 14.027 | 543 | 232 | 0 | 4780 |
| | bareiss | 9.170 | 20134 | 232 | 0 | 4796 |
| | modular | 0.989 | 543 | 232 | 1 | 4760 |
| | dense baseline | 31.169 | 17219 | 0 | 0 | 4932 |
| | legacy current path | 1140.245 | 48093 | 12253 | 0 | null |
| `synthetic_rational_20.system` (20x20, 326) | auto (`auto:modular`) | 1.926 | 1969 | 44 | 1 | 3388 |
| | markowitz | 80.060 | 1969 | 44 | 0 | 3356 |
| | bareiss | 4.769 | 2421 | 44 | 0 | 3360 |
| | modular | 1.916 | 1969 | 44 | 1 | 3332 |
| | dense baseline | 91.203 | 2725 | 0 | 0 | 3400 |
| | legacy current path | 631.462 | 11497 | 219 | 0 | null |

Honest scope: the committed fixtures show the sparse Markowitz path winning
because their structure admits Markowitz pivots with zero elimination updates
(estimate `0`), while the modular path pays eight 61-bit primes for the huge
`2^448`-scale integer coefficients (required by CRT reconstruction, not a
fail).  The stress systems show the adaptive choice switching to modular when
structural Markowitz fill is predicted (`543`/`1984` estimated ops): modular is
about `12.6x` faster than Markowitz on the `120x120` stress system and `41.6x`
faster on the rational `20x20` stress system, while the committed current path
is `1140.245 ms` and `631.462 ms` respectively.  These are isolated tool
timings against committed/fixture systems; **no HOL Light or kernel speedup
claim is made**.  The `legacy` isolated RSS is null (honest null: in-process
only); the `dense` baseline is our own naive baseline, not a historical
committed dense implementation.  `null` fields in the JSON report are explicit
and unexplained values are not imputed.

## 6. Resource record, proof access, lint, dashboard and blob sizes

Capped sessions from `.bench/t1111611/sessions.jsonl` (one benchmark-harness
session, one final benchmark JSON write, one full test run; all under
`tools/cap.sh 16G`; one heavy process at a time):

```text
$ python3 tools/session_budget.py --ledger .bench/t1111611/sessions.jsonl
kernel_sessions=3 elapsed_s=33.769 max_session_s=15.483 nonzero_rc=0
```

Final benchmark cap output:

```text
cap.sh: preflight memory available_gb=54 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
wrote research/receipts/xcii733-sparse-linear-benchmark.json (36379 bytes)
cap.sh: group=1367370 rc=0 sampled_group_peak_rss_kb=346364 max_process_vmhwm_kb=358184 elapsed_s=15.483
```

No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
`.bench/toplevel-thms/*.ml` was read, listed or used; no HOL run was performed.
`src/**` diff is empty and the frozen manifest/pin digests match the prior
XCII.732 values.

Pre-commit checks (actual; run on the receipt/TODO/dashboard tree before the
receipt commit; marginal-cost refresh follows in its own commit as in
T11.116.10):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
dashboard_check_rc=0
```

Blob-size check over the implementation and receipt paths (all below the
8,388,608-byte limit; exact output appended after staging):

```text
$ git ls-files -s -- $(cat /tmp/t1111611_paths.txt) | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done | sort -rn | head -30
1968342 TODO.md
128300 tools/sparse_linear_cert.rs
36379 research/receipts/xcii733-sparse-linear-benchmark.json
24545 tests/test_sparse_linear_cert.py
18624 research/receipts/xcii733-adaptive-sparse-linear-certificate.md
16070 tools/sparse_linear_bench.py
12437 research/fixtures/sparse-linear/montmul_n4.system
1985 research/fixtures/sparse-linear/fold4.system
1948 research/fixtures/sparse-linear/README.md
```

Max blob size 1,968,342 bytes (`TODO.md`) < 8,388,608-byte limit; the new
benchmark JSON is 36,379 B and the new tool is 128,300 B.

## 7. Honest limits and scope

- **Standalone prototype, not a proved checker.**  Exact replay over QQ is the
  acceptance predicate, but the parser, algorithms and `exact_int.rs` are not
  mechanically verified; a bug in them could affect acceptance.  The tool is
  not wired onto the kernel verdict path and makes no G3/soundness claim.
- **Modular path is speculative until exact verification.**  Modular residues
  never bypass the exact residual verifier; prime exhaustion, rank deficiency
  or inconsistent reductions fall back to exact Markowitz (or refuse), and
  single-prime runs on systems needing larger CRT reconstruction refuse
  `exhausted`.
- **Block decomposition only.**  Connected-block decomposition is implemented;
  a separate incremental factorisation/update API was not implemented and is
  reported as a null/out-of-scope item rather than claimed.
- **No coverage/reserve/HOL speed claim.**  No coverage cell, admission,
  reserve population, trusted base, frozen manifest or kernel semantics
  changed; proof exposure log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=3 elapsed_s=33.769 max_session_s=15.483 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
