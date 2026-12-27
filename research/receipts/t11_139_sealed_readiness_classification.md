# T11.139.26 — Sealed-readiness failure classification

- **Status:** working tree; not committed or pushed (orchestrator handles version control).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`, `67e20f924012d1b5dfab8634c327ec3a1f4d70fd`.
- **Scope:** classify the 96 self-test failures repaired in T11.139.24 by relevance to a
  sealed evaluation, using only published receipts and measurements. No code,
  engine, bridge, freeze, ledger, coverage or sealed file was changed; no test was
  re-run; no refreeze. This is a classification and evidence-link receipt.
- **Receipt:** this file. Machine-readable row mapping and generator are under
  `research/receipts/t11_139_sealed_readiness_classification_measurements/`
  (`classification_96_to_5.tsv`, 96 rows; `build_classification.sh`; both small).

## 1. Disclosures and compliance

**Python rule (`AGENTS.md` §11).** No Python was used to write, edit, build, test,
measure or verify any result; no `.py` file was edited; no interpreter version or
path probe occurred. All work was shell `awk`/`grep`/`sed`/`wc` and the committed
native Cargo receipts referenced below.

**Scope and protected state.** No engine, bridge, source, fixture, freeze,
admission, coverage, ledger, sealed or historical-receipt file was edited. No
sealed/protected target or held-out evaluation was accessed; the decision-0043
official evaluator was not run; no reserve spend occurred. The two pre-existing
repository files `Tekmerion 898 proof compiler roadmap.md` and
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` were not
touched. No git write operation was performed; commit and push remain with the
orchestrator.

**Resources.** No heavy command was run for this classification: it reads
committed receipts and measurement tables only, so no cap or preflight applies.

## 2. Source evidence and repaired state

The 96 failures are the complete T11.139.16 no-fail-fast inventory
(`research/receipts/t11_139_full_selftest_validation.md`,
`..._measurements/failing_test_names.txt`), repaired in
`research/receipts/t11_139_test_failure_repair.md` with the 96-row classification
table `research/receipts/t11_139_test_failure_repair_measurements/failure_classification.tsv`.
That receipt records (verbatim, from its §2 and `summary.txt`):

```text
targets_with_test_result=567 passed=4707 failed=0 ignored=9 measured=0 filtered=0
cap.sh: group=2158572 rc=0 sampled_group_peak_rss_kb=9448004 max_process_vmhwm_kb=9332080 elapsed_s=1348.426
```

and the complete unskipped `tools/selftest.sh` run passed through all sections
(`SELF-TEST PASSED`, `cap.sh: group=1748790 rc=0 ... elapsed_s=3607.669`).

All 96 previously failing tests are repaired (4707 passed, 0 failed); a
re-derived mapping of every one of the 96 rows to the five assurance categories
is in `..._classification_measurements/classification_96_to_5.tsv`. The
distribution is:

```text
assurance category                                      rows
1 mathematical validity/construction                       2
2 freeze identity/reproducibility                         12
3 evaluation/classification/admission                     43
4 resource enforcement/execution isolation                 1
5 unrelated history/fixtures/portability/docs             38
total                                                     96
```

## 3. Explicit classification table (all 96 mapped)

Original failure categories are those recorded in `failure_classification.tsv`
(96 rows; the categories and counts below partition them with no leftovers). The
per-test mapping for all 96 tests is in `classification_96_to_5.tsv`.

| Assurance category | Count | Original failure categories mapped (count) | What the failures were | How fixed (assertions retained) | Residual risk to a sealed evaluation |
|---|---:|---|---|---|---|
| 1 mathematical validity/construction | 2 | `emit-regression` (1); `test-assertion-authority` (1) | (a) `tests/t11_118_16_construction_context.rs::production_entrypoint_accepts_fresh_implementation_and_types_fresh_refusal`: the ARM memory-operand parser rejected `sp`/`wsp` bases, so a fresh implementation failed typed construction. (b) `tests/t11_131_8d_python_test_batch.rs::bridge_fwd_cert::bridge_call_sites_route_through_dispatcher`: a raw-text test rejected closed upper-case helper lemmas proved with `INT_ARITH_TAC`, although they do not assume the target theorem. | (a) Accept `sp`/`wsp` as register 31 in `parse_output_memory_operand` in `src/tools/emit.rs`; the fresh defective implementation is still typed and refused, and the fresh accepted implementation still constructs (assertions unchanged). (b) Comment/string-stripped structural check allows closed upper-case helper lemmas using `INT_ARITH_TAC` while still rejecting target-theorem substitution. | No mathematical or kernel soundness regression: no proof rule, kernel lemma or bridge binary changed at repair time. **Freeze-scope note:** the `src/tools/emit.rs` parser fix was committed (`edf0d0bd`, 2026-12-27 09:59) after the frozen release binaries `target/release/emit` (`d703b3b4…`) and `target/release/emit_x86` (`2a6a5706…`) were built (2026-12-26 00:24); freeze v2 binds the release binaries and construction sources, not `src/tools/emit.rs`. The frozen binaries are unchanged and final; if a sealed routine relies on ARM `sp`/`wsp` memory-base parsing through them, the pre-fix parser path applies. Reported for the orchestrator, not a new defect of the repair. |
| 2 freeze identity/reproducibility | 12 | `generated-output` (5); `generated-fixture/hash` (3); `generated-output/historical-pin` (2); `historical-vs-live` (1); `generated-fixture` (1) | Stale frozen/emitter/source digest pins and identity fixtures: entrypoint-rehearsal records pinned old frozen/emitter digests; preregistration source digests moved after emit/source changes; `failure_store` verify fixture carried a stale emit source digest; benchmark-script SHA-256 and reserve3 preregistration digest fixtures were stale; experiment/report prior-digest blocks and `fresh_sha256` fixtures lagged deterministic re-emission; the `xcii703` freeze-state fixture pinned old frozen/emit identities; `xcii771` compared a historical frozen emit pin with the live pin. | Each fixture/test was regenerated or pinned natively against the live authorities without weakening checks: rehearsals and preregistration re-run via their native tools; digest blocks recomputed with the tools' own digest rules; historical and live authorities split explicitly (historical constant kept, live pin verified against `frozen.json`, bytes/size/presence); refusal/tamper controls retained. Later T11.139.25/28 refreezes rippled the pins to `ce512129…` then final `4d3458d8…` and were tested (`t11_139_cmul_quotient_invariant.md` §5–§6). | No residual risk to a sealed evaluation: freeze identity is verified on the final document (`frozen.json` SHA-256 `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`, `verify=ok`; release binaries unchanged `d703b3b4…`/`2a6a5706…`); these were stale test expectations, not incorrect frozen bytes or a bypass. |
| 3 evaluation/classification/admission | 43 | `generated-input/derived-aggregates` (21); `generated-fixture` (10); `generated-output` (4); `live-ledger` (2); `generated-matrix` (2); `tooling-regression` (1); `historical-vs-live` (1); `fixture-population` (1); `authority-separation` (1) | Stale evaluation/admission artefacts after the ledger moved to 283 accepted rows and after tools/report updates: hardcoded old `151` x86 accepted counts; evidence-dimension/API/claim, current-evidence, self-containment, clean-provenance, template-provenance and pending-repair fixtures; the research scheduler's coverage-by-op/by-family derived aggregates disagreed with the current ledger; `montmul_classifier` conflated the historical 80-task scope with live 283 coverage; arm-registry coverage fixture carried an old coverage digest/status; the sealed performance-gate dependency allowlist rejected a local `use construction_context`; the `xcii30` replay-audit test required the historical 279 task set to equal the 283 replay; self-containment synthetic fixture root carried a 279-row ledger. | Tests now read the live ledger authority (for example `coverage-summary.json`) instead of literals; native generators regenerated fixtures, derived aggregates (`--write-derived-aggregates`), matrices and admission records; historical 80-task scope pinned in a separate digest-pinned manifest and cross-checked against live coverage; the performance-gate allowlist derives allowed module roots from standard roots plus local `mod` declarations while retaining dependency checks; the replay audit accepts extra tasks only with T11.138 admission-transaction membership, `official_accepted` coverage, admission identity/receipt and official-evaluator OK/answer-fed digests; self-containment fixture extended to 283 rows. Negative/tamper controls retained in every touched test. | No residual risk to a sealed evaluation: production evaluation, admission and classification policy were not changed or weakened; the tests were stale relative to the validated 283-row ledger (or tightened to require admission evidence), coverage remains 283/898 with 0 official failures and 0 superseded, and the final freeze only requires frozen-digest pin updates already applied. |
| 4 resource enforcement/execution isolation | 1 | `test-harness/timeout` (1) | `tests/t11_130_16_observability_hardening.rs::cli_timeout_preempts_long_certificate_and_pause_resume_reuses_no_partial_state` used a 120,000-repeat certificate too small for the capped single-threaded build, so the test timed out before exercising the intended pre-emption path. | Raised the repeat to 600,000; the timeout pre-emption, pause/resume and no-partial-state assertions are unchanged and still fire. No cap wrapper, timeout enforcement, pid/process-group kill or isolation mechanism was changed. | No residual risk: this was test-size calibration under the capped build, not a failure of memory/timeout enforcement or execution isolation. Separately, the earlier 12 GiB capped test-compile out-of-memory was recorded as a capped result, not a test failure (T11.139.24 §1). |
| 5 unrelated history/fixtures/portability/docs | 38 | `generated-output` (28); `generated-output/baseline` (2); `fixture-count` (2); `test-line-authority` (1); `portability` (1); `generated-manifest` (1); `generated-fixture/live-ledger` (1); `generated-fixture` (1); `config-registry` (1) | Non-evaluation reports and tooling artefacts: lifecycle-performance, marginal-cost, performance-ambitions, dashboard/CLAIMS, xcii708/xcii713 and coverage-frontier reports; the doctrine-laws TODO baseline; embedded Rust unit-test counts; absolute host paths in shim documentation/script; the allowed line number for `tools/sealed_capture.sh` in a lint gate; the fixture-refresh manifest; a README ledger-identity fixture; the lemma-cache demo fixture; and a declared binary environment variable missing from the config list. | Native report generators regenerated the reports; baselines/counts/lines/manifest updated to the verified current values; host paths replaced with `${HOME}`/relative paths; `TEKMERION_PROP_TRACE` added to the config registry's environment lists; README test parses JSON with the native `Json` type and checks the current 283 ledger. Assertion strength and planted-path/drift negatives retained. | None to sealed evaluation: these are documentation/reporting/tooling artefacts outside the proof path, engine, kernel, admission and evaluation logic. **Out-of-scope/documented items:** (1) the pre-existing `mutate` grammar harness still reports all 16 sites `INVALID_MUTANT` because its scratch copy excludes `research/` while test compilation uses `include_str!` on a research input; its return code is 0 with zero valid mutants, so selftest section 6b is vacuous — disclosed in T11.139.16/T11.139.24 and not altered here. (2) Nine tests are intentionally ignored in the full run: `a_live_stamped_capture_reaches_a_checked_verdict` (needs a live `residual_capture.sh` capture), `record_fixtures_from_the_pinned_bench` (fixture bootstrap from `.bench`), four real-object Montgomery/Karatsuba recogniser flip tests, `regenerate_the_xcii8_9_fixture` and `regenerate_the_xcii238_madd_fixture` (fixture bootstrap), and one rustdoc `Search` example. They are deliberately ignored/documented, not failures. |

Row-level check that every one of the 96 failures is mapped exactly once (generated
from `classification_96_to_5.tsv`):

```text
input_rows=96 mapped_rows=96 unmapped=0 category_rows=2/12/43/1/38 sum=96
```

The per-test mapping TSV has columns
`row, target, test, original_category, assurance_category_id, assurance_category`
and can be sliced by either original category or assurance category. For example
the two category-1 rows are
`tests/t11_118_16_construction_context.rs::production_entrypoint_accepts_fresh_implementation_and_types_fresh_refusal`
and
`tests/t11_131_8d_python_test_batch.rs::bridge_fwd_cert::bridge_call_sites_route_through_dispatcher`;
the single category-4 row is
`tests/t11_130_16_observability_hardening.rs::cli_timeout_preempts_long_certificate_and_pause_resume_reuses_no_partial_state`.

## 4. Sealed-readiness conclusion

All 96 failures in the four relevant assurance categories (1–4) are repaired;
their fixes retained assertion strength and negative controls, and the full
no-fail-fast Rust suite reports 4707 passed, 0 failed. The category-5 items are
documented and outside the proof/evaluation path. Two honest caveats are
recorded rather than hidden: the `mutate` grammar harness remains vacuous by its
pre-existing scratch-copy defect, and the nine ignored tests are deliberate
ignores. The one freeze-scope residual to carry forward is the category-1 note
that the `src/tools/emit.rs` `sp`/`wsp` parser fix postdates the frozen release
binaries; the frozen tree and release binaries were not touched here and remain
final for the upcoming sealed spend.
