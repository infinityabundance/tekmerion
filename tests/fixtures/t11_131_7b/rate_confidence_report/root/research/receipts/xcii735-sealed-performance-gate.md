# XCII.735 — Sealed performance regression and assurance gate

T11.116.16 (P0).  This receipt records the executable fail-closed sealed
performance regression and assurance gate (`tools/sealed_perf_gate.py`), its
machine-readable candidate manifest and report, its permanent tests, and one
real optimization run through the gate.  The run gates the committed
incremental DSFB (residual-directed discovery) residual-intelligence optimization (T11.116.12) against its
full-recomputation baseline on the committed `montmul_n4_missing_net_top12`
logical fixture.  No file under `src/` changed; no frozen sealed-clean
manifest/allowlist/meta or `research/sealed/frozen.json` changed; no human
proof path was read or listed (`research/axis-a/proof-consultations.jsonl` is
0 lines).  No coverage, admission, reserve, synthesis, soundness, HOL/kernel
speedup or G3-closure claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `5336be1f`
  (`5336be1f33f14315592cde73923ebdf1ef872be3`)
- supersedes: []
- superseded_by: null
- Task: T11.116.16 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.16, decisions 0010/0014,
  XCII.732/733/734, `tools/acceleration_policy.py`,
  `tools/sealed_clean_image.py`, `tools/library_trust_guard.py`,
  `tools/instruction_sim_cache.py`, `tools/lemma_cache.py`,
  `tools/native_arith_check.rs`, `tools/incremental_dsfb.rs`,
  `tools/sparse_linear_cert.rs`, `tools/cap.sh`, `tools/session_budget.py`

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=5336be1f33f14315592cde73923ebdf1ef872be3 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added `tools/sealed_perf_gate.py` with the 12 required gate fields and
fail-closed decision logic, `tests/test_sealed_perf_gate.py` (11 tests),
`research/sealed/perf-gate-candidate-incremental-dsfb.json` and
`research/receipts/xcii735-sealed-performance-gate-report.json`; the real gate
run on the committed incremental-DSFB optimization passed **12/12** fields
with 0 no-claims and 0 failures, independently verified certificate digest
`c450187c...` (`native_arith_check` rc=0; resealed wrong-coefficient control
refused rc=1), reproduced the exact certificate across 22 fresh process runs,
ran the 52-test existing contamination/sealed boundary suite with 0
failed/skipped, reported cold and warm benchmarks (warm median
`5.501493 ms` vs `53.903819 ms`, `9.798035x`) and peak RSS (max `5852 KiB`),
and supported the improvement with 11/11 paired wins and exact two-sided sign
test `p=0.0009765625`; no `src/**` or frozen-pin change.

## 2. Files added (implementation commit `5336be1f`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `tools/sealed_perf_gate.py` | fail-closed gate coordinator reusing existing policy/checker/caches/guard/auditor/native verifier/tests | `a5b0a55a417f679931168790b0781246546fd96f773f487b5d849f4c60258b4e` |
| `tests/test_sealed_perf_gate.py` | 11 tests: fail-closed decision, unsafe candidate refusal, obligation/G3 regression detection, tamper construction, contamination wiring, isolation refusals, reduced end-to-end run | `b00f752d4046e47bbd6e9ecbf60fd7bd428799e37106b7e67326d612b616f434` |
| `research/sealed/perf-gate-candidate-incremental-dsfb.json` | candidate manifest: sealed mode, base `34b442a7`, 16G single heavy process, 11 samples / warmup 2 / iterations 15 | `09768462a87d1bc1442dcb622d4c643fdeb234793c2031c9e9a5f61c7fab7274` |
| `research/receipts/xcii735-sealed-performance-gate-report.json` | machine-readable report with all fields, evidence, command results, adversarial checks, benchmarks and statistics (104,786 B) | `b69c02f73eef34150bd697614b5d511120e22a4e0656724dcfe54fba2f6ef616` |

No `src/**` file changed (no refreeze/identity protocol triggered):

```text
$ git --no-pager diff --name-only 34b442a7 5336be1f -- src | wc -l
0
```

Frozen pins were verified unchanged (same digests as XCII.732–734) and the
gate verifies them relative to `base_ref`:

```text
$ sha256sum research/sealed/sealed-clean/allowlist.json research/sealed/sealed-clean/manifest.arm.json research/sealed/sealed-clean/manifest.x86.json research/sealed/sealed-clean/meta.arm.ml research/sealed/sealed-clean/meta.x86.ml research/sealed/frozen.json
8109a809b0cb18c00da267084f47fdf025ee99242f055e264df91819145de4ab  research/sealed/sealed-clean/allowlist.json
6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e  research/sealed/sealed-clean/manifest.arm.json
e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e  research/sealed/sealed-clean/manifest.x86.json
93357596d377e8bd7eadef12fe7a0135aa92b94d456a634d7f554642fc4152d7  research/sealed/sealed-clean/meta.arm.ml
638fd71d913e44b568fbba27ebcccf568e9ae48f3d6f2f6fb27f7ee88c52cb17  research/sealed/sealed-clean/meta.x86.ml
72e6efc58412a0ca3656b6257546c01d6a1961cb4a1a2a4a2bc59e0f87ea0578  research/sealed/frozen.json
```

## 3. Gate fields, reuse and actual results

The gate fails closed: every one of the 12 required fields must be `pass`,
except `improvement_statistically_supported`, which may be an explicit
`no-claim` only with `claim: null` and a non-empty reason; missing fields,
failed fields, or failed additional constraints refuse the run.  Each check
reuses existing repository machinery rather than duplicating it.

| required field | mechanism / reuse | actual result |
|---|---|---|
| `accepted_obligations_no_regressions` | `git show base:research/axis-a/coverage.csv`, `coverage-summary.json`, `obligations.json` | base/current accepted `279/279`, regressions `[]`, removed `[]`, summary matches CSV, `232` obligations present, 0 downgraded |
| `mathematical_conclusions_unchanged` | optimized `incremental` vs baseline `full_recompute` run JSON + certificate bytes + committed XCII.734 report | equal conclusion and certificate bytes; committed mismatch fields `[]`; accepted `[1,5,2,3,4,11,12,10,9,6,7,8]`, rejected `101`, rank `124`, nullspace `100`, digest `c450187c...`, coeffs `116`, scale `1` |
| `certificate_validity_independently_checked` | compiled `tools/native_arith_check.rs` (sha `b5e8bf77...`) verifies producer certificate; resealed wrong coefficient control | rc `0` `VERIFIED kind=scaled-linear-identity facts=124 nonzero_coeffs=116 atoms=224 scale=1 payload_bytes=21944 digest=c450187c...`; tampered rc `1` `REFUSED identity_mismatch: term t0_0: lhs=0/1 rhs=1/1` |
| `canonical_evidence_reproducible` | 11 optimized + 11 baseline fresh process runs; repeat JSON/certificate bytes compared and against committed report | repeat JSON equal; all 22 certificate bytes sha256 `c19f91c28e25ba3588f310202590158502f9c913915df80dc07fa26b3f75b7b5`; committed baseline match |
| `permitted_dependencies_unchanged` | `Cargo.toml`, `Cargo.lock`, frozen pins relative to base; `tomllib` closure vs `frozen.json`; `acceleration_policy.validate`; source `#[path]`/`use` scan | pinned changed `[]`, `11` deps match frozen closure, `src_changed []`, `frozen_identity_changed false`, policy validate ok, manifests verified `2`, path ref `../src/tools/arith_derive/exact_int.rs` in-repo, new external uses `[]` |
| `sealed_information_flow_no_new_channels` | `acceleration_policy.validate_policy` + `check_server_enforcement` + `check_environment` + `check_prohibited_text`/channel scan + firing control | policy ok, server/driver/guard enforcement ok, current env `87` vars and child env `7` vars accepted, source scan hits `[]`, firing-control rows `2/2` identical and matches committed XCII.724 (`verdict_identical=true`, `mismatching_rows=0`) |
| `task_isolation_preserved` | `acceleration_policy.check_isolation` on all 22 actual run-job witnesses + server enforcement + existing image audit for arm/x86 | `22` jobs accepted, inherited FDs empty, private temp dirs, server markers ok; arm and x86 prebuilt image audits `SEALED_CLEAN_IMAGE_AUDIT_OK` (`6a11b3ea...`, `e2536457...`); live fork/parallel selftests not rerun (existing controls) |
| `contamination_tests_pass` | existing suite `tests.test_acceleration_policy`, `test_instruction_sim_cache`, `test_lemma_cache`, `test_sealed_clean_image`, `test_sealed_clean_batch`, `test_mont_help_preloaded_image` | `52` tests ran, `52` passed, `0` failed, `0` skipped, rc `0`, all 11 expected attack tests present |
| `cold_and_warm_benchmarks_reported` | cold = first fresh process per mode; warm = tool `bench --warmup 2 --iterations 15 --json` | cold optimized `0.006162 s` (RSS `4292 KiB`), baseline `0.050195 s` (RSS `4768 KiB`); warm incremental median `5.501493 ms`, full median `53.903819 ms`, speedup `9.798035x`, ops reduction `11.071871x`, certificate digests equal `true` |
| `peak_memory_measured` | tool `VmHWM` (`peak_rss_kb` on cold runs, `process_peak_rss_kb` on warm bench) | cold optimized `4292 KiB`, cold baseline `4768 KiB`, warm bench process `5852 KiB`; max `5852 KiB` (per-process, not tree aggregate) |
| `improvement_statistically_supported` | 11 paired fresh-process samples with deterministic alternating order; exact two-sided sign test | optimized median `6.184 ms`, baseline median `50.78 ms`; median speedup `8.145894x` (min `7.572554x`, max `8.399474x`); positive `11`, negative `0`, ties `0`, `p=0.0009765625 < 0.05`; terms `3715` vs `41132`; supported `true` |
| `g3_soundness_obligations_preserved_or_strengthened` | A6 assumption, issuance gates G02/G03/G07, G3-related obligations, G3/A6 fault entries relative to base | A6 preserved `true`; G02 `partial`, G03 `satisfied`, G07 `unsatisfied` preserved with reasons; `10` G3 obligations unchanged, strengthened `0`; fault entries `FM-03`, `FM-06` unchanged; no G3 closure claimed |

Additional constraints checked by the gate: proof-access status reports
`content_read=false`, `locked=true` and exposure log `0` lines; candidate
source is `112,297 B`, below the `8,388,608 B` blob limit; the candidate
declares `cap_gb=16` and a single heavy process.

### Adversarial contamination checks and refusals

The gate requires all 11 named attack tests in
`tests/test_acceleration_policy.py` and all 52 tests in the six-module
contamination/sealed boundary suite to pass.  The permanent tests reuse the
existing checkers/loaders/guard and assert named fail-closed refusals for:
prohibited theorem names (`prohibited-theorem-name`), poisoned
instruction/lemma caches (`entry-hash-mismatch`, `payload-hash-mismatch`,
`malformed-entry`), modified image manifests (`manifest-sha256-mismatch`,
`freeze-digest-mismatch`), inherited file descriptors
(`inherited-fd-open`), shared/non-private temp directories
(`shared-temp-directory`, `workdir-not-0700`, `workdir-not-fresh`,
`scratch-not-purged`, `cross-worker-path-overlap`), prohibited environment
variables/value tokens/theorem names (`prohibited-env`,
`prohibited-env-value-token`, `prohibited-theorem-name-in-env`),
cross-worker channels/setsid/parent mutation/duplicate PIDs
(`cross-worker-channel`, `cross-worker-process-group`,
`plugin-loaded-in-parent`, `parent-state-mutated`, `cross-worker-pid-duplicate`),
cross-task cache reuse (`sealed-cross-task-reuse`), `Mont_help`/preloaded
image (`preloaded-image-forbidden`, `prohibited-module-name`,
`prohibited-file-name`), sealed provenance failure
(`sealed-provenance-refused`), and cached-vs-uncached firing-control
identical rows.  The gate's own tests additionally assert that adversarial
isolation witnesses for inherited FDs, shared temp dirs, non-0700 scratch,
setsid, cross-worker channels and `LD_PRELOAD` are refused by the gate's
`task_isolation_preserved` field.

## 4. Actual commands and outputs

Final gate run (available memory preflight `48 GiB >= 3 × 16 GiB`; one heavy
process at a time):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11111616/final_clean_sessions.jsonl tools/cap.sh --timeout 300 16G -- python3 tools/sealed_perf_gate.py run --candidate research/sealed/perf-gate-candidate-incremental-dsfb.json --workdir .bench/t11111616/gate --out research/receipts/xcii735-sealed-performance-gate-report.json
cap.sh: preflight memory available_gb=48 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
sealed_perf_gate: ok=true passed=12/12 no_claim=[] failed=[] missing=[] extra_failed=[]
cap.sh: group=1477976 rc=0 sampled_group_peak_rss_kb=288968 max_process_vmhwm_kb=315616 elapsed_s=5.621
```

New tests (`11 passed`):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11111616/final_clean_sessions.jsonl tools/cap.sh --timeout 300 16G -- python3 -m unittest tests.test_sealed_perf_gate -v
test_contamination_suite_runs_and_covers_required_attacks (tests.test_sealed_perf_gate.AdversarialGateTests.test_contamination_suite_runs_and_covers_required_attacks) ... ok
test_gate_isolation_check_refuses_adversarial_witnesses (tests.test_sealed_perf_gate.AdversarialGateTests.test_gate_isolation_check_refuses_adversarial_witnesses) ... ok
test_real_gate_reduced_samples_end_to_end (tests.test_sealed_perf_gate.AdversarialGateTests.test_real_gate_reduced_samples_end_to_end) ... ok
test_candidate_validation_refuses_unsafe_manifests (tests.test_sealed_perf_gate.GateDecisionTests.test_candidate_validation_refuses_unsafe_manifests) ... ok
test_decision_fails_closed_on_missing_or_failed_fields (tests.test_sealed_perf_gate.GateDecisionTests.test_decision_fails_closed_on_missing_or_failed_fields) ... ok
test_no_claim_requires_explicit_null_and_reason (tests.test_sealed_perf_gate.GateDecisionTests.test_no_claim_requires_explicit_null_and_reason) ... ok
test_required_fields_are_complete_and_unique (tests.test_sealed_perf_gate.GateDecisionTests.test_required_fields_are_complete_and_unique) ... ok
test_sign_test_and_median (tests.test_sealed_perf_gate.GateDecisionTests.test_sign_test_and_median) ... ok
test_tampered_resealed_certificate_changes_math_and_reseals (tests.test_sealed_perf_gate.GateDecisionTests.test_tampered_resealed_certificate_changes_math_and_reseals) ... ok
test_accepted_obligation_regression_is_detected (tests.test_sealed_perf_gate.RepositoryCheckTests.test_accepted_obligation_regression_is_detected) ... ok
test_g3_weakening_is_detected (tests.test_sealed_perf_gate.RepositoryCheckTests.test_g3_weakening_is_detected) ... ok

----------------------------------------------------------------------
Ran 11 tests in 6.755s

OK
cap.sh: group=1478629 rc=0 sampled_group_peak_rss_kb=321756 max_process_vmhwm_kb=324528 elapsed_s=6.802
```

Full Python discovery (`332 tests, skipped=1`; the skip is the pre-existing
audit-hook skip in `test_xcii710_event_trace.py`):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11111616/final_clean_sessions.jsonl tools/cap.sh --timeout 300 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
...
----------------------------------------------------------------------
Ran 332 tests in 42.671s

OK (skipped=1)
cap.sh: group=1479775 rc=0 sampled_group_peak_rss_kb=406388 max_process_vmhwm_kb=360316 elapsed_s=42.747
```

Session ledger (7 capped sessions: gate, targeted tests, full discovery, and
four nested capped child invocations recorded through the inherited ledger;
all `rc=0`, no cap fired):

```text
$ python3 tools/session_budget.py --ledger .bench/t11111616/final_clean_sessions.jsonl
kernel_sessions=7 elapsed_s=55.757 max_session_s=42.747 nonzero_rc=0
```

Proof access/exposure (§4/§7):

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
```

Pre-commit checks (actual; receipt_lint and dashboard check on the
receipt/TODO/dashboard tree before the receipt commit; marginal-cost refresh
follows in its own commit as in prior receipts):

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

Blob-size check over the implementation/report/receipt paths (all below
8,388,608 bytes; exact staged output):

```text
$ git ls-files -s -- TODO.md research/DASHBOARD.md research/dashboard.json tools/sealed_perf_gate.py tests/test_sealed_perf_gate.py research/sealed/perf-gate-candidate-incremental-dsfb.json research/receipts/xcii735-sealed-performance-gate-report.json research/receipts/xcii735-sealed-performance-gate.md | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done | sort -rn
1970563 TODO.md
104786 research/receipts/xcii735-sealed-performance-gate-report.json
77944 tools/sealed_perf_gate.py
67223 research/dashboard.json
41143 research/DASHBOARD.md
20087 tests/test_sealed_perf_gate.py
19742 research/receipts/xcii735-sealed-performance-gate.md
1206 research/sealed/perf-gate-candidate-incremental-dsfb.json
```

## 5. Honest limits and scope

- **Policy plus executable tests, not a MAC or formal noninterference proof.**
  The gate composes existing hash/namespace/policy/isolation checks and the
  adversarial suite; it does not prove noninterference, does not defend against
  an arbitrary modified binary or out-of-band channel, and does not replace the
  live fork/parallel selftests (`tools/sealed_clean_fork_selftest.py`,
  `tools/sealed_clean_parallel_selftest.py`), which were not rerun here.
- **One supported candidate kind.**  This version implements the
  `incremental_dsfb` candidate description over committed logical fixtures;
  other optimizations need their own candidate manifest/adapter and must still
  satisfy every gate field.  No claim is made for unmeasured optimizations.
- **Benchmark scope.**  Cold is the first fresh process per mode;
  warm is the tool's in-process warmup/iterations benchmark.  `full_recompute`
  is the prototype's internal baseline, not a historical solver.  No HOL Light
  or kernel timing, coverage, admission, reserve, synthesis, soundness or G3
  closure is claimed.
- **Memory measurement.**  Peak memory is the tool process's own `VmHWM`
  (`/proc/self/status`), not aggregate tree accounting; the outer `tools/cap.sh
  16G` remains the process-tree safety control and the run was single heavy
  process.  Available memory was `48 GiB` (the `3 × 16 GiB` preflight minimum).
- **Statistical scope.**  The improvement claim is scoped to this fixture,
  tool source, sample count (`11`), and the paired fresh-process protocol;
  `p=0.0009765625` is an exact sign test over those pairs, not a general
  guarantee.
- **No coverage/reserve claim, no human proof access.**  `src/**` and frozen
  manifests/metas unchanged; proof exposure log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=7 elapsed_s=55.757 max_session_s=42.747 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
