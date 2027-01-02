# Changelog

All notable changes to Tekmerion. Numbers in this file are from committed receipts
under `research/receipts/`; each line names its receipt and commit, because totals
are only comparable within a commit (the inlined support library grows, which shifts
per-answer totals by a constant).

## [Unreleased] - 2026-12-29

T11.152.3 evidence-gated witness classification and validated exact countermodels in production conjecture refinement (2027-01-02; receipt `research/receipts/t11_152_3_classification_and_conjecture_refinement.md`): shared `WS_SAMPLER_STANDALONE` block (byte-identical both bridges, 109,926 B, `35edcf24…`) makes `ws_class_concrete` evidence-gated — it requires non-empty independently validated specification (`premise_terms`) and semantic (`semantic_terms`) evidence plus integral values, satisfied equations/bounds and consistent word/bit semantics; empty evidence yields honest `ws_class_integer`/`ws_class_rational` abstraction, false premise is refused, false semantic term downgrades to integer; mirrored exactly in `fwd_wc_classify_assignment_fast`; forward production sampler now honestly classifies abstraction witnesses. Affected selftest drivers strengthened (counts 89→97, 103→107); new `t11_152_3_witness_classification_selftest` **23 kernel + 24 source checks, 0 failures** (orchestrator re-ran); all 23 listed OCaml selftests pass (orchestrator re-ran `t11_147_2` 97/0). Rust `src/tools/arith_derive/conjecture_refinement.rs` adds bounded deterministic exact rational countermodel synthesis/validation (`CountermodelSearchBudget` radius 4/4096 trials), witness-guidance causal control (`Guided`/`Unguided` with diagnostics), structured production records and discovery wiring (`refine_refused_dispositions_with_countermodels`, `run_countermodel_refinement_workload`, `countermodel_refinement_causal_control`) plus non-test CLI `src/bin/countermodel_refinement.rs`; counterexample remains outside trust and every accepted refinement carries exact `VerificationEvidence`. Rust tests: new `t11_152_3_countermodel_refinement_wiring` 7/0, `t11_139_counterexample_refinement` 12/0, `t11_131_8d` 195/0, `t11_131_4` 15/0, `t11_136_7` 4/0, related targets and `--lib arith_derive` 481/0 pass (orchestrator re-ran new + t11_139); causal control on fixed 5-candidate workload excludes 3 guards by witness, attempts 29→27, verifier calls 36→33, accepted 3=3 (null acceptance effect reported honestly). Bridges `tools/bridge_fwd_mont.ml` `c571dad3…`, `tools/bridge_cmul.ml` `dd85b2cc…`. Honest limits: bounded countermodel synthesis (not general ILP); fixed symbolic workload; one logged accidental `python3 -c "print(1)"` probe (output discarded); Rust rebuild used process-local opt-level=0 under 8G cap after LLVM OOM at opt-level=1; census/freeze refresh deferred to T11.152.4; no protected access.

T11.152.2 goal-projected mathematical discovery (2027-01-02; receipt `research/receipts/t11_152_2_goal_projected_discovery.md`): shared `WS_SAMPLER_STANDALONE` block byte-identical in both bridges (108,640 B) adds generic capped deterministic projected affine analysis over caller-supplied relevant atoms — exact dense rank/nullspace, projected rank `r_P = rank(P N)`, projected nullity/invariant dimension, projected invariant basis with exact provenance, binary pair equality/complement dependencies, gcd/modular restrictions with rational-only distinction and integer witness spread, and independent-relation rank modulo the existing row space (not a raw row count). Forward-Montgomery wiring adds gated `FWD_WC_PROJECT label=...` lines (existing `FWD_WC_MEASURE` format literal preserved) and certifies projected relations through `fwd_wc_certify_relation`/existing dedupe/`add_sim_row` path. New selftest `t11_152_2_goal_projected_discovery_selftest` **35 kernel + 67 source checks, 0 failures** (orchestrator re-ran rc=0); all 21 existing selftests pass (orchestrator re-ran `t11_150_1_shared_completion_selftest` 103/0); targeted Rust contract tests 15/195/4 pass. Measurement-gated ARM `tomont_p256` capture: `===CLOSED===`, `EMITTED_SUBGOALS=0`, emitted tactic 1,273,605 B `5e96cf56…`, inner 99.667 s (debug-enabled), 132 `FWD_WC_MEASURE` + 103 `FWD_WC_PROJECT` lines (representative after-line unresolved=163 rank=88 nullity=75 relevant=70 proj_rank=62 proj_nullity=13 proj_invariant_dim=8 rel_rank_mod_rows=0 proj_reduction=0; caps fired and recorded); wrapper classified `Residual`/exit 20 as in the prior accepted debug capture. Bridges `tools/bridge_fwd_mont.ml` `36167f9b…`, `tools/bridge_cmul.ml` `04289618…`; no protected access.

T11.152.1 bound-aware integral completion in shared `ws_rref_complete` (2027-01-02; receipt `research/receipts/t11_152_1_bound_aware_completion.md`): shared `WS_SAMPLER_STANDALONE` block byte-identical in both bridges (84,262 B) now repairs a rejected heuristic completion via exact affine parameterisation `x=x0+Nz`, coupled bounds on `z` solved by each bridge's existing exact rational Phase-I simplex through the bounded hook `ws_feasible_hook` (no second simplex; deterministic fallback; 0=proven infeasible, 1=exact feasible, 2=unavailable), gcd/divisibility (Hermite-style) lattice reduction of pivot-integrality congruences, structured integer candidates and bounded deterministic branch-and-bound (caps: free 24, unresolved 96, rows 192, cols 384, 64 candidates, 64 nodes). Honest reasons `reject_bounds`/`reject_nonint`/`reject_lp_cap`/`reject_int_cap`/`reject_lp_solver`; previously accepted heuristic completions unchanged; `ws_classify_assignment` unchanged; mirrored in production `fwd_wc_rref_complete_pair` (cached RHS replay, cache <16). New selftest `t11_152_1_bound_aware_completion_selftest` **53 kernel + 72 source checks, 0 failures** (orchestrator re-ran rc=0); all 20 required existing selftests pass (orchestrator re-ran `t11_150_1_shared_completion_selftest`); targeted Rust contract tests 195/15/4 passed; emitted-script hash fixture unchanged `5f5ed0a4…`. Bridge SHA-256s `tools/bridge_fwd_mont.ml` `52ad7d03…`, `tools/bridge_cmul.ml` `854a4ed1…`; no captured target, evaluator or protected access.

T11.151.10 superseding fourteen-target held-out preregistration at the current freeze (2027-01-02; receipt `research/receipts/t11_151_10_superseding_14_target_preregistration.md`): prepared, not authorised/executed. New `research/preregistrations/t11_151_10_14_target_heldout_preregistration.md` (59,021 B, `1cdf46c4…`) and `.json` companion (100,220 B, `ef88a97e…`; `attempt_budget validate-preregistration` budget=1 ok rc=0) supersede the T11.151.5 pair (preserved byte-identical). Same exact fourteen clean-by-record targets and corrected rules, updated to freeze `15625fbf…` (manifest `4437f90f…`, closure `e42d79bd…`, 19 sources, 11 dependencies, emit `1f48f29a…`, emit_x86 `bbc2eae1…`), coverage 293/898 / 605 unsupported / strict 260+33 / matches 145-148, rehearsal records and clean 4820/0/9 suite cited; boundaries unchanged; stop for owner authorisation.

T11.151.9 decision-0043 official evaluator OK and sanctioned admission of ARM tomont_p256 (2027-01-02; receipt `research/receipts/t11_151_9_official_eval_and_admission.md`): isolated evaluator judged the emitted answer (1,217,808 B, `035ca07d…`) OK at 59.101 s against the unchanged 120 s budget (eval `eval-20270102_121206`, judge `565339bc…`); `admit_candidates` check and `--apply` admitted the row (coverage before `18d4e91e…`, after `dab0bee7…`). Coverage 292->293/898 (32.63%), strict 260 self-contained accepted + 33 pending repair, 605 unsupported, matches 145 yes/148 no, independently_constructed 0/65/228, currently_admissible 272 yes/21 no; live constants updated (ACCEPTED_ROWS 293, EXPECTED_ACCEPTED_ROWS 293, EXPECTED_SELF_CONTAINED 260); 293-task emission census refreshed (`e70b6449…`/`d95ee1ba…`); evidence_dimensions refreshed; CLAIMS prose/ripple/fixtures reconciled; refreeze `15625fbf…`; no protected access; preregistration unchanged at its own freeze.

T11.151.8 ARM TOMONT P256 timing margin (2027-01-01; receipt `research/receipts/t11_151_8_construction_time_optimisation.md`): `tools/bridge_fwd_mont.ml` (`8332f367…`; `bridge_cmul.ml` untouched, shared block byte-identical) adds a proof-producing exact linear normaliser (`fwd_linp_*`, `fwd_linp_prove_eq`) used first in `fwd_prove_int_poly_eq_abs` with exact conclusion check and `INT_POLY_CONV` fallback (`ring_prove` 10.669→2.486 s; `cert_proof` 11.837→4.396 s), a sparsity-aware LP ratio tie-break in the exact fraction-free simplex (`cert_lp_solver` 19.168→6.021 s; `lp_iterations` 130,133→97,491), and a direct kernel linear-implication fast path (`fwd_imp_eq_linear`) in `fwd_prove_imps` (`pi_lbl:fwd_final_certificate` 5.440→1.672 s; `prove_imps` 28.380→24.469 s). New selftest 36/0 (28 source checks); all 20 required existing selftests and the ten-target Rust contract tests pass; emitted-script hash fixtures refreshed (content `5f5ed0a4…`). ARM `tomont_p256` debug-disabled captures: `===CLOSED===`, `EMITTED_SUBGOALS=0`, emitted tactic 1,217,808 bytes SHA-256 `035ca07d…`, inner 90.318/90.373/91.402 s (stats 91.977 s), `tactic_total=58.103` s, peak RSS 1.82 GB; discovery counters unchanged. ARM CMUL controls unchanged (`aafdeb71…`, `450dd91c…`). Refreeze `d90cbc7c…` and ripple; official evaluator not yet re-run; coverage 292/898, strict 259 + 33.

T11.151.7 ARM TOMONT P256 construction-time optimisation (2027-01-01; receipt `research/receipts/t11_151_7_construction_time_optimisation.md`): `tools/bridge_fwd_mont.ml` (`cf0514b2…`; `bridge_cmul.ml` untouched, shared block byte-identical) adds hash-bucketed linear-form layer and single-pass scaled summation (`cert_parse` 3.166→1.051 s), LP factorised update and negative-factor precomputation (`cert_lp_solver` 56.308→18.183 s across 1,393 certificate calls), fast ring lookup, pinned-narrowing closed base and exact integer fast path, hash-indexed modular reduction / unit elimination / probe closure, normalised-row cache, lazy WC word-compiler leaf/closure caching (`wc_sim` 3.374→1.643 s) and cached row/atom probes (`force_atom` 5.440→1.333 s; `pair_infer` 8.285→0.921 s; `cross_pair_infer` 7.441→3.217 s). New selftest 31/0 (32 source checks); all 18 required existing selftests and Rust contract tests pass; emitted-script hash fixtures `974d887a…`. ARM `tomont_p256` debug-disabled capture: `===CLOSED===`, `EMITTED_SUBGOALS=0`, emitted tactic 1,188,292 bytes SHA-256 `d29f8773…`, inner 117.579 s vs 186.797 s (tactic_total 82.340 s; stats run 116.609 s; earlier debug 114.702 s) — below the 120 s evaluator timeout with discovery counters unchanged; peak RSS 1.90 GB; one `lp_free_fallback=1`. ARM CMUL controls unchanged (`aafdeb71…`, `450dd91c…`). Refreeze `ec2b833e…` and ripple; official evaluator not re-run; coverage 292/898, strict 259 + 33.

T11.151.6 ARM TOMONT P256 construction-time optimisation (2027-01-01; receipt `research/receipts/t11_151_6_construction_time_optimisation.md`): `tools/bridge_fwd_mont.ml` (`855f0a0c…`; `bridge_cmul.ml` untouched, shared block byte-identical) adds balanced binary trees for certificate/equality linear combinations (`cert_proof_ring` 28.563→13.023 s), order-preserving `fwd_setify` (`cert_lp_atoms` 4.619→0.640 s), LP solver array-backed supports / provenance-aware three-way merge / gcd without `abs` / lazy-24 reduction with fallback (`cert_lp_solver` 72.687→56.308 s; `lp_gcd_calls` 205,368,612→93,754,895), precomputed compiled-evaluator fallback lookup in WC simulation (`wc_sim` 23.389→3.374 s; `wc_stage` 49.766→21.651 s), cached narrowing/plan/table lookup, integer floor/ceil/exact-division fast paths, direct literal interval-contradiction proof and stats-gated-only work; rejected attempts recorded. New selftest 1059/0 (37 source checks); all 17 existing selftests pass; emitted-script hash fixtures `73b780ec…`. ARM `tomont_p256` debug-disabled capture: `===CLOSED===`, `EMITTED_SUBGOALS=0`, emitted tactic 1,140,885 bytes SHA-256 `f02c17ff…`, inner 186.797 s vs 294.362 s (-36.5%); peak RSS 2.30 GB; sub-120 s target not reached. ARM CMUL controls unchanged (`aafdeb71…`, `450dd91c…`). Refreeze `48dbfe4b…` and ripple; coverage 292/898, strict 259 + 33.

T11.151.5 superseding fourteen-target held-out preregistration (2027-01-01; receipt `research/receipts/t11_151_5_superseding_14_target_preregistration.md`): prepared, not authorised and not executed. New immutable `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md` (49,971 B, `6f79221a…`) plus machine companion `.json` (82,880 B, `546821e6…`; `attempt_budget validate-preregistration` budget=1 ok rc=0). Preserves the exact fourteen clean-by-record targets in fixed order (empty membership/order diffs; all `unsupported` in the 292/898 census), updates the engine identity to freeze `66d1ca5f…` (manifest `4437f90f…`, closure `81fd67e4…`, 19 sources, 11 dependencies, `emit` `1f48f29a…`, `emit_x86` `bbc2eae1…`, verify=ok) and adopts the corrected rules: one emission + one logical cold capture per target, only the registered `X86_MK_CORE_EXEC_RULE` structural retry, target failures recorded with batch continuing while host/isolation healthy, batch stop only for infrastructure/freeze/isolation/enforcement failure, `attempt_budget = 1`, strata scoring of kernel `CheckedVerdict`s /14 with separate official-evaluator outcomes, every outcome published, historical-isolation limitation, preserved reserve/spent records. Superseded T11.143.5 file unchanged (`bf65e397…`); guard/attempt-budget/adjudication tests re-validated (all 0 failed); no protected access; coverage 292/898.

T11.151.4 ARM TOMONT P256 performance: exact fraction-free LP certificate search (2027-01-01; receipt `research/receipts/t11_151_4_exact_lp_solver_performance.md`): `tools/bridge_fwd_mont.ml` (`80ef7a8a…`; `bridge_cmul.ml` untouched, shared block byte-identical) adds a generic exact per-row fraction-free Phase-I simplex over `Big_int` (`fwd_cert_lp_feasible_free_core`/`fwd_cert_lp_feasible_int`, sparse support, exact gcd reduction, remainder-checked divisions, `max_limbs = 8192`, deterministic fallback to the rational solver), canonical column sorting in `solve_lp`, a bounded exact LP memo (4096, 291 hits), small exact-arithmetic shortcuts and stats-gated attribution. New selftest 363/0 (22 source checks); all 16 required existing selftests pass. ARM `tomont_p256` debug-disabled capture: `===CLOSED===`, `EMITTED_SUBGOALS=0`, emitted tactic 1,100,716 bytes SHA-256 `398e8e41…`, inner 294.362 s vs 384.913 s (`tactic_total` 266.641 vs 350.828 s; `stepwise_proof` 122.584 vs 205.136 s; `cert_lp_ok` 83.336 vs 168.909 s; `lp_iterations` 151,478 vs 207,835; `lp_calls` 1,702 vs 1,993). ARM CMUL P256/P521 controls unchanged (`aafdeb71…`, `450dd91c…`); emitted-script hash fixtures refreshed to `a65d2cfc…`. Sub-120 s target not reached. Refreeze `66d1ca5f…` and ripple; coverage 292/898, strict 259 + 33.

T11.151.3 ARM TOMONT P256 performance: equality elimination in the forward certificate path (2026-12-31; receipt `research/receipts/t11_151_3_arm_tomont_p256_performance.md`): `tools/bridge_fwd_mont.ml` (`3b08f062…`; `bridge_cmul.ml` untouched, shared block byte-identical) adds exact equality elimination/substitution with equality-weight reconstruction in `fwd_cert_nonneg`, bounded equality-preprocessing memo, faster exact Phase-I simplex updates/cross-product ratio test, removal of dead equality-span/relevant-subset fast paths in `fwd_prove_imps`, and retains compiled word evaluator, sparse-valued dedup, interval worklist/row-sum and stats-gated instrumentation. New selftest 12/0 (13 source checks); all 13 required existing selftests pass. ARM `tomont_p256` debug-disabled capture: `===CLOSED===`, `EMITTED_SUBGOALS=0`, emitted tactic 1,081,737 bytes SHA-256 `df44ca72…`, inner 384.913 s vs 710.733 s (`tactic_total` 677.182→350.828 s; `stepwise_proof` 372.694→205.136 s; LP 168.909 s); sub-120 s target not reached. ARM CMUL P256/P521 unchanged. Post-measurement suite-contract fixes (wc-region timing via `fwd_wc_now`, `fwd_cert_int_plan` merged, script-hash fixtures `d25c6ee4…`) are semantically no-op and re-verified (selftests 12/0, 47/0, 54/0, 448/0). Refreeze `a6bd282f…` and ripple; coverage 292/898, strict 259 + 33.

T11.151.2 ARM TOMONT P256 program-order step-wise kernel closure (2026-12-31; receipts `research/receipts/t11_151_2_arm_tomont_stepwise_closure.md`, `research/receipts/t11_151_2_official_eval_timeout.md`): `tools/bridge_fwd_mont.ml` (`d8fadc75…`; `bridge_cmul.ml` unchanged, shared block byte-identical) builds the four repeated reduction steps in program order via generic carry-chain discovery (`fwd_stepwise_chain`), topological ordering (`fwd_stepwise_group_order`), per-step output terms (`fwd_stepwise_out_term`) and reworked mask rows (`fwd_stepwise_mask_rows`) with branch-scoped base rows and per-step saved `out < p` flowing into `current_prem ()`, `fwd_prove_w_lt_p` and `fwd_extra_ineq_ths`; split limit unchanged and no direct `INT_ARITH_TAC`. New selftest 47/0 (25 source + 22 kernel); all twelve required existing selftests pass; ARM CMUL P256/P521 stay `===CLOSED===` with identical emitted tactics. ARM `tomont_p256` production capture now reports `===CLOSED===`, `EMITTED_SUBGOALS=0`, `"subgoals":0`, emitted tactic 1,026,505 bytes SHA-256 `338e48b7…`, `rc=0`, 705.421 s (debug-disabled 711.656 s). The decision-0043 isolated official evaluator produced an empty judge (120 s per-problem timeout, eval `eval-20270101_120226`), so the row is not admitted and coverage stays 292/898; the remaining blocker is a ~6x performance reduction. Refreeze `6c8111f1…` and ripple; strict 259 + 33.

T11.151.1 ARM TOMONT missing links, real-input case filter and guarded mask-case arithmetic (2026-12-31; receipts `research/receipts/t11_151_1_arm_tomont_missing_links_and_stepwise_closure.md`, `research/receipts/t11_151_1b_guard_route_fix.md`): `tools/bridge_fwd_mont.ml` (final SHA-256 `823306b6…`; `bridge_cmul.ml` untouched, shared block byte-identical) adds the `word_or x (word 0)` collapse before unknown collection (`FWD_WORD_OR_ZERO_L/R`, mask lemmas, `FWD_MISSING_LINKS_CONV`), plain-number `<=`/`<` lifting in `fwd_ineq_ths` plus kernel borrow equations (`FWD_INT_VAL_WORD_SUB_BORROW` with `0 < val(0-x)` iff `0 < val x`), and `word_ushr` high/low split via `FWD_VAL_DIVMOD_SUBWORD` with tight subword bounds (`FWD_VAL_SUBWORD_HI`); generic real-input case filter fails closed (`case equations match no real run`). New selftest 54/0 (30 source + 24 kernel); existing selftests unchanged; ARM CMUL P256/P521 stay `===CLOSED===` with identical emitted tactics. The new mask-case helper's direct `INT_ARITH_TAC` was routed through `fwd_prove_imps "fwd_mask_d_case"` + MP after the suite flagged it. ARM `tomont_p256` remains blocked at `FWD_SPLIT_LIMIT` 35 residual binary atoms (`n_atoms=177 n_rows=192 n_bounds=354 bad=59 split=35 forced=5`, 123.083 s; 123.265 s recheck); step-wise four-step construction is the recorded remaining blocker. Final capped full suite 4820 passed / 0 failed / 9 ignored. Refreeze `a737a068…` and ripple; coverage 292/898, strict 259 + 33.

T11.150.4 post-ripple census refresh, fixture reconciliation and clean capped full suite (2026-12-31; receipt `research/receipts/t11_150_4_census_refresh_and_clean_suite.md`): after `TEKMERION_BLC_STATS` was added to `src/tools/config.rs`, the documented census re-emission over 292 tasks records `current-emission.csv` `0e0e251d…` at emitter source `01dedbca…` and compiler revision `4b94d436…`, matches 144 yes / 148 no unchanged, `evidence_dimensions --refresh-emission` changed 0 rows; `template_provenance --check` census=ok, dashboard check OK, frozen manifest unchanged at `dd90eb06…`. Evidence-lifecycle expectation, check-emission/generation fixtures and lifecycle/memory-ledger/performance-ambitions measurement fixtures were reconciled from native outputs. Final capped 16G single-threaded debug-disabled full suite: 4820 passed / 0 failed / 9 ignored (584 test-result lines, rc=0, 1,169 s). Coverage 292/898, strict 259 + 33.

T11.150.2 292-task emission census refresh, capped full-suite validation and repair-transaction audit (2026-12-31; receipt `research/receipts/t11_150_2_full_suite_census_and_repair_transactions.md`): documented native census re-emission over 292 accepted tasks pins all rows to emitter source `7931297b…` and compiler revision `2b2ab655…` (`current-emission.csv` `d9648d53…`, matches 144 yes / 148 no; `evidence_dimensions --refresh-emission` changed 87 rows, `evidence-dimensions.csv` `0c7e6121…`, `currently_reproducible` 144 yes / 148 no / 0 unknown); `template_provenance --check` census=ok, `research_dashboard --check` OK, `freeze_sealed_engine --verify` ok at `dd90eb06…`. Clean capped 16G full-suite run: 4700 passed / 120 failed / 9 ignored (584 test-result lines); in-scope native refreshes fixed 28 failures and four targets; 91 stale-test failures remain (292-row/259-strict constants, README counts, missing `TEKMERION_BLC_STATS` in `src/tools/config.rs`, T11.143.1 bridge goldens, stale fixtures) and no test was weakened or deleted. Repair audit: 33 pending rows, 12 identifiers, 37 occurrences, all `needs_emitter_change_and_refreeze`; probe-generation shows 16 self-contained byte-order and 17 unbound arithmetic-helper rows with exact emitter sites and refreeze/re-admission steps. Coverage 292/898, strict 259 + 33.

T11.150.1 shared forward-Montgomery completion and certified partial-assignment affine relationships (2026-12-31; receipt `research/receipts/t11_150_1_shared_completion_and_partial_assignment_relationships.md`): `tools/bridge_fwd_mont.ml` (`e7e1925c…`) and `tools/bridge_cmul.ml` (`b9b3b301…`, shared block byte-identical) route incomplete propagated forward-Montgomery assignments through shared `ws_rref_complete` (default plus bounded `zero_free` fallback) and shared `ws_classify_assignment`, preserving deterministic seeding, `fwd_wc_sim_samples = 64`, `fwd_wc_sim_min_valid = 16` and cap names; stalled unresolved affine systems yield certified invariant rational affine relationships with exact provenance, primitive integer normalisation, rational-vs-integral separation and free variables left unassigned, kernel-certified via `fwd_elim_combine_cached`/`fwd_elim_normalize_row` and integrated with existing propagation, implication-row, paired-mask, modular-elimination and residual-directed mechanisms; `TEKMERION_FWD_WC_MEASURE=1` gated measurements; split limit unchanged at 4. New selftest 103/0 (35 source + 68 kernel); existing selftests unchanged; ARM CMUL P256/P521 remain `===CLOSED===`; ARM TOMONT P256 remains blocked (`sim valid=0 rej_bad=4 rej_partial=60`, completion `rref=0/120 reasons=[reject_bounds=60]`, unresolved rank 77 / nullity 91 / 1 component of 168, 77 relationships recovered, unchanged `FWD_SPLIT_LIMIT` 32 atoms). Refreeze `dd90eb06…` and ripple; coverage 292/898, strict 259 + 33.

T11.149.3 controlled configurations and lossless structured query records (2026-12-31; receipt `research/receipts/t11_149_3_controlled_configurations_and_structured_queries.md`): `tools/bridge_cmul.ml` (`6d7a226b…`) adds the gated `TEKMERION_CMR_QUERYLOG` lossless structured query record (deterministic JSON line: full rational coefficients, canonical sorted atom IDs, premise identities, goal forms, matrix layout/dimensions, LP pivots, elimination rank/basis, outcome class, countermodel stats, pure-OCaml SHA-256 context digest), `TEKMERION_CMR_COUNTERMODEL` and `TEKMERION_CMR_PREM_REL` toggles, and a premise-relevance probe; new selftest 63/0 (16 source + 47 kernel), existing selftests unchanged. Debug-disabled ARM P256 2×2 inner 52.906 / 63.415 / 65.745 / 157.860 s (pivots 34,808 / 66,972 / 94,907 / 334,226; ranks 10,193 / 19,964 / 0 / 0); ARM P521 2×2 70.941 / 68.636 / 69.819 / 68.052 s (pivots 26,387 / 20,397 / 37,603 / 32,958; ranks 5,514 / 4,455 / 0 / 0); all `===CLOSED===` with identical emitted tactics. Countermodel on/off identical on P521 with 340 validated dual countermodels when on and 315 `infeasible_elim` + 45 `found_elim` base outcomes skipping the full base rational solve; premise relevance on 122 bounded P521 records: full 16/106 (25,920 pivots), equalities+bounds 13/109 (13,279 pivots), dependency-selected 5/113 (1,453 pivots), full fallback preserved. Refreeze `b3046086…` and ripple; coverage 292/898, strict 259 + 33.

T11.149.2 bounded goal-directed branch construction (2026-12-31; receipt `research/receipts/t11_149_2_goal_directed_branch_closure.md`): `tools/bridge_cmul.ml` (`8d461067…`) tests final branch closure before forcing candidates in `branch_for`, then derives targeted residual-bad endpoints ordered by bound width under `cmr_q_goal_force_cap = 8` / `cmr_q_goal_closure_cap = 4`, every derived fact installed as a kernel theorem, with snapshot-restored fallback to the unchanged `cmr_q_branch_force … 80` route; toggle `TEKMERION_CMR_GOALDIRECT` (alias `TEKMERION_CMR_GOAL`, default on `ondemand`). New selftest 61/0 (23 source + 38 kernel); existing selftests unchanged. ARM CMUL P256 CLOSED (52.078 s ON vs 51.987 s OFF, fallback on both branches, identical emitted tactic `b4a39091…`); ARM CMUL P521 CLOSED (66.419 s ON vs 71.296 s OFF, strategy 3.957 s vs 8.845 s, endpoint queries 6 vs 55, both branches direct, identical emitted tactic `a2cdb4e4…`). Refreeze `8625cc2a…` and ripple; coverage 292/898, strict 259 + 33.

T11.147.3/.4 certified progress retention and dependency-driven fixed-point information exchange (2026-12-31; receipt `research/receipts/t11_147_3_4_progress_retention_and_feedback_exchange.md`): `tools/bridge_cmul.ml` (`131110ef…`) returns a certified progress bundle from quotient strategies (rows, extra facts, interval bounds, forced equalities, congruences, branch-conditional implications, validated countermodels with context signatures, deterministic dependency/rule accounting) with branch-condition transfer by `DISCH`; adds the bounded dependency-driven `cmr_q_feedback_exchange` fixed point (`TEKMERION_CMR_RETAIN` / `TEKMERION_CMR_EXCHANGE`, deterministic caps) wired into initial, quiet/exact, propagation, shift/forced exact arithmetic, branch propagation and fallback-retention stages; `cmr_q_try_quotient_error` now returns `(result option * progress)` and retained progress is applied in the failed-strategy fallback and branch-forcing loops with countermodel revalidation and stale-signature filtering; `cmr_q_feedback_pass 3 12` preserved. New selftest 72/0 (20 source + 52 kernel), existing selftests unchanged. ARM CMUL P256 CLOSED 52.575 s (`conds=38 cms=1 forced=6 congr=4`), ARM CMUL P521 CLOSED 71.181 s (`conds=36 cms=1 forced=2 congr=3`), controlled P256 exchange off 51.940 s (`conds=22` vs 38). Refreeze `98f00dd2…` and ripple; coverage 292/898, strict 259 + 33.

T11.147.2 shared deterministic semantic sampler and witness-directed quotient filtering (2026-12-31; receipt `research/receipts/t11_147_2_shared_sampler_and_witness_filtering.md`): a byte-identical `WS_SAMPLER_STANDALONE` block (1,003 lines) in `tools/bridge_cmul.ml` (`f009b90d…`) and `tools/bridge_fwd_mont.ml` (`a8341c3c…`) provides exact arbitrary-precision word evaluation including `word_join` and mixed-width masking, deterministic boundary/structured/seeded sampling, concrete/abstract assignment classification and bounded RREF completion; `fwd_wc_is_word_op` recognises `word_join` and `fwd_wc_sim_eval_word` uses the shared evaluator. CMUL quotient search filters candidate-strategy pairs against the individual envelopes (`none`/`add`/`sub`/`either`) with deterministic fallback and a `TEKMERION_CMR_WITNESS=off` toggle; new selftest 89/0 (25 source + 64 kernel), existing selftests unchanged. ARM P256 stayed `===CLOSED===` (39 valid samples, 154/160 pairs refuted, candidate_attempts 2 vs 40 OFF, failed_obligations 2 vs 52 OFF, inner 51.522 s); ARM P521 stayed `===CLOSED===` (24/188 refuted, 40 vs 47 attempts, inner 65.705 s); identical emitted tactic hashes ON vs OFF. ARM TOMONT P256 remains at `FWD_SPLIT_LIMIT` 32 (limit 4) with `sim valid=0 rej_bad=4 rej_partial=60` and no missing simulator operator. Refreeze `d2ce1a5a…` and ripple; coverage 292/898, strict 259 + 33.

T11.149 typed elimination outcomes, cut reduction and dual countermodels (2026-12-31; receipt `research/receipts/t11_149_1_typed_outcomes_cut_reduction_countermodels.md`): `tools/bridge_cmul.ml` distinguishes `CertificateFound`/`RationalInfeasible`/`Inconclusive` so established reduced rational infeasibility skips the redundant full rational solve; original Chvátal–Gomory cuts are reduced through the equality basis with provenance `lambda_j = sum_i mu_i T_ij + sum_k gamma_k S_kj + nu T_nj`; exact Farkas dual countermodels are extracted, lifted and independently validated; diagnostic-only work is gated and reduced premise bundles amortised; new selftest 79/0, existing selftests unchanged. ARM P256 closed in 51.278 s and x86 `cmul_p521_alt` closed in 106.173 s inner; sanctioned admission of `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` with isolated decision-0043 official evaluator **OK at 51.096 s** → coverage **292/898**, strict **259 self-contained accepted + 33 pending repair**; refreeze `9878cee5…`, ripple, rehearsals and fixtures refreshed.

T11.148 simpler correction ordering and exact equality elimination (2026-12-30; receipt `research/receipts/t11_148_1_correction_ordering_and_equality_elimination.md`): `tools/bridge_cmul.ml` tries `none`, then `add`/`sub`, then `either` across all quotient candidates with persistent caches and legacy toggle; ARM P256 closes via `sum_s19`/`add` with 2 leaf closures, inner 68.187 s vs legacy 131.737 s (48.3% faster); P384/P521/x86 P521-alt controls closed. Provenance-carrying equality elimination in `cmr_cert_nonneg` with exact multiplier reconstruction, existing replay/HOL proof, dependent/inconsistent fallback and preserved integer cuts; new selftests 36/0 and 147/0; existing selftests unchanged; refreeze `8a1d2f42…` and ripple.

T11.147 quotient success instrumentation and bound reuse (2026-12-30; receipt `research/receipts/t11_147_1_p256_attribution_and_witness_filtering.md`): `tools/bridge_cmul.ml` adds explicit gated success/closure instrumentation and per-goal memoisation of proved/failed quotient bound obligations (new selftest 35/0; existing selftests unchanged). Instrumented P256 shows branch 1 closed by `either` on `sum_s23` (85.732 s) and branch 2 by the exact-multiple route; 47 failed obligations cost 2.614 s (23 cached); bound reuse 1 proved + 23 cached on P256 and 3 + 35 on x86 `cmul_p521_alt`. Refreeze `88271153…` and ripple; coverage 291/898, strict 258 + 33.

T11.146 ARM CMUL P256 closure and mask/feedback architecture (2026-12-30; receipt `research/receipts/t11_146_1_arm_p256_correction.md`): `tools/bridge_cmul.ml` adds general kernel-certified constant-mask run decomposition, bounded bidirectional `val(x)=n -> x=word(n)` feedback, the two confirmed quotient-branch fixes and expanded generic quotient candidates (new selftest 60/0; existing selftests unchanged). ARM CMUL P256 dev capture kernel-closed `===CLOSED===` 0 subgoals and admitted with decision-0043 evaluator OK at 110.647 s → coverage **291/898** (`coverage.csv` `80a8a36a…`), strict **258 + 33**; P384 regression unchanged. Refreeze `8bc9b4db…`, ripple and rehearsals refreshed.

T11.145 ARM CMUL transfer and certified compositional word normalisation (2026-12-30; receipts `research/receipts/t11_145_2_compositional_word_normalisation.md` and the two decision-0043 evaluator receipts): `arm.bignum_cmul_p521` admitted via the sanctioned path (full check plus isolated official evaluator OK at 40.329 s) → coverage 288→289/898; `tools/bridge_cmul.ml` gained general zero-hypothesis word lemmas, constant folding before residual collection, general complementary-shift reconstruction and compositional complement/XOR-AND/sub-borrow/negation/join/mixed-width rows (new selftest 62/0; existing selftests unchanged); ARM P384 CMUL kernel-closed `===CLOSED===` 0 subgoals and admitted with official evaluator OK at 38.533 s → coverage **290/898** (`coverage.csv` `4bc35a4b…`), strict **257 + 33**; ARM P256 residual reduced 16→11 atoms with exact obstruction recorded. Refreeze `84cb5500…`, ripple and checks.

T11.144 ARM development transfer and emitter family routing (2026-12-30; receipt `research/receipts/t11_144_1_arm_development_baselines.md`): guard eligibility confirmed for `arm.bignum_cmul_p256`, `arm.bignum_cmul_p384`, `arm.bignum_cmul_p521`, `arm.bignum_tomont_p256` (all unsupported, outside reserve/spent, no default held-out markers). `arm_family` in `src/tools/emit.rs` now admits the shared `cmul`/`tomont` tokens (new test 3/0, arm registry tests 11/0, bridge selftests unchanged). All four emit; `arm.bignum_cmul_p521` capture is kernel-closed `===CLOSED===` with 0 subgoals (unsupported row, no admission bindings); exact obstructions recorded for `cmul_p256`/`cmul_p384` (`CMR_REAL` residual quotient atoms 16/6) and `tomont_p256` (`FWD_SPLIT_LIMIT` 32 residual binary atoms vs limit 4). Native refreeze `6e9e4289…`, release emitter `1f48f29a…` stored, ripple and checks.

T11.143 redundant-solve elimination, semantics-allowlist wiring and 14-target preregistration (2026-12-30; receipts `research/receipts/t11_143_1_redundant_solve_removal.md`, `t11_143_4_re_adjudicate_semantics_allowlist.md`, `t11_143_5_preregistration_preparation.md`): all three exact certificate bridges now refuse immediately when an infeasible rational search generates no integer cuts (removing the identical second LP solve) and time every LP call exception-safely (new selftest 71/0; existing selftests unchanged 79/0, 170/0, 448/0, 69/0, 384/0, 27/0; all four CMUL captures `===CLOSED===`; P521 inner 431.250 → 265.847 s, −38.4%, solver CPU 367.165 → 202.354 s, pivots 356,872 → 186,181; p256 60.843 s, p256_alt 63.437 s, p384_alt 59.906 s; P521 still 115.8 s over the 150 s budget, dominated by 192 refused full-bundle queries). The shared T11.137.7 hash-only semantics-model allowlist is wired into `re_adjudicate` (tests 5/0, t11_137_7 4/0, admission_lifecycle 9/0), clearing `semantics-model-missing` on a bounded row and exposing the next exact blockers (downstream locked-path digest re-hash and decision-0043 receipts). A metadata-only preregistration for the 14 clean-by-record held-out targets is prepared under `research/preregistrations/` (3 development-exposed reserve targets excluded and untouched; frozen `0f3eed11…`; historical-isolation limitation; one attempt per target; prepared, NOT authorised/executed; stop for owner authorisation). Native refreeze `0f3eed11…` and ripple.

T11.142 goal-directed premise selection, corrected 17-target audit and tomont_p384 admission (2026-12-30; receipts `research/receipts/t11_142_1_goal_directed_premise_selection.md`, `t11_142_4_protected_population_audit_17.md`, `t11_142_5_admission_and_repair.md`, `t11_142_6_validation.md`, closure `t11_142_closure.md`): `cmr_q_prove_all` in `tools/bridge_cmul.ml` now implements explanation-producing goal-directed premise selection using the existing certified bound propagation — dependency-carrying exact propagation, direct kernel-checked contradiction where propagation finds one, otherwise reduced-premise replay through the existing certificate solver, integer-rounding explanation, equality negation, `cmr_contra_ref` restoration, deterministic caps and fail-closed full-context fallback (new selftest 27/0; existing selftests 79/0, 170/0, 384/0; all four CMUL captures `===CLOSED===`; P521 inner 457.699 → 431.250 s, −5.8%, tactic CPU 396.866 → 372.402 s, pivots 385,919 → 356,872, fallback frequency 26.7% → 9.2%, refusals unchanged; official evaluator not re-run because 431.25 s is far above 150 s, exact blocker recorded). Metadata-only audit of exactly the 17 held-out CMUL/TOMONT targets: 14 clean-by-record (record-based only), 17 guard-refused, 3 development-exposed active-reserve targets, 0 proof-exposed, 0 previously-evaluated; reserve/spent preserved; stop for owner authorisation. Full sanctioned check plus decision-0043 isolated official evaluator (`OK`, 50.254 s) admitted `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (fresh sealed `CheckedVerdict` hyp=0 frees=0 mask 1,2,3, self-contained; decision 0058 spent transition preserved) → coverage **288/898** (`coverage.csv` `fdc493e6…`), strict self-containment **255 + 33**; the ARM counterpart passed the fresh kernel check but produced an empty judge within its 120 s per-problem budget and no `OK`, so it is **not admitted**. Sanctioned refreeze `research/sealed/frozen.json` → `8b3faa52…` (`verify=ok`); ripple chain and fixtures reconciled natively; full offline suite **4809 passed / 2 failed / 9 ignored** with both failures the freeze determinism tests fixed by the refreeze and re-verified 9/0, 5/0; targeted reruns 26/0, 4/0, 12/0, 10/0, 133/0. Open: T11.142.2/.3/.6/.7/.8.

T11.141 exact simplex zero-skipping, P521 budget, certified scalar Karatsuba routing, exposure audit and post-spend admission (2026-12-30; receipts `research/receipts/t11_141_1_simplex_zero_skipping.md` through `research/receipts/t11_141_9_final_validation.md`, closure `research/receipts/t11_141_closure.md`, decisions 0058 and 0059): all three exact certificate solvers (`cmr_cert_lp_feasible`, `fwd_cert_lp_feasible`, `blc_cert_lp_feasible`) now collect the nonzero columns of the normalised pivot row once per pivot and skip exact-zero arithmetic and divisions while preserving exact tableau semantics, pivot order, Bland's rule, iteration limits, right-hand-side handling and independent certificate replay (differential validation 384/0; selftests 79/0, 448/0, 69/0, 170/0, 48 OK; measured 1.85–1.91× on P384/P521-like systems and an honest 0.91–0.94× on dense controls; bridge SHA-256 `3bbc71e9…`, `e7bd1a5f…`, `b3f01a77…`). A native refreeze updates `research/sealed/frozen.json` to `49b48df623928d3be13b8b07e61e5e486988155690d78cb3fb5c82d245a71349` (construction closure `eab1e2a6…`; release emitters unchanged `8e1a911e…`/`bbc2eae1…`; `freeze_sealed_engine --verify` and `frozen_artifact verify` both `verify=ok`). All four CMUL captures remain `===CLOSED===` under unchanged 4G/900 s caps: `p256` 62.271 s inner (was 67.255), `p256_alt` 66.241 s (was 78.390), `p384_alt` 70.330 s (noise), `p521_alt` **507.222 s** inner / 529.276 s outer (was 757.496/776.593, −33.0%/−31.8%, peak 533,808 KiB). The decision-0043-isolated official evaluator on the new P521 answer (587,269 B, SHA-256 `e130318a…`) judged **`TIMEOUT`** at 150.026 s (`PROFILE x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT 150.026 TIMEOUT`; wrapper rc=0, cap 226.791 s), so it is **not admitted** and coverage remains **287/898**. `classify_mont_karatsuba` in `src/tools/shape.rs` replaces the vector-only gate and 4/6/9-limb restriction with a certified product-reconstruction interface (scalar widening `mul`/`umulh`/madd/msub/smlal/umlal/umull/smull basis, sign-magnitude cross, signed differences, carries, certified vector partial basis; width rule `half_limbs >= 2`, `limbs == 2*half_limbs`, `limbs*64 >= base_bits`; no routine literals); the permitted unoptimised `montmul_p256`/`montsqr_p256` targets emit sound scalar tactics (16,106 B `00c743e6…`; 15,823 B `4789de0c…`) whose kernel captures return **`Residual`** (subgoals=1, `verified_close=false`) — no `CheckedVerdict`, with the next obstruction recorded as staged interleaved product/montreds identities. The protected-population audit is metadata-only: **0 protected-clean** in the 18 proposed targets (1 development-exposed, 17 unknown), the 57-row pool (0/1/56) and the 162-row pool (0 clean, 50 development-exposed, 10 proof-exposed, 9 previously-evaluated, 112 unknown); no target opened, no preregistration, active reserve 31 and spent 9 untouched, stop for owner authorisation. `admit_candidates::policy_guard` now parses the spent manifest `spent` object and a fail-closed owner-authorised post-spend admission-only allowlist (`research/axis-a/post-spend-admission-allowlist.json`, decision 0058); `blind_attempt_guard` permanently refuses spent/preregistered/active-reserve targets, and both spent P384 TOMONT targets remain unadmitted pending full prerequisites (tests lib 14/0, admission lifecycle 9/0, semantics allowlist 4/0). Bounded status receipts record: all 14 Lean modules build core-only with no `sorry`/`axiom` and G3 still open (`ProdEnc`/`Cert.blast` equivalence next; `t11_125_certificate_ir` 10/0, `t11_128_refinement` 4/0); discovery/refinement machinery is not production-wired and needs derived-from-decoded-facts forms plus a causal DSFB ablation; the 33 pending self-containment rows are 16 `repairable_pending_admission` and 17 `needs_emitter_change_and_refreeze` (strict headline 254 + 33 unchanged). Validation: 12 GiB baseline 4,799 passed / 12 stale failures, 3 GiB narrowed-host run 4,794/17 (8 environment preflights + 9 then-fixed stale), and direct post-refresh reruns of every previously failing test target 26/0, 12/0, 133/0, 5/0, 10/0, 234/2 (the two host-memory preflights passed at 12 GiB); a clean full-suite rerun remains pending until at least 36 GiB is available because the host editor held ~96 GB RSS. No admission, coverage, ledger or protected-boundary change; all T11.141 items archived in `research/todo-archive/T11.141.md`.

T11.140 admission, certified signed-product recovery and memory-priority consolidation (2026-12-29; receipts `research/receipts/t11_140_candidate_and_population_audit.md`, `research/receipts/t11_140_signed_product_recovery.md`, `research/receipts/t11_140_memory_priority_consolidation.md`, decision 0057): the sanctioned transactional admission admitted `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` (coverage **287/898**; `coverage.csv` Secure Hash Algorithm 256-bit (SHA-256) `0cbebbf2…`; decision-0043 official-evaluator verdict `OK`), while `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` passed the fresh kernel check but was **not admitted** because the isolated official evaluator returned judge content `TIMEOUT` and `PROFILE x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT 150.000 TIMEOUT` (a timeout, not an answer failure; no decision-0043 `OK` receipt; no evidence altered). Shared certified signed-product recovery added `ConditionalNegationForm`, `SignedDifferenceForm`, `SignedProductForm` and `KaratsubaReconstructionForm` in `src/tools/arith_derive/signed_product.rs`, wired through the existing `normal_forms`/`relationship_discovery` architecture with no separate solver or routine tactic, plus four generic zero-hypothesis Higher Order Logic (HOL) Light ring lemmas in `tools/bridge_signed.ml` (new SHA-256 `9a8eeec8…`; checker 17 `hyps=0`, `rc=0`) and tests 9/0 plus unit 3/0; the permitted unoptimised scalar Montgomery objects remain refused with exact `montgomery-karatsuba-no-vector-product`, **0 new emitted rows** are claimed, and the 48-row estimate remains a research hypothesis. Memory-priority consolidation classified the 41 open T11.121–T11.126 items, archived 15 superseded historical tasks, retained 5 permanent resource-safety invariants and 9 scalability items with T11.124.13 prioritised first. The evaluation-population audit found **0 candidate-clean** targets and no clean 18-target batch (57 policy-eligible unassessed; the illustrative batch is not preregistered), while the 31-id active sealed reserve and 9 spent ids remain untouched. A native refreeze updates `research/sealed/frozen.json` (`840f5b0f…`→`3be2d503…`; construction-source closure `c673388e…`; release emitters unchanged `8e1a911e…`/`bbc2eae1…`; `freeze_sealed_engine --verify` and `frozen_artifact verify` both `verify=ok`). Tests and fixtures were reconciled to the live 287/898 ledger (`287` accepted / `611` unsupported / `254` self-contained / `33` pending; `L_math=3.543210`; README counts; `xcii772` sampled-mutation evidence regenerated natively for the 254-row population; 25/25 native checks RC 0), and the final capped 16 GiB offline no-fail-fast suite is **581 targets, 4,801 passed, 0 failed, 9 ignored** (`cap.sh` sampled group peak 1,481,396 KiB; 65 GiB available; no cap fired; `research/receipts/t11_140_final_validation.md`, closure `research/receipts/t11_140_closure.md`). A measurement-only diagnostic of the CMUL cost disparity (`research/receipts/t11_140_4_cmul_phase_costs.md`; bound `tools/bridge_cmul.ml` restored to SHA-256 `c5eb5b67…`) measured all four CMUL captures `===CLOSED===` under sequential 4G caps and isolated exact linear certificate solving inside certificate replay as the cause: 678.148 s of the p521_alt tactic's 679.296 s over 372 calls (per-call 23.12× p384_alt with a 3.26× call-count ratio), while semantic lifting, certificate saturation, branch count (2 `branch_for`, 4 `branch_force`, 6 `finish_branch` on every target) and kernel reconstruction are negligible; no optimisation is claimed. Compositional integration is consolidated in `research/receipts/t11_140_6_compositional_integration.md` (shared signed-product forms through existing `arith_derive`/`normal_forms`/`relationship_discovery`, typed refinement refusal distinction, `coverage_frontier` acceptance 287/611 with heuristic top leverage `bound_derivation` 46.655556 direct 606, targeted tests 34/0 and full suite 581/4,801/0/9); all eight T11.140 items are archived in `research/todo-archive/T11.140.md`.

T11.137 closed (2026-12-29; receipts `research/receipts/t11_137_closure.md`,
`t11_137_6_8_dump_case_condition.md`,
`t11_137_7_byte_order_admission_base_ml_and_census.md`, decision 0056): live
forward-Montgomery dumps now record the branch case condition (`case=root|branch`,
`case_conditions=<n>`, bounded `case <id> <value>` lines) with bridge selftest
448/0 and native refreeze (`frozen.json` `535daf1b…`→`840f5b0f…`,
`bridge_fwd_mont.ml` `57bbddf2…`→`c3cbbd09…`); locked `base.ml` classified
from digest-matching readable copies as loader-only with zero proving
constructs and admitted by a committed hash-only allowlist wired into the
admission path; owner-authorised 286-task emission-census refresh
(`3d5f5a41…`→`b1bfce00…`, matches yes/no 240/46→146/140) with native chain
and fixture refresh; seven-atom offline conflict cancellation test 3/0;
five drift tests pass (`t11_131_7h` 11/0, `t11_131_2b` 12/0,
`evidence_lifecycle` 26/0); honest strict count 253 self-contained accepted +
33 pending repair at 286/898; montmul widths 4..9 exact blocker and
hand-guided `never_emitted` labels preserved. No coverage, admission,
release-emitter or protected-boundary change.

T11.136 final review intake closed (2026-12-29; receipts
`research/receipts/t11_136_closure.md`, `t11_136_completion_audit.md`,
`t11_136_12_theory_exploration_real_rows.md`, decision 0055): dev-row census
separates 48/55 re-emitted rows from seven hand-guided `never_emitted` rows
(`rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0
all_rows_reemitted=false`); attempt-2 preregistration pins 33 fixture inputs
with the historical expected hash `cfe29b83…` unchanged; theory-exploration
origin labels are honest (`weighted_carry_telescope` now
`generalised_from_constructed_examples`, discovery-log `origin_kind`,
`source_provenance`, `kernel_theorem_status`); real-row corpus covers 17
documented programs/branch states, 5,162 dump rows, 114 elimination
combinations and 5,276 instances, with the emergent power-of-2^64 weighting
logged as `discovered` and HOL replay recorded as the open blocker (no kernel
theorem claimed); residual-directed discovery (DSFB) acronym lint fixed, `fixture_refresh` requires a written reason
per file, trust-guard audit, `private_corpus_success` rename, resolved
construction-boundary violations, decision-0036 audit ledger (45 modules),
cgroup v2 per-child worker limits, spent reserve id excluded, untouched
`arm.bignum_tomont_p521` rehearsal recorded, and the doctrine-laws checker now
accepts archived checklist ids while refusing unknown ones. Final capped
offline
no-fail-fast suite: 577 targets, 4,775 passed, 0 failed, 9 ignored. No bound
construction source, release binary, freeze (`535daf1b…`) or
coverage/admission change (286/898); no protected target access.

T11.139.18 shared certified arithmetic normal forms (2026-12-28; receipt
`research/receipts/t11_139_shared_normal_forms.md`, decision 0054): new
`arith_derive::normal_forms` with first-class certified mask meaning
(`w=(2^width-1)c`, complement/neg, `word_and(K,w)=Kc`) wired into the
relationship layer (`MaskMeaning`, `CertifiedMaskMeaning`), shared normal
forms (`QuotientApproximation` with optional `RadixPseudoMersenne`,
`ResidualBound` + `CorrectionClass`, `ModularCongruenceForm`,
`ConditionalCorrectionForm`) unified as `ArithmeticNormalForm`/
`CertifiedNormalForm` certified by one core verifier reusing existing exact
linear certificates/congruence verification, and family front ends for
Montgomery/CMUL/modular reduction with cross-family transfer. Tests:
`t11_139_shared_normal_forms` 13/0 + 4 unit and affected targets 0 failures;
XCII.708/713 reports/fixtures refreshed natively; full no-fail-fast suite
green: 577 results, 4,769 passed, 0 failed, 9 ignored; no refreeze or
coverage/admission change.

T11.139.19 counterexample-directed conjecture refinement (2026-12-28; receipt
`research/receipts/t11_139_counterexample_refinement.md`, decision 0053): new
production module `arith_derive::conjecture_refinement` with deterministic
bounded refinement of failed conjectures along word-congruence, carry-difference
and conditional axes; production adapters through `MachineSemantics`,
`CandidateDecisionRecord` and `DiscoveredRelationships`; simulation witness
used only for ordering/pruning/refutation while every acceptance carries exact
`VerificationEvidence`. New `t11_139_counterexample_refinement` tests 12/0;
`xcii708` report/fixtures refreshed natively; full no-fail-fast suite green:
576 results, 4,752 passed, 0 failed, 9 ignored; no refreeze or
coverage/admission change.

T11.139.21 capability monotonicity and cost accounting (2026-12-28; receipt
`research/receipts/t11_139_monotonicity_and_cost.md`, decision 0052): fresh
`x86.bignum_tomont_p256` emission (856,378 B `542fff15…`) and kernel capture
`===CLOSED===` / `EMITTED_SUBGOALS=0` (problem `0624b4a7…`, inner 74.882 s /
422,320 KB, outer 98.808 s / 888,780 KB) on freeze `535daf1b…`; honest
+11.05% inner / +9.31% outer / +4.23% bytes vs the comparable T11.139.27
baseline, same outcome. T11.139.29 inference audit (516 callsites; 382 A,
134 B, 0 C, 12 replaced/guarded), historical pre-substitution inference
counts and four CMUL before/after timings tabulated (all still `===CLOSED===`,
no speedup claimed). Monotonicity table across `ce512129…`→`4d3458d8…`→
`1a386754…`→`09eed656…`→`ae112db0…`→`28e4800c…`→`535daf1b…` records retained
capabilities plus the new `cmul_p384_alt`/`cmul_p521_alt` closures; no
coverage/admission/freeze change.

T11.139.22 semantic coverage and capability metrics (2026-12-28; receipt
`research/receipts/t11_139_semantic_coverage_metrics.md`, decision 0051): new
native read-only report tool `semantic_coverage_metrics` with provenance-hashed
inputs and fail-closed checks writes `research/axis-a/semantic-coverage-metrics.{json,md}`
(286 accepted / 612 unsupported, 253 strict + 33 pending repair, construction
242 generated / 44 transplanted, solver-free 212 / solver-assisted 74, 14
construction records, 253 bound observations all checked, bounded
instructions→relationships 216/359 = 0.601671 over five saved emitter logs,
residual atoms 6 tracked / 6 latest closed, expenditure 2,795 kernel sessions /
106,201.075 s and 253 observation peaks; per-routine `FWD_MISSING_EQUATION`
reported null because not measurable from committed evidence). New test
`t11_139_semantic_coverage_metrics` 3/0; full suite 575 results, 4,740 passed,
0 failed, 9 ignored; no coverage/admission/refreeze change.

T11.139.29 domain-specific certificate substitution (2026-12-28; receipt
`research/receipts/t11_139_certificate_substitution.md`, decision 0050): audit
of 516 bridge callsites (382 fixed kernel lemmas, 134 bounded runtime proofs,
0 variable-closure general-search callsites remaining); `tools/bridge.ml` gains
an abstract `blc_*` exact rational Farkas + bounded Chvátal–Gomory certificate
block and replaces runtime variable-hypothesis `INT_ARITH_TAC`/oracle callsites;
`tools/bridge_cmul.ml` routes two direct callsites through
`cmr_linear_cert_prove`; selftests 69/0, 79/0, 170/0, 445/0; four CMUL captures
remain `===CLOSED===`; native refreeze `frozen.json` `28e4800c…`→`535daf1b…`,
closure `7c03dd79…`, `bridge.ml` `d361e6a4…`, `bridge_cmul.ml` `c5eb5b67…`,
release emitters `8e1a911e…`/`bbc2eae1…` with `frozen_artifact store` verified;
full suite 573 targets, 4,737 passed, 0 failed, 9 ignored; accepted-row gate
286/286 emitted (`MATCHES_FROZEN=206 DIFFS=94 FAILED=0`; 73 frozen re-emissions
differ because the inlined bridge library grew); no coverage or admission change.

T11.139.38 general quotient-error envelope recovery (2026-12-28; receipts
`research/receipts/t11_139_p384_p521_quotient_envelope.md`,
`research/receipts/t11_139_quotient_envelope_implementation.md`, decision 0049):
Stage-A exact residual dump and mod-`p` row-span analysis separated the P-384
and P-521 obstructions (different residual constants, quotient shapes and
missing facts); Stage B adds abstract zero-hypothesis kernel lemmas for
conditional word-wrap bounds, word-and/word-or values, high-word product
bounds, the quotient-residual decomposition and four general correction
envelope classes, plus generic `word_and` linearisation, staged certificate
saturation, structural quotient candidates and derived envelope classification
in the shared CMUL close path (shape-only; no split/guard/cap increase, no
parallel solver). Kernel selftests pass 170/0 (was 96, all preserved), 68/0 and
445/0; new Rust fixture 4/0; all four primary captures reach `===CLOSED===`
(`p256` 68.9 s, `p256_alt` 77.1 s, `p384_alt` 66.0 s, `p521_alt` 704.9 s,
all under the unchanged 4 GiB cap); transfer attempts to protected or held-out
objects are refused by governance and recorded. Native refreeze `frozen.json`
`ae112db0…`→`28e4800c…`, closure `13b41021…`→`535c680d…`, bridge
`57655a1d…`→`306d637d…`, release emitters unchanged; no coverage or admission
change.

T11.139.20 general SHLD and high-ones mask relationships (2026-12-28; receipt
`research/receipts/t11_139_shld_sbb_mask.md`, decision 0048): the CMUL bridge
adds zero-hypothesis abstract-width kernel lemmas for arbitrary-shift
join-subword splitting and high-ones `word_or` masks (both operand orders and
the `word_not` complement form), with shape-only recognition in
`cmr_q_linearise_word_ops` inside the production `CMR_QUOT_STANDALONE` block;
`arith_derive` adds certified immediate `shld`/`shrd` double-shift semantics
with fail-closed refusals and private positive/incorrect-control fixtures;
kernel selftests pass 96/0 (was 59, all preserved) and 68/0;
`x86.bignum_cmul_p521_alt` residual drops 9 atoms/39 rows to 4 atoms/43 rows
(not closed), `x86.bignum_cmul_p384_alt` unchanged 4/42 (byte-identical
control), and `p256`/`p256_alt` remain closed; native refreeze `frozen.json`
`09eed656…`→`ae112db0…`, closure `3a9874b1…`→`13b41021…`, bridge
`355788bd…`→`57655a1d…`, release emitters unchanged.

T11.139.39 exact SBB/NOT mask composition (2026-12-28; receipt
`research/receipts/t11_139_sbb_not_mask.md`, decision 0047): the CMUL bridge
adds generic abstract-width kernel lemmas for `sbb r,r` mask, its `not`
complement, double-negation bitval involution and exact subword/ushr split
values, with shape-only recognition in `cmr_q_linearise_word_ops`; `arith_derive`
adds contextual `ComplementMask`/`MaskComplement` lifting for `sbb r,r; not r`
with fail-closed refusals and private fixtures; kernel selftests pass 59/0 and
68/0; `x86.bignum_cmul_p384_alt` residual drops 9 atoms/36 rows to 4 atoms/42
rows (not closed), `x86.bignum_cmul_p521_alt` unchanged 9/39, and `p256`/`p256_alt`
remain closed; native refreeze `frozen.json` `1a386754…`→`09eed656…`, closure
`ff05e56c…`→`3a9874b1…`, bridge `28d63a88…`→`355788bd…`, release emitters unchanged.

T11.139.35 sanctioned admission to 286/898 (2026-12-28; receipt
`research/receipts/t11_139_admission35.md`): three kernel-closed candidates
(`x86.bignum_tomont_p256_alt`, `x86.bignum_cmul_p256`, `x86.bignum_cmul_p256_alt`)
passed the decision-0042/0043 lifecycle with fresh kernel `CheckedVerdict`s
(`hyp=0 frees=0 mask=[1, 2, 3]`) and isolated official-evaluator `OK` receipts
(`research/receipts/t11_139_official_eval/`). Native `admit_candidates --check`
reported `all 3 candidates pass` and `--apply` reported `=== admitted 3`;
coverage moved `0fa5aa53…` → `5c7edd29…` (`coverage.csv` SHA-256), official
accepted **286/898** (31.85%), strict self-containment **253 self-contained
accepted + 33 pending repair**, clean provenance unchanged; summary
`6a63cc4d…`. The transaction fixed a replay-append uniqueness defect
(`t11_139_extension_2`/`_3`) with a regression test. Because the admitted rows
extend `expected-statements.csv` and `artifact-bindings.csv`, the freeze was
regenerated target-identity-only (`research/sealed/frozen.json`
`4d3458d8…` → `1a386754…`; closure `ff05e56c…`, release `emit` `d703b3b4…` and
`emit_x86` `2a6a5706…` unchanged; decision 0046) and all live derived
registries, fixtures and tests were refreshed natively while the historical
279-row evidence and 283-era receipts remain untouched; the OTS snapshot
manifest now records the live 31-task active reserve (`8f82dd71…`).

T11.139.40 owner-authorised single sealed protected attempt on
`x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (2026-12-27; receipt
`research/receipts/t11_139_final_spend.md`): under the preserved superseding
preregistration `42a436f2` (finalised copy `7bb05218…`), freeze `4d3458d8` and
closure `ff05e56c…`, with 95 GiB available, the native plan gate, 8G preflight
(five checks OK), clean-image audit and reserve accounting passed; the single
16G/900 s emission produced 822,001 B (`310629a3…`) and the single 16G cold
capture returned `CheckedVerdict` with `hyp=0 frees=0 mask=[1, 2, 3]`, one
automatic structural constructor retry, `hand_choice_count=0`, inner 104.8 s /
569 MiB and outer 208.0 s, with independent `adjudicate` rc=0. The protected
query matched its preregistered digest `5e676f7b…` and stayed out of git;
evidence (29 files, each <8 MiB) is in `research/receipts/t11_139_final_spend/`;
coverage remains 283/898 and freeze verification is ok. Reserve accounting
moved the active reserve 32→31 (v6 archive `8341623d…`, spent 8→9
`c6d65b63…`).

T11.139.32 real-cap sealed-pipeline rehearsal on `x86.bignum_tomont_p384_alt`
(2026-12-27; receipt `research/receipts/t11_139_sealed_pipeline_rehearsal_realcap.md`):
this supersedes the earlier host-limited 2G diagnostic with a full native run at
the registered real resource conditions on clean HEAD `ee920676` and freeze
`4d3458d8`: 8G `sealed_preflight` (all checks OK, peak 141,700 KiB), plan-only
`sealed_spend_gate` (`forward-mont`, attempt budget 1), sealed-jail emission at
16G/900 s (822,139 B, SHA-256 `86bafd9c…`, byte-identical to the verified
tactic), and sealed-clean cold capture at 16G (inner 900 s, outer 1200 s;
outer 222.3 s, peak 939,232 KiB; inner 118.9 s, peak 675,484 KiB). The cold
capture returned `CheckedVerdict ... hyp=0 frees=0 mask=[1, 2, 3]` and the
independent adjudicator rc=0, with the structural x86 constructor retry
recorded and `hand_choice_count=0`. No cap fired, no override was used, and no
protected target, engine, freeze, reserve or coverage file changed; the prior
rehearsal receipt and evidence directory are preserved untouched.

T11.139.37 superseding immutable preregistration with corrected stopping rule
(2026-12-27; receipt `research/receipts/t11_139_superseding_preregistration.md`):
new `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json`
(65,483 B, SHA-256 `42a436f2…`, schema `tekmerion.preregistration.v1`,
`status=awaiting_owner_authorization`) supersedes only the stopping/recovery
policy of the preserved immutable `preregistration_t11_139_final_engine.json`
(`995cb4a8…`, byte-identical). Same target, frozen engine, freeze `4d3458d8`,
closure `ff05e56c…`, 16G/8G caps, 900/1200/600 s timeouts and attempt budget 1:
the experiment begins at engine target access (emission included);
infrastructure failures permit retry only under identical conditions; all
target-dependent outcomes are final; a completed emission preserves exact
answer bytes and SHA-256 without regeneration; the development agent must not
inspect protected intermediates during recovery. No protected access, probe or
spend; no engine/freeze edit; owner authorisation still required.

T11.139.34 quotient-inference transfer on the frozen engine for
`x86.bignum_cmul_p384_alt` and `x86.bignum_cmul_p521_alt` (2026-12-27; receipt
`research/receipts/t11_139_cmul_quotient_transfer_p384_p521.md`): on freeze
`4d3458d8` with the release `emit_x86` (`2a6a5706…`) and no engine edits, each
public development row was emitted once (`p384_alt` 496,710 B `3c45b368…`;
`p521_alt` 496,716 B `5c0507e7…`) and captured once under the largest
preflight-compliant 2 GiB cap (no cap fire; outer peaks 465,584 KiB and
465,488 KiB). Both tactics completed and refused the original goal with
`CMR_REAL: cannot force residual quotient atoms count=9` (row counts 36 and 39;
exact refusal dumps saved), so the quotient-error route does not close these
rows and both remain `unsupported` development rows. A first `p384_alt` capture
attempt was refused by a nested compile-stage preflight at 5 GiB available and a
labelled second attempt at the same 2 GiB cap completed after memory rose to
7 GiB (no override). Freeze `4d3458d8`, engine binaries and tracked sources are
unchanged; no coverage, admission, ledger or refreeze change; no protected
access or spend.

T11.139.33 fresh immutable sealed preregistration for `x86.bignum_tomont_p384`
(2026-12-27; receipt `research/receipts/t11_139_final_preregistration.md`): new
`research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json`
(40,096 B, SHA-256 `995cb4a8…`, schema `tekmerion.preregistration.v1`,
`status=awaiting_owner_authorization`) pins the protected target to clean HEAD
`e6f19805` (freeze `4d3458d8` last written at `feacad10`; native
`freeze_sealed_engine --verify` `verify=ok` before and after) and the 19-source
closure `ff05e56c…`, with release emitter, bridge, adjudicator, capture driver,
image, caps (16G heavy, 8G preflight), timeouts (900 s kernel/emission, 1200 s
outer, 600 s preflight), attempt budget 1, expected `CheckedVerdict` (`hyp=0
frees=0 mask=[1, 2, 3]`) and the exact owner-facing native pipeline. Both
withdrawn-unspent predecessors are preserved byte-identically. The T11.139.32
rehearsal passed the native stages on the permitted `x86.bignum_tomont_p384_alt`
at the host-compliant 2G diagnostic; the real 16G rehearsal remains blocked at
8 GiB available (48 GiB required). No protected target was accessed, probed or
spent; no engine/freeze edit.

T11.139.32 sealed-pipeline rehearsal on the permitted development/admitted target
`x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT` (2026-12-27; receipt
`research/receipts/t11_139_sealed_pipeline_rehearsal.md`): a native-only
preregistration (no Python) pinned to clean HEAD `cee0c4a0` and final freeze
`4d3458d8` with a rehearsal guard manifest and native freeze attestation was
verified by native `sealed_preflight` (blindness, freeze_identity,
jail_selftest, digest_pins, reserve: all OK), the native `sealed_spend_gate`
plan-only route (`forward-mont`, attempt budget 1), sealed-jail emission
(822,139 B, `86bafd9c…`, byte-identical to the admitted emitted answer), and a
sealed-clean cold capture on the existing audited x86 image (manifest/meta
byte-identical to the committed pins), ending in `CheckedVerdict`
(`hyp=0 frees=0 mask=[1, 2, 3]`, independent `adjudicate` rc=0, automatic x86
`bytes_loaded` constructor retry, `hand_choice_count=0`). Honest host blocker:
the primary real-condition commands (16G cap / 8G preflight) were refused by the
mandatory 3x cap preflight at 8 GiB available (rc=3, no launch, no override);
the `CheckedVerdict` is from the preregistered host-compliant 2G diagnostic
(outer 222.1 s / peak 918,640 KB; inner 120.1 s / peak 674,424 KB), not the
real 16G condition. No protected target access/spend, no engine/freeze edit, no
reserve or coverage change.

T11.139.28 CMUL quotient-error invariant and generic quotient certificates
(2026-12-27; receipt `research/receipts/t11_139_cmul_quotient_invariant.md`,
decision
`research/decisions/0045-quotient-error-certificates-and-refreeze.md`):
`tools/bridge_cmul.ml` gains a generic quotient-error certificate route —
exact linear proof of `-p <= P - q*p < p`, integer sign split, two-case
correction (`r + p` if `r < 0`, else `r`) with `0 <= z < p` and `z == P (mod p)`
— plus structural word-operation linearisation and product bounds, with no
target, register, modulus or atom special case and no increase to existing
guard/split limits (new bounded 48/80 forcing caps). The residual analysis
shows the eight residual quotient atoms are integer/piecewise and not a
rational mod-p span obstruction. New quotient HOL Light selftest: 25 checks,
0 failures; existing CMUL certificate and forward-Montgomery selftests remain
68 and 445 checks, 0 failures. `x86.bignum_cmul_p256` is re-emitted (496,672 B,
`86e2e86b…`) and kernel-closes (`===CLOSED===`, 4 GiB cap, 371,712 KiB peak);
public `x86.bignum_cmul_p256_alt` transfers and also closes (`===CLOSED===`,
496,692 B, 410,496 KiB peak). Gate: 283 rows re-emit `RC0=283`, 279 frozen
answers byte-identical, coverage remains 283/898. Freeze v2 refrozen natively
(`ce512129…` to `4d3458d8…`, `verify=ok`; bridge `083e0bab…` to
`28d63a88…`; closure `b2e7da41…` to `ff05e56c…`) with native-validated
digest-pin ripple in four construction records, the private-witness rehearsal
receipt and two freeze fixtures. Honest limit: a host-memory cap prevented
rebuilding the Rust crate for the measurement-only instrumentation anchor unit
test (5 GiB cap peaked at 4.24 GiB); the anchors were independently checked
(45/45) and the unchanged freeze/ripple test binaries pass; orchestrator to
rerun the unit test on a free host.

T11.139.27 seven-construction verification on the freeze-v2 candidate engine
(2026-12-27; receipt
`research/receipts/t11_139_seven_construction_verification.md`): on HEAD
`93cf31c3` with `research/sealed/frozen.json` `ce512129…` verified by the native
v2 verifier and release `emit` `d703b3b4…` / `emit_x86` `2a6a5706…` unchanged,
all seven constructions pass: `arm.bignum_tomont_p384` returns a
`CheckedVerdict` (`hyp=0 frees=0 mask=[1,2,3]`, 2026.6 s inner / 2050.4 s
outer, peak 814,560 KB); `x86.bignum_tomont_p384_alt`,
`x86.bignum_tomont_p256_alt` and `x86.bignum_tomont_p256` kernel-close with
`EMITTED_SUBGOALS=0`; and `dev_real_p384`,
`x86.bignum_tomont_real_x86_p384` (automatic `X86_MK_CORE_EXEC_RULE` retry) and
`arm.bignum_tomont_real_p521` return `CheckedVerdict`s. The accepted-row
emission gate re-emits all 283 current rows (`RC0=283`, `FAILED=0`), with all
279 historical frozen rows byte-identical and the four newer admitted rows
matching current emission. `x86.bignum_tomont_p256_alt` remains `unsupported`
in the coverage ledger (no admission claimed). No regression, ablation,
engine/bridge change or refreeze; the exact-engine candidate identity is
recorded for the orchestrator.

T11.139.25 freeze completeness (2026-12-27; receipt
`research/receipts/t11_139_freeze_completeness.md`, decision
`research/decisions/0044-freeze-binds-loaded-construction-sources-and-config.md`):
the freeze schema advances to `sealed-engine-freeze/v2` and gains fail-closed
verification (`freeze_sealed_engine --verify`) that rebuilds from the current
tree and reports field-level differences. The document binds the loaded
construction-source closure derived from the authoritative emitters and route
loaders (`ANSWER_SOURCES`, all `route_support_sources` branches,
`inline_answer.rs`, arithmetic-derive script constants, transitive HOL
directives): 19 files, aggregate digest `b2e7da41…`. It also binds effective
inference configuration and defaults (`fwd_split_limit=4`, the `fwd_wc_*`
sample/cap defaults, mask-pair and slice-control defaults, environment-variable
names, compiled emitter defaults), target/expected-statement identities,
execution-environment identities, and resource conditions (caps, timeouts,
build/test worker settings, single-session lock) with their wrapper scripts.
`research/sealed/frozen.json` was refrozen natively (`3e320999…` to
`ce512129…`) and reproduces byte-identically; release binaries are unchanged
(`emit` `d703b3b4…`, `emit_x86` `2a6a5706…`). New tests exercise one-byte source
mutation, removed and unbound sources, a newly introduced loaded dependency,
effective config/default changes, changed kernel/execution/target/resource/
engine identities, legacy schema and missing fields (9 passed, 0 failed);
affected `xcii228`, `t11_131_6b` freeze parity, `t11_118_18`, `t11_131_7h`
freeze fixtures and evidence-dimension ripple suites pass. The v2 fixture
expected output, four construction-record evidence digests, the private-witness
rehearsal receipt and two experiment fixtures were updated/validated natively.
Honest limits: egress unverified; defaults and environment-variable names are
pinned, not transient runtime overrides; the closure is the union over all
routes; the freeze is not on the verdict path.

T11.139.24/30 test-failure repair and test-authority separation (2026-12-27;
receipt `research/receipts/t11_139_test_failure_repair.md`): all 96 pre-existing
failures in the no-fail-fast suite are cleared and authority expectations are
separated. The full `cargo test --offline --no-fail-fast` records **4707 passed,
0 failed, 9 ignored across 567 test-result targets** under
`tools/cap_cargo.sh --timeout 3600 16G` (1348.4 s, 9,448,004 KB sampled group
peak); the complete unskipped `tools/selftest.sh` prints `SELF-TEST PASSED` under
`tools/cap.sh --timeout 10800 16G` (3607.7 s, 11,068,680 KB sampled group peak).
The two blocking `--lib` failures are fixed: `TEKMERION_PROP_TRACE` is in the
authoritative `ENV_VARS`/`ALL_ENV_VARS` registry, and the coverage filter reads
`research/axis-a/coverage-summary.json` (`by_arch.x86.accepted`) rather than a
hardcoded literal. Historical 279-row gate/manifest and receipts remain bound
to 279; live 283 admission coverage is read from the validated ledger; the
historical Montgomery classifier scope is pinned in
`tests/fixtures/t11_131_7h/montmul_classifier_scope.json` and cross-checked
against `coverage.csv`; generated reports/fixtures were refreshed with native
tools (template provenance, self-containment replay 250/283 overall, coverage
frontier, marginal cost/lifecycle/memory ledger/performance/dashboard,
math-dependency metrics, port matrices, native experiment reports). Section 6b
`mutate` still writes 16 `INVALID_MUTANT` because its scratch copy excludes
`research/` (pre-existing harness defect, also disclosed in
`t11_139_full_selftest_validation.md`); `tools/selftest.sh` now preserves and
restores the tracked `mutation-report.json`/`lifecycle-report.json` around the
harness sections, and `mutate_lifecycle`'s finite suite timeout was raised from
900 s to 2400 s for the heavier suite (lifecycle 5/5 killed, parser score
16/16). Full details and the 96-row classification are in the receipt.

T11.139.16 compliant full self-test validation (2026-12-27; receipt
`research/receipts/t11_139_full_selftest_validation.md`): `tools/selftest.sh` now
defaults its Cargo invocations to no debug info, one build/test job, one test
thread and no incremental cache (caller-overridable), fixing the capped compile
out-of-memory blocker without removing any test or assertion. A complete
selftest run under `tools/cap.sh 20G` (403.7 s, 4.2 GB peak) passes sections 1-5
and 6b, and fails sections 6a and 7 only on two pre-existing library tests. The
no-fail-fast suite reports 4642 passed, 96 failed and 9 ignored across 33 test
targets, all pre-existing at the starting commit (ledger 283 versus 279 fixture
drift, portability paths and generated-output drift); the mutation harness
marks all 16 sites invalid because its scratch copy excludes `research/`. The
runtime gate suite passes 12/12 and `python_free_launch_selftest` passes 19/0.

T11.139.23 CMUL closure allocation correction (2026-12-27; receipt
`research/receipts/t11_139_cmul_closure_correction.md`): `tools/bridge_cmul.ml`
now uses a guarded integer linear close (8-assumption threshold) and a bounded
exact rational linear certificate with bounded Chvatal-Gomory rounding for the
CMUL closure searches, with no fallback to general `INT_ARITH_TAC` on large
hypothesis bundles; new `tests/bridge_cmul_cert_selftest.sh` passes 68 checks.
`x86.bignum_cmul_p256` re-emits as 450,054 B (`2ce6f5af…`) and its 6G
instrumented capture exits `rc=0` at ~0.43 GB sampled peak in 69 s with a
bounded refusal (`CMR_REAL: cannot force residual quotient atoms count=8 ...
rows=24`), not a kernel verdict; `x86.bignum_cmul_p256_alt` shows the same
bounded refusal (`count=10 ... rows=30`). All 279 frozen accepted rows re-emit
byte-identical (plus 4/4 newer rows); no refreeze (frozen.json unchanged;
bridge source unpinned).

T11.139.15 launch-level Python execution enforcement (receipt
`research/receipts/t11_139_launch_python_sandbox.md`): `tools/python_free_launch.sh`
launches delegated commands under bwrap with dynamic interpreter discovery and
read-only `/dev/null` masking of every resolved target (fail-closed preflight,
no capabilities, `NoNewPrivs=1`, fresh PID namespace/proc, further user
namespaces disabled, host control/display sockets hidden), verified by
`tools/python_free_launch_selftest.sh` (all discovered paths and escape probes
refused; `cap.sh`, Rust, Cargo, OCaml and HOL Light work inside; `hf` read-only
intact outside). The PATH shim in `tools/no-python-shim/` is secondary, not the
boundary. `README.md` no longer presents a runnable interpreter command in live
prose and `research/rust-port-inventory.{json,md}` were regenerated by
`port_inventory --write`, fixing `test_python_runtime_gate_real_repository_is_clean`
without weakening the gate. Honest limit: archive extraction or renamed/bundled
interpreters are not blocked by path masking.

T11.139.14 sanctioned admission lifecycle under decisions 0042/0043 (this revision;
receipts `research/receipts/t11_139_admission_lifecycle.md` for the bound
construction evidence and `research/receipts/t11_139_admission_official_eval_and_apply.md`
for the isolated evaluator, apply and post-apply validation):

- `admit_candidates` now generates the seven missing evidence-cycle records through
  existing native machinery (accepted-identity audit, append-only dependency-closed
  replay row from the fresh no-prefix sealed capture, current emission, construction
  record, evidence dimensions/keys, bound observation) transactionally and
  fail-closed; the locked `base.ml` semantics digest is reused from recorded
  accepted observations only under the matching pinned commit (`5e0fc782…`; arm
  `4e08e32c…`, x86 `0883b22b…`), with mismatch/unlocked-tree refusal.
- Decision 0042 `locked_not_consulted` text provenance: `measurement=not_measured`,
  `overlap=null` (never `0`/"zero overlap"), mandatory access evidence, named
  fail-closed refusal `text-provenance-not-consulted-unproven`; historical token-LCS
  measurements unchanged.
- Decision 0043 receipt ingestion only (never runs the evaluator/Python): validates
  the five pinned `.py` digests, problem/answer digests, command, isolation, rc,
  stdout/stderr digests and `OK` verdict. Tests: 9 unit + 8 integration pass.
- The orchestrator ran the frozen official evaluator as an isolated external
  judge under decision 0043 (`bwrap --unshare-net`, repository mounted read-only,
  only git-ignored `.bench` writable, one candidate at a time); all four receipts
  judge `OK` (`research/receipts/t11_139_official_eval/<slug>.json`), and the
  transactional `--apply` admitted all four (`admitted=4`): coverage
  **279→283/898** (`coverage.csv` sha256 `200b4406…`→`0fa5aa53…`), transaction
  `research/receipts/t11_138_admission_transaction.json`.
- Post-apply consistency via native Rust tooling only (no hand edit of
  coverage/ledgers): derived registries/pending-repair/dependency-closure/dashboard/
  doctrine/sealed/coverage-frontier reports refreshed; `self_containment_status`
  fail-closed expected constants updated 279/246→283/250; `current_evidence --check`
  resolves 283 identities with 0 missing; strict self-contained **250 accepted +
  33 pending repair**, post-lock clean-provenance included **1** separately (rule
  unchanged). Live 279-pinned assertions/docs updated while the historical 279-row
  re-emission gate and 256-row invariant stay intact; tests pass except listed
  pre-existing fixture/report drifts (companion receipt §3–§4). `template_provenance --check`
  still fails closed on stale census emitter-source identity (expected; no census
  refresh). Disclosed Python-rule violation during early read-only inspection
  (output discarded); the only Python run was the orchestrator's frozen evaluator
  under decision 0043. No engine/refreeze change, no proof-tree read or unlock, no
  new held-out/sealed access.

T11.138/T11.139.13 reviewer 7-step caps, lookahead, mod-p coefficient pairs, gate
and refreeze (committed `d6043def`; receipt `research/receipts/t11_138_cap_lookahead_coeffpairs.md`):

- Generic bridge only, `fwd_split_limit=4`: all `fwd_wc_*` caps/early exits record
  name and size (printed with refusals and as the trailing `wc_caps` dump line);
  `fwd_wc_max_rows=512` replaced by exact duplicate/dependent-row dropping then
  connected-to-undecided filtering; widest-first residual reduction over all rows
  and fixed values; sound kernel-replayed `w_lt` one-step lookahead; equal/cancel-
  mod-p leftover pairs proved from bounds before sampling; fixed deterministic
  sample count (`fwd_wc_sim_samples=64`), no clock in the loop.
- Offline mirror (`tests/t11_138_wc_caps_lookahead_pairs.rs`, 3 tests):
  `tomont_p384_refusal_dump.txt` → 1 atom `carry_s126`, lookahead forces 0
  (`carry_s123` neither value); `p256_alt_refusal_dump.txt` → 14 bounds-proved
  equal pairs (incl. `carry_s26=carry_s30`), 0 residual atoms.
- Kernel gate: `tomont_p384` sealed `CheckedVerdict` (`hyp=0 frees=0
  mask=[1,2,3]`, 1978.2 s, 645,460 KB, `w_lt_lookahead_hit=64 miss=3`);
  `p256_alt`/`p384_alt`/`p256` kernel-close (`===CLOSED===`, 0 subgoals;
  `Residual`/`verified_close=false`, unadmitted); `dev_real_p384`, `x86_p384`
  (automatic CORE retry), `p521` `CheckedVerdict`; 279-row gate `279/279` `rc=0`
  byte-identical. Rust targeted suites 26/26, selftest `checks=445 failures=0`.
- All gate items passed ⇒ refreeze run; zero-delta byte-identical to
  `research/sealed/frozen.json` `3e320999…` (bridge `57bbddf2…`, release `emit`
  `d703b3b4…`, `emit_x86` `2a6a5706…`); artifacts stored and verified. No sealed
  access; no new held-out evaluation; `p256_alt`/`p384_alt` development routines
  with original held-out records preserved; coverage remains **279/898**.

T11.138/T11.139.12 word-congruence inference, simulation facts, p384_alt close and
held-out p256_alt run (working tree; receipt `research/receipts/t11_138_p384alt_word_congruence.md`):

- Generic mod-2^64 word-congruence inference (`x=y` when both bounds lie in
  `[0,2^64)`), deterministic-simulation-proposed/kernel-proved constant and
  equal-pair facts to fixed point, binary negation-mask rows, and rational
  row-contradiction fallback are wired into the production bridge; no target,
  modulus or register special cases and `fwd_split_limit=4` is unchanged.
- Step-1 `x86.bignum_tomont_p384_alt` refusal dump: `n_atoms=402 n_rows=201
  n_bounds=804 bad=148 split=87 forced=7 tag=split_refuse`. On the final bridge
  the emitted tactic kernel-closes (`===CLOSED===`, `EMITTED_SUBGOALS=0`;
  `Residual`/`verified_close=false` because unsupported/unadmitted) in 546.2 s
  with 761,792 KB sampled peak; debug trace: meaning rows 24/bounds 12,
  congruence rows 29, 160 valid simulation samples, proposed constants 43/
  bounds 2/pairs 186, split depths 4→3→2→1. Actual result is closed (not ~5
  leftover bits); offline simulation lists the six Montgomery-cancellation pairs
  and the production log records 465 kernel-proved `pair ok` lines.
- Validation: bridge selftest `checks=445 failures=0` (run at the 3G cap
  largest allowed; 4G preflight refused), targeted Rust suites 23/23;
  `x86.bignum_tomont_p256` kernel-closes (93.0 s); `dev_real_p384` checked
  (65.4 s), `p521` checked (171.0 s), `x86_p384` checked with automatic CORE
  retry (235.2 s); `tomont_p384` refused `FWD_SPLIT_LIMIT` 10 residual atoms at
  branch 44 (1167.2 s, 722,268 KB) — open regression vs prior 191/128 close;
  279-row gate `279/279` `rc=0` and byte-identical to `results_frozen_898.tsv`.
- Refreeze output byte-identical to `research/sealed/frozen.json` sha256
  `3e320999…` (bridge `eb3829ad…`, release `emit` `d703b3b4…`, `emit_x86`
  `2a6a5706…`); artifacts stored and verified (`store=ok`, `verify=ok`).
- One held-out run of `x86.bignum_tomont_p256_alt` on the frozen engine:
  `TacticFailed` / `FWD_SPLIT_LIMIT: refusing to split 28 residual binary atoms
  (limit 4)` (107.0 s, 706,924 KB peak, dump sha256 `75b0ba3c…`); no verdict,
  no preregistration (refusal), no engine edits afterwards; coverage **279/898**.
- `src/tools/tomont_memory_diagnosis.rs` patch anchor updated in source for the
  new `solve_residual` shape (not recompiled; 3G build cap fired on the debug
  library); no sealed access and no git write operation was performed.

T11.138/T11.139 mask pairs off by default, refreeze and held-out p384_alt run
(working tree; receipt `research/receipts/t11_138_pairs_off_validation_and_p384alt.md`):

- Mask-pair derivation is off by default (`TEKMERION_FWD_DISABLE_MASK_PAIRS=0`
  re-enables it); generic switch unchanged otherwise. Validation under the new
  default: `x86.bignum_tomont_p256` kernel-closes (`===CLOSED===`, 0 subgoals;
  unsupported, unadmitted); `dev_real_p384` checked (3/3, 146.7 s), `x86_p384`
  checked (`CheckedVerdict`, automatic CORE retry), `p521` checked (2/2, 140.3 s),
  `tomont_p384` checked (191/128, 2488.0 s, cgroup peak 808,164 KB,
  `hyp=0 frees=0 mask=[1,2,3]`); 279 accepted rows `279/279` `rc=0` and
  byte-identical to `results_frozen_898.tsv`.
- Release binaries rebuilt; engine refrozen: `research/sealed/frozen.json` sha256
  `3e320999…`, bridge sha256 `011aae48…`, release `emit` `d703b3b4…`, `emit_x86`
  `2a6a5706…`; new content-addressed artifacts stored and verified.
- `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_new_engine.json`
  marked `withdrawn_unspent` with immutable fields preserved; sealed target not
  accessed, probed or spent.
- One owner-permitted held-out run of `x86.bignum_tomont_p384_alt` on the frozen
  engine returned `TacticFailed` / `FWD_SPLIT_LIMIT: refusing to split 87 residual
  binary atoms (limit 4)` (99.1 s, peak 603,596 KB), no verdict; emitted tactic
  and console preserved; no engine edits afterwards; coverage remains **279/898**.
- `AGENTS.md` §11 revised per owner directive: never use Python for work; version
  or path probes are unnecessary (log one line and continue if one happens);
  never edit `.py`; frozen-oracle read-only exception retained.

Owner admission rulings recorded as decision records (2026-12-26; no coverage
change by themselves):

- `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md`:
  for routines never exposed to the locked upstream human proof, text-provenance
  evidence may be `locked_not_consulted`, labelled **not measured** (`null`, never
  0 or "zero overlap"), with mandatory access evidence and fail-closed refusal.
- `research/decisions/0043-isolated-official-evaluator-python-exception.md`: the
  unmodified frozen official evaluator (`.bench/s2n-bignum-bench`) may run by the
  supervising process as an isolated, digest-pinned external judge for admission
  receipts; never on the construction path, never in delegated subagents, never
  as a substitute for the fresh kernel `CheckedVerdict`.

T11.138/T11.139.11 sanctioned admission path and P384 regression ablation
(working tree; receipt `research/receipts/t11_138_admission_and_p384_regression.md`):

- New fail-closed transactional admission tool `tools::admit_candidates`
  (`src/tools/admit_candidates.rs`, `src/bin/admit_candidates.rs`, 9 unit tests)
  with expected-statement fresh derivation, artifact binding, frozen-emitter
  determinism, self-containment, provenance, fresh kernel `CheckedVerdict`
  (`hyp=0`, `frees=0`, `mask=[1,2,3]`) and established admission-evidence checks;
  `--apply` is transactional with rollback and was not used. `tools/sealed_capture.sh`
  gained an optional `--artifact-bindings <csv>` staging override.
- Check-only run refuses all three candidates (`arm`/`x86`
  `AMONTSQR_P256_ALT_CORRECT`, `x86.bignum_tomont_p256`) on exact established-cycle
  blockers (audit/replay/emission/construction/evidence rows, locked semantics model,
  token-LCS, Python-only historical evaluator); substantive fresh `CheckedVerdict`s
  pass; coverage remains 279/898 with the 279-row invariant intact.
- P384 ablation (`ae40ecac` vs frozen `0a443748`/`beee73e9`, 240 s arms): new
  meaning-based mask inference is innocent (0/22 derived rows, 1.8–3.4% time); cost is
  pre-existing mask-pair derivation and induced `cert_lp_fail`. Current engine with
  `TEKMERION_FWD_DISABLE_MASK_PAIRS=1` restores `tomont_p384` checked verdict:
  191/128 branches/completions, 2442.8 s, peak 817,352 KB (cgroup), `===CLOSED===`,
  `hyp=0 frees=0 mask=[1,2,3]`. No engine code changed.

T11.138/T11.139.10 meaning-based mask inference (working tree; receipt
`research/receipts/t11_138_mask_semantics_p256.md`):

- Production bridge infers `w=(2^64-1)c` (normal/reverse) masks from defining
  rows and bounds with bounded small-atom splits, adds `word_and`/value rows via
  `FWD_MASK_AND_WORD` and re-solves at unchanged `fwd_split_limit=4`; generic,
  no name/literal special cases; offline Rust mirror and new test/driver checks
  (bridge selftest 440 checks; 21 targeted Rust tests pass).
- `tomont_p256` dump: 3 residual atoms + `carry_s107`, 4 decision cases, both
  goals hold. `x86.bignum_tomont_p256` emitted tactic kernel-closes
  (`===CLOSED===`, `subgoals=0`, unsupported row => `Residual`,
  `verified_close=false`; coverage unchanged 279/898).
- Private routines: `dev_real_p384`, `x86_p384`, `p521` checked; `tomont_p384`
  timed out at the 3000 s inner budget after 134 branches / 88 completions.
  `x86.bignum_cmul_p256` retried under 16G: `capped_at_16G` (rc=134, state
  saved; not retried at a higher cap).
- 279 accepted rows re-emitted `rc=0` and byte-identical to frozen
  `results_frozen_898.tsv` (279/279); AMONTSQR admission still refused
  `not-official-accepted` (279/898, no sanctioned ledger writer).
- Refrozen `research/sealed/frozen.json` sha256 `84842fda…` (bridge
  `3854d6a4…`; release `emit` `2f46e532…`, `emit_x86` `493b5262…`); no sealed
  target probed or spent, held-out `x86.bignum_tomont_p384_alt` untouched.

T11.139 owner-decision fix (working tree; receipt
`research/receipts/t11_138_mulx_adcx_and_amontsqr.md`):

- The sealed `x86.bignum_tomont_p384` spend was withdrawn unspent; its
  preregistration is preserved as `withdrawn_unspent`, and the held-out
  `x86.bignum_tomont_p384_alt` was not tuned.
- `x86_forward_mont_accumulate` now includes `mulx`, `adcx`, and `adox`; the
  re-emitted `x86.bignum_tomont_p256` accumulate list covers all 24 `mulx`
  steps. A generic pre-kernel `FWD_MISSING_EQUATION` refusal names any
  product/add/sub step that would produce no equation.
- `x86.bignum_tomont_p256` kernel-refuses with 5 residual binary atoms (was 17)
  at the unchanged split limit 4; `x86.bignum_cmul_p256` now reaches the 16G
  cap (`capped_at_16G`, not retried; no verdict).
- The two `AMONTSQR_P256_ALT` rows gained expected-statement/object bindings and
  returned sealed `CheckedVerdict`s; sanctioned admission refused
  `not-official-accepted`, so coverage remains **279/898**.
- Engine refreeze (`research/sealed/frozen.json` sha256 `2f18d4a6…`; bridge
  sha256 `84e9ffb2…`), new engine-revision preregistration awaiting owner
  authorization (no spend), private x86 fixtures for `mulx`/`adcx`/`adox`,
  `shld`, and `sbb r,r` masks, and an execution-level refusal shim in
  `tools/no-python-shim/` (selftest OK; `hf`/`git-xet` unaffected).

## [0.5.7] - 2026-12-19

Release preparation for the post-0.5.6 work on `staging` from `v0.5.6`
(`39b19efd`) through prep base `814d33b8`: new constructors and private-corpus
witnesses, sealed-evaluation infrastructure and trust fences, the
self-containment admission gate, the reserve3 cold-spend outcome and attempt
accounting. Coverage is **279/898 (31.07%) = 235 generated + 44 transplanted**
(ARM 128/463, x86 151/435; provenance **129 structural / 78 ported / 72 mixed**;
solver **210 solver-free / 69 solver-assisted**), with **619 unsupported** and **0
failures/superseded**; the separate documented official-evaluator `OK` counter is
**278/279** (only the sealed 256th row `x86.bignum_madd` is outside it). The
0.5.7 cycle adds **no new coverage row, proof row or sealed independent-synthesis
result**; the ledger is unchanged from 0.5.6. Limits are stated per section.
Receipts `XCII.687`–`XCII.763`.

### Constructors, private witnesses and arithmetic prototypes

- **Typed arithmetic and constructor generalisation (XCII.687, XCII.689–XCII.692,
  XCII.694–XCII.697, XCII.700, XCII.703–XCII.704, XCII.707, XCII.710,
  XCII.712–XCII.713, XCII.715–XCII.716, XCII.729–XCII.731, XCII.733–XCII.734,
  XCII.737, XCII.741–XCII.745, XCII.756).** Typed obstruction relationship
  classes and a shared decoded semantic normaliser; `cmadd` register-role/frame
  independence and widened fresh-seed substitution/register sweeps; width-general
  Montgomery multiplication scaling and reusable unguarded Montgomery primitives;
  an x86 `adx`/`lg` carry-chain dependency graph; ARM/x86 `amontsqr` production
  generalisation; private real-arithmetic `tomont`/`cmul` corpora and sealed
  kernel-checked witnesses; width-generic selection/correction instantiation;
  constant-time loop selection and relational constant-time work; shared scalar
  arithmetic calculus, product-lattice recognition and unified Montgomery
  calculus; residual-directed discovery (DSFB) obstruction-directed discovery; general modular
  reduction/inversion; tiered exact arithmetic; a certified linear-inequality
  bound synthesis prototype with exact certificates; a native arithmetic
  certificate check; concrete-counterexample failure memory; the adaptive sparse
  linear certificate and incremental DSFB residual-intelligence prototype.
  **Limit:** prototypes and private/dev-corpus results; the `amontsqr`
  official-evaluator `OK` on four answers did not admit coverage because two
  `_alt` rows refused at compile for unbound `mmlemma`/`swlemma` (XCII.746), so
  coverage stayed 279/898; no synthesis or benchmark-coverage claim.

### Sealed-evaluation infrastructure, acceleration and trust fences

- **Protected populations, sealed-clean acceleration and trust fences
  (XCII.702, XCII.705–XCII.706, XCII.717–XCII.718, XCII.721–XCII.725,
  XCII.727–XCII.728, XCII.732, XCII.735–XCII.736, XCII.738–XCII.739,
  XCII.757).** Two complementary protected populations (A supported-shape, B
  unsupported-shape); v4 witness rule with public-query preconditions/modulus
  class; engine refreeze at the current head; sealed-clean image and warm fork
  server, bounded parallel batch, instruction-effect and lemma caches with
  fail-closed trust fences; sealed-check profiling; preloaded `Mont_help` image
  trust fence; marked acceleration policy; sealed performance-regression gate;
  performance-ambitions report; bounded deterministic internal parallelism; full
  lifecycle instrumentation with automatic performance receipts; and a layered
  content-addressed mathematical-state snapshot prototype with a fail-closed
  creation/restore trust fence and proof-carrying transitions. **Limit:** these
  are development/prototype measurements (the snapshot fixture restore/cold ratio
  is about 0.99 with no meaningful speedup claimed, and there is no HOL
  kernel-state serialization or theorem-value marshaling); no HOL/kernel-speedup,
  coverage, reserve or soundness claim.

### Coverage frontier, planning and derived reports

- **Frontier, planning and reporting (XCII.688, XCII.708, XCII.726, XCII.740,
  XCII.760).** Marginal engineering cost per accepted theorem derived from
  committed git blobs; coverage frontier, capability dependency graph and
  heuristic leverage scheduling; an RSA compact-certificate plan and its refreshed
  report; level-2 diagnostic refinement with provenance, `bound_derivation`
  primitive decomposition, an explicit AND/OR hypergraph with an exact
  small-budget portfolio optimiser, level-4 calibrated cost blending only where
  unambiguous committed observations exist, and a generated metamorphic
  noninterference proof for protected membership. **Limit:** planning/diagnostic
  artefacts with heuristic weights and stated scope; protected-target isolation
  is aggregate-only and no target hint, coverage or spend outcome is produced.

### Self-containment, trust fences and red-teaming

- **Self-containment, mutation and pipeline hardening (XCII.747, XCII.754,
  XCII.755, XCII.761, XCII.762).** Static fail-closed self-containment scanner
  over all 279 accepted answers: **246 self-contained / 33 unbound** (12 distinct
  unbound identifiers, 37 occurrences; `mmlemma` and `swlemma` traced to
  hand-written/ported emitter templates with harness-supplied bindings, and the
  ARM harness line recorded as an evidence gap); the condition is a permanent
  admission gate (decision 0016); a deterministic all-279 no-prefix replay matrix
  verified committed evidence and re-executed a bounded 11-row subset (8 pass, 3
  unbound; the other 268 rows are explicitly evidence-derived). A deterministic
  theorem/specification mutation harness on the private cmul row killed
  **91/100** instruction mutants by bounded counterexample search (9 survivors
  recorded with equivalence reasons), refused a 5-mutant kernel/adjudicator
  subset **5/5**, and refused weakened conclusion/loosened precondition
  statements **2/2**. The pipeline red-team suite refuses **109/109** attacks
  across seven categories; receipt lint checks count arithmetic and acronym
  expansion; and an append-only hash-chained engine prediction log records
  **2/2** prospective predictions correctly observed in the committed calibration
  report. **Review correction (2026-12-23):** the 33 unbound rows are relabelled
  "needs emitter change and refreeze"; the 16 byte-routine rows at 4/6 limbs are
  all kernel-checked (16/16 `CheckedVerdict`, hyp=0/frees=0/mask=[1,2,3]; the 8
  x86 rows use the documented structural `X86_MK_CORE_EXEC_RULE` retry), refrozen
  once, and evaluated `OK` 16/16 in a bash/jq-transcribed evaluator rehearsal
  (unmodified `synchk.sh`/`run-answers.sh`), but admission is blocked by the
  fail-closed committed census and the decision-0002 proof-access lock
  (`semantics-model-missing:arm/proofs/base.ml`); strict remains 246 (262 not
  claimed) and clean-provenance remains 1 (receipt
  `t11_120_8_byte_order_kernel_admission.md`). 17 rows remain: 8 p384 rows
  covered by `swlemma`/`mmlemma` (Montgomery; may be supplied by mod-p solve
  work), 2 `BIGNUM_FROM_MEMORY_LT_P521`, 2 p256k1 rows (the historical
  `.bench/xcii39/spent-union.json` path in 36 emit.log files maps to the
  committed `research/axis-a/spent-union.json` permit), 1 Karatsuba ADK,
  2 shift, 2 negmodinv. Strict and clean-provenance counts remain separate.
  **Limit:** the 33 unbound rows remain in the ledger pending
  repair/removal review with no coverage edit; the mutation and red-team results
  are bounded tooling evidence, not kernel soundness proofs; prediction
  calibration has only 2 scored records.

### Reserve routing, attempt ledger, cold spend outcome and OTS status

- **Reserve routing, attempt ledger, cold spend and OTS (XCII.748–XCII.753).**
  Generic `tomont` routing plus `--plan-only` emitter mode and a plan-only routing
  gate; a deterministic spend-driver rehearsal; reserve3 attempt 1 voided
  append-only after a pre-kernel routing refusal and the target returned to the
  active reserve; attempt 2 on `arm.bignum_tomont_p384` emitted a 428,057-byte
  answer (`7ea3fd16…`) under the post-XCII.748 frozen engine, plan-only gate OK,
  preflight OK, but its single permitted cold kernel replay hit the preregistered
  2G cap (`Fatal error: allocation failure during minor GC`, kernel rc=134,
  `kernel_verdict=capped`, `outcome_class=capped`); the target is spent (cumulative
  **8 spent**, **32 active**), with no retry and no coverage/admission claim.
  Spent/voided ids are excluded from live v4 eligibility and selection (**5
  witness-eligible / 4 currently eligible / 29 ineligible**), every kernel attempt
  and execution-constructor switch is recorded in a structured attempt ledger,
  and OTS status is durable: **20 anchors, 2 original Bitcoin attestations, 14
  upgraded Bitcoin attestations, 4 calendar-only pending**, originals immutable
  (two historical target-digest mismatches reported, not edited). **Limit:** no
  sealed independent-evaluation claim; attempt budget exhausted; pending OTS
  proofs are not confirmed timestamps.

### Confidence intervals, sequential stopping and attempt budgets

- **Statistical protocols and attempt budgets (XCII.758–XCII.759).** Exact Wilson
  score intervals and a reproducible 28-rate report with explicit not-converted
  entries; a future-only preregistered sequential stopping rule; a future-only
  per-target attempt-budget protocol (default 1, unlimited attempts forbidden)
  with bounded failure-information logging, additive ledger accounting and a
  reproducible attempt table (**11 rows, 10 recorded attempts, 5 closes, 5 refused
  rows, 1 capped row**). **Limit:** future-only protocols; they do not
  retroactively reinterpret reserve3 attempt 2 and make no coverage or admission
  claim.

### Other infrastructure and interfaces

- **Mirrors, guards, access review and API exposure (XCII.693, XCII.698–XCII.699,
  XCII.701, XCII.709, XCII.711, XCII.714).** Hugging Face mirror repair, direct LFS
  sync and Xet sync; OOM incident guard, editor scope and cargo guard; proof-access
  review fixes; and the read-only AI API capability exposure with explicit trust
  boundary and `suggestions_are_evidence=false`. **Limit:** no live reasoning
  service, network mutation or new proof claim.

### Release preparation

- **0.5.7 release preparation, refreeze and census refresh (XCII.763).**
  `Cargo.toml`/`Cargo.lock` bumped to 0.5.7; release binaries rebuilt offline and
  refrozen deterministically (`emit` `2f5c4465…`, `emit_x86` `ff7512ef…`, identical
  across two freeze runs) with content-addressed `.xz` artifacts stored and
  verified; the 279-row emission census refreshed (`matches` yes 233 / no 46,
  unchanged; only identity columns moved); evidence dimensions unchanged (0); the
  three stale `research/axis-a/sealed-reserve-spent.json` evidence hashes in the
  deamont reserve2 construction records refreshed and `hand-choices.csv`
  regenerated through the tool; README/CHANGELOG/SOUNDNESS and derived
  dashboard/CLAIMS/frontier/lifecycle/performance/rate/coverage aggregates and
  reserve report refreshed. **Limit:** no coverage cell moved beyond XCII.682 and
  no commit, tag, merge or crates.io publication is claimed in this entry.

## [0.5.6] - 2026-12-16

Release of the x86 `bignum_deamont` reserve2 unguarded-close fix and official admissions, the
sealed-results `emitted`/`kernel_verdict` schema with its ledger erratum and OTS status, the
shape-tested reserve scope rule, and default-deny proof access with logged unlocks. Coverage is
**279/898 (31.07%) = 235 generated + 44 transplanted** (ARM 128/463, x86 151/435; provenance
**129 structural / 78 ported / 72 mixed**; solver **210 solver-free / 69 solver-assisted**), with
**619 unsupported** and **0 failures/superseded**; the separate documented official-evaluator
`OK` counter is **278/279** (only the sealed 256th row `x86.bignum_madd` is outside it). The
ledger moves **276 → 279/898** (**x86 148 → 151/435**, unsupported **622 → 619**, generated
**232 → 235**, structural **126 → 129**, solver-free **207 → 210**, official-evaluator `OK`
**275 → 278**). All three new rows are **development-exposed** spent reserve2 diagnostics with
`human_proof_consulted=no`, `method=emitter` and `independently_constructed=false`; no blind,
sealed or independent-synthesis claim is made, and the executable Rust⇒Lean refinement remains
conditional on A1–A11/G3. The **33 incomplete accepted evidence rows** remain a separate visible
class. Receipts `XCII.675`–`XCII.685`.

### x86 `bignum_deamont` reserve2 close and admission (+3 coverage)

- **Reserve2 run, kernel residual and unguarded close (XCII.679–XCII.681).** Static public-shape
  classification put 3 of 36 active reserve ids in scope (`x86.bignum_deamont_p256_alt`,
  `x86.bignum_deamont_p384`, `x86.bignum_deamont_p384_alt`); the preregistration was anchored and
  the jailed run emitted **3/3** answers (0 refused, 0 crashed). The sealed kernel check left
  `===RESIDUAL===` on all three with `Failure("DISCH_TAC")` (**0/3** kernel verdicts). XCII.681
  added `MontReductionPlan::unguarded` and generic unguarded x86 mask/carry and conditional-select
  closes (no task-id, modulus-literal or register-literal branch; no human proof read), and all
  three answers sealed `CHECKED` (`hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`).
- **Official-evaluator admission (XCII.682).** `45fb3622…` (7,323 B), `2a78216c…` (25,817 B) and
  `acab67c3…` (25,821 B) return `OK` from the unmodified official evaluator (2.709 s / 9.494 s /
  10.032 s) and `PASS 1,2,3`, `NHYPS 0`, `NFREES 0` in the dependency-closed replay. Ledger
  **276 → 279/898**; all three rows are `official_accepted`, solver-free, measured `structural`,
  `generated`, `currently_admissible=yes`, `currently_reproducible=yes`, `dependency_closed=yes`.
  **Limit:** the targets were already spent by reserve2 and are development-exposed; not blind,
  sealed or independent synthesis.

### Sealed results schema, ledger erratum and OTS status

- **`emitted` + separate `kernel_verdict` (XCII.683).** `tools/sealed_bench.py` renamed the
  emitter-only outcome `proved` → `emitted` (never a proof) and added a separate `kernel_verdict`
  column (`not-run`/`checked`/`residual`/`refused`); `tools/sealed_report.py` reads legacy
  `proved` through an alias while new output uses `emitted`. The historical sealed-results CSVs
  are byte-identical; a normalized reserve2 companion records all 3 rows `emitted` with
  `kernel_verdict=residual`.
- **Session-ledger erratum (XCII.683).** The hand-computed XCII.680 footer is corrected by a
  separate erratum to the ledger truth: **15 sessions, 356.592 s, max 61.217 s, nonzero_rc 6**;
  the historical receipt text is untouched.
- **OTS status (XCII.683).** `ots upgrade` succeeded on scratch copies of the reserve2
  preregistration and reserve archive proofs, but `ots verify` failed because this host has no
  Bitcoin node; both remain **pending/unverified** and the originals are untouched. **Limit:** no
  blockchain confirmation is claimed.

### Shape-tested reserve scope and default-deny proof access

- **Shape-tested reserve selection (XCII.684).** `research/axis-a/reserve-shape-witnesses.json`
  and `tools/reserve_scope.py` require a kernel-checked same-shape witness on an exposed target
  or private/dev-corpus routine; only `fixed_width_x86_demont_inverse_mod` has witnesses.
  Rechecking the **33 active** reserve ids gives **0 in scope**, `spend_permitted=false` and no
  spend; the new reserve3 selector refuses unwitnessed selection. Cumulative reserve spend is
  **7** (reserve1 4 + reserve2 3), 33 active remain, and under the shape rule no remaining id is
  selectable. **Limit:** witness validation checks cited receipt lines/digests, not a fresh HOL
  run; no spend was made.
- **Default-deny proof access (XCII.684).** `tools/proof_access.py` locked the human-proof roots
  (`.bench/s2n-bignum/arm/proofs`, `.bench/s2n-bignum/x86/proofs`, `.bench/ml_files`) to mode 000
  (**1,393 files / 7 directories**). Every persistent `unlock` or `unlock-run` requires a reason
  and operator and appends a mandatory JSONL record to `research/axis-a/proof-consultations.jsonl`
  before permissions are relaxed; `unlock-run` re-locks in a `finally` block. Decision `0002`
  records a dated addendum; the two adapter-needing Python tests use a temporary exposure log.
  The real tree is locked and the exposure log remains empty (0 records). **Limit:** owner-level
  filesystem permissions, not mandatory access control; a deliberate `chmod` or copy outside the
  roots is an override.

### Release preparation

- **0.5.6 release preparation, refreeze and refreshed census (XCII.685).** `Cargo.toml`/
  `Cargo.lock` bumped to 0.5.6; release binaries rebuilt and refrozen deterministically with
  content-addressed artifacts; the 279-row emission census refreshed (`matches` yes 233 / no 46,
  unchanged; only identity columns moved); evidence dimensions unchanged (0); the five stale
  `src/tools/emit.rs` evidence hashes in construction records refreshed and `hand-choices.csv`
  regenerated through the tool; README/CHANGELOG/dashboard/CLAIMS updated. No coverage cell
  moved beyond XCII.682 and no commit, tag, merge or publication is claimed in this entry.

## [0.5.5] - 2026-12-16

Release of the `cmadd` register/span/order genericity work and fresh-seed schedule sweep,
the decoded x86 `bignum_demont_p384` / `bignum_demont_p384_alt` construction and official
admissions, and the x86 `bignum_madd` schedule verification/fix with a rebuilt-refrozen
fresh-seed sweep. Coverage is **276/898 (30.73%) = 232 generated + 44 transplanted** (ARM
128/463, x86 148/435; provenance **126 structural / 78 ported / 72 mixed**; solver **207
solver-free / 69 solver-assisted**), with **622 unsupported** and **0 failures/superseded**;
the separate documented official-evaluator `OK` counter is **275/276** (only the sealed 256th
row `x86.bignum_madd` is outside it). The two new ledger rows (XCII.668) are
**development-exposed** and their construction records record **`human_proof_consulted=yes`**.
All mutation sweeps are development-exposed robustness results under templated/decoded
routes, not independent synthesis, blind evaluation or a new coverage claim beyond 276/898.
The fresh held-out cmadd evidence is schedule reordering only (XCII.664 11/12 before the
XCII.665 fix; XCII.666 20/20 after it, through 12 distinct proof answer files); register
permutations and substitution are development-exposed results from the XCII.655 exhaustive
sets. For x86 madd, XCII.672 Part B re-checks 16/16 and Part C separately checks 20/20 fresh
objects (seed 6721) through 5 distinct canonical proof answer files; 36/36 is only the sum of
the 16 re-checks and 20 fresh objects. Incomplete accepted evidence records are a separate
visible class: 33 of 276 accepted rows (246 gaps: 231 permanently-unrecorded, 15
policy-superseded, 0 recoverable; 15 rows in batch 1 with a superseded certificate, 18 in
batch 2 permanently-unrecorded only) remain accepted/admissible but are not complete records.
Receipts `XCII.661`–`XCII.673`.

### `cmadd` genericity and fresh-seed sweeps

- **Register/span/order parametric `cmadd` route (XCII.661–XCII.665).** The route is now
  register-role parametric, decodes the statement's nonoverlapping code span into a proved
  span-specific bound helper, and canonicalises schedule order including the XCII.665
  moved-load fix. The original emitted answer `316f7887…` (249,701 B) is byte-identical. On
  the XCII.655 held-out population the kernel-checked count moves **2/18 → 18/18** (register
  5/5, schedule 12/12, substitution 1/1; `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`,
  object-bound). Only schedule reordering is fresh held-out evidence: register permutations
  5/5 and substitution 1/1 are development-exposed results from the exhaustive sets used in
  XCII.655, not fresh held-out operators. **Limit:** the emitter route remains **templated**
  with **4 routine-specific hand-authored texts and 4 decisions**, and the variants are
  development-exposed; this is mutation robustness, not synthesis or benchmark coverage.
- **Fresh-seed `cmadd` schedule population (XCII.664/XCII.666).** Fresh held-out cmadd
  evidence is **schedule reordering only**: XCII.664 checked **11/12** before the XCII.665
  moved-load fix, and XCII.666 checked **20/20** after it (20 distinct new schedule-reordering
  objects, seed 6662, emitted **20/20** and kernel-checked **20/20**; `hyp=0`, `frees=0`,
  `axiom_mask=[1,2,3]`, verdict object bound; inner kernel rc=0, expected outer adjudicator
  `ObjectMismatch` rc=5). The 20 fresh objects were checked through **12 distinct proof
  answer files** (groups 5/3/2/2). Register permutations 5/5 and substitution 1/1 were
  skipped as duplicates of the XCII.655 exhaustive sets and are development results, not
  fresh held-out operators. **Limit:** development-exposed mutation sweep under the templated
  route.

### x86 `bignum_demont_p384` and `bignum_demont_p384_alt` (+2 coverage)

- **Decoded shift-cancel construction and official admission (XCII.667/XCII.668).** A decoded
  shift-cancel production construction (no task-id or modulus-literal branch) emits
  `b9e361d0…` (4,314 B) for `x86.bignum_demont_p384` and `c493b8ce…` (4,318 B) for
  `x86.bignum_demont_p384_alt`. Both are sealed `CHECKED` (`hyp=0`, `frees=0`,
  `axiom_mask=[1,2,3]`), return `OK` from the unmodified official evaluator (6.997 s /
  7.614 s), and replay `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`. The ledger moves **274 → 276/898**
  (x86 **146 → 148/435**, unsupported **624 → 622**); both rows are `official_accepted`,
  solver-free, measured `structural`, `generated`, `currently_admissible=yes`,
  `currently_reproducible=yes`, `dependency_closed=yes`. **Limit:** both rows are
  **development-exposed**, and their construction records record **`human_proof_consulted=yes`**
  (the human proof was read read-only during diagnosis; `method=emitter`,
  `independently_constructed=false`); the decoded shift-cancel decoder was built with that
  consultation, and decision 0002 records the standing rule that future constructors never
  consult human proofs (XCII.667 is the last consulted case). Not clean, sealed or independent
  synthesis.

### x86 `bignum_madd` schedule robustness

- **Verification, decoded order fix and rebuilt-refrozen fresh-seed sweep
  (XCII.669–XCII.672).** XCII.669 verified the XCII.464 schedule population (47 variants, 26
  checked before the fix); XCII.670 added decoded schedule-order normalisation and fixed the
  failing order variants; XCII.671 stopped at the resource gate with no command run and is
  recorded as blocked. XCII.672 rebuilt and refroze the release engine, re-checked **16/16**
  previously passing XCII.669 variants (Part B, not fresh), and separately checked a fresh
  post-fix schedule population **20/20** (Part C, seed 6721; `hyp=0`, `frees=0`,
  `axiom_mask=[1,2,3]`, object-bound; outer adjudicator `ObjectMismatch` rc=5 expected, inner
  kernel rc=0). The 20 fresh objects produced **5 distinct canonical proof answer files**
  (groups 8/4/3/3/2). **36/36** is only the sum of 16 Part B re-checks + 20 fresh objects, not
  a fresh-seed claim. The original `madd` answer `ac6c4c0e…` (169,177 B) is unchanged.
  **Limit:** development-exposed mutation robustness, not benchmark coverage, synthesis or a
  blind evaluation.

### Release preparation

- **0.5.5 release preparation, refreeze and refreshed census (XCII.673).** `Cargo.toml`/
  `Cargo.lock` bumped to 0.5.5; release binaries rebuilt and refrozen deterministically with
  content-addressed artifacts; the 276-row emission census refreshed (`matches` yes 230 /
  no 46, unchanged; only identity columns moved, plus `--develop` on the two p384 commands),
  evidence dimensions unchanged (0), the p384 construction-record stale
  `src/tools/emit.rs` evidence hash refreshed and the derived `hand-choices.csv` ledger
  regenerated through the tool; README/CHANGELOG/dashboard/CLAIMS updated. No coverage cell
  moved beyond XCII.668 and no commit, tag, merge or publication is claimed in this entry.

## [0.5.4] - 2026-12-15

Release of the checker-language alignment, typed `cmadd` route gate and honest construction
record, held-out `cmadd` mutation measurement, engine refreeze with automatic harness
accounting, provenance/mirror decisions, shared Montgomery telescope library, reserve-spend
dashboard status, and a bounded literature sweep. Coverage is unchanged at
**274/898 (30.51%) = 230 generated + 44 transplanted** (ARM 128/463, x86 146/435;
provenance **124 structural / 78 ported / 72 mixed**; solver **205 solver-free / 69
solver-assisted**), with **624 unsupported** and **0 failures/superseded**; the separate
documented official-evaluator `OK` counter is **273/274**. No new coverage rows were admitted,
no new proof row was sealed, no formal Rust-checker refinement is claimed, and the held-out
`cmadd` mutation result is a weak **2/18** kernel-checked generality signal. Every coverage row
remains development-exposed. Receipts `XCII.651`–`XCII.659`.

### Checker alignment and cmadd route honesty

- **Rust↔Lean checker language divergences closed (XCII.651).** The Rust native checker now
  rejects a forward premise reference (`R-N28: dangling step reference`), a trailing LRAT
  space (`empty field`), and an empty LRAT deletion `d 0` (`empty deletion list`) exactly as
  the Lean model does; `tests/xcii627_refinement.rs` is re-run with the three XCII.627
  divergences at zero and valid backward-reference / non-empty-deletion controls still
  accepted. **Limit:** the executable Rust⇒Lean refinement remains **conditional on
  assumptions A1–A11 and G3**; no Lean theorem or G3 proof was added, and bidirectional
  equivalence is not claimed (Rust remains stricter on repeated identical literals).
- **`cmadd` route gated on the typed `highdigits` closure shape (XCII.652).** The raw
  `query.contains("highdigits")` route gate was replaced by `parse_highdigits_closure` in
  `src/tools/postcond.rs` and `cmadd_typed_closure_gate` in `src/tools/emit.rs`, binding the
  destination, count, bound, value, lowdigits and return-word expressions plus the guard to
  the parsed statement roles and failing closed with a structural reason. The emitted
  `cmadd` answer `316f7887…` (249,701 B) is byte-identical; perturbed or token-only queries
  are refused.
- **`cmadd` construction record and exposure investigation (XCII.653).** The committed record
  is `method=templated`, `independently_constructed=false`, `emitter_reproduces=true`, with
  **4 routine-specific hand-authored texts** and **4 decisions** (exit split, `a` bound, carry
  bound, `n=1` capture), 3 historical premises + 1 terminal fact, and exposure
  `development-exposed`. The exposure investigation found all **444** sealed manifest/log files
  record `upstream_proof=…bignum_cmadd.ml reachable=no read=no`, with no contrary read event.
  **Limit:** absence of a recorded read is not proof that the human proof was never consulted—
  the manifests cover the sealed capture environment, not interactive development access, and
  no agent/session file-access logs exist; no sealed or synthesis claim is made.
- **Held-out `cmadd` mutation generality is weak (XCII.655).** Across 18 distinct held-out
  same-algorithm mutations (5 register permutations, 12 schedule reorderings, 1 instruction
  substitution) the frozen emitter emitted **18/18** variants, but the sealed kernel checked
  only **2/18** (`register 0/5`, `schedule 2/12`, `substitution 0/1`); the other 16 reached the
  kernel (rc=0) and left residual goals. **Limit:** this is a weak generality/robustness signal
  for the templated route, not benchmark coverage, blind synthesis or independent construction.

### Sealed engine, harness and evidence

- **Sealed engine refrozen at 0.5.4 and automatic session/wall-time accounting
  (XCII.654/XCII.654b).** The release `emit`/`emit_x86` binaries and `Cargo.lock` are pinned in
  `research/sealed/frozen.json` and retained in the content-addressed store; `tools/cap.sh`
  appends `elapsed_s=` and can write a JSONL invocation ledger, and `tools/session_budget.py`
  writes the automatic `kernel_sessions/elapsed_s/max_session_s/nonzero_rc` receipt footer.
  **Erratum (XCII.654b):** the historical XCII.632/637/638 session counts are recovered as
  **lower bounds** and their per-session elapsed time is **not recoverable** from stored logs;
  no historical receipt was rewritten.
- **Shared committed Montgomery telescope library and montmul widths 4–9 closure (XCII.657).**
  The width-parametric Montgomery telescope/carry helpers are committed under
  `research/dev-corpus/shared/mont_telescopes.ml` and `research/dev-corpus/mont/`, rebuilt and
  kernel-load-tested from committed sources only; the XCII.637/638 montmul widths 4–9
  closure is **hand-guided** via committed OCaml helpers (`mont_help_widths.ml`/
  `mont_telescopes.ml`), not the Rust emitter (all `3n−1` top-carry zeros, n=4..9). **Limit:**
  development-corpus library only; not benchmark coverage, not a sealed result and no
  synthesis/generality claim. The dashboard also derives reserve-spend status from
  `research/axis-a/sealed-reserve-spent.json` (4 spent, 36 active; archived 40-task v1).

### Provenance, governance and literature

- **Canonical-history and mirror-provenance decisions (XCII.656).** The unrewritten local /
  Gitea graph is canonical; Hugging Face is the primary public publishing surface and a
  deterministic rewritten mirror mapped to canonical commits by
  `research/hf-mirror-map.json` (**1,470 pairs**, with `.ots` anchor pending calendar
  attestations—no blockchain anchor is claimed yet); the canonical history is never rewritten,
  and agent involvement is recorded in construction records. **Limit:** the map is a snapshot
  and the OpenTimestamps proof was pending attestation at stamp time.
- **Reserve-spend status and dashboard derivation (XCII.657).** The generated dashboard and
  `dashboard.json` now validate and report the recorded reserve spend from the spend file
  (first preregistered run remains **0 proved / 4 refused**, active reserve 36 tasks), failing
  closed on malformed input.
- **Bounded literature sweep with 15 verified sources (XCII.658).** Three verified primary
  sources per axis (plus an extra in two axes; access date 2026-12-15) establish prior art for
  verified certificate checkers, machine-code arithmetic proofs/synthesis, equivalence/e-graph
  work, and preregistered/contamination-aware evaluation. **Limit:** no independent benchmark
  run and no frontier-superiority claim; standard mathematics (Farkas, nullspace witnesses,
  MUS/abduction) is not claimed as novel.

### Release preparation

- **Consistent 0.5.4 release candidate and refreshed census (XCII.659).** The emitted env set now
  declares `TEKMERION_CERT_TRACE` (read by `emit.rs`), fixing the config source-match test; the
  274-row emission census and evidence-dimensions reproducibility cells were refreshed after the
  XCII.652 source edits (only identity columns moved; `matches` stays yes 228 / no 46; no
  accepted answer changed); version/docs/dashboard were updated, and the release build was
  refrozen. No coverage cell moved and no crates.io publication is claimed in this entry.

## [0.5.3] - 2026-12-15

Release of two further official-evaluator-`OK` ledger rows, the shared word-to-integer
arithmetic bridge, exact certificate / obstruction / required-relationship tooling,
width-general development-corpus Montgomery checks, and proof-producing pass-close
primitive extraction. Coverage is **274/898 (30.51%) = 230 generated + 44 transplanted**
(ARM 128/463, x86 146/435; provenance **124 structural / 78 ported / 72 mixed**; solver
**205 solver-free / 69 solver-assisted**), with **624 unsupported** and **0
failures/superseded**. The separate documented official-evaluator `OK` counter is
**273/274**: only the sealed 256th row `x86.bignum_madd` rests on a sealed
`CheckedVerdict` rather than a new official-evaluator run. Every row added since
`v0.5.2` is development-exposed; no sealed independent-synthesis result and no formal
Rust-checker refinement are claimed. Receipts `XCII.599`–`XCII.650`.

### Benchmark coverage

- **x86 `bignum_cmadd` admitted (XCII.634–XCII.636).** The last `cmadd` obligation
  (`MIN p n = 1`) closed in the kernel, the proof was wired into the production emitter,
  and the emitted 249,701-byte answer (`316f7887…`) is sealed `CHECKED` (`hyp=0`,
  `frees=0`, `axiom_mask=[1,2,3]`) and returns `OK` from the unmodified official
  evaluator; dependency-closed replay is `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`. Ledger
  admission moves 272 → 273/898 (x86 144 → 145/435, unsupported 626 → 625). **Limit:**
  the emitter route is templated, not independent synthesis; development-exposed.
- **x86 `bignum_demont_p256` admitted (XCII.649).** The 1,970-byte answer (`1cf34f3b…`)
  is `OK` under the unmodified official evaluator and `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`
  in the genuine stamped session; ledger moves 273 → 274/898 (x86 145 → 146/435,
  unsupported 625 → 624), measured `mixed`, `generated`, solver-free,
  `currently_admissible=yes`, `currently_reproducible=yes`, `dependency_closed=yes`.
  **Limit:** development-exposed.
- **Counters separated and README numbers reconciled (XCII.605, XCII.616).** The ledger
  accepted counter and the documented official-evaluator `OK` counter are reported
  separately, and current README coverage claims are derived from the canonical ledger
  with historical populations labelled.

### Arithmetic bridge and certificate discovery

- **Shared word-to-integer bridge (XCII.602, XCII.606, XCII.612, XCII.645).**
  `research/dev-corpus/shared/x25_bridge.ml` converts decoded add-with-carry and
  subtract-with-borrow equations into natural-number conservation laws with typed
  failures, a dependency filter, goal-directed facts, per-obligation counters and an
  explicit grammar; it accepts exact numeral power atoms (`&N pow M`, `&(B EXP M)`).
  Live transfer is mod **18/18**, ARM demont **16/16**, private madd **100/100**, and the
  ARM `sfs15_n5` family moves from `considered=0 skipped=20` to **20/20**. **Limit:** a
  development-corpus helper; no benchmark coverage row by itself.
- **Exact certificate finder, obstruction witness and minimal relationships
  (XCII.600, XCII.604, XCII.615, XCII.630, XCII.647, XCII.648).** Rational solutions
  become denominator-cleared integer certificates `D*e = Σ μ_i f_i`; sparse elimination
  has preventative bit checks and typed budgets (eliminations, fill-in, coefficient
  bits, width 4–9 sweep); out-of-span targets yield an exact rational right-nullspace
  obstruction witness; a deterministic deletion pass returns an inclusion-minimal set of
  new `atom = 0` relationships that derives the target; the live accumulator path uses
  the finder when it certifies integrally and replays. **Limit:** QQ linear fragment
  only; outside it or over budget is a typed refusal.
- **Canonical relational IR and schedule normalisation (XCII.626, XCII.644).** A typed
  instruction-syntax-independent weighted-limb IR and proof-producing schedule
  normalisation with register/flag/memory/control-flow obligations and a conservative
  effect model. **Limit:** no emitted answer or coverage change; schedule-independent
  construction is not established.

### Development-corpus Montgomery and n25519

- **Montgomery multiplication widths 4–9 hand-guided kernel-checked (XCII.632, XCII.637, XCII.638).**
  All six private ARM `montmul` widths 4–9 return sealed `CheckedVerdict` (`hyp=0`,
  `frees=0`, `mask=[1,2,3]`) with all `3n−1` top-carry zeros derived via committed
  hand-guided OCaml helpers (`mont_help_widths.ml`/`mont_telescopes.ml`), not the Rust
  emitter; width 9 ran under a recorded 6 G single-proof cap. **Limit:** private
  development corpus, not benchmark coverage; the dev-row census labels these rows
  "never emitted", not "drifted".
- **ARM special-form reduction family 6/6, x86 reduction family refused (XCII.642,
  XCII.643).** `sfs15`/`sfs32` at n=5,6,7 all return sealed `CheckedVerdict` (6/6); the
  x86 `lg`/`adx` reduction-family representatives are `REFUSED` (`TacticException` /
  `NO_TAC`). **Limit:** development corpus only; x86 family remains open.
- **Variable-length modular reduction and carry telescopes (XCII.607–XCII.611).**
  Dev-corpus `c1`/`c3` rows at L=4,6,8 kernel-check; weighted carry-chain telescope and
  terminal-carry lemmas are parametric in `n`.
- **n25519 arithmetic composition (XCII.618, XCII.646).** `REDUCE_STEP_ARITH` and its
  25519 instance, the split-round lemma, five-round Horner composition
  (`FIVE_ROUND_ARITH`/`FIVE_ROUND_ARITH_25519`), shift splits, tail multiply, borrow
  add-back and top-bit restore kernel-check with mask `[1,2,3]` and no HOL hypotheses.
  **Limit:** no emitter answer and no instruction-level x86 closure; both `madd_n25519`
  siblings still refuse and no closure is claimed.
- **`PASS_CLOSE_TACTIC` assembled from extracted primitives (XCII.650).** Fourteen
  reusable primitives live in `pass_close_primitives.rs`; `PASS_CLOSE_TACTIC` drops from
  791 to **394 lines** with the emitted x86 `madd` answer byte-identical. **Limit:**
  routine-specific hand-authored text remains **1**; the remaining selectors / term
  destructuring / `TOTAL_EQ` glue rewrite (T11.104.16) is open.

### Evaluation integrity and evidence controls

- **Reserve, disclosure and the first preregistered run (XCII.599, XCII.603, XCII.639–XCII.641).**
  All 82 disclosed rows are recorded `development-exposed`; a 40-task protected,
  development-excluded reserve is tracked and its absence is fail-closed in `sealed-eval`
  and `spent` modes; after the preflight blockers were repaired, the first preregistered
  jailed reserve run completed with **0 proved / 4 refused / 0 crashed** (no kernel check
  run; `publicly-enumerated-reserve` relaxation recorded). **Limit:** only the first
  reserve run exists; it produced no proof and no sealed claim.
- **Sealed verdict wording, identity audit, variant manifests, dashboard and suite hygiene
  (XCII.613, XCII.614, XCII.617, XCII.620, XCII.628, XCII.629).** Successful sealed captures
  now print `sealed: CHECKED` while parsers accept historical `ADMITTED`; the audit names
  both the replay-ledger and sealed-bundle identities for x86 `madd`; transformed variants
  have bound target manifests; the research dashboard and generated CLAIMS metrics block
  are drift-checked; red suite targets were repaired or explicitly dated-ignored; and a
  supersession note corrects the historical “all 150 variants checked” accounting to
  **123 per-variant checked + 27 unverified transfers**.
- **Rust-checker refinement obligation with three counterexamples (XCII.627).** The Lean
  model has a checked soundness theorem (`Ale04.checkStr_sound`) and matches the Rust
  checker on committed fixtures, but the unconditional “Rust accepts ⇒ model accepts”
  implication is false today; three concrete divergences (forward reference, trailing
  space, `d 0`) are recorded and the refinement is stated under explicit assumptions
  A2/A4/A6. **Limit:** executable refinement remains open; no formal Rust-checker
  soundness is claimed.

## [0.5.2] - 2026-12-14

Release of the certified Montgomery recurrence, the private development corpora, and the exact
certificate finder. Coverage is **272/898 (30.29%) = 228 generated + 44 transplanted** (ARM
128/463, x86 144/435), up from 260/898 at `v0.5.1`; the emission census reproduces **226/272**
certificates exactly (the 46 non-reproducible rows are 44 transplanted rows, which are not emitted
by construction, and 2 generated `madd` rows with recorded supersession). Consolidated evidence
records are **239/272** complete. Every row added since `v0.5.1` is development-exposed; none is a
sealed or blind result.

### Certified construction

- **The general Montgomery recurrence is certified on a private corpus** (XCII.582). The
  multiplier-fold close telescopes `B*T_{i+1} = T_i + p*u_i` over the decoded rounds and forces the
  terminal carry to zero from the result-word bound. All six generated ARM routines, 4-9 limbs
  (256-576 bits), return `status=checked`, `hyp=0`, `frees=0`, axiom mask `1,2,3`. The same close
  closed `arm.bignum_demont_p256k1` and entered the benchmark ledger (XCII.583/584).
- **Private development corpora** (XCII.581, XCII.587, XCII.589, XCII.598): ARM Montgomery reduction
  (6), ARM special-form reduction (6), x86 Montgomery reduction in three instruction styles (18,
  natively self-checked on 90,144 vectors), Montgomery multiplication (6), and variable-length
  modular reduction (6). Development no longer consumes benchmark targets.
- **Exact algebraic certificate finder** (`src/tools/arith_derive/linear_certificate.rs`, XCII.586,
  XCII.600): exact-rational rank test and `A^T lambda = e` solver, sparse fraction-free elimination,
  typed budgets, and denominator-cleared certificates (`D*e = sum mu_i f_i`, concluded by
  `EQ_MULT_LCANCEL`). On the multiplier-fold corpus it recovers the pattern
  `(-1, -B, -B^2, -B^3, B, B^2, ..., B^7)`.
- **A shared word-to-integer bridge** (XCII.602): one grammar-driven transfer module that converts
  decoded add-with-carry and subtract-with-borrow equations into natural-number conservation laws.
  It transfers 18/18 variable-length `mod` equations, 16/16 ARM `demont` accumulator equations, and
  100/100 on a private `madd` routine, with typed failure reasons and a dependency filter.
- **`cmadd` residual reduced from 8 to 6** obligations, with both loop back edges and the terminal
  discharged and a false `RDX` invariant conjunct removed (XCII.562, XCII.590).

### Evidence and evaluation integrity

- **Blocking sealed preflight** (XCII.580): blindness under the preregistered rules, an immutable
  commit-SHA freeze identity, the jail self-test and digest pins, with a stamp the harness refuses to
  run without. The population-3 run (XCII.575) is recorded as 1 of 4 in-scope emissions, 0 kernel
  closures, and `arm.bignum_demont_p384` as development-exposed.
- **Disclosure recorded as spent** (XCII.599): all 82 disclosed held-out-marker rows are listed as
  development-exposed; a **40-row blind reserve** (seed `T11.101 reserve v1`) is frozen by digest and
  refused by the guard in develop, sealed-eval and spent modes.
- **Evidence completeness** rose to 239/272 by folding the bound-observation layer; the remaining 33
  rows are recorded capture refusals with no stored bytes.

### Added since `v0.5.1` (benchmark rows)

- `arm.bignum_demont_p256k1` (XCII.584).
- `x86.bignum_demont_sm2`, `x86.bignum_mod_sm2_4`, `arm.bignum_optneg_sm2`,
  `x86.bignum_optneg_p25519` (XCII.592), `x86.bignum_optneg_sm2` (XCII.593).
- `arm.bignum_mod_{m25519,n256k1,nsm2}_4` and `x86.bignum_mod_{m25519,n256k1,nsm2}_4` (XCII.594).

`cargo test --offline --lib` reports 993 passing tests; `--test tools_arith_derive` 176;
`--test evidence_lifecycle` 25; `--test axis_a_ledger` 7; Clippy is clean with `-D warnings`.

## [Unreleased]

- **T11.138 279 accepted-row regression kernel accounting, 13 unsupported emitted-row kernel checks, and `x86.bignum_tomont_p384` preregistration (2026-12-25; receipt [`t11_138_279_regression_kernel_and_13_unsupported.md`](research/receipts/t11_138_279_regression_kernel_and_13_unsupported.md)).** `AGENTS.md` §13.5 now says every accepted row still checks (currently 279). Baseline `3446a71c` sweep rerun from inside its own worktree (bridge sha256 `1f07c903…`, 219,704 B) corrects the earlier 292-identical claim: **288 emitted answers identical + 4 different** (the four `x86.bignum_tomont_{p256,p256_alt,p384_alt,p521}` rows inlining `BRIDGE_FWD_MONT_REF_TAC`), 606 refusals identical, 0 outcome changes. Of 279 accepted rows, **167** answers are byte-exact accepted bytes (current-emission `emitted_sha256` = `answer.fed` = observation `emitted.answer`; 0 mismatches) and **112** were freshly kernel-checked on frozen `0a443748` one at a time: all 112 `CheckedVerdict ... hyp=0 frees=0 mask=[1, 2, 3]` with matching answer digests, 0 lost. The 13 unsupported emitted rows were kernel-checked with `capture_emitted` (no expected/artifact bindings exist; x86 retried with the documented core constructor): `arm`/`x86.bignum_montsqr_p256_alt` kernel-closed residual 0 (no admission), nine established tactic failures (`x86.bignum_tomont_p384_alt` `FWD_SPLIT_LIMIT` 87 atoms; `tomont_p521` `FWD_WORD_OP_REFUSED`; `x86.bignum_cmul_p256` already-spent `BRIDGE_CMUL_TAC` failure), two compile `mmlemma`/`swlemma` obstructions, three `cmul_*_alt` `capped_at_3G` (not retried). `research/sealed/x86_bignum_tomont_p384/preregistration.json` is pinned to `0a443748` and awaits owner authorization (no spend/probe). Kernel-check caps were 2–10G because host memory was below the 16G preflight (16G refused at available 33G); the receipt discloses this and one accidental `python3 --version` probe. Coverage unchanged (279/898).
- **T11.138 full read-only 898-row regression corpus and capability profile
  (2026-12-25; receipt
  [`t11_138_regression_corpus_and_capability_profile.md`](research/receipts/t11_138_regression_corpus_and_capability_profile.md)).**
  Frozen `0a443748` production entry over all 898 `coverage.csv` rows (recorded
  accepted-row commands, plain entry for unsupported rows; not CLI suites):
  **292 emitted** (279 `official_accepted` + 13 unsupported), **606 refused**,
  **0 errored**; all 279 accepted rows preserved, 0 regressions. Baseline
  `3446a71c` gives byte-identical results (292 emitted / 606 refused; sha
  `same=292 diff=0`), dev corpus 55 rows 48/7 identical, cross-family fixtures
  11 rows 8 accept / 3 deliberately incorrect refused (0 false accepts), and
  instruction-corpus 60 equations / 11 cases hold; T11.138 expansion is
  HOL-bridge only (`tomont_p384` baseline refused vs frozen checked; p521
  refused at intermediate `beee73e9` vs frozen checked per prior receipts).
  Fresh kernel spot checks 5/5 `CheckedVerdict hyp=0 frees=0 mask=[1,2,3]`.
  Full 279-row fresh kernel replay blocked (~35.4 s/row, ~2.7 h; Python banned;
  xcii34 needs locked proof prefixes), so literal `898/898` checked is not met,
  the `x86.bignum_tomont_p384` preregistration was **not** written, and no
  spend or protected probe occurred. Coverage unchanged (279/898). **Correction (2026-12-25):** see the `t11_138_279_regression_kernel_and_13_unsupported.md` bullet above: the own-worktree baseline rerun gives 288 same + 4 bridge-inlined diffs (not 292 identical), the 279 accepted rows are fully accounted (167 byte-exact + 112 fresh kernel-checked), and the `x86.bignum_tomont_p384` preregistration is written and awaits owner authorization.

### Development-only arithmetic closure and width lemmas (2026-12-23)

- **T11.138 generalisation implications, frozen runs and mask-pairs-off
  (2026-12-24h).** Generic big-M implication rows (`FWD_BIG_M_IMPL_ONE` /
  `FWD_BIG_M_IMPL_ZERO`, probe/pin/propagate) and per-goal relevance logs are
  wired; selftest `checks=438 failures=0`; Rust implication 4/4, propagation
  fallback 4/4, paired 5/5, conflict 5/5, branch-explain 6/6. Frozen worktree
  `beee73e9` (`bridge_fwd_mont.ml` sha256 `0970dae1…`) checks x86
  `bignum_tomont_real_x86_p384` (answer `9038ed98…`, 127.8 s, peak 453 MB) but
  refuses ARM `bignum_tomont_real_p521` with
  `Failure("fwd_propagate: iteration limit")` (141.8 s, peak 535 MB, 1/0/0/0);
  the named missing inference is the exact rational Farkas fallback for
  non-convergent interval propagation, present in the main tree
  (`fwd_propagate_checked`). Main four-run: `dev_real_p384` checked 3/3 (146.8 s),
  x86 p384 checked, p521 checked 2/2 (140.5 s), and `tomont_p384` with
  `TEKMERION_FWD_DISABLE_MASK_PAIRS=1` checked (191 outer / 128 completions,
  2392.3 s, cgroup peak 833,088 KB; conclusion `41ad628a…`); mask pairs off
  therefore still closes. `tomont_p384` aims `<2259 s` and far fewer than 128
  branches were not met; 160 congruence relevance exceptions and the unlogged
  range classification are recorded gaps. Frozen regression was not run and
  `x86.bignum_tomont_p384` was not spent (no preregistration/authorization;
  no protected target probed). Development-only; coverage unchanged (279/898).
  Receipt
  [`t11_138_generalisation_implications.md`](research/receipts/t11_138_generalisation_implications.md).
  The full 898-row frozen read-only regression and capability profile is
  recorded separately in
  [`t11_138_regression_corpus_and_capability_profile.md`](research/receipts/t11_138_regression_corpus_and_capability_profile.md)
  (292 emitted / 606 refused / 0 errored; 5/5 fresh kernel spot checks; full
  fresh kernel replay blocked; literal 898/898 checked not met; no prereg or
  spend).
- **T11.138 split conditions as atoms: generic conditional-select
  linearisation (2026-12-24g).** `tools/bridge_fwd_mont.ml` no longer calls
  `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` up front: constant-branch conditionals
  `&(val(if c then x else y))` are rewritten by proved lemmas to
  `&(val y) + &(bitval c)*(&(val x)-&(val y))` (bitval 0/1 atom kept; `~t`
  via `FWD_BITVAL_NOT`; nested `word_not` resolved recursively), with closed
  rewrite theorems embedded in assumptions and `w_eq_int_th` and no
  branch-local fact asserted. A residual condition bitval triggers a lazy
  word-level condition split where conditionals are still visible; refinement
  occurs only on solver failure and `fwd_split_limit=4` stays fail-closed.
  Generic only; no target/modulus/literal/atom-name special cases. Selftest
  `checks=434 failures=0`; Rust 8b 9/9, 8e 9/9, 8f memory_ledger 22/22, 8d 16
  passed/1 pre-existing failure, `t11_138` 5/5+5/5. `dev_real_p384` is
  kernel-checked with 3 outer branches/completions (was 4;
  `conclusion_sha256=0a8ded2b…`). Development `tomont_p384` remains unproved
  in the bounded 1800 s run: timeout at 104 outer branches / 66 completions,
  no verdict; the expected branch collapse (~12 or fewer) was not achieved
  (blocker: round-wise/non-constant-select decomposition; signed binary-product
  lemma proved but not wired). Development-only; coverage unchanged
  (279/898). Receipt
  [`t11_138_split_conditions_as_atoms.md`](research/receipts/t11_138_split_conditions_as_atoms.md).
- **T11.138 branch-cost reduction, generic caching and live development
  `tomont_p384` kernel verdict (2026-12-24f).** `tools/bridge_fwd_mont.ml`
  adds bounded content-addressed caches keyed by exact goal/premise/row
  content (hyp-free implications/combinations re-applied by `MP` to current
  premises; deterministic bounded `FWD_CERT_NOMATCH` fail cache; int-ring and
  solve-linear caches), indexed exact interval fixed point
  (`fwd_cert_int_round_limit=100`), LP entering-variable/Bland fallback,
  hash-indexed CG form search, and per-branch `fwd_infer_max_facts=64` feeding
  the generic pair/cross-pair/forced-binary/non-binary-affine rules before
  splits; `w_lt` absorbs propagate iteration-limit as fail-closed and tries
  `fwd_try_linear_contradiction` (4 hits). No target/modulus/atom special
  cases; `fwd_split_limit=4` fail-closed unchanged. Selftest `checks=434
  failures=0`; six Rust targets 28/28 (8d filter 16 passed/1 pre-existing
  unrelated failure). Live development `tomont_p384`: 128 outer / 128
  completions / 0 splits / 0 binary atoms, 2258.6 s, cgroup peak
  1,377,062,912 B, kernel `===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_CORRECT`
  (`conclusion_sha256=41ad628a…`); `dev_real_p384` kernel-checked (4/4/0/0,
  196.1 s; `conclusion_sha256=0a8ded2b…`). Development-only, not a sealed/
  coverage claim (coverage unchanged 279/898). Receipt
  [`t11_138_tomont_branch_cost.md`](research/receipts/t11_138_tomont_branch_cost.md).
- **T11.138 generic bounded timeout-state dump and extended `tomont_p384`
  run (2026-12-24e).** `tools/bridge_fwd_mont.ml` now writes the latest branch
  state through the existing bounded, safe-path-guarded dump writer on
  `SIGTERM`/`SIGINT`/`SIGALRM` and at configurable interval/phase points
  (`TEKMERION_FWD_TIMEOUT_DUMP`, `TEKMERION_FWD_DUMP_INTERVAL`,
  `TEKMERION_FWD_DUMP_PHASES`), with no target/modulus/atom special cases and
  `fwd_split_limit=4` unchanged; selftest `checks=428 failures=0`. The extended
  5900 s live development `tomont_p384` run reached 39 outer branches / 38
  completions / 4 split nodes / max 12 binary atoms and wrote a 55,673-byte
  signal-time dump (`n_atoms=295 n_rows=333 n_bounds=590 bad=10
  tag=timeout_signal_-11`, sha256 `8a9fef96…`; 6,069.5 s wrapper, 1,192,112 KB
  cgroup peak, no verdict). The new fixture closes offline under
  `branch_elim --mode conflict` with 40 facts, rows 333 -> 373, 9 independently
  verified multipliers and remainder 0 (paired leaves 1 remainder entry); no
  new inference was required. `dev_real_p384` remains kernel-checked
  (4/4/0/0, 199.5 s). Receipt
  [`t11_138_tomont_timeout_state.md`](research/receipts/t11_138_tomont_timeout_state.md).
- **T11.138 widest-first modular reduction, reduced residual and parity
  classes (2026-12-24d).** `fwd_modular_reduce` in
  `tools/bridge_fwd_mont.ml` now stable-sorts atoms by bound width (widest
  first, unbounded widest) before pivot selection so pivots fall on wide
  atoms, and when the remainder is nonzero returns the exact verified
  reduced residual (`residual - replayed combination`) with status
  `reduced`; `solve_residual` uses the residual for both `closed` and
  `reduced`. The Rust `branch_elim --mode paired` mirror implements the
  same reduction (ties by atom id) and a parity-aware union-find over
  certified 0/1 equivalence/complement rows with canonical representative
  substitution, exact witness recomputation and fail-closed refusal; the
  OCaml bridge wires `fwd_parity_reduce` with kernel replay of each path
  relation. Offline: new root 12 atoms -> 6 facts closed, old root 2 atoms
  -> 2 facts closed, branch-3 dump reduces to 3 atoms (`carry_s67`,
  `carry_s78`, low-half `sum_s37`) -> facts `s78+s67=1` and low-half `=0`
  closed; parity classes 6 / 17 atoms, independent binary decisions 89 ->
  78 (residual decisions unchanged at 3 because quotient modular reduction
  already collapses them); Rust 5/5 + 4/4 + 6/6 + 6/6; OCaml selftest
  `checks=420 failures=0`. Live unchanged inputs/caps: `dev_real_p384`
  kernel-checked (4/4/0/0, 201.8 s); development `tomont_p384` reaches 19
  outer branches / 18 completions / 2 split nodes / max 12 binary atoms and
  hits the 2800 s inner timeout (`kernel rc=124`, 2,897.3 s, 1,100,980 KB
  sampled peak, 1,051,572 KB max VmHWM), no verdict. Receipt
  [`t11_138_widest_first_reduction.md`](research/receipts/t11_138_widest_first_reduction.md).
- **T11.138 conflict generalisation, cross-residue inference and non-binary
  affine elimination (2026-12-24c).** Generic rules in
  `tools/bridge_fwd_mont.ml` (`fwd_cert_explain`,
  `fwd_cross_pair_infer_rows`, `fwd_forced_binary_infer_rows`,
  `fwd_nonbinary_affine_eliminate`, wired in `solve_residual`) and the Rust
  `branch_elim --mode conflict` mirror: premise-provenance exact interval
  propagation with single-deletion minimal sufficient-cause explanations;
  cross-residue pair shared-sum facts; failed-literal forced-binary probing
  over every certified 0/1 atom; identity-verified non-binary unit-affine
  elimination accepted only when it reduces mod-p bad atoms without
  increasing non-binary leftovers. No atom-name, modulus-literal, target or
  routine special cases; `fwd_split_limit=4` stays fail-closed. Offline on
  the 6-binary-atom T11.138 refusal dump: `carry_s67+carry_s78=1` plus 11
  forced facts including `245=0`, mod-p bad atoms 8 -> 6, exact modular
  closure with 18 independently verified multipliers and remainder 0, every
  explanation verified; Rust 4/4 new tests + 4/4 earlier paired tests and
  6/6 + 6/6 existing branch suites; OCaml selftest `checks=418
  failures=0`. Live unchanged inputs/caps: `dev_real_p384` kernel-checked
  (4/4/0/0, 201.0 s); development `tomont_p384` reaches 17 outer branches /
  16 completions / 2 split nodes / max 17 binary atoms and hits the 2800 s
  inner timeout (`kernel rc=124`, 2,887.3 s, 1,110,288 KB sampled peak,
  1,060,484 KB max VmHWM), no verdict. Receipt
  [`t11_138_conflict_generalisation.md`](research/receipts/t11_138_conflict_generalisation.md).
- **T11.138 paired binary-atom inference (2026-12-24b).** Generic rule in
  `tools/bridge_fwd_mont.ml` (`fwd_pair_infer_rows`/`solve_residual`): order
  leftover 0/1 residual atoms by bound width (unbounded widest), group by
  coefficient modulo the candidate modulus, test every 0/1 assignment of each
  group of at most four atoms by exact integer bounds propagation, prove one
  kernel interval contradiction per excluded assignment, and derive the
  shared-sum equality row by binary case analysis while preserving the
  hypotheses of every row/bound used; add the rows and re-solve before any
  split (split remains fail-closed at `fwd_split_limit=4`). No atom-name,
  modulus-literal, target or routine special cases. Offline: new root dump
  (12 residual binary atoms in 6 coefficient-mod-p pairs) derives 6 pair facts
  `a+b=1` and closes mod p with 6 independently verified exact multipliers;
  older root dump derives both residual atoms `=0` and closes with 2 verified
  multipliers; 4/4 Rust `--mode paired` tests; OCaml selftest 406 checks /
  0 failures. Live under unchanged inputs/caps: `dev_real_p384` remains
  kernel-checked (4 outer / 4 completions / 0 split / 0 binary atoms, 202.8 s,
  401,204 KB sampled peak); development `tomont_p384` advances from the root
  refusal (1/0/0/12, 141 s) to 3 outer branches / 2 completions / 0 split
  nodes / max 19 binary atoms and refuses later on 6 residual binary atoms
  (limit 4) in 542.2 s, 985,300 KB sampled peak, 935,148 KB max VmHWM, with no
  kernel verdict (a refusal, not infeasibility). Receipt
  [`t11_138_paired_carry_inference.md`](research/receipts/t11_138_paired_carry_inference.md).
- **T11.138 mission governance and controlled baseline-vs-new comparison
  (2026-12-24).** `AGENTS.md` §13 states the mission, development discipline,
  authority boundaries, progress rules, three evaluation populations and
  architecture gate; §12 abandons rigid chronological execution while keeping
  `TODO.md` acceptance conditions binding and selecting by mathematical
  leverage/genuine dependencies. Controlled worktrees at `3446a71c` and
  `aaeec970` under identical specs/caps/budgets: `dev_real_p384` kernel-checked
  at both (4/4/0/0 counters; 176.1 s, 286,796 KB max VmHWM baseline vs 203.8 s,
  306,096 KB new); matched 3000 s development `tomont_p384` fails closed at both
  — baseline `FWD_SPLIT_LIMIT` depth limit on `carry_s48` after 35 outer
  branches / 34 completions / 46 split nodes / max 34 bad atoms in 2,992.2 s,
  4,520,436 KB sampled group peak (4,651,458,560 B cgroup peak), new 12
  residual binary atoms (limit 4) at 1/0/0/12 in 141.0 s, 842,960 KB sampled
  group peak (780,248 KB max VmHWM). The 11 committed `t11_118_20` plan-only
  fixtures are byte-identical (8 accepted / 3 refused / 0 false accepts); the
  new production preflight traces 1,478 facts / 284 derived / 78 select chains
  / 239 cancelled carries (baseline none). Offline `carry_s48` follow-ups:
  `rem_32(sum_s37)=0` with `carry_s48=1` is linearly infeasible (9 equality
  rows, 17 bounds, `0 <= -1/2^64`); top-limb-not-max case dumps with
  `carry_s48=1`/`0` both force `rem_32(sum_s37)=1` and leave
  `rem_32((word_sub (word 0) sum_s21))`. Smallest recorded missing inference:
  live conditional-select/carry case split with per-case exact certificate.
  **Limit:** no new closure/coverage/kernel verdict; `t11_118_20` prereg test
  fails 2 at `aaeec970` (`emit.rs` `459646aa…` vs `957f331f…`, not refreshed);
  named `p_384` forward-Montgomery preflight is still skipped
  (`forward_mont=-`). Receipt
  [`t11_138_governance_and_baseline_vs_new_experiment.md`](research/receipts/t11_138_governance_and_baseline_vs_new_experiment.md).
- **T11.127.1/.7/.9 proper production completion (2026-12-23).** Reopened
  and completed the weakly archived items with production wiring, behaviour
  tests, selftest and dev evidence (receipt
  [`t11_127_1_7_9_proper_completion.md`](research/receipts/t11_127_1_7_9_proper_completion.md)).
  OCaml bridge `tools/bridge_fwd_mont.ml`: generic modular closure
  (`fwd_modular_reduce`, exact multipliers and kernel replay), carry-chain
  telescoping/select resolution in `fwd_linearise_decoded`, proved limb-select
  and exact binary-product lemmas, `FWD_WC_TEL_2/3` absent,
  `fwd_split_limit=4`; selftest `checks=389 failures=0`. Rust: certified
  constraint propagation runs in `accumulator_driver` and
  `emit::production_construction_preflight` (decoded carry-graph facts,
  forward-Montgomery quotient/remainder, `ConstructionContext` recording,
  fail-closed obstructions); `conditional_select::production_preflight`
  verifies the select lemma, binary product and chain telescopes during
  production emit. Decision 0036 ledger promotes both modules to
  `wired_production_path` (3 wired production/1 shared/26 prototype/15
  diagnostic; audit tests 3 passed). Relevant Rust tests: part2 select 6,
  part2 propagation 6, branch53 elimination 3, construction boundary 5,
  modular closure 5, decision audit 3, decoded-madd convergence 1, emit
  byte-identical ARM/x86 2. Dev: `dev_real_p384` kernel-checked (`hyp=0
  frees=0 axiom_mask=1,2,3`; 4 outer branches, 4 completions, 0 split
  nodes, 0 binary atoms/branch; 200.6 s, peak RSS 306,148 KB); development
  `tomont_p384` fails closed at `FWD_SPLIT_LIMIT` (12 residual binary atoms,
  limit 4) in 132.9 s, peak RSS 756,372 KB, no kernel verdict. **Limit:** no
  coverage change; the development target has no kernel verdict; the `carry_s48`
  follow-ups are queued as T11.137.8.
- **T11.125/T11.127/T11.128 completion audit and root case-condition correction
  (2026-12-23).** Archived with per-item evidence: T11.125.1/.2/.3,
  T11.127.1/.2/.3/.5/.7/.8/.9/.10/.11 and T11.128.2/.3/.4/.6/.7. Remaining
  items keep exact blockers and are not falsely closed: T11.125.4/.5/.6
  (kernel verdict/measured memory, HOL compact checker, production integration),
  T11.127.4/.6/.12/.13/.14/.15/.16 (real-row theory corpus, synthetic-only
  transfer, measurement populations, no unified autonomous loop, successor
  capability blockers) and T11.128.1/.5/.8 (mechanised soundness/refinement
  proofs). Offline branch-33 `--mode joint` closes mod p with 20 verified
  multipliers over 299 rows (basis 231), 0 bad binaries and one non-binary
  residual `quo_32(sum_s157)`; the saved refusal dump closes with 22 verified
  multipliers (322 rows, basis 244). The root dump is inside one case: with
  `--no-joint-pin-forcing` it does **not** close (288 rows, basis 227, 14 exact
  remainders; unsplit bad atoms `carry_s48`, `rem_32(sum_s37)`, `quo_32(sum_s37)`),
  so the review asks are captured as T11.137.6 (root thesis/case-condition dumps)
  and T11.137.7 (byte-order 16-row admission path, census refresh, `arm/proofs/base.ml`
  decision, five failing tests). Doctrine declarations and baseline/checklist
  updated (95 TODO items, 19 checklist entries); no strict-coverage change
  (246 strict, clean-provenance 1). Receipt
  [`t11_125_127_128_completion_audit.md`](research/receipts/t11_125_127_128_completion_audit.md).

- **Exact modular-closure solve on the saved `tomont_p384` branch (T11.137.2).**
  The saved development refusal dump (41,940 B, sha256 `9182a9da…`) closes offline
  under `--mode joint` over 322 working+derived rows (basis 244) with 22 integer
  multipliers independently checked; raw `--mode modular` fails closed with 9 exact
  The root-state experiment (root dump written before the first split,
  39,981 B, header `n_atoms=297 n_rows=262 bad=2 split=2 forced=42 tag=root_state`)
  initially left 14 exact remainders (262 rows, basis 203) and 1
  (`&synthetic rem_32(sum_s37)`) under `--mode joint` (288 rows, basis 228);
  that failure is **superseded** by generic tightening of synthetic
  quotient/remainder bounds from the source atom's actual bounds
  (`rem_32(sum_s37)` `0..1`, `quo_32(sum_s37)` `0..0`). The root joint now
  closes with 3 verified multipliers over 290 rows (basis 229), forcing
  `carry_s48=0` and `&synthetic rem_32(sum_s37)=0` (equivalent to `carry_s36=0`
  via rows 145/269). `sum_s37` was enumerated (194, 239, 245, 293 plus synthetic
  `rem_32`/`quo_32`); the equality 245=`rem_32` already exists, so there is no
  duplicate-name gap. Native decoded-code simulation of the ARM dev
  `tomont_p384` routine over 3007 inputs recorded `carry_s36=0` in every sample
  (`carry_s48` is not globally 0: 2505 ones, 0 on the 500 `a < p` branch
  samples). Adding `carry_s36=1` to the root dump is linearly infeasible with an
  independently verified exact rational certificate
  (`0 <= -1`, 10 equality rows, 19 bound inequalities; no certificate without
  the assumption). The forced rows still have no kernel proof (generic
  selftest then 343 checks; live modular-closure/chain/select wiring and the
  389-check selftest are recorded in the proper-completion receipt above).
  Receipts
  [`t11_137_2_modular_closure_solve.md`](research/receipts/t11_137_2_modular_closure_solve.md),
  [`t11_137_2_root_and_rows.md`](research/receipts/t11_137_2_root_and_rows.md),
  [`t11_137_2_sum_s37_and_output_write_check.md`](research/receipts/t11_137_2_sum_s37_and_output_write_check.md)
  and [`t11_137_2_carry_s36_contradiction.md`](research/receipts/t11_137_2_carry_s36_contradiction.md).
  **Limit:** offline diagnostic only; no coverage change and no kernel verdict.
- **Within-linear-carry-arithmetic transfer scope and plan-only write gate
  (T11.118.20/T11.137.2).** The 36-task experiment is three related linear-carry
  families (add carry, sub borrow, weighted scalar), **within linear carry
  arithmetic**, not cross-family; protocol/receipt/README wording corrected. A
  generic plan-only preflight in `src/tools/emit.rs` now checks every declared
  output word is written after its last store (no routine/target special cases)
  and **fails closed** when addressing cannot be resolved (unknown/indexed
  addressing or pointer offset refused), refusing both ARM store-removal
  fixtures (`false_accepts 2→0`) while keeping legitimate baseline ARM/x86
  fixtures accepted; preregistration re-frozen (reason: fail-closed gate in
  `emit.rs`, live sha `957f…`) and measurement re-run. Receipt
  [`t11_118_20_cross_family_transfer.md`](research/receipts/t11_118_20_cross_family_transfer.md).
- **Width-parametric HOL lemmas (T11.118.13).** Ten lemmas are checked in HOL Light
  (`hyps=0`, mask `[1,2,3]`) in `research/dev-corpus/shared/mont_width_lemmas.ml`;
  the proofs are new but the statements are hand-supplied under decision 0038, not
  engine-discovered. The 0/10 discovery result came from learning on small
  base-10/constructed examples; feeding the engine the real 22-multiplier
  certificate and other real certificates is recorded as follow-up, not a
  discovery claim. Bridge connection and `dev_real_p384` before/after kernel
  measurement remain blocked by active T11.135.1/T11.137.2 work. Receipt
  [`t11_118_13_hol_width_lemmas.md`](research/receipts/t11_118_13_hol_width_lemmas.md).

Documentation and admission hardening after `v0.5.1`. The coverage count is now
**260/898 (216 generated + 44 transplanted)** — the three ARM Montgomery reduction closes
(XCII.564/XCII.565/XCII.566 and XCII.569) and the x86 `demont_p256_alt` close (XCII.571); the
entries below record the source, evidence and kernel work that landed after the tag, with each
limit stated. The x86 row is `official_accepted` and dependency-closed (`OK` + replay `PASS`)
but not yet strictly admissible: `artifact-bindings.csv` and `expected-statements.csv` carry
no row for it and were outside XCII.571's write scope, so the canonical fold reports
`currently_admissible=unknown` for it; the exact missing procedure is recorded in
`research/receipts/xcii571-x86-coverage.md`.

### Evidence binding and claim authority

- **Evidence bundle roles are bound to their anchors (XCII.454).**
  `research/evidence/x86.bignum_madd/object.o` is tracked (the global `*.o` rule no longer excludes
  evidence bundles), and `tools/evidence_dimensions.py --check-bundle` now requires
  `answer.answer`, `object.o`, `statement.query.txt`, `verdict.txt` and the decompressed
  `sealed.transcript.xz` to be the files whose digests equal the manifest's anchor digests. The
  committed bundle passes (`files 6`); five tampering controls are refused by name;
  `cargo test --offline --test evidence_lifecycle` is 25/25; a fresh-checkout CI step runs the
  check. Receipt `xcii454-evidence-binding.md`.
- **Commit claims must bind evidence (XCII.458).** `prove (` and a bare admission banner are no
  longer authority. A closure claim needs a `CheckedVerdict` or kernel-theorem record; an admission
  claim must validate a `bound-observation/v1` record, with the evidence file and digest bound.
  Self-test 33 cases; `cargo test --offline --test commit_subject` 16/16. Receipt
  `xcii458-claim-authority.md`.
- **Claim authority is enforced in CI (XCII.459).** A new mandatory `claim-authority` job audits
  every commit since the latest `v*` tag with no grandfather list. The `v0.5.1..HEAD` range passed
  (11 commits at the receipt's HEAD); a negative-control `close` subject is refused with
  `subject-claim-without-verdict`, and a shallow clone is refused. Receipt `xcii459-claim-ci.md`.

### Assembly and residual work (typed; no new kernel verdict)

- **The n25519 residual is smaller and named (XCII.455).** `MOD_STEP`, `MOD_ADD_SELF`,
  `RING_HIGH` and `RING_LOW` are kernel-checked with mask `[1,2,3]`, and a word-level replay checks
  the reduction over 200005 cases. `REDUCE_STEP_ARITH`, its five-round application and the
  instruction-level x86 simulation remain open; both `madd_n25519` siblings still refuse and no
  closure is claimed. Receipt `xcii455-modular-close.md`.
- **A general stored-limb channel composes the `cmadd` tail (XCII.456).** `adc [base+index*stride], r`
  lifts to the exact typed recurrence `z' + B*c_out = z + r + c_in`. No `cmadd` answer is emitted,
  so there is no HOL run and no kernel claim. Receipt `xcii456-cmadd-tail-channel.md`.
- **Disjoint phases are assembled from the decoded CFG (XCII.457).** The `cmadd` phases are ordered
  `0 -> 1` from control flow (not from the phase list), and the handoff (accumulator, carry, stored
  limb) is checked and bound at 64 bits. No `cmadd` answer and no kernel verdict; the residual is
  the kernel instantiation of each phase recurrence and the terminal bridge. Receipt
  `xcii457-cmadd-sequential.md`.

### Same-shape sibling transfer (generality test)

- **The unmodified x86 `madd` close transfers (XCII.460).** A same-shape variant that renames five
  of eight internal role registers emits a 169177-byte answer, and the sealed kernel returns
  `CheckedVerdict` with `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`, conclusion `00dd0e49…` and object
  `0d0f2e9d…`. Strict admission is refused only by `ObjectMismatch` against the pinned original
  object `2cd7c6ce…`. The all-eight-role variant A is now **kernel-checked** as well: it emits the
  deterministic 169177-byte answer `7bc1cf8f…`, the sealed kernel returns
  `===CLOSED===`/`status=checked` with `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`, conclusion
  `00dd0e49…` and object `5270f8bd…`, and strict admission is refused only by `ObjectMismatch`
  against the pinned original object `2cd7c6ce…`; `pass_close.rs` was not modified. This is a
  generality test, not independent synthesis (`independently_constructed: no`). Receipts
  `xcii460-sibling-transfer.md`, `xcii474-kernel-variant-checks.md`.

### Strict admission from the historical capture (record level)

- **A `bound-observation/v1` record admits from the existing sealed capture (XCII.473).** The record
  is reconstructed without a new HOL run; `--admit-observation` exits 0 and prints `admitted 1`,
  re-hashing the artifact, statement, certificate, semantics, target manifest and transcript.
  **Limit:** the global fold/table still refuses — the accepted-identity audit names answer
  `1e78c583…` while the sealed capture checked `ac6c4c0e…`, so the record's certificate is
  `certificate-no-recorded-emission-row`, and production table generation is blocked by an unrelated
  stale `xcii329` engine binding. `evidence_key`/table admission remains outstanding. The historical
  adjudicator (`54a47815…`, 136,705,944 B) is preserved as a tracked 14,837,688-byte `.xz` and
  restored by `tools/restore_historical_adjudicator.sh`; the uncompressed binary is not tracked.
  Receipt `xcii473-strict-admission-from-capture.md`.

### OpenTimestamps anchors for the crate digests

- **Both published crate digests are OpenTimestamps-anchored (XCII.465).**
  `tekmerion-0.5.0.sha256.ots` (840 B) and `tekmerion-0.5.1.sha256.ots` (875 B) are committed and
  their manifests record `status: complete`; the crate digests are unchanged. **Limit:** the proofs
  carried pending calendar attestations at stamp time (`ots verify` must be re-run after Bitcoin
  confirmation), and no signature is claimed. Tag signing remains blocked — no secret key exists
  (`git tag -v v0.5.1` reports `no signature found`). Receipt `xcii465-ots-anchors.md`.

### Register-variant kernel checks and mutation sweep

- **All 50 register-renaming variants are kernel-checked (XCII.474).** The seeded 50-variant register
  rename of x86 `madd` emits **23/50** under the frozen query (27 refused `exit-offset-mismatch`) and
  **50/50** under a mechanically generated query that changes only the `(word pc,span)` and `pc+exit`
  numerals. All **50/50** generated-query variants return `===CLOSED===` and
  `===VERDICT=== status=checked` with `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, no residual and no
  tactic exception. Strict admission admits **0**: 27 refused `ConclusionMismatch` (the generated
  query names exit `pc+0x83`/`pc+0x85`, so the conclusion digest differs) and 23 `ObjectMismatch`
  (frozen query, pinned original object). A calibrated 3 G cap (≈5× the measured 473–571 MB group
  peak; 3 × 3 G = 9 GiB availability gate) ran all 50 sequentially with no cap fired and no OOM.
  **Limit:** a generality/robustness test, not independent synthesis; no coverage change. Receipt
  `xcii474-kernel-variant-checks.md`.
- **The mutation operators separate layout from arithmetic (XCII.464, XCII.482, XCII.510,
  generated-query arm).** Register permutation **50/50** emitted; independent-instruction schedule
  reordering is now **50/50** emitted after the CFG-nesting loop fix and the copy-propagation pass,
  and **50/50** are kernel-checked (27 baseline + 23 recovered by copy propagation, the loop-test
  refactor, the zero-trip carrier and the branch normalisation); no schedule variant remains
  unclosed; instruction substitution (`xor r,r`↔`mov r,0`, `lea`→adds) is **50/50** emitted after the
  `lea` normalisation, the two-operand address build, the xor-only entry fix and the pointer-fact
  derivation, and **50/50 are kernel-checked**. **All 150 variants are kernel-checked.**
  **[SUPERSEDED — see the supersession note below: 123 individually checked variants and 27
  unverified transfers.]** Five
  semantic controls per operator pass. **Scheduling, not register renaming, is the step that separates a template from a
  method.** The manifest pins `pass_close.rs` (`27ffd799…`) and the sweep-era emitter
  (`1f7170b5…`). Receipts `xcii464-register-mutations.md`, `xcii482-loop-identity-transfer.md`,
  `xcii483-schedule-independent-close.md`, `xcii510-copy-propagation.md`.

  > **Supersession note (T11.105.2, 2026-12-15; documentation correction, no new research
  > result).** The sentence “**All 150 variants are kernel-checked.**” above and the
  > schedule-reordering “50/50 are kernel-checked” statement are **superseded**. The corrected
  > accounting for the XCII.464 development population is **123 variants with a per-variant
  > kernel verdict** and **27 schedule-reordering variants that are unverified transfers** of
  > the standard answer `ac6c4c0e…` (recorded as `emitted-unchecked (transferred)`): register
  > permutation 50 checked, schedule reordering 23 checked + 27 transferred, instruction
  > substitution 50 checked. Measurement rule (XCII.542 verdict-transfer reconciliation): a
  > variant counts as checked only when a transcript binds `status=checked`, `hyp=0`,
  > `frees=0`, `axiom_mask=1,2,3` to that variant's own `object_sha256`; the 27 schedule rows
  > had no per-variant verdict transcript and carried the standard-answer digest. Revision:
  > XCII.464 development manifest of 150 variants, reconciled in XCII.542. The separate
  > XCII.533 held-out seed is a two-phase blend of **125/150** checked at revision `12db16a`
  > and must not be merged with the 123/150 development count. Receipts
  > `research/receipts/xcii542-verdict-transfer.md` and
  > `research/receipts/xcii533-heldout-seed.md`; current wording in `README.md`.

### Development tooling

- **Typed claims, failure store, reference API and scheduler (XCII.469–XCII.472).** Four
  development-only tools read committed evidence and add no proof, admission or authority: a typed
  claim assessor (`tools/claim_assessment.py`; the established x86 fixture `ESTABLISHED`, the
  variant-A generalisation fixture `UNRESOLVED` with `no-checked-verdict`), a content-addressed
  append-only failure store (`dev/failure_store/`, empirical negatives only), a scoped read-only
  reference CLI (`tools/tekmerion_api.py`, nine operations, `suggestions_are_evidence: false`), and a
  deterministic advisory scheduler (`dev/research_scheduler/`, uncalibrated priors, zero certified
  impossibilities). **Limit:** no kernel run, no coverage change, and no promotion of a suggestion to
  evidence. Assessments `xcii469`–`xcii472`.

### Tests reported by these receipts

The counts below are from separate receipt runs, not one combined suite: `cargo test --offline
--lib` **869/869**; `tools_arith_derive` **166/166** (XCII.460 §14.2); `evidence_lifecycle`
**25/25** (XCII.454); `commit_subject` **16/16** (XCII.458); the claim-range unit tests **5/5**
(XCII.459).

## [0.5.1] — 2026-12-10

- **README correction only.** The published 0.5.0 tarball still carried the stale `Pass@1` label; this patch corrects it to "accepted in development mode" and states the headline split explicitly as **212 generated + 44 transplanted**.
- **No code or proof change.** `src/**`, the kernel, the proofs and every published result are unchanged from 0.5.0; only the README and the version bump differ. Historical results stay bound to the archived freeze descriptor.

## [0.5.0] — 2026-12-10

### Release summary — the emitter-only x86 `madd` check, and its limits

- **Emitter-reproduced x86 `bignum_madd`.** `emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer` emits the whole answer itself, with no spliced text. Answer `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, 169177 B. The sealed capture records a `CheckedVerdict` with `hyp=0`, `frees=0`, axiom mask `[1,2,3]`, term/conclusion digest `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f`, object `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80`, kernel `rc=0`, adjudicator `rc=0`; independently re-run in XCII.440. Receipts `xcii438-emitter-closing.md`, `xcii440-independent-rerun.md`.
- **Checked, not admitted.** The observation path was refused (`no-audited-answer-identity`); strict admission has not run. The 256th row is `checked`.
- **Portable evidence.** `research/evidence/x86.bignum_madd/` commits the answer, verdict, object, statement, `xz` transcript and `MANIFEST.json`, so a clean checkout can re-hash the bytes.
- **Honest template count.** `tools/hand_choices.py` reports **1 routine-specific hand-authored text** (`PASS_CLOSE_TACTIC`, 712 lines, keyed on `VarArith::Madd`) plus **0 still-hand-supplied historical items**; the 18 historical items are 13 derived and 5 no longer needed. `independently_constructed` is `false`; the row is templated, not discovered.
- **Coverage ledger.** **256 accepted / 898** (ARM 120 / 463; x86 136 / 435), **0 failures**, **642 unsupported**; provenance **117 structural / 72 ported / 67 mixed**; construction **212 generated / 44 transplanted**; solver **187 solver-free / 69 solver-assisted**.
- **Tests at this release.** `cargo test --offline --lib`: **867 passed, 0 failed**. `tools_derive`: **33 passed**. `commit_subject`: **14 passed**. `evidence_lifecycle`: **21 passed, 1 failed** — the failure is a fixture, not a proof regression: the recorded `Cargo.lock` digest under `research/axis-a/observations/**` still names the 0.4.1 lock, and the 0.5.0 bump changes that file's hash. That path is protected from this documentation pass, so the fixture update is a follow-up (recorded in `research/receipts/xcii443-docs-audit.md`). The last full run before the bump recorded 22 `evidence_lifecycle` tests passing.
- **Two statement hashes.** `00dd0e49…` is the term/conclusion digest; `2d220a28…` is the sha256 of the statement file `query.txt`. They are different objects.

The detailed engineering entries for this release follow.

### The `madd` exit certificate is discharged end to end (T11.39.6(b), T11.39.7)

- **The last two exit obligations are proved.** XCII.180 left exactness
  (`val X6 + B*val X7 < B^2`) and the exit conservation (`Z + B^p*C = c + S`) open. The
  exactness attempt in `render_discovered_invariant_exit` (`src/tools/emit.rs`) ended in
  `ARITH_TAC`, which is `CONV_TAC (EQT_INTRO o ARITH_RULE)` and therefore never reads the goal's
  hypotheses; it now proves `a < B /\ b < B ==> a + B*b < B*B` once, derives each read's bound
  from `VAL_BOUND` at `int64`, and instantiates with `FIRST_X_ASSUM MATCH_MP_TAC`. The
  conservation attempt now rewrites the destination read with `BIGNUM_FROM_MEMORY_BYTES` and
  closes against the loop-end equality the exit simulation transports to the post-exit state.
- **Result (measured, sealed capture).** Artifact `497a24ca…` (398626 B) → `7777d136…`
  (398833 B); residual 7 subgoals at `ce619266…` → **5 subgoals at `c2865cfa…`** (the exit branch
  adds no residual; the five are the pre-existing inner-loop goals). All four T11.39.7
  obligations are kernel-accepted, so `D_T I = W*(pass)` is no longer an open assumption
  (T11.39.6(a)/(b)/(c) all hold). No evaluator (5 ≠ 0); both `madd` rows `superseded`, ledger
  253, six anchors byte-identical. Tests `tests/xcii181_exit_transport.rs` (3, green). Receipt
  `research/receipts/xcii181-exit-transport.md`.

### The discovered invariant reaches the emitted exit (T11.39.6(b)/(c), T11.39.7)

- **The `madd` exit consumes `discover_madd_correction`.** `src/tools/emit.rs` adds
  `render_discovered_invariant_exit`, called from `assemble_madd_candidate`: when the frame run is
  a `Candidate`, the emitted exit states `I = Z + W*C − S` in register terms
  (`W = 2 EXP (64 * val X9)`, `C = val X6 + B*val X7`) and emits the four T11.39.7 obligations
  (init, back edge, exactness, exit) as real `SUBGOAL_THEN`s. No `madd` literal and no
  `CHEAT_TAC`; an obstructed run keeps the previous exit. `StateRoleMap::lower_conservation`
  (a refactor of `lower_invariant_at`) renders the conservation conjunct the discovery produces.
- **Result (measured, sealed capture).** Artifact `03c98200…` (397090 B) → `497a24ca…` (398626 B);
  residual 5 subgoals at `c2865cfa…` → 7 subgoals at `ce619266…`. The kernel accepts init (`W=1`)
  and the back-edge weight step (`W'=B*W`); exactness (`C < B^2`) and the exit conservation remain
  open, so `D_T I = W*(pass)` is not discharged end to end (T11.39.6(b) partial, (c) now holds). No
  evaluator (7 ≠ 0); both `madd` rows `superseded`, ledger 253, six anchors byte-identical. Tests
  `tests/xcii180_wired_invariant.rs` (4, green). Receipt
  `research/receipts/xcii180-wired-invariant.md`.

### Monomial keys, the exponential ghost, and the frame difference (T11.39.1–T11.39.3, T11.39.5)

- **`LinearEquation` keys are monomials.** `src/tools/arith_derive/expr.rs` adds `Monomial`, a
  canonically sorted `Quantity` multiset (admitted degree ≤ 2). `add_term`/`coefficient` stay
  degree-1; `add_monomial`, `coefficient_of`, `substitute` and `mentions` handle products.
  Substituting `a := L` inside `m*a` distributes exactly to `m*L`, and `reduce_residual` now
  substitutes a pivot wherever it is a factor. Degree-1 relations are byte-identical (full suite
  and six anchors unchanged).
- **The exponential ghost `W` and the difference frame.** `src/tools/arith_derive/ghost.rs` adds
  `ExponentialGhost` (introduced from the obstruction direction `2 EXP (64*x9)*x1[x9]`, step from
  the decoded counter, `W' = B*W`, with the three T11.36.4 admission facts recorded) and
  `FrameDifference` (`Z' = Z + W*z_new - W*z_old`, no remainder atom).
- **The `madd` correction is discovered.** `remainder.rs` adds `discover_madd_correction` and
  `madd_frame`; on the real decoded chain the run returns `Candidate` on
  `DiscoveryBranch::ResidualMonomial`: `D_T F = W*C - B*W*C'`, the generator `W*C` is read off the
  residual monomials, `G = -W*C`, `I = Z + W*C - S`, `D_T I = 0`, certificate `W*(per-pass)`. The
  emitted exit is unchanged (`03c98200…`, 397090 B), the capture stays `Residual` at 5 subgoals
  (`c2865cfa…`), no evaluator is run, both `madd` rows stay `superseded`, ledger 253, six anchors
  byte-identical. Tests `tests/xcii179_monomials_w.rs` (6, green). Receipt
  `research/receipts/xcii179-monomials-W.md`.

### The emitted exit consumes the derived decomposition (T11.34.1, T11.31.6)

- **The exit tactic is generated from the solved facts.** `src/tools/arith_derive/remainder.rs`
  adds `ExitFact` and `derived_exit_facts`: each derived relation becomes the fact application its
  own `Justification` selects — the definitional partition expansion and
  `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` for (1)/(4), the decoded carrier steps for (2)/(3),
  `NSUM_APPEND_ONE` for (5) — and carries the decomposition's coefficient. An `Unjustified` fact is
  refused (`ExitTacticRefusal::UnjustifiedFact`) before any tactic exists.
- **`emit.rs` renders the exit from the derivation.** `render_derived_exit_tactic` builds the frame
  and arithmetic branches from those facts and applies `NESTED_CONSERVATION` with relation (5)'s
  symbolic exponent lowered to the loop variable. The hand-written XCII.173 `FAIL_TAC` sequence no
  longer drives the `madd` path; the artifact changes from `2044bbc1…` (396509 B) to `03c98200…`
  (397090 B).
- **The capture exposes the gap instead of hiding it.** The sealed capture is `Residual` at 5
  subgoals (snapshot `c2865cfa…`): the word-identity conjunct closes and the frame plus
  `NESTED_CONSERVATION` attach, leaving exactly two instantiation goals — an `exists s` pre-store
  frame (the lemma's pre-state is not determined by its conclusion) and an `exists A C Zi` carrier
  bundle — i.e. T11.31.6. No evaluator is run, both `madd` rows stay `superseded`. Tests
  `tests/xcii178_apply_decomposition.rs` (3, green); full suite green, clippy `-D warnings` clean,
  ledger 253, six anchors byte-identical. Receipt `xcii178-apply-decomposition.md`.

### Justified basis facts and the weighted recurrence (T11.38.4, T11.38.5, T11.38.8)

- **Every admitted basis fact carries a typed `Justification`.**
  `src/tools/arith_derive/inverse.rs` adds `Justification::{Definitional{expansion},
  KernelLemma{binding}, Decoded, Unjustified}`. `LocalEquation` gains `basis_fact`,
  `definitional`, `kernel_lemma` and `unjustified` constructors; `IntermediateRelation`
  records the justification of each used term.
- **`discover` refuses an unjustified fact.** `discover_detailed` checks every local fact before
  the solve and returns the typed `InverseRefusal::UnjustifiedBasisFact { label }` (mapped by the
  trait to `DiscoveryOutcome::Unsupported`), so an assumption is never used.
- **The partial-sum extension is justified by `NSUM_APPEND_ONE`.** The partition and decode facts
  are `Definitional(expansion)`; the store frame cites `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`; the
  extension `S_{k+1} = S_k + B^k P_k` cites `NSUM_APPEND_ONE`. On the real decoded `madd` chain all
  five relations are now `Candidate` and replay exactly, including (5). The artifact is
  byte-identical (`2044bbc1…`, `396509` B), the capture stays `Residual` at 4 subgoals
  (`e79ec552…`), no evaluator is run, both `madd` rows stay `superseded`. Tests
  `tests/xcii177_basis_justification.rs` (5, green) and the updated XCII.175/XCII.176 tests; full
  suite green, clippy `-D warnings` clean, ledger 253, six anchors byte-identical. Receipt
  `xcii177-basis-justification.md`.

### Symbolic exponent weights and memory-sum partitions (T11.38.4, T11.38.8)

- **`B^i` is a weight, not a `Z[B]` coefficient.** `src/tools/arith_derive/expr.rs` adds
  `SymbolicWeight { Unit, Fixed, Symbolic }` and the `ValueTerm::WeightedAtom` term. With a symbolic
  exponent the weight is carried on the atom (syntactic identity, same-weight addition, factoring),
  never folded into `BasePoly`.
- **The memory-sum partition is an admitted basis fact.** `src/tools/arith_derive/partition.rs` adds
  `MemoryPartition`: `Σ_{j<p} B^j z_j = B^i z_i + Σ_{j<p,j≠i} B^j z_j` (`ValueTerm::DeletedSum`
  renders the `nsum … DELETE` complement), plus the store-frame form.
- **The remainder splits (1)/(4) are derived.** `discover` on the real decoded `madd` chain now
  returns `(1)*[partition] + (1)*[decode]` for `Z_k = B^k z_k + R` and
  `Z_{k+1} = B^k z'_k + R`, replayed exactly, instead of obstructing them. The obstruction moved to
  the definitional weighted recurrence (5) `S_{k+1} = S_k + B^k P_k`.
- **The emitter consumes the discovered split.** `emit.rs` takes the derivation path
  (`RemainderGhost::from_discovered`) and only falls back to the canonical complement on an
  obstruction. On this chain the discovered complement coincides with the canonical text, so the
  artifact is byte-identical (`2044bbc1…`, `396509` B), the capture stays `Residual` at 4 subgoals
  (`e79ec552…`), no evaluator is run, both `madd` rows stay `superseded`. Tests
  `tests/xcii176_symbolic_weights.rs` (4, green) and the updated `tests/xcii175_remainder.rs` (3,
  green); full suite green (109 blocks, 0 failures), clippy `-D warnings` clean, ledger 253, six
  anchors byte-identical. Receipt `xcii176-symbolic-weights.md`.

### The remainder, discovered from the decoded transitions (T11.38.8) — negative

- **The inverse telescoper now consumes the real `madd` chain.**
  `src/tools/arith_derive/remainder.rs` builds the five relations from `compose_body` →
  `sum_over_bound` → `compose_outer` and feeds them, with a basis of accumulator words, carried
  entry, destination limb, partial sum and memory-array quantity, to `InverseTelescoper::discover`.
- **Relations (2)/(3) are derived.** `A = z'_k + B*C_{k+1}` is solved as
  `(A = C_k + z_k + P_k) − (decoded per-pass step)` with a discovered coefficient `−1`; the replay
  is exact.
- **The remainder split is a typed obstruction.** `Z_k = B^k z_k + R` (and
  `Z_{k+1} = B^k z'_k + R`, and the weighted recurrence) are not derivable: the residual is
  `Z_k = B^k*z_k + R` over missing `{Z_k, B^k*z_k, R}`. The array partition is a memory-sum
  identity and `B^i` is a symbolic weight outside `Z[B]`; adaptive basis expansion (T11.38.4) is
  the named route.
- **The emitter asks the engine.** `emit.rs` no longer contains the hand-written `Rghost` literal;
  it consults `discover_madd_remainder` and, on the obstruction, emits the canonical complement
  built by `RemainderGhost` from decoded quantities. The artifact is byte-identical
  (`2044bbc1…`), the capture stays `Residual` at 4 subgoals (`e79ec552…`), no evaluator is run,
  both `madd` rows stay `superseded`. Tests `tests/xcii175_remainder.rs` (3, green); full suite
  green (108 blocks, 0 failures), clippy `-D warnings` clean, ledger 253, six anchors
  byte-identical. Receipt `xcii175-discovered-remainder.md`.

### The inverse telescoper: the Rust surface (T11.38.1–T11.38.3, T11.38.6)

- **`D_T` and its inverse are one kernel/image question.** `src/tools/arith_derive/inverse.rs`
  defines `D_T F = F(s') − F(s)` reusing `transition_difference`, the reduced residual
  `ExactResidual`, and the affine-set statement `D_T^{-1}g = {F : D_T F = g}` (a solution plus any
  element of `ker D_T` is a solution).
- **Correction by inversion.** `ExactInverseTelescoper` solves `D_T G = r` over an `AdmissibleBasis`
  with exact `Z[B]` elimination, forms `I = F − G`, and certifies `D_T I = 0` via
  `InverseCertificate`. It refuses `G = F` (`VacuousCorrection`), an unconstrained residual
  variable, and a generator flagged as non-contributing.
- **Decomposition discovery.** The same exact solver handles `Q = Σ_i λ_i E_i`; `DiscoveryOutcome`
  distinguishes `Candidate`, `Obstruction` (with the residual and missing dependencies),
  `Unsupported`, and `BudgetExhausted`. An obstruction is about the supplied basis, never an
  impossibility proof.
- **Tests.** `tests/xcii174_inverse.rs`: six tests, all green; full `cargo test --offline` green
  (107 `test result:` blocks, 0 failures) and clippy `-D warnings` clean; ledger untouched at 253;
  the six published anchors byte-identical. No kernel certification; candidates are proposals.
  Receipt `xcii174-inverse.md`.

### The pointwise destination frame is proved; the exit applies it (T11.37.1–T11.37.3)

- **The pointwise frame is a kernel lemma.** `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`
  `i<p /\ znew<2^64 /\ read(bytes64(base+8i)) s' = word znew /\
  (!j. j<p /\ j≠i ==> read(bytes64(base+8j)) s' = read(bytes64(base+8j)) s) /\
  read(bytes(base,8p)) s = B^i*val(read(bytes64(base+8i)) s) + R
  ==> read(bytes(base,8p)) s' = B^i*znew + R`
  (`hyps=0`, mask `[1,2,3]`, sha256 `ea7b3244…`) decomposes the array sum from the two
  pointwise facts without unfolding `MAYCHANGE`. It is rooted (`roots=26 selected=44`,
  `prelude=14`, `===KERNEL_LIBRARY_OK===`) and inlined. Receipt
  `xcii173-pointwise-frame.md`.
- **`exit_arith` now applies the theorems it cites.** `inner_padown_close` emits a
  `SUBGOAL_THEN` frame discharged by `MATCH_MP_TAC BIGNUM_FROM_MEMORY_POINTWISE_FRAME`,
  rewrites the array read, then `MATCH_MP_TAC NESTED_CONSERVATION`, guarded by `FAIL_TAC`
  (all-or-nothing). The corrected instantiation (`C=l0+B*h0`, `A=l+B*h+B^2*t`,
  `z_new=l`, `C'=h+B*t`) is the one used.
- **The exit still does not close.** The sealed capture is `Residual` at 4 subgoals,
  snapshot `e79ec552…`, artifact 396509 bytes (sha `2044bbc1…`): the residual lacks the
  `j≠i` limb preservation (`s5` vs `s1`), the register `X7`/`X8` frame, and the `nsum`
  transport, so the pointwise premises cannot be discharged. A 3G cap fired once on an
  over-aggressive first tactic (recorded; artifact changed and re-captured at 3G). No
  evaluator, no judge `OK`/`PROFILE`; both `madd` rows `superseded`; ledger 253; six
  anchors byte-identical.

### The destination-array frame: specified, not run (T11.34.1)

- **Stopped on the §7a memory rule; nothing claimed.** `free -g` reported `MemAvailable`
  0.5–1.2 GB (against the 9 GB required for the 3G cap) with sustained swap thrash
  (PSI full ≈35%) and ≈178 GiB anonymous in the editor cgroup, so no proof, capture,
  build, test, clippy or evaluator ran. Receipt `xcii172-dest-frame.md`.
- **The missing fact is pinned exactly.** The committed XCII.171 residual carries
  `MAYCHANGE [PC] ,, [events] ,, [bytes64 (z+8i)] ,, [X6] ,, [X7] ,, [X9]` from `s0` to
  `s5` (hyp 117) and `read (bytes64 (z+8i)) s5 = read X6 s1` (hyp 104); the receipt
  derives from them the destination-array frame
  `read (bytes(z,8*p)) s5 = read (bytes(z,8*p)) (write (bytes64 (z+8i)) (word (val (read X6 s1))) s1)`
  and gives the instantiation plan for `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64` with
  `R = Rghost`, then `NESTED_CONSERVATION` + `NSUM_APPEND_ONE`. No source, tool or
  kernel-lemma file is changed; both `madd` rows stay `superseded`; ledger 253.

### The within-array non-overlap and the store frame are kernel lemmas (T11.34.1)

- **The within-array pointwise non-overlap is proved.** `WITHIN_ARRAY_NONOVERLAPPING`
  `8*p < 2 EXP 64 /\ i<p /\ j<p /\ i≠j ==> nonoverlapping (base+8i,8) (base+8j,8)` is proved
  from the prelude's offset rule (`hyps=0`, mask `[1,2,3]`, sha256 `e4cd03da…`), with the
  update-rule premise shape `WITHIN_ARRAY_POINTWISE` (`eac6c843…`). The bound `8*p < 2 EXP 64`
  is derivable from the statement's code-region non-overlap via `NONOVERLAPPING_IMP_SMALL_2` —
  the same step the upstream proof takes — not assumed.
- **The whole-array store frame is proved.** `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64`
  `read (bytes(base,8*p)) (write (bytes64 (base+8i)) (word znew) s) = B^i*znew + R` is obtained
  by instantiating `BIGNUM_FROM_MEMORY_UPDATE_64` with `R = Rghost` (`hyps=0`, mask `[1,2,3]`,
  sha256 `0efafde1…`). Both lemmas are roots; `check_kernel_library.sh` reports
  `roots=25 selected=43 prelude=13` and `===KERNEL_LIBRARY_OK===`, and the emitted answer
  inlines them (392635 bytes, sha `63d55902…`). Receipt `xcii171-store-frame.md`.
- **Not closed.** The sealed capture is still `Residual` at 4 subgoals (snapshot `e79ec552…`,
  byte-identical to XCII.170). The residual does not expose a *state-to-state* destination-array
  frame tying `read (bytes(z,8*p)) s5` to the written state at `s1`, so the store frame and
  `NESTED_CONSERVATION` are not instantiated. No evaluator, no judge `OK`/`PROFILE`, both `madd`
  rows stay `superseded`, ledger 253, six anchors byte-identical.

### The memory-update survival rule is a kernel lemma (T11.34.1)

- **`BIGNUM_FROM_MEMORY_UPDATE_64` is proved and registered.** The reusable rule
  `bignum_from_memory(base,p) s = B^i*z_i + R ==> bignum_from_memory(base,p) (write (bytes64 (base+8i)) (word znew) s) = B^i*znew + R`
  is proved in HOL against the genuine word/memory prelude with `hyps=0`, axiom mask `[1,2,3]`
  (sha256 `bf813650…`), parameterised in `base`, `p`, `i` and width 8, with `i < p` and the
  pointwise non-overlap of the stored word with every other limb. It is a root in `MADD_ROOTS`
  and a `prelude_library` entry in `research/axis-a/kernel-lemmas.json`;
  `check_kernel_library.sh` reports `roots=23 selected=40 prelude=10` and
  `===KERNEL_LIBRARY_OK===`. Receipt `xcii170-mem-update.md`.
- **The pre-store remainder is ghosted before the store.** `inner_padown_close` splits the
  non-discarding exit stepper after the branch and captures `Rghost` at `s1`, the state the
  store reads; the ghost is in scope at the arithmetic residual.
- **Not closed.** The sealed capture is `Residual` at 4 subgoals (snapshot `e79ec552…`). The
  target statement does not supply the lemma's within-array non-overlap premise and the
  residual does not carry the `s5` whole-destination-array frame, so the rule and
  `NESTED_CONSERVATION` + `NSUM_APPEND_ONE` are not instantiated. No evaluator, no judge
  `OK`/`PROFILE`, both `madd` rows stay `superseded`, ledger 253, six anchors byte-identical.

### The pre-store arithmetic survives the exit; `SUBS_*` registered (T11.34.1, T11.34.3)

- **The inner-exit simulation keeps the pre-store arithmetic (T11.34.1 partial).**
  `inner_padown_close` replaces `ARM_SIM_TAC` with the non-discarding
  `ENSURES_INIT_TAC "s0" THEN ARM_VSTEPS_TAC … THEN ENSURES_FINAL_STATE_TAC` wrapper, so the
  outer conservation and the accumulator relation are not erased by `DISCARD_OLDSTATE_TAC`
  before the arithmetic residual. The residual goal is exactly the conservation equation and
  the frame conjuncts are discharged. The survival rule `Z' = B^i znew + R` and the
  `NESTED_CONSERVATION` application remain a paper proof (receipt §4), not an emitted tactic.
  Receipt `xcii169-pre-store.md`.
- **The machine-semantic `subs` bridge is registered (T11.34.3 partial).**
  `SUBS_LS_BRIDGE`, `SUBS_LS_STATE` and `SUBS_WRAP_NOT_NATURAL` are roots in `MADD_ROOTS` and
  recorded under `prelude_library` (`hyps=0`, `mask=[1,2,3]`); `check_kernel_library.sh` reports
  `selected=39`, `prelude=9`, `===KERNEL_LIBRARY_OK===`. The decoded `subs`/`b.ls` is not yet
  instantiated against them.
- **Not closed.** The sealed capture is `Residual` at 4 subgoals (snapshot `2691eb48…`); the
  congruence witness, the `SUBS` instantiation, the zero-trip epilogue and the pointer-register
  invariant are open. No evaluator, no judge `OK`/`PROFILE`, both `madd` rows stay `superseded`,
  ledger 253, six anchors byte-identical.

### Observation honesty and obligation identity (T11.33.1–T11.33.3)

- **A silent extraction failure is `Unobservable` (T11.33.1).** The capture driver no longer
  swallows goal-stack extraction errors; an empty residual block produced by a failure is
  classified as `Unobservable` with the exception text, never as an unverified zero residual.
  Receipt `xcii168-observation-honesty.md`.
- **Manifest closure is recorded, not assumed (T11.33.2).** Each manifest reports
  `closure=complete|open` with the unhashed components listed, and a missing expected file is an
  error rather than a skip. The execution closure is honestly **open** (3 components unhashed).
- **Obligation identity by semantic role (T11.33.3).** `ObligationRole`
  (entry-establishes-invariant, transition-preserves-invariant,
  inner-result-establishes-outer-recurrence, empty-domain-preserves-conservation) replaces stack
  position; `ResidualObservation` carries problem, attempt, role and residual. Obligation
  correspondence for drift/slew remains open (T11.33.4).

### The six-component inner invariant, the flag bridge, and store isolation (T11.32.1–T11.32.6)

- **Six components carried (T11.32.1).** `PositionalRelation::inner_recursion_lowered` conjoins the
  iteration domain `p1 <= (MIN (i+1) m) - ((i+1) - n)` and the word bounds
  `(h0 < 2 EXP 64) /\ (l0 < 2 EXP 64)` (needed by `ACC_BOUND_3WORD`) onto the outer conservation,
  accumulator, operand indices `u = (i+1)-n+j`, `v = i-u`, and memory/control frame.
- **Machine-semantic flag bridge proved (T11.32.3).** `tools/madd_prelude_check.ml` gains
  `SUBS_LS_BRIDGE` (`val u <= val l <=> (~(val l <= val u) \/ word_sub u l = word 0)`),
  `SUBS_LS_STATE` (the `read CF`/`read ZF` attachment) and `SUBS_WRAP_NOT_NATURAL`
  (`~(word_sub (word 3) (word 5) = word 0)`), all `hyps=0 mask=[1,2,3]` in the genuine prelude.
  They are proved but not inlined: selection needs their facts in
  `research/axis-a/kernel-lemmas.json`, outside this change's write set.
- **Store isolated, and it now succeeds (T11.32.6).** `inner_padown_close` splits the exit into
  `TRY (exit_facts) THEN TRY (exit_sim) THEN TRY (exit_arith)`, and supplies the array's
  non-overlap as *individual* `nonoverlapping` hypotheses (`STRIP_ASSUME_TAC o REWRITE_RULE[ALL]`),
  the shape `NONOVERLAPPING_DRIVERS` reads. Before, the store raised
  `Failure("could not prove that updates will not modify the program code")`; now the inner-exit
  residual reduces from the full `ensures` to its conservation arithmetic.
- **Outcome: still open.** The sealed capture leaves **4 subgoals** (exit arithmetic, inner body,
  inner initial, zero-trip; snapshot `8db4d45e…`); the evaluator is not run, no judge
  `OK`/`PROFILE` is claimed, both `madd` rows stay `superseded`. The exit obstruction is
  structural (the pre-store decomposition is erased through the store; ghost `Z = B^i*Zi + rest`),
  the body needs the `EQUAL_FROM_CONGRUENT_REAL` witness, and the initial/zero-trip ensures need
  the mid-simulation branch split. Receipt `research/receipts/xcii167-inner-six.md`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `cargo test
  --offline` green (106 suites, 0 failed); clippy `-D warnings` clean; ledger 253.

### Capture exactness and the two identities (T11.31.1–T11.31.3)

- **Only the final residual block is read (T11.31.1).** `src/bin/capture_outcome.rs` now parses the
  unique `===RESIDUAL=== … ===END===` block. A missing, duplicated or unterminated record, a second
  goal-count line, or a count that contradicts its printed `(N total)` is `Unobservable`; an earlier
  `N subgoals` line elsewhere in the transcript cannot win. Theorem admission compares whole
  whitespace-separated fields, so `theorem=T_EXTRA` never admits `T`. Tests
  `an_earlier_goal_count_is_not_reported`, `a_duplicate_residual_block_is_rejected`,
  `a_contradictory_goal_count_is_rejected`, `a_theorem_name_must_match_exactly`.
- **Problem and attempt identities (T11.31.2).** `P = H(binary, specification, logical environment,
  kernel)` is stable across refinement attempts; `A = H(P, candidate, execution environment)`.
  Every record carries both (`"problem"`, `"attempt"`); `context-key` prints `P=` and `A=`. Test
  `changing_the_candidate_changes_the_attempt_but_not_the_problem`.
- **Whole environment, load order preserved (T11.31.3).** `A` binds the Rust emitter executable,
  the linked native objects and the compiler; the logical-environment manifest records lemma
  hashes in load order and is no longer sorted. Test `reordering_two_lemma_files_changes_the_key`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `cargo test
  --offline` green (106 suites, 0 failed); clippy `-D warnings` clean; ledger 253. Receipt
  `research/receipts/xcii166-capture-exactness.md`.

### The `madd` inner obligations as general mechanisms (T11.30.6–T11.30.10)

- **Five reusable mechanisms, kernel-proved and inlined (T11.30.6–T11.30.10).** `tools/mul_forms_check.ml`
  gains `COND_SUB_BRANCH`/`COND_SUB_MINMAX` (conditional subtraction, wrap covered, no
  `counter=N` on the empty branch; sha256 `bdcb7fff…`/`a24f837f…`), `NSUM_APPEND_ONE`
  (one-term partial-sum append; `a4233558…`), `CONSERV_STORE_FACTOR`/`CONSERV_CARRY_EXPAND`
  and the generic `NESTED_CONSERVATION` (`9b3628bf…`), and `CONSERV_ZERO` derived with
  `D=0` (`fe512ab6…`). `tools/madd_prelude_check.ml` gains `REGION_SUBBLOCK_CONTAINED`
  (`k < p ⇒ region(base+8k,8) ⊆ region(base,8p)`) and `WORD_SUB_WORD`. All are
  `hyps=0 mask=[1,2,3]`; `MADD_ROOTS` now selects them, so the emitted `madd` answer
  inlines and re-proves them. `tools/check_kernel_library.sh` reports 30/30 core and a
  generation section (`roots=19 selected=36 core=30 prelude=6 bytes=24033
  sha256=41ae5c90…`); the two prelude lemmas were re-proved in the genuine prelude
  (`hyps=0`). The exit store's containment now uses the general region rule.
- **Outcome: still open.** The sealed capture leaves **4 subgoals** (inner initial,
  inner body, inner exit, zero-trip; snapshot `d666a74a…`); the evaluator is not run,
  no judge `OK`/`PROFILE` is claimed, both `madd` rows stay `superseded`. Six anchors
  byte-identical (`fec6d538…`, `74f29f03…`, `04a6a56e…`, `674d3ed9…`, `9e5fe2d5…`,
  `035e1634…`); `cargo test --offline` green (106 suites, 0 failed); clippy
  `-D warnings` clean; ledger 253. Receipt `research/receipts/xcii165-inner-frame.md`.

### The `madd` library is canonical and the returned register is derived (T11.30.4–T11.30.5)

- **One canonical multiplication library (T11.30.5).** `src/tools/arith_derive/madd_library.rs` no
  longer embeds HOL proof source. It parses the committed scripts — `tools/mul_forms_check.ml`
  (23 pure `num` lemmas, extended with the reindex/carry lemmas the exit stitch cites) and
  `tools/madd_prelude_check.ml` (4 word/memory lemmas) — computes the transitive closure of an
  explicit `MADD_ROOTS` set, and inlines the selected blocks verbatim in source order. Generation
  is a pure function of the script bytes, so there is no Rust-side table to drift or go stale.
  `tools/check_kernel_library.sh` now reports 23/23 core theorems with matching digest, hyps and
  mask, and a generation-agreement section (`roots=13 selected=27 core=23 prelude=4 bytes=20469
  sha256=b582feee…`). Test `the_inlined_library_is_generated_from_the_canonical_scripts`.
- **The returned register is derived (T11.30.4).** `arith_derive::derive_return_transition` reads
  the terminal register move before `ret` (skipping an x86 epilogue): its destination is the ABI
  return register, its source is the carried endpoint's low word, and the earlier move into that
  word gives the carried high word. `emit::assemble_madd_candidate` uses those derived registers
  instead of the literals `X6`/`X7`; the derived values are `X0`/`X6`/`X7`, so the emitted `madd`
  tactic text is unchanged. Tests `the_returned_register_is_derived_from_the_endpoint` and
  `a_different_abi_register_is_supported_without_a_new_architecture`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `cargo test
  --offline` green (106 suites, 1280 passed); clippy `-D warnings` clean; ledger 253. The emitted
  `madd` answer is still generated by the emitter (379458 B, `sha256=024390e5…`). Receipt
  `research/receipts/xcii164-canonical-library.md`.

### The capture harness is a strict adjudicator (T11.30.1–T11.30.3)

- **Typed capture outcomes (T11.30.1).** New `src/bin/capture_outcome.rs` classifies a
  capture transcript as `Closed | Residual | TacticFailed | ProcessFailed | Unobservable`.
  A non-zero exit is `ProcessFailed` and a `===TACTIC EXCEPTION===` is `TacticFailed`; neither
  can carry a residual count. An empty-goal print is `Residual` with zero goals, not a close.
  `Closed` requires a structured `===VERDICT=== status=checked theorem=…` line *and* an admitted
  `adjudicate` run (a checked verdict without adjudication is `Unobservable`). The process
  exits `0` only for `Closed`. `tools/capture_emitted.sh` now shells out to this classifier and
  exits with its status, removing the old tail that returned `EMITTED_SUBGOALS=<n>` after a
  non-zero exit or a tactic exception. Tests in `tests/capture_outcome.rs`.
- **Whole-context binding (T11.30.2).** `K = SHA256(binary, specification, candidate, library,
  kernel, compiler)` over a canonical length-prefixed encoding (domain tag, then for each
  component in fixed order `u64be(label.len) || label || u64be(bytes.len) || bytes`). Every
  record carries `K`; a record without it is a usage error. The wrapper prints
  `CAPTURE_CONTEXT_KEY=$K` and hashes deterministic library/kernel/compiler manifests.
- **Both accumulate forms are validated before serialisation (T11.30.3).**
  `emitted_accumulate_calls` now recognises `*_ACCSTEPS_TAC` and the emitted `*_ACCSIM_TAC`,
  accepts the `[list]` and `(lo--hi)` forms, validates the real execution interval, and refuses
  degenerate ranges. `emit_arm`/`emit_x86` run it on the structured `info.tactic` immediately
  before `write_outputs`, not on a diagnostic echo. Six anchors are byte-identical
  (`fec6d538…`, `74f29f03…`, `04a6a56e…`, `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); ledger 253.
  Receipt `research/receipts/xcii163-capture-outcome.md`.

### The `madd` prologue decode and inner invariant are corrected (T11.29.6 / T11.26.1)

- **The writing top-word carry materialisation is decoded.** `decoded_madd_accumulate`
  re-admits `adc d,xzr,xzr` when `d` is one of the decoded accumulator words
  (`derive::is_top_word_carry_materialisation`), so the `madd` prologue set is
  `[2;3;4]` (was `[2;3]`). The generic `derive_accumulate` still drops a dead
  materialisation, so the six anchors and the `add`/`sub` reference sets are
  unchanged. `tests/tools_derive.rs` asserts the prologue set and that the lever
  contract (`check_accumulate_contract`) refuses the omitted-top-word set.
- **The outer additive relation is threaded through the inner `P`.**
  `PositionalRelation::outer_invariant_ghosted` lowers the outer relation with the
  entry ghosts `l0`,`h0` in place of the overwritten live words, and
  `inner_recursion_lowered` conjoins it; the progress binder is freshened against
  the statement's `p`/`m`/`n` so it cannot capture `bignum_from_memory(z,p)`.
  The guest relation is frame-preserved by the inner loop and now appears in the
  exit precondition.
- **The exit store's sub-block non-overlap is emitted.** Three general lemmas
  (`SUBBLOCK_CONTAINED`, `CONTAINED_SELF`, `SUBBLOCK_NONOVERLAPPING`) are added to
  the in-answer library, and the exit branch records `contained (z+8*i,8) (z,8*p)`
  and transfers the array's non-overlap to the stored limb before the simulation.
- **Still not closed.** Captured from the emitter's own artifact (`answer.txt`
  380694 B, `sha256=073c4d19…`) the residual is **4**: side condition and back
  edge close; the initial `b.ls` symbolic PC, the body accumulator/`nsum` algebra,
  the exit store self-modification, and the zero-trip pass remain. No evaluator
  run, no judge `OK`; both `madd` rows stay `superseded`, ledger 253.
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`,
  `04a6a56e…`, `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline`
  green; clippy `-D warnings` clean; ledger untouched at 253. Receipt
  `research/receipts/xcii162-madd-inner2.md`.

### The `madd` inner `P*` antecedent is decomposed (T11.29.6 / T11.26.1)

- **The inner rule is applied with its close structure.** `src/tools/emit.rs`
  gains a generic `inner_padown_close` that splits the decoded extent
  `N_i = MIN (i+1) m - ((i+1)-n)` on zero (`ASM_CASES_TAC`) and simulates each
  `ENSURES_WHILE_PADOWN_TAC` ensure over the decoded ranges and accumulate sets
  (prologue `[2;3]`, inner body `[3;5;6;7]`, back edge, exit). Every count and set
  is read from the decoded `BodyDecomposition`; the helper is not keyed to the
  routine name.
- **Two of five conjuncts close.** Captured from the emitter's own artifact
  (`answer.txt` 378194 B, `sha256=f6f0b232…`) the residual is **4**: the side
  condition `0 < N_i` and the inner back edge close; the initial ensure is blocked
  at the decoded `b.ls` (`ARM_CONV` sees a conditional PC), the body leaves the
  accumulator-relation + one-term `nsum` append, the exit store is refused as a
  self-modification update and still needs the outer relation, and the zero-trip
  pass is a named residual.
- **No close, no evaluator.** The residual is not 0, so the evaluator is not run
  and no judge `OK` is claimed; both `madd` rows stay `superseded`, ledger 253.
  Receipt `research/receipts/xcii161-madd-inner.md`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`,
  `04a6a56e…`, `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline`
  green (104 suites); clippy `-D warnings` clean; ledger untouched at 253.

### The `madd` exit closes in the emitted answer (T11.29.6 / T11.26.1)

- **The answer carries its own lemma library.** New
  `src/tools/arith_derive/madd_library.rs` embeds the `madd` exit/bridge algebra
  (`REINDEX`/`LEVEL2G`/`PROD2`, `DIAG_TRUNC`, `CONV_TRUNC`, `BRIDGE_POS`,
  `CARRY_TERM`, `TRUNC_SPLIT`, `SUM_RECOVER`, `CONJ1`, `EXIT_CARRY(_S)`,
  `PROD_BOUND`, `ACC_BOUND_3WORD`, and dependencies). `emit --mode answer`
  inlines it only for a tactic carrying `TEKMERION_MADD_STITCH`; every lemma is
  `prove`d from the prelude inside the answer (`hyps=0`, mask `1,2,3`), so the
  artifact references no `.bench` file and uses no `CHEAT_TAC`.
- **The outer exit is stitched.** `terminal_exit_stitch` composes the XCII.156/
  157 sequence (name the operand reads `dA`/`dB`, `REINDEX`, `GSYM DIAG_TRUNC`,
  `SUM_RECOVER` twice, `BRIDGE_POS`, `CONJ1`, then `PROD_BOUND` and
  `EXIT_CARRY_S`) into the emitted exit branch. Captured from the emitter's own
  artifact (`answer.txt` 376546 B, `sha256=3355dda8…`) the residual drops from
  **2 to 1**: both exit conjuncts close, including the returned carry.
- **The inner `P*` bundle remains.** The single residual is the
  `ENSURES_WHILE_PADOWN_TAC` antecedent (side condition plus its four ensures).
  The close does not reach 0, so the evaluator is not run and both rows stay
  `superseded`, ledger 253. Receipt `research/receipts/xcii160-madd-stitch.md`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`,
  `04a6a56e…`, `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline`
  green (104 suites); clippy `-D warnings` clean; ledger untouched at 253.

### The `madd` answer path emits its candidate (T11.29.2 follow-up / T11.26.1)

- **`emit --mode answer` now produces the `arm.bignum_madd` tactic.** New
  `assemble_madd_candidate` in `src/tools/emit.rs` builds the candidate from the typed
  positional relation and the decoded plan: the outer `ENSURES_WHILE_UP_TAC` over the
  lowered invariant (frame + relation + the derived addend bound `c < 2 EXP (64*p)`) with
  the outer initial and back-edge branches, and the inner `ENSURES_WHILE_PADOWN_TAC`
  over the decoded diagonal with the paired `P /\ Q` invariant. The `madd` arm returns it
  instead of the typed refusal.
- **The real count is measured on the emitted artifact.** `tools/capture_emitted.sh`
  feeds the emitter's own output (`answer.txt` 350814 B, `sha256=97880bcf…`) into the
  stamp3 kernel; it leaves **2** subgoals — the terminal `nsum`/`lowdigits` arithmetic
  and the inner `P*` bundle. The artifact does not close, so the evaluator is not run and
  no judge `OK` is claimed. The `dA`/`dB` + `BRIDGE_POS`/`CARRY_TERM` bridge is rendered
  and cited but not yet stitched into the runnable exit branch (T11.29.6).
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`, `04a6a56e…`,
  `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline` green (104 suites);
  clippy `-D warnings` clean; ledger untouched at 253. Receipt
  `research/receipts/xcii159-madd-emit-path.md`.


### Harness honesty: real emitted lists, real emitted tactic, clean-checkout library (T11.29)

- **The accumulate contract checks the emitted list, not itself.** `src/tools/emit.rs`
  `emitted_accumulate_calls()` strictly parses each rendered
  `ACCSTEPS_TAC <exec> [<list>] (<lo>--<hi>)` (interval included) and refuses malformed or
  unrecognised syntax; `check_rendered_accumulate()` compares the parsed calls with calls
  derived from the decoded set and the decoded body ranges, and the `madd` arm runs it on the
  rendered `outer_body` and five-obligation text. Negative controls reject a corrupted
  `[1;2;…;9]` inner list (step 9 outside the `1--8` interval) and every malformed form.
- **The live capture consumes the emitted tactic.** New `tools/capture_emitted.sh` runs
  `emit` for the target and feeds its output into the stamp3 kernel. `madd --mode answer`
  refuses before producing a tactic, so the complete artifact's subgoal count is **unknown**
  (the XCII.151/152 handwritten-candidate count is withdrawn); the emitted `--mode partial`
  skeleton (`sha256=2c45be31…`) leaves **2** subgoals and contains no `ACCSTEPS_TAC`.
- **Clean-checkout library reproduction.** New `tools/check_kernel_library.sh` runs
  `telescope_check.ml` and `mul_forms_check.ml` and compares every theorem digest/hyps/mask to
  `research/axis-a/kernel-lemmas.json`; from a `git archive` of the staged tree it reports
  8/8 + 13/13 OK, no drift.
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`, `04a6a56e…`,
  `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline` green (104 suites); clippy
  `-D warnings` clean; ledger untouched at 253. Receipt
  `research/receipts/xcii158-artifact-harness.md`.

### The `madd` addend bound and the conjunct-2 close (T11.27.6 / T11.26.1)

- **The addend bound `c < B^p` is derived, not assumed.** `src/tools/arith_derive/positional.rs`
  gains `StateRoleMap::addend_bounds` / `lower_addend_bound`: an array role that records both its
  declared limb `count` and its captured entry value `original` is a `count`-word bignum, so
  `original < 2 EXP(64*count)`. The destination role carries `original = c`, `count = p`, so for
  `madd` this is `c < 2 EXP(64*p)` (from `bignum_from_memory(z,val p) s0 = c` and
  `BIGNUM_FROM_MEMORY_BOUND`). `lower_invariant_at` appends the bound as an invariant conjunct; a
  role map without a captured original contributes nothing. Test
  `the_invariant_carries_the_addend_bound_from_the_limb_structure`.
- **The initial obligation re-discharges with the bound.** `PositionalRelation::outer_initial_obligation`
  emits the derivation and the exact tactic; the decoded four-instruction preamble does not write
  `z`, so the loop-head state still reads `c` and `BIGNUM_FROM_MEMORY_BOUND` bounds it.
- **Conjunct 2 closes in the sealed capture.** With the bound in the invariant, `EXIT_CARRY` (the
  `CARRY_TERM` package) gives the returned carry: under `m+n<=p` the truncated pair sum is `a*b`
  (`TRUNCEQ`), `a*b < B^p` (`PROD_BOUND`), `mem = (a*b+c) MOD B^p` (`CONJ1`), so the carried high
  word is `0` and `B^p*val cout + mem = a*b+c`. The exit leaves one residual (the pre-existing outer
  body / inner-`P*` bundle), down from two. `emit --mode answer` still refuses (`rc=1`, no
  `answer.txt`); no evaluator, no judge `OK`; both `madd` rows stay `superseded`, ledger 253.
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`, `04a6a56e…`,
  `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline` green; clippy `-D warnings` clean.
  Receipt `research/receipts/xcii157-addend-bound.md`.

### The `madd` outer exit: carry capture and conjunct-1 close (T11.27.6 / T11.26.1)

- **Conjunct 1 closes on the real exit goal.** `src/tools/arith_derive/positional.rs` now emits the
  concrete exit sequence: `GHOST_INTRO_TAC `cout:int64` `read X6`` before `ARM_SIM_TAC (1--3)` (so
  `read X0 s3 = cout = read X6 s3` survives the discarded `mov`), then naming `dA`/`dB`, `REINDEX`,
  `GSYM DIAG_TRUNC`, `SUM_RECOVER` (`nsum dA = a`, `nsum dB = b`), `BRIDGE_POS`, and the modular
  relaxation `CONJ1`. The test `the_outer_exit_names_the_operand_reads_for_bridge_pos` is extended to
  pin `GHOST_INTRO_TAC`, `SUM_RECOVER`, `REINDEX`, `DIAG_TRUNC`, `CONJ1` and the carry-bound note.
- **Conjunct 2 is blocked by a missing invariant bound, not by the discarded `mov`.** The captured
  exit carries `mem < B^p` but no bound on the input addend `c`; `CARRY_TERM` needs
  `a*b+c < 2*B^p`, i.e. `c < B^p`. The loop invariant must also carry `c < 2 EXP(64*p)` (the upstream
  reference carries the `highdigits`/`lowdigits` decomposition for this reason). `emit --mode answer`
  refuses (`rc=1`, no `answer.txt`); no evaluator, no judge `OK`; both `madd` rows stay `superseded`,
  ledger untouched at 253.
- **Probe correction.** XCII.155's capture stepped the outer body, not the exit (HOL prints the goal
  stack in reverse); XCII.156 rotates with `r 1` first and demonstrates the assembly on the actual
  exit goal. Four arithmetic lemmas (`CONJ1`, `CARRY`, `CARRY_LAST`, `EXIT_CARRY`) are proved in the
  genuine prelude.
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`, `04a6a56e…`,
  `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline` green; clippy `-D warnings` clean.
  Receipt `research/receipts/xcii156-exit-close.md`.

### The `madd` outer-exit attachment is fixed; the match now fires (T11.27.6 / T11.26.1)

- **Operand reads are named value functions.** `src/tools/arith_derive/positional.rs` gains
  `StateRoleMap::operand_functions` / `with_operand_function`, so a source array's limb reads lower
  to `dA (index)` at the current point instead of the inline
  `val(read(memory :> bytes64 (word_add …)))`. `operand_function_abbrevs` emits the matching
  `ABBREV_TAC \`dA = \u. … s3\`` definitions, and `PositionalRelation::outer_exit_attachment`
  restates the exit relation over them, carries the inlined `MEM2BIG` (`dA i = bigdigit a i`, from
  `BIGDIGIT_BIGNUM_FROM_MEMORY`) and the returned-carry linkage (`read X0 s3 = read X6 s3`,
  `val X6/X7 < 2 EXP 64`, `mem < 2 EXP(64*p)`). The naming is data-driven: a destination array is
  never named; `dA`/`dB` follow the lemma's metavariables.
- **The higher-order match fires; the exit is not yet closed.** In the sealed capture `REINDEX` and
  `BRIDGE_POS` now match the named relation with no tactic exception, and the operand sums reduce
  with the proved `SUM_RECOVER`/`mod_relax`. Conjunct 2 still needs `read X0 s3 = read X6 s3` to be
  *captured* by the exit simulation (the `mov x0,x6` result is discarded with the old state), and
  conjunct 1's assembly is tactic scheduling. `emit --mode answer` refuses (`rc=1`, no
  `answer.txt`); no evaluator, no judge `OK`; both `madd` rows stay `superseded`, ledger untouched
  at 253.
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`, `04a6a56e…`,
  `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline` green (104 suites), clippy
  `-D warnings` clean. Receipt `research/receipts/xcii155-outer-exit.md`.

### The `madd` close cites the library lemmas at the goals they discharge (T11.27.6 / T11.26.1)

- **Citations wired, not statements changed.** `src/tools/arith_derive/positional.rs` now emits the
  XCII.153 library lemmas at the exact obligations they own: the inner body cites
  `EQUAL_FROM_CONGRUENT_REAL` (at `2 EXP 192`) with the `A < B^3` window from `ACC_BOUND_3WORD`;
  the inner exit cites `TRUNC_SPLIT`/`DIAG_TRUNC`/`NSUM_SUPERSET` for the `nsum` split; the outer
  exit cites `BRIDGE_POS` and `CARRY_TERM`. The test
  `the_madd_close_cites_the_library_lemmas_at_their_goals` slices the emission at its section
  boundaries and pins each citation to the section that owns the goal. No lemma statement was
  weakened.
- **The close is still open; honestly reported.** `emit --mode answer` refuses (`rc=1`, no
  `answer.txt`), so the evaluator is not run. The sealed capture still returns **2 subgoals**: the
  outer exit (`read(memory…) = lowdigits (a*b+c) p /\ (m+n<=p ==> …)`), a lemma mismatch because
  the goal carries inline memory reads rather than named operand functions, and the inner `P*`
  bundle, which needs the matching tactic sequence. No judge `OK`; both `madd` rows stay
  `superseded`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…`, `74f29f03…`, `04a6a56e…`,
  `674d3ed9…`, `9e5fe2d5…`, `035e1634…`); `cargo test --offline` green (104 suites, ledger untouched
  at 253), clippy `-D warnings` clean. Receipt `research/receipts/xcii154-madd-library-close.md`.

### The `madd` algebra is a parameterised kernel library (T11.27.2–T11.27.5)

- **Four library lemmas, not `madd` patches.** `tools/mul_forms_check.ml` proves, for arbitrary
  limb counts and destination length, `ACC_BOUND_3WORD` (`C + z + N(B-1)^2 <= B^3-2B^2+4B-3 < B^3`
  with no `m+n<=p`), `CONV_TRUNC` (and `CONV_TRUNC_ADD`, the `Z'` form), `CARRY_TERM`, and
  `BRIDGE_POS` (positional `nsum` plus addend `= lowdigits (a*b+c) p`). Each has `hyps=0` and the
  standard mask `[1,2,3]`, is proved from the definitions (no porting, no `CHEAT_TAC`/`mk_thm`), and
  is cited by SHA-256 digest under `mul_library` in `research/axis-a/kernel-lemmas.json`.
- **Reused and re-stated.** `LEVEL2G`, `PROD2`, `BIGPROD` and `TRUNCCONG` from the XCII.151 session
  are re-proved in `tools/mul_forms_check.ml` so the receipt is reproducible from the tree. The
  XCII.151 `TRUNCCONG` used `DIVIDES_RMUL`/`DIVIDES_EXP_LE_IMP`, which the plain stamped image does
  not load; it is re-proved with a `MOD_MULT` argument plus `TRUNC_SPLIT`/`TRUNC_TERM_ZERO`.
  `REINDEX`/`LEVELF`/`TRUNCEQ` are not needed by these statements; `CARRY` is subsumed by
  `CARRY_TERM`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `cargo test
  --offline` green (104 suites, ledger untouched at 253), clippy `-D warnings` clean. No `src/`
  change, no HOL rebuild. Receipt `research/receipts/xcii153-mul-library.md`.
- **Honest limit.** These are the lemmas; consuming them in the emitter's full/truncated `madd`
  closes (T11.27.6) and restating the family for `cmadd`/`mul`/`sqr`/Montgomery (T11.27.7) remain
  open. The `madd` close is still partial, so the ledger is untouched at 253.

### The `madd` accumulate set is decoded, and the lever contract asserts it (T11.27.1)

- **The over-broad range is gone.** The `madd` body decomposition no longer lists
  `prologue..inner..epilogue` as a contiguous accumulate set. `decoded_madd_accumulate` takes
  `derive_accumulate`'s carried chain, keeps the steps that write the plan's accumulator
  registers (`{X6,X7,X8}`), and adds the low-word `mul` that feeds the chain. The inner body is
  now `[3;5;6;7]` (mul, adds, adcs, adc), not `[1;2;3;4;5;6;7;8;9]`; the prologue is `[2;3]` (was
  `[1..16]`) and the epilogue `[]` (was `[1..5]`). `outer_body` now filters each simulation to its
  own decoded range instead of leaking later steps into the prologue/epilogue lists.
- **The contract refuses drift.** `check_accumulate_contract(label, emitted, decoded)` sorts,
  dedups and compares the two sets, returning an error that names both; it is called for the
  carried ARM and x86 add/sub closes, the six lift-based anchors (no accumulator list), and
  `madd`. Tests `the_emitted_accumulate_set_equals_the_decoded_set` and
  `a_deliberately_wrong_accumulate_literal_is_rejected` (the negative control rejects `[1..9]`).
- **No answer; honest capture result.** `emit --mode answer` still refuses, both `madd` rows stay
  `superseded`, and the ledger is untouched at 253. The sealed capture's residual is still **2
  subgoals**: the fixed candidate never calls the emitter and `ACCUMULATEX_ARITH_TAC` is
  `TRY`-wrapped, so the over-broad entries were no-ops. The reduction is in the emitted set (30 →
  6 step claims; inner 9 → 4), not the capture's subgoal count. Six anchors byte-identical, tests
  and clippy green. Receipt `research/receipts/xcii152-accumulate-set.md`.

### The `madd` exit-bridge algebra, derived and verified (T11.26.1 / T11.7.1)

- **The whole exit-bridge algebra is proved in the genuine prelude.** Six lemmas close in one
  `stamp3` + approved-prelude session: `REINDEX` reindexes the raw diagonal `nsum` to the truncated
  pair sum for arbitrary operand-read functions (`X,Y`), composed from `LEVELF`
  (`NSUM_EQ_GENERAL_INVERSES`: the decoded diagonal window is the level set) and `LEVEL2G`
  (`NSUM_GROUP` over `(i,j) ↦ i+j`); `PROD2`+`BIGPROD` give `a*b` as the full pair sum via
  `BIGDIGITSUM_WORKS`/`NSUM_NSUM_PRODUCT`; `TRUNCEQ` gives truncation `=` full under `m+n<=p` and
  `TRUNCCONG` gives `TRUNC ≡ FULL (mod 2^(64p))` (`MOD_NSUM_MOD`+`NSUM_SUPERSET`+
  `DIVIDES_EXP_LE_IMP`); `CARRY` gives `H = (a*b+c) DIV N`, `H < 2`. No `CHEAT_TAC`/`mk_thm`.
- **The exit subgoal is still not closed.** The sealed capture still returns **2 subgoals**.
  `REWRITE_TAC[REINDEX]` does not fire on the emitted exit invariant because the operand reads are
  inline (`val(read(… word(8*…)))`), not named `X`/`Y`, so the index functions cannot be abstracted;
  the residual is byte-for-byte XCII.150's. The remaining work is model-to-goal attachment (name the
  reads in the invariant, carry `MEM2BIG` = `val(read…8*i) = bigdigit a i`, and the register linkage
  `read X0 = read X6`, `val X6,X7 < B`, `mem < N`), not mathematics.
- **No answer.** `emit --mode answer` still refuses (`rc=1`, no `answer.txt`); the evaluator is not
  run and no judge `OK` is claimed. Both `madd` rows stay `superseded`; ledger untouched at 253.
  No source under `src/` changed, so the six anchors are byte-identical; `cargo test` green, clippy
  clean. Receipt `research/receipts/xcii151-madd-exit.md`.

### Discharging the residual `madd` subgoals: 3 of 5 (T11.26.1 / T11.7.1)

- **The outer invariant carries the register/source frame.** `positional.rs` adds
  `RegisterRole::Bound { register, value }`, `ArrayRole::source_value` and
  `StateRoleMap::lower_outer_frame(index)`, and `PositionalRelation::outer_invariant` prepends the
  frame (`read X0 = word p`, …, `read X9 = word k`, `bignum_from_memory(word x,m) = a`,
  `bignum_from_memory(word y,n) = b`) to the lowered carried/positional relation. The destination
  is excluded (it advances). `emit`'s `VarArith::Madd` arm registers `X0/X2/X4` and marks the two
  operand arrays; the change is 29 insertions in the arm, and no anchor path reaches it.
- **Three subgoals are discharged, two remain.** In the sealed capture the outer initial
  (`ARM_SIM_TAC (1--4)` + empty-sum rewrites), the outer back edge (`VAL_INT64_TAC` +
  `ARM_SIM_TAC (1--2)`), and the `p = 0` case (`ARM_SIM_TAC [1]` + `ADD_EQ_0`/
  `BIGNUM_FROM_MEMORY_TRIVIAL`/`LOWDIGITS_0` + substitution) close with no tactic exception
  (5 → 2 residual). The outer exit reduces to the terminal `lowdigits`/carry bridge, and the
  inner `P*` bundle to its five-part antecedent; both are algebra, not plumbing, and stay open.
- **No answer.** `emit --mode answer` still refuses (`rc=1`, no `answer.txt`), so the evaluator is
  not run and no judge `OK` is claimed. Both `madd` rows stay `superseded`; ledger untouched at
  253. Six anchors byte-identical; `cargo test` green, clippy clean. Receipt
  `research/receipts/xcii150-madd-discharge.md`.

### The five remaining `madd` obligations, emitted and attempted (T11.26.1 / T11.7.1)

- **The five obligations are emitted from typed data.** `positional.rs` emits the inner initial
  (progress `0`), the per-iteration body (the decoded load/multiply/accumulate slice, citing
  `ACCUMULATE_MUL`/`ACCUMULATE_ADC`), the inner exit (`N = 0` empty sum and the carried full
  diagonal), the outer prologue/epilogue simulations, and the outer exit (the terminal bridge);
  `emit`'s madd arm includes them. `discharge_obligations` and the per-section methods are
  driven by the typed relation, the decoded `KernelPlan` and `BodyDecomposition`.
- **Four derivation defects are corrected.** (i) The inner operand index includes the decoded
  diagonal start: `x[a+j]`, `a = (i+1)-n`, not `x[j]` (wrong for every diagonal with `a > 0`).
  (ii) The inner entry accumulator is `l0 + B*h0 + z[i]`, not `l0 + B*h0 + B^2*c0` (the prologue
  `ldr` overwrites `x8`). (iii) The partial sum tracks the remaining count: `nsum {j | j < N-p}`
  (empty at entry, full at exit), not the full diagonal at every pass. (iv) The `P /\ Q` pair
  carries the counter in `P` (`(relation /\ read X10 = word p) /\ (ZF <=> p = 0)`), so the rule's
  step precondition fixes `X10`.
- **The rule applies; the arithmetic is not discharged.** A sealed capture applies
  `ENSURES_WHILE_PADOWN_TAC` directly to the decoded body with no tactic exception and leaves
  five residual subgoals (the outer initial/body/back-edge/exit and the inner-rule bundle).
  `emit --mode answer` refuses (`rc=1`), so the evaluator is not run. Both `madd` rows stay
  `superseded`; ledger untouched at 253. Six anchors byte-identical; `cargo test` green, clippy
  clean. Receipt `research/receipts/xcii149-madd-obligations.md`.

### Core `nsum`, the rule's body variable, and the `P*` invariant pair (T11.26.1 / T11.7.1 / T11.25.5)

- **The emitted carrier is core `nsum`.** The benchmark's HOL Light has `nsum` and no
  `seq_sum`; every emitted finite sum is now `nsum {k | k < BOUND} (\k. ...)`, with a
  capture-avoiding binder and the empty prefix discharged by core `NSUM_CLAUSES_NUMSEG_LT`.
- **The telescoping lemmas are re-proved over `nsum`.** `tools/telescope_check.ml` proves
  `NSUM_0`, `NSUM_SUC`, `TELESCOPE_STEP`, `TELESCOPE_WEIGHTED` over the prefix set `{k | k < N}`
  with `hyps=0` and mask `[1,2,3]` (`===TELESCOPE_OK===`); `research/axis-a/kernel-lemmas.json`
  and `KernelLemma::NatTelescope` carry the new digests. The signed `iseq_sum` carrier is
  unchanged.
- **The split is scoped to the rule's variable.** `KernelPlan` adds `body_index: "i"`; the
  `0x38` split and every in-body extent use `i`, so the zero-trip hypothesis is on the pass's
  own extent, not a free `k`.
- **`dest_binary` is `dest_conj`, not binder shadowing.** The `P*` partial-range rule splits its
  invariant argument with `dest_conj`, so it must be the pair `P /\ Q`. The emitter now passes
  `(<accumulator relation>) /\ (read <counter> s = word p)`, ghost-captures the entry words
  (`l0`,`h0`,`c0`) and renames the inner binder (`j`); the rule applies with no tactic exception.
- **The close still refuses.** The outer prologue/epilogue and the inner five obligations are
  unproved, so `emit --mode answer` refuses (`rc=1`) and the evaluator is not run. Both `madd`
  rows stay `superseded`; ledger untouched at 253. Six anchors byte-identical; `cargo test`
  green, clippy clean. Receipt `research/receipts/xcii148-madd-blockers.md`.

### Derived inner operand indices and the `0x38` split for `madd` (T11.26.1 / T11.7.1)

- **The inner operand index relation is derived, not assumed.** `positional.rs` adds a typed
  `IndexExpr` (`Binder | Register | Const | Add | Sub | Scale`) on `RegisterRole::Limb`, and
  `inner_operand_indices(&OuterIndexRelation)` builds the pair from the decoded addresses: the
  post-incremented `x` read (`x14 += 8`) gives index `i`, the counter-indexed `y` read gives
  `k - i`, so `x[i]*y[k-i]` with `i+j=k`. It checks the decoded `+1/-1` inner-counter
  coefficients and refuses a non-diagonal pair (`LoweringRefusal::NotADiagonal`). The outer
  invariant now bounds each diagonal by the decoded `N_k = min(k+1,m) - ((k+1)-n)`.
- **The `0x38` split is emitted.** `PositionalRelation::outer_body` emits the decoded `b.ls`
  as `ASM_CASES_TAC` on `N_k = 0` with both branches: the zero-trip branch discharges the empty
  sum with the kernel-proved `NSUM_0`, and the non-empty branch applies the lowered inner
  summary (`inner_summary_lowered`, `inner_recursion_lowered`).
- **A kernel-parse defect is fixed.** `degree_factor` rendered `B^2` as `(2 EXP 64)^2`, which
  the kernel's `num` parser rejects; it now renders `2 EXP (d * 64)`.
- **The close still refuses.** A sealed capture applies the loop rule with the derived
  invariant with no tactic exception (`7 subgoals`) and the split yields both branch hypotheses
  at `read PC s10 = word (pc + 56)`. The remaining defects are tactic detail, not mathematics:
  the split is stated in the plan's induction variable rather than the rule's fresh body
  variable, and the lowered inner recursion fails `Failure("dest_binary")`. No `answer.txt`
  (emit `rc=1`), no evaluator run, no judge `OK`; both `madd` rows stay `superseded`; ledger
  untouched at 253. Six anchors byte-identical; `cargo test` 1253 passed, clippy clean. Receipt
  `research/receipts/xcii147-madd-index.md`.

### The `madd` outer-body tactic and typed-to-state lowering (T11.26.1 / T11.7.1)

- **The typed positional invariant is lowered into the HOL state.** `positional.rs` adds
  `StateRoleMap` with `ArrayRole`/`RegisterRole`, `ProgramPoint`, and the
  `lower_{name,value,state_read,quantity,positional_sum,invariant}` family. Register
  quantities lower to `val (read X6 s)`, memory sums whose binder is their own index to
  `bignum_from_memory(word z,p) s`, and inner product loads to
  `val (read (memory :> bytes64 (word_add (word x) (word (8 * k)))) s)`. The destination is
  the whole current array, the overwritten source is the captured original, and the
  carried/contribution endpoints are re-indexed to the loop counter. The lowering is
  data-driven (roles, not a routine) and is tested on a single-loop `mul`/`sqr`/`cmul`
  shape as well as the nested `madd`.
- **The outer-body tactic is emitted.** `PositionalRelation::outer_body` renders
  `ENSURES_WHILE_UP_TAC` over `p` with the lowered invariant and decomposes the body into
  the prologue arithmetic, the inner summary (applied once, not restated) and the epilogue
  arithmetic at body-relative simulator step numbers.
- **The close still refuses.** A sealed capture applies the loop rule with the lowered
  invariant with no tactic exception and reaches the `b.ls` at `0x38` after the prologue;
  the residual blockers are the inner summary's operand index relation and the branch
  split, not the arithmetic. No `answer.txt` (emit `rc=1`), no evaluator run, no judge
  `OK`; both `madd` rows stay `superseded`; ledger untouched at 253. Six anchors
  byte-identical; `cargo test --offline` and clippy `-D warnings` green. Receipt
  `research/receipts/xcii146-madd-outer.md`.

### Re-emission against the current emitter (T11.16.4 refresh)

- **Current-emission evidence is rebuilt for commit `73cf2b8`.** After the emitter changed in
  XCII.130–XCII.140, the revision-bound digest in `research/axis-a/current-emission.csv` was
  stale, so `currently_reproducible` had read `unknown=253`. `emit`/`emit_x86` were rebuilt
  and all 253 accepted answers re-emitted: 249 via the standard non-regression harness and the
  4 `inlined_answer` p25519 rows via the live XCII.30 path. **No accepted answer changed
  bytes** — every emitted SHA-256 equals the audit's — so no identity event was needed. The
  CSV now records arm emitter `83c5fde5…` / x86 `f680284c…` and `.text` digests
  `a12d2ae2…` / `8b6632ce…`. `currently_reproducible` is `yes=253` and the typed
  `evidence_key` is now available for all 253 rows (previously unavailable for all, because
  its `certificate` component depends on current reproducibility). `statement_bound` and
  `currently_admissible` remain `yes=253`; `independently_constructed` is unchanged
  (`yes=0, no=44, unknown=209`). Ledger untouched at 253; six anchors byte-identical;
  `cargo test --offline` and clippy `-D warnings` green. Receipt
  `research/receipts/xcii145-reemission.md`.

### Specification-derived statement binding for the accepted set (T11.1.4 / T11.24.4 support)

- **Every accepted task is bound to its specification.** `tools/sealed_capture.sh
  --derive-expected` derives the canonical conclusion digest for all 253 accepted tasks from
  the benchmark problem set's `query` field — no capture, no upstream proof on the load path —
  and `research/axis-a/expected-statements.csv` now records all 253 rows with
  `task,statement_source,expected_statement_sha256,derivation`. Zero derivations failed; the
  seven sealed-verdict anchors reproduce exactly.
- **The generator finally consumes its own schema.** XCII.110 replaced the CSV columns but
  `statement_dimension` still demanded `adjudicated_conclusion_sha256`; it now reads the
  committed `statement_source`/`derivation` (and still enforces equality when an adjudicated
  conclusion is present). `statement_bound` moves from `unknown=253` to `yes=253, no=0,
  unknown=0`, and `currently_admissible` from `unknown=253` to `yes=253, no=0, unknown=0`.
- **What is not claimed.** The 246 rows without a sealed verdict compare the specification
  side only; the adjudicator enforces the captured-conclusion equality at capture time, and the
  six XCII.111 anchors plus `iszero` demonstrate it end-to-end. Regeneration also surfaced that
  `currently_reproducible` is stale (the emitter changed in XCII.130–XCII.140), so it reads
  `unknown=253` and the typed evidence key stays unavailable; re-emission is a separate task.
  Ledger untouched at 253; six anchors unchanged. Receipt
  `research/receipts/xcii144-statement-binding.md`.

### Five claims, four tiers (T11.23.9 / T11.10.1)

- **The five claims are separated.** `research/CLAIMS.md` states, for (i) retrospective
  coverage, (ii) dependency-closed assurance, (iii) independent synthesis under a verified
  withholding protocol, (iv) generalisation to unseen code with a frozen compiler, and (v)
  frontier superiority under matched budgets, the precise assertion, the required evidence, the
  current status from committed files, and what would move it to established. Current status:
  coverage **253/898** (`research/axis-a/coverage-summary.json`); dependency-closed **253/253**
  of the accepted answers, not 898/898 (`xcii25-dependency-closed-replay.json`);
  `independently_constructed` **yes=0, no=44, unknown=209** (`evidence-dimensions.csv`); the
  sealed harness is built but no evaluation has run (`tekmerion-sealed.md`); no causal result
  (`TODO.md` T11.11).
- **The four tiers are declared.** `research/protocols/evaluation-tiers.md` defines S1
  public-corpus reconstruction, S2 sealed family transfer, S3 post-freeze new binaries, and S4
  external industrial routines, each with admission conditions. The current 253 accepted answers
  are **S1, partial (253/898), with disclosed exposure**; no S2–S4 result is claimed.
- **No number moved.** `README.md` gains only a "what is not claimed" paragraph and a link; every
  existing number and caveat is retained, and the README count guard still passes. Ledger
  untouched at 253. **Non-regression:** `cargo test --offline` 1246 passed / 0 failed /
  7 ignored; clippy `--all-targets -D warnings` clean. Receipt
  `research/receipts/xcii143-claims.md`.

### The packaged-crate gate emits and adjudicates (T11.9.1)

- **The gate exercises a workflow, not `--help`.** `tools/package_gate.sh` runs
  `cargo package --offline`, unpacks the `.crate`, builds `emit`, `emit_x86` and `adjudicate`
  from the unpacked crate, emits one ARM and one x86 answer, checks the bytes against the
  committed audit hashes (`fec6d538…` 376129, `04a6a56e…` 372319), and admits both with the
  installed `adjudicate` against the committed expected-statement and object bindings and the
  genuine sealed kernel transcripts (`CheckedVerdict`, `mask=[1,2,3]`, `hyp=0`, `frees=0`).
  One-byte tamper controls are refused with `AnswerDigestMismatch`. `.bench` is outside the
  crate; the gate assembles an explicit asset root and fails rather than degrading to a smoke
  test. It does not re-run the kernel and does not `cargo install` from crates.io. Receipt
  `research/receipts/xcii142-installed-workflow.md`; checklist `research/release-checklist.md`.
- **Non-regression.** `cargo test --offline` 1246 passed / 0 failed / 7 ignored; clippy
  `--all-targets -D warnings` clean; ledger untouched at 253; all six anchors byte-identical
  (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…` 376452,
  `9e5fe2d5…` 373177, `035e1634…` 377206). No `src/` change. `.crate` SHA-256
  `8cbb555cf3dfa316568602d0579043904e49bf86b4092e6b0423cec653c96fe9`, 7,207,372 bytes.

### The Tekmerion-Sealed harness (T11.23.10)

- **Machinery and protocol, not a result.** `tools/sealed_bench.py` (standard library only)
  evaluates a sealed manifest: it verifies every object and specification SHA-256 before any
  engine runs, refuses when the construction working directory or a declared load path contains
  a validation proof or an upstream `.ml`, runs the frozen engine once per target, and records
  `proved` / `refused` / `crashed`. `invalid_binary` and `invalid_spec` targets are marked
  expected-`refused`; an emitted answer on one is an incorrect acceptance. The summary reports
  each category separately and never merges them.
- **The withholding rule is enforced, not asserted.** `research/protocols/tekmerion-sealed.md`
  fixes the roles (evaluator supplies the object, specification, status and validation proof),
  the manifest schema, the digest discipline, the construction-path exclusion, and the
  distinction between "cannot prove" (`crashed`) and "counterexample found" (the validation
  proof supplied by the evaluator; a `refused` outcome on an invalid target).
- **Synthetic self-test only.** `tests/fixtures/sealed/` holds three miniature targets (valid,
  invalid binary, invalid spec) and a synthetic engine that is explicitly not a compiler. Every
  CSV row is `synthetic=true`; the committed `research/axis-a/sealed-results.csv` is the
  self-test output, with all three categories correct. No real withheld family is included and
  no sealed result is claimed. Six tests in `tests/sealed_bench.rs` cover digest refusal,
  validation-proof refusal, upstream-`.ml` refusal, invalid-target refusal, incorrect-acceptance
  recording, and the no-synthetic/real-mixing rule. Receipt
  `research/receipts/xcii141-sealed-harness.md`.

### The two missing `madd` kernel steps are emitted (T11.26.1 / T11.7.1)

- **The inner accumulator recursion and the terminal bridge are emitted from typed data.**
  `src/tools/arith_derive/positional.rs` adds `KernelPlan` and
  `PositionalRelation::{inner_recursion, terminal_bridge}`. The `madd` arm of `emit` now renders
  `ENSURES_WHILE_PADOWN_TAC` over the **decoded** diagonal `(MIN (k + 1) m) - ((k + 1) - n)`
  (`b - a`, not a constant) at the decoded `pc + 0x50`/`pc + 0x70`, and the terminal bridge over
  the exact goal `bignum_from_memory(z,val p) = lowdigits (a*b+c) (val p)` with
  `BIGDIGITSUM_WORKS`, `NSUM_NSUM_PRODUCT`, `NSUM_SUPERSET`, `BIGNUM_FROM_MEMORY_EQ_LOWDIGITS`.
  The change is 162 insertions / 1 deletion confined to the arm and a new helper; no reformatting.
- **The lemmas are verified genuine.** `BIGDIGITSUM_WORKS` exists in the retrieve output but is
  proved there with `CHEAT_TAC` (the cheated shared-library prefix); its genuine proof is upstream
  `common/bignum.ml` and is un-cheated in the approved prelude `.bench/xcii34/gen`. The two `NSUM`
  lemmas are genuine HOL Light core. The bridge does not add a `CHEAT_TAC` prefix.
- **The close is attempted in the sealed environment and still refuses.** `emit --mode answer`
  refuses (`rc=1`, no `answer.txt`), so no evaluator ran and no judge `OK` is claimed. A sealed
  capture (stamp3 kernel + genuine prelude, no upstream proof read) applies the generated
  outer-loop candidate and leaves the exact residual: `2 subgoals`, the `pc+16 -> pc+132` body
  (where the inner loop lies) and the `pc+132 -> pc+144` exit with `lowdigits (a*b+c) p`. The steps
  are rendered but not applied (no outer-body simulation or register/state lowering). Both `madd`
  rows stay `superseded`; ledger untouched at 253.
- **Tests.** `the_inner_recursion_uses_the_decoded_diagonal`,
  `the_terminal_bridge_names_the_genuine_lemmas_and_goal`, `the_kernel_steps_are_both_emitted`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); full suite
  1,240 passed / 0 failed / 7 ignored; clippy `--all-targets -D warnings` clean; ledger untouched
  at 253. No proof ran to completion. Receipt `research/receipts/xcii140-madd-close.md`.

### A shared emitter for memory-summed positional relations (T11.26.1 / T11.7.1)

- **One renderer, from typed terms.** `src/tools/arith_derive/positional.rs` adds
  `PositionalSum` (a weighted `Σ_t B^t·body` with a validated `±B^k` coefficient),
  `CarriedEndpoint` (`B^p·V`), `EntryBoundary` (the pre-loop words), `PositionalRelation`
  and `render_positional_relation`. The renderer emits the invariant
  `Σ_t B^t·z'[t] + B^p·V_{p-1} = Σ_t B^t·z[t] + Σ_{i,j} x_i·y_j·B^{i+j}` and the
  induction/exit obligations by grouping typed sums by coefficient sign; it is not a
  string template. `PositionalRelation::from_outer` recovers it from `OuterComposition`
  (destination/source from the typed `MemoryElement`s, the contribution from the inner
  summary, the carried endpoint from `propagated_carry()`), and `entry_words_zeroed`
  reads the decoded preamble.
- **General enough for the product families.** The classification, weight validation,
  normal form, induction schema and boundary exit depend only on the typed sums and loop
  bounds, so `cmul`, `sqr`, the schoolbook `mul` and `montmul` can reuse them. The
  promoted-carry identification and the inner partial-range choice are the two-loop
  special cases.
- **The `madd` close is attempted through the shared path and still refuses.** The
  `VarArith::Madd` arm of `emit` now builds the shared relation and renders the invariant
  and obligations (37 insertions / 12 deletions confined to that arm). `answer.txt` is not
  produced: the shared path has no emitted kernel step for the inner accumulator recursion
  (`ENSURES_WHILE_P*_TAC` over the diagonal extent) or the terminal `nsum`/`lowdigits`
  bridge (`BIGDIGITSUM_WORKS`, `NSUM_NSUM_PRODUCT`), so no judge `OK` is claimed and both
  `madd` rows stay `superseded`.
- **Tests.** `the_positional_relation_renders_from_typed_terms`,
  `the_relation_covers_the_carried_top_word`,
  `the_general_shape_rejects_a_non_positional_weight`,
  `the_emit_path_uses_the_shared_close`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); full suite
  1,237 passed / 0 failed / 7 ignored; clippy `--all-targets -D warnings` clean; ledger
  untouched at 253. No proof ran. Receipt `research/receipts/xcii139-positional-emitter.md`.

### The `madd` extent is threaded and the close is attempted (T11.26.1 / T11.7.1)

- **The decoded inner extent replaces the loose `N < B`.** The inner pass runs from the decoded
  `csel` start/stop `max(0,k+1-n)` to `min(k+1,m)`, so `N_k = stop - start` and
  `N_k ≤ min(m,n) ≤ (m+n)/2 ≤ p/2 ≤ (B-1)/2`. `src/tools/arith_derive/range.rs` adds
  `DiagonalExtent` (with `start`/`stop`/`products`/`widest`/`respects_bound`),
  `RangeFact::diagonal_extent`/`uniform_diagonal`, `RangeObligation::madd_decoded_window`
  (refusing `m+n > p`), and `terminal_carry_max`. `madd_carried_window` now derives its
  iteration premise through `uniform_diagonal`, so the `(B-1)/2` bound is the tail of the
  decoded chain, not a bare constant.
- **The propagated carry is a typed property of the composed relation.**
  `src/tools/arith_derive/eliminate.rs` adds `PropagatedCarry` and
  `OuterComposition::propagated_carry()`: the back-edge pair is `(x6,x7)` and `x8` is promoted
  into `x7`, so `V_k = x7·B + x6`; the weighted relation carries `B^P·(x6 + B·x7) = B^P·V_{p-1}`.
  With `R = a*b+z < B^{m+n}+B^p ≤ 2·B^p`, `floor(R/B^p) ∈ {0,1}`, matching the archived
  postcondition's carry return. `exact_int::div_floor` computes the terminal carry exactly.
- **The close is attempted through the shared path and refuses honestly.** The
  `VarArith::Madd` arm replays the corrected window (`Proved`, residue `(B³-B)/2`) and identifies
  the propagated carry, then refuses at the kernel instantiation against
  `lowdigits (a*b+c) p`: there is no shared kernel emitter for a memory-summed positional
  relation. The blocker is proof plumbing, not mathematics; `answer.txt` is not produced, so
  the evaluator is not run and no judge `OK` is claimed. Both `madd` rows stay `superseded`.
- **Tests.** `the_decoded_diagonal_extent_is_bounded_by_min_m_n`,
  `the_madd_decoded_window_threads_the_real_extent`, `an_extent_wider_than_the_result_is_refused`,
  `the_terminal_carry_is_binary_under_the_width_guard`,
  `the_composed_relation_carries_the_propagated_top_word`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); full suite
  1,233 passed / 0 failed / 7 ignored; clippy `--all-targets -D warnings` clean; ledger untouched
  at 253. No proof ran. Receipt `research/receipts/xcii138-madd-close.md`.

### The `madd` top carry is propagated, not zero (T11.26.1 / T11.22.13)

- **A source study of the ARM `bignum_madd` object settles the window question.** The inner pass
  adds each product into the three-word accumulator `(c,h,l)` by `adds l; adcs h; adc c`; after
  `str z[k]=l` the pair `mov x6,x7; mov x7,x8` sets the next carried value to `(l,h)=(h,c)`, i.e.
  `V_k = c*B + h = A_k div B`. The top word `c` is **absorbed into the next outer word**, not
  required to be zero (verdict (b)); the concrete `m=n=2, p=4`, maximal-limb trace reaches `c=1`.
- **The corrected invariant is derivable.** What must hold is that no carry leaves the three-word
  window, `A < B^3`. The real premises give it: the initial state is `V_{k-1}+z_k < B^2 + B`
  (two-word carry plus one limb), each product is `< B^2`, and the diagonal length is
  `N_k <= min(m,n) <= (m+n)/2 <= p/2 < B/2` (because `p < B = 2^64`), so the derived maximum is
  `B^3/2 + B/2 - 1 < B^3` (residue `(B^3 - B)/2`). XCII.136's `A_0 < B^3`, `N < B` premises were
  too loose; the loose verdict is retained as the counter-model.
- **Typed and tested.** `src/tools/arith_derive/range.rs` adds `RangeFact::carried_words`,
  `RangeFact::propagated_carry`, `RangeObligation::madd_carried_window` and
  `WindowAssessment::carried_madd` (all through already-exported types; no `mod.rs` or renderer
  change). New tests: `a_carried_value_is_bounded_by_its_word_count`,
  `the_carried_madd_window_is_proved_from_the_real_premises`,
  `the_madd_returned_carry_propagates_the_exact_result`,
  `the_madd_top_word_can_be_nonzero_and_is_propagated`. The concrete `m=1,n=1,p=2` maximal-limb
  instance gives `z[0]=0`, `z[1]=B-2`, returned carry `1`, with `R = low + B^2*1` exactly.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); full suite
  1,228 passed / 0 failed / 7 ignored; clippy `--all-targets -D warnings` clean; ledger untouched
  at 253. No proof ran; the kernel instantiation of the outer relation remains open. Receipt
  `research/receipts/xcii137-madd-carry.md`.

### Typed range analysis for the `madd` window bound (T11.22.13)

- **A typed range layer, aimed at the one obstruction the coverage lattice ranks first.**
  `src/tools/arith_derive/range.rs` adds `Bound { Const(ExactInt), Symbolic(u64), Between(...) }`
  and `RangeFact { quantity, upper, lower }`, with derivation rules for a limb (`0 <= limb < B`),
  a widening product (`0 <= product < B^2`), and the accumulator `A_k <= A_0 + N*P` for
  `A_{k+1} = A_k + P_k`. A `RangeObligation` records the premise facts and the rule; its replay
  **recomputes** the derived bound in exact integer arithmetic and returns `Proved`/`Refuted`/
  `Unresolved` with the residue. The replay mints no witness: a `DischargedObligation` comes only
  from a kernel-checked verdict through `RangeObligation::discharge`, over the claim's canonical
  `RangeCondition` proposition.
- **The `madd` verdict is honest.** For the three-word inner accumulator `P <= B^2`, `A_0 < B^3`
  and the inner extent `N < B`, the sufficient condition for the top word not to overflow is
  `A_0 + N*B^2 < B^3`. The loose premises give `derived_max = 2*B^3 - B^2 - 1 > B^3 - 1`, so the
  condition is **not provable** from `m + n <= p` and the operand widths; the missing fact is the
  **top-carry-zero invariant** (`A + P < B^3` at every inner step, i.e. the carry out of the top
  word is zero). This is a cut on the accumulator, not an input precondition. `madd` still refuses
  and no judge `OK` is claimed.
- **Tests.** `a_limb_is_bounded_by_the_base`,
  `the_accumulator_bound_is_initial_plus_n_times_the_product_bound`,
  `the_window_overflow_condition_is_derived_from_the_bound`,
  `an_insufficient_bound_is_not_reported_as_proved`, `the_range_certificate_replays_exactly`,
  plus `the_madd_window_is_not_provable_from_the_stated_widths` and
  `the_range_replay_is_not_a_witness_but_a_checked_verdict_is`.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); full suite
  1,224 passed / 0 failed / 7 ignored; clippy `--all-targets -D warnings` clean; ledger untouched
  at 253. `emit.rs` was not touched and no proof ran. Receipt
  `research/receipts/xcii136-range.md`.

### Coverage lattice and capability priorities (T11.23.8)

- **The 643 unsupported targets are grouped by required proof capability, not treated as
  independent assignments.** `tools/coverage_lattice.py` derives a capability set from each
  ledger row's `op` and `family` using a declared twelve-capability vocabulary and a documented
  op/family mapping, then emits `research/axis-a/coverage-lattice.csv` (one row per unsupported
  target; `required_capabilities`, `blocked_by`, `est_difficulty`) and
  `research/axis-a/coverage-lattice.md` (per-op and per-capability counts plus the
  targets/effort priority list). The CSV has 643 data rows and reconciles exactly with
  `coverage-by-op.csv`; no ledger or aggregate file changes.
- **Two orderings, kept distinct.** The requested ratio `targets / estimated effort` ranks
  `range` (212.67), `carry-conservation` (186.33) and `positional-weight` (139.00) first.
  The sharper frontier order (rows in which the capability is the hardest requirement) is
  `quotient-witness` 268, `nested-induction` 254, `modular-reduction` 101,
  `product-channel` 60. Counts are measured from the CSV; effort weights and `est_difficulty`
  are declared estimates. No task is claimed closable. Receipt
  `research/receipts/xcii135-coverage-lattice.md`.

### `arith_derive` split by responsibility, with an independent checker (T11.22.12)

- **One 11,045-line module becomes seven.** `src/tools/arith_derive.rs` is now the directory
  `src/tools/arith_derive/` with `exact_int.rs` (arbitrary-precision integers), `expr.rs` (typed
  expressions, products, indexed sums, substitution), `lift.rs` (machine-state lifter, SSA
  versions, state effects), `eliminate.rs` (composition, elimination, outer composition),
  `sum.rs` (loop domain, summation, telescoping), `defect.rs` (transition difference, residual
  reduction, correction), and `check.rs` (the certificate data and `EliminationCertificate::check`.
  `mod.rs` keeps the module documentation and `pub use`s every submodule, so
  `use crate::tools::arith_derive::*` and all existing call sites are unchanged; `emit.rs` was
  not touched.
- **The checker does not import the inference engine.** `check.rs` depends only on `expr`
  (`LinearEquation`, `BasePoly`, `Quantity`, the product types), and `expr` depends only on
  `exact_int` and the proof IR's `CarryEncoding`. A new `tests/checker_independence.rs` fails if
  `check.rs` names `lift`, `sum`, `defect`, `eliminate`, or `emit`, or reaches them over the
  `use super::` module graph. This is a lexical/graph check, not a true dependency-boundary
  proof, and the checker still shares `ExactInt`/`BasePoly` with the engine.
- **Non-regression.** Six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); full suite
  1,217 passed / 0 failed; clippy `--all-targets -D warnings` clean; no HOL build. Receipt
  `research/receipts/xcii134-module-split.md`.

### The x86 trimmed/entry/exit relationship (T11.21.8)

- **The exit is the epilogue entry, not the `ret`.** An x86 s2n-bignum statement's
  `read RIP s = word (pc + k)` names where simulation stops. For a routine with a callee-saved
  prologue the proof simulates the body and stops at the first epilogue instruction; the trailing
  `pop`s and the `ret` are run by `X86_PROMOTE_RETURN_STACK_TAC`. For `bignum_madd` the chain is
  raw `ret` `0x92` → strip `ENDBR64` (4 bytes) → tmc `0x8e`; entry `pc + 0xa` is tmc `0xa`
  (`mov rbp,rdx`); the stated exit `pc + 0x84` is the epilogue entry (`pop r15`), and the six pops
  (`0xa` bytes) end at the decoded `ret` (`0x84 + 0xa = 0x8e`, `+4 = 0x92`).
- **`shape::resolve_x86_exit` derives the epilogue structurally.** It walks back from the decoded
  `ret` over a run of `pop`s that must start exactly at the stated exit and restore the registers
  the pre-entry prologue pushed, in reverse push order; anything else fails closed. No `+ delta`
  is encoded. `build_short` uses it at the two former direct comparisons; the add/sub path and
  the Windows `verify_region` remain unchanged.
- **`bignum_madd` reaches the mathematical path but does not close.** The typed product channel,
  inner sum and outer composition all run; the defect operator refuses the inner relation (“not
  a covered accumulator window”), the outer contract refuses (no destination store indexed by
  `R10`, so `B^(i+j)` is not derived), and the terminal range/kernel instantiation remains.
- **Non-regression.** `cargo test --offline` green (including the new 5-test
  `tests/xcii133_exit_mapping.rs`); clippy `--all-targets -D warnings` clean; ledger unchanged at
  253; all six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319,
  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); no HOL build. Receipt
  `research/receipts/xcii133-x86-madd-decode.md`.

### A certified loop domain, not a caller-supplied extent (T11.22.6)

- **`LoopDomainCertificate` establishes the domain from the decoded region.** The certificate is
  built from the CFG region and the decoded steps, not from a caller's extent: the counter's
  entry value (a preamble constant, or the symbolic entry value `N`), exactly one monotone unit
  update that dominates the latch, a conditional exit that tests the counter (or a `mov`-copy)
  against its bound, the absence of a provable wraparound, and the iteration relation as the
  distance from the initial value to the exit value. `LoopBound::from_decoded` now validates
  through the certificate, so `sub x10,x10,#1; b loop` and two opposing unit updates are refused
  instead of given a bound.
- **Typed refusals.** `NoConditionalExit`, `OpposingUpdates`,
  `ExitPredicateUnrelatedToCounter` and `PossibleWraparound` are added to `BoundRefusal` and the
  certificate's own `LoopDomainRefusal`; `NoLoop`, `CounterNotAdvanced` and `NonMonotone` are
  retained. Tests: `a_terminating_countdown_loop_yields_a_certificate`,
  `a_loop_with_no_conditional_exit_is_refused`, `two_opposing_updates_are_refused`,
  `an_exit_predicate_on_an_unrelated_register_is_refused`, `a_wraparound_risk_is_refused`,
  `the_bound_certificate_records_initial_exit_and_direction`.
- **The five conditions are pending kernel obligations.** They are derived as
  `SummationObligation`s through the same helper `SummationCertificate::required_obligations` now
  uses, so the loop-domain and summation obligation sets cannot drift. No `DischargedObligation`
  is minted; `pending_obligations()` returns all five and `is_fully_checked()` is false until a
  kernel verdict clears each one.
- **Non-regression.** `cargo test --offline` **1208 passed / 0 failed / 7 ignored** across 101
  suites (previous 1202 + 6 `tools_arith_derive`); release-mode `tools_arith_derive` **89
  passed**; clippy `--all-targets -D warnings` clean; ledger unchanged at 253; all six anchors
  byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…` 376452,
  `9e5fe2d5…` 373177, `035e1634…` 377206); `src/tools/emit.rs` untouched; no HOL build. Receipt
  `research/receipts/xcii132-loop-domain.md`. Remaining: kernel discharge of the five conditions,
  the `cbz`/`tbz`/`tst`/`cmn` predicate forms, multi-latch loops, migrating the emit path to
  `derived_bound()`, and the full `LoopSummary` (T11.22.11).

### Complete state effects and independent `ExactInt` (T11.22.3, T11.22.5)

- **Every instruction has a typed effect or invalidates its writes.** `lift_body_events` is now
  the single machine-state lifter: each instruction contributes an `Arithmetic`, `Widening`,
  `FlagWrite`, `Load`, `Store`, `Move` or `Control` effect, or an `Unmodelled` effect carrying an
  `Invalidation` for the registers/flags/memory it overwrites. An unmodelled write to a live
  register is version-bumped, and pairing/elimination refuse across it with
  `CompositionRefusal::{WideningProductInvalidated, RegisterInvalidated, FlagInvalidated}`.
  `lift_body` is now a projection of the same lifter (carry-consuming equations only), not a
  second implementation. `state_effects(arch, body)` exposes the stream.
- **Tests.** `a_move_between_a_mul_and_an_umulh_invalidates_the_pairing`,
  `a_load_between_a_pair_invalidates_the_pairing`,
  `a_move_that_does_not_touch_the_operands_does_not_invalidate`,
  `the_consolidated_lifter_still_composes_the_two_adcs_body`,
  `every_instruction_contributes_a_typed_state_effect`.
- **`ExactInt` validated independently.** `tests/exact_int.rs` adds a base-10 signed reference
  implementation that shares no code with `ExactInt`: 2000 deterministic random differential
  pairs (seed `0x5eed0badf00d1234`), all pairs of 21 limb-boundary values, 500 algebraic triples
  (associativity, both distributivity directions, negation, `a-a=0`, `cmp` antisymmetry),
  adversarial all-ones/overflow/alternating-sign chains, and a `B^4 = 2^256` coefficient checked
  between `BasePoly` construction and certificate replay. These are differential evidence, not a
  refinement proof.
- **Non-regression.** `cargo test --offline` **1202 passed / 0 failed / 7 ignored** across 101
  suites (previous 1192 + 5 `tools_arith_derive` + 5 `exact_int`); release-mode arith tests
  **83 + 5 passed**; clippy `--all-targets -D warnings` clean; ledger unchanged at 253; all six
  anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319,
  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `src/tools/emit.rs` untouched; no
  HOL build. Receipt `research/receipts/xcii131-state-effects.md`. Remaining: a general refinement
  theorem for `ExactInt`, and an independent checker implementation (the property tests do not
  cover all inputs).

### Outer-loop composition and the `madd` diagonal (T11.26.1, T11.21.7 extension)

- **The inner summary composes into the outer loop.** `OuterLoopContract::from_decoded` takes the
  outer and inner bounds from the decoded counters and their CFG cycles, and `compose_outer`
  composes the inner `Summation` into the outer loop. The outer certificate's premises are (a) the
  inner summary and (b) the per-pass transition
  `B*C_{k+1} - C_k - z_old[k] - P_k + z_new[k] = 0` with `C = x6 + B*x7`; it records the
  accumulator `[x6,x7,x8]` and carried `[x6,x7,x9]` channels.
- **The positional weight is derived, not assumed.** `OuterIndexRelation::derive` tracks the decoded
  addresses. `bignum_madd` accumulates product **diagonals**: the inner `x` index is `x12 - x10`,
  the `y` index is `x9 - x12 + x10`, and their sum is the outer counter `x9` (`i + j = k`), while
  `str x6,[x1,x9,lsl #3]` fixes the destination index. The weight is therefore `B^x9`, not a
  row-wise schoolbook order.
- **Weighted telescope.** `WeightedSummationCertificate` checks the weighted carry fronts
  (`c_next + B*c_self = 0`) and re-derives
  `B^P*C_P + Σ_{k<P} B^k z_new[k] = C_0 + Σ_{k<P} B^k z_old[k] + Σ_{k<P} B^k P_k`.
  `B^k` is a typed atom (`WeightedPartialSum`/`WeightedBoundary`), not a fabricated polynomial.
- **`madd` still refuses.** The composed relation is reported by the `VarArith::Madd` branch of
  `src/tools/emit.rs` (shared path only; no new renderer), but ARM `bignum_madd` refuses at the
  terminal range condition (top overflow zero) and the kernel instantiation against the stated
  postcondition; x86 still refuses earlier at the trimmed-constant exit offset (T11.21.8). No
  answer was emitted and no judge `OK` is claimed.
- **Tests.** `the_outer_index_relationship_is_derived_from_the_decoded_addresses`,
  `the_inner_summary_is_a_premise_of_the_outer_certificate`,
  `the_outer_certificate_records_the_positional_weight`,
  `an_outer_counter_without_a_certified_bound_is_refused`.
- **Non-regression.** `cargo test --offline` **1192 passed / 0 failed / 7 ignored** (previous 1189 +
  3 net; `tools_arith_derive` 74 → 78); clippy `--all-targets -D warnings` clean; ledger unchanged
  at 253; all six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…`
  372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); no HOL build, no evaluator.
  Receipt `research/receipts/xcii130-outer-composition.md`. Remaining: the terminal range condition
  and the kernel instantiation of the composed relation (T11.26.1).

### Defect operator split and correction discovered from primitive facts (T11.25.1, T11.25.2, T11.25.6)

- **Difference and reduction are separate.** `transition_difference(&StateExpression,
  &SemanticTransition) -> TwoStateExpression` is the literal `F(s') - F(s)` (both state versions
  kept, no reduction); `reduce_residual(&TwoStateExpression, &CertifiedFactSet) -> AlgebraicResidual`
  eliminates the facts' unit pivots exactly in `Z[B]`. `CertifiedFactSet::new` refuses a non-unit
  pivot (`DefectRefusal::FactSetRefused`). The old fused `Transition::defect` stays as a convenience.
- **Discovery, not reconstruction.** `discover_primitive_correction(naive, facts)` takes only the
  naive invariant and a `CertifiedFactSet` of primitive per-instruction relations
  (`FactOrigin::Instruction`), reduces the invariant modulo them, and lets the solver pick the
  channel. For the `madd` slice the defect is `-B^3*q`, the selected correction is the overflow
  quantity `q` (a carry variable in the `adc` fact, not a supplied channel), the coefficient is
  exactly `-B^3`, and `D_T I = 0`. The entry point has no corrected-relation parameter.
- **The correction problem is classified.** `solve_correction_channels` reports
  `NoCorrection`, `NonUnique { free }`, or `Discovered { coefficients, corrections }` over `Z[B]`,
  using exact division only (a non-dividing coefficient is refused, never rounded). A restricted
  completeness statement for the admitted triangular systems is in the `CorrectionOutcome` doc
  comment; the general completeness theorem and the basis-expansion construction remain open and
  are not claimed.
- **Tests.** `the_unreduced_difference_retains_both_state_versions`,
  `reduction_eliminates_both_state_versions`,
  `the_overflow_correction_is_discovered_from_primitive_facts`,
  `a_pre_built_corrected_relation_is_not_required`,
  `an_uncorrectable_defect_reports_no_correction`,
  `a_non_unique_correction_reports_its_free_directions`,
  `a_non_divisible_coefficient_is_refused_not_rounded`.
- **Non-regression.** `cargo test --offline` **1189 passed / 0 failed / 7 ignored** across 100
  suites (previous 1182 + 7 new); clippy `--all-targets -D warnings` clean; ledger unchanged at
  253; all six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…`
  372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `src/tools/emit.rs`
  untouched; no HOL build. Receipt `research/receipts/xcii129-discovery.md`. Remaining:
  kernel-certified transition (T11.25.7) and outer-loop composition.

### Telescoping lemma validated and integer-valued (T11.25.5)

- **The lemma field is checked, not trusted.** `SummationCertificate` now carries
  `domain : SumDomain::{Natural, Signed}`. `check()` refuses a `Natural` declaration that a
  negative contribution coefficient contradicts (`NaturalDomainWithSignedContribution`), a
  signed sum naming the natural-number theorem (`NaturalLemmaForSignedSum`), and any lemma
  whose id or SHA-256 is not the committed binding for the domain (`LemmaMismatch`).
  `sum_over_bound_with_region` derives the domain from the contribution's structural signs and
  binds the matching theorem. `KernelLemma::{NatTelescope, IntTelescope}` maps to
  `TELESCOPE_WEIGHTED` and the new `INT_TELESCOPE_WEIGHTED`.
- **The integer theorem.** `tools/telescope_check.ml` now proves `INT_NSUM_0`,
  `INT_NSUM_SUC`, `INT_TELESCOPE_STEP` and `INT_TELESCOPE_WEIGHTED` over `int`, in addition to
  the four natural-number theorems. All eight close with zero hypotheses and axiom mask
  `[1,2,3]`; the integer carrier is `num->int` (natural iteration index, integer values).
  `research/axis-a/kernel-lemmas.json` records the new statements, digests, `carrier` and
  `domain`; `INT_TELESCOPE_WEIGHTED` has SHA-256
  `4232502923f6e843745e3e44696b2f17cdbce12c327f32cc715463320a506da0`.
- **Tests.** `a_certificate_with_a_wrong_lemma_id_is_refused`,
  `a_signed_sum_cannot_use_the_natural_number_lemma`,
  `a_signed_sum_uses_the_integer_telescope`,
  `the_committed_lemma_digest_matches_the_script`. The `madd` inner sum (coefficient `-1`) is
  signed and names `INT_TELESCOPE_WEIGHTED`.
- **Non-regression.** `cargo test --offline` **1182 passed / 0 failed / 7 ignored**; clippy
  `--all-targets -D warnings` clean; ledger unchanged at 253 accepted; all six anchors
  byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319,
  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `src/tools/emit.rs` untouched; no
  proof build beyond the reused stamp3 image. Receipt
  `research/receipts/xcii128-int-telescope.md`. Remaining: instantiate the premise against a
  kernel-checked machine transition (T11.25.7); the `Natural` domain's symbolic nonnegativity is
  a recorded claim, so the bridge is conditional.

### Evidence identity: one proposition, one program (T11.25.3, T11.25.4)

- **Range evidence now binds the exact proposition.** `RangeEvidence::checked(condition, verdict,
  context)` mints a `DischargedObligation` over the range condition's canonical proposition,
  refusing a verdict whose conclusion digest is not that proposition
  (`ObligationRefusal::PropositionMismatch`) or whose source is not the given context
  (`ContextMismatch`). `Transition::eliminate_overflow` re-checks the proposition and obligation
  id before dropping the overflow channel, so an unrelated checked theorem can no longer
  eliminate it. One `Evidence` record (canonical proposition digest + semantic context +
  `Discharge`) now backs initialisation (`ZeroCarryWitness`), range and loop bound. Tests:
  `a_verdict_for_a_different_proposition_cannot_discharge_a_range_condition`,
  `a_matching_verdict_discharges_the_range_condition`,
  `one_evidence_model_is_used_for_range_and_initialisation`.
- **The semantic context identifies the program.** `SemanticContextId::of_bound` takes a
  `ProgramIdentity` and binds the binary/object digest, verification region (span and entry),
  entry assumptions, ISA model/version, dependency identities and the state mapping in addition to
  the loop shape. The proposition digest is now over a canonical typed `FormalProposition`
  (schema-v1, canonically ordered terms); `render()` remains descriptive and is not hashed.
  `SummationCertificate` carries `program` and `with_program`. Tests:
  `two_different_binaries_with_the_same_bound_shape_have_different_contexts`,
  `a_statement_digest_changes_when_the_formal_statement_changes_not_when_prose_changes`,
  `a_context_mismatch_is_refused`.
- **Still descriptive.** The schema-v1 statement is a canonical typed serialization, not yet a
  HOL term, and the five predicates' formal semantics are not translated or kernel-checked here.
  The production summation path binds `ProgramIdentity::unknown()` until a caller supplies the
  binary; `with_program` is the hook. Semantic lifting and induction have no separate checked
  obligation yet; when they do, they mint the same `Evidence`.
- **Fail→pass.** On `be5cfdc` the baseline assertion `an unrelated checked verdict must not
  discharge a range condition` fails (`RangeEvidence::checked` returned `Checked`), and
  `the semantic context must name the program` fails with
  `base=64;counter=X13;direction=up;extent=N;region=5`. The new tests above pass.
- **Non-regression.** `cargo test --offline` **1178 passed / 0 failed / 7 ignored**; clippy
  `--all-targets -D warnings` clean; ledger unchanged at 253 accepted; all six anchors
  byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319,
  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `src/tools/emit.rs` untouched; no
  proof ran. Receipt `research/receipts/xcii127-evidence-identity.md`.

### Indexed summand (T11.22.7)

- **The summand is a typed indexed expression, not a rendered string.** `src/tools/arith_derive.rs`
  replaces `PartialSum { term: String, index: "k" }` with
  `PartialSum { body: Box<IndexedExpr>, bound, outer }`, where
  `IndexedExpr { var: IndexVar, body: Expr }` and a state read is
  `StateRead { quantity, index: Option<IndexVar>, invariance }`. A value the decoded region writes
  is read at the binder (`x12 k`); an unwritten value may stay unindexed only with a stored
  `InvarianceFact::NotWrittenInRegion`. `Expr::subst` is capture-avoiding and alpha-renames a
  binder whose name occurs free in the substituted term. `RegionWrites` is the SSA summary; an
  unknown region indexes every read (conservative), a known region licenses the unindexed ones.
  `SummationCertificate` records the binder (`index`) and the region, and `check()` rebuilds the
  exact summand. The single renderer emits the kernel form `seq_sum (\k. body) N` proved in
  `tools/telescope_check.ml`.
- **The defect is gone.** The decoded inner loop now renders
  `x6@N + B*x7@N + B^2*x8@N = x6@0 + B*x7@0 + B^2*x8@0 + seq_sum (\k. (x11@0 * x12 k)) N`
  instead of `Σ_{k<N} x11@0*x12@0`. Tests:
  `the_summand_of_a_varying_operand_depends_on_the_index`,
  `a_loop_invariant_operand_may_stay_unindexed_and_records_why`, `substitution_avoids_capture`,
  `the_indexed_sum_renders_to_the_kernel_form`,
  `the_certificate_records_the_index_and_the_invariance_fact`. The first would fail against the
  old representation, which had no `k` dependence.
- **Non-regression.** `cargo test --offline` (100 suites): **1171 passed / 0 failed / 7 ignored**;
  clippy `--all-targets -D warnings` clean; ledger unchanged at 253 accepted; all six anchors
  byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319,
  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `src/tools/emit.rs` untouched; no
  proof ran. Remaining: outer-loop composition, the schoolbook positional weight `B^(i+j)`, and
  the range/termination obligations. Receipt `research/receipts/xcii125-indexed-summand.md`.

### Kernel telescoping identity (T11.22.9)

- **The telescoping theorem is proved once, in the kernel.** `tools/telescope_check.ml` proves
  `NSUM_0`, `NSUM_SUC`, `TELESCOPE_STEP` and `TELESCOPE_WEIGHTED` with no hypotheses and the
  standard axiom mask `[ETA_AX, SELECT_AX, INFINITY_AX]` (`stamp_of` ids `[1,2,3]`,
  `===TELESCOPE_OK===`). `TELESCOPE_STEP` is the general identity
  `(!n. A (SUC n) = A n + p n) ==> !N. A N = A 0 + seq_sum p N`, by induction on `N` using only
  the recurrence. `research/axis-a/kernel-lemmas.json` records each theorem id, statement
  SHA-256, hypothesis count, axiom mask, script path and run command.
- **The summation rule names the fact it instantiates.** `SummationCertificate` carries
  `lemma: KernelLemmaBinding { id: "TELESCOPE_STEP", statement_digest: … }`; `sum_over_bound`
  sets it, and `a_summation_certificate_names_the_kernel_telescoping_lemma` checks the committed
  binding file matches. Emission does not depend on the kernel at build time.
- **Still not kernel-proved.** That the per-iteration premise is the real machine transition, that
  the decoded bound is the loop's, and that the summand is indexed by the iteration (T11.22.6,
  T11.22.7). The two-instance replay is replaced by the general identity; the instantiation with
  certified transition premises is not.
- **Non-regression.** `cargo test --offline` 1166 passed / 0 failed / 7 ignored; clippy
  `-D warnings` clean; ledger unchanged at 253 accepted; all six anchors byte-identical
  (`fec6d538…`, `74f29f03…`, `04a6a56e…`, `674d3ed9…`, `9e5fe2d5…`, `035e1634…`). Receipt:
  `research/receipts/xcii124-telescope-kernel.md`.

### Obligation trust boundary (T11.24.1, T11.24.2, T11.24.3)

- **The discharge is unforgeable (XCII.123 / T11.24.1).** `src/tools/arith_derive.rs` replaces
  `ObligationWitness` with the opaque `DischargedObligation { obligation: ObligationId,
  proposition: PropositionDigest, evidence: CheckedTheoremId, context: SemanticContextId }`.
  `from_checked_verdict` and `from_checked_theorem` are the only constructors; both require the
  evidence's conclusion digest to equal the obligation's proposition digest and its source to bind
  the semantic context. `is_fully_checked()` is false without matching evidence. Tests:
  `a_hand_constructed_obligation_witness_is_rejected` (plus a compile-fail doctest),
  `is_fully_checked_is_false_without_evidence`, `a_checked_verdict_discharges_the_matching_obligation`,
  `a_verdict_for_a_different_proposition_does_not_discharge_it`.
- **The required set is derived from the rule (XCII.123 / T11.24.2).**
  `SummationCertificate::required_obligations()` derives `BoundMonotone`, `BoundBounded`,
  `CounterAdvanced`, `NoWraparound`, `TerminationAtBound` from the recurrence shape and the decoded
  bound. `check()` recomputes the set, refuses a missing (`MissingRequiredObligation`) or invented
  (`UnexpectedObligation`) obligation, and reports only required obligations as outstanding. Tests:
  `removing_a_required_bound_condition_from_both_lists_is_still_refused`,
  `the_required_set_is_computed_from_the_rule_and_inputs`.
- **Signed products carry the sign correction (XCII.123 / T11.24.3).** `decomposition()` emits
  `low + B*high - B^2*sigma - product = 0` for signed products (with `sigma` the typed high-word
  sign) and the unchanged unsigned form otherwise; `SideCondition::ProductSemantics` records and
  checks the interpretation. For `-1*1`: low `B-1`, high `B-1`, naive `B^2-1`, signed `-1`. Test:
  `the_signed_decomposition_reproduces_minus_one`, which also checks the signed composition
  certificate replays.
- **Non-regression.** `cargo test --offline` 1165 passed / 0 failed / 7 ignored; clippy
  `-D warnings` clean; ledger unchanged at 253 accepted; all six anchors byte-identical
  (`fec6d538…`, `74f29f03…`, `04a6a56e…`, `674d3ed9…`, `9e5fe2d5…`, `035e1634…`). No proof was
  constructed; the verdicts are synthetic test tokens. Receipt:
  `research/receipts/xcii123-obligation-trust.md`.

### Overflow channel and the defect operator (T11.22.1, T11.23.4, T11.23.5)

- **An unobservable carry is not a nonexistent carry (XCII.121 / T11.22.1).**
  `src/tools/arith_derive.rs` gains `Quantity::Overflow(OverflowChannel)`: the exact three-word
  accumulator is `A' + B^3*q = A + x*y`, and `AccumulatorWindow` restores the `+B^3*q` term that
  the decoded `ADC` chain cannot observe. `Transition::eliminate_overflow` drops the channel
  **only** on `RangeEvidence::Checked` (minted from a `CheckedVerdict`); a `Pending` range
  condition leaves it in the relation. Tests: `the_three_word_accumulator_carries_an_overflow_channel`,
  `the_overflow_channel_is_not_dropped_without_a_range_proof`,
  `a_proved_range_condition_eliminates_the_overflow_channel`.
- **The defect operator and the derivation step (XCII.121 / T11.23.4).** `Transition::defect`
  computes `D_T F = F(s') - F(s)` reduced modulo the certified transition; `Transition::correct`
  solves `D_T F = Σ_j λ_j D_T G_j` exactly in `Z[B]` (triangular back-substitution with exact
  polynomial division) and forms `I = F - Σ_j λ_j G_j`; `CorrectionCertificate` records the
  coefficients, the `G_j`, and `I`, and replays from its own data. Tests:
  `the_defect_of_a_conserved_expression_is_zero`,
  `the_defect_of_the_accumulator_without_overflow_is_minus_b_cubed_q`,
  `the_defect_operator_recovers_the_overflow_correction`.
- **Applied to the real arm `madd` inner loop (XCII.121 / T11.23.5).** The defect of the summed
  inner relation is `-B^3*q` (rendered `(-2 EXP 64^3)*(SUM k < N. q)`); the chosen correction is
  the overflow channel with exact coefficient `-B^3`; the corrected invariant is
  `A' + B^3*(SUM q) = A + (SUM x*y)`. The range obligation `A + x*y < B^3` is generated and
  **stated, not proved**. The routine still refuses (no `answer.txt`), at the next precise fact:
  the inner sum is not yet composed with the outer loop and the schoolbook weight `B^(i+j)`.
- **Non-regression.** `cargo test --offline` 1158 passed / 0 failed / 7 ignored; clippy
  `-D warnings` clean; ledger unchanged at 253 accepted; all six anchors byte-identical
  (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…` 376452,
  `9e5fe2d5…` 373177, `035e1634…` 377206). No proof ran; no evaluator was run (the `madd`
  attempt emitted no answer). Receipt: `research/receipts/xcii121-overflow-defect.md`.

### Certificate correctness: signedness, ancestry, obligations, repeated contributions

- **Four correctness defects in the composition/summation certificates are fixed (XCII.120 /
  T11.22.2, T11.22.4, T11.22.8, T11.22.10).** `src/tools/arith_derive.rs` now has
  `ProductSemantics { Unsigned { width }, Signed { width } }`; the pair's signedness is fixed by
  its high word and is part of the `ProductTerm` identity, so `umulh` and `smulh` (and x86 `mul`
  and one-operand `imul`) no longer unify. Chained composition propagates the multiplier vector,
  so the certificate is `R = Σ_j λ_j E_j` over the **original** equations rather than a last-pair
  certificate with an opaque accumulated premise. `BoundMonotone`/`BoundBounded` are now typed
  pending obligations: `SummationCertificate::check` returns the outstanding set and
  `is_fully_checked` is false until an explicit witness is supplied. `telescope_iterations`
  distinguishes a persistent contribution from interior accumulator state, so `A1-A0=p`,
  `A2-A1=p` yields `A2-A0=2p`. Ten new tests in `tests/tools_arith_derive.rs`, including the
  required signed/unsigned, three-equation ancestry, tamper, pending-obligation and repeated-
  contribution cases. `cargo test --offline` 1152 passed / 0 failed / 7 ignored; clippy
  `-D warnings` clean; ledger unchanged at 253 accepted; all six anchors byte-identical
  (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…` 376452,
  `9e5fe2d5…` 373177, `035e1634…` 377206). No proof ran; `emit.rs` untouched. Remaining:
  overflow channel (T11.22.1), certified loop bounds (T11.22.6), indexed summands (T11.22.7), and
  a kernel-checked telescoping theorem (T11.22.9). Receipt:
  `research/receipts/xcii120-cert-correctness.md`.

### Symbolic inner-loop summation over a decoded bound

- **The inner-loop accumulator recurrence is summed over the decoded counter's bound (XCII.119 /
  T11.21.7).** `src/tools/arith_derive.rs` gains `LoopBound::from_decoded`, which takes the bound
  from the decoded counter **and its CFG cycle region** (from `cfg::build`), never a constant:
  a slice with no loop (`NoLoop`), a non-unit-stride counter (`NonMonotone`) and a counter that is
  never advanced (`CounterNotAdvanced`) are typed refusals. `sum_over_bound` splits a
  per-iteration relation `after = before + contribution` into telescoping fronts (a value base
  with two consecutive SSA versions of opposite exact `Z[B]` coefficient) and the contribution,
  and yields `after_N = before_0 + Σ_{k<N} contribution_k`; the interior state cancels exactly in
  `Z[B]` and `SummationCertificate::check` replays the step, the induction hypothesis, the
  telescoped result, a two-instance telescope and the side conditions (initial accumulator, bound
  monotonicity and boundedness). `telescope_iterations` sums an explicit finite list with the
  same exact cancellation. `ValueTerm::PartialSum` names the accumulated contribution.
  Tests `summation_telescopes_the_intermediate_accumulator`,
  `the_inner_loop_bound_is_the_decoded_counter`, `the_summed_certificate_replays`,
  `an_unbounded_or_non_monotone_counter_is_refused`. **Scope, stated honestly:** this is the
  *register-level* sum; it does not establish the schoolbook positional reading
  `P_{i,k} = Σ_{j<k} B^{i+j} a_i b_j`, nor compose the sum with the outer loop.
  ARM `bignum_madd`: the inner body (counter `X10`, down, 4 CFG blocks) now sums to
  `B^2*x8@N + x6@N + B*x7@N = (Σ_{k<N} x11@0*x12@0) + x6@0 + B*x7@0 + B^2*x8@0`, but the routine
  still refuses; the next precise missing fact is the outer composition (the register-carried
  accumulator as channels across the two loops) and the positional weight `B^(i+j)`. Both emits
  refuse identically (1300 B, sha256 `32991ce5…`); no answer/judge is claimed. `emit.rs` is wired
  only at that shared refusal path. `cargo test --offline` 1142 passed / 0 failed / 7 ignored;
  clippy `-D warnings` clean; ledger unchanged at 253 accepted; all six anchors byte-identical
  (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…` 376452,
  `9e5fe2d5…` 373177, `035e1634…` 377206). No proof ran. Receipt:
  `research/receipts/xcii119-inner-sum.md`.

### A typed widening product and the madd obstruction moved to summation

- **`x*y` is a typed atom with low/high channels, and `compose_body` composes a product-accumulate body
  (XCII.118 / T11.21.6, first half of T11.21.10).** `src/tools/arith_derive.rs` gains
  `ProductTerm`, `Quantity::Product`, and `ProductChannels` with the certified decomposition
  `low + B*high - product = 0` (`x*y = ℓ + B*h`, channels of weights `B^0` and `B^1`). The
  `mul`/`umulh` (and x86 `mul`/`mulx`) pairing is established from the decoded SSA operands
  (same versioned source pair, distinct destination pair), never from the mnemonic alone; an
  unpaired, ambiguous, or non-64x64 pair is a typed refusal. `compose_body` composes the
  decomposition with the consuming carry equations by exact elimination, protecting the product
  atom, so the relation stays linear in `x*y` and never expands the operands. `StepEquation`
  carries became optional (`adds` has no carry-in, AArch64 `adc` no carry-out) and zero registers
  are omitted from the linear form. Tests
  `a_mul_umulh_pair_yields_low_and_high_channels`,
  `the_product_is_linear_in_its_decomposition`,
  `an_unpaired_widening_multiply_is_refused`, `the_product_certificate_replays`.
  ARM `bignum_madd` still refuses, but now for a precise reason: the inner body (counter `X10`)
  composes per iteration to
  `B^2*x8@1 + x6@1 + B*x7@1 = x11@0*x12@0 + x6@0 + B*x7@0 + B^2*x8@0`, and the remaining fact
  is summing that recurrence over its own bound (T11.21.7) plus the outer register-carried
  words; `emit.rs` is wired only at that shared refusal path. `cargo test --offline` 1138
  passed / 0 failed / 7 ignored; clippy `-D warnings` clean; ledger unchanged at 253 accepted;
  all six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319,
  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206). No proof ran. Receipt:
  `research/receipts/xcii118-widening-product.md`. Inner-loop summation (T11.21.7) and
  DSFB-directed selection (T11.21.9) remain; the ARM and x86 `madd` rows stay `superseded`.

### SSA-versioned composition and a real `compose_body`

- **Every machine-state quantity is versioned, and `compose_body` composes a real decoded body
  (XCII.117 / T11.21.2, T11.21.3).** `src/tools/arith_derive.rs` gains `lift_body`, which
  assigns SSA versions on the real lifting path: a register's incoming value is `reg@0` and
  each write creates `reg@1`, `reg@2`, …; the entering carry is `c0` and each carry write
  creates `c1`, `c2`, …. Reads resolve to the version reaching them, so
  `adcs x4,x4,x8; adcs x4,x4,x9` lifts to two equations over `x4@0`, `x4@1`, `x4@2` and
  `c0`, `c1`, `c2` instead of collapsing by register name. `compose_chain` eliminates the
  interior versions exactly over `Z[B]`, and `compose_body` now returns
  `BodyComposition::Composed { relation, certificate }` for decoded `Step`s passed through the
  project's own `disasm::parse_disassembly`: the real slice yields
  `x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0`, eliminates `x4@1`, and its certificate
  replays. `lift_step` still refuses a repeated destination; composition supersedes that only
  through `compose_body`. Widening products stay `WideningProductUnchanneled`, lift errors are
  carried as `LiftRefused`, and a body with fewer than two carry-threading equations is
  `NotAChain`. Tests:
  `two_writes_to_one_register_get_distinct_versions`,
  `compose_body_returns_composed_for_two_consecutive_adcs`,
  `the_composed_body_relation_eliminates_the_intermediate_register`,
  `the_body_certificate_replays`; the `arith_derive` lib tests run 10/10 in debug and release.
  `cargo test --offline` 1135 passed / 0 failed / 7 ignored; clippy `-D warnings` clean; ledger
  unchanged at 253 accepted; all six anchors byte-identical (`fec6d538…` 376129, `74f29f03…`
  376644, `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206).
  `src/tools/emit.rs` untouched; no proof ran. Receipt:
  `research/receipts/xcii117-compose-body.md`. Three certificate layers (T11.21.4), typed
  widening products (T11.21.6) and DSFB-directed selection (T11.21.9) remain.

### Exact coefficients and a structural discharge

- **`BasePoly` coefficients are exact, and a pending discharge is a distinct type (XCII.116 /
  T11.21.1, T11.21.5).** `src/tools/arith_derive.rs` replaces `Vec<i64>` coefficients with
  `ExactInt` (sign + little-endian `u64` limbs, exact `add`/`sub`/`neg`/`mul`/`cmp`/`is_zero`
  and decimal `Display`); `BasePoly` arithmetic, `content`, `gcd`, exact division and
  `EliminationCertificate::check` use it, so `(2^32)^2 = 2^64` and `B^2 = 2^128` are exact and
  nothing wraps. `ZeroCarryWitness` now records
  `Discharge::{CheckedByKernel(CheckedTheoremId), PendingInProof(ObligationId)}` instead of a
  `kernel_checked` flag; `Established(witness)` omits `c_0` only for a witness naming a
  discharge, `Unestablished` retains it, and a hand-built `Established` is a `compile_fail`
  doctest. Tests: `the_square_of_two_to_the_thirty_two_is_exact`, `b_squared_is_two_to_the_128`,
  `the_composed_coefficient_b_minus_one_is_exact`,
  `a_polynomial_larger_than_i64_round_trips_through_the_certificate`,
  `a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness`,
  `an_established_carry_names_its_discharge_and_omits_c_0`, `unestablished_retains_c_0`; the four
  arithmetic tests run in debug and release (10/10 each). `cargo test --offline` 1131 passed /
  0 failed / 7 ignored; clippy `-D warnings` clean; ledger unchanged at 253 accepted; all six
  anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319,
  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206). `src/tools/emit.rs` untouched; no
  proof ran. Receipt: `research/receipts/xcii116-exact-poly.md`.

### Composition and multi-channel conservation

- **Two writes now compose, and the composition carries a checkable certificate (XCII.115 /
  T11.20.3, T11.20.4, T11.6.3, T11.20.6).** `src/tools/arith_derive.rs` gains an exact linear
  system over typed quantities with coefficients in `Z[B]` (`B = 2^64`):
  `BasePoly`, `Quantity`, `LinearEquation`, `compose` and `compose_steps`. Eliminating the
  intermediate `t` from `t + B*c1 = x + y + c0` and `z + B*c2 = t + w + c1` yields the boxed
  `z + B*c2 + (B-1)*c1 = x + y + w + c0`; the shared carry is not dropped, its `+B` and `-1`
  coefficients combine. Every composition returns an `EliminationCertificate` (ordered
  substituted equations, polynomial coefficient vector, eliminated quantities, result, and
  limb-base/operand-width/initial-carry side conditions) that `check()` replays from its own
  data; a changed result, multiplier, equation term or elimination set is refused.
  `MultiChannelInvariant::read_from` reads `m` and the weights from the composed relation, so
  the low/high words of a 64x64->128 accumulate are the `B^0`/`B^1` channels. Tests:
  `composing_two_writes_eliminates_the_intermediate_and_keeps_the_weighted_carry`,
  `a_certificate_replays_to_the_same_identity`, `a_tampered_certificate_is_refused`,
  `the_certificate_checks_its_side_conditions`,
  `multi_channel_reads_the_weights_from_the_composed_system`, and
  `a_widening_product_is_a_typed_refusal`. Both `bignum_madd` targets were attempted: ARM
  reaches the shared path and refuses with `WideningProductUnchanneled` (the `mul`/`umulh`
  low/high words have no channel, and the inner loop is not summed over its own bound); x86
  refuses earlier at the trimmed-constant exit offset. The rows stay `superseded`; no judge
  `OK` is claimed. All six anchors byte-identical (`fec6d538…` 376129, `74f29f03…` 376644,
  `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206).
  `cargo test --offline` 1124 passed / 0 failed; clippy `-D warnings` clean; ledger unchanged
  at 253 accepted. Receipt: `research/receipts/xcii115-composition-madd.md`.

### Type and trust-boundary fixes

- **The zero carry carries a checked witness, the adjudicator requires an exit code, and the
  trust boundary is stated (XCII.114 / T11.20.1, T11.20.2, T11.20.5).**
  `InitialCarry::ProvedZero { obligation: String }` is gone. The type is now
  `InitialCarry::Established(ZeroCarryWitness) | Unestablished`, where the witness has private
  fields and is minted only by a validator. The public path
  `ZeroCarryWitness::from_checked_verdict` requires the existing `CheckedVerdict` and the
  preamble initialisation obligation; the renderer path `from_preamble_obligation` validates the
  typed `Initialization { phase: Preamble }` establishing exactly `c_0 = 0` and records
  `is_kernel_checked() == false` (no verdict exists before the proof runs). A hand-constructed
  witness is a compile error, a wrong phase or relation is refused, `Unestablished` keeps `c_0`,
  and a validated witness omits it with all six anchors byte-identical (`fec6d538…` 376129,
  `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…`
  377206). `src/bin/adjudicate.rs` makes `--exit-code` mandatory (exit 2 when absent);
  `tools/sealed_capture.sh` copies the candidate, hashes the copy at the point it is fed to the
  kernel, records `answer_fed=… sha256=…`, and passes `--answer-digest`, so a file swapped after
  the kernel ran is refused with `AnswerDigestMismatch`. The sealed `arm.bignum_iszero` capture
  is still **ADMITTED** (`answer_sha256=63f588ae…`). The residual trust boundary is stated in
  `verdict.rs`, the adjudicator and the receipt: proof evidence and the dependency mask are
  independently validated by the kernel, while the statement and binary identity are produced in
  the candidate's process; the adjudicator is not independent logical authority. `cargo test
  --offline` 1118 passed / 0 failed; clippy clean; ledger unchanged at 253 accepted. Receipt:
  `research/receipts/xcii114-zero-witness.md`.

### Protocol and environment separation

- **Architecture-generic sealed capture and enforced admission (XCII.111 / T11.19.1, T11.19.2).**
  `tools/sealed_capture.sh` now selects `ARM_MK_EXEC_RULE` for ARM and `X86_MK_EXEC_RULE` for
  x86, defining the trimmed `<base>_tmc` (or `<base>_windows_tmc`) constant from the raw
  `<base>_mc` and loading the Windows PE `.obj`; an unsupported architecture is refused
  explicitly (no ARM fallback). New `src/bin/adjudicate.rs` is a thin wrapper around
  `tekmerion::tools::verdict::adjudicate`: after the kernel returns, the script hands the
  transcript, answer bytes, specification-derived statement digest and independent artifact
  digest to the adjudicator and exits non-zero on a `Rejection`, so a zero kernel exit is no
  longer an admission. `research/axis-a/expected-statements.csv` gains the six generic-anchor
  digests, all derived with `--derive-expected` from the specification. All six anchors
  (`arm.bignum_add`, `arm.bignum_sub`, `x86.bignum_add`, `x86.bignum_sub`, and the two
  `_WINDOWS_CORRECT` tasks) are sealed-replayed and admitted with `status=checked`, mask
  `[1,2,3]`, hyp=0, frees=0 and the committed object digest. A flipped expected statement
  digest is refused with `ConclusionMismatch` (script rc 5). This is a contamination guard, not
  isolation (T11.19.3 open), and the candidate is the emitter's answer, not synthesis. Ledger
  unchanged at 253 accepted; no emitter or proof bytes change. Receipt:
  `research/receipts/xcii111-sealed-portability.md`.

- **Sealed synthesis environment and a hardened withholding validator (XCII.110 / T11.18.1,
  T11.18.3).** New `tools/sealed_capture.sh` builds an environment that does not read the
  target's upstream proof: the machine code is defined with `define_from_elf` from the
  object's `.text`, the goal comes from the benchmark specification text, the expected
  conclusion digest comes from `research/axis-a/expected-statements.csv`, and the approved X25
  prelude is named explicitly and digested. It refuses when the upstream proof is reachable
  on the load path. A sealed run of `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` with the
  XCII.105 emitter answer reaches `status=checked`, mask `[1,2,3]`, hyp=0, frees=0, and the
  same object digest; the specification-derived conclusion digest `dc7e912a…` equals the
  genuine proof's. `tools/evidence_dimensions.py` now enforces every withholding-protocol
  field and recomputes the receipt digest (`--check-withholding`), with three tests in
  `tests/withholding_protocol.rs`. No independent-synthesis claim is made, no real withholding
  record exists (`records: {}`), the ledger is unchanged at 253 accepted, and no proof bytes
  change. Receipt: `research/receipts/xcii110-sealed-synthesis.md`.

### Deriving the mathematics

- **The derived recurrence is now a correct inference step (XCII.109 / T11.17.1, T11.17.3, T11.17.4).**
  `src/tools/arith_derive.rs` no longer reduces several carry-threading writers to the first: a
  body whose carry writers have more than one distinct destination is refused with
  `LiftRefusal::AmbiguousCarryWriter`, and same-destination writers take the last (reaching)
  definition. The telescoped relation keeps the initial boundary: `InitialCarry::{Zero,
  Unestablished}` and `sum_with_initial` retain `c_0` unless an establishment says it is zero, so
  the anchors' `c_0 = 0` path is byte-identical while an unproved initial carry is no longer
  assumed away. A borrow mask is recognised from destination/source operand equality (after
  normalisation) and a reaching definition, not from the mnemonic metadata, so `sbb rax,rbx` is
  an ordinary subtraction and `sbb rax,rax` is still `MaskThenNegate`. Three new assertions fail
  on the committed slice and pass after; all six anchors are byte-identical (`fec6d538…` 376129,
  `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…`
  377206); `cargo test --offline` green; clippy clean; ledger unchanged at 253 accepted. The
  recurrence still has no independent derivation certificate (T11.17.5) and the operand→array
  link is still caller-supplied (T11.17.2). Receipt:
  `research/receipts/xcii109-derive-correctness.md`.

- **Repeated destinations are refused and the initial carry must be proved (XCII.112 /
  T11.19.4, T11.19.5).** This supersedes the XCII.109 "same-destination writers take the
  last" rule. Two carry-threading steps writing the same destination (e.g.
  `adcs x4,x4,x8; adcs x4,x4,x9`) are now `LiftRefusal::RepeatedDestination { register,
  writers }` instead of silently keeping the last equation; the borrow-mask materialisation
  (`sbb r,r`) is excluded from the recurrence writers because it is the carry encoding, so
  `sbb rax,rcx; sbb rax,rax` still lifts. `InitialCarry::Zero` is removed: the type is now
  `ProvedZero { obligation }` (zero only with a named obligation) or `Unestablished`, and the
  silent zero defaults on `sum`/`sum_word`/`sum_with` are gone. The three arithmetic
  renderers pass `ProvedZero { obligation: "initialization/preamble" }`, naming the preamble
  initialisation obligation the close discharges. New assertions fail on the committed
  baseline (which returned one equation and dropped `c_0`) and pass after; all six anchors are
  byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…`
  376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `cargo test --offline` green; clippy
  clean; ledger unchanged at 253 accepted. Full composition into versioned intermediates
  (T11.17.4 option (a), the shape `madd` needs) and the recurrence certificate (T11.17.5)
  remain open, as does the operand→array link (T11.17.2). Receipt:
  `research/receipts/xcii112-derive-composition.md`.

- **The conservation invariant is derived, not formatted (XCII.107 / T11.6.1, T11.6.2, T11.5.2).**
  New `src/tools/arith_derive.rs` lifts the decoded per-iteration step (`adcs`/`sbcs`,
  `adc`/`sbb`) into a typed `StepEquation`, weights it by `B^j`, sums over `j < i`,
  telescopes the carry to `B^i c_i` with `c_0 = 0`, and returns a typed `InvariantTerm`
  (sums, `B`-powers, `lowdigits`, `bignum_from_memory`, `bitval`). One renderer turns it into
  HOL text. All nine fixed conservation strings in `arith_close_arm`, `arith_close_x86`
  and `arith_close_x86_sub` are replaced; the old text lives only in the tests. The
  orientation comes from the decoded `Form` and the carry value from `CarryEncoding`
  (ARM `SBCS` inverted, x86 mask-then-negate), not from an `if sub` branch. All six anchors
  are byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319,
  `674d3ed9…` 376452, `9e5fe2d5…` 373177, `035e1634…` 377206); `cargo test --offline`
  green; clippy clean. The operand-to-array map and the clamp/frame hypotheses remain
  templates (stated in the receipt). Receipt:
  `research/receipts/xcii107-derived-invariant.md`.

### Structural analysis

- **CFG-derived loop regions; the six anchors are unchanged (XCII.106 / T11.4.1, T11.4.2).**
  New `src/tools/cfg.rs` builds leaders, basic blocks, edges, reachability, back edges, loop
  bodies, exits and entries from the decoded slice alone. A back edge is now an address-backward
  branch that lies on a cycle, not merely a lower address: x86 subtraction's second arm jumps
  back to the shared fill, but the fill cannot reach that arm, so the edge is a `LoopEntry`.
  The shared fill at `0x56` is one region with one latch (`0x60`) and two entries (`0x4e`
  fallthrough, `0x9a` entry); the real decode has **5 loops**, not the 6 flat phase contracts.
  `collect_phases`, `phase_is_nested`, `detect_nested` and `select_principal` are CFG-derived;
  the interval overlap test and the "final non-padding phase" preference are deleted. The
  principal is chosen by the arithmetic-chain anchor (a store of a register defined by
  add/sub/carry in the contract), then dataflow, span and latch. All six anchors are
  byte-identical (`fec6d538…` 376129, `74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…`
  376452, `9e5fe2d5…` 373177, `035e1634…` 377206); ten more accepted families were spot-checked
  unchanged. Tests 1088 passed / 0 failed; clippy clean; ledger unchanged at 253 accepted.
  Receipt: `research/receipts/xcii106-cfg-regions.md`.
- **x86-subtraction merged-fill special case: NOT deleted (XCII.106 / T11.4.3).** The CFG
  expresses the control flow, but no shared renderer consumes it: `arith_close_x86` refuses
  subtraction, `arith_close_arm` is positional and ARM-only, the fill is entry-dependent and
  writes the live borrow mask (`B-1`) rather than zero. The missing piece is a per-entry phase
  contract (bound, stored value, carry encoding, induction), which is T11.5/T11.6 work.
  `arith_close_x86_sub` remains at 688 lines; T11.5.3 stays open.

### Trusted live adjudication

- **Stamp3 live capture, `frees` gate, producer-computed object digest (XCII.105 / T11.2.1,
  T11.2.2, T11.3.1–T11.3.3, T11.15.3).** `tools/residual_capture.sh` now loads the genuine
  XCII.34 prelude (`x25_prelude_<arch>` + `x25_defs`, real library proofs) in the
  `.bench/hol-light-stamp3` kernel, so the per-theorem `stamp_of th` mask is `[1,2,3]`; the
  benchmark `retrieve-problem` setup (with `CHEAT_TAC` placeholders) is no longer used. The
  producer hashes the ELF named by the task's `define_assert_from_elf` call inside the capture
  process, and `ExpectedTheorem` carries only the expected binding; `adjudicate` refuses a
  differing digest (`ObjectMismatch`) and now refuses `frees != 0` (`FreeVariables`). The live
  task `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` reached `CheckedVerdict` with
  `axiom_mask=[1,2,3]`, `hyp=0`, `frees=0`, object digest `ce3b7bcf…`; the four answer anchors
  and the two Windows SHAs are unchanged and the ledger is unchanged at 253 accepted. Trust
  boundary: proof evidence and dependencies are kernel-validated; statement and binary identity
  remain validation-by-the-candidate until T11.2.3. Receipt:
  `research/receipts/xcii105-live-adjudication.md`.

### Evidence and release engineering

- **Evidence schema corrected (XCII.104 / T11.16).** Independent construction is now a
  verified target-proof **withholding** protocol (`research/protocols/withholding.json`), not an
  identical answer digest and not `construction = generated`. The 44 disclosed
  `transplanted:*` accepted rows are `independently_constructed = no`; the 209 generated rows
  remain `unknown` because no withholding run exists. Admission is typed by a computed
  `evidence_key` over `{artifact, statement, certificate, semantics, dependencies}` (any
  `unknown` component makes the key unavailable; components also in
  `research/axis-a/evidence-keys.csv`), and requires matching keys rather than matching task
  names. `research/axis-a/current-emission.csv` is revision-bound to `compiler_revision`,
  `emitter_sha256` and `emitter_bytes_sha256`, and records `emission_path` per row (`standard`
  249, `inlined_answer` 4). A stale emitter digest makes `currently_reproducible = unknown`.
  `tests/admissibility_guard.rs` now checks unique task keys and exact set equality against the
  accepted ledger, not row count. Receipt: `research/receipts/xcii104-evidence-key.md`.

- **Evidence admissibility fails closed (XCII.102 / T11.1).** `tools/evidence_dimensions.py`
  now derives `currently_admissible` as a three-valued conjunction
  `valid_proof ∧ artifact_bound ∧ statement_bound ∧ dependencies_valid ∧ ¬revoked`: `yes`
  only if every conjunct is `yes`, `no` if any is `no`, else `unknown`. It no longer labels
  every row `yes` and no longer treats `construction = generated` as independent construction.
  On the 253 accepted answers: `valid_proof`, `artifact_bound`, `dependency_closed`,
  `currently_reproducible` are `yes=253`; `statement_bound` and `independently_constructed`
  are `unknown=253` (no adjudication-time conclusion digest and no independent-construction
  protocol exist yet — the required records are specified); `currently_admissible` is
  `unknown=253, yes=0`. `currently_reproducible` is backed by
  `research/axis-a/current-emission.csv`: 253/253 re-emitted and matched (249 via
  `nonregress.py --mode answer`, 4 ARM `p25519` via the XCII.30 live `inlined_answer` path).
  A corruption control flips one row to `artifact_bound=no` and `currently_admissible=no`;
  `tests/admissibility_guard.rs` fails if admissibility is `yes` without artifact binding.
  Receipt: `research/receipts/xcii102-admissibility.md`.
- **Scalability ratio corrected (XCII.102 / T11.8.2).** `xcii101-scalability-metric.md` said
  904 lines is 2.2× the 742-line ARM addition; it is `904/742 = 1.22×`. A dated correction note
  computes every family ratio (212→0.29×, 692→0.93×, 904→1.22×, Windows 85→0.11×,
  85+380=465→0.63×).
- **Five workstreams mapped (XCII.102 / T11.0.1).** `TODO.md` now carries the five-workstream
  effort split mapped to existing ids, one status line per workstream, and the rule that no new
  objective is added without naming its workstream.

### Arithmetic capability

- **Windows x64 arithmetic verified and admitted (XCII.100 / T9.3.2).** Both
  Windows ABI variants were independently reproduced on the unmodified
  evaluator: `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` (judge `OK`,
  `PROFILE … 4.434 OK`, 373177 bytes, SHA-256
  `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc`) and
  `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` (judge `OK`, `PROFILE … 3.589 OK`,
  377206 bytes, SHA-256
  `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc`); two
  emissions per task are byte-identical. Each exact answer replays one at a
  time in the genuine x86 stamp3 session with mask `[1,2,3]`, zero hypotheses,
  zero frees, registry 3 / axioms 3. Direct disassembly of the two Windows
  objects confirms the declared regions: `push rdi; push rsi` prologue, exits
  at the `pop rsi` epilogue entries (`0x74/0xb8/0xd0` add, `0x7d/0xbf` sub)
  each followed by `pop rdi; ret`, no region-executed instruction writing
  `rsp`, and `rsi` never written inside the region. Both rows are admitted to
  the Axis A ledger (provenance `mixed`, `lcs_coverage` 0.952871 / 0.957343;
  solver-free from the applied tactic; construction
  `generated:research/receipts/xcii99-windows-regions.md`). The four byte
  anchors are unchanged (`fec6d538…`, `74f29f03…`, `04a6a56e…`, `674d3ed9…`).
  Receipt: `research/receipts/xcii100-verification-windows.md`.

- **Windows x64 verification regions for generic add/sub (XCII.99 / T9.3.2).**
  `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` and
  `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` both close on the unmodified
  evaluator: judge `OK`, `PROFILE x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT
  4.394 OK` (373177 bytes, SHA-256 `9e5fe2d5…`) and `PROFILE
  x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 3.482 OK` (377206 bytes, SHA-256
  `035e1634…`); two emissions byte-identical. The region is a declared
  `shape::VerifyRegion` derived from the decoded prologue and `LoopPlan`: the
  prologue's moves establish `p=RDI,z=RSI,m=RDX,x=RCX,n=R8,y=R9` from the
  Microsoft x64 incoming registers and the `[rsp0+0x28]/[rsp0+0x30]` stack
  slots; the permitted exits are the epilogue entries (`pop rsi`) `0x74/0xb8/
  0xd0` (add) and `0x7d/0xbf` (sub), not the `ret`s; `rsp_constant=true` over
  `0x18..0xd0` / `0x18..0xbf`; the prologue's `push rdi; push rsi` is checked
  to cancel against the epilogue's `pop rsi; pop rdi`. Both tasks reuse the
  existing `arith_close_x86`/`_sub` body; `emit.rs` grows by 85 added lines
  (0.115 of the 742 addition lines), with the 380-line region declaration in
  `shape.rs`. The four anchors are unchanged (`fec6d538…`, `74f29f03…`,
  `04a6a56e…`, `674d3ed9…`). Receipt:
  `research/receipts/xcii99-windows-regions.md`.

- **x86 generic subtraction verified and admitted (XCII.98 / T9.3.1).** The
  XCII.97 `x86.bignum_sub.BIGNUM_SUB_CORRECT` close was independently
  reproduced on the unmodified evaluator: judge `OK`,
  `PROFILE x86.bignum_sub.BIGNUM_SUB_CORRECT 2.926 OK`, answer 376452 bytes,
  SHA-256 `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355`
  (two emissions byte-identical). The exact bytes replay in the genuine x86
  stamp3 session with mask `[1,2,3]`, zero hypotheses, zero frees, registry 3 /
  axioms 3. `tools/single_limb_check.ml` re-run: all 16 theorems `hyps=0`
  (including `SINGLE_LIMB_SUB_MASK`/`SINGLE_LIMB_SUB_MASK_NEGATE`),
  `===SINGLE_LIMB_OK===`. The four anchors are unchanged (`arm.bignum_add`
  `fec6d538…`, `arm.bignum_sub` `74f29f03…`, `x86.bignum_add` `04a6a56e…`,
  `x86.bignum_sub` `674d3ed9…`). The row is admitted: solver-free (verified
  from the applied tactic), provenance `mixed` (`lcs_coverage` 0.970266),
  construction `generated`, bound to `bignum_sub.o` (`183ac771…`). Ledger
  **251/898**; evidence dimensions **251** rows, `artifact_bound=yes`. Receipt:
  `research/receipts/xcii98-verification-x86-sub.md`.

- **x86 generic subtraction close (XCII.97 / T9.3.1, T10.1.6).**
  `x86.bignum_sub.BIGNUM_SUB_CORRECT` is accepted by the unmodified evaluator:
  judge `OK`, `PROFILE x86.bignum_sub.BIGNUM_SUB_CORRECT 2.880 OK`, answer
  376452 bytes, SHA-256
  `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` (two
  emissions byte-identical). The six-phase merged-fill plan is handled by
  `arith_close_x86_sub`: the five real loops are recovered from the plan by load
  count and counter (not fixed indices), the borrow is the typed
  `CarryEncoding::MaskThenNegate` (`sbb rax,rax`; kernel lemmas
  `SINGLE_LIMB_SUB_MASK`/`_MASK_NEGATE`, `hyps=0`), the shared fill writes a
  surviving borrow as `B - 1` rather than zero, and both exits `0x65`/`0xa5` are
  covered. The renderer shares the addition close's preamble (extracted
  `x86_arith_preamble`) and its plan/branch/pointer-difference derivation; the
  body remains x86-specific, so T9.3.1's "shared IR" criterion stays `[~]`. The
  ARM anchors are unchanged (`fec6d538…`, `74f29f03…`) and x86 add is unchanged
  (`04a6a56e…`). `emit.rs` diff (patience): 805 insertions / 53 deletions; this
  exceeds the 300-line target because the sub body is genuinely distinct (a
  shared mask-fill loop entered from two exits) and the two branch arms are
  rendered explicitly. Receipt: `research/receipts/xcii97-x86-sub-close.md`.

- **x86 generic addition verified and admitted (XCII.96 / T9.3.1).** The XCII.95
  `x86.bignum_add.BIGNUM_ADD_CORRECT` close was independently reproduced: the
  unmodified evaluator returns judge `OK` and
  `PROFILE x86.bignum_add.BIGNUM_ADD_CORRECT 3.722 OK` on the fresh 372319-byte
  answer (SHA-256 `04a6a56e…`), and that exact answer replays in the genuine x86
  stamp3 session with axiom mask `[1,2,3]`, zero hypotheses/frees and registry 3 /
  axioms 3. The row is admitted to the Axis A ledger as `official_accepted`
  (`x86`/`add`, solver-free, provenance `mixed` at measured `lcs_coverage`
  0.968780, construction `generated:research/receipts/xcii95-x86-arith-close.md`),
  taking the ledger to **250 / 898**. `x86.bignum_sub` remains open at
  `arith_b_coefficient`. Receipt:
  `research/receipts/xcii96-verification-x86-add.md`.

- **x86 generic addition close; x86 subtraction still open (XCII.95 / T9.3.1 partial).**
  `x86.bignum_add.BIGNUM_ADD_CORRECT` is accepted by the unmodified evaluator
  (`PROFILE x86.bignum_add.BIGNUM_ADD_CORRECT 3.698 OK`, judge `OK`) by a plan-derived
  `arith_close_x86`: the five phases, the clamp split, the loop landings, the three exit PCs
  (`0x5c/0x9e/0xb4`), the counter roles and the return register are all read from
  `shape::LoopPlan` and the decoded steps; the x86-specific parts are `X86_SIM_TAC`,
  `ENSURES_WHILE_PUP_TAC` with `read ZF s <=> i = k`, and the `RAX` carry materialisation.
  `x86.bignum_sub.BIGNUM_SUB_CORRECT` remains open: it decodes six phases with `principal=5`
  (the merged pad loop) and a `sbb rax,rax` all-ones borrow mask, so `lower_arith_close`
  refuses at `arith_b_coefficient`; the Windows variants are untouched. `emit.rs` diff:
  692 insertions / 0 deletions (reported honestly: this exceeds the 300-line target, because
  the ARM tactic body is not byte-compatible with the x86 PUP/`RAX` control flow). The ARM
  anchors are unchanged (`fec6d538…`, `74f29f03…`). Receipt:
  `research/receipts/xcii95-x86-arith-close.md`; addition answer SHA-256
  `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479`.
- **Generic variable-length addition close (XCII.85).** `arm.bignum_add.BIGNUM_ADD_CORRECT` now emits a
  kernel-checked answer generated from the decoded plan: the principal walk is induced at `MIN(m,n)`
  (branch-resolved), the body decomposition is read from the decoded phases, and the transition lemma
  `SINGLE_LIMB_ADD_BOTH` is proved inline and instantiated. It is the first **generic variable-length**
  arithmetic close; `arm.bignum_sub` was still open at `InductiveStep(main)` at that point (closed in
  XCII.88). Receipt:
  `research/receipts/xcii85-add-close.md`; answer SHA-256
  `2dcf0d3a90bc5764be63cc7504b8d66eb2df4b59c05407b484bc17fb81c39227`.
- **Generic variable-length subtraction close through the shared machinery (XCII.88).**
  `arm.bignum_sub.BIGNUM_SUB_CORRECT` is accepted by the unmodified evaluator (`PROFILE … 2.031 OK`,
  judge `OK`) by the **same** `arith_close_arm` that closes addition, selected on the decoded
  `derive::Form`. The IR now uses the subtraction-free invariant `Z_i + B_i = A_i + B^i*beta_i`
  (`TailStep::conservation`), and `CarryEncoding` distinguishes a 0/1 borrow word from an all-ones
  borrow mask, derived from the decoded semantics. `emit.rs` diff: 212 insertions / 206 deletions
  (net +6) — a fraction (0.29) of the 742 added for addition. Addition re-verified (`PROFILE … 2.703 OK`).
  Receipt: `research/receipts/xcii88-arm-sub-close.md`; subtraction answer SHA-256
  `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9`.
- **14 kernel-checked transition theorems (XCII.84).** `tools/single_limb_check.ml` proves the addition and
  subtraction single-limb transitions in both orientations and the four operand-availability cases, plus the
  `CarryEncoding` identities: 14 theorems, every one with zero hypotheses under the three standard axioms
  (`ETA_AX`, `SELECT_AX`, `INFINITY_AX`). Receipt: `research/receipts/xcii84-single-limb.md`.
  *Correction (2026-12-05):* the script now proves **16** theorems, all `hyps=0` — XCII.97 added
  `SINGLE_LIMB_SUB_MASK` and `SINGLE_LIMB_SUB_MASK_NEGATE`, and XCII.98 re-ran and confirmed 16.

### Correctness fixes

- **Adjudication requires the expected theorem and binds the identities (XCII.93).**
  `verdict::adjudicate` now takes an `ExpectedTheorem` (exact name and SHA-256 of
  the expected conclusion) and refuses a marker-only transcript, a verdict naming
  a different theorem, a different conclusion hash, and a missing or
  non-foundational axiom mask. A checked verdict binds the theorem name, the
  conclusion hash, the emitted-answer SHA-256 (computed by the adjudicator from
  the answer bytes) and the compiled-object SHA-256 from
  `research/axis-a/artifact-bindings.csv`. `tools/w1_hol_capture.ml` emits one
  structured line read from the proved theorem object (name, conclusion hash,
  hypothesis count, free-variable count, axiom mask `[1,2,3]`). The module
  documentation and the receipt state that process-level adjudication is not
  dependency-closed theorem checking: the hash binds the printed term, not the
  spec's prose. No proof emission changed: the anchor answers remain
  `fec6d538…` (add) and `74f29f03…` (sub). Receipt:
  `research/receipts/xcii93-adjudication.md`.

- **Residual measurement: gaps break drift, closure needs a verdict, four quantities (XCII.92).**
  `residual_loop` no longer `filter_map`s unobservable attempts out of the series: every attempt
  keeps its temporal position, and `drift`/`slew` are `None` (typed absence) at the start and
  across a gap, so `[8, unobservable, 2]` can never become a single `-6`. The trust ledger resets
  its adjacent observation on a gap, so a cumulative change is not attributed to one refinement.
  `residual::parse_capture_output` now returns `Result<GoalStack, CaptureFailure>`; an empty
  block, `No subgoals`, or unparsable text is a typed failure, and `Closed` requires the
  structured `===VERDICT=== status=checked theorem=` line. Each attempt reports
  `unresolved`, `newly_discovered`, `discharged` and `total_remaining` separately; an increase
  from new obligations is `discovered`, only growth of the persisting discrepancy is `regressed`.
  No proof emission changed: the anchor answers remain `fec6d538…` (add) and `74f29f03…` (sub).
  Receipt: `research/receipts/xcii92-residual-correctness.md`.
- **Definition-tracking dependency slice (XCII.91).** `derive::arith_chain_form` no longer attributes
  a stored value to an earlier add/sub through a load or an unmodelled write. The backward slice now
  tracks definitions (canonical register plus width), terminates on a memory load or unsupported write,
  follows a read-only carry consumer to its flag definition, refuses a narrower write, and refuses a
  conditional-branch join whose fallthrough defines a needed value. The refusal reason is exposed via
  `derive::arith_chain_diagnosis`/`ChainIssue`. Eight tests in `derive::dependency_slice_tests`; the six
  required cases fail on the pre-fix slice. Both anchor emissions are byte-identical (`fec6d538…` add,
  `74f29f03…` sub). Receipt: `research/receipts/xcii91-dependency-slice.md`.
- **Structural provenance independence, graph check (XCII.94).** The lexical guard
  `tests/provenance_independence.rs` is retained, but the separation is now also enforced
  structurally. `tests/provenance_dependency.rs` parses the crate's module graph from
  `src/lib.rs`, the file-backed `mod`/`#[path]` declarations, and every `crate::…`/
  `tekmerion::…` path, then walks the transitive closure of the proof-construction roots
  (`emit`, `proof_ir`, `shift_ir`, `lowering`, `emit::shape`,
  `emit::mod_loop_templates`, `closed_loop`, `residual`, `derive`, `bin::residual_loop`).
  The real closure is 20 modules and reaches no provenance measurement. A synthetic
  `emit -> helper -> provenance` control fails a one-hop checker, so the check is not
  vacuous, and the real graph is a positive control. No `src/` change and no emitted answer
  changed. The durable crate boundary (`tekmerion-construct`, with `json`/`sha256` in a
  neutral `tekmerion-core` and the `guard`/`freeze`/`config` cycle in `tekmerion-policy`) is
  planned, not performed, in `research/receipts/xcii94-provenance-independence.md` §6;
  `T10.7.3` remains `[~]`. Receipt: `research/receipts/xcii94-provenance-independence.md`.

- **Adjudication gates `hyp = 0`; one verdict producer (XCII.101 / T10.5.1).**
  `verdict::adjudicate` now refuses a checked verdict whose proved theorem still
  carries undischarged hypotheses (`Rejection::UndischargedHypotheses`), tested by
  `a_verdict_with_hypotheses_is_refused` (the test fails when the gate is removed).
  The gate is in the single `adjudicate` function, whose only caller is
  `residual_loop`, so every path is gated. `tools/residual_capture.sh` now emits the
  structured `===VERDICT===` line by extracting the producer block from
  `tools/w1_hol_capture.ml`, so there is one producer of the line, not two. Under the
  plain kernel the extracted `axioms` is the session registry, so that driver's mask
  is the session axiom set and the adjudicator refuses it at the axiom-mask check
  (fail closed); the `hyp = 0` gate is independent of that mask caveat. Receipts:
  `research/receipts/xcii93-adjudication.md`, `research/receipts/xcii101-*.md`.

### Scalability and release engineering

- **Scalability metric recorded: rising, not falling (XCII.101 / T9.2.3).** Added
  emitter lines per newly supported family, from `git show --numstat`: ARM add 742
  (XCII.85), ARM sub 212 added / 206 removed, net +6 (XCII.88), x86 add 692 (XCII.95),
  x86 sub 904 added / 152 removed, net +752 (XCII.97), Windows add+sub 85 added / 14
  removed in `emit.rs` plus a 380-line shared `shape.rs` block (XCII.99). The number
  is rising, not falling: the ARM-sub dip was the one family that reused an existing
  renderer; x86's different flag/carry model forced a new renderer, and Windows grew
  the shared surface. Receipt: `research/receipts/xcii101-scalability-metric.md`.

- **Hermetic packaged-crate gate (XCII.101 / T10.9.1).** With no network, a clean-tree
  `cargo package --offline` produced a `.crate`; the tarball was unpacked into a
  throwaway crate under `/tmp` that depends on it by path, its library tests were run
  and the distributed binary invoked. This is the hermetic equivalent, for the current
  tree, of the crates.io install gate already exercised for the published `0.4.1` in
  XCII.83. Nothing was published. Receipt:
  `research/receipts/xcii101-packaging-gate.md`.

### Ledger

- **Ledger reconciled to 248 (XCII.85/86).** The two `bignum_madd` rows
  (`arm.bignum_madd.BIGNUM_MADD_CORRECT`, `x86.bignum_madd.BIGNUM_MADD_CORRECT`) remain `superseded` in
  `research/axis-a/coverage.csv`: the official evaluator once accepted them as disclosed ports, but the
  current tree cannot re-emit them, so they are no longer counted as accepted coverage. With the XCII.85
  generic `add` close the working accepted total is **248** (ARM 118, x86 130), with **2 superseded** and
  **648 unsupported** of **898**; coverage is **248/898 = 27.62%**. The aggregates
  (`coverage-summary.json`, `coverage-by-op.csv`, `coverage-by-family.csv`) record the same state.
  Provenance is **115 structural / 71 ported / 62 mixed** and construction **204 generated / 44
  transplanted / 0 unrecorded**.
- **Independent verifier admits the subtraction row; addition identity rebound (XCII.89).** An
  independent verification reproduced the XCII.88 subtraction close (judge `OK`, `PROFILE … 2.029 OK`),
  replayed both generic arithmetic closes in the genuine stamp3 session (mask `[1,2,3]`, 0 hypotheses,
  0 frees), and admitted `arm.bignum_sub.BIGNUM_SUB_CORRECT` (provenance `mixed`, `lcs_coverage`
  0.942679; solver-free, no CSAT/BRIDGE invocation in the applied tactic). The shared-arithmetic-close
  refactor moved the addition answer bytes from `2dcf0d3a…` (376716 B) to `fec6d538…` (376129 B); the
  change is recorded append-only as an `identity_rebinding` event in
  `research/receipts/supersession-events.json` (schema /2), and the audit and replay name the new hash.
  The ledger is now **249 accepted** (ARM 119, x86 130), **2 superseded**, **647 unsupported** of 898;
  coverage **249/898 = 27.73%**; provenance **115 structural / 71 ported / 63 mixed**; construction
  **205 generated / 44 transplanted / 0 unrecorded**. Receipt:
  `research/receipts/xcii89-verification-sub.md`.
- **Proofs bound to compiled objects (XCII.90).** `research/axis-a/artifact-bindings.csv` records, for
  each of the 249 accepted tasks, the object resolved from `.bench/problems.json` and the proof's single
  `define_assert_from_elf` directive, plus its `sha256sum`. `tools/evidence_dimensions.py` now reads that
  table and sets `artifact_bound=yes` only when the recorded hash equals the object on disk (249/249 live
  here); any mismatch is `no` with the two hashes, and a missing table row/object is `unknown` with the
  reason. `evidence-dimensions.csv` is regenerated to 249 rows and is byte-deterministic. Receipt:
  `research/receipts/xcii90-artifact-binding.md`.
- **README reconciled to the 249-row ledger (XCII.90).** The headline numbers now read 249 accepted (ARM
  119, x86 130), 2 superseded, 647 unsupported of 898, 27.73% coverage; token provenance 115/71/63 and
  construction 205/44/0; `arm.bignum_sub` is recorded as closed in XCII.88 through `arith_close_arm`,
  solver-free, admitted in XCII.89. `tests/readme_release_identity.rs` now also fails when the README's
  accepted or unsupported count disagrees with `research/axis-a/coverage.csv`, verified in both directions.

## [0.4.1] — 2026-12-04

### Correctness fixes

- **Subtraction-coefficient defect fixed.** The second operand's sign is now derived from the decoded
  `adcs`/`sbcs` (x86 `adc`/`sbc`) carry chain rather than from the parsed family: `adcs` accumulates a
  summand, `sbcs` subtracts it. A form that disagrees with its decoded chain, or whose chain is empty or
  ambiguous, is refused rather than defaulted. Implemented in `arith_b_coefficient` (`src/tools/emit.rs`);
  covered by `the_second_operand_sign_is_read_from_the_decoded_carry_chain` and
  `a_form_that_disagrees_with_its_carry_chain_is_refused` in `src/tools/emit.rs`.
- **Typed `Unobservable` residual.** An attempt whose captured transcript does not parse is recorded as
  `CapturedResidual::Unobservable(reason)` and never as a zero residual; only a parsed stack with no goals
  is `Closed`. This removes the earlier path that reported an unreadable capture as a solved residual
  (`src/bin/residual_loop.rs`); covered by `an_unparsable_capture_is_unobservable_and_not_zero`.

### Assurance

- **Provenance-independence test.** `tests/provenance_independence.rs` mechanically enforces that the
  emit, lower and assemble paths never read a provenance metric: provenance is a diagnostic record, never
  an input to proof construction. Comments are stripped before the check, so the correction record may
  discuss provenance while executable code may not consult it (`the_construction_path_does_not_read_provenance_metrics`).

### Ledger

- The two `bignum_madd` rows (`arm.bignum_madd.BIGNUM_MADD_CORRECT`,
  `x86.bignum_madd.BIGNUM_MADD_CORRECT`) are now `superseded` in `research/axis-a/coverage.csv`: the
  official evaluator once accepted them as disclosed ports, but the current tree cannot re-emit them, so
  they are no longer counted as accepted coverage. The working accepted total is therefore **247**
  (ARM 117, x86 130), with **2 superseded** and **649 unsupported** of **898**; coverage is **247/898 =
  27.51%**. The aggregates (`coverage-summary.json`, `coverage-by-op.csv`, `coverage-by-family.csv`) record
  the same state. Provenance is **114 structural / 71 ported / 62 mixed** and construction **203 generated
  / 44 transplanted / 0 unrecorded**.

### Release note

- The published **0.4.0** crate remains the earlier snapshot described in the `[0.4.0]` entry below; that
  entry is historically accurate for the published crate and is not rewritten. The published **0.4.1**
  crate is the state described by this entry. Work that landed after the 0.4.1 publish is recorded
  under `[Unreleased]` above; it is not part of the released crate.

## [0.4.0] — 2026-12-04

### Release

- Version 0.4.0. Coverage of s2n-bignum-bench v1.1 functional correctness rises from 36 to **249 / 898**
  accepted answers, every one of them replayed in a genuine pinned upstream HOL Light session with the
  axiom mask exactly `{ETA_AX, SELECT_AX, INFINITY_AX}` and zero hypotheses.
- The ledger now separates **construction** from **textual similarity**: 203 accepted answers are
  emitted by the compiler (`generated:<receipt>`) and 46 are disclosed transplants
  (`transplanted:<receipt>`); 0 are unrecorded. `research/axis-a/coverage.csv` carries both columns and
  `tests/axis_a_ledger.rs` enforces them.

### Arithmetic capability (receipts `xcii31`–`xcii52`)

- Fixed-width modular reduction by conditional subtract, ARM and x86 (8 answers).
- Byte-order conversion: from/to little- and big-endian at 4 and 6 limbs plus p521, both architectures
  (28 answers).
- Single-word functional specs: `clz`, `ctz`, `max`, `min`, `popcount`, `bytereverse`, `negmodinv`
  (14 answers).
- Fixed-width conditional negate, select and zero-test (14 answers).
- **Loop invariants**, the first variable-length capability: parity, zero/non-zero testing, bounded digit
  read, word write, limb select, copy, equality and the ordered comparisons including the Windows ABI
  entry variants (28 answers).
- Scalar Montgomery tails, modular add/sub/double/negate loops, `madd` and the small shifts were admitted
  as **disclosed ports** and are labelled as such; they do not count as autonomous synthesis.

### Proof construction (`xcii62`–`xcii77`)

- A typed residual representation with ten kinds, sparse weighted-sum telescoping, and a real-kernel
  closed loop (`src/bin/residual_loop.rs`) that captures the actual HOL goal stack and refines from it.
  Demonstrated with two consecutive refinements on `iszero` and five on `mux` (three and six
  refinement attempts respectively; receipt `xcii69-real-kernel-loop.md`).
- A typed proof-obligation IR (`src/tools/proof_ir.rs`) with ten obligation kinds and symbolic
  `PhaseSum` bounds; the shift assembly was migrated onto it with byte-identical answers and
  `emit.rs` reduced by 1,414 lines.
- Generated `shl_small` and `shr_small` proofs for ARM and x86, replacing four transplanted bodies;
  `HIGHDIGITS_STEP` and the cross-limb recombination facts are proved inline rather than assumed.
- Kernel-checked seam cancellation and tail-exhaustion lemmas for the generic arithmetic decomposition.
- A measured negative result: the shuffled-residual control shows **no** advantage for ordered residual
  information at the current candidate pool. Recorded, not hidden.

### Assurance

- `construction` distinguishes compiler-emitted from transplanted answers; the two are never merged.
- The evaluation protocol for S1–S4 is fixed before measurement (`xcii73`), including full-environment
  freezing, full-corpus S1, checked equivalence for transformed binaries, and externally induced S3.
- The audit's unsound claim that tactic expansion cannot influence a textual similarity measure was
  withdrawn with a counterexample (`xcii74`).

### Known limitations

- `arm`/`x86` generic `add` and `sub` remain unclosed: the principal loop-body induction is not yet
  emitted. Obligations, seams and tail facts exist; the body proof does not.
- `bignum_madd` (2 accepted rows) cannot be re-emitted by the current tree and is carried as a disclosed
  transplant; see `research/receipts/xcii58-madd-shifts.md`.
- Textual provenance is diagnostic only; it is not evidence of independent construction.

## [0.3.3] — 2026-11-30

### Release

- Version 0.3.3. Documentation is now thesis-first (README), and the soundness claims recorded in the
  assumption ledger, the assurance frontier and the objective register match the formal developments.
  No runtime behaviour of the arithmetic compiler or the native checker changed in this release.

### Formal foundations — abstract soundness without the blast hypothesis (`d9c593d`)

- **G1 (modelled bit-blaster) proved.** `verification/tnps/G1.lean` (3,491 lines, Lean core):
  gate/Tseitin layer, n-ary AND, equality, ripple-carry addition and two's-complement subtraction,
  each sound **and** complete at every width; term-level `blast` over all eight constructors;
  width-indexed variable naming proved injective. Axioms: `propext`, `Classical.choice`,
  `Quot.sound` only. Receipts `xi-g2-blast-fragment`, `xi-g2b-unconditional-theorem1`.
- **XI.G.2b — `Cert.theorem1` is unconditional.** `Tnps.lean` imports `G1`, instantiates
  `Cert.blast` with the concrete encoder applied to `¬P` through a satisfaction- and
  evaluation-preserving `Bridge`, and proves `Cert.blast_sound_derived`. No byte-level identity
  with `src/native/bitblast.rs` is claimed; G3 remains open.
- **G2 (LRAT grammar) P1–P4.** `verification/tnps/G2.lean` (2,462 lines, 177 theorems): decoders,
  field layer, addition/deletion records and the `record+`/final-`NL` file rule are proved sound,
  complete, injective and total. Term/certificate/DIMACS grammars and the Rust refinement remain
  open. Receipt `xi-g3-parser-lemmas`.
- **Two-step build** for the development: `lean -o G1.olean G1.lean` then
  `LEAN_PATH=. lean Tnps.lean`; `compile.log` and `verification/tnps/README.md` updated.

### Native checker — resource-bounded outcomes (`d230930`)

- **XI.F.6.** `src/native/bounded.rs` classifies every answer as `Accepted | Invalid |
  Unsupported | BudgetExhausted | IntegrityFailure | InternalFailure` over the unchanged trusted
  checker; the declared structural budget (steps, blob bytes, LRAT lines) is measured before
  checking and the limits are inclusive. 14 tests. Receipt `xi-f6-bounded-outcomes`.

### Assurance — issuance gates (`6ecbcf8`)

- **XI.H.3.** `research/issuance-gates.json` records the fifteen issuance gates G01–G15 with total
  applicability rules, evidence paths that must exist, and statuses that currently permit **no**
  issuance (G07 implementation, G08 independence, G13 preservation are unsatisfied). Guarded by
  `tests/issuance_gates.rs` (10 tests) and described in `research/15-issuance-gates.md`.

### Documentation — README rewritten; claims reconciled

- The README is now organised around the thesis (construction, verification, continuity) rather than
  release history; every figure names its comparator and receipt.
- Stale claims corrected where the formal work moved: assumption A5
  (`research/assumptions.json`), the assurance frontier table (`research/07-ASSURANCE-FRONTIER.md`)
  and objective 12 (`research/09-TQL1-OBJECTIVES.md`) now say G1 is proved for the model and G2 is
  partial, instead of treating the blast lemma as an unproved hypothesis.

### Axis A — first official s2n-bignum-bench result: 36/898 (`503f558`)

- Official evaluator, v1.1 corpus, scaffold `e1c88a2`: **36/898 FC = 4.009 % Pass@1**, all `OK`
  (18/463 ARM, 18/435 x86); 862 unsupported, reported. Published baselines: 0/864 original, 5 FC on
  v1.1. In-sample supported surface, not held-out; official run used the upstream simulation backend
  (the default calls `inference_count`, absent upstream) and the benchmark's `cadical` for part of the
  surface. No p384/p521 crash on this route. Receipt `xliii-axis-a`.

### 0.3.2 — borrow certificate shipped; sub 683,597 (0.5327× human) (`426f5a3`)

- `BRIDGE_BORROW_FLAG_TAC` ships: characterisation **4,050** vs 241,546 (`DECARRY`) / 258,897
  (previous generated) / 293,158 (human). Sub task-only **683,597**, **0.5327× human**, **0.6894×
  human-on-Tek**. Provenance: four Tekmerion lemmas, general and chain-length independent, **7,695** in
  L7; `task + lemma = 691,292` (0.5387×). Explicit `LEVER` events for every declared lever; a phase
  run fails on an undeclared skip. Add/neg unchanged. In-sample on one routine. Receipts `xxxix`, `xl`,
  `xli`.

### Post-0.3.1 — two-sided borrow certificate shipped (`3169aba`)

- `BRIDGE_BORROW_FLAG_TAC` (bridge §9d) replaces the 241,546-inference `DECARRY` characterisation
  with **4,050**, using `SUB_CHAIN_FLAG` / `SUB_FLAG_ARITH` as kernel lemmas and discovering the
  chain, weight and bound. `sub_p25519` task-only **938,444 → 683,597** (**0.5327× human**, **0.6894×
  human-on-Tek**), `STATEMENT_OK`, three plain runs and matched identical; `LEVER borrow fired=1`.
  `add`/`neg` unchanged, with recorded shape blockers (add needs a direct close; neg's zero test is an
  OR reduction). Receipt `xl-borrow-certificate-shipped`.

### XXXVII — `arm/sub_p25519` beaten (matched-session, in-sample): 938,444 task-only (`748232d`)

- **Early borrow characterisation** (`carry_s8 ⇔ m < n`, after step 8, substituted) plus a **generic
  direct-residue close** that discovers the base, limb count, `k`, mask, `δ` and residue from the goal
  and modulus theorem. `sub_p25519` drops from 4,138,534 strict / 2,641,937 task-only to
  **2,435,041 / 938,444 (0.731346× human, 344,730 fewer)**, `STATEMENT_OK`, three identical plain
  runs, measured matched session. `add` and `neg` unchanged. Other sub shapes fall back. Receipt
  `xxxvii-direct-residue`.
- **This is an in-sample result on one routine.** The recogniser handles the p25519 mask layout only;
  `p256`, `p256k1`, `p384`, `p521`, `sm2` fall back. The residue close calls the same decision
  procedures as the human proof, so the margin is the state engine with arithmetic at parity, not
  arithmetic superiority. Held-out generalisation is `SUB.1d` under a freeze sealed before the
  recogniser is touched.
- **Same-engine measurement (`xxxviii-sub2x2`).** Generated **938,444** vs human **991,532** on the
  Tekmerion engine (**53,088 fewer, 0.946459×**); the state engine improves the human body by 291,642
  (22.73 %). Structural superiority on this body; the borrow characterisation is still the human's
  method on a smaller accumulator set, and the residue close is +4,179 vs the human `D` block. It is
  not yet a cheaper decision procedure.

### XXXIV.3 — controlled 2×2: the win is state-engine-dominant (`f861b7d`)

- Filled the missing cell: the human proof on Tekmerion's simulator. `neg` **human 562,053 vs generated
  688,058 (1.224×)**; `add` **human 1,576,920 vs generated 1,844,583 (1.170×)**. The state engine
  improves the human proof by **−159,420 (−22.10 %)** on neg and **−271,574 (−14.69 %)** on add. The
  0.3.0 matched-session victory is therefore a whole-system, state-engine-dominant victory; the
  generated arithmetic still trails Harrison's by 126,005 (neg) / 267,663 (add) on the same engine.
  Receipt `xxxiv-2x2`, JSON `xxxiv-2x2.json`.

### XXXIII — first measured matched-session wins (`a833e2f`)

- The chain-aggregate theorem is now **shared** instead of rebuilt per branch (5 → 2 constructions on
  neg; add −272,869, sub −453,912, neg −36,639 inferences), and the straight-line liveness guard no
  longer rejects the routine's trailing `ret` (restoring add −135,008, sub −120,441, neg −54,727).
  **Matched-session (L7 1,496,597): add 1,844,583 (0.99788× human), sub 2,641,937 (2.05891×),
  neg 688,058 (0.95369×).** Neg and add are the first **measured** matched-session wins (by 33,415 and
  3,911). Strict totals 3,341,180 / 4,138,534 / 2,184,655; cumulative since IX.89 −52.76 %.
  Receipt `xxxiii-win`.

### XXXI.A/E — static liveness (`d680aaa`)

- A static read/write/last-use analysis over the decoded instruction sequence (computed once per proof)
  drops assumptions after their last use, in a Tekmerion-owned tactic. **add 3,749,057 → 3,614,049,
  sub 4,712,887 → 4,592,446, neg 2,276,021 → 2,221,294.** Matched-session (derived, L7 1,496,597):
  2,117,452 (1.145× human) / 3,095,849 (2.412×) / **724,697 (1.0045×)**. The pre-registered neg target
  (< 721,473) was **missed by 3,224** — a conservative-liveness floor, recorded as a miss.

### IX.104 — one-shot MAYCHANGE frame proof (`b1e7d8d`)

- A Tekmerion-owned replacement canonicalises the incoming frame once and merges by component
  membership instead of re-canonicalising the whole prefix per write. **sim add 743,177 → 637,768,
  sub 630,423 → 546,616, neg 493,972 → 414,793; totals 3,749,057 (2.03× human) / 4,712,887 (3.67×)
  / 2,276,021 (3.15×).** Hypothesis/frame terms byte-identical; statement OK; baseline untouched.

### IX.103 — Tekmerion-owned supersede state update (`7546ac2`)

- A Tekmerion-owned inlined tactic skips carrying facts about components a step overwrites (they are
  superseded anyway). The shared s2n-bignum framework is **untouched** (files diff identical), and the
  final hypothesis sets are byte-identical. **sim add 787,891 → 743,177, sub 674,249 → 630,423, neg
  528,862 → 493,972; totals 3,840,774 (2.08× human) / 4,787,318 (3.73×) / 2,345,824 (3.25×).**

### IX.102 — canonical zero selector before the split (`53c964d`)

- `val (word_sub x (word 0)) = 0`, `word_join` zero tests and `bignum_of_wordlist = 0` are rewritten
  to per-limb zero tests **before** the first splitter, via `VAL_EQ_0`/`WORD_SUB_EQ_0`/`WORD_OR_EQ_0`/
  `BIGNUM_OF_WORDLIST_EQ_0`. **neg branches 10 → 2, totals 2,728,198 → 2,380,714 (−12.7 %; 3.30×
  human), close 2,057 → 1,348, and `extra_eqs` (the impossible `val + 2^64 = 0`) is gone.** add/sub
  unchanged (no selector of this shape). `STATEMENT_OK`.

### IX.101 — canonical-row replay of the carry certificate (`9983f9c`)

- The carry certificate now replays a canonical form of the aggregate (built once and cached by
  conclusion) instead of `INT_ARITH` over the raw aggregate. All 13 fires converted; certificate cost
  −65.6 % / −63.5 % / −55.7 %. **add 4,060,716 → 3,885,488 (2.10× human), sub 4,907,921 →
  4,831,144 (3.77×), neg 2,745,276 → 2,728,198 (3.78×).** Fallback byte-unchanged; `STATEMENT_OK`.

### IX.100 — entry hoist above the written-value split (`876a2da`)

- The aggregate/fact hoist now runs before the entry route's conditional split; branches inherit the
  fact by `aconv`. **neg 2,848,020 → 2,745,276 (3.81× human), fact phase 243,378 → 36,321, one fact
  proof (was 14). sub 4,969,556 → 4,907,921 (3.83×). add 4,088,374 → 4,060,716 (2.20×).** The
  single-carrier gate and `band_only` remain load-bearing (relaxed gate regresses add +121,581).

### XXX.E — measured matched-session baseline (`7acf887`)

- With the support library preloaded and kernel-checked before the counter (L7 = **1,496,597**), the
  task proofs cost **add 2,591,777 (1.40× human), sub 3,472,959 (2.71×), neg 1,351,423 (1.87×)**.
  `L7 + matched = strict` exactly on all three; every run `STATEMENT_OK`; a no-library control fails
  to build, so the task genuinely depends on the preloaded library.

### XXX.A — carry-cert bound arithmetic fixed (`90c7090`)

- The numeric bound layer now takes the tighter lower bound, requires exact integrality, and uses the
  rational endpoint rules (`x<q ⟹ x ≤ ceil(q)−1`, etc.). Exhaustive tests: 272 `bound_core` cases,
  289 join pairs, 22 `hi`/`lo` cases, five rule checks (34/34), mutation-proven (reverting each defect
  yields 3/8/6 failures). Totals unchanged; `STATEMENT_OK`.

### XXVIII.A — statement and axiom check in every run (`3dda1ad`)

- Every measurement run now checks `aconv (concl th) stmt`, `hyp th = []` and `axioms()` and writes a
  `STATEMENT_OK`/`STATEMENT_FAIL` sidecar; a run without `STATEMENT_OK` exits non-zero. add/sub/neg
  all report `aconv=1 hyps=0 axioms=3` (`INFINITY_AX`, `SELECT_AX`, `ETA_AX`), totals unchanged, and
  a mutated-statement negative control fails as intended. No ratio is published without it.

### IX.92–IX.95 — close certificates (`8576feb`)

- **Slim close** (`ix92`): try the close without direct bounds, full-set fallback.
  add 5,268,391 → 5,139,300; sub 8,217,594 → 7,985,276; neg 5,683,733 → 5,469,909.
- **Propositional/range refutation** (`ix93`, `ix94`): a branch carrying `P` and `~Q` (AC-equivalent
  conjunctions) closes in **108** inferences; `0 <= a` with `a + k = 0` in **170**. neg 5,469,909 →
  5,289,824. Phase markers now bracket the whole close (`close-enter`/`close-exit`).
- **Literal/AC complements and linear-identity certificate** (`ix95`): literal `P`/`~P` closes in
  **15**; polynomial-AC in **113**; the branch whose goal is a linear combination of two antecedents
  in **1,235**. **neg 5,289,824 → 4,121,086 (−22.1 %; 5.71× human), close 1,170,099 → 2,057.**
  add 5,139,300 → 4,926,695 (2.67×).
- **Order-antisymmetry and mask identity** (`ix96`): a two-premise Farkas `λ=(1,1)` refutation
  (`a≤b`, `b<a`) closes in **40** (ordinary) / **84** (negated); a mask-substitution identity search
  closes two more. **sub 7,985,276 → 6,646,550 (−16.8 %; 5.18× human), close 2,554,010 → 1,217,732.**
- **Sparse Farkas certificate** (`ix97`): supports ≤ 3, derived-rule proof (`INT_LE_MUL`/`INT_LE_ADD`/
  `INT_LET_ANTISYM`), no `INT_ARITH` of the goal, search costs 0 kernel inferences on no-match. Fired
  on 11 branches: 100–110K → 6.7K and 56–110K → 4.6–8.2K. **add 4,926,695 → 4,396,406 (−10.8 %;
  2.38× human), close 786,931 → 259,274. sub 6,646,550 → 6,259,618 (−5.8 %; 4.88×), close
  1,217,732 → 831,616.** neg unchanged at 4,121,086.
- **Hoisted aggregate fact** (`ix98`): the final-carry fact is proved **before the conditional split**
  and reused by every branch (the fact needs no branch hypothesis). **neg 4,121,086 → 2,941,309
  (−28.6 %; 4.08× human), fact phase 1,511,696 → 336,655, zero per-branch fact proofs. add
  4,396,406 → 4,310,114 (2.33×); sub 6,259,618 → 5,795,082 (4.52×).**
- **Generic carry-bound certificate** (`ix99`): from `S + N − B^n·c = p` and the bounds, `c = 0`,
  width-independent, `B`/`n` derived from the coefficient multiset. Fires 8/4/4, zero fallback.
  **add 4,310,114 → 4,088,374 (2.21×), facts 613,764 → 392,024; sub 5,795,082 → 4,969,556 (3.87×),
  facts 1,252,636 → 427,110; neg 2,941,309 → 2,848,020 (3.95×), facts 336,655 → 243,366.**
- Not established: `equals_thm`/`axioms()` re-checked in-run (no offline harness yet),
  matched-session accounting, timing medians.

### XXIII.B1 — per-carrier aggregate premise fast path (`ix91`, `cdd673f`)

- `bridge_aggregate_facts` now tries only the aggregate(s) that mention a carrier before
  falling back to the full list. Strict self-contained totals: `add` 5,745,767 →
  **5,268,391** (−477,376, the IX.86 inert-premise figure exactly; 2.85× human), `sub`
  9,029,510 → **8,217,594** (−811,916; 6.40×), `neg` unchanged at 5,683,733 (7.88×; one
  aggregate, so the selection is structurally a no-op). `plain == phase` with `diff 0`;
  every phase except the aggregate-fact phase is bit-identical.
- Fixtures re-recorded deliberately: 27 answers, `curve_check_bridge.txt` (line numbers
  only), `BRIDGE_DIGEST` (`895a5105…`), the instrument sha and the four inline-answer digests.
- Not established: `equals_thm` re-check, matched-session accounting, timing medians.

### XXV.E — silent-acceptance mutation operator (`a62b3c4`)

- A second mutation operator (`accept`, replacing a refusal with `Ok(Default::default())`)
  measures whether tests **assert** a refusal rather than merely reach it: 61/61 valid
  mutants killed; 40 sites are invalid because their `Ok` payload has no `Default`.
  Reachability stays 101/101. The accept score is not yet wired into CI.

## [0.2.0] — 2026-11-26

The first release in which the arithmetic reasoning is Tekmerion's own.

### Solver-free machine-code proofs

- **ARM Curve25519 add, sub and neg close with no SAT solver** (`ix82`, `ix83`;
  reconciled and re-measured in `ix86`). `add`: 5,745,767 primitive inferences
  against 111,523,776 on the sliced SAT route (19.41× fewer) and 1,848,494 for the
  human proof body (3.11×). `sub`: 9,029,510 vs 87,971,295 (9.7×). `neg`:
  5,683,733 vs 33,910,447 (6.0×). Zero solver invocations, verified with a failing
  `cadical` shim on `PATH` and an absent marker file. (The pre-IX.83 tree measured
  5,233,638 / 2.83× for `add`; `ix86` reconciles the two figures and the reason for
  the difference.)
- The mechanism constructs the **chain aggregate as a weighted sum**
  (`Σ 2^(64i)·eqᵢ`) instead of recovering it after variable elimination, with the
  weights read from the proof rather than hard-coded.
- Controls: removing the aggregates makes the close fail; `equals_thm` against the
  SAT-route theorem returns true in one session, both with zero hypotheses.
- Known limits: `x86/add` exhausts memory (12.31 GB at a 12 G cap, 24.90 GB at 24 G)
  and does not close; `arm/add_p256` emits no aggregate because its accumulator
  presentation lacks disjoint carry paths.

### Proof objects

- First **export and replay** of a real HOL Light derivation by an independent Rust
  checker: `ADD_SYM`, 314 recorded nodes → 227 reachable, 13 imports, 7,039 bytes,
  ~24 ms replay. Labelled provisional: the checker is well-formed, not proved sound.
- Hostile-input refusals: truncated object, spliced object, wrong conclusion,
  unjustified import, unauthorised axiom.
- The real replay found a defect no test had: substitution pairs were applied in the
  wrong order relative to HOL Light. Fixed and regression-tested.

### Assurance

- Freeze `v6` sealed (`freeze-rust-closure-v6`, annotated, unsigned, `cb054bd`):
  72 source files, 10 runtime digests, 6 bound `TEKMERION_*` variables. Later work is
  a `v7` delta; a seal is a snapshot, not a permanent precondition.
- Identity is digests, not labels: `object_sha256`, `code_sha256`, `semantics_sha256`.
- Two comparison types: `IdentityBoundComparison` may back a claim;
  `DiagnosticComparison` prints what evidence is missing and is never a result.
- Failure taxonomy: only allow-listed mathematical failures retry; resource
  exhaustion stops rather than retrying with a larger instance.
- `tools/cap.sh` caps every heavy run (`RLIMIT_AS`, verified to bite; per-process,
  documented as such).
- Offline CI fixtures for the 27 answers, their objects and corpus entries; an
  `ocamlc` gate that fails rather than skips.

### Corrections of record

- The "10–20× slower" check-time figure was withdrawn, then the retraction was itself
  corrected: the same-obligation inference ratio is a 60.2× median.
- "27/27 upstream acceptance" was overstated: the drop-in proved a *different*
  contract. Upstream's `_SUBROUTINE_CORRECT` is now derived for all 27, whole-tree
  `make` is green, and the earlier claim is corrected in place.

## [0.1.0] — 2025-11-22

- Typed, content-addressed revocation for kernel-checked proof evidence.
- Failure-trace scaffold, self-test, and release workflow.
