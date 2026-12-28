# T11.139.35 — Sanctioned admission to 286/898 and target-identity-only refreeze

- **Status:** working tree; not committed or pushed by the subagent (orchestrator handles
  version control).
- **Date:** 2026-12-28
- **Branch / starting HEAD:** `staging`, `6af84cc2` (the admission transaction was applied on
  top of `64efba99`; the checkpoint commit `6af84cc2` recorded the applied ledger and
  admission evidence).
- **Scope:** complete the decision-0042/0043 sanctioned admission of
  `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT`,
  `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` and
  `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT`; refresh the derived
  registries and live-state tests/fixtures; perform the target-identity-only refreeze
  required by the admission; record the decision and outcome. No engine, bridge,
  coverage procedure, protected-target access or held-out evaluation change.
- **Receipt:** this file, with verbatim measurements under
  `research/receipts/t11_139_admission35_measurements/` (`post_apply/`,
  `post_apply2/`, `post_apply2_regenerate/`; individual files < 8 MiB; the
  oversized intermediate failing full-suite log is omitted from the evidence set).

## 1. Disclosures and compliance

**Python rule (AGENTS.md section 11).** No Python was used by the subagent to write,
edit, build, test, measure or verify any result. No `.py` file was edited. The
decision-0043 isolated official-evaluator receipts were produced by the orchestrator
before this handoff under the explicit Python exception (external judge under
`bwrap --unshare-net`, repository read-only, `.bench` writable); no new interpreter
execution was part of the admission transaction or its verification. **One-line
disclosure:** one orchestrator shell probe invoked `python3 --version` while checking
the host; output `Python 3.14.10` was unused, no result depends on it, and all
subsequent work stayed shell/Cargo/rustc/committed Rust binaries. `jq` was used only
to read JSON receipts.

**Protected/historical state.** No held-out/sealed target was accessed, probed or spent.
The protected query `research/sealed/queries/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt`
was never read, printed, changed or committed. `research/sealed/frozen.json` was
regenerated target-identity-only (decision 0046 below); the sealed T11.139.40
preregistration and outcome evidence remain pinned to freeze `4d3458d8…` and are
untouched. The historical 279-row regression manifest, 279-row measurements, and
all 283-era receipt prose remain untouched. `research/axis-a/coverage.csv` and
`coverage-summary.json` were written only by the sanctioned native transaction.
Pre-existing untracked files `Tekmerion 898 proof compiler roadmap.md` and
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` were not
touched.

**Resource/cap facts.** `free -g` before admission checks/apply: total 125, used 33,
available 94 GiB; cap preflight 16G → required 48 GiB, verdict `allow`. Admission
check cap line: `cap.sh: group=421911 rc=0 sampled_group_peak_rss_kb=839840
max_process_vmhwm_kb=778656 elapsed_s=641.187`. Admission apply cap line:
`cap.sh: group=520934 rc=0 sampled_group_peak_rss_kb=850404 max_process_vmhwm_kb=777684
elapsed_s=641.014`. Later regeneration/full-suite runs recorded available
79–82 GiB; full-suite cap line: `cap.sh: group=2183447 rc=0
sampled_group_peak_rss_kb=1521480 max_process_vmhwm_kb=1438012 elapsed_s=1034.468`.
All heavy commands ran one at a time through `tools/cap_cargo.sh`/`tools/cap.sh` at 16G
(or 4G for the small native rehearsal/audit); no cap fired in the final runs and no
override was used.

## 2. Candidates, fresh kernel verdicts and transaction

All three candidates passed the deterministic expected-statement derivation, object
binding, frozen release-emitter re-emission, fresh sealed kernel `CheckedVerdict`
(`hyp=0 frees=0 mask=[1,2,3]`), and the established decision-0042/0043 evidence cycle.
Fresh capture evidence:

| task | answer bytes / SHA-256 | conclusion SHA-256 | object SHA-256 |
| --- | --- | --- | --- |
| `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT` | 821,745 B / `e5407bc8…` | `4826f38c…` | `de302303…` |
| `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | 496,672 B / `86e2e86b…` | `36755b4e…` | `b316e5eb…` |
| `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` | 496,692 B / `145240ef…` | `5c758dfd…` | `b8ea891e…` |

`research/receipts/t11_138_admission_verdicts.csv` records the three new `OK` rows
(latest-transaction semantics; see section 10 limitation). The orchestrator ran the
decision-0043 isolated official evaluator for all three as an external judge; each
`research/receipts/t11_139_official_eval/<slug>.json` records
`verdict=OK`, `judge.content=OK` under the `bwrap --unshare-net` read-only
repository isolation command (receipt SHA-256: `x86__bignum_tomont_p256_alt…`
`7eab0b23…`, `x86__bignum_cmul_p256…` `ad28a929…`,
`x86__bignum_cmul_p256_alt…` `afc8769a…`). Evidence for each judge is
`research/receipts/t11_139_official_eval/evidence/<slug>/`.

**Defect exposed and fixed before the second check.** The first `--check` run
(`check_first.out`) refused on `duplicate-key:t11_139_extension` in the append-only
replay because `append_replay_rows_and_extension` always reused the fixed extension
key. `src/tools/admission_lifecycle.rs` now chooses the next unique key
(`t11_139_extension_2`, `_3`, …) across existing transactions; regression test
`replay_append_chooses_unique_extension_key_across_transactions` in
`tests/t11_139_admission_lifecycle.rs` passes (`9 passed; 0 failed`).

Verbatim check/apply results (saved under
`research/receipts/t11_139_admission35_measurements/`):

```text
$ target/debug/admit_candidates --root . --tasks <three tasks>
cap.sh: preflight memory available_gb=94 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
admit_candidates: checking x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT
admit_candidates: checking x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT
admit_candidates: checking x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT
admit_candidates: all 3 candidates pass; check-only mode (use --apply to transact)
cap.sh: group=421911 rc=0 sampled_group_peak_rss_kb=839840 max_process_vmhwm_kb=778656 elapsed_s=641.187

$ target/debug/admit_candidates --root . --tasks <three tasks> --apply
=== admitted 3
  admit x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT
  admit x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT
  admit x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT
coverage_before_sha256 0fa5aa538cd00569a013d9e9ae5227e9633257baba668e49d2c23c9130f783ea
coverage_after_sha256 5c7edd2900286ce4287fbd3f80b7cc20b85389c9a7937183c5e42db38a99d30c
transaction research/receipts/t11_138_admission_transaction.json
cap.sh: group=520934 rc=0 sampled_group_peak_rss_kb=850404 max_process_vmhwm_kb=777684 elapsed_s=641.014
```

The transaction records `applied=true`, `coverage_before_sha256 0fa5aa53…`,
`coverage_after_sha256 5c7edd29…`, `audit_sha256 33b8cd03…`,
`replay_sha256 6d84ad42…`, `current_emission_sha256 3d5f5a41…`,
`staged_expected_rows=3`, `staged_artifact_rows=3`,
`evidence_dimensions_rows=3`, `evidence_keys_rows=3`.

After the transaction: **286 / 898 official accepted (31.85%)**, ARM 129 / 463,
x86 157 / 435, 0 failures, **612 unsupported**; `coverage.csv` SHA-256
`5c7edd29…`; `coverage-summary.json` SHA-256 `6a63cc4d…`; provenance **136 structural
/ 78 ported / 72 mixed**; construction **242 generated / 44 transplanted**; solver
**212 solver-free / 74 solver-assisted**. Strict self-containment:
`answer_self_containment --root . --check` →
`answer_self_containment: OK accepted=286 self_contained=253 unbound_rows=33
distinct_unbound=12`, and `self_containment_status --root . --check` →
`self_containment_status: OK official_accepted=286 self_contained_accepted=253
pending_repair_unbound=33 strict_headline='253 self-contained accepted + 33 pending repair'`.
Clean-provenance remains separately **1** (post-lock boundary 10, excluded 9).

## 3. Authority separation and source/test changes

Live-state snapshots and hardcoded legal constants were updated only where justified;
independent authorities and fail-closed negative controls were retained.

- `src/tools/admission_lifecycle.rs`: unique append-only replay extension key across
  transactions (above); test added in `tests/t11_139_admission_lifecycle.rs`.
- `src/tools/self_containment_status.rs`: live snapshot constants updated to
  `EXPECTED_ACCEPTED_ROWS=286`, `EXPECTED_SELF_CONTAINED=253`,
  `EXPECTED_PENDING_REPAIR=33`; report note now derives `{accepted}/{total}`.
- `src/tools/pending_repair_ledger.rs`: official-coverage wording derives
  `{accepted}/{total}` instead of literal `283/898`; markdown coverage line uses the
  report headline.
- `src/tools/self_containment_repair.rs`: strict statement derives the current
  `official_accepted` count instead of literal `283`.
- `src/tools/sampled_mutation.rs`: live population constants/fields — eligible
  250→253, total admission rows 283→286, excluded 33 unchanged; derived from the
  admission status in the sample report.
- `src/tools/dependency_closure.rs`: `ACCEPTED_ROWS` 283→286.
- `src/tools/priority_order_ledger.rs`: unsupported-task wording now derives
  `{total}`/`{unsupported}` from `coverage.csv` (612) instead of literal `615`.
- `src/tools/cli_support.rs`, `src/tools/cli_discovery.rs`, `src/bin/tekmerion.rs`:
  public description 283/898→286/898.
- `src/tools/template_provenance.rs`: added explicit audited
  `--refresh-evidence PATH` mode (with a fail-closed test in
  `tests/t11_131_8g_batch/template_provenance.rs`); `--write`/`--check` semantics
  unchanged. It is used only for a named evidence path, never silently, and
  regenerates `hand-choices.csv`.

**Target-identity-only refreeze (decision 0046).** The three admitted rows append to
`research/axis-a/expected-statements.csv` and `research/axis-a/artifact-bindings.csv`,
which freeze v2 binds. The native verifier refused on exactly four target-identity
fields (bytes/SHA-256 of those two CSVs). The engine was not changed: the 19-source
construction closure `ff05e56c…`, release `emit` `d703b3b4…` and `emit_x86`
`2a6a5706…` are unchanged. `target/debug/freeze_sealed_engine --out
research/sealed/frozen.json` produced
`1a38675426b564b6402170c0076e5907f5530026c50d450011a96ae87e3615f6` (old
`4d3458d8…`), `--verify` prints `verify=ok`; decision 0046 records the rationale and
ripple. The ripple was native and digest-only: the seven admitted construction
records whose evidence cites `frozen.json` were re-bound via
`template_provenance --root . --refresh-evidence research/sealed/frozen.json`
(`records updated=7`); `tests/fixtures/t11_131_7h/{xcii703.json,cli_refusals.json}`
pins updated to `1a386754…`; `research/receipts/t11_118_18-entrypoint-rehearsal.json`
`frozen_sha256` fields updated after native `reserve_entrypoint_reachability rehearse`
reruns for both private witnesses (all other fields unchanged; audit rc=0).
`research/sealed/ots-snapshots/manifest.json` now records the current active reserve
`8f82dd71…` (31 tasks, 9 spent; v6 archive `8341623d…`; historical `.ots` anchors
untouched). The historical sealed T11.139.40 preregistration remains pinned to
`4d3458d8…` and is preserved.

**Live-state tests and fixtures.** Test expectations that encode live coverage were
updated to 286/253/33/612 without weakening assertions: `axis_a_ledger`,
`evidence_lifecycle`, `t11_118_18_entrypoint_reachability`,
`t11_118_19_production_convergence`, `t11_120_8_pending_self_containment_repair`,
`t11_120_math_dependency_metrics`, `t11_124_memory_*`,
`t11_139_admission_lifecycle`, `t11_131_2a_reference_api_core`,
`t11_131_6a_corpus_sealed_tools`, `t11_131_6e_mutation_redteam_reserve`,
`t11_131_8a_batch/{measurement_reports,sealed_evidence}`,
`t11_131_8b_batch/{rate_confidence_report,spent_eligibility}`,
`t11_131_8c_batch/{doctrine_progress,self_containment_status}`,
`t11_131_8d_batch/coverage_frontier`,
`t11_131_8f_batch/{pending_repair_ledger,reserve_populations,reserve_scope,sampled_mutation}`,
`t11_131_8g_batch/{research_dashboard,template_provenance,t11_118_5_void_attempt2}`,
`t11_133_1_cli_discovery`, `t11_133_9_evidence_intelligence`,
`t11_136_4_ots_snapshots`, `xcii218_sealed_targets`, `xcii30_identity`. Historical
279-row gates and 279/283-era receipts were not edited. Fixtures were regenerated
only by native tools and refreshed through `fixture_refresh` with written reasons in
`research/fixture-refresh-manifest.json` (`fixture_refresh --check` →
`fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json`).

## 4. Derived-registry refresh (native tools only)

After the apply and the refreeze/docs provenance changes, the derived chain was rerun
natively in dependency order; every final `--check` is rc=0 (`post_apply2/` and
`post_apply2_regenerate/` hold verbatim outputs). Selected verbatim lines:

```text
clean_provenance_status: OK official_accepted=286 strict_self_contained=253 included=1 post_lock_rows=10 excluded=9 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
math_dependency_metrics: OK json=research/axis-a/math-dependency-compression-metrics.json md=research/axis-a/math-dependency-compression-metrics.md L_math=3.530864
pending_repair_ledger: OK pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=286/898 dry_run_unchanged=true
self_containment_repair: OK plan drift=false
research_dashboard: OK (accepted=286/898, unsupported=612; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
doctrine_progress: OK accepted=286/898 unsupported=612 strict_self_contained=253 pending_repair=33 clean_provenance=1 best_completed_raw_ratio=1.211876x ladder_any_met=False
coverage_frontier: OK (total=898 accepted=286 unsupported=612 classified=612 capabilities=9)
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True
rate_confidence_report: check=ok rates=28 not_converted=9 json=research/axis-a/rate-confidence-intervals.json md=research/axis-a/rate-confidence-intervals.md
current_evidence: BASE_ROWS 286 / EVENTS_APPLIED 172 / REJECTIONS 0 / ACCEPTED_TASKS 286 / RESOLVED_IDENTITIES 286 / MISSING 0
lifecycle_perf_receipt: check=ok
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap
t11_128 doctrine-laws: check ok (baseline item_count=116)
port_inventory: OK; port_acceptance: OK; port_parity: OK; todo_index: OK
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json
```

`template_provenance --root . --check` remains rc=1 with the **pre-existing**
fail-closed census drift
`CENSUS ERROR current-emission.csv emitter_source_sha256 is stale:
recorded=['0e49161b…', '4d2c222e…', '877fc9b8…'] current=493ba6e6…`
(disclosed in T11.139.14 and unchanged; no hand-edit of the census). It is not a
cargo test. Regenerated derived outputs include
`research/axis-a/{answer-self-containment,self-containment-admission-status,clean-provenance-status,evidence-record-completeness,template-provenance,template-provenance-rows,math-dependency-compression-metrics,rate-confidence-intervals,coverage-lattice,coverage-frontier,coverage-frontier-metamorphic,capability-dependency-graph,capability-portfolio,performance-ambitions,priority-order-ledger,mathematical-memory-ledger,lifecycle-perf-receipt,evidence-dimensions,expected-statements,artifact-bindings,current-emission}.*`,
`research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`,
`research/doctrine-progress.{json,md}`, `research/doctrine-laws-todo-baseline.json`,
`research/todo-index.{json,md}`, `research/rust-port-{inventory,acceptance-matrix}.*`,
`research/axis-a/coverage-by-{op,family}.csv`,
`research/axis-a/arm-registry-coverage.{json,md}` and the new construction/observation/
text-provenance/admission records for the three rows.

## 5. Tests (verbatim result lines)

Targeted previously-failing targets after the refreeze/README update:

```text
axis_a_ledger: ok. 7 passed; 0 failed; 0 ignored
readme_release_identity: ok. 3 passed; 0 failed; 0 ignored
t11_118_18_entrypoint_reachability: ok. 4 passed; 0 failed; 0 ignored
t11_131_7h_experiments_batch3: ok. 11 passed; 0 failed; 0 ignored
t11_131_8f_python_test_batch: ok. 236 passed; 0 failed; 0 ignored
t11_131_8g_python_test_batch: ok. 133 passed; 0 failed; 0 ignored
t11_136_4_ots_snapshots: ok. 2 passed; 0 failed; 0 ignored
t11_139_25_freeze_completeness: ok. 9 passed; 0 failed; 0 ignored
xcii228_sealed_freeze: ok. 5 passed; 0 failed; 0 ignored
```

After the native regeneration chain, all 12 targets that were stale after the
README/TODO/CHANGELOG/refreeze provenance moved pass:
`t11_120_math_dependency_metrics` (2), `t11_128_doctrine_laws` (4),
`t11_131_2b_evidence_dimensions` (12), `t11_131_3_measurement_tools` (13),
`t11_131_5_governance_tools` (10), `t11_131_8a_python_test_batch` (104),
`t11_131_8c_python_test_batch` (135), `t11_131_8d_python_test_batch` (195),
`t11_131_8e_python_test_batch` (249), `t11_131_8f_python_test_batch` (236),
`t11_131_8g_python_test_batch` (133), `t11_131_9_port_parity` (2),
`t11_132_4_port_acceptance` (2). (First full-suite attempt exposed one stale
`mathematical-memory-ledger` digest; it was regenerated natively; the attempt is
preserved as `post_apply2_regenerate/full_cargo_test_no_fail_fast_final3_attempt1.out`.)

**Final full no-fail-fast suite** (command
`tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline --no-fail-fast`,
output `post_apply2_regenerate/full_cargo_test_no_fail_fast_final3.out`):

```text
targets_with_test_result=570 passed=4725 failed=0 ignored=9 measured=0 filtered=0
cap.sh: group=2183447 rc=0 sampled_group_peak_rss_kb=1521480 max_process_vmhwm_kb=1438012 elapsed_s=1034.468
```

Every one of the 570 `test result:` lines reports 0 failed; 9 ignored are the
pre-existing documented ignored tests. `cargo test` rc=0.

## 6. Documentation and queue updates

`README.md` live counters and the new T11.139.35 milestone paragraph, `CHANGELOG.md`,
`TODO.md` (item removed; moved to `research/todo-archive/T11.139.md` as done),
`research/decisions/0046-refreeze-after-admission-to-286.md`, and
`research/todo-index.{json,md}` were updated. `receipt_lint` is expected clean; the
receipt and all new evidence files are under 8 MiB.

## 7. Honest limits and follow-ups

1. `template_provenance --root . --check` still fails closed on the pre-existing
   `current-emission.csv` emitter-source census drift (recorded identities are stale
   relative to the current source tree). This predates T11.139.35 and is not
   hand-edited; a sanctioned re-emission census refresh remains a separate task.
2. The existing admission tool writes `research/receipts/t11_138_admission_verdicts.csv`
   for the latest transaction (3 rows now; 4 rows in the 283-era transaction) while
   the cumulative per-task evidence is the seven decision-0043 receipts under
   `research/receipts/t11_139_official_eval/` checked by `axis_a_ledger`. The
   coverage-summary source annotation still carries the historical `(4; …)` count for
   that path; making this touched-verdict receipt cumulatively append (and updating
   the annotation) is a small follow-up in the native admission tool, recorded here
   rather than hand-editing evidence.
3. The refreeze is target-identity-only: engine binaries and construction closure are
   unchanged, and the sealed T11.139.40 outcome remains historically pinned to
   `4d3458d8…`; future admissions that append to the bound target-identity tables will
   require the same natively recorded refreeze unless the freeze scope is redesigned.
