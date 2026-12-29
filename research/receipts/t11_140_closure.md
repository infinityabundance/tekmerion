# T11.140 closure — mentorship 2026-12-29 (admission, signed-product recovery, priority consolidation)

- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
  base HEAD `1d047a7da92e012dd72ec894a718745e87b470cc`.
- **Date:** 2026-12-29.
- **Scope:** close the completed T11.140 items with actual command outputs,
  archive them to `research/todo-archive/T11.140.md`, record the native
  refreeze and final capped validation, and preserve the remaining open
  research (T11.140.4 cost phases, T11.140.6 compositional integration
  evidence, T11.140.8 publication verification). No protected target, sealed
  outcome evidence, reserve entry or `.py` file was touched.

Acronyms: CMUL = constant-multiply modulo; HOL = Higher Order Logic;
OCaml = Objective Caml; RC = process return code; RSS = resident set size;
SHA-256 = Secure Hash Algorithm 256-bit; GiB = gibibyte; KiB = kibibyte;
UTC = Coordinated Universal Time.

## Anchors (final tree)

```text
sha256(research/sealed/frozen.json) = 3be2d50367f5fd26ff5207bd4663db863c91232fe06aeb69d6b42d1ab4866a78
sha256(tools/bridge_signed.ml)      = 9a8eeec8a3f0994b8488cfe7a011961b3bf5d9b3e028b9b2ed102f764314a959
sha256(tools/bridge_signed_check.ml)= dc5747d28dc85a5494f9d2a31f5e4f5636e2b7a6441d040675a562f31aa9385e
sha256(target/release/emit)         = 8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75
sha256(target/release/emit_x86)     = bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f
freeze_sealed_engine --verify        = verify=ok
frozen_artifact verify               = verify=ok artifacts=2 store=research/sealed/artifacts
```

The construction-source closure is
`c673388eb3dedee1f7c52d3f5206c8964ae530b1fcc684a4ce3729a5da6bd03b`.
The previous frozen digest was
`840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107`.
The refreeze and verification outputs are in
`research/receipts/t11_140_publication_validation_measurements/finalize/02_refreeze.out`,
`02_refreeze_verify.out` and `02_artifact_verify_after_store.out`.

## Item closure

| Item | Outcome | Evidence |
|---|---|---|
| T11.140.1 | **Done.** Sanctioned admission admitted `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` (coverage 286→**287/898**, `coverage.csv` SHA-256 `0cbebbf2f67722227df297587e0714b644adc76f90348820b59bb0b85d37c797`, decision-0043 official-evaluator `OK`, receipt `research/receipts/t11_139_official_eval/x86__bignum_cmul_p384_alt__BIGNUM_CMUL_P384_ALT_CORRECT.json`). `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` passed the fresh kernel check (`CheckedVerdict`, `hyp=0`, `frees=0`, `mask=1,2,3`, 757.697 s / 531,416 KB) but was **not admitted**: the isolated official evaluator judge content was `TIMEOUT` (`PROFILE ... 150.000 TIMEOUT`), a timeout rather than an answer failure, with no decision-0043 `OK` receipt. No evidence was altered. | `research/receipts/t11_140_candidate_and_population_audit.md`; `research/receipts/t11_138_admission_transaction.json`; `research/receipts/t11_138_admission_verdicts.csv` |
| T11.140.2 | **Done on the audit/stop clause, blocked on clean population and owner authorisation.** Policy audit of the 612 unsupported rows: 233 held-out marker, 311 policy-screened, 162 canonical with local object, 81 least-referenced, 57 policy-eligible unassessed; **0 `candidate-clean`** and no clean 18-target batch (shortfall 18). The illustrative 18 drawn from the 57-row pool is **not preregistered**; no target probed; no preregistration or spend. Active sealed reserve **31 ids** and spent set **9 ids** preserved untouched. | `research/receipts/t11_140_candidate_and_population_audit.md` §3–§4 |
| T11.140.3 | **Done with exact blocker.** `src/tools/arith_derive/signed_product.rs` adds `ConditionalNegationForm`, `SignedDifferenceForm`, `SignedProductForm` and `KaratsubaReconstructionForm`, wired through existing `normal_forms`/`relationship_discovery` with no separate solver and no routine-specific tactic. Four generic zero-hypothesis kernel lemmas in `tools/bridge_signed.ml` (17 `hyps=0`, checker `rc=0`). Tests 9/0 plus unit 3/0; affected targets pass. The permitted unoptimised `arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT` and `arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT` still refuse with exact `montgomery-karatsuba-no-vector-product`; **0 new emitted production rows**; the 48-row estimate remains a hypothesis. | `research/receipts/t11_140_signed_product_recovery.md`; `src/tools/arith_derive/signed_product.rs`; `tools/bridge_signed.ml`; `tests/t11_140_signed_product_recovery.rs` |
| T11.140.5 | **Done.** Per-item audit confirms T11.139.29 is closed on the current tree (decision 0050 accepted; bridge digests retained); all 40 T11.139 items are archived and none is open. Boundaries retained explicitly: Montgomery width recognition 4..9 not restored; 140 `matches=no` census rows are neither failures nor fresh verification successes. | `research/receipts/t11_140_candidate_and_population_audit.md` §2 |
| T11.140.7 | **Done.** All 41 open T11.121–T11.126 items classified: 15 `superseded_archive` (archived in `research/todo-archive/T11.121.md`–`T11.125.md`), 5 permanent resource-safety invariants retained, 9 scalability items retained with T11.124.13 prioritised first, 12 remaining open with named blockers. | `research/receipts/t11_140_memory_priority_consolidation.md`; decision 0057 |

Post-closure update: **T11.140.4** is closed by
`research/receipts/t11_140_4_cmul_phase_costs.md` (measurement-only diagnostic
on restored bound source; dominant cause is per-call exact linear certificate
solving inside certificate replay: 678.148 s of 679.296 s tactic CPU for
p521_alt over 372 calls, per-call 23.12× p384_alt with only a 3.26× call-count
ratio; semantic lifting, saturation, branch count and kernel reconstruction
are negligible). **T11.140.6** is closed by
`research/receipts/t11_140_6_compositional_integration.md` (shared
representations through existing `arith_derive`/`normal_forms`/
`relationship_discovery`, typed refinement refusal distinction, prioritised
capability census from `coverage_frontier`/`semantic_coverage_metrics`/
`math_dependency_metrics`, targeted tests 34/0 and full suite 581/4,801/0/9).
All eight T11.140 items are now archived in `research/todo-archive/T11.140.md`.
**T11.140.8** published main refs verified after the closure commit: Gitea and
Bitbucket `efda1cd5165cf6dc052eda9ac79664022c6125cc`, GitHub mirror
`321f23962247438289a21995efd1ba2d459b7566` and Hugging Face
`cdf89fcce6091436da3a362983406667cedd3c78`.

## Refreeze, reconciliation and derived artifacts

- A native refreeze (`freeze_sealed_engine`) rewrote
  `research/sealed/frozen.json` to the digest above after the signed-product
  bridge addition; the release emitters and artifact store hashes are
  unchanged and verify. The frozen target-identity fields include the newly
  admitted `x86.bignum_cmul_p384_alt` row.
- Live-ledger reconciliation updated the committed tests, fixtures and
  derived reports to **287 accepted / 611 unsupported / 254 self-contained /
  33 pending repair**, `L_math=3.543210`, 137 structural / 78 ported / 72 mixed,
  243 generated / 44 transplanted, 212 solver-free / 75 solver-assisted, and
  README/CLAIMS/DASHBOARD live counts. Seven stale test/fixture failures were
  reconciled (README counts, 254-row `xcii772` sampled-mutation evidence
  regenerated natively to sample=48 instruction=481/500 statement=96/96, and
  the `xcii691`/`xcii692`/`xcii704` generator prior-union digests updated to the
  regenerated evidence); no assertion was weakened. Live-count constants/help
  strings and working-tree snapshot reading in `marginal_cost` were updated to
  match the live 287-row state. Details:
  `research/receipts/t11_140_test_reconciliation.md` and
  `research/receipts/t11_140_publication_validation_measurements/finalize/`.
- The native regeneration chain (`clean_provenance_status`,
  `math_dependency_metrics`, `pending_repair_ledger`,
  `self_containment_repair`, `research_dashboard`, `doctrine_progress`,
  `coverage_frontier`, `coverage_frontier_metamorphic`,
  `rate_confidence_report`, `answer_self_containment`, `marginal_cost`,
  `lifecycle_perf_receipt`, `performance_ambitions_report`, `xcii708`/`xcii713`
  reports) reran cleanly (all RC=0) after the admission; outputs are in
  `research/receipts/t11_140_publication_validation_measurements/finalize/chain_rerun.log`.

## Final validation (actual outputs)

Memory preflight before the clean suite
(`finalize/free_before_full_suite_clean.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          60          30           1          32          65
Swap:            125          33          91
```

The 65 GiB available satisfies the 3× rule for the 16 GiB cap (48 GiB).

Clean full offline suite, one capped command:

```text
tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline -j1 --no-fail-fast > research/receipts/t11_140_publication_validation_measurements/finalize/full_suite_clean.out 2>&1
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=3976901 rc=0 sampled_group_peak_rss_kb=1481396 max_process_vmhwm_kb=1396932 elapsed_s=1220.100
```

Counts from all `test result:` lines: **581 targets, 4,801 passed, 0 failed,
9 ignored** (4,810 tests). The log is 567,964 bytes (< 8,000,000). The
25/25 native checks in `finalize/final_checks.log` returned RC 0 (including
`freeze_sealed_engine --verify`, `frozen_artifact verify`, `fixture_refresh
--check` entries=12, `todo_lint`, `todo_index --check`, `receipt_lint`,
`schema_conformance`, `semantic_coverage_metrics --check` 287/254,
`research_dashboard --check` 287/898, `math_dependency_metrics --check`,
`coverage_frontier_metamorphic --check`, `t11_128 doctrine-laws --check`
todo_items=78, `decision_0036_audit --check --git-check`, `ots_status --check`,
`oracle_parity --verify-freeze`, port inventory/acceptance/parity,
`xcii708`/`xcii713` report checks, `self_containment_status --check`,
`clean_provenance_status --check`, and `memory_ledger validate`/`check`).
Full record: `research/receipts/t11_140_final_validation.md`.

## Honest limits

- `cmul_p521_alt` is kernel-closed but not official-evaluator-accepted: the
  isolated evaluator reached its 150 s timeout and emitted `TIMEOUT`; there is
  no `OK` receipt and no admission. Coverage is **287/898**, not 290/898 and
  not 288/898.
- Signed-product recovery is a certified mathematical representation
  capability, not a coverage advance: the production emitter route still
  refuses the permitted scalar unoptimised Montgomery objects and emitted 0
  new rows. The 48-row estimate remains a research hypothesis.
- The 57-row policy-eligible pool is unassessed beyond generic policy screens;
  `candidate-clean` is 0. No preregistration, protected probe or sealed spend
  occurred; the 31-id active reserve and 9 spent ids are untouched.
- Archived memory items cover prototypes with tests/measurements; production
  integration, emitted-script liveness/sharing, OCaml GC tuning and
  whole-census peak memory remain in the retained scalability queue (T11.124.13
  first). The T11.123.10 space certificate is a modeled bound, not a physical
  memory bound.
- `marginal_cost` now reads the live working-tree snapshot when no commit
  reference is supplied; at the published tree this equals HEAD and the
  receipted output records the live 287-row state.
- One accidental empty standard-input interpreter invocation attempt occurred
  during delegated validation (no script and no output); it is logged once
  here per AGENTS §11 and work continued.
- One first clean-suite attempt failed because a receipt draft quoted a
  frozen-oracle source path literal, which changed the port-inventory caller
  count; the receipt was rewritten to summarize the check without the literal
  path and the next clean suite passed 4,801/0. Both logs are preserved under
  `finalize/`.
