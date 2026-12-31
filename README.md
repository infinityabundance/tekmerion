---
pretty_name: Tekmerion
tags:
  - formal-verification
  - theorem-proving
  - machine-code
  - rust
---

# Tekmerion

**Compile the proof. Check the evidence. Keep the assurance current.**

Tekmerion is a Rust-based research system for machine-code proof construction, independent certificate checking, and the lifecycle of formal evidence.

Its central idea is that producing a proof, deciding whether it is valid, and determining whether it still applies to an artefact are three distinct problems. They should have distinct trust boundaries.

Tekmerion constructs proofs for real arithmetic routines, exploits the structure of multi-precision arithmetic to reduce proof cost, and develops a native checking path whose soundness can itself be proved. Evidence is bound to the statements, artefacts and dependencies it concerns, so changes can invalidate precisely the assurance they affect.

[Crates.io](https://crates.io/crates/tekmerion) · [Quickstart](#quickstart) · [Results](#results) · [Trust boundary](#trust-boundary) · [Research](#research)

> **Research software.** The release described here is `0.5.7` (tag `v0.5.7`), prepared on the `staging` development branch as of 19 December 2026. Abstract certificate soundness has been proved in Lean; the three XCII.627 language divergences between the executing Rust checker and the Lean model are fixed (XCII.651), while the executable refinement remains conditional on assumptions A1–A11 and G3. No safety certification or production qualification is claimed.

The published release is `0.5.7` ([crates.io](https://crates.io/crates/tekmerion/0.5.7)). `main` holds the published history; `staging` is ahead of it.

## Why Tekmerion

A proof of program correctness is valuable only if the statement is the intended one, its derivation is sound, and its assumptions still hold for the program that actually runs.

Most proof automation focuses on the first successful derivation. Tekmerion studies the entire chain: how to construct that derivation efficiently, how to check it without trusting its producer, and how to preserve its relevance as the surrounding system changes.

Three design principles govern the work:

- **Structure before search.** Exploit carries, borrows, limb weights and modular residues before reducing an arithmetic problem to a general-purpose solver.
- **Evidence before authority.** A solver, model or optimiser may propose a proof. It must not be able to make an invalid statement admissible merely by reporting success.
- **Identity before admission.** Bind evidence to its precise subject and dependency versions. A proof about yesterday's binary is not automatically evidence about today's binary.

## Current milestone

**T11.147.2 shared deterministic semantic sampler and witness-directed quotient filtering (receipt `research/receipts/t11_147_2_shared_sampler_and_witness_filtering.md`).** A byte-identical shared sampler block (`WS_SAMPLER_STANDALONE`, 1,003 lines) now lives in both `tools/bridge_cmul.ml` (SHA-256 `f009b90d…`) and `tools/bridge_fwd_mont.ml` (SHA-256 `a8341c3c…`): exact arbitrary-precision evaluation of word operations including `word_join` and mixed-width masking, deterministic boundary/structured/seeded sampling, concrete/abstract assignment classification and bounded RREF completion. `fwd_wc_is_word_op` recognises `word_join` and `fwd_wc_sim_eval_word` uses the shared exact evaluator. CMUL quotient search now filters candidate-strategy pairs against the individual envelopes (`none: 0<=r<p`, `add: -p<=r<p`, `sub: 0<=r<2p`, `either: -p<=r<2p`) with deterministic fallback and a `TEKMERION_CMR_WITNESS=off` toggle. New selftest **89/0** (25 source + 64 kernel checks); existing selftests unchanged (79/0, 35/0, 36/0, 147/0, 448/0, 170/0). ARM P256 stayed `===CLOSED===` with 39 valid samples refuting 154/160 pairs, `candidate_attempts=2` vs `40` OFF and `failed_obligations=2` vs `52` OFF (inner 51.522 s); ARM P521 stayed `===CLOSED===` (24/188 pairs refuted, 40 vs 47 attempts, inner 65.705 s); emitted tactic hashes identical ON vs OFF. ARM TOMONT P256 remains at `FWD_SPLIT_LIMIT` (32 residual binary atoms, limit 4) with `sim valid=0 rej_bad=4 rej_partial=60` and no missing simulator operator after the `word_join`/mixed-width fix. Native refreeze `d2ce1a5a…` and ripple; coverage 292/898, strict 259 + 33.

**T11.149 typed elimination outcomes, cut reduction and dual countermodels (receipt `research/receipts/t11_149_1_typed_outcomes_cut_reduction_countermodels.md`, decision-0043 receipt `research/receipts/t11_139_official_eval/x86__bignum_cmul_p521_alt__BIGNUM_CMUL_P521_ALT_CORRECT.json`).** `tools/bridge_cmul.ml` (SHA-256 `75f25055…`) now distinguishes `CertificateFound` / `RationalInfeasible` / `Inconclusive` so established reduced rational infeasibility skips the redundant full rational solve, reduces original Chvátal–Gomory cuts through the equality basis with provenance `lambda_j = sum_i mu_i T_ij + sum_k gamma_k S_kj + nu T_nj`, extracts exact Farkas dual countermodels with lifting and independent validation, gates diagnostic-only work and amortises reduced premise bundles; new selftest 79/0 and existing selftests unchanged. ARM P256 closed in 51.278 s and x86 `cmul_p521_alt` closed in 106.173 s inner; the isolated decision-0043 official evaluator returned **OK at 51.096 s**, and the sanctioned admission path admitted the row → coverage **291 → 292/898**, strict **259 self-contained accepted + 33 pending repair**; native refreeze `9878cee5…`, ripple, rehearsals and fixtures refreshed. Open: T11.149.1 remaining controls, structured query records and premise study; T11.147.2-.5/T11.148.2 shared semantic sampling, ARM TOMONT, certified progress retention, fixed-point exchange, assurance/292 census/clean suite, 14-target readiness and retained research.

**T11.148 simpler correction ordering and exact equality elimination (receipt `research/receipts/t11_148_1_correction_ordering_and_equality_elimination.md`).** `tools/bridge_cmul.ml` (SHA-256 `791c8603…`) now tries simpler correction envelopes across all quotient candidates first (`none`, then `add`/`sub`, then `either`) with persistent per-candidate bound caches, deterministic ordering and a `TEKMERION_CMR_ORDER=legacy` comparison/fallback; exact-multiple closing preserved. ARM P256 now closes via `sum_s19` with strategy `add` (`-p <= r < p`, **2 leaf closures**), inner **68.187 s** vs legacy 131.737 s (**48.3% faster**), outer 111.552 vs 165.400 s; ARM P384/P521 and x86 P521-alt controls all closed. Also added provenance-carrying exact equality elimination in `cmr_cert_nonneg` (unit-then-small pivot basis, exact reconstruction `lambda_j = sum_i mu_i T_ij`, pre-replay check, existing rational replay/denominator clearing/HOL proof, dependent/inconsistent fallback, integer cuts kept in original semantics, bounded basis cache): new selftests 36/0 and 147/0 (137 kernel checks); 11 systems matched full-solver outcomes and reconstructed certificates kernel-checked; 40-query batch matrix rows 160→80 / cols 280→120, cache hits 39/40. Native refreeze `8a1d2f42…` and ripple; coverage 291/898, strict 258 + 33. Open: T11.148.2 remaining work (premise configs, sampling/ARM TOMONT, countermodels, progress retention, fixed-point exchange, assurance/readiness, retained research).

**T11.147 quotient success instrumentation and bound reuse (receipt `research/receipts/t11_147_1_p256_attribution_and_witness_filtering.md`).** `tools/bridge_cmul.ml` (SHA-256 `068f9e82…`) adds explicit gated success/closure instrumentation and per-goal memoisation of proved and failed quotient bound obligations (new selftest 35/0; existing selftests unchanged). The instrumentation establishes the actual ARM P256 path: branch 1 closed by quotient strategy **`either` on candidate `sum_s23`** (85.732 s of 90.653 s), branch 2 by the **exact-multiple route**; the 47 failed obligations cost only 2.614 s (23 cached). The historical T11.146.1 attribution is corrected explicitly. Bound reuse measured 1 proved + 23 cached failures on P256 and 3 + 35 on x86 `cmul_p521_alt` (both captures closed; P256 inner 138.871 s, x86 P521-alt inner 300.895 s). Witness-directed concrete sampling is still open (no shared concrete word/nonlinear sampler in the bridge). Refreeze `88271153…` and ripple; coverage remains 291/898, strict 258 + 33. Open: T11.147.2 witness-directed filtering/sampler, T11.147.3 fixed-point information exchange, T11.147.4 progress retention, T11.147.5 ARM TOMONT/shared semantics, T11.147.6 assurance/readiness/retained research.

**T11.146 ARM CMUL P256 closure and mask/feedback architecture (receipt `research/receipts/t11_146_1_arm_p256_correction.md`, decision-0043 receipt `arm__bignum_cmul_p256__BIGNUM_CMUL_P256_CORRECT.json`).** `tools/bridge_cmul.ml` (SHA-256 `a28f3b16…`) adds general kernel-certified constant-mask run decomposition (`val(x&M)=sum_i 2^s_i*((val x/2^s_i) mod 2^l_i)`, e.g. `0xFFFFFFFF00000001` reusing existing subword/ushr atoms), bounded certified bidirectional propagation `val(x)=n -> x=word(n)` simplifying dependent word expressions, and fixes two confirmed quotient-branch defects (`cmr_q_try_quotient_error`: initial sign assumptions now propagate when `extra_assumes=[]`; `try_add` preserves and supplies proved bounds), plus expanded generic quotient candidates and debug logging; decoded `carry_s17` confirmed present. New selftest 60/0; existing selftests 79/0, 170/0, 384/0, 27/0, 71/0, 62/0 unchanged. ARM CMUL P256 development capture became **kernel-closed `===CLOSED===` 0 subgoals** (141.007 s) and was admitted through the full sanctioned path with decision-0043 evaluator **OK at 110.647 s** → coverage **290 → 291/898** (`coverage.csv` `80a8a36a…`), strict **258 self-contained accepted + 33 pending repair**; ARM P384 regression unchanged. Native refreeze `8bc9b4db…`, ripple and rehearsal refresh. Open: T11.146.2 certified-progress retention, T11.146.3 forward Montgomery/shared contracts, T11.146.4 countermodels/semantics identity/repairs, T11.146.5 evaluation readiness, T11.146.6 retained research.

**T11.145 ARM CMUL transfer: two sanctioned admissions and certified compositional word normalisation (receipts `research/receipts/t11_145_2_compositional_word_normalisation.md`, `research/receipts/t11_139_official_eval/arm__bignum_cmul_p521__BIGNUM_CMUL_P521_CORRECT.json`, `research/receipts/t11_139_official_eval/arm__bignum_cmul_p384__BIGNUM_CMUL_P384_CORRECT.json`).** `arm.bignum_cmul_p521` was admitted through the full sanctioned path with an isolated decision-0043 official evaluator **OK at 40.329 s** (coverage 288→289/898). `tools/bridge_cmul.ml` (SHA-256 `4e709386…`) then gained general zero-hypothesis word lemmas, certified constant folding before residual collection, general complementary-shift reconstruction and compositional complement/XOR-AND/sub-borrow/negation/join/mixed-width rows (new selftest 62/0; existing selftests 79/0, 170/0, 384/0, 27/0, 71/0 unchanged); the ARM P384 CMUL capture became **kernel-closed `===CLOSED===` 0 subgoals** (88.481 s) and was admitted with decision-0043 evaluator **OK at 38.533 s** (coverage **289→290/898**, strict **257 self-contained accepted + 33 pending**). `arm.bignum_cmul_p256` residual reduced 16→11 atoms with the exact obstruction recorded (conditional carries, `word_ushr` values, constant-mask `word_and`). Native refreeze `84cb5500…` and full ripple; open: T11.145.3 forward Montgomery, T11.145.4 shared semantic contracts/coverage invariants, T11.145.5 countermodels/semantics identity/repairs, T11.145.6 evaluation readiness, plus retained research.

**T11.144 ARM development transfer and emitter family routing (receipt `research/receipts/t11_144_1_arm_development_baselines.md`).** Guard eligibility confirmed for the four permitted ARM development candidates (all unsupported, outside reserve/spent, no default held-out markers). A general mechanism fix in `src/tools/emit.rs` admits the shared `BIGNUM_OPS` tokens `cmul` and `tomont` in `arm_family` (new test 3/0, arm registry tests 11/0, bridge selftests unchanged), so all four now emit: `arm.bignum_cmul_p256` (route `const-mul-mod limbs=4`), `arm.bignum_cmul_p384` (`limbs=6`), `arm.bignum_cmul_p521` (`limbs=9`, capture **kernel-closed ===CLOSED=== 0 subgoals**, unsupported row, no admission bindings), and `arm.bignum_tomont_p256` (`forward-mont limbs=4`). Exact remaining obstructions recorded: `cmul_p256`/`cmul_p384` fail `CMR_REAL` residual quotient atoms (16/6) over free input limbs; `tomont_p256` hits `FWD_SPLIT_LIMIT` with 32 residual binary atoms (limit 4). Native refreeze `6e9e4289…`, release emitter `1f48f29a…` stored, ripple and checks completed. Open: T11.144.2 countermodel extraction/reuse, T11.144.3 typed semantics identity propagation and repairs, T11.144.4 final evaluation readiness, T11.144.5 retained research, plus T11.143.2/.3/.4.

**T11.143 redundant-solve elimination, semantics-allowlist wiring and 14-target preregistration (receipts `research/receipts/t11_143_1_redundant_solve_removal.md`, `t11_143_4_re_adjudicate_semantics_allowlist.md`, `t11_143_5_preregistration_preparation.md`).** All three exact certificate bridges now refuse immediately when an infeasible rational search generates no integer cuts, eliminating the mathematically identical second LP solve, and LP timing is exception-safe on every path (new selftest 71/0; existing bridge selftests 79/0, 170/0, 448/0, 69/0, 384/0, 27/0 unchanged). All four CMUL captures remain `===CLOSED===`; P521 inner **431.250 → 265.847 s** (−38.4%; solver CPU 367.165 → 202.354 s; pivots 356,872 → 186,181); p256 60.843 s, p256_alt 63.437 s, p384_alt 59.906 s. P521 remains 115.8 s over the unchanged 150 s budget, dominated by the 192 refused full-bundle queries; the next research step is exact countermodel extraction/reuse. The established T11.137.7 hash-only semantics-model allowlist is now wired into `re_adjudicate` (tests 5/0, t11_137_7 4/0, admission_lifecycle 9/0); one bounded row clears `semantics-model-missing` and stops at a downstream locked-path digest re-hash plus evaluator prerequisites. A metadata-only fixed-batch preregistration for the **14 clean-by-record** targets from T11.142.4 is prepared under `research/preregistrations/` (exact 14 ids, three development-exposed reserve targets excluded and untouched, frozen identity `0f3eed11…`, extra historical-isolation limitation, one attempt per target, publish every outcome); status **prepared, NOT authorised/executed**, stop for owner authorisation. Native refreeze `0f3eed11…` and ripple; open T11.143.2/.3/.4/.6 and T11.142.2/.3/.6/.7/.8.

**T11.142 goal-directed premise selection, corrected 17-target audit and tomont_p384 admission (receipts `research/receipts/t11_142_1_goal_directed_premise_selection.md`, `t11_142_4_protected_population_audit_17.md`, `t11_142_5_admission_and_repair.md`, `t11_142_6_validation.md`, closure `research/receipts/t11_142_closure.md`).** `cmr_q_prove_all` in `tools/bridge_cmul.ml` now performs explanation-producing goal-directed premise selection using the existing certified propagation: dependency-carrying exact bound propagation, direct kernel-checked contradiction where propagation finds one, otherwise a reduced-premise replay through the existing certificate solver, with integer-rounding explanation, equality-negation handling, `cmr_contra_ref` restoration, deterministic caps and a fail-closed full-context fallback. New selftest 27/0; existing bridge selftests 79/0, 170/0, 384/0; all four CMUL captures `===CLOSED===` under unchanged 4G/900 s caps; P521 inner capture **457.699 → 431.250 s** (−5.8%; tactic CPU 396.866 → 372.402 s; pivots 385,919 → 356,872; fallback frequency 26.7% → 9.2%; refusals unchanged). The official evaluator was not re-run because 431.25 s is far above the unchanged 150 s budget, dominated by refused speculative queries; the exact blocker is recorded. The corrected metadata-only audit of exactly the 17 held-out CMUL/TOMONT targets found **14 clean-by-record** (record-based only; continuous isolation not proven), 17 guard-refused, **3 development-exposed** active-reserve targets (`arm.bignum_tomont_p521`, `x86.bignum_cmul_p384`, `x86.bignum_cmul_p521`), 0 proof-exposed, 0 previously-evaluated; no target opened and no preregistration; reserve 31 / spent 9 preserved; stop for owner authorisation. The full sanctioned check and decision-0043 isolated official evaluator (`OK`, 50.254 s) admitted `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (fresh sealed `CheckedVerdict` hyp=0 frees=0 mask 1,2,3, self-contained; decision 0058 spent transition preserved; target never regains blind eligibility): coverage **287 → 288/898** (`coverage.csv` SHA-256 `fdc493e6…`), strict self-containment **255 self-contained accepted + 33 pending repair**. The ARM counterpart passed the fresh kernel check but the official evaluator produced an empty judge within its 120 s per-problem budget and no `OK`, so it is **not admitted**; exact blocker recorded. A sanctioned refreeze pins `research/sealed/frozen.json` to `8b3faa52…` (`verify=ok`), the ripple chain and fixtures were reconciled natively, and the full offline suite is **4809 passed / 2 failed / 9 ignored** — both failures were the freeze determinism tests immediately fixed by the refreeze and re-verified (9/0, 5/0); targeted reruns 26/0, 4/0, 12/0, 10/0, 133/0. Open: T11.142.2/.3/.6/.7/.8 (compositional Montgomery/Karatsuba, production discovery, 16 self-containment repairs and census refresh, Lean encoder theorem, retained research).

**T11.141 exact simplex zero-skipping, P521 budget, certified scalar Karatsuba routing, exposure audit and post-spend admission (receipts `research/receipts/t11_141_1_simplex_zero_skipping.md` through `t11_141_9_final_validation.md`, closure `research/receipts/t11_141_closure.md`, decisions 0058 and 0059).** The three exact certificate solvers (`cmr_cert_lp_feasible` in `tools/bridge_cmul.ml`, `fwd_cert_lp_feasible` in `tools/bridge_fwd_mont.ml`, `blc_cert_lp_feasible` in `tools/bridge.ml`) now skip exact-zero work in every dense pivot update while preserving exact tableau semantics, pivot order, Bland's rule, limits, right-hand-side handling and independent certificate replay (differential validation 384/0; selftests 79/0, 448/0, 69/0, 170/0, 48 OK; measured 1.85–1.91× on P384/P521-like systems and an honest 0.91–0.94× on dense controls; bridge SHA-256 `3bbc71e9…`, `e7bd1a5f…`, `b3f01a77…`). A native refreeze pins `research/sealed/frozen.json` to `49b48df623928d3be13b8b07e61e5e486988155690d78cb3fb5c82d245a71349` (construction closure `eab1e2a6…`; release emitters unchanged `8e1a911e…`/`bbc2eae1…`). All four CMUL captures remain `===CLOSED===` under unchanged 4G/900 s caps: `p256` 62.271 s, `p256_alt` 66.241 s, `p384_alt` 70.330 s, `p521_alt` **507.222 s** inner / 529.276 s outer (down from 757.496/776.593, −33.0%/−31.8%). The decision-0043-isolated official evaluator on the new P521 answer still judged **`TIMEOUT`** at 150.026 s (`PROFILE x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT 150.026 TIMEOUT`), so it is **not admitted** and coverage remains **287/898**. `classify_mont_karatsuba` in `src/tools/shape.rs` replaces the vector-only gate and 4/6/9-limb restriction with a certified product-reconstruction interface (scalar widening basis, sign-magnitude cross, signed differences, carries, certified vector partial basis; no routine literals); the permitted unoptimised `montmul_p256`/`montsqr_p256` targets emit sound scalar tactics (`00c743e6…`/`4789de0c…`) whose kernel captures return **`Residual`** (subgoals=1, `verified_close=false`) — no `CheckedVerdict`, with the next obstruction recorded as staged interleaved product/montreds identities. The protected-population audit is metadata-only: **0 protected-clean** in the 18 proposed, the 57-row pool and the 162-row pool (1/1/50 development-exposed, 10 proof-exposed, 9 previously-evaluated, 17/56/112 unknown), no preregistration, reserve untouched, stop for owner authorisation. `admit_candidates::policy_guard` now parses the spent manifest `spent` object and a fail-closed owner-authorised post-spend allowlist (decision 0058, `research/axis-a/post-spend-admission-allowlist.json`); `blind_attempt_guard` permanently refuses spent/preregistered/active-reserve targets, and both spent P384 TOMONT targets remain unadmitted pending their full prerequisites. Bounded status receipts record: all 14 Lean modules build core-only with G3 still open (`ProdEnc`/`Cert.blast` equivalence next); discovery/refinement machinery is not production-wired and needs a causal DSFB ablation; the 33 pending self-containment rows are 16 `repairable_pending_admission` and 17 `needs_emitter_change_and_refreeze` (strict headline 254 + 33 unchanged). The capped offline suite baseline is 4,799 passed / 12 stale failures at 12 GiB (all 12 fixed and re-verified directly: 26/0, 12/0, 133/0, 5/0, 10/0), with a clean full-suite rerun pending host memory; validation `research/receipts/t11_141_9_final_validation.md`. No admission, coverage, ledger or protected-boundary change.

**T11.140 admission, certified signed-product recovery and memory-priority consolidation (receipts `research/receipts/t11_140_candidate_and_population_audit.md`, `research/receipts/t11_140_signed_product_recovery.md`, `research/receipts/t11_140_memory_priority_consolidation.md`, decision 0057).** The sanctioned transactional admission admitted `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` (coverage **287/898**; `coverage.csv` Secure Hash Algorithm 256-bit (SHA-256) `0cbebbf2f67722227df297587e0714b644adc76f90348820b59bb0b85d37c797`; decision-0043 official-evaluator verdict `OK`). The second constant-multiply modulo (CMUL) candidate, `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT`, passed the fresh kernel check but was **not admitted**: the isolated official evaluator returned `TIMEOUT` at 150 s (judge content `TIMEOUT`; `PROFILE x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT 150.000 TIMEOUT`), an evaluator timeout rather than an answer failure with no decision-0043 `OK` receipt; no evidence was altered. Shared certified signed-product forms landed in `src/tools/arith_derive/signed_product.rs` (`ConditionalNegationForm`, `SignedDifferenceForm`, `SignedProductForm`, `KaratsubaReconstructionForm`), wired through the existing `arith_derive` normal-form and relationship-discovery architecture, with four new zero-hypothesis Higher Order Logic (HOL) Light ring lemmas in `tools/bridge_signed.ml` (17 `hyps=0`, checker `rc=0`; bridge SHA-256 `9a8eeec8a3f0994b8488cfe7a011961b3bf5d9b3e028b9b2ed102f764314a959`) and tests 9/0 plus unit 3/0; the permitted unoptimised scalar Montgomery objects are still refused with exact `montgomery-karatsuba-no-vector-product`, **0 new emitted rows** are claimed, and the 48-row estimate remains a research hypothesis. Memory-priority consolidation classified the 41 open T11.121–T11.126 items and archived 15 superseded historical tasks, retaining 5 permanent resource-safety invariants and 9 scalability items with T11.124.13 prioritised first. The evaluation-population audit found **0 candidate-clean** targets and no clean 18-target batch (the 57-row policy-eligible pool is unassessed; the illustrative batch is not preregistered), while the 31-id active sealed reserve and 9 spent ids remain untouched. A native refreeze updates `research/sealed/frozen.json` to `3be2d50367f5fd26ff5207bd4663db863c91232fe06aeb69d6b42d1ab4866a78` (construction-source closure `c673388eb3dedee1f7c52d3f5206c8964ae530b1fcc684a4ce3729a5da6bd03b`; release emitters unchanged `8e1a911e…`/`bbc2eae1…`; `freeze_sealed_engine --verify` and `frozen_artifact verify` both `ok`). The live ledger and derived reports were reconciled to **287/898** (137 structural / 78 ported / 72 mixed; 243 generated / 44 transplanted; 212 solver-free / 75 solver-assisted), committed tests and fixtures were reconciled to the live ledger (README counts, 287/254/33 status, `L_math=3.543210`, and the 254-row sampled-mutation evidence regenerated natively), and the final capped 16 GiB offline no-fail-fast suite is **581 targets, 4,801 passed, 0 failed, 9 ignored** (`cap.sh` sampled group peak 1,481,396 KiB; 65 GiB available; no cap fired). Full validation record: `research/receipts/t11_140_final_validation.md`; closure: `research/receipts/t11_140_closure.md`. A measurement-only diagnostic of the CMUL cost disparity (`research/receipts/t11_140_4_cmul_phase_costs.md`, bound source restored to `c5eb5b67…`) measured all four CMUL captures `===CLOSED===` and isolated the cause: exact linear certificate solving inside certificate replay accounts for 678.148 s of the p521_alt tactic's 679.296 s over 372 calls (per-call cost 23.12× p384_alt while call count is only 3.26×), with semantic lifting, saturation, branch count and kernel reconstruction negligible; no optimisation is claimed. Compositional integration is consolidated in `research/receipts/t11_140_6_compositional_integration.md` (shared signed-product representations through existing `arith_derive`/`normal_forms`/`relationship_discovery`, typed refinement refusal distinction, capability census 287 accepted / 611 unsupported with heuristic top leverage `bound_derivation` 46.655556 direct 606 and ranks 2–5 `relationship_discovery`/`modular_reduction`/`arithmetic_recognition`/`certificate_construction`, targeted tests 34/0 and full suite 581/4,801/0/9); all eight T11.140 items are archived in `research/todo-archive/T11.140.md`.

**T11.137 closed (receipt `research/receipts/t11_137_closure.md`, decision 0056).** All eight T11.137 items are archived with evidence: the seven-atom baseline now closes generically under the offline conflict mode (`tests/t11_137_1_seven_atom_cancellation` 3/0), the saved modular dump remains a verified PASS with generic `fwd_modular_reduce` before splits, the montmul widths 4..9 are recorded with their exact recogniser blocker and hand-guided `never_emitted` census labels, `AGENTS.md` §11 carries the Rust-only/frozen-oracle rule, and the priority order is audited. The live forward-Montgomery bridge now writes the branch case condition into every dump (`case=root|branch`, `case_conditions=<n>`, bounded `case <id> <value>` lines) with bridge selftest **448/0** and a native refreeze (`frozen.json` `535daf1b…`→`840f5b0f…`, `bridge_fwd_mont.ml` `57bbddf2…`→`c3cbbd09…`). The locked `base.ml` shared semantics loader was classified from digest-matching copies (loader directives only, zero proving constructs) and admitted by a hash-only allowlist wired into the admission path, the owner-authorised 286-task emission census was refreshed (`3d5f5a41…`→`b1bfce00…`, matches 240/46→146/140), the five drift tests pass, and the honest strict headline stays **253 self-contained accepted + 33 pending repair** at 286/898 accepted. No coverage, admission, release-emitter or protected-boundary change.

**T11.136 final review intake closed (receipt `research/receipts/t11_136_closure.md`, decision 0055).** Dev-corpus truthfulness now separates the 48/55 re-emitted rows from the seven hand-guided `never_emitted` rows (`research/dev-corpus/mont/hand-guided-rows.json`; census `rows=55 reemitted=48 drifted=0 never_emitted=7 input_drift=0 errors=0 all_rows_reemitted=false`), the attempt-2 preregistration pins all 33 fixture inputs with the historical expected hash `cfe29b83…` immutable, and the theory-exploration discovery log relabels `weighted_carry_telescope` as `generalised_from_constructed_examples` while the real branch-row corpus (17 documented programs/branch states, 5,162 rows, 5,276 instances) supports an exact structural power-of-2^64 finding logged as `discovered` (no HOL kernel theorem claimed; HOL replay is the recorded open blocker). The same intake fixed the residual-directed discovery (DSFB) lint offenders, required written reasons per refreshed fixture, audited the trust guard, renamed the metric to `private_corpus_success`, resolved the two stale construction-boundary entries, landed the decision-0036 module audit ledger, moved per-child worker memory isolation to validated cgroup v2 limits, and excluded spent reserve ids (the doctrine-laws checker now accepts archived checklist ids while refusing unknown ones). The final capped offline no-fail-fast suite is green: **577 test targets, 4,775 passed, 0 failed, 9 ignored**. No bound construction source, release binary, freeze (`535daf1b…`) or coverage/admission change (286/898); no protected target access.

**T11.139.18 shared certified arithmetic normal forms and compositional lifting (receipt `research/receipts/t11_139_shared_normal_forms.md`, decision 0054).** New `src/tools/arith_derive/normal_forms.rs` (registered and re-exported through `arith_derive`) makes certified mask meaning first-class: `w = (2^width - 1)c`, complement/neg `(2^width - 1)(1 - c)`, and each `word_and(K,w) = Kc` (or `K(1 - c)`), wired into the existing relationship layer as `MaskMeaning` with `VerificationEvidence::CertifiedMaskMeaning` and `MachineSemantics::verify_candidate` handling (with `CompositeCandidate` refusal for single-relation linearisation). It defines shared certified normal forms — `QuotientApproximation` (with optional `RadixPseudoMersenne` decomposition), `ResidualBound` + `CorrectionClass`, `ModularCongruenceForm` (`Word`/`Exact` modulus) and `ConditionalCorrectionForm` with mask binding — unified as `ArithmeticNormalForm`/`CertifiedNormalForm` and certified by one core verifier that reuses the existing exact linear-certificate and congruence machinery (`find_certificate_with_budgets`, `ExactLinearSpan`, supplied nonnegativity witnesses, bounded `NormalFormBudget`, typed `NormalFormRefusal`). Montgomery (`MontConstruction::recover_shared_normal_forms`), CMUL (bounded pseudo-Mersenne `recover_cmul_normal_forms`) and modular reduction (`BarrettCertificate::recover_shared_normal_forms`/`lift_barrett_semantics`) front ends return the same representation: Montgomery (width 5, modulus 17) and Barrett (base 64, scale 1, modulus 17, input 2703) recover identical shared records and the core verifier cross-certifies each family's forms against the other's semantics. No target/modulus/register literal appears in the generic layer. New `tests/t11_139_shared_normal_forms.rs` passes 13/0 plus 4 module unit tests; the XCII.708/713 reports were refreshed natively for the source-census move; the full no-fail-fast suite is green with **577 test results, 4,769 passed, 0 failed, 9 ignored**. No bound construction source or release binary changed; anchors are unchanged and no refreeze was needed; no coverage or admission change.

**T11.139.19 counterexample-directed conjecture refinement (receipt `research/receipts/t11_139_counterexample_refinement.md`, decision 0053).** A new production module `src/tools/arith_derive/conjecture_refinement.rs` (registered and re-exported through `arith_derive`, with adapters `MachineSemantics::refine_failed_candidate`, `CandidateDecisionRecord::refine_refused` and `DiscoveredRelationships::refine_refused_candidate`) extends the existing relationship-discovery semantics layer. Given a failed candidate and a bounded concrete counterexample, it deterministically enumerates a bounded weakening family — word congruence (`x = y (mod 2^w)` with a quotient witness), carry difference (`x - y = 2^w * c` with an existing `CarryBound` and nonnegativity witness), and conditional (`(atom = endpoint) => x = y` with bounded endpoint guards, rejecting inconsistent or unnecessary guards) — and returns the first candidate certified by the existing exact `MachineSemantics` verifier, failing closed otherwise. The simulation witness is validated and used only for ordering, pruning and refutation; every acceptance carries exact `VerificationEvidence`, so simulation stays outside trust. New `tests/t11_139_counterexample_refinement.rs` passes 12/0; the `xcii708` report and fixtures were refreshed natively; the full no-fail-fast suite is green with **576 test results, 4,752 passed, 0 failed, 9 ignored**. No bound construction source or release binary changed; anchors are unchanged and no refreeze was needed; no coverage or admission change.

**T11.139.21 capability monotonicity and cost accounting (receipt `research/receipts/t11_139_monotonicity_and_cost.md`, decision 0052).** On the current frozen engine (`535daf1b…`) a fresh controlled `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` emission (856,378 B, sha256 `542fff15…`, 0.238 s, group peak 64,832 KB) and bounded kernel capture reached `===CLOSED===` with `EMITTED_SUBGOALS=0`, problem `0624b4a7…`, inner 74.882 s / 422,320 KB, outer 98.808 s / 888,780 KB under the unchanged 16G/900 s + 16G/600 s conditions. Against the comparable T11.139.27 baseline (`ce512129…`: inner 67.430 s, 821,641 B) this is an honest +11.05% inner / +9.31% outer / +4.23% bytes cost with the same mathematical outcome. Inference cost/benefit is accounted from the T11.139.29 audit (516 callsites: 382 fixed kernel lemmas, 134 bounded runtime proofs, 0 class-C remaining, 12 replaced/guarded), historical pre-substitution inference counts, and four CMUL before/after timings (all four still `===CLOSED===`; slight increases, notably `p521_alt` +26.270 s inner; no speedup is claimed). A generation-by-generation monotonicity table (`ce512129…` → `4d3458d8…` → `1a386754…` → `09eed656…` → `ae112db0…` → `28e4800c…` → `535daf1b…`) records retained capabilities plus the new `cmul_p384_alt`/`cmul_p521_alt` closures and the current `tomont_p256` close; un-replayed rows are cited as historical evidence and no capability is lost. No coverage, admission, freeze or ledger change.

**T11.139.22 semantic coverage and capability metrics (receipt `research/receipts/t11_139_semantic_coverage_metrics.md`, decision 0051).** A new native read-only report tool `semantic_coverage_metrics` (`src/tools/semantic_coverage_metrics.rs`, `src/bin/semantic_coverage_metrics.rs`, `--root/--write/--check/--json`, every input hashed into provenance, fail-closed on missing/malformed inputs) writes deterministic `research/axis-a/semantic-coverage-metrics.{json,md}`. Reported: 286 accepted / 612 unsupported, 253 strict self-contained + 33 pending repair, generated 242 / transplanted 44, solver-free 212 / solver-assisted 74, provenance 136 structural / 72 mixed / 78 ported, 14 construction records (emitter 12 / hand-guided 1 / templated 1), 253 bound observations all checked (`nhyps=0`, `nfrees=0`, `axis_mask=[1,2,3]`), bounded instructions→relationships over the five fixed saved emitter logs (216 accumulate steps / 359 span positions = 0.601671; `mulx` verification 24/90/0 missing), residual independent atoms (6 tracked / 6 latest closed / sum 0), and computational expenditure (5 measured construction rows, 2,795 kernel sessions, 106,201.075 s; 253 observation peaks, max 1,636,632 KiB; full 286-row per-routine table in JSON). Per-routine `FWD_MISSING_EQUATION` counts are explicitly reported as `null` because they are not available from committed transcript evidence (0 occurrences in 14 scanned transcripts). New `tests/t11_139_semantic_coverage_metrics.rs` passes 3/0 and the full no-fail-fast suite passes with **575 test results, 4,740 passed, 0 failed, 9 ignored**. No coverage, admission, construction-source or frozen-boundary change; coverage remains 286/898.

**T11.139.29 domain-specific certificate substitution in the bridges (receipt `research/receipts/t11_139_certificate_substitution.md`, decision 0050).** A machine audit of 516 callsites across all `tools/bridge*.ml` classified 382 as fixed/constant kernel-lemma proofs, 134 as bounded runtime proofs, and left 0 variable/large-hypothesis general-search callsites. `tools/bridge.ml` gains a standalone abstract `blc_*` exact rational Phase-I simplex + bounded Chvátal–Gomory integer certificate block (exact denominator clearing, kernel replay through derived rules only, fail-closed assumption guard, no target/register/modulus/atom literals, no guard or cap increase) and replaces the runtime variable-hypothesis `INT_ARITH_TAC`/oracle callsites (`bridge_prove_from`, `bridge_try_value`, `bridge_carry_certificate`, the `bridge_aggregate_facts` band/fact provers, `BRIDGE_ORACLE_TAC`); `bridge_split_close` is guarded at `n <= 8`. `tools/bridge_cmul.ml` routes `cmr_forced_eqs` and the close-branch linear bridge through the existing `cmr_linear_cert_prove`; `tools/bridge_fwd_mont.ml` already used `fwd_linear_cert_prove` and is unchanged. Selftests pass at 69/0 (12 new certificate cases), 79/0, 170/0 and 445/0, and all four CMUL captures remain `===CLOSED===` under unchanged 4 GiB caps (`p256` 69.9 s, `p256_alt` 79.6 s, `p384_alt` 66.8 s, `p521_alt` 731.2 s). A native refreeze updates `research/sealed/frozen.json` `28e4800c…` → `535daf1b…`, construction closure `7c03dd79…`, `tools/bridge.ml` `d361e6a4…` (349,071 B), `tools/bridge_cmul.ml` `c5eb5b67…` (202,337 B), and the release emitters `8e1a911e…`/`bbc2eae1…`; `frozen_artifact store` populated and verified the two new emitter blobs, and the digest ripple and native live-state records were refreshed. The full no-fail-fast suite passes with **573 targets, 4,737 passed, 0 failed, 9 ignored**; the accepted-row gate re-emitted all 286 rows (`RC0=286 EMITTED=286 MATCHES_FROZEN=206 DIFFS=94 FAILED=0`), with 73 historical frozen rows differing because the inlined bridge library grew and the replaced callsites changed the emitted tactic text — the historical evidence and admitted proof artifacts are untouched and no fresh kernel replay of those re-emissions is claimed. Coverage remains 286/898.

**T11.139.38 general quotient-error envelope recovery and four CMUL kernel closures (receipts `research/receipts/t11_139_p384_p521_quotient_envelope.md` and `research/receipts/t11_139_quotient_envelope_implementation.md`, decision 0049).** A two-stage investigation of the P-384 and P-521 constant-multiply obstructions showed that identical `count=4` residual atom counts masked different causes: `x86.bignum_cmul_p384_alt` had a residual constant `-2^64` with valid quotient relation and envelope but incomplete certificate composition and a missing correction-mask endpoint (`c51 + c45 = 1`), while `x86.bignum_cmul_p521_alt` had residual constant `-(2^55 - 1) * 2^521`, produced no quotient candidate at the refusal point, lacked a linear relation for the folded `word_subword(word_join ...)` quotient `H`/`H+1`, and lacked a generic `word_and` value relation at the correction boundary. The shared CMUL close path now carries abstract zero-hypothesis kernel lemmas for conditional word-wrap bounds (`CMQ_COND_WRAP_BOUND/_EQ/_GE`), word-and/word-or values (`CMQ_VAL_WORD_AND_LE`, `CMQ_VAL_WORD_ADD_AND_OR`), high-word product bounds (`CMQ_HIGH_WORD_LT_BASE/_DIVIDEND`), the residual decomposition (`CMQ_QUOTIENT_RESIDUAL_DECOMP`) and the four general correction-envelope classes (`CMQ_REM_ADD/SUB/EITHER_ENVELOPE`: `0 <= r < p`, `-p <= r < p`, `0 <= r < 2p`, `-p <= r < 2p`), with generic `word_and` linearisation, staged exact certificate saturation, conditional-wrap and high-word bound derivation, structural quotient candidates, derived envelope classification and fail-closed refusal — all shape-only with no modulus, task, register or atom literals, no split/guard/cap increase and no parallel solver. Kernel selftests pass at 170 checks (was 96; all 96 preserved, 74 added), 68 and 445; the new Rust fixture `tests/t11_139_quotient_envelope_fixtures.rs` passes 4/4. All four primary captures reach `===CLOSED===`: `x86.bignum_cmul_p256` (inner 68.946 s, 406,916 KiB), `x86.bignum_cmul_p256_alt` (77.139 s, 413,960 KiB), `x86.bignum_cmul_p384_alt` (65.971 s, 417,024 KiB) and `x86.bignum_cmul_p521_alt` (704.907 s, 532,584 KiB, within the 900 s timeout and 4 GiB cap). Transfer attempts to the P-384/P-521 reserve objects, the P-256k1/SM2/P-25519 held-out-marker objects and the generic `bignum_cmul` are refused by governance or unsupported postcondition shape, recorded verbatim. A native refreeze updates `research/sealed/frozen.json` `ae112db0…` → `28e4800c…`, construction closure `13b41021…` → `535c680d…`, `tools/bridge_cmul.ml` `57655a1d…` (169,521 B) → `306d637d…` (202,367 B), with release `emit`/`emit_x86` unchanged and the digest ripple propagated natively. No coverage or admission change is claimed.

**T11.139.20 general SHLD/join-subword splits, high-ones masks and certified double-shift lifting (receipt `research/receipts/t11_139_shld_sbb_mask.md`, decision 0048).** The CMUL bridge gains zero-hypothesis abstract-width kernel lemmas for arbitrary-shift join-subword splitting (`CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN` for any `0 <= k <= n`, with the half-width `CMQ_VAL_SUBWORD_JOIN_SPLIT` retained as its corollary) and for high-ones masks (`word(2^n - 2^k) = word_not(word(2^k - 1))`, the exact `word_or` value identities in both operand orders and the `word_not`-complement spelling), with shape-only recognition wired into `cmr_q_linearise_word_ops` inside the production `CMR_QUOT_STANDALONE` block (no task/register/modulus/atom literals). `arith_derive` adds certified immediate `shld`/`shrd` double-shift semantics (`DoubleShiftDirection`, `DoubleShiftEffect`, `decode_double_shift_step`, `TransitionRelation::DoubleShift`, `SymbolicTerm::DoubleShift`) wired through the decoded transition path, lifter, flags and sequential boundary, failing closed on register counts, memory operands, mismatched widths and out-of-range or zero counts; private positive and incorrect-control fixtures exercise the semantics. Kernel selftests pass at 96 checks (was 59; all 59 preserved, 37 added) and 68 checks respectively with 0 failures; the public `x86.bignum_cmul_p521_alt` residual drops from 9 atoms / 39 rows to **4 atoms / 43 rows** (remaining atoms `carry_s60`, `word_ushr sum_s45 9`, `word_ushr sum_s77 9`, `carry_s77`; not closed), `x86.bignum_cmul_p384_alt` is unchanged at 4 / 42 (byte-identical control), and `x86.bignum_cmul_p256`/`_alt` still close (`===CLOSED===`). A native refreeze updates `research/sealed/frozen.json` `09eed656…` → `ae112db0…`, construction closure `3a9874b1…` → `13b41021…`, `tools/bridge_cmul.ml` `355788bd…` → `57655a1d…`, with release `emit`/`emit_x86` unchanged and the digest ripple propagated natively.

**T11.139.39 exact SBB/NOT mask composition (receipt `research/receipts/t11_139_sbb_not_mask.md`, decision 0047).** The CMUL bridge gains exact abstract-width kernel lemmas for the `sbb r,r` borrow mask, its `not` complement (`&(val(word_not(word_neg(word(bitval b))))) = &(2^n - 1) * (&1 - &(bitval b))`), the double-negation bitval involution and exact low-subword/high-ushr split values, with shape-only recognition wired into `cmr_q_linearise_word_ops` inside the production `CMR_QUOT_STANDALONE` block (no task/register/modulus/atom literals). `arith_derive` adds context-sensitive `ComplementMask`/`MaskComplement` lifting for immediate `sbb r,r; not r` with fail-closed refusals for unknown values, malformed operands and a live carry; private `sbb; not` fixtures and incorrect controls are tested. Kernel selftests pass at 59 checks (was 25) and 68 checks respectively with 0 failures; the public `x86.bignum_cmul_p384_alt` residual drops from 9 atoms / 36 rows to **4 atoms / 42 rows** (remaining atoms `carry_s63`, `carry_s51`, `carry_s45`, `carry_s30`; not closed), `x86.bignum_cmul_p521_alt` is unchanged at 9 / 39 (byte-identical control), and `x86.bignum_cmul_p256`/`_alt` still close (`===CLOSED===`). A native refreeze updates `research/sealed/frozen.json` `1a386754…` → `09eed656…`, construction closure `ff05e56c…` → `3a9874b1…`, `tools/bridge_cmul.ml` `28d63a88…` → `355788bd…`, with release `emit`/`emit_x86` unchanged and the digest ripple propagated natively.

**T11.139.35 sanctioned admission to 286/898 (receipt `research/receipts/t11_139_admission35.md`).** Three previously kernel-closed candidates — `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT`, `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` and `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` — passed the sanctioned transactional admission lifecycle: fresh kernel `CheckedVerdict`s (`hyp=0 frees=0 mask=[1,2,3]`), isolated decision-0043 official evaluator `OK` for all three under `bwrap --unshare-net`, and a native apply. Coverage is **286/898 (31.85%)** (`coverage.csv` SHA-256 `5c7edd29…`), strict self-containment **253 self-contained accepted + 33 pending repair** (12 distinct unbound identifiers, 37 occurrences), provenance **136 structural / 78 ported / 72 mixed**, construction **242 generated / 44 transplanted**, solver **212 solver-free / 74 solver-assisted**; the transaction records `coverage_before_sha256 0fa5aa53…` → `coverage_after_sha256 5c7edd29…`. The transaction exposed and fixed a replay-append uniqueness defect (`t11_139_extension_2`, `_3`, … across transactions) with a regression test. A target-identity-only refreeze (decision 0046) updates `research/sealed/frozen.json` `4d3458d8…` → `1a386754…` because the admitted rows extend `expected-statements.csv` and `artifact-bindings.csv`; the 19-source construction closure `ff05e56c…`, release `emit` `d703b3b4…` and `emit_x86` `2a6a5706…` are unchanged, and the T11.139.40 sealed preregistration/outcome evidence remains pinned to `4d3458d8…`. All 286 ledger rows and derived registries were refreshed natively; live-state tests update to 286/253/33/612 while the historical 279-row regression stays bound to 279.

**T11.139.40 owner-authorised single sealed protected attempt on `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (`CheckedVerdict`; receipt `research/receipts/t11_139_final_spend.md`).** With 95 GiB host memory available after the restart, the finalisation and the one authorised protected attempt executed under superseding preregistration `42a436f2` (preserved byte-identical; finalised copy `7bb05218…`), freeze `4d3458d8` (closure `ff05e56c…`) and clean commits `21a7212b`/`217af9f5`. Native guard attestation, 8G preflight (all five checks OK), clean-image audit, plan-only `forward-mont` gate and sealed reserve accounting (32→31 tasks; v6 archive `8341623d…`; spent 8→9 `c6d65b63…`) passed; the single 16G/900 s emission produced 822,001 B (`310629a3…`) and the single 16G cold capture closed `BIGNUM_TOMONT_P384_CORRECT` with `CheckedVerdict conclusion_sha256=45a966b1… answer_sha256=310629a3… object_sha256=4db531ab… hyp=0 frees=0 mask=[1, 2, 3]`, the standard automatic structural constructor retry, `hand_choice_count=0` (inner 104.8 s / 569 MiB; outer 208.0 s; independent `adjudicate` rc=0). The protected query was staged from the preregistered public query object and matched `5e676f7b…`; it stays out of git. Evidence (29 files, each <8 MiB) is under `research/receipts/t11_139_final_spend/`; freeze verifies and all pinned tool hashes match the preregistration. No coverage or admission change at that commit: coverage remained 283/898 (later 286/898 via T11.139.35).

**T11.139.34 quotient-inference transfer on the frozen engine (receipt `research/receipts/t11_139_cmul_quotient_transfer_p384_p521.md`).** The generic quotient-error certificate route that closed `x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt` was tested on two further public development rows with the frozen release emitter and freeze `4d3458d8` unchanged (no engine edits, no retuning). `x86.bignum_cmul_p384_alt` (emitted tactic 496,710 B, `3c45b368…`) and `x86.bignum_cmul_p521_alt` (496,716 B, `5c0507e7…`) were each emitted once and captured once under the largest preflight-compliant 2 GiB cap (no cap fire; peaks 465,584 KiB and 465,488 KiB outer). Both tactics completed and refused the original goal with `CMR_REAL: cannot force residual quotient atoms count=9` (row counts 36 and 39; exact dumps saved), so neither closed and both remain `unsupported` development rows with no coverage, admission or ledger change. A first `p384_alt` capture attempt was refused by a nested compile-stage preflight at 5 GiB available and was followed by an explicitly labelled second attempt at the same 2 GiB cap after memory rose to 7 GiB; no preflight override was used. Freeze, engine binaries and tracked sources are byte-identical before and after.

**T11.139.32 real-cap sealed-pipeline rehearsal on `x86.bignum_tomont_p384_alt` (receipt `research/receipts/t11_139_sealed_pipeline_rehearsal_realcap.md`).** With 106 GiB available after the host restart, the full native pipeline ran at the registered real conditions on the permitted development/admitted target with clean HEAD `ee920676` and final freeze `4d3458d8`: `sealed_preflight` at 8G (all checks OK, peak 141,700 KiB), plan-only route gate `forward-mont`, sealed-jail emission at 16G/900 s (822,139 B, `86bafd9c…`, byte-identical to the verified tactic), and sealed-clean cold capture at 16G (inner 900 s/outer 1200 s; outer 222.3 s, peak 939,232 KiB; inner 118.9 s, peak 675,484 KiB). The independent `adjudicate` returned rc=0 and `CheckedVerdict ... hyp=0 frees=0 mask=[1, 2, 3]`; no cap fired, no override was used, and no protected target, engine, freeze, reserve or coverage file was touched. The prior 2G host-compliant diagnostic receipt is preserved.

**T11.139.32 sealed-pipeline rehearsal on `x86.bignum_tomont_p384_alt` (receipt `research/receipts/t11_139_sealed_pipeline_rehearsal.md`).** A native-only preregistration (no Python interpreter is invoked) pinned to clean HEAD `cee0c4a0` and final freeze `4d3458d8` was verified end-to-end on the permitted development/admitted target `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`: native `sealed_preflight` (blindness, freeze identity, jail selftest, digest pins, reserve: all OK), the native plan-only route gate (`forward-mont`, attempt budget 1), sealed-jail emission of the frozen release answer (822,139 B, `86bafd9c…`, byte-identical to the admitted answer), and a sealed-clean cold capture using the existing audited x86 image (its manifest and meta are byte-identical to the committed pins). The cold capture returned `CheckedVerdict` (`hyp=0 frees=0 mask=[1, 2, 3]`) with independent `adjudicate` rc=0, the structural x86 `bytes_loaded` constructor retry recorded in the attempt ledger, and `hand_choice_count=0`. Honest host limit: the primary real-condition commands (16G memory cap / 8G preflight cap) were refused by the mandatory available-memory preflight at 8 GiB available (rc=3, no command launched, no override), so this `CheckedVerdict` comes from the preregistered host-compliant 2G diagnostic (outer 222.1 s, peak 918,640 KB; inner 120.1 s, peak 674,424 KB), not from the real 16G condition; the exact 16G condition still requires a host with at least 48 GiB available. No protected target was accessed or spent, and no engine, freeze, reserve or coverage file changed.

**T11.139.33 fresh sealed preregistration for `x86.bignum_tomont_p384` (receipt `research/receipts/t11_139_final_preregistration.md`).** A new immutable preregistration, `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json` (schema `tekmerion.preregistration.v1`, 40,096 B, SHA-256 `995cb4a8…`, `status=awaiting_owner_authorization`), pins the target to the clean final tree `e6f19805` (freeze `4d3458d8`, last written at `feacad10`; native `freeze_sealed_engine --verify` reports `verify=ok` before and after) and the 19-source construction closure `ff05e56c…`, with the release `emit` (`d703b3b4…`), `emit_x86` (`2a6a5706…`), bridge, adjudicator, capture and image identities. The two withdrawn-unspent predecessors are untouched (digests recorded). The preregistration records the real 16G emission/cold-capture cap and 900 s kernel / 1200 s outer / 600 s preflight timeouts, attempt budget 1, the expected `CheckedVerdict` requirements (`hyp=0`, `frees=0`, mask `[1, 2, 3]`, independent adjudicate rc=0), expected-statement/artifact-binding prerequisites to be completed by the orchestrator (no protected object/query was read or hashed), and the exact owner-facing native pipeline. The T11.139.32 rehearsal passed the native stages only at the preregistered host-compliant 2G diagnostic on the permitted `x86.bignum_tomont_p384_alt`; the real 16G rehearsal did not run because 8 GiB was available (48 GiB required). No protected target was accessed, probed or spent.

**T11.139.37 superseding immutable preregistration with corrected stopping rule (receipt `research/receipts/t11_139_superseding_preregistration.md`).** `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json` (schema `tekmerion.preregistration.v1`, 65,483 B, SHA-256 `42a436f2…`, `status=awaiting_owner_authorization`) supersedes only the stopping/recovery policy of the preserved immutable `preregistration_t11_139_final_engine.json` (`995cb4a8…`, byte-identical). It carries the same target, frozen engine (release `emit` `d703b3b4…`, `emit_x86` `2a6a5706…`), freeze `4d3458d8`, 19-source closure `ff05e56c…`, 16G/8G caps, 900/1200/600 s timeouts and attempt budget 1, and records the corrected rule: the experiment begins when the engine accesses the target (emission included); infrastructure failures (host-memory preflight refusal, pre-target jail launch failure, independently established infrastructure failure) permit retry/controlled recovery only under identical engine, configuration, target, resource conditions and evaluation policy; target-dependent outcomes (emission refusal/timeout/resource exhaustion, construction resource exhaustion, kernel refusal/residual obligations/timeout/resource exhaustion, `CheckedVerdict`) are final; a completed emission preserves its exact answer bytes and SHA-256 and is reused unmodified; the development agent must not inspect protected target-dependent intermediate results during recovery. No protected access, probe or spend; no Python; owner authorisation still required.

**T11.139.28 CMUL quotient-error invariant and generic quotient certificates (receipt `research/receipts/t11_139_cmul_quotient_invariant.md`, decision 0045).** The constant-multiply-modulo (CMUL) bridge gains a generic quotient-error close: it derives `-p <= P - q*p < p` by exact linear certificates, splits on the integer sign of the quotient error, and proves the two-case correction (`z = r + p` if `r < 0`, else `r`) with `0 <= z < p` and `z == P (mod p)`, using structural word-operation linearisation and product bounds. No task, register, modulus or atom name is inspected and no existing guard or split limit was increased (new bounded 48/80 endpoint-forcing caps only). The residual analysis shows the eight residual quotient atoms are integer/piecewise and outside the rational mod-p row span, not a rational infeasibility. A new HOL Light quotient selftest runs 25 checks (0 failures), while the existing CMUL certificate (68) and forward-Montgomery (445) selftests remain green. Re-emitted `x86.bignum_cmul_p256` (496,672 B, `86e2e86b…`) kernel-closes (`===CLOSED===`, 4 GiB cap, 371,712 KiB peak) and the public `x86.bignum_cmul_p256_alt` transfers and closes (`===CLOSED===`, 496,692 B, 410,496 KiB peak). The 283-row gate re-emits `RC0=283` with all 279 frozen answers byte-identical; coverage stays 283/898. Freeze v2 was refrozen natively (`ce512129…` to `4d3458d8…`, `verify=ok`) with the digest ripple validated natively (four construction-record evidence pins, the private-witness rehearsal receipt and two freeze fixtures). Honest limit: host memory prevented rebuilding the Rust crate for the measurement-only instrumentation anchor's unit test; all anchors were independently verified and the unchanged freeze/ripple test binaries pass; the orchestrator should rerun the unit test on a free host.

**T11.139.25 freeze completeness (receipt `research/receipts/t11_139_freeze_completeness.md`, decision 0044).** The sealed engine freeze advances to `sealed-engine-freeze/v2` and the native `freeze_sealed_engine --verify` fails closed on field-level differences. The document now binds the complete transitive construction-source closure actually loaded by the authoritative emitters (`ANSWER_SOURCES`, every `route_support_sources` branch, `inline_answer.rs` sources, the arithmetic-derive scripts, and transitive `loadt`/`needs`/`#use`/`#load` directives) rather than a filename glob: 19 files with per-file path/bytes/sha256 and aggregate closure digest `b2e7da41…`. It also binds effective inference configuration and defaults (top-level `fwd_*` constants including `fwd_split_limit=4` and the `fwd_wc_*` simulation/cap defaults, the mask-pair and slice-control defaults, bridge and emitter environment-variable names, and compiled emitter defaults), immutable target/expected-statement/artifact-binding identities, execution-environment identities (`ocamlc`, `common/for_hollight.ml`), and declared resource conditions (16G cap, 1800/2400/1200 s timeouts, one build job, one test thread, single-heavy-session lock) together with the five wrapper scripts. `research/sealed/frozen.json` was regenerated by the native refreeze path (`3e320999…` to `ce512129…`) and verifies and reproduces byte-identically; release `emit` (`d703b3b4…`) and `emit_x86` (`2a6a5706…`) are unchanged. The new fail-closed control target covers one-byte source mutation, removed bound source, unbound/new loaded dependency, effective constant/default changes, changed kernel/execution/target/resource/engine identities, legacy schema and missing fields (9 passed, 0 failed); affected `xcii228`, `t11_131_6b` freeze parity, `t11_118_18`, `t11_131_7h` freeze fixtures and evidence-dimension ripple suites pass. Live fixture and digest ripple (expected freeze fixture, four construction-record evidence digests, private-witness rehearsal receipt, two experiment fixtures) was regenerated/validated natively. Honest limits: egress is unverified, the freeze pins defaults and environment-variable names rather than transient runtime overrides, the closure is the union over all routes, and the descriptor is not on the verdict path.

**T11.139.24/30 test-failure repair and authority separation (receipt `research/receipts/t11_139_test_failure_repair.md`).** All 96 pre-existing failures in the no-fail-fast suite are cleared: the full `cargo test --offline --no-fail-fast` records **4707 passed, 0 failed, 9 ignored across 567 test-result targets**, and the complete unskipped `tools/selftest.sh` prints `SELF-TEST PASSED` under `tools/cap.sh --timeout 10800 16G` (3607.7 s, 11,068,680 KB sampled group peak, preflight allow at 65 GiB available). The two blocking `--lib` failures are fixed (`TEKMERION_PROP_TRACE` added to the authoritative `ENV_VARS` registry; coverage filter reads the validated 283-ledger `coverage-summary.json` instead of a stale literal). Test authorities are separated: the historical 279-row gate/manifest and receipts remain bound to 279, the live 283 admission ledger is read from `coverage.csv`/`coverage-summary.json`, the historical Montgomery classifier scope is pinned in a versioned manifest cross-checked against the live ledger, and generated reports/fixtures are refreshed by their native tools. Known residual: section 6b `mutate` still reports 16 `INVALID_MUTANT` because its scratch copy excludes `research/` (pre-existing harness defect disclosed in the prior validation receipt); `selftest.sh` now restores the tracked `mutation-report.json`/`lifecycle-report.json` after each harness section so section 7 runs against the committed report (lifecycle 5/5 killed, parser score 16/16). Working tree; orchestrator commits.

**T11.139.16 compliant full self-test validation (receipt `research/receipts/t11_139_full_selftest_validation.md`).** `tools/selftest.sh` now defaults its Cargo invocations to no debug info, one build/test job, one test thread and no incremental cache (caller-overridable), removing the capped compile out-of-memory blocker without dropping any test or assertion. The complete script ran under `tools/cap.sh 20G` in 403.7 s at 4.2 GB peak: sections 1-5 and 6b pass; sections 6a and 7 baseline fail only on two pre-existing library tests. The separate no-fail-fast full suite records 4642 passed, 96 failed and 9 ignored across 33 targets, all pre-existing at the starting commit (ledger 283 versus 279 fixture drift, portability paths and generated-output drift); the mutation harness reports all 16 sites invalid because its scratch copy excludes `research/`. The runtime gate suite passes 12/12 and `python_free_launch_selftest` passes 19/0. Open for orchestrator triage.

**T11.139.23 CMUL closure allocation correction (receipt `research/receipts/t11_139_cmul_closure_correction.md`).** The constant-multiply-modulo (CMUL) bridge now routes its closure proof calls through a guarded integer linear close and a bounded, proof-producing exact rational linear certificate (exact `Num` Farkas plus bounded Chvatal-Gomory rounding; derived kernel rules only; no axioms/oracles; no fallback to general `INT_ARITH_TAC` above the 8-assumption guard). The new `tests/bridge_cmul_cert_selftest.sh` runs 68 kernel checks with 0 failures. Re-emitted `x86.bignum_cmul_p256` is 450,054 B (`2ce6f5af…`); its 6G instrumented capture exits `rc=0` at ~0.43 GB sampled peak in 69 s with a bounded tactic refusal (`CMR_REAL: cannot force residual quotient atoms count=8 ... rows=24`, no kernel verdict, no cap fire; no 16G run). The public `x86.bignum_cmul_p256_alt` row shows the same bounded refusal (`count=10 ... rows=30`, ~0.44 GB peak). All 279 frozen accepted rows re-emit byte-identical (plus 4/4 newer admitted rows); no accepted row changed and no refreeze was performed (`research/sealed/frozen.json` unchanged; bridge source is not pinned there). The mathematical completeness of the CMUL closure remains open; coverage stays 279/898.

**T11.139.15 launch-level Python execution enforcement (receipt `research/receipts/t11_139_launch_python_sandbox.md`).** Delegated agents are launched through `tools/python_free_launch.sh`, which runs the command inside a bubblewrap mount namespace that dynamically discovers and read-only `/dev/null`-masks every accessible interpreter executable (291 candidate paths, 121 resolved targets on this host), drops capabilities and further user namespaces, uses a fresh PID namespace/`/proc`, isolates the network and hides host control/display IPC sockets, with a fail-closed preflight (`tools/python_free_launch_selftest.sh`: inside 330 pass / 0 fail, outside 19 pass / 0 fail). `tools/cap.sh`, `rustc`, `cargo`, OCaml and HOL Light startup work inside; `tools/cap_rss.sh` must wrap the launcher from the supervising process; `hf` publication and the decision-0043 official evaluator run outside the sandbox in the supervising process. The PATH shim in `tools/no-python-shim/` is a secondary defence, not the boundary. Live README prose no longer presents a runnable interpreter command and the native `port_inventory`/`port_acceptance`/`port_parity` registries were regenerated, fixing `test_python_runtime_gate_real_repository_is_clean` without weakening the gate. Honest limit: path masking does not stop an archive-extracted, renamed or bundled interpreter.

**T11.139.14 sanctioned admission lifecycle under decisions 0042/0043 (receipts `research/receipts/t11_139_admission_lifecycle.md` for construction evidence and `research/receipts/t11_139_admission_official_eval_and_apply.md` for the isolated evaluator, apply and post-apply validation).** `admit_candidates` generates the seven missing evidence-cycle records natively and transactionally (accepted-identity audit, append-only dependency-closed replay row from the fresh no-prefix sealed capture, current emission, construction record, evidence dimensions/keys, bound observation), reuses the recorded locked `base.ml` semantics digest only under the matching pinned s2n-bignum commit (`5e0fc782…`; arm `4e08e32c…`, x86 `0883b22b…`, mismatch refuses), implements decision 0042 `locked_not_consulted` text provenance (`not_measured`, `overlap=null`, mandatory access evidence, fail-closed `text-provenance-not-consulted-unproven`), and ingests but never executes the decision 0043 isolated official-evaluator receipt (five pinned `.py` digests, problem/answer digests, command, isolation, rc, stdout/stderr digests, `OK` verdict). The orchestrator ran the frozen official evaluator as an isolated external judge under decision 0043 (`bwrap --unshare-net`, repository mounted read-only, only git-ignored `.bench` writable, one candidate at a time); all four judging receipts are `OK` (`research/receipts/t11_139_official_eval/`). The transactional apply admitted all four candidates (`arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`, `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`, `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`, `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`) through the sanctioned tool path with no hand edits: coverage is **283/898** (`coverage.csv` sha256 `0fa5aa53…`), strict self-contained **250** + **33** pending repair, clean-provenance included **1** separately. No proof-tree read/unlock, no sealed/held-out access, no engine/refreeze change; a Python-rule violation during early read-only inspection is disclosed in the receipt and its output discarded.

**T11.138/T11.139.13 reviewer 7-step caps, lookahead, mod-p coefficient pairs, gate and refreeze (committed `d6043def`; receipt `research/receipts/t11_138_cap_lookahead_coeffpairs.md`).** Generic forward-Montgomery bridge work only, `fwd_split_limit=4`: every `fwd_wc_*` cap/early exit records its name and size and prints with refusals/dumps; the 512-row bail is replaced by exact-rational duplicate/dependent-row dropping followed by connected-to-undecided filtering (named cap if still over); widest-first residual reduction uses all rows and fixed values; a sound kernel-replayed one-step lookahead refutes an impossible bit value; equal/cancel-mod-p leftover pairs are bounds-proved before sampling; and sampling uses a fixed deterministic count (64) with no clock in the loop. Offline mirror tests: `tomont_p384_refusal_dump.txt` reduces to 1 atom (`carry_s126`) and lookahead forces it to 0 (`carry_s123` is the bit that fits neither value); `p256_alt_refusal_dump.txt` bounds-proves 14 equal pairs (including `carry_s26 = carry_s30`) with 0 residual atoms. Kernel gate (all pass, one run at a time under `tools/cap.sh`): `tomont_p384` sealed `CheckedVerdict` (`hyp=0 frees=0 mask=[1,2,3]`, 1978.2 s, 645,460 KB; `w_lt_lookahead_hit=64 miss=3`), `x86.bignum_tomont_p256_alt`/`p384_alt`/`p256` kernel-close with 0 subgoals (`Residual`/`verified_close=false`, unsupported/unadmitted), `dev_real_p384`/`x86_p384` (automatic CORE retry)/`p521` sealed `CheckedVerdict`s, and the 279-row gate `279/279` `rc=0` byte-identical to frozen. All pass, so refreeze was run and is byte-identical to the existing frozen state (`frozen.json` `3e320999…`, bridge `57bbddf2…`, release `emit` `d703b3b4…`, `emit_x86` `2a6a5706…`, artifacts stored/verified). No sealed access; `p256_alt`/`p384_alt` treated as development routines with original held-out records preserved; no new held-out evaluation; coverage remains **279/898**. Owner rulings on admission evidence are recorded in `research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md` (a routine never exposed to the locked human proof may record `locked_not_consulted`, labelled *not measured*, with access evidence, never "zero overlap") and `research/decisions/0043-isolated-official-evaluator-python-exception.md` (the frozen official evaluator may run by the supervising process as an isolated, digest-pinned external judge, never on the construction path).

**T11.138/T11.139 mask pairs off by default validation and held-out `p384_alt` run (working tree; uncommitted; receipt `research/receipts/t11_138_pairs_off_validation_and_p384alt.md`).** The pre-existing mask-pair derivation is now disabled by default (`TEKMERION_FWD_DISABLE_MASK_PAIRS=0` re-enables it); the switch remains generic and target-independent. Under the new default `x86.bignum_tomont_p256` still kernel-closes (`===CLOSED===`, 0 subgoals; unsupported row, no admission), and the four private routines all check: `dev_real_p384` (3/3, 146.7 s), `x86_p384` (`CheckedVerdict`, automatic CORE retry, 55.1 + 77.6 s), `p521` (2/2, 140.3 s), `tomont_p384` (191/128, 2488.0 s, `===CLOSED===`, `hyp=0 frees=0 mask=[1,2,3]`, 808,164 KB cgroup peak). The 279 accepted rows re-emit `rc=0` and byte-identically to `results_frozen_898.tsv` (279/279). Release binaries rebuilt and engine refrozen: `research/sealed/frozen.json` sha256 `3e320999…`, bridge sha256 `011aae48…`, release `emit` `d703b3b4…`, `emit_x86` `2a6a5706…`; artifacts stored and verified. The T11.139 new-engine preregistration was marked `withdrawn_unspent` (original fields preserved), and the sealed `x86.bignum_tomont_p384` was not accessed or spent. One owner-permitted held-out run of `x86.bignum_tomont_p384_alt` on the frozen engine returned a tactic refusal (`FWD_SPLIT_LIMIT: refusing to split 87 residual binary atoms (limit 4)`, 99.1 s, 603,596 KB peak), no verdict; no engine edits followed and coverage remains **279/898**. `AGENTS.md` §11 was revised per the owner directive: never use Python for work; version/path probes are unnecessary (log one line and continue if one happens); never edit `.py`; frozen-oracle read-only exception retained.

**T11.138/T11.139.12 word-congruence inference, simulation facts and `p384_alt` close (working tree; uncommitted; receipt `research/receipts/t11_138_p384alt_word_congruence.md`).** The forward-Montgomery bridge adds generic mod-2^64 word-congruence inference (`x=y` when both bounds lie in `[0,2^64)`), a deterministic-simulation-proposed/kernel-proved constant-bound and equal-pair loop to fixed point, binary negation-mask rows, and a rational row-contradiction fallback; `fwd_split_limit=4` is unchanged and there are no target/modulus/register special cases. The Step-1 refusal dump on `x86.bignum_tomont_p384_alt` records `n_atoms=402 n_rows=201 n_bounds=804 bad=148 split=87 forced=7 tag=split_refuse`. On the final bridge the emitted tactic **kernel-closes** (`===CLOSED===`, `EMITTED_SUBGOALS=0`; `Residual`/`verified_close=false` because the unsupported row has no expected digest/admission; coverage stays **279/898**) in 546.2 s, 761,792 KB sampled peak; the debug trace shows meaning rows 24/bounds 12, congruence rows 29, 160 valid simulation samples, proposed constants 43/bounds 2/pairs 186, and split depths 4→3→2→1. The run is actually closed rather than the expected ~5 leftover bits; offline simulation identified the six Montgomery-cancellation pairs (`mullo_s258=sum_s244`, `mullo_s237=sum_s224`, `mullo_s208=sum_s169`, `mullo_s151=sum_s112`, `mullo_s94=sum_s55`, `mullo_s37=mullo_s3`), and the production log records many kernel-proved `pair ok` facts (465 lines). The Rust targeted suites pass 23/23 and the bridge selftest passes 445 checks/0 failures (run at the 3G cap largest allowed; the committed 4G script preflight refused on the 8–9 GiB host). `x86.bignum_tomont_p256` still kernel-closes (93.0 s, 680,368 KB sampled peak); `dev_real_p384`, `p521` and `x86_p384` are sealed `CheckedVerdict`s (`hyp=0 frees=0 mask=[1,2,3]`; 65.4 s, 171.0 s, 235.2 s with automatic CORE retry), while `tomont_p384` now refuses `FWD_SPLIT_LIMIT: refusing to split 10 residual binary atoms (limit 4)` at branch 44 (1167.2 s, 722,268 KB peak; 26 branch_ok / 18 branch_exn; prior pairs-off run closed 191/128 — recorded as an open regression/blocker). The 279-row gate re-emits 279/279 `rc=0` and byte-identical to `results_frozen_898.tsv`; refreeze output is byte-identical to `research/sealed/frozen.json` (sha256 `3e320999…`, bridge `eb3829ad…`, release `emit` `d703b3b4…`, `emit_x86` `2a6a5706…`, artifacts verified). One held-out run of `x86.bignum_tomont_p256_alt` on the frozen engine returned `FWD_SPLIT_LIMIT: refusing to split 28 residual binary atoms (limit 4)` (107.0 s, 706,924 KB peak; dump `75b0ba3c…`), no verdict and no preregistration (refusal); no engine edits followed. The diagnostic harness patch anchor in `src/tools/tomont_memory_diagnosis.rs` was updated in source to match the new `solve_residual` structure (recompilation not possible at the 3G cap on this host).

**T11.138/T11.139.11 sanctioned admission path and P384 ablation (working tree; uncommitted; receipt `research/receipts/t11_138_admission_and_p384_regression.md`).** A new transactional, fail-closed admission tool (`tools::admit_candidates`, 9 unit tests) checks expected-statement identity against a fresh sealed derivation, object binding, frozen-emitter determinism, self-containment, provenance, a fresh kernel `CheckedVerdict` (`hyp=0`, `frees=0`, `mask=[1,2,3]`) and every established admission-evidence requirement before optionally staging ledger changes; it refuses all three candidates (`arm`/`x86` `AMONTSQR_P256_ALT_CORRECT` and `x86.bignum_tomont_p256`) on exact missing established-cycle evidence (audit/replay/emission/construction/evidence rows, locked semantics model, token-LCS, Python-only historical evaluator), so coverage remains **279/898**. The controlled P384 ablation (`ae40ecac` vs frozen `0a443748`/`beee73e9`) shows the new meaning-based mask inference is not the timeout cause (22 rows, 43.4 s of 2443 s); disabling the pre-existing mask-pair derivation (`TEKMERION_FWD_DISABLE_MASK_PAIRS=1`) restores the full `tomont_p384` verdict on the current engine (191/128 branches/completions, 2442.8 s, peak 817,352 KB, `===CLOSED===`, `hyp=0`, `frees=0`, `mask=[1,2,3]`); no engine code changed and the 279-row invariant is untouched.

**T11.139 owner-decision fix (working tree; uncommitted; receipt `research/receipts/t11_138_mulx_adcx_and_amontsqr.md`).** The sealed `x86.bignum_tomont_p384` spend was withdrawn unspent by owner decision and the held-out `x86.bignum_tomont_p384_alt` was left alone. The generic x86 forward-Montgomery/const-mul-mod accumulate set now includes `mulx`, `adcx`, and `adox` (the diagnosed omission of 24 `mulx` equations); a generic pre-kernel `FWD_MISSING_EQUATION` refusal names any product/add/sub step without an accumulator equation. `x86.bignum_tomont_p256` now kernel-refuses with 5 residual binary atoms (was 17) and `x86.bignum_cmul_p256` reaches the 16G cap (recorded `capped_at_16G`, not retried). The two `AMONTSQR_P256_ALT` rows have expected-statement/object bindings and returned sealed `CheckedVerdict`s (`hyp=0`, `frees=0`, `mask=[1,2,3]`) but were not admitted to the ledger (sanctioned admission refuses `not-official-accepted`; no tool flips `coverage.csv`), so coverage remains **279/898**. The engine was refrozen (`research/sealed/frozen.json` sha256 `2f18d4a6…`; bridge sha256 `84e9ffb2…`), a new preregistration pinned to the new engine revision awaits owner authorization (no spend), private x86 fixtures cover `mulx`/`adcx`/`adox`, `shld`, and `sbb r,r` masks, and execution-level refusal shims live in `tools/no-python-shim/` (`bash tools/no-python-shim/selftest.sh`; legitimate `hf`/`git-xet` unaffected); delegated agents are launched through the mount-level boundary `tools/python_free_launch.sh` (see `tools/no-python-shim/README.md`), with the PATH shim as a secondary defence.

**T11.138/T11.139.10 meaning-based mask inference (working tree; uncommitted; receipt `research/receipts/t11_138_mask_semantics_p256.md`).** The forward-Montgomery bridge now infers a word mask from its defining row and bounds (`w=(2^64-1)c` or reverse, with bounded small-atom case splitting) and adds `word_and`/value rows through `FWD_MASK_AND_WORD`; `fwd_split_limit=4` is unchanged and there are no target/modulus/atom-name special cases. On the saved `tomont_p256` refusal dump it leaves 3 residual atoms plus `carry_s107`, 4 surviving cases and both goals hold; `x86.bignum_tomont_p256` now kernel-closes its emitted tactic (`===CLOSED===`, `subgoals=0`, `Residual`/`verified_close=false` because unsupported rows have no expected digest or admission, coverage stays **279/898**). Private checks: `dev_real_p384` checked, `x86_p384` checked, `p521` checked; `tomont_p384` reached 134/88 outer branches/completions before the 3000 s inner timeout (no verdict); `x86.bignum_cmul_p256` remains `capped_at_16G` (state saved, cap not raised). The 279 accepted rows re-emit 279/279 `rc=0` and byte-identical to the frozen `results_frozen_898.tsv`; the AMONTSQR admission attempt still refuses `not-official-accepted` (no sanctioned ledger writer). Engine refrozen: `frozen.json` sha256 `84842fda…`, bridge sha256 `3854d6a4…`, release `emit` `2f46e532…`, `emit_x86` `493b5262…`; held-out `x86.bignum_tomont_p384_alt` untouched and no sealed target probed or spent.

The current coverage ledger is **288 / 898 (32.07%) accepted** — ARM **129 / 463**, x86 **159 / 435** — with **610 unsupported**, **0 failures** and **0 superseded** (`research/axis-a/coverage-summary.json`). Provenance is **138 structural / 78 ported / 72 mixed**; construction is **244 generated / 44 transplanted**; solver **212 solver-free / 76 solver-assisted**. **Counter 1 — ledger accepted rows = 288/898** (`status = official_accepted`); **Counter 2 — documented official-evaluator `OK` runs = 287/288** (the historical 278 plus the four decision-0043 isolated official-evaluator `OK` receipts plus the three T11.139.35 isolated official-evaluator `OK` receipts plus the T11.140.1 isolated official-evaluator `OK` receipt plus the T11.142.5 isolated official-evaluator `OK` receipt), the remaining 1 being the sealed 256th row `x86.bignum_madd`. The most recent accepted row is the T11.142.5 admission `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (isolated official evaluator `OK` under decision 0043; text provenance `structural`; construction `generated:research/receipts/t11_139_admission_lifecycle.md`). Before it, the T11.140.1 admission was `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` (isolated official evaluator `OK` under decision 0043; text provenance `structural`; construction `generated:research/receipts/t11_139_admission_lifecycle.md`). Before it, the three most recent accepted rows were the T11.139.35 admissions `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT`, `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` and `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` (isolated official evaluator `OK` under decision 0043; text provenance decision 0042 `locked_not_consulted`, not measured; construction `generated:research/receipts/t11_139_admission_lifecycle.md`). Before them, the decision-0042/0043 lifecycle admissions were `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`, `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`, `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` and `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT` (official evaluator `OK` as isolated external judge under decision 0043; text provenance decision 0042 `locked_not_consulted`, not measured; construction `generated:research/receipts/t11_139_admission_lifecycle.md`). Earlier recent rows are the x86 deamont reserve2 closes `x86.bignum_deamont_p256_alt` (XCII.681/XCII.682: a 7,323-byte answer `45fb3622…` sealed `CHECKED` with `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`, unmodified official evaluator `OK` in 2.709 s and dependency-closed replay `PASS 1,2,3`), `x86.bignum_deamont_p384` (25,817-byte answer `2a78216c…`, official evaluator `OK` in 9.494 s, replay `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`) and `x86.bignum_deamont_p384_alt` (25,821-byte answer `acab67c3…`, official evaluator `OK` in 10.032 s, replay `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`), all development-exposed spent reserve2 diagnostics with `human_proof_consulted=no` recorded in their construction records (decision 0002; not blind or sealed). Earlier recent rows are the x86 `bignum_demont_p384` and `bignum_demont_p384_alt` closes (XCII.667/XCII.668: 4,314-byte `b9e361d0…` and 4,318-byte `c493b8ce…`, official evaluator `OK` in 6.997 s / 7.614 s, replay `PASS 1,2,3`), both development-exposed with `human_proof_consulted=yes` (read-only diagnostic inspection; not clean or sealed), then x86 `bignum_cmadd` and x86 `bignum_demont_p256`. The earlier ARM Montgomery reduction rows and the development-corpus Montgomery work (montmul widths 4–9 kernel-checked via **hand-guided** committed OCaml helpers `mont_help_widths.ml`/`mont_telescopes.ml`, not the Rust emitter; ARM `sfs15`/`sfs32` 6/6 kernel-checked) remain development-exposed; none is a sealed independent-synthesis result. Keep the splits explicit: the HOL Light kernel is the authority; the emitter is an untrusted constructor; and **checked** means a sealed kernel verdict. Honest caveats: the three XCII.627 language divergences between the executing Rust checker and the Lean model (forward premise reference, trailing LRAT space, empty `d 0`) are fixed and re-run to zero (XCII.651), but the executable Rust⇒Lean refinement remains conditional on assumptions A1–A11 and G3; the reserve state is cumulative **9 spent** (reserve1 4 + reserve2 3 + reserve3 attempt 2 1 + sealed T11.139.40 1) with **31 active protected** tasks: reserve1 completed **0 proved / 4 refused at the classifier** (XCII.641), while reserve2 **emitted 3/3** answers (the emitter-only outcome is `emitted`, not a proof; sealed results carry a separate `kernel_verdict` column), initially closed **0/3** with the `DISCH_TAC` residual (XCII.680), after which XCII.681 closed all three and XCII.682 admitted them; reserve3 attempt 1 on `arm.bignum_tomont_p384` was refused before the kernel at `op_of`/CLI routing (XCII.728) and voided append-only after the generic `tomont` routing fix (XCII.750), and attempt 2 emitted one 428,057-byte answer (`7ea3fd16…`) but its single permitted cold kernel replay hit the preregistered 2G cap (`kernel_verdict=capped`, `outcome_class=capped`, kernel rc=134), and the XCII.766 attempt-2 kernel re-execution after resource fault was capped at the 6G cgroup RSS cap (`outcome_class=capped`, no kernel verdict), so the target is spent with no kernel verdict and the attempt budget is exhausted; under the v4 witness rule the 33-id contract universe has **5 witness-eligible / 3 currently eligible in the active reserve / 30 v4-ineligible** (the spent `arm.bignum_tomont_p384` and `x86.bignum_tomont_p384` are `spent_excluded`; live rederivation counts 9 spent; XCII.751), and no further spend occurs without a separately preregistered run under the sequential-stopping and attempt-budget protocols (XCII.758/XCII.759); the `cmadd` emitter route is templated, its construction record reports 4 routine-specific hand-authored texts and 4 decisions with an exposure investigation (`reachable=no read=no` in 444 manifests; absence-of-logs limitation, XCII.653), the held-out cmadd mutation route is now register/span/order parametric and checks **18/18** on the XCII.655 population (XCII.661–665); the fresh held-out cmadd evidence is **schedule reordering only** — **11/12** before the XCII.665 fix (XCII.664) and **20/20** after it (XCII.666), with the 20 fresh objects checked through **12 distinct proof answer files** (groups 5/3/2/2), while register permutations 5/5 and substitution 1/1 are development results from the exhaustive sets used in XCII.655, not fresh held-out operators — which is mutation robustness under a templated route, not independent synthesis; the official coverage ledger is **287 / 898**; the strict self-containment admission status reports **254 self-contained accepted + 33 pending repair** (**12 distinct unbound identifiers, 37 occurrences**; `mmlemma`/`swlemma` provenance traced to hand-written/ported emitter templates with harness-supplied bindings; XCII.747, decision 0015; `research/axis-a/self-containment-admission-status.json`), and the permanent fail-closed gate applies to all 287 existing accepted rows and refuses strict admission of pending-repair/unbound answers (XCII.755, decision 0016; XCII.767/T11.119.4), while the committed 279-row no-prefix replay matrix (not refreshed by T11.139.14) re-executed 11 rows (8 pass, 3 unbound) and the other 268 rows are evidence-derived from committed sealed evidence, not freshly re-run; the x86 `madd` schedule-order route was verified on the XCII.669 47-variant population and fixed for order sensitivity (XCII.670), and under the rebuilt/refrozen engine XCII.672 re-checked **16/16** previously passing XCII.669 variants (Part B, not fresh) and separately checked a fresh-seed schedule population **20/20** (Part C, seed 6721; **5 distinct canonical proof answer files**, groups 8/4/3/3/2), so the **36/36** total is the sum of 16 Part B re-checks + 20 fresh objects, not a fresh-seed claim (development-exposed mutation robustness, not benchmark coverage or synthesis); and the `PASS_CLOSE_TACTIC` routine-specific text is down to 394 lines (XCII.650) while the remaining typed glue rewrite (T11.104.16) is open. A `bound-observation/v1` record was reconstructed from the historical sealed `madd` capture and **record-level** strict admission runs (`--admit-observation` → `admitted 1`), but the global fold/table still refuses on a stale `xcii329` engine binding and `certificate-no-recorded-emission-row`, so `evidence_key`/table admission remains outstanding (XCII.473). The sibling's strict admission is separately refused by object binding.

**The sealed 256th row — x86 `bignum_madd` (emitter-only, sealed `checked`).** `emit_x86` now emits the whole answer itself, with no spliced text. The emitted answer is `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**. Its sealed `CheckedVerdict` has `hyp=0`, `frees=0` and `axiom_mask=[1,2,3]`, with term/conclusion digest `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` and object `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80`; kernel `rc=0`, adjudicator `rc=0` (XCII.438, independently re-run in XCII.440). It is **checked**. A record-level strict admission now succeeds: a `bound-observation/v1` record reconstructed from the historical sealed capture re-hashes every component and `--admit-observation` returns `admitted 1` (XCII.473). It is **not** table-admitted: the accepted-identity audit names a different answer (`1e78c583…`) than the sealed capture checked (`ac6c4c0e…`), so the fold reports `certificate-no-recorded-emission-row` and production table generation is additionally blocked by an unrelated stale `xcii329` engine binding; `evidence_key` stays `unknown`.

**Two hashes, different objects.** `00dd0e49…` is the **term/conclusion digest** the adjudicator checks against the frozen statement. `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` is the **sha256 of the statement file** `query.txt` (raw bytes on disk). They are not interchangeable, and both are recorded.

**Portable evidence.** The committed bundle [`research/evidence/x86.bignum_madd/`](research/evidence/x86.bignum_madd/) holds the answer, verdict, object, statement, compressed transcript, `MANIFEST.json` and README, so a clean checkout can re-check the bytes without `.bench/`. `object.o` is tracked (the global `*.o` ignore no longer excludes evidence bundles), and `--check-bundle` now binds each role — answer, object, statement, verdict and decompressed transcript — to the manifest's anchor digest (XCII.454); the committed bundle passes with `files 6`, and five tampering controls are refused by name. The transcript is **30672 B** compressed from **792705 B**. The historical capture's adjudicator (`54a47815…`, 136,705,944 B) is preserved as a tracked 14,837,688-byte `.xz` (`research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz`) and restored by `tools/restore_historical_adjudicator.sh`, which refuses unless the restored bytes hash to `54a47815…`; the uncompressed 136 MB binary is git-ignored and not tracked.

**Honest template count.** `hand_choices` (native `src/bin/hand_choices.rs`) reports **1 routine-specific hand-authored text** (`PASS_CLOSE_TACTIC`, 394 lines, keyed on `VarArith::Madd`; 14 reusable primitives are extracted into `pass_close_primitives.rs`, XCII.650) and **0 still-hand-supplied historical items**; the 18 historical items underneath are 13 derived and 5 no longer needed. The row is **templated**, not discovered, and `independently_constructed` is **false**. This is not "zero hand choices". The x86 `bignum_cmadd` construction record separately reports **4** routine-specific hand-authored texts and **4** decisions (`method=templated`, `independently_constructed=false`), with exposure `development-exposed` and the 444-manifest exposure investigation (XCII.653). Its held-out mutation route is now register/span/order parametric and checks **18/18** on the XCII.655 population (XCII.661–665). Fresh held-out cmadd evidence is **schedule reordering only**: **11/12** before the XCII.665 fix (XCII.664) and **20/20** after it (XCII.666), the 20 fresh objects checked through **12 distinct proof answer files** (groups 5/3/2/2); register permutations 5/5 and substitution 1/1 are development results from the exhaustive sets used in XCII.655, not fresh held-out operators. This is mutation robustness under a templated route, not independent synthesis. The x86 `bignum_demont_p384` / `bignum_demont_p384_alt` construction records record `human_proof_consulted=yes` (read-only diagnostic inspection; development-exposed, not clean or sealed) with `method=emitter` and `independently_constructed=false`; the decoded shift-cancel decoder was built with that human-proof consultation, and decision 0002 in `research/decisions/0002-constructor-development-without-human-proofs.md` records the standing rule that future constructors are developed only from failure output, the private corpus and mutated objects, never from human proofs (XCII.667 is the last consulted case; the dated XCII.684 addendum adds the default-deny permission lock and mandatory exposure-record path). The three x86 `bignum_deamont_p256_alt` / `bignum_deamont_p384` / `bignum_deamont_p384_alt` reserve2 construction records record `human_proof_consulted=no`, `method=emitter`, `independently_constructed=false`, exposure `development-exposed` (not blind or sealed).

**Template provenance (T11.119.6 / XCII.770; T11.120.4 / XCII.774).** The reviewable map
`research/axis-a/template-provenance.json` classifies **81** emitter/template
strings and functions (77 constants + 4 dynamic templates, plus 8 related lemma
source groups) by introducing commit and origin exposure: **44
consulted-proof-derived**, **31 pre-lock-unknown**, **3 pre-lock-local-source**,
**3 post-lock-no-human-proof-recorded**, and **0 unknown-needs-review**; **21**
emit proof-local helper names. Source comments tag all seven Rust template
files and all seven construction records carry the additive `template_provenance`
object. The row view matches **108** of **279** accepted rows (83 consulted,
5 mixed, 1 post-lock, 1 local-source, 18 pre-lock-unknown) and classifies the
other **171** rows from their committed construction receipt, source route and
read-only git history: **24 consulted-proof-derived** and **147 pre-lock-unknown**
(all **171** pre-lock; **0** unresolved, **0** remaining `unknown-needs-review`);
the total row summary is **107 consulted-proof-derived, 5 mixed, 1
post-lock-no-human-proof-recorded, 1 pre-lock-local-source, 165
pre-lock-unknown**. This is a template-origin classification, **not** an
independence or self-containment claim: self-containment remains **246
self-contained accepted + 33 pending repair** (the pending group is relabelled
"needs emitter change and refreeze"; the 16 byte-routine rows at 4/6 limbs emit
self-contained answers: all 16 kernel-checked (`CheckedVerdict`, hyp=0/frees=0/
mask=[1,2,3]; the 8 x86 rows use the documented structural
`X86_MK_CORE_EXEC_RULE` retry after `bytes_loaded` constructor mismatch), one
batched refreeze and fixture refresh, and an evaluator rehearsal 16/16 `OK`
(bash/jq transcription of the setup; unmodified `synchk.sh`/`run-answers.sh`),
but admission is blocked by the fail-closed committed emission census (decision
0034) and the decision-0002 proof-access lock
(`semantics-model-missing:arm/proofs/base.ml`), so strict remains 246 and
strict 262 is not claimed; clean-provenance remains 1 (see
`research/receipts/t11_120_8_byte_order_kernel_admission.md`); 17 rows remain:
8 p384 `swlemma`/`mmlemma` rows (Montgomery; may be supplied by mod-p solve
work), `BIGNUM_FROM_MEMORY_LT_P521` 2 small comparison-bound rows, 2 p256k1
rows depending on the now-committed `research/axis-a/spent-union.json` permit
(the historical `.bench/xcii39/spent-union.json` path in 36 emit.log files maps
to it), Karatsuba ADK 1, shift 2, negmodinv 2), and no row is claimed
independently constructed (`independently_built_claim=false` everywhere).

**Third headline — post-lock clean-provenance self-contained accepted rows
(T11.120.5 / XCII.774).** Separately from the **288/898** current accepted
ledger, the **255 self-contained accepted + 33 pending repair** strict status,
and any independent-construction claim (none), **1** accepted row is built after
the decision-0002 lock (committed construction receipt strictly after
`2026-12-16T10:42:19Z`) with clean provenance (origin exposure exactly
`post-lock-no-human-proof-recorded`, no consulted/mixed/unknown class, every
matched template recording `human_proof_consulted=no`) and a strictly
self-contained answer: `x86.bignum_deamont_p256_alt`. Its construction record
keeps the reserve-spent/public-diagnostic `development-exposed` label with
`human_proof_consulted=no` (not human-proof consultation, not sealed or
independent). The **2** other post-lock rows (`deamont_p384`,
`deamont_p384_alt`) are excluded for mixed/consulted-proof-derived provenance;
the exact rule, included row and exclusions are in
`research/axis-a/clean-provenance-status.{json,md}`. This is the goal metric to
grow.

**Mutation-survivor kernel check (T11.119.7 / XCII.771).** All nine XCII.747
`cmul` dev-row fast-search survivors (`M011`, `M039`, `M041`, `M053`, `M080`,
`M081`, `M083`, `M086`, `M100`) were re-emitted and run through the sealed
kernel/adjudicator with a preregistered per-mutant `attempt_budget=1`; **0/9
closed**. The failure is recorded, not hidden: the committed row query uses the
legacy guard `a < 2 EXP 320`, while the current frozen emitter and
`tools/bridge_cmul.ml` require `a < p_cmul_dev_n6`, and the archived XCII.716
emitter now emits different answers (447,958–447,961 B vs the historical
409,816 B) because it inlines the current bridge; the kernel rejects them with
`RAND_CONV: Not a combination` or the guard requirement. Every attempt/ledger
is in `research/experiments/xcii771/` and the central attempt table; the
survivors remain defect-ledger entries, and no equivalence beyond the stated
row/precondition is claimed.

**Sampled mutation harness (T11.119.8 / XCII.772).** A deterministic stratified
sample of **48 / 246** self-contained accepted rows (seed
`T11.119.8:xcii772:seed-v1`, 35 strata; 33 pending-repair rows excluded) was
mutated: **96/96** statement mutants were refused by committed SHA-256 binding;
**6** ARM rows supported by the bounded straight-line concrete model produced
**309** drop/flip/swap instruction mutants with **293 killed and 16 explicit
survivors** (score **293/309**; every survivor retained with an explicit
equivalence/candidate-equivalence defect reason); **42** rows were honestly
blocked (27 x86 rows because the concrete model is ARM-only, 15 ARM rows for
unsupported mnemonics/forms) and excluded from the instruction denominator.
The bounded concrete oracle is not a proof (`proves_correct=false`); no kernel,
emission, sealed-capture, or coverage/admission/soundness claim is made.

**Attempt-2 final memory run (T11.120.1 / XCII.773).** One final OTS-preregistered
re-execution was run at the host-safe 23G cap (28G was refused by the 3× rule:
~70.4 GiB available, so 3×28G=84G could not be met; decision 0025 authorizes
per-run caps up to 28G only with fail-closed checks). The cgroup cap did not
fire (`memory.peak_bytes=24,507,756,544` = 22.8246 GiB, `oom_kill=0`); the kernel
aborted rc=134 under `RLIMIT_AS=23G` (`Fatal error: allocation failure during
minor GC`), adjudicator rc=1, with **no verdict: resource limit** (not refused,
not a target failure; target remains spent; no coverage/admission/reserve
change). The 1 s RSS curve (319 samples) climbed to ~24.5 GB decimal by ~101 s
then plateaued (~3 KiB/s slope over 102–316 s), ~61.7× the 0.39 GB private
witness peak. No retry was made.

**Coverage ledger** (`research/axis-a/coverage-summary.json`, fields `total`, `official_accepted`, `unsupported`, `by_arch`, `provenance`, `construction`; solver split counted from the per-row `solver` column of `research/axis-a/coverage.csv`): **Counter 1 — ledger accepted rows: 288/898** (`status = official_accepted` in `coverage.csv`, retrospective functional-correctness acceptance in development mode; ARM 129 / 463; x86 159 / 435), **0 failures**, **610 unsupported**; provenance **138 structural / 78 ported / 72 mixed**; construction **244 generated / 44 transplanted**; solver **212 solver-free / 76 solver-assisted**. **Counter 2 — documented official-evaluator `OK` runs: 287/288** accepted rows rest on an unmodified official-evaluator `OK` receipt (the 255 prior rows plus 23 post-256 rows admitted through official-eval `OK` + dependency-closed replay: XCII.564 2, XCII.569 1, XCII.571 1, XCII.584 1, XCII.592 4, XCII.593 1, XCII.594 6, XCII.636 1, XCII.649 1, XCII.668 2, XCII.682 3, plus the four decision-0043 isolated official-evaluator `OK` receipts, the three T11.139.35 isolated official-evaluator `OK` receipts, the T11.140.1 isolated official-evaluator `OK` receipt and the T11.142.5 isolated official-evaluator `OK` receipt); the remaining **1/288** — the 256th row, `x86.bignum_madd` — is admitted by a sealed kernel-checked `CheckedVerdict` (XCII.403/XCII.438/XCII.440), not a new official-evaluator run. All 288 rows carry `dependency_closed=yes`; `currently_admissible` is **288 yes / 0 no** and `currently_reproducible` is **148 yes / 140 no / 0 unknown** (matching the `matches` column of `research/axis-a/current-emission.csv`; `research/axis-a/evidence-dimensions.csv`).

**Incomplete accepted evidence records (separate class).** **33 of the 288 accepted rows** have incomplete historical evidence records (**246 gaps across 17 components**; `research/axis-a/evidence-record-completeness.json`): all 33 carry **permanently-unrecorded** capture gaps in seven components (kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; batch 1: 15 rows, batch 2: 18 rows), **15** of those 33 also carry a **policy-superseded** certificate gap (batch 1; current emission supersedes the historical certificate), and **0** are recoverable from stored bytes (231 permanently-unrecorded + 15 policy-superseded = 246 gaps). All 33 rows remain `official_accepted` and `currently_admissible=yes`; an incomplete evidence record is a separate visible class, not a refusal, and a reader must not assume every accepted row has a complete evidence record.

**Proof access, sealed-results schema and OTS status.** Human-proof roots (`.bench/s2n-bignum/arm/proofs`, `.bench/s2n-bignum/x86/proofs`, `.bench/ml_files`) are default-deny locked (mode 000; 1,393 files / 7 directories) by the native `proof_access` binary (the frozen retain oracle `tools/proof_access.py` is kept read-only for parity only); any `unlock` or `unlock-run` requires a non-empty reason and operator and first appends a mandatory JSONL exposure record to `research/axis-a/proof-consultations.jsonl`, and `unlock-run` re-locks in a `finally` block (XCII.684; decision `0002` dated addendum). The real tree is locked and the exposure log is empty (0 records). `sealed_bench` (native `src/bin/sealed_bench.rs`) records the emitter-only outcome as `emitted` (never `proved`) and carries a separate `kernel_verdict` column (`not-run`/`checked`/`residual`/`refused`); the reserve2 companion CSV is normalized and the historical sealed-results CSVs remain immutable (XCII.683). OTS status is tracked durably in `research/ots-status.json`: **23 anchors, 2 originally Bitcoin-block attested, 14 gained upgraded Bitcoin-block attestations under `research/ots-upgrades/`, and 7 remain calendar-only pending** (`sealed-reserve-v4.json.ots`, `sealed-reserve-v5.json.ots`, `research/sealed/reserve3/attempt2/preregistration.json.ots`, `research/sealed/reserve3/attempt2/reexecution/continuation/preregistration.json.ots`,
`research/sealed/reserve3/attempt2/reexecution/final/preregistration.json.ots`, `research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots`, `research/sealed/reserve3/void-attempt1.json.ots`), while original `.ots` files are immutable and two report historical target-digest mismatches (XCII.753). The pipeline red-team suite refuses **109/109** attacks across seven categories (XCII.761).

**Architecture in one line:** structure before search, evidence before authority, identity before admission.

**Next experiments, in order:** obstruction-directed carry-bound discovery and the remaining Montgomery/montmul constructor gaps (the XCII.630 obstruction-witness and XCII.648 minimal-relationship APIs are the first step; the x86 `lg`/`adx` reduction family and the n25519 instruction-level close remain refused); schedule-independent construction (the XCII.644 normalisation covers the typed relational IR, but emitted answers still read text-keyed routes); the Rust checker refinement (the three XCII.627 language divergences are fixed and re-run to zero in XCII.651, but the executable refinement remains conditional on A1–A11/G3); the remaining `cmadd`/`madd` mutation-robustness limits (templated routes and development-exposed variants; the XCII.661–666 cmadd fresh held-out schedule-only sweep and the XCII.669–672 madd 16-re-check + 20-fresh sweep are robustness results, not benchmark coverage or synthesis); and the sealed independent evaluation: the active protected reserve has **31 tasks** (cumulative **9 spent**: reserve1 4 at 0 proved / 4 refused at the classifier, reserve2 3 emitted 3/3 and later closed/admitted as development-exposed rows, reserve3 attempt 2 1 on `arm.bignum_tomont_p384` capped before a kernel verdict after attempt 1 was voided append-only, and sealed T11.139.40 1 on `x86.bignum_tomont_p384` with a `CheckedVerdict`), with the v4 witness rule reporting **5 witness-eligible / 3 currently eligible in the active reserve / 30 v4-ineligible** in the 33-id contract universe (XCII.718/XCII.751); any future spend requires a separately preregistered run under the sequential stopping rule and the attempt-budget protocol (XCII.758/XCII.759), and the spent or development-exposed ids cannot support a sealed claim. The protected `x86.bignum_tomont_p384` evaluation completed with a `CheckedVerdict` under the preregistered protocol (T11.139.40). A current-identity audit entry binding the emitted `madd` answer `ac6c4c0e…` to the current artifact plus a refresh of the stale `xcii329` engine binding would let the fold ingest the record and move `evidence_key`/table admission forward (XCII.473). The blind holdout follows these.

### Reproduce the x86 madd result

```sh
# 1. Re-emit the exact answer (169177 B).
./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
  --out /tmp/x86.madd.answer

# 2. Validate the construction record against the bundle.
./target/debug/evidence_dimensions --check-construction-record \
  research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json

# 3. Validate the role-bound bundle (re-hashes every manifest member and checks
#    answer, object, statement, verdict and transcript bindings).
./target/debug/evidence_dimensions --check-bundle \
  research/evidence/x86.bignum_madd research/evidence/x86.bignum_madd/MANIFEST.json
```

## What has been demonstrated through 0.5.7

Between `v0.5.6` and the `v0.5.7` release the following landed. The coverage ledger is
**unchanged at 279 / 898 (31.07%) accepted** (**235 generated + 44 transplanted**, **129 structural /
78 ported / 72 mixed**, **210 solver-free / 69 solver-assisted**; **619 unsupported**, **0
failures/superseded**; documented official-evaluator `OK` counter **278/279**; ARM **128/463**, x86
**151/435**). The release adds **no new coverage row, proof row or sealed independent-synthesis
result**; each item states its limit.

- **Constructors, private witnesses and arithmetic prototypes (XCII.687, XCII.689–XCII.692,
  XCII.694–XCII.697, XCII.700, XCII.703–XCII.704, XCII.707, XCII.712–XCII.713, XCII.715–XCII.716,
  XCII.719–XCII.720, XCII.729, XCII.737, XCII.741–XCII.745, XCII.756).** Typed obstruction
  relationship classes and a shared decoded semantic normaliser; `cmadd` register-role/frame
  independence and widened fresh-seed substitution/register sweeps (development-exposed, templated;
  not fresh held-out syntheses or new coverage); width-general Montgomery multiplication scaling;
  reusable unguarded Montgomery primitives; an x86 `adx`/`lg` carry-chain dependency graph; ARM/x86
  `amontsqr` production generalisation; private real-arithmetic `tomont`/`cmul` corpora and sealed
  kernel-checked witnesses; width-generic selection/correction instantiation; shared scalar
  arithmetic calculus, product-lattice recognition and unified Montgomery calculus; general modular
  reduction/inversion; tiered exact arithmetic; and a certified linear-inequality bound synthesis
  prototype with exact certificates. **Limit:** prototypes and private/dev-corpus results; the
  `amontsqr` official-evaluator `OK` on four answers did not admit coverage because two `_alt` rows
  refused at compile for unbound `mmlemma`/`swlemma` (XCII.746), so coverage stayed 279/898; no
  synthesis or benchmark-coverage claim.
- **Sealed-evaluation infrastructure and acceleration prototypes (XCII.705–XCII.706,
  XCII.717–XCII.718, XCII.721–XCII.725, XCII.727–XCII.728, XCII.732, XCII.735–XCII.736,
  XCII.738–XCII.739, XCII.757).** Two complementary protected populations (A supported-shape,
  B unsupported-shape); v4 witness rule with public-query preconditions/modulus class; sealed-clean
  image and warm fork server, bounded parallel batch, instruction-effect and lemma caches with
  fail-closed trust fences; sealed-check profiling; preloaded `Mont_help` image trust fence;
  marked acceleration policy; sealed performance-regression gate; performance-ambitions report;
  bounded deterministic internal parallelism; full lifecycle instrumentation with automatic
  performance receipts; and a layered content-addressed mathematical-state snapshot prototype with
  a fail-closed creation/restore trust fence and proof-carrying transitions. **Limit:** these are
  development/prototype measurements (the snapshot fixture restore/cold ratio is about 0.99 with no
  meaningful speedup claimed, and there is no HOL kernel-state serialization or theorem-value
  marshaling); no HOL/kernel-speedup, coverage, reserve or soundness claim.
- **Coverage frontier, planning and derived reports (XCII.688, XCII.708, XCII.726, XCII.740,
  XCII.760).** Marginal engineering cost per accepted theorem derived from committed git blobs;
  coverage frontier, capability dependency graph and heuristic leverage scheduling; level-2
  diagnostic refinement with provenance, `bound_derivation` primitive decomposition, an explicit
  AND/OR hypergraph with an exact small-budget portfolio optimiser, level-4 calibrated cost blending
  only where unambiguous committed observations exist, and a generated metamorphic noninterference
  proof for protected membership. **Limit:** planning/diagnostic artefacts with heuristic weights
  and stated scope; protected-target isolation is aggregate-only and no target hint, coverage or
  spend outcome is produced.
- **Self-containment, trust fences and mutation red-teaming (XCII.747, XCII.755, XCII.761,
  XCII.754, XCII.762).** Static fail-closed self-containment scanner over all 279 accepted answers:
  **246 self-contained / 33 unbound** (12 distinct unbound identifiers, 37 occurrences; `mmlemma`
  and `swlemma` traced to hand-written/ported emitter templates with harness-supplied bindings, and
  the ARM harness line recorded as an evidence gap); the condition is now a permanent admission
  gate (decision 0016); a deterministic all-279 no-prefix replay matrix verified committed evidence
  and re-executed a bounded 11-row subset (8 pass, 3 unbound; the other 268 rows are explicitly
  evidence-derived). A deterministic theorem/specification mutation harness on the private cmul row
  killed **91/100** instruction mutants by bounded counterexample search (9 survivors recorded with
  equivalence reasons), refused a 5-mutant kernel/adjudicator subset **5/5**, and refused weakened
  conclusion/loosened precondition statements **2/2**. The pipeline red-team suite refuses
  **109/109** attacks across seven categories; receipt lint now checks count arithmetic and acronym
  expansion; and an append-only hash-chained engine prediction log records **2/2** prospective
  predictions correctly observed in the committed calibration report. **Limit:** the 33 unbound
  rows remain in the ledger pending repair/removal review with no coverage edit; the mutation and
  red-team results are bounded tooling evidence, not kernel soundness proofs; prediction calibration
  has only 2 scored records.
- **Reserve routing, attempt ledger, cold spend outcome and OTS status (XCII.748–XCII.753).**
  Generic `tomont` routing plus `--plan-only` emitter mode and a plan-only routing gate; a
  deterministic spend-driver rehearsal; reserve3 attempt 1 voided append-only after a pre-kernel
  routing refusal and the target returned to the active reserve; attempt 2 on
  `arm.bignum_tomont_p384` emitted a 428,057-byte answer (`7ea3fd16…`) under the post-XCII.748 frozen
  engine, plan-only gate OK, preflight OK, but its single permitted cold kernel replay hit the
  preregistered 2G cap (`Fatal error: allocation failure during minor GC`, kernel rc=134,
  `kernel_verdict=capped`, `outcome_class=capped`); the target is spent (cumulative **8 spent**,
  **32 active**), with no retry and no coverage/admission claim. Spent/voided ids are excluded from
  live v4 eligibility and selection (**5 witness-eligible / 4 currently eligible / 29 ineligible**),
  every kernel attempt and execution-constructor switch is recorded in a structured attempt ledger,
  and OTS status is durable: **20 anchors, 2 original Bitcoin attestations, 14 upgraded Bitcoin
  attestations, 4 calendar-only pending**, originals immutable (two historical target-digest
  mismatches reported, not edited). **Limit:** no sealed independent-evaluation claim; attempt budget
  exhausted; pending OTS proofs are not confirmed timestamps.
- **Confidence intervals, sequential stopping and attempt budgets (XCII.758–XCII.759).** Exact
  Wilson score intervals and a reproducible 28-rate report with explicit not-converted entries; a
  future-only preregistered sequential stopping rule; a future-only per-target attempt-budget
  protocol (default 1, unlimited attempts forbidden) with bounded failure-information logging,
  additive ledger accounting and a reproducible attempt table (**11 rows, 10 recorded attempts,
  5 closes, 5 refused rows, 1 capped row**). **Limit:** future-only protocols; they do not
  retroactively reinterpret reserve3 attempt 2 and make no coverage or admission claim.
- **0.5.7 release preparation and refreeze (XCII.763).** `Cargo.toml`/`Cargo.lock` bumped to
  `0.5.7`; release binaries rebuilt offline and refrozen deterministically (`emit`
  `2f5c4465…`, `emit_x86` `ff7512ef…`, identical across two freeze runs) with content-addressed
  `.xz` artifacts stored and verified; the 279-row emission census refreshed (identity columns
  only; `matches` yes 233 / no 46 unchanged; all emitted/audit digests unchanged); evidence
  dimensions unchanged (**0**); stale `research/axis-a/sealed-reserve-spent.json` evidence hashes
  in three construction records refreshed and `hand-choices.csv` regenerated through the tool;
  stale current docs (README/CHANGELOG/SOUNDNESS, derived dashboard/CLAIMS/frontier/lifecycle/
  performance/rate/coverage aggregates, reserve report) refreshed through their tools or
  deterministic scripts. **Limit:** no coverage cell moved; no commit, tag, merge or publication
  is claimed in this entry.

## What has been demonstrated through 0.5.6

Between `v0.5.5` and the `v0.5.6` release the following landed. The ledger moves
**276 → 279 / 898 (31.07%) accepted** (**235 generated + 44 transplanted**, **129 structural /
78 ported / 72 mixed**, **210 solver-free / 69 solver-assisted**; **619 unsupported**, **0
failures/superseded**; documented official-evaluator `OK` counter **278/279**), entirely from the
x86 `bignum_deamont_p256_alt`, `bignum_deamont_p384` and `bignum_deamont_p384_alt` reserve2
closes and official-evaluator admissions (XCII.681/XCII.682); x86 is **151/435**. All three
new rows are **development-exposed** spent reserve2 diagnostics with
`human_proof_consulted=no`, `method=emitter` and `independently_constructed=false`. No
synthesis, blind or independent-construction claim is made.

- **Literature sweeps (XCII.675/XCII.676).** Fifteen new verified primary sources were recorded
  beyond XCII.658, plus two gap fills covering the s2n-bignum-bench v1.1 baseline/leaderboard
  revisions and the Anthropic + Theorem RISC-V assembly-proof work. **Limit:** positioning only;
  no new theorem, benchmark run, coverage row, independent reproduction or frontier-superiority
  claim, and no mixing of the v1.1, legacy and v2 snapshot counts.
- **Claim corrections, visibility and exposure rules (XCII.677).** README/CLAIMS wording was
  corrected so the fresh cmadd held-out result is schedule reordering only (**20/20** through 12
  distinct proof answer files) and the x86 madd result separates **16/16** Part B re-checks from
  **20/20** fresh objects (5 distinct answer files); the **33 incomplete evidence records** among
  the accepted rows became a visible separate class (246 gaps across 17 components; 231
  permanently-unrecorded + 15 policy-superseded; 0 recoverable); the p384 human-proof
  consultation was recorded additively in the exposure ledger; decision 0002 adopts the
  standing rule against future human-proof consultation; and the montmul width 4–9 verbatim
  verdict lines and memory scaling were recorded from stored transcripts. **Limit:** no new
  proof run, coverage cell or synthesis claim.
- **Shape-tested reserve2 selection and jailed run (XCII.678/XCII.679).** Static classification
  of the 36 active reserve ids from the public query shape alone put **3 in scope**
  (`fixed_width_x86_demont_inverse_mod`: `x86.bignum_deamont_p256_alt`, `x86.bignum_deamont_p384`,
  `x86.bignum_deamont_p384_alt`) and 33 out of scope. The preregistration was fixed, hashed and
  OpenTimestamps-stamped before spend; reserve v2 was archived byte-identically; preflight passed
  all five gates; the jailed run completed with **3/3 emitted, 0 refused, 0 crashed**. **Limit:**
  at that point no kernel check was run; `emitted` is not a proof and no coverage/synthesis
  claim was made.
- **Reserve2 kernel residual and ledger erratum (XCII.680/XCII.683).** The sealed kernel check of
  all three emitted answers left `===RESIDUAL===` with the tactic exception
  `Failure("DISCH_TAC")` (**0/3** kernel verdicts); the XCII.683 erratum corrects the hand-typed
  XCII.680 footer to the ledger truth: **15 sessions, 356.592 s, max 61.217 s, nonzero_rc 6**
  (the historical receipt text is untouched). **Limit:** all three ids were already spent and
  development-exposed.
- **Unguarded x86 Montgomery-reduction close (XCII.681).** `MontReductionPlan::unguarded` plus
  the generic unguarded x86 mask/carry and conditional-select (`cmov`) closes fixed the
  `DISCH_TAC` residual without a task-id, modulus-literal or register-literal branch. All three
  reserve2 answers are sealed `CHECKED` (`hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`). **Limit:** no
  human proof file was opened or read (decision 0002); the targets are spent development
  diagnostics.
- **Official-evaluator admission of the three deamont rows (XCII.682).** `x86.bignum_deamont_p256_alt`
  (`45fb3622…`, 7,323 B), `x86.bignum_deamont_p384` (`2a78216c…`, 25,817 B) and
  `x86.bignum_deamont_p384_alt` (`acab67c3…`, 25,821 B) returned `OK` from the unmodified official
  evaluator (2.709 s / 9.494 s / 10.032 s) and `PASS 1,2,3`, `NHYPS 0`, `NFREES 0` in the
  dependency-closed replay. Ledger **276 → 279/898** (x86 148 → 151/435, unsupported 622 → 619,
  generated 232 → 235, structural 126 → 129, solver-free 207 → 210, official-evaluator `OK`
  275 → 278); all three are `official_accepted`, `currently_admissible=yes`,
  `dependency_closed=yes`, `currently_reproducible=yes`, with `human_proof_consulted=no`.
  **Limit:** development-exposed, not blind, sealed or independent synthesis.
- **Sealed-results schema and OTS status (XCII.683).** `sealed_bench` renamed the
  emitter-only outcome `proved` → `emitted` and added the separate `kernel_verdict` column;
  `sealed_report` (native `src/bin/sealed_report.rs`; frozen retain oracle `tools/sealed_report.py` read-only for parity) reads legacy `proved` through an alias while new output is `emitted`;
  a normalized reserve2 companion CSV (all 3 `emitted`, `kernel_verdict=residual`) was published
  without modifying the historical results CSV. OTS upgrade succeeded on scratch copies but
  `ots verify` failed for lack of a Bitcoin node, so the reserve2 preregistration and reserve
  archive attestations remain **pending/unverified** and the originals are untouched. **Limit:**
  no blockchain confirmation is claimed.
- **Shape-tested reserve scope and default-deny proof access (XCII.684).**
  `research/axis-a/reserve-shape-witnesses.json` records kernel-checked same-shape witnesses;
  only `fixed_width_x86_demont_inverse_mod` has witnesses. Rechecking the **33 active** reserve
  ids gives **0 in scope** and `spend_permitted=false` (no spend); the future reserve3 selector
  refuses unwitnessed selection. The native `proof_access` binary (`tools/proof_access.py` retained read-only as a frozen oracle) locked **1,393 files / 7 directories**
  (mode 000) across the human-proof roots; every `unlock`/`unlock-run` requires reason and
  operator and appends a JSONL exposure record before permissions are relaxed, and `unlock-run`
  re-locks automatically. The exposure log is empty (0 records) and the tree is locked. Tests
  cover default denial, fail-closed logging, auto-relock and the two adapter-needing tools (via
  temporary exposure logs). **Limit:** owner-level permission locking, not mandatory access
  control; a deliberate `chmod` or copy outside the roots is still possible and is an override.
- **0.5.6 release preparation and refreeze (XCII.685).** `Cargo.toml`/`Cargo.lock` bumped to
  `0.5.6`; release binaries rebuilt and refrozen deterministically with content-addressed
  artifacts; the 279-row emission census refreshed (`matches` yes 233 / no 46, unchanged; only
  identity columns moved); evidence dimensions unchanged (0); the five stale `src/tools/emit.rs`
  hashes in the construction records were refreshed and `hand-choices.csv` regenerated through
  the tool; README/CHANGELOG/dashboard/CLAIMS updated. No coverage cell moved beyond XCII.682.

## What has been demonstrated through 0.5.5

Between `v0.5.4` and the `v0.5.5` release the following landed. The ledger moves
**274 → 276 / 898 (30.73%) accepted** (**232 generated + 44 transplanted**, **126 structural /
78 ported / 72 mixed**, **207 solver-free / 69 solver-assisted**; **622 unsupported**, **0
failures/superseded**; documented official-evaluator `OK` counter **275/276**), entirely from the
x86 `bignum_demont_p384` and `bignum_demont_p384_alt` official-evaluator admissions
(XCII.667/XCII.668); x86 is **148/435**. No synthesis, blind or independent-construction claim
is made.

- **`cmadd` register/span/order genericity (XCII.661–XCII.665).** The `cmadd` route is now
  register-role parametric (5/5 register permutations kernel-checked), decodes the statement's
  nonoverlapping code span into a proved span-specific bound helper (5/5), and canonicalises
  schedule order (moved-load fix XCII.665). The original emitted answer `316f7887…` (249,701 B)
  is byte-identical. On the XCII.655 held-out population the route moves from **2/18** to
  **18/18** kernel-checked (register 5/5, schedule 12/12, substitution 1/1; `hyp=0`, `frees=0`,
  `axiom_mask=[1,2,3]`, object-bound). Only schedule reordering is fresh held-out evidence:
  the register-permutation 5/5 and substitution 1/1 sets are exhaustive sets already used in
  XCII.655 and are development-exposed development results, not fresh held-out operators.
  **Limit:** templated route with **4 routine-specific
  hand-authored texts and 4 decisions**, development-exposed variants; mutation robustness, not
  synthesis or coverage.
- **Fresh-seed `cmadd` schedule population (XCII.664/XCII.666).** Fresh held-out cmadd
  evidence is **schedule reordering only**: XCII.664 checked **11/12** before the XCII.665
  moved-load fix, and XCII.666 checked **20/20** after it (seed 6662; 20 distinct new
  schedule-reordering objects emitted **20/20** and kernel-checked **20/20**, `hyp=0`,
  `frees=0`, `axiom_mask=[1,2,3]`, verdict object bound; inner kernel rc=0; expected outer
  adjudicator `ObjectMismatch` rc=5). The 20 fresh objects were checked through **12 distinct
  proof answer files** (groups 5/3/2/2). Register permutations 5/5 and substitution 1/1 were
  skipped as duplicates of the XCII.655 exhaustive sets and are development results, not fresh
  held-out operators. **Limit:** development-exposed templated mutation sweep, not a sealed
  synthesis result.
- **x86 `bignum_demont_p384` and `bignum_demont_p384_alt` admitted (XCII.667/XCII.668).** A
  decoded shift-cancel construction (no task-id or modulus-literal branch) emitted
  `b9e361d0…` (4,314 B) and `c493b8ce…` (4,318 B); both are sealed `CHECKED` (`hyp=0`,
  `frees=0`, `axiom_mask=[1,2,3]`), return `OK` from the unmodified official evaluator
  (6.997 s / 7.614 s), and replay `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`. Ledger **274 → 276/898**
  (x86 146 → 148/435, unsupported 624 → 622); both rows are `official_accepted`,
  solver-free, measured `structural`, `generated`, `currently_admissible=yes`,
  `currently_reproducible=yes`, `dependency_closed=yes`. **Limit:** both rows are
  **development-exposed**, and the construction records record **`human_proof_consulted=yes`**
  (the human proof was read read-only during diagnosis; `method=emitter`,
  `independently_constructed=false`), and the decoded shift-cancel decoder was built with
  that consultation; decision 0002 records the standing rule against human-proof consultation
  for future constructors, with XCII.667 the last consulted case. Not clean or sealed.
- **x86 `bignum_madd` schedule verification, fix and rebuilt-refrozen fresh-seed sweep
  (XCII.669–XCII.672).** XCII.669 verified the XCII.464 schedule population and the XCII.670
  decoded schedule-order normalisation fixed the failing order variants; XCII.671 stopped at the
  resource gate with no run and is recorded as blocked. Under the rebuilt/refrozen engine,
  XCII.672 re-checked **16/16** previously passing XCII.669 variants (Part B, not fresh) and
  separately checked a fresh post-fix schedule population **20/20** (Part C, seed 6721;
  `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`, object-bound; outer adjudicator `ObjectMismatch`
  rc=5 expected, inner kernel rc=0). The 20 fresh objects produced **5 distinct canonical proof
  answer files** (groups 8/4/3/3/2). **36/36** is only the sum of 16 Part B re-checks + 20 fresh
  objects, not a fresh-seed claim. The original `madd` answer `ac6c4c0e…` (169,177 B) is
  unchanged. **Limit:** development-exposed mutation robustness, not benchmark coverage or
  synthesis.
- **0.5.5 release preparation and refreeze (XCII.673).** The 276-row emission census was
  refreshed (`matches` yes 230 / no 46, unchanged; only identity columns moved plus `--develop`
  on the two p384 commands), evidence dimensions stayed unchanged, the p384 construction-record
  stale `src/tools/emit.rs` evidence hash was refreshed and the derived `hand-choices.csv` ledger
  regenerated, and the release engine was rebuilt and refrozen with content-addressed artifacts.

## What has been demonstrated through 0.5.4

Between `v0.5.3` and the `v0.5.4` release the following landed. The ledger is unchanged
(**274 / 898** accepted, **230 generated + 44 transplanted**, **124 structural / 78 ported /
72 mixed**, **205 solver-free / 69 solver-assisted**; documented official-evaluator `OK` counter
**273/274**), and no new coverage row or proof row was added. Each item states its limit.

- **Rust↔Lean checker language divergences closed (XCII.651).** The Rust native checker now
  rejects a forward premise reference, a trailing LRAT space, and an empty LRAT deletion
  `d 0`, matching the Lean model; the three XCII.627 divergences are re-run to zero with valid
  controls still accepted. **Limit:** executable Rust⇒Lean refinement remains conditional on
  assumptions A1–A11 and G3; bidirectional equivalence is not claimed (Rust remains stricter
  on repeated identical literals).
- **Typed `cmadd` route gate (XCII.652).** The route is selected by the parsed `highdigits`
  closure shape and role binding rather than raw `highdigits` substring containment; perturbed
  or token-only queries are refused with a structural reason, and the emitted answer
  `316f7887…` (249,701 B) is unchanged.
- **`cmadd` construction record and exposure investigation (XCII.653).** The record is
  `method=templated`, `independently_constructed=false`, with **4 routine-specific
  hand-authored texts** and **4 decisions**, exposure `development-exposed`; all **444**
  sealed manifest/log files record `reachable=no read=no` for the upstream proof. **Limit:**
  absence of recorded reads is not proof of no consultation (sealed-capture scope, no
  interactive-access logs); templated, not synthesis.
- **Held-out `cmadd` mutation generality is weak (XCII.655).** 18/18 mutated objects emitted,
  only **2/18** kernel-checked (register 0/5, schedule 2/12, substitution 0/1); 16/18 left
  residual goals. **Limit:** a weak generality signal for the templated route, not coverage or
  independent construction.
- **Refrozen sealed engine and automatic harness accounting (XCII.654/XCII.654b).** Release
  binaries pinned in `research/sealed/frozen.json` and the artifact store; `cap.sh` emits
  `elapsed_s` and optional JSONL ledger, and the native `session_budget` binary writes the automatic session/
  wall-time footer. **Limit:** the historical XCII.632/637/638 session counts are lower bounds
  and their elapsed time is not recoverable (XCII.654b).
- **Provenance decisions and mirror provenance (XCII.656).** Canonical history is the
  unrewritten local/Gitea graph; Hugging Face is a deterministic rewritten mirror with a
  1,470-pair map (`research/hf-mirror-map.json`) and an OpenTimestamps proof that carried
  pending attestations at stamp time; construction records carry agent involvement. **Limit:**
  no blockchain anchor claimed yet.
- **Shared committed Montgomery telescope library and widths 4–9 closure record (XCII.657).**
  The telescope/carry helpers are committed and rebuilt from committed sources; montmul widths
  4–9 closure from XCII.637/638 is **hand-guided** via those committed OCaml helpers, not the
  Rust emitter, and the dev-row census labels those rows "never emitted", not "drifted".
  **Limit:** development corpus only, not benchmark coverage or synthesis. Dashboard reserve-spend status is derived from the spend file
  (4 spent, 36 active; **0 proved / 4 refused** in the first preregistered run).
- **Bounded literature sweep with 15 verified sources (XCII.658).** Prior art is verified for
  checker refinement, machine-code arithmetic proofs/synthesis, equivalence/e-graphs and
  preregistered/contamination-aware evaluation. **Limit:** no independent benchmark run, no
  frontier-superiority claim, and standard mathematics is not claimed as novel.

## What has been demonstrated through 0.5.3

Between `v0.5.1` and the `v0.5.3` release the following landed. Each item states its limit;
the ledger now stands at **274 / 898** accepted (`status = official_accepted`; the separate
documented official-evaluator `OK` counter is **273/274**), with **230 generated + 44
transplanted**, **124 structural / 78 ported / 72 mixed**, and **205 solver-free / 69
solver-assisted**. Items that add rows say so.

- **x86 `bignum_cmadd` enters the ledger through the official evaluator (XCII.635/XCII.636).**
  The `cmadd` obligations were closed in the kernel (`MIN p n = 1` last, XCII.634), wired
  into the production emitter, and the emitted 249,701-byte answer `316f7887…` is sealed
  `CHECKED` (`hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`) and returns `OK` from the unmodified
  official evaluator; dependency-closed replay is `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`.
  Ledger admission moves 272 → 273. **Limit:** the emitter route is templated, not
  independent synthesis; the row is development-exposed.
- **x86 `bignum_demont_p256` enters the ledger (XCII.649).** The 1,970-byte answer
  `1cf34f3b…` is `OK` under the unmodified official evaluator and `PASS 1,2,3`, `NHYPS 0`,
  `NFREES 0` in the genuine stamped session; ledger **273 → 274/898** (x86 146/435,
  unsupported 624), measured `mixed`, `generated`, solver-free, `currently_admissible=yes`,
  `currently_reproducible=yes`, `dependency_closed=yes`. **Limit:** development-exposed;
  no sealed claim.
- **The shared word-to-integer bridge is versioned and general (XCII.602/XCII.606/XCII.612/XCII.645).**
  `research/dev-corpus/shared/x25_bridge.ml` transfers decoded add-with-carry /
  subtract-with-borrow equations into natural-number conservation laws with typed
  failures, a dependency filter, goal-directed facts, per-obligation counters and an
  explicit grammar; it accepts exact numeral power atoms (`&N pow M`, `&(B EXP M)`).
  Live transfer is mod **18/18**, ARM demont **16/16**, private madd **100/100**, and the
  ARM `sfs15_n5` family moves from `considered=0 skipped=20` to **20/20**. **Limit:** a
  development-corpus helper; by itself it adds no benchmark coverage.
- **Exact certificate discovery, obstruction witness and minimal required relationships (XCII.600/XCII.604/XCII.615/XCII.630/XCII.647/XCII.648).**
  Rational solutions become denominator-cleared integer certificates `D*e = Σ μ_i f_i`;
  sparse elimination has preventative bit checks and typed budgets (eliminations,
  fill-in, coefficient bits); out-of-span targets yield an exact rational right-nullspace
  witness; and a deterministic deletion pass returns an inclusion-minimal set of new
  `atom = 0` relationships that derives the target. The live accumulator path uses the
  finder when it certifies integrally and replays. **Limit:** QQ linear fragment only;
  outside it or over budget is a typed refusal.
- **Development-corpus Montgomery progress (XCII.632/XCII.637/XCII.638/XCII.642/XCII.643).**
  All six ARM Montgomery-multiplication widths **4–9** kernel-check with a sealed
  `CheckedVerdict` (`hyp=0`, `frees=0`, `mask=[1,2,3]`; width 9 under a recorded 6 G cap);
  all six ARM special-form reduction routines (`sfs15`/`sfs32`, n=5,6,7) are `CHECKED`
  (6/6). The x86 `lg`/`adx` reduction-family representatives are **REFUSED**
  (`TacticException: NO_TAC`). **Limit:** private development corpus, not benchmark
  coverage; the x86 reduction family remains open.
- **Schedule normalisation and a canonical relational IR (XCII.626/XCII.644).**
  `relational_ir.rs` defines a typed, instruction-syntax-independent weighted-limb IR,
  and `schedule.rs` provides proof-producing normalisation over independent operations
  with typed register/flag/memory/control-flow obligations and a conservative effect
  model. **Limit:** no emitted answer or coverage changes; schedule-independent
  construction is not established.
- **n25519 arithmetic composition is kernel-checked up to the five-round lemma (XCII.618/XCII.646).**
  `REDUCE_STEP_ARITH` and its 25519 instance, the split-round lemma, the five-round
  Horner composition `FIVE_ROUND_ARITH`/`FIVE_ROUND_ARITH_25519`, shift splits, tail
  multiply, borrow add-back and top-bit restore all kernel-check with mask `[1,2,3]`
  and no HOL hypotheses. **Limit:** no emitter answer and no instruction-level x86
  closure; both `madd_n25519` siblings still refuse and **no closure is claimed**.
- **`PASS_CLOSE_TACTIC` is assembled from extracted primitives (XCII.650).** Fourteen
  reusable HOL Light arithmetic primitives live in `pass_close_primitives.rs`, and
  `PASS_CLOSE_TACTIC` drops from 791 to **394 lines** with the emitted x86 `madd`
  answer byte-identical. **Limit:** routine-specific hand-authored text remains **1**;
  the remaining selectors / term destructuring / `TOTAL_EQ` glue rewrite (T11.104.16)
  is open.
- **Evaluation integrity: reserve, disclosure, wording and dashboards (XCII.599/XCII.603/XCII.628/XCII.629/XCII.639/XCII.640/XCII.641).**
  The 82 disclosed rows are recorded `development-exposed`; a 40-task protected,
  development-excluded reserve is tracked and fail-closed in `sealed-eval`/`spent`
  modes; the first preregistered jailed reserve run completed with **0 proved, 4 refused,
  0 crashed** (no kernel check run; public-enumeration relaxation recorded); the
  successful sealed banner is now `CHECKED` with historical `ADMITTED` accepted by
  parsers; and the dashboard/CLAIMS metrics block is generated and drift-checked.
  **Limit:** only the first reserve run exists, and it produced no proof.
- **Rust-checker refinement obligation is stated with three counterexamples (XCII.627).**
  The Lean model has a checked soundness theorem (`Ale04.checkStr_sound`) and agrees
  with the Rust checker on committed fixtures, but the unconditional "Rust accepts ⇒
  model accepts" implication is **false today**: three concrete divergences are
  recorded (forward reference, trailing space, `d 0`) and the refinement is stated
  under explicit assumptions A2/A4/A6. **Limit:** executable refinement is still open;
  no formal Rust-checker soundness is claimed.

- **A register-renamed sibling transfers (kernel-checked).** With the unmodified close and no
  `pass_close.rs` change, the x86 `madd` route emits a 169177-byte answer for a same-shape variant
  that renames five of the eight internal role registers. Its sealed `CheckedVerdict` has `hyp=0`,
  `frees=0`, `axiom_mask=[1,2,3]`, the frozen conclusion `00dd0e49…` and object `0d0f2e9d…`.
  Strict admission is refused only by `ObjectMismatch` against the pinned original object
  `2cd7c6ce…` — an artifact-identity gate, not a close failure. **Limit:** this is a generality
  test, not independent synthesis; `independently_constructed` stays false. The all-eight-role
  variant A is now **kernel-checked** as well: it emits the deterministic 169177-byte answer
  `7bc1cf8f…`, the sealed kernel returns `===CLOSED===`/`status=checked` with `hyp=0`, `frees=0`,
  `axiom_mask=[1,2,3]`, conclusion `00dd0e49…` and object `5270f8bd…`, and strict admission is
  refused only by `ObjectMismatch` against the pinned original object `2cd7c6ce…`; `pass_close.rs`
  was not modified ([`xcii460`](research/receipts/xcii460-sibling-transfer.md),
  [`xcii474`](research/receipts/xcii474-kernel-variant-checks.md)).
- **The evidence bundle is tracked and role-bound.** `object.o` is in git, and `--check-bundle`
  now requires the answer, object, statement, verdict and decompressed transcript to be the files
  whose digests equal the manifest's anchor digests. The committed bundle passes (`files 6`), five
  tampering controls are refused by name, and a fresh-checkout CI step runs the check offline
  ([`xcii454`](research/receipts/xcii454-evidence-binding.md)).
- **Stored-limb and sequential assembly are typed and general.** A general
  `base + index*stride` stored-limb channel lifts `adc [addr], r` and composes the exact recurrence
  `z' + B*c_out = z + r + c_in`; a separate module orders disjoint phases from the decoded control
  flow and checks the `0 -> 1` handoff (accumulator, carry and stored limb) for `cmadd`. The order
  test feeds the phases in reverse and still recovers `principal -> tail`. **Limit:** no `cmadd`
  answer is emitted, so this is typed/certificate-level work only — no HOL run and no kernel
  verdict ([`xcii456`](research/receipts/xcii456-cmadd-tail-channel.md),
  [`xcii457`](research/receipts/xcii457-cmadd-sequential.md)).
- **The n25519 residual is smaller and named.** The product-plus-addend identity, the Horner
  composition law (`MOD_STEP`), the two conditional-round ring steps (`RING_HIGH`, `RING_LOW`)
  and `+n` idempotence (`MOD_ADD_SELF`) are kernel-checked with mask `[1,2,3]`, and a word-level
  replay checks the reduction over 200005 cases. **Limit:** `REDUCE_STEP_ARITH`, its five-round
  application and the instruction-level x86 simulation remain open; both `madd_n25519` siblings
  still refuse, and **no closure is claimed**
  ([`xcii455`](research/receipts/xcii455-modular-close.md)).
- **Claims are checked against bytes, in CI.** Commit subjects can no longer use `prove (` or a
  bare admission banner as authority: a closure or admission claim must bind an evidence file and
  digest, and an admission must validate a `bound-observation/v1` record. A new `claim-authority`
  CI job audits every commit since the latest `v*` tag with no grandfather list; the
  `v0.5.1..HEAD` range passed (11 commits at the receipt's HEAD), and a negative-control `close`
  subject is refused with `subject-claim-without-verdict`
  ([`xcii458`](research/receipts/xcii458-claim-authority.md),
  [`xcii459`](research/receipts/xcii459-claim-ci.md)).
- **Record-level strict admission from the historical capture (XCII.473).** A
  `bound-observation/v1` record was reconstructed from the existing sealed x86 `madd` capture with
  no new HOL run; `--admit-observation` exits 0 and prints `admitted 1`, re-hashing the artifact,
  statement, certificate, semantics, target manifest and transcript. **Limit:** the global fold/table
  still refuses — the accepted-identity audit names answer `1e78c583…` while the capture checked
  `ac6c4c0e…`, so the record's certificate is `certificate-no-recorded-emission-row`, and production
  table generation is blocked by an unrelated stale `xcii329` engine binding. This is a *historical
  capture binding*, not a current-artifact reproduction; `evidence_key`/table admission remains
  outstanding ([`xcii473`](research/receipts/xcii473-strict-admission-from-capture.md)).
- **Both crate digests are OpenTimestamps-anchored (XCII.465).** `tekmerion-0.5.0.sha256.ots`
  (840 B) and `tekmerion-0.5.1.sha256.ots` (875 B) are committed, and their manifests record
  `status: complete`; the crate digests are unchanged. **Limit:** the proofs carried pending
  calendar attestations at stamp time (`ots verify` must be re-run after Bitcoin confirmation), and
  no signature is claimed; tag signing remains blocked because no secret key exists
  (`git tag -v v0.5.1` → `no signature found`)
  ([`xcii465`](research/receipts/xcii465-ots-anchors.md)).
- **The 50 register-renaming variants are kernel-checked, and a mutation sweep separates layout
  from arithmetic (XCII.464, XCII.474).** A seeded set of 50 register-renaming variants of x86
  `madd` was run under two queries: with the frozen statement, **23/50** emit and **27/50** are
  refused (`exit-offset-mismatch`, because ±1-byte REX changes move the pinned `pc+0x84` off an
  instruction boundary); with a mechanically generated query that changes only the `(word pc,span)`
  and `pc+exit` numerals, **50/50** emit. All **50/50** generated-query variants now return
  `===CLOSED===` and `===VERDICT=== status=checked` with `hyp=0`, `frees=0`, `axiom_mask=1,2,3`,
  no residual and no tactic exception — so this is no longer emission-only. Strict admission admits
  **0**: 27 are refused `ConclusionMismatch` (the generated query names exit `pc+0x83`/`pc+0x85`,
  so the conclusion digest differs) and 23 `ObjectMismatch` (frozen query, pinned original object).
  These are **identity-binding refusals, not proof failures**: the variants are different executable
  objects and the generated query re-derives the layout numerals.
  The runs used a calibrated **3 G** cap (≈5× the measured 473–571 MB group peak; the
  3 × 3 G = 9 GiB availability gate held), sequentially, with **no cap fired and no OOM**
  ([`xcii474`](research/receipts/xcii474-kernel-variant-checks.md)).
  **Mutation operators (XCII.464, XCII.482, XCII.510, generated-query arm):** register permutation **50/50**
  emitted and **50/50** kernel-checked with a per-variant verdict. Independent-instruction schedule
  reordering is **50/50** emitted after the CFG-nesting loop fix and the copy-propagation pass;
  **23/50 carry a per-variant kernel verdict**, while **27/50 carried the standard answer
  (`ac6c4c0e…`) and therefore a transferred status, not an executable-specific check**. The held-out
  seed (XCII.533/542) re-ran five of those transferred objects and they **fail** in the kernel, so
  the honest development-population count is **23 schedule checked + 27 transferred/unverified**,
  not 50/50.
  Instruction substitution (`xor r,r`↔`mov r,0`, `lea`→adds) is **50/50** emitted after the `lea`
  normalisation, the two-operand address build, the xor-only entry fix and the pointer-fact
  derivation, and **50/50 are kernel-checked** (`status=checked`, `hyp=0`, `frees=0`, mask
  `1,2,3`). **Honest total: 123 of the 150 development variants have a per-variant kernel verdict;
  the other 27 are transferred and are recorded as `emitted-unchecked (transferred)`**
  ([`xcii542`](research/receipts/xcii542-verdict-transfer.md)).
  **Held-out seed (XCII.533):** all **150** attempted with a pre-run freeze (emitter `a81d2bd1…`,
  `pass_close.rs` `627134d2…`, revision `12db16a`). Register renaming **50/50** checked on unseen
  objects; instruction substitution **50/50**; schedule reordering **25/50 (50%)** with 25 tactic
  exceptions. Total **125/150 checked**, 0 crashes. The fresh-seed schedule failures show that the
  earlier 50/50 was partly fitted to the development shapes. The frozen-query substitution arm
  emits **0/50**. **Next honest seeds (XCII.545/548):** seed 5334 checks **14/50 (28%)**; the
  single-engine seed-5335 schedule population checks **29/50 (58%)**, so held-out reordering sits in a
  **28%–58% range** (5332 and 5334 are development-exposed). Deduplication leaves register **50/50**
  and substitution **29/29** on unique objects — the 100% figures stand — while schedule falls to
  **15/34** on unique objects. The failure mode is the exit close (`dest_eq`/`hd`), not the loop
  induction. Five semantic controls per operator pass. **Scheduling, not register renaming, is the step that
  separates a template from a method.** The sweep manifest pins `pass_close.rs` (`27ffd799…`) and the
  sweep-era emitter (`1f7170b5…`). **Limit:** this is a generality/robustness test, not independent
  synthesis; `independently_constructed` stays false, and coverage does not change
  ([`xcii464`](research/receipts/xcii464-register-mutations.md),
  [`xcii482`](research/receipts/xcii482-loop-identity-transfer.md)).
- **The Rust checker's trust base is audited (XCII.467).** An explicit TCB audit records that **no
  executable soundness theorem exists** for the native Rust checker: the Lean theorems
  (`Cert.checked_sound`, `Cert.theorem1`, `G1`, `Ale04.checkStr_sound`, …) are about Lean definitions
  and model functions, not the Rust binary or compiled machine code; acceptance is connected to
  validity only by the open assumptions A2/A6 and by testing. This restates the existing trust
  boundary and adds no new result
  ([`xcii467`](research/assessments/xcii467-rust-checker-tcb.md)).
- **Development tooling for evidence review (XCII.469–XCII.472; API exposure XCII.711).** Four
  development-only tools read committed evidence and add no proof, admission or authority: a
  typed-claim assessor (native `claim_assessment`, `src/bin/claim_assessment.rs`, `tekmerion.claim/1`; the variant-A
  generalisation fixture returns `UNRESOLVED` with `no-checked-verdict`, and the x86 checked-claim
  fixture is `STALE` at the current tree because its construction-record digest changed), a
  content-addressed append-only failure store (`dev/failure_store/`, empirical negatives only), a
  scoped read-only reference CLI over the assurance tools (native `tekmerion_api`, `src/bin/tekmerion_api.rs`, fourteen JSON
  operations, `suggestions_are_evidence: false`; version `1.2.0` adds thin structured wrappers
  `proof.check` over the shipped `target/debug/refcheck`, `proof.adjudicate` over
  `target/debug/adjudicate`, `certificate.synthesize` over the existing deterministic N2 CEGIS
  pilot `target/debug/cegis` for fixed submitted goals only, `obstruction.analyze` over typed claim
  residuals/failure-store records/obligations context, and `verification.diagnostics` over
  `target/debug/obligations --json` and coverage-summary consistency), and a deterministic advisory
  research scheduler (`dev/research_scheduler/`, uncalibrated priors, zero certified
  impossibilities). **Limit:** none runs a kernel, changes coverage, or promotes a suggestion to
  evidence; the API is a local reference CLI, not a network service or live mathematical reasoning
  service, and the CEGIS pilot is not arbitrary theorem proving
  ([`xcii469`](research/assessments/xcii469-claim-assessment.md),
  [`xcii470`](research/assessments/xcii470-failure-store.md),
  [`xcii471`](research/assessments/xcii471-ai-api.md),
  [`xcii472`](research/assessments/xcii472-research-scheduler.md),
  [`xcii711`](research/receipts/xcii711-ai-api-capability-exposure.md)).

## Results

The results below are repository-recorded experiments, not independently reproduced findings. Each number has a defined workload, accounting boundary and linked receipt.

| Result | Measured outcome | Scope |
| --- | ---: | --- |
| Functional-correctness synthesis | **136 / 898** generated text-structural answers under the token-level detector's ordered-token rule (15.0%): the ledger holds **138** `provenance=structural` accepted answers, less the disclosed staged-proof port `arm.bignum_mul_4_8` and the templated x86 `bignum_madd` close (neither counts as generated text-structural). Reckoned over the earlier 255-row census the same rule gave **116** measured / **115** generated — a different population, not a contradiction — plus **78** accepted text-ports and **72** ambiguous (`mixed`); **288** accepted in the ledger (**Counter 1 — ledger accepted rows = 288/898**; `status = official_accepted`, retrospective development mode; **Counter 2 — documented official-evaluator `OK` runs = 287/288**), the 256th being the emitter-reproduced x86 `bignum_madd` close ([`xcii438`](research/receipts/xcii438-emitter-closing.md), re-run [`xcii440`](research/receipts/xcii440-independent-rerun.md)) then the five Montgomery reduction closes `arm.bignum_demont_p256`/`arm.bignum_demont_sm2`/`arm.bignum_demont_p521`/`x86.bignum_demont_p256_alt`/`arm.bignum_demont_p256k1` ([`xcii564`](research/receipts/xcii564-official-eval-demont.md), [`xcii569`](research/receipts/xcii569-p521-coverage.md), [`xcii571`](research/receipts/xcii571-x86-coverage.md), [`xcii584`](research/receipts/xcii584-p256k1-coverage.md)), plus the four XCII.591 development-exposed closes `x86.bignum_demont_sm2`/`x86.bignum_mod_sm2_4`/`arm.bignum_optneg_sm2`/`x86.bignum_optneg_p25519` ([`xcii592`](research/receipts/xcii592-dev-admission.md)), plus the remaining `x86.bignum_optneg_sm2` development-exposed close ([`xcii593`](research/receipts/xcii593-disclosed-remainder.md)), plus the six XCII.594 group-moduli closes `arm.mod_m25519_4`/`arm.mod_n256k1_4`/`arm.mod_nsm2_4`/`x86.mod_m25519_4`/`x86.mod_n256k1_4`/`x86.mod_nsm2_4` ([`xcii594`](research/receipts/xcii594-moduli.md)), plus the x86 `bignum_cmadd` close ([`xcii635`](research/receipts/xcii635-cmadd-emitter.md), [`xcii636`](research/receipts/xcii636-cmadd-coverage.md)), plus the x86 `bignum_demont_p256` close ([`xcii649`](research/receipts/xcii649-demont-p256-coverage.md)), plus the x86 `bignum_demont_p384` and `bignum_demont_p384_alt` closes ([`xcii668`](research/receipts/xcii668-p384-admission.md)), plus the three x86 `bignum_deamont` reserve2 closes ([`xcii682`](research/receipts/xcii682-deamont-admission.md)), plus the four decision-0042/0043 lifecycle admissions ([`t11_139`](research/receipts/t11_139_admission_lifecycle.md)) the three T11.139.35 admissions `x86.bignum_tomont_p256_alt`/`x86.bignum_cmul_p256`/`x86.bignum_cmul_p256_alt` ([`t11_139`](research/receipts/t11_139_admission35.md)), the T11.140.1 admission `x86.bignum_cmul_p384_alt` ([`t11_140`](research/receipts/t11_140_candidate_and_population_audit.md)) and the T11.142.5 admission `x86.bignum_tomont_p384` ([`t11_139`](research/receipts/t11_139_admission_lifecycle.md)). Ledger: `construction` **244 generated / 44 transplanted / 0 unrecorded**; provenance **138 structural / 78 ported / 72 mixed**; solver **212 solver-free / 76 solver-assisted** | Ledger admission (`status = official_accepted`; 288/288) with the separate official-evaluator counter at **287/288** (only the sealed `x86.bignum_madd` `CheckedVerdict` is outside it); provenance from the token-level detector (ordered-token coverage). Proof-DAG corroboration exists for only 13 tasks (ports at exactly 1.0, `sqr_4_8` at 0.34) — see xcii37 |
| ARM Curve25519 subtraction | **0.6894×** the expert's task cost | Both proofs on Tekmerion's simulation engine |
| ARM P-521 addition | **112.66×** fewer strict inferences | Against Tekmerion's historical SAT-based route (421,975,664 → 3,745,339; receipts `lxxii`, `lxxxvi`); no external SAT solver is invoked — re-proved with CaDiCaL replaced by an exit-127 shim (`lxxxvi`) |
| Abstract certificate soundness | **Proved in Lean 4** | Modelled word-logic fragment, not the Rust executable |

### Arithmetic structure compilation

Multi-precision arithmetic exposes information that is expensive to rediscover through generic proof search: a carry chain has a weighted integer interpretation; a borrow reveals an order relation; a reduction mask encodes a modular residue.

Tekmerion extracts such structure from the proof state and constructs explicit, kernel-checked arithmetic witnesses. Unsupported shapes fall back or are refused; recognising a shape is not itself a proof of its correctness.

For ARM Curve25519, the measured task-only primitive HOL Light inference counts are:

| Routine | Human reference | Human on Tekmerion's engine | Generated on Tekmerion's engine |
| --- | ---: | ---: | ---: |
| Addition | 1,848,494 | 1,576,920 | **740,901** |
| Subtraction | 1,283,174 | 991,532 | **683,597** |
| Negation | 721,473 | 562,053 | 688,058 |

On the equal-engine comparison — task-only inferences for each proof body, with the human proof replayed on Tekmerion's simulation engine — addition and subtraction are both cheaper than the human proof: addition **740,901** vs 1,576,920 (**0.4698×**) and subtraction **683,597** vs 991,532 (**0.6894×**). Addition is now the cheapest by ratio; negation is still more expensive at 688,058 vs 562,053 (**1.2242×**). These are task-only counts: the add strict total including support is 2,314,256 and is not comparable to a task-only human figure. Human cells are from receipts `xxxiv` (addition, negation) and `xxxviii` (subtraction); the generated cells are from `lix` (addition), `xl` (subtraction) and `xxxiv` (negation), and were re-measured at the current HEAD in `lxxxvi`.

The subtraction borrow characterisation itself requires 4,050 inferences, versus 241,546 for the reference `DECARRY` setup. Supporting lemmas are charged separately. The four-lemma provenance charge reported in the release is not a bound on the entire transitive support closure.

The P-521 seeded arithmetic route reduces the strict count for ARM addition from 421,975,664 to 3,745,339 with no external SAT solver invoked: the route completes at the same strict count when `cadical` is replaced on `PATH` by a shim that exits 127, and the shim is never called (receipt `lxxxvi`). CaDiCaL 3.1.0 is installed on this host, so the earlier "solver absent" basis in receipt `lxxii` §3 is superseded. Route-specific support assembly subsequently removed the additional support-library cost imposed on the three measured Curve25519 routes.

These are inference counts, not wall-clock speedups. The routines were used during development; generalisation to sealed, unseen families remains an open experiment.

**Development-only modular closure (2026-12-23; not a coverage or kernel verdict).** On the saved development `tomont_p384` refusal dump, an exact integer modular closure modulo p384 closes offline in about 7 s over the 322 working+derived rows with 22 multipliers independently checked (receipt [`t11_137_2_modular_closure_solve.md`](research/receipts/t11_137_2_modular_closure_solve.md)). A root-state experiment that dumped the bridge before the first split (39,981 B) previously left 14 exact remainders in `--mode modular` (262 rows, basis 203) and 1 (`&synthetic rem_32(sum_s37)`) in `--mode joint` (288 rows, basis 228); that root remainder failure is **superseded** by generic tightening of synthetic quotient/remainder bounds from the source atom's actual bounds: with `rem_32(sum_s37)` bounded `0..1` and `quo_32(sum_s37)` bounded `0..0`, `--mode joint` now closes the root with 3 verified multipliers over 290 rows (basis 229), forcing `carry_s48=0` and `&synthetic rem_32(sum_s37)=0` (equivalent to `carry_s36=0` via rows 145/269). The decoded ARM development `tomont_p384` routine was simulated with the native decoded-code interpreter over 3007 inputs (extremes plus random and branch-focused samples): `carry_s36` was 0 in every sample, while `carry_s48` is **not** globally 0 (2505 ones; 0 on all 500 `a < p` branch samples). Adding `carry_s36=1` to the root dump is linearly infeasible with an independently verified exact rational certificate whose weighted sum is `0 <= -1` (10 equality rows, 19 bound inequalities; no certificate without the assumption). Solver wiring (receipts [`t11_137_2_root_and_rows.md`](research/receipts/t11_137_2_root_and_rows.md), [`t11_137_2_carry_s36_contradiction.md`](research/receipts/t11_137_2_carry_s36_contradiction.md)) is now live in the OCaml bridge before splits together with carry-chain telescoping and select resolution, and the Rust production preflight runs the certified propagation engine on decoded facts ([`t11_127_1_7_9_proper_completion.md`](research/receipts/t11_127_1_7_9_proper_completion.md)): generic selftest `checks=389 failures=0`; `dev_real_p384` is kernel-checked with 4 outer branches, 0 split nodes and 0 binary atoms per branch (200.6 s, peak RSS 306,148 KB); development `tomont_p384` with the fresh bridge fails closed at `FWD_SPLIT_LIMIT` (12 residual binary atoms, limit 4) in 132.9 s, peak RSS 756,372 KB, no kernel verdict. The forced rows `carry_s48=0`/`carry_s36=0` still have no kernel proof. **Root case-condition correction (2026-12-23; receipt [`t11_125_127_128_completion_audit.md`](research/receipts/t11_125_127_128_completion_audit.md)):** the root dump is inside one case (`a < p` with top limb maximal), and the default pin-forced closure relies on `carry_s48=0`; with `--no-joint-pin-forcing` the root dump does **not** close (288 rows, basis 227, 14 exact remainders; unsplit bad atoms `carry_s48`, `rem_32(sum_s37)`, `quo_32(sum_s37)`), so the other top-level cases and a case-condition field in every dump remain required (T11.137.6). On the committed branch-33 dump, `branch_elim --mode joint` drops the 5 bad binary atoms to 0 (one non-binary residual `quo_32(sum_s157)`) and closes mod p with 20 verified multipliers over 299 rows (basis 231; 299 rows/24 coefficients checked). The T11.118.20 transfer experiment is scoped as **within linear carry arithmetic** (36 generated tasks in three related families), not cross-family; its plan-only output-word write gate is now fail-closed when addressing cannot be resolved (unknown/indexed addressing refused) and keeps resolved routines accepted (`false_accepts=0`; `emit.rs` re-frozen and measurement re-run). The ten width-parametric HOL lemmas (receipt [`t11_118_13_hol_width_lemmas.md`](research/receipts/t11_118_13_hol_width_lemmas.md)) have new proofs but hand-supplied statements under decision 0038, not engine-discovered statements; the 0/10 discovery result came from small base-10/constructed examples and the real-certificate follow-up is recorded as work, not a discovery claim.

**Paired carry inference and live progress (2026-12-24b; receipt [`t11_138_paired_carry_inference.md`](research/receipts/t11_138_paired_carry_inference.md)).** The OCaml bridge now groups leftover 0/1 residual atoms by residual coefficient modulo the candidate modulus (ordered by bound width, widest first), tests every 0/1 assignment of each group of at most four atoms by exact integer bounds propagation, replays one kernel interval contradiction per excluded assignment, and derives the shared-sum equality row by binary case analysis with premise hypotheses preserved; the rows are added before any split and `fwd_split_limit=4` stays fail-closed. No atom-name, modulus-literal, target or routine special cases are used. On the new root dump (12 residual binary atoms in six coefficient-mod-p pairs) the rule derives 6 pair facts `a+b=1` and exact modular closure verifies 6 multipliers; on the older root dump it forces both residual atoms to 0 and verifies 2 multipliers; Rust `--mode paired` tests pass 4/4 and the OCaml selftest reports `checks=406 failures=0`. Live with unchanged inputs and caps, `dev_real_p384` remains kernel-checked (4/4/0/0, 202.8 s), while development `tomont_p384` advances from the root refusal (1 outer / 0 completions / max 12 binary atoms, 141 s) to 3 outer branches / 2 completions / 0 split nodes / max 19 binary atoms and refuses later on 6 residual binary atoms (limit 4) in 542.2 s, 985,300 KB sampled peak, 935,148 KB max VmHWM. This is a refusal, not a mathematical infeasibility, and it is **not** a coverage or kernel-verdict claim; the `tomont_p384` obligation remains open.

**Widest-first modular reduction, reduced residuals, parity classes and live progress (2026-12-24d; receipt [`t11_138_widest_first_reduction.md`](research/receipts/t11_138_widest_first_reduction.md)).** `fwd_modular_reduce` now orders atoms by bound width widest first (unbounded widest) so pivots fall on wide atoms, and on a nonzero remainder returns the exact kernel-replayed reduced residual with status `reduced`; `solve_residual` feeds that residual to `bad` and pair inference. The Rust `branch_elim --mode paired` mirror performs the same reduction (ties by atom id) plus parity-aware union-find equivalence/complement classes (canonical representative substitution with exact witness recomputation, fail-closed on mismatch); the OCaml bridge wires `fwd_parity_reduce` with kernel replay of each path relation, preserving hypotheses. Offline: new root 12 atoms -> 6 pair facts closed; old root 2 atoms -> 2 facts closed; the branch-3 refusal dump reduces to 3 atoms (`carry_s67`, `carry_s78`, low-half `sum_s37`) and derives `s78+s67=1` and low-half `=0`, closing with verified multipliers. Parity classes cover 6 classes / 17 atoms (89 -> 78 independent binary decisions overall); residual binary decisions stay 3 -> 3 because modular quotient reduction already collapses dependent atoms, so parity canonicalisation is redundant for these residual supports and is reported as measured, not as added capability. Rust tests pass 5/5 paired + 4/4 conflict + 6/6 branch-elim + 6/6 branch-explain; OCaml selftest reports `checks=420 failures=0`. Live with unchanged inputs/caps: `dev_real_p384` remains kernel-checked (4/4/0/0, 201.8 s, 359,000 KB sampled peak); development `tomont_p384` advances to 19 outer branches / 18 completions / 2 split nodes / max 12 binary atoms and hits the 2800 s inner timeout (`kernel rc=124`; wrapper rc=1, 2,897.3 s, 1,100,980 KB sampled peak, 1,051,572 KB max VmHWM), with no verdict. This is a timeout, not mathematical infeasibility, and **not** a coverage or kernel-verdict claim; the `tomont_p384` obligation remains open.

**Generic bounded timeout-state dump and extended `tomont_p384` run (2026-12-24e; receipt [`t11_138_tomont_timeout_state.md`](research/receipts/t11_138_tomont_timeout_state.md)).** `tools/bridge_fwd_mont.ml` now keeps the latest branch state and writes it through the shared bounded, guarded dump writer on `SIGTERM`/`SIGINT`/`SIGALRM` and at configurable interval/phase points (`TEKMERION_FWD_TIMEOUT_DUMP`, `TEKMERION_FWD_DUMP_INTERVAL`, `TEKMERION_FWD_DUMP_PHASES`); no target/modulus/atom special cases, `fwd_split_limit=4` unchanged. Selftest reports `checks=428 failures=0`. With a 5900 s inner timeout the live development `tomont_p384` run reached 39 outer branches / 38 completions / 4 split nodes / max 12 binary atoms, then wrote the signal-time dump (`55,673 B`, `n_atoms=295 n_rows=333 n_bounds=590 bad=10`, `tag=timeout_signal_-11`, sha256 `8a9fef96…`; wrapper 6,069.5 s, cgroup peak 1,192,112 KB, no verdict). The new dump is a committed fixture and `branch_elim --mode conflict` closes it offline with 40 derived facts, rows 333 -> 373 and 9 independently verified multipliers (remainder 0; paired leaves 1 remainder entry); no new inference was required. `dev_real_p384` remains kernel-checked (4/4/0/0, 199.5 s). This is a timeout, not mathematical infeasibility and **not** a coverage or kernel-verdict claim; the live blocker is kernel replay/throughput and the `tomont_p384` obligation remains open.

**Branch-cost reduction, generic caching and live `tomont_p384` kernel verdict (2026-12-24f; receipt [`t11_138_tomont_branch_cost.md`](research/receipts/t11_138_tomont_branch_cost.md)).** `tools/bridge_fwd_mont.ml` now adds bounded content-addressed caches keyed by exact goal/premise/row content (hyp-free implications and linear combinations re-applied by `MP` to the current premises, deterministic bounded `FWD_CERT_NOMATCH` fail cache, int-ring and solve-linear caches), an exact indexed interval fixed-point worklist (`fwd_cert_int_round_limit=100`), LP most-negative entering variable with Bland fallback, hash-indexed CG form search, and a per-branch `fwd_infer_max_facts=64` budget feeding the existing generic pair/cross-pair/forced-binary/non-binary-affine rules before every split; `w_lt` now treats `fwd_propagate` iteration-limit failure as fail-closed and tries the generic `fwd_try_linear_contradiction` fallback (4 hits). No target, modulus, literal or atom-name special cases are used, `fwd_split_limit=4` stays fail-closed, and no branch-local premise is imported across caches. Selftest reports `checks=434 failures=0` (6 new memo/soundness checks); six Rust targets pass 28/28 (3+6+5+4+5+5), targeted 8b/8e batches pass 9/9 and 9/9, and the 8d `bridge_fwd_cert` filter is 16 passed / 1 pre-existing unrelated `bridge_call_sites_route_through_dispatcher` failure at `bridge_fwd_cert.rs:361`. Live on the development/spent obligation copy at unchanged caps (16G cgroup, no `--trace`, `--skip-decoded`, `--full-gc off`, `--objects 0 --top-relations 1`, diagnostic term-probe `--max-nodes 256`), `tomont_p384` completes 128 outer branches / 128 completions / 0 split nodes / 0 binary atoms per branch (386 solver states, 294 distinct state hashes) in 2258.6 s, sampled group peak 1,362,160 KB, cgroup `memory.peak_bytes=1377062912`, and the adjudicated kernel verdict is `===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=41ad628aacb572737e5c5b12503e492e024dcfe974e628f796a54dac2edd497c hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da`; `dev_real_p384` remains kernel-checked (4/4/0/0, 196.1 s). This is a development-only result; it is **not** a sealed-corpus, coverage or admission claim, the coverage ledger is unchanged (279/898), and no mathematical infeasibility is claimed. A full-trace (and default diagnostic node-probe budget) re-run was not performed after the optimisations.

**Split conditions as atoms: generic conditional-select linearisation (2026-12-24g; receipt [`t11_138_split_conditions_as_atoms.md`](research/receipts/t11_138_split_conditions_as_atoms.md)).** `tools/bridge_fwd_mont.ml` no longer calls `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` up front: constant-branch conditionals `&(val(if c then x else y))` are rewritten by proved lemmas to `&(val y) + &(bitval c)*(&(val x)-&(val y))` (bitval 0/1 atom kept; `~t` via `FWD_BITVAL_NOT`; nested `word_not` resolved recursively), with closed rewrite theorems embedded in assumptions and `w_eq_int_th` and no branch-local fact asserted. A condition bitval left residual triggers a lazy word-level condition split at the point where conditionals are still visible; the engine refines only on solver failure and keeps `fwd_split_limit=4` fail-closed. Generic only; no target/modulus/literal/atom-name special cases. Selftest `checks=434 failures=0`; Rust 8b 9/9, 8e 9/9, 8f memory_ledger 22/22, 8d 16 passed/1 pre-existing failure, `t11_138` 5/5+5/5. `dev_real_p384` is kernel-checked with 3 outer branches/completions (was 4; `conclusion_sha256=0a8ded2b…`). Development `tomont_p384` remains unproved in the bounded 1800 s run: timeout at 104 outer branches / 66 completions, no verdict. The expected branch collapse (~12 or fewer) was not achieved; blocker is round-wise/non-constant-select decomposition (signed binary-product lemma proved but not wired). Development-only; coverage unchanged (279/898).

**Generalisation implications, frozen runs and mask-pairs-off (2026-12-24h; receipt [`t11_138_generalisation_implications.md`](research/receipts/t11_138_generalisation_implications.md)).** Generic big-M implication rows (`FWD_BIG_M_IMPL_ONE`/`FWD_BIG_M_IMPL_ZERO`, condition probe/pin/propagate) and per-goal relevance logging are wired in `tools/bridge_fwd_mont.ml`; selftest `checks=438 failures=0`; Rust implication 4/4, propagation-fallback 4/4, paired 5/5, conflict 5/5 and branch-explain 6/6 pass. On the frozen `beee73e9` worktree (`tools/bridge_fwd_mont.ml` sha256 `0970dae1…`, no engine edits) the x86 `bignum_tomont_real_x86_p384` capture is `CheckedVerdict` (`hyp=0`, mask `[1,2,3]`, answer `9038ed98…`, 127.8 s, peak 453,224 KB), while ARM `bignum_tomont_real_p521` refuses with `Failure("fwd_propagate: iteration limit")` (141.8 s, peak 535 MB, 1/0/0/0). The named missing inference is a generic exact rational Farkas contradiction fallback for non-convergent exact interval propagation; it is implemented in the main tree (`fwd_propagate_checked`), and the four main-tree checks pass (dev `dev_real_p384`, x86 p384, p521, and `tomont_p384`). With `TEKMERION_FWD_DISABLE_MASK_PAIRS=1`, development `tomont_p384` is kernel-checked at 191 outer branches / 128 completions / 0 split nodes / 0 binary atoms in 2,392.3 s (cgroup peak 833,088 KB; conclusion `41ad628a…`), so the step can be disabled without losing closure. The `<2259 s` and far-fewer-than-128-branch aims were not met; congruence relevance logs 34 eliminable / 160 necessary exceptions and range relevance did not fire in that run. Frozen regression was not run (p521 refused), sealed `x86.bignum_tomont_p384` was not spent (no preregistration/authorization; protected targets not probed), and the coverage ledger remains 279/898. Development-only; not a sealed or coverage claim.

**Conflict generalisation, cross-residue inference and live progress (2026-12-24c; receipt [`t11_138_conflict_generalisation.md`](research/receipts/t11_138_conflict_generalisation.md)).** The OCaml bridge and the Rust `branch_elim --mode conflict` mirror now track premise provenance through exact integer interval propagation, minimise each contradiction to a single-deletion-irreducible sufficient cause (`fwd_cert_explain`), test cross-residue binary pairs as well as same-residue groups, run failed-literal forced-binary probing over every certified 0/1 atom, and apply identity-verified non-binary unit-affine elimination when it reduces the mod-p bad atom count without increasing non-binary leftovers. No atom-name, modulus-literal, target or routine special cases are used; every learned fact keeps the hypotheses of the rows/bounds used and each excluded case has one kernel contradiction. On the T11.138 refusal dump (6 binary bad atoms in residue groups 1,1,3,1; non-binary leftovers `&(val a_3)` and `&(val (word_sub (word 0) sum_s81))` share the group-3 residue) the rule derives `carry_s67+carry_s78=1` and 11 forced-binary facts including the previously missing `245=0`, reduces mod-p bad atoms 8 -> 6, and closes with 18 independently verified exact multipliers (remainder 0); Rust tests pass 4/4 new + 4/4 earlier + 6/6 + 6/6 existing branch-elim/explain suites, and the OCaml selftest reports `checks=418 failures=0`. Live under unchanged inputs/caps: `dev_real_p384` remains kernel-checked (4/4/0/0, 201.0 s, 367,616 KB sampled peak); development `tomont_p384` advances to 17 outer branches / 16 completions / 2 split nodes / max 17 binary atoms and then hits the 2800 s inner timeout (`kernel rc=124`; wrapper rc=1, 2,887.3 s, 1,110,288 KB sampled peak, 1,060,484 KB max VmHWM), with no verdict. This is a timeout, not mathematical infeasibility, and **not** a coverage or kernel-verdict claim. **Mentorship asks:** independent checkability of learned restrictions, exact premise dependencies, and an unfamiliar-obligation demonstration are recorded in `TODO.md`.

**Full read-only 898-row frozen regression corpus and capability profile (2026-12-25; receipt [`t11_138_regression_corpus_and_capability_profile.md`](research/receipts/t11_138_regression_corpus_and_capability_profile.md)).** The frozen `0a443748` production entry was run over all 898 `coverage.csv` tasks (279 accepted with their recorded production commands, 619 unsupported with the plain entry; CLI/observability suites not counted): **292 emitted** (279 `official_accepted` + 13 unsupported), **606 refused**, **0 errored**; all 279 accepted rows preserved, 0 regressions and no first-failure rows. The pre-T11.138 baseline `3446a71c` gives byte-identical results (292 emitted / 606 refused, sha `same=292 diff=0`); the committed dev corpus is identical (55 rows: 48 reemitted / 7 refused both), the 11 cross-family fixtures are identical (8 accepted / 3 deliberately incorrect refused, 0 false accepts), and the instruction corpus holds 60 equations across 11 oracle cases. Fresh kernel spot checks of five accepted rows are `CheckedVerdict hyp=0 frees=0 mask=[1,2,3]` (`arm.bignum_add_p25519` fresh bytes `877d7d86…` vs committed `990ef100…` still checks; x86 `deamont_p384` uses the automatic core-constructor retry). The T11.138 capability expansion is therefore **HOL-bridge only** (development `tomont_p384` refused at baseline vs checked at frozen; p521 refused at intermediate `beee73e9` vs checked at frozen, per prior receipts), not a production-emission expansion. A full 279-row fresh kernel replay is blocked (~35.4 s/row, ≈2.7 h; Python banned; the old xcii34 replay needs locked proof prefixes), so the literal `898/898` checked condition is **not** met; the `x86.bignum_tomont_p384` preregistration was **not** written and no spend or protected probe occurred. Coverage remains **279/898**. **Correction and follow-up (2026-12-25; receipt [`t11_138_279_regression_kernel_and_13_unsupported.md`](research/receipts/t11_138_279_regression_kernel_and_13_unsupported.md)):** a rerun of the baseline `3446a71c` sweep from inside its own worktree (so `guard::repo_root()` resolves to the baseline tree and `emit` reads the baseline 219,704-byte `tools/bridge_fwd_mont.ml` sha256 `1f07c903…` instead of main's 352,082-byte `84e9ffb2…`) gives **288 emitted answers byte-identical and 4 different** (the four `x86.bignum_tomont_{p256,p256_alt,p384_alt,p521}` rows whose answers inline `BRIDGE_FWD_MONT_REF_TAC`), not 292 identical; all 606 refusals and outcomes are unchanged. The 279 accepted rows are now fully accounted: **167** answers are byte-exact committed/kernel-accepted bytes (sha256 equal to `current-emission` `emitted_sha256`, `answer.fed` and `observations/*/emitted.answer`; 0 mismatches) and the other **112** were freshly kernel-checked on frozen `0a443748` one at a time — all 112 returned `CheckedVerdict ... hyp=0 frees=0 mask=[1, 2, 3]` with matching answer digests, **0 lost**. The 13 unsupported emitted rows were also kernel-checked with the existing non-admission `capture_emitted` driver (no expected/artifact binding exists for them; x86 defaults retried with the documented core constructor): `arm`/`x86.bignum_montsqr_p256_alt` kernel-closed with residual 0 (no `CheckedVerdict`/admission), nine rows raised established tactic failures (including `x86.bignum_tomont_p384_alt` `FWD_SPLIT_LIMIT` 87 residual binary atoms and `x86.bignum_tomont_p521` `FWD_WORD_OP_REFUSED`), two hit unbound `mmlemma`/`swlemma` at compile, and three `x86.bignum_cmul_*_alt` rows reached the 3G cap (`capped_at_3G`, not retried). The `x86.bignum_tomont_p384` preregistration is now written at `research/sealed/x86_bignum_tomont_p384/preregistration.json`, pinned to `0a443748`, and **awaits owner authorization** (no spend or protected probe occurred). Host memory forced kernel-check caps of 2–10G (a 16G preflight refused at available 33G); the receipt discloses that deviation and one accidental interpreter version probe (see the cited receipt). Coverage remains **279/898**.

**Governance and controlled baseline-vs-new comparison (2026-12-24; receipt [`t11_138_governance_and_baseline_vs_new_experiment.md`](research/receipts/t11_138_governance_and_baseline_vs_new_experiment.md)).** `AGENTS.md` §13 now states the mission (a deterministic mathematical engine that independently constructs valid proofs for unfamiliar machine code without human or AI-agent intervention, ultimately the successor to s2n-bignum; the development agent never substitutes its own intelligence for the engine), the development discipline, authority boundaries (validity = trusted proof checker, capability = independent evaluator, generalisation = unseen populations), progress rules (implementation volume, documentation, receipts, prototypes and named blockers are not capability evidence), the three evaluation populations (development, read-only regression preserving 898/898, blind) and the architecture-extension gate; §12 abandons rigid chronological execution while keeping `TODO.md` and its acceptance conditions binding and selecting by mathematical leverage/genuine dependencies. Controlled comparison of baseline `3446a71c` and new `aaeec970` under identical specs/caps/budgets: `dev_real_p384` is kernel-checked at both (4 outer branches / 4 completions / 0 split nodes / 0 binary atoms per branch; 176.1 s and 286,796 KB max VmHWM baseline vs 203.8 s and 306,096 KB new); matched 3000 s development `tomont_p384` fails closed at both but baseline refuses at the split depth limit on `carry_s48` after 35 outer branches / 34 completions / 46 split nodes / max 34 bad atoms (2,992.2 s, 4.52 GB sampled group peak, 4,651,458,560 B cgroup peak) while new refuses at the root on 12 residual binary atoms (limit 4) after 1 outer branch / 0 splits (141.0 s, 843 MB sampled group peak, 780,248 KB max VmHWM); 11 committed `t11_118_20` plan-only fixtures are byte-identical at both revisions (8 accepted / 3 refused / 0 false accepts), and the new production preflight traces 1,478 facts / 284 derived facts / 78 select chains / 239 cancelled intermediate carries (baseline emits no such trace). Offline `carry_s48` follow-ups: `rem_32(sum_s37)=0` with `carry_s48=1` is linearly infeasible (exact certificate, 9 equality rows, 17 bounds, `0 <= -1/2^64`); top-limb-not-max case dumps (header `case=top_limb_not_max`) with `carry_s48=1` and `0` both force `rem_32(sum_s37)=1` and leave the same non-binary remainder `rem_32((word_sub (word 0) sum_s21))`. The smallest recorded missing general inference is a live conditional-select/carry case split with per-case exact certificate (12 two-way carry flags = six limb pairs); no new closure, coverage or kernel claim is made. **Regression recorded:** at `aaeec970` the frozen `t11_118_20` preregistration test fails 2 cases because `emit.rs` is `459646aa…` versus the recorded `957f331f…` (not refreshed by this task). **Evidence:** [controlled engine comparison](research/receipts/xxxiv-2x2.md) · [borrow certificate](research/receipts/xl-borrow-certificate-shipped.md) · [support closure](research/receipts/xlvii-lemma-closure.md) · [solver-free assembly accounting](research/receipts/lii-solver-free-assembly.md) · [P-521 result](research/receipts/lxxii-p521-shipped.md) · [route-specific assembly](research/receipts/lxxiii-route-specific-support.md) · [README claim re-measurement](research/receipts/lxxxvi-readme-add-and-solver-claims.md).

### Dependency-addressed answer assembly

Every answer used to inline the whole `tools/bridge.ml` library (346 phrases, 311,243 B), even when the tactic referenced none of it. The assembly now selects the library by reachability from the tactic **and its route-support sources**: an empty reachable set means the answer inlines no `bridge.ml` at all; a non-empty set or a solver-assisted close keeps the full bridge (with a recorded fallback line). The rule is structural and uses no task id.

Across the **210 generated accepted answers of the 254-row XCII.295–XCII.313 ledger** (a historical population; the current 279-row ledger has **235 generated** accepted answers): **141 default to the reduced answer**, 25 keep the full bridge because their kept set includes the SAT close (`BRIDGE_FINISH_KEEP_TAC` → `BRIDGE_CSAT_TAC` → `CSAT_TAC`; the ledger already labels them `solver-assisted`), and 44 keep it through the solver-assisted fallback. Total answer size falls from **72,418,576 B to 27,353,296 B**. The reduced answers were checked by the official evaluator: while the first sweep reached 109 with **0 failures** (`xcii302`), the structural default then passed a second sweep of the remaining 54, for **141/141 reduced-default tasks `OK`** (`xcii305`); the six-task sample and the hardest task `madd` were also `OK` (`xcii299`, `xcii300`). The 25 full-bridge NonEmpty answers were re-judged **25/25 `OK`** (`xcii312`), and the 22 remaining solver-assisted fallback answers were judged **22/22 `OK`** (`xcii313`), so **all 210 generated current-default artifacts in that XCII.313 population are judge-attested, 0 failures**. Per-task reductions run from `arm.bignum_bigendian_4` 347,323 → **667 B** to `arm.bignum_madd` 470,309 → **123,653 B**.

At that XCII.313 population this changes the *artifact*, not the coverage: the 141 tasks were already accepted, and the 25 non-empty / 44 solver-assisted answers are byte-identical to before. The historical `madd` strict artifact (`9b72b5a0…`, 470,313 B) describes the superseded full-bridge capture; the current strict variant is `760be05b…` (123,657 B).

**Evidence:** [census](research/receipts/xcii295-bridge-census.md) · [prototype](research/receipts/xcii297-dependency-assembly-proto.md) · [six-task sample](research/receipts/xcii299-dependency-assembly-sample.md) · [madd judge](research/receipts/xcii300-dependency-madd-judge.md) · [sweep](research/receipts/xcii302-dependency-sweep.md) · [non-empty fallback fix](research/receipts/xcii303-dependency-nonempty-fallback.md) · [structural default](research/receipts/xcii304-structural-dependency-default.md) · [attestation](research/receipts/xcii305-attestation.md) · [NonEmpty solver-assistance](research/receipts/xcii312-nonempty-reduced.md) · [full attestation](research/receipts/xcii313-full-attestation.md).

### Machine-code proof synthesis

On the pinned s2n-bignum-bench v1.1 corpus, Tekmerion has **138 structural-token answers** (the measured token class on the 288-row ledger; one — `arm.bignum_mul_4_8` — is a disclosed staged-proof port, so it is not counted as generated text-structural, and the templated x86 `bignum_madd` close is likewise excluded, leaving **136/898** generated text-structural under the ordered-token rule; this count is a textual classification, and construction provenance is the authoritative record of origin), **78 accepted text-ports**, and **72 answers with ambiguous token overlap (`mixed`)** (288 in total). The ledger's `construction` column records origin, not similarity: **244 generated, 44 transplanted, 0 unrecorded**. The eight XCII.53 modular-loop closes are template ports of the upstream tactic bodies, disclosed as such, and do not advance the independent-construction axis. The twelve XCII.55 bit/limb scan closes are a short canonical induction whose ordered-token coverage sits at 0.98–0.995, so they are labelled `ported`/`mixed` under the current rule (eight and four respectively), not structural. The x86 `bignum_madd` row was once **superseded** (XCII.58/XCII.81) because the current tree could not re-emit it; it is now the **256th accepted row**, re-emitted by `emit_x86` and sealed as a `CheckedVerdict` in XCII.438 (independently re-run in XCII.440), and it is counted as accepted. It is a **templated** close, not independent synthesis. The ARM `bignum_madd` answer was re-emitted and re-evaluated OK in XCII.245/XCII.246 and is counted as accepted; the four shift closes — the two `shl_small` in **XCII.65** and the two `shr_small` in **XCII.67** — are compiler-generated (`construction` = `generated`), although their textual similarity to the upstream proofs stays high (0.975–0.988) because the statement and the prelude lemmas force the same word-level facts. `arm.bignum_add` is the first **generic variable-length** arithmetic close, generated from the decoded plan, with the single-limb transition proved inline; `arm.bignum_sub` closed in **XCII.88** through the same shared `arith_close_arm` path, solver-free, and was admitted in **XCII.89**; `x86.bignum_add` closed through the plan-derived x86 adapter in **XCII.95**, and its evaluator re-check and kernel replay were verified in **XCII.96**. On the same plan-derived x86 path, `x86.bignum_sub` closed in **XCII.97** with the typed mask-then-negate borrow (`sbb rax,rax` + final `neg`), and its evaluator re-check and kernel replay were verified in **XCII.98**. The two **Windows x64** variants (`BIGNUM_ADD_WINDOWS_CORRECT`, `BIGNUM_SUB_WINDOWS_CORRECT`) closed in **XCII.99** through declared `VerifyRegion` values (derived entry and argument map, epilogue-entry exits, constant `rsp`, preserved `RDI,RSI`) and were independently re-evaluated and replayed in **XCII.100**. The shared refactor changed the emission bytes of `arm.bignum_add`; that identity rebinding is recorded as an event in [`supersession-events.json`](research/receipts/supersession-events.json), and the kernel replay of the new bytes is what licenses the continued admission. Proof-DAG corroboration exists for only 13 tasks, with ports at exactly 1.0 and `arm.bignum_sqr_4_8` at 0.34. The prior 255 accepted answers received `OK` from the official evaluator across the frozen runs below; the 256th (`x86.bignum_madd`) is a sealed `CheckedVerdict` from the emitter-only answer (XCII.438/XCII.440), not a new official-evaluator run; and the 23 rows added after the 256th were admitted through official-eval `OK` + dependency-closed replay (XCII.564 2, XCII.569 1, XCII.571 1, XCII.584 1, XCII.592 4, XCII.593 1, XCII.594 6, XCII.636 1, XCII.649 1, XCII.668 2, XCII.682 3), giving **278/279** accepted rows with a documented official-evaluator `OK` run. The frozen official-evaluator runs for the prior 255: 48 in `xcii1`, then tripling ([`xcii2-official-eval-triple`](research/receipts/xcii2-official-eval-triple.md)) and halving ([`xcii2-official-eval-half`](research/receipts/xcii2-official-eval-half.md)), a disclosed held-out generalisation run on p256k1/sm2 ([`xcii2-official-eval-heldout`](research/receipts/xcii2-official-eval-heldout.md)), a **dual-carry (ADCX/ADOX) fix** that re-closed the four x86 non-alt tripling routines it had earlier failed ([`xcii2-official-eval-dualc`](research/receipts/xcii2-official-eval-dualc.md)), a **guarded raw reference route** that closed p521 tripling on ARM and x86-alt ([`xcii2-official-eval-p521`](research/receipts/xcii2-official-eval-p521.md)), the **schoolbook family** — twelve `mul`/`sqr` closes at 4×8, 6×12 and 8×16 limbs on **both** architectures, selected by a relation-driven classifier rather than by task name ([`xcii4`](research/receipts/xcii4-sqr48alt-schoolbook-close.md), [`xcii5`](research/receipts/xcii5-armschoolbook-family.md), [`xcii6`](research/receipts/xcii6-heldout-alt-schoolbook.md), [`xcii7`](research/receipts/xcii7-x86-schoolbook.md)) — the **last recorded failure**, the x86 non-alt p521 tripling, whose CSAT countermodel exposed the free signed-overflow atom `b0 = bit 8 n8` ([`xcii8`](research/receipts/xcii8-x86-p521-triple.md), [`xcii9`](research/receipts/xcii9-x86-p521-triple-close.md)), and the **Karatsuba** family at 4×8 and 6×12 — `sqr_4_8` and `sqr_6_12` by structural signed/mixed-width routes (32×32 `umull` lift; borrowed `|l−h|²` middle term; the 3-limb ADK form) ([`xcii12`](research/receipts/xcii12-karatsuba-signed.md), [`xcii14`](research/receipts/xcii14-karatsuba-3limb.md)), and `mul_4_8`/`mul_6_12` as **recogniser-gated ports of the upstream staged proofs** rather than from-scratch derivations ([`xcii13`](research/receipts/xcii13-karatsuba-product.md), [`xcii14`](research/receipts/xcii14-karatsuba-3limb.md)) — with the 8×16 ARM SIMD siblings still refused by structure. A separate **x86 `mulx`/dual-carry** recogniser closes the six non-alt x86 fastmul routines structurally (full-span `X86_ACCSTEPS_TAC` + `DECARRY_RULE` + `REAL_ARITH_TAC`, no staged proof text) ([`xcii15`](research/receipts/xcii15-x86-karatsuba.md)). A region-based recogniser then closes the `p256k1`/`p521` `_alt` pairs by separating **product → fold → correction** regions and checking the reduction interface (`2^256 ≡ 2^32+977 (mod p_256k1)`, `2^521 ≡ 1 (mod p_521)`), with the arithmetic core still a port of the upstream staged proof ([`xcii16`](research/receipts/xcii16-compositional-modp.md)); the two `p256k1` tasks were emitted under a dedicated, cited spent manifest ([`xcii16-heldout-disclosure`](research/receipts/xcii16-heldout-disclosure.md)) after the `p521` pair was accepted first. Montgomery then closes for the ARM `_alt` pairs at p256/p384/p521 with a **word-carry / fold-rotate** region recogniser and the prelude's reduction lemmas ([`xcii17`](research/receipts/xcii17-montgomery.md)) — but here the honest label is **full port**: the applied body is the upstream proof text verbatim, and only the route/region decision is structural. The x86 `_alt` pairs join them, inlining the genuine object-specific helpers (`mmlemma`, the `P521` bit lemmas) so the proof never leans on the harness's cheated prefix for those ([`xcii19`](research/receipts/xcii19-x86-montgomery.md)); the harness cheats the *shared library* for every task, which is why `OK` means "valid under the benchmark's declared environment", not "valid from an empty base". Every answer was re-evaluated under the tracked per-problem timeout.

| Architecture | Accepted | Functional-correctness tasks |
| --- | ---: | ---: |
| ARM | 129 | 463 |
| x86 | 159 | 435 |
| **Total** | **288** | **898** |

Counts above are read from `research/axis-a/coverage-summary.json` (`by_arch.arm.accepted` = 129, `by_arch.x86.accepted` = 159, `official_accepted` = 288, `total` = 898) and name **two separate counters**. **Counter 1 — ledger accepted rows = 288/898**: a task is accepted when its answer is admitted to the ledger with `status = official_accepted` (retrospective functional-correctness acceptance, development mode, unlimited checker iterations). **Counter 2 — documented official-evaluator `OK` runs = 287/288**: 255 rows accepted before the 256th received an unmodified official-evaluator `OK` across the frozen runs, and 23 post-256 rows were admitted through official-eval `OK` + dependency-closed replay (XCII.564 2, XCII.569 1, XCII.571 1, XCII.584 1, XCII.592 4, XCII.593 1, XCII.594 6, XCII.636 1, XCII.649 1, XCII.668 2, XCII.682 3), plus the four decision-0043 isolated official-evaluator `OK` receipts, the three T11.139.35 isolated official-evaluator `OK` receipts, the T11.140.1 isolated official-evaluator `OK` receipt and the T11.142.5 isolated official-evaluator `OK` receipt; the remaining **1/288**, the 256th row `x86.bignum_madd`, is admitted by a sealed `CheckedVerdict` from the emitter-only answer (XCII.403/XCII.438/XCII.440) and is not in the official-evaluator `OK` counter. The historical `x86.bignum_madd` `OK` line in XCII.58 belongs to the answer superseded in XCII.81, not to the current sealed close. The two counters are distinct and are never collapsed.

**Structural dispatch, beside coverage.** A static source classification finds **40 (15.69%)** of the 255 accepted rows selecting their route with no text-keyed decision site ([`xcii354`](research/receipts/xcii354-structural-baseline.md), corrected in XCII.356). XCII.364 then converted four dispatches — doubling, Montgomery, mod-conditional-subtract and mul/sqr (including the four Karatsuba recognisers) — to select from the parsed conclusion rather than the `op` token. A measured re-emission of all 255 accepted tasks with the current debug emitters prints a runtime `ROUTE_SELECTION basis=conclusion class=…` marker **only when one of those four guards fires**: **68** tasks did (12 doubling, 22 Montgomery, 8 mod-condsub, 26 mul-sqr), so reclassifying exactly those gives **108 / 255 (42.35%) structural** and **147 text-keyed**. This is **Level 1 (operation-token independence) only**, measured for those four dispatches; the remaining 147 rows still read a text-keyed site, and no full 255-task text-keyed-site-disabled run was performed. Specification-spelling independence (Level 2) and implementation independence (Level 3) are **not established** ([`xcii364`](research/receipts/xcii364-dynamic-structural.md), [`xcii364-gates`](research/receipts/xcii364-gates.md)). Acceptance and structural selection are separate axes: a proof can be accepted while its route is text-keyed.

That is **Counter 1 — ledger accepted rows = 288/898 (32.07%)** (`status = official_accepted`, retrospective development mode with unlimited checker iterations), with **244 generated + 44 transplanted**; **288** accepted in total; **Counter 2 — documented official-evaluator `OK` runs = 287/288** (only the sealed `x86.bignum_madd` close is outside it). `pass@1` is reserved for a future sealed single-attempt run. **610** are unsupported (no supported route) and **none** is a recorded failure. Historical failure verdicts are preserved in the [p521 CSV](research/receipts/xcii2-official-eval-p521.csv) next to the [superseding run](research/receipts/xcii9-official-eval-p521-triple.csv). **Solver split:** 212 of 288 are solver-free — the ARM Curve25519 doubling, the ARM p25519 `add`/`sub`/`neg` algebraic closes, the twelve schoolbook `mul`/`sqr` closes, the four Karatsuba 4×8/6×12 closes, the six x86 `mulx`/dual-carry closes, the four `MOD p` compositional closes, the six ARM and fourteen x86 Montgomery closes (including both `_alt` and non-`alt`), the four `AMONTMUL` variants, the 14 fixed-width select, zero-test and conditional modular-negation closes (XCII.36), the 14 ordered/equality comparison closes (XCII.46), the four variable-arith `optsub`/`optneg` borrow and conditional-negation closes (XCII.50), the two power-of-two write closes (XCII.52), and the eight modular-correction loop closes (XCII.53, disclosed ports), and the twelve bit/limb scan closes (XCII.55), the two XCII.65 generated `shl` closes, and the two XCII.67 generated `shr` closes, the XCII.85 generated generic variable-length `add` close and the XCII.88 shared-`arith_close_arm` generic `sub` close, the XCII.96 x86 generic `add` close, and the XCII.98 x86 generic `sub` close, the two XCII.99 Windows x64 `add`/`sub` closes, and the XCII.321 plan-derived x86 `muladd10` close, whose applied tails invoke none of `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC`, the eleven Montgomery reduction (`demont`) closes (XCII.564/XCII.569/XCII.571/XCII.584/XCII.649/XCII.668 2/XCII.682 3), the four XCII.592 development-exposed closes (`x86` `bignum_demont_sm2`/`x86.bignum_mod_sm2_4`/`arm.bignum_optneg_sm2`/`x86.bignum_optneg_p25519`), the XCII.593 `x86.bignum_optneg_sm2` development-exposed close, the six XCII.594 group-moduli closes (`{arm,x86}.bignum_mod_{m25519,n256k1,nsm2}_4`), the x86 `bignum_cmadd` close (XCII.635/XCII.636), the x86 `bignum_demont_p256` close (XCII.649), and the emitter-only x86 `bignum_madd` close (XCII.438). The other 75 are solver-assisted (SAT/reference closes ending in `BRIDGE_FINISH_KEEP_TAC`, confirmed by an exit-127 shim on p256 tripling and halving). **Integrity exclusion:** the six non-`alt` ARM Montgomery `OK`s are *not* in this count — their proof cites a `…_CORE_CORRECT` theorem that the benchmark setup proves with `CHEAT_TAC`; see [`xcii18`](research/receipts/xcii18-montgomery-nonalt.md) §9. That route is disabled.

**Update (T11.65, XCII.438/XCII.440):** x86 `bignum_madd` is the **256th** accepted row — an emitter-only answer (`ac6c4c0e…`, 169177 B) sealed as a `CheckedVerdict` with `hyp=0`, `frees=0`, `axiom_mask=[1,2,3]` — so the figure recorded at that point was **256/898 = 212 generated + 44 transplanted**, the solver-free split was **187 of 256**, and **642** remained unsupported. It is **checked**: a record-level `bound-observation/v1` strict admission now succeeds from the historical capture (`admitted 1`), but the table/fold still refuses (`certificate-no-recorded-emission-row` plus a stale `xcii329` engine binding), so `evidence_key` admission is outstanding (XCII.473). The 255-row figures in the historical receipts are unchanged. See [`xcii438`](research/receipts/xcii438-emitter-closing.md) and [`xcii440`](research/receipts/xcii440-independent-rerun.md).

**Update (T11.96.7/T11.96.8/T11.96.13, XCII.564/XCII.565/XCII.566/XCII.569/XCII.571/XCII.584):** the four ARM Montgomery reduction closes `arm.bignum_demont_p256`, `arm.bignum_demont_sm2`, `arm.bignum_demont_p521` and `arm.bignum_demont_p256k1`, and the x86 `x86.bignum_demont_p256_alt` close, **enter the ledger** — official-eval `OK` ([`xcii564`](research/receipts/xcii564-official-eval-demont.md), [`xcii569`](research/receipts/xcii569-p521-coverage.md), [`xcii571`](research/receipts/xcii571-x86-coverage.md), [`xcii584`](research/receipts/xcii584-p256k1-coverage.md)) and dependency-closed replay `PASS 1,2,3` ([`xcii565`](research/receipts/xcii565-demont-replay.md), [`xcii569`](research/receipts/xcii569-p521-coverage.md), [`xcii571`](research/receipts/xcii571-x86-coverage.md), [`xcii584`](research/receipts/xcii584-demont-p256k1-replay.md)). The p256k1 close is the certified-recurrence transfer (XCII.583): a generated, solver-free answer that shares only `lcs_coverage 0.158170` (token_lcs 121 / body 765) with its own upstream proof, i.e. `structural` provenance. The current **Counter 1 — ledger accepted rows = 274/898 (30.51%)** (`status = official_accepted`) = 230 generated + 44 transplanted, the solver-free split is **205 of 274**, and **624** remain unsupported; separately, **Counter 2 — documented official-evaluator `OK` runs = 273/274** (only the sealed `x86.bignum_madd` close does not). All five rows are `currently_admissible=yes` in the refreshed canonical fold: the x86 row's `artifact-bindings.csv` and `expected-statements.csv` rows were appended followed by a re-fold (XCII.571 addendum), and the p256k1 row's binding rows were appended and its bound observation rebuilt from the XCII.583 capture (XCII.584). All five remain **development-exposed** and no sealed claim is made. XCII.592 then admits four further development-exposed closes — `x86.bignum_demont_sm2`, `x86.bignum_mod_sm2_4`, `arm.bignum_optneg_sm2` and `x86.bignum_optneg_p25519` — through the same official-eval `OK` + dependency-closed replay `PASS 1,2,3` cycle; all four are `currently_admissible=yes` and development-exposed ([`xcii592`](research/receipts/xcii592-dev-admission.md)). XCII.593 then admits the one remaining emitter that closes, `x86.bignum_optneg_sm2`, through the same official-eval `OK` + dependency-closed replay `PASS 1,2,3` cycle; it is `currently_admissible=yes` and development-exposed ([`xcii593`](research/receipts/xcii593-disclosed-remainder.md)). XCII.594 then supplies the three group order constants `m_25519`/`n_256k1`/`n_sm2` — absent from the approved `x25_defs` — through a tracked additive module, and admits the six `mod` closes `arm.bignum_mod_m25519_4`, `arm.bignum_mod_n256k1_4`, `arm.bignum_mod_nsm2_4`, `x86.bignum_mod_m25519_4`, `x86.bignum_mod_n256k1_4` and `x86.bignum_mod_nsm2_4` through the same official-eval `OK` + dependency-closed replay `PASS 1,2,3` cycle; all six are `currently_admissible=yes` and development-exposed ([`xcii594`](research/receipts/xcii594-moduli.md)). XCII.636 then admits the x86 `bignum_cmadd` close (emitter-generated by XCII.635, sealed `CheckedVerdict`, official-eval `OK`, dependency-closed replay `PASS 1,2,3`) as `currently_admissible=yes` with exposure recorded `unknown` ([`xcii636`](research/receipts/xcii636-cmadd-coverage.md)). XCII.649 then admits the x86 `bignum_demont_p256` close (1,970-byte answer `1cf34f3b…`, unmodified official-eval `OK`, dependency-closed replay `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`) as `currently_admissible=yes`, moving the ledger **273 → 274/898** (x86 145 → 146/435, unsupported 625 → 624) ([`xcii649`](research/receipts/xcii649-demont-p256-coverage.md)). The exact missing procedure and its cost are recorded in [`xcii571`](research/receipts/xcii571-x86-coverage.md) ([`xcii566`](research/receipts/xcii566-coverage-integration.md), [`xcii567`](research/receipts/xcii567-coverage-258.md), [`xcii569`](research/receipts/xcii569-p521-coverage.md), [`xcii571`](research/receipts/xcii571-x86-coverage.md), [`xcii584`](research/receipts/xcii584-p256k1-coverage.md)).

**Coverage is not one number.** The two coverage counters stay separate: **279/898** ledger-accepted rows (`status = official_accepted`) and **278/279** with a documented official-evaluator `OK` run, the remaining 1 being the sealed `x86.bignum_madd` close. On the exact per-theorem axiom audit ([`xcii21`](research/receipts/xcii21-axiom-mask-audit.md)), over the prior 255-row population: **255/255** answers have no target-specific cheat; **255/255** are dependency-closed when replayed in the genuine pinned upstream session (axiom mask exactly `{ETA_AX, SELECT_AX, INFINITY_AX}`, XCII.25/30/34/44/46/54/56/59/255/314), and **0/255** are closed in the benchmark's own cheated `ml_files` session under the strict three-axiom criterion, because the benchmark's `ml_files` prefix cheats the shared library wholesale (every proof touches 99-157 setup axioms). `OK` therefore means "valid under the benchmark's declared environment", not "valid from an empty base"; the trust base is stated, not hidden. The 256th (`x86.bignum_madd`) is a new sealed `CheckedVerdict` with the same `[1,2,3]` mask and zero hypotheses. It is not part of this 255-row replay; a record-level strict admission from its historical capture now succeeds (`admitted 1`), but table/`evidence_key` admission remains outstanding because the fold cannot bind its certificate to an audit row (XCII.473). The full trust boundary — what is checked, what is only trusted, and what remains open — is in [`SOUNDNESS.md`](SOUNDNESS.md), including the setup-prefix `axioms()` gap disclosure ([`research/disclosures/setup-prefix-axiom-gap.md`](research/disclosures/setup-prefix-axiom-gap.md)).

**C3 is infrastructure, not a frontier result.** Its 75% figure follows from the typed model by construction; it is a model-conformance test, not a measured claim about real reassembly. E3, on real reassembled bytes, is the claim-bearing experiment. The full positioning is in [`research/00-VERDICT.md`](research/00-VERDICT.md) and [`research/02-EXPERIMENTS.md`](research/02-EXPERIMENTS.md).

**What solver-assisted does and does not mean.** In an assisted close the solver (`cadical`) only *searches*; what it emits is an LRAT refutation that is replayed inside the HOL Light kernel (`LRAT_REFUTE_GEN`). A wrong or adversarial solver therefore cannot produce a false theorem — it can only fail to produce one. The real cost of the assisted route is not trust but *size and headroom*: these closes carry hundreds of millions of kernel-replayed inferences, and two tripling tasks sit at 11.0% (ARM p521) and 12.9% (ARM p384) of the evaluator's 120 s budget. Replacing the most fragile of them with algebraic closes is a performance and dependency argument, not a soundness one.

The tactics were developed with reference to the upstream proofs, and the emitted answers are not all textually independent of them: the XCII.37 token-level detector finds **72 text-ports** and **67 ambiguous** answers among the prior 255, leaving **116 measured text-structural** answers there, of which **115 are generated** (one, `arm.bignum_mul_4_8`, is a disclosed staged-proof port). Those 116/115 figures are the **255-row census**; over the 279-row ledger the same ordered-token rule gives 129 structural, 127 generated (see the Results table row). The 256th, `x86.bignum_madd`, is a structural-token emitter answer but a **templated** close, not independent synthesis. The ledger's `construction` column records which answers are compiler-generated and which are transplanted. This is a supported-surface evaluation, not blind generalisation, and benchmark acceptance does not establish a closed dependency-free native theorem.

**Evidence:** [initial evaluator run](research/receipts/xliii-axis-a.md) · [portable rerun and solver-free control](research/receipts/xlviii-portable-axis-a.md).

### Proof-object replay

Tekmerion also exports and replays HOL Light primitive-inference derivations in Rust. On the recorded 29 November solver-free ARM Curve25519 artefacts:

| Routine | Proof object | Reachable nodes | Native replay |
| --- | ---: | ---: | ---: |
| Addition | 33.8 MB | 1,803,833 | 1.064 s |
| Subtraction | 6.5 MB | 332,609 | 0.257 s |
| Negation | 5.4 MB | 273,250 | 0.218 s |

These measurements describe particular proof objects on the recorded host. Smaller derivations reduce replay work; the figures do not establish a faster checker implementation or verified HOL replay soundness.

**Evidence:** [fresh object and replay measurements](research/receipts/liii-kf00-fresh-objects.md).

### What is not claimed

The results above are one claim: **retrospective coverage of the public corpus (tier S1, with disclosed exposure)**. They do not establish independent synthesis, generalisation to unseen code, or frontier superiority, and coverage does not stand in for any of them. At this commit the **279** ledger-accepted answers (`status = official_accepted`; counter 1; **278/279** rest on a documented official-evaluator `OK` run, the remaining 1 being the sealed `x86.bignum_madd` close) are S1; over the current 279-row evidence dimensions `independently_constructed` is **yes = 0, no = 51, unknown = 228** (the prior 255-row audit was yes = 0, no = 44, unknown = 211), and the 256th (`x86.bignum_madd`) is explicitly `independently_constructed: false` and **checked**; a record-level strict admission from its historical capture succeeds, but table admission remains outstanding (XCII.473); the Tekmerion-Sealed harness exists; cumulative reserve spend is 8 (reserve1 0 proved / 4 refused at the classifier; reserve2 emitted 3/3, initially 0/3 kernel with `DISCH_TAC`, then closed by XCII.681 and admitted by XCII.682 as development-exposed rows; reserve3 attempt 2 on `arm.bignum_tomont_p384` emitted an answer but its cold kernel replay was capped at 2G, `outcome_class=capped`, and the XCII.766 attempt-2 re-execution after resource fault was capped at the 6G cgroup RSS cap with no kernel verdict, after attempt 1 was voided append-only at routing), 32 active protected tasks remain, the v4 witness rule reports 5 witness-eligible / 4 currently eligible in the active reserve / 29 v4-ineligible (XCII.751), and no spend occurs without a separately preregistered run; the official coverage ledger remains **279/898** while the strict self-containment admission status reports **246 self-contained accepted + 33 pending repair** (12 distinct unbound identifiers, 37 occurrences; `research/axis-a/self-containment-admission-status.json`); the fail-closed gate applies to existing accepted rows and unbound rows cannot pass strict admission (XCII.747/XCII.755/XCII.767), so no sealed independent-evaluation claim exists; and no causal experiment has a result. The five claims, the evidence each requires, its current status, and its tier are separated in [research/CLAIMS.md](research/CLAIMS.md).

## Architecture

Tekmerion has two distinct verification substrates and a shared evidence lifecycle. Soundness established for one substrate does not transfer to the other.

```mermaid
flowchart TD
    A[Machine-code routines] --> B[Arithmetic structure compiler]
    B --> C[HOL Light proof scripts]
    C --> D[HOL Light kernel]
    D --> E[HOL proof objects]
    E --> F[Rust HOL replay]
    G[Typed word propositions] --> H[CNF and LRAT certificate producer]
    H --> I[Rust native word checker]
    J[Lean soundness theorem] -. refinement open .-> I
    D --> K[Proof evidence and provenance]
    F --> K
    I --> K
    K --> L[Typed dependency graph]
    L --> M[Admission and revocation]
```

| Component | Purpose | Location |
| --- | --- | --- |
| Arithmetic compiler | Emit machine-code proofs and specialise arithmetic closure | [`src/tools/emit.rs`](src/tools/emit.rs), [`tools/bridge.ml`](tools/bridge.ml) |
| Native word checker | Check canonical typed word certificates and RUP/LRAT refutations | [`src/native/`](src/native/) |
| HOL proof-object replay | Replay exported HOL primitive-inference DAGs | [`src/tools/proof_object.rs`](src/tools/proof_object.rs) |
| Formal foundations | Prove abstract encoding and certificate soundness | [`verification/tnps/`](verification/tnps/) |
| Evidence lifecycle | Bind evidence to dependencies and distinguish changes in assurance | [`src/`](src/), [`examples/reassembly.rs`](examples/reassembly.rs) |
| Research instrumentation | Trace proof attempts, freeze experiments and test refusal boundaries | [`trace/`](trace/), [`tools/`](tools/), [`research/`](research/) |

The diagram describes the architecture, not a fully verified composition. In particular, the native word checker does not yet establish native instruction-level machine-code theorems.

## Trust boundary

The native word-logic checker accepts a deliberately small calculus: reflexivity, symmetry, transitivity, congruence and bit-blasting. Its present executable fragment covers Boolean constants and negation, fixed-width words (1–64 bits), equality, addition and subtraction.

For a bit-blasting step, the checker reconstructs the canonical CNF of the negated proposition and checks a RUP-only LRAT refutation. It refuses an attached CNF that does not match the canonical encoding. No external solver or HOL Light process is needed at native check time.

The executable is **not yet formally verified**. The producer's independence is an architectural property; the correctness of the decision procedure is a separate proof obligation.

### A theorem about the checker model

The abstract certificate soundness theorem is machine-checked in Lean 4:

```lean
theorem Cert.theorem1
    {ss : List Cert.Step}
    {root : Cert.Step}
    (h : Cert.Checked (ss ++ [root])) :
    Valid root.conclusion
```

The earlier assumed bit-blasting soundness lemma has been replaced by a proof for a concrete model encoder. RUP soundness, the abstract LRAT model-preservation argument, gate encodings, ripple-carry addition, two's-complement subtraction and the certificate induction are proved in the development. The recorded axiom audit reports only `propext`, `Classical.choice` and `Quot.sound`.

| Obligation | Status |
| --- | --- |
| G4 — abstract logical soundness | Proved in Lean |
| G1 — soundness of the modelled bit-blaster | Proved for the modelled fragment |
| G2 — canonical parser refinement | Partial: LRAT grammar proved; term, certificate and DIMACS grammars open; Rust refinement open |
| G3 — Rust implementation and executable refinement | Open |
| Independent HOL replay soundness | Separate obligation; open |
| Native instruction semantics and program theorem | Open |

The model encoder is not proved byte-equivalent to the Rust encoder. Completeness is relative to agreeing valuations; unrestricted `Valid P → Unsat (blast P)` is not claimed. Neither the formalisation nor the tests establish soundness of compiled Rust machine code.

The long-term target is an end-to-end refinement theorem: acceptance of exact certificate bytes by an executing verifier implies validity of the exact bound statement, under explicitly enumerated assumptions.

**Evidence:** [logical specification](research/08-TNPS-SEMANTICS.md) · [Lean sources](verification/tnps/) · [axiom audit](verification/tnps/compile.log) · [soundness milestone](research/receipts/xi-g2b-unconditional-theorem1.md) · [parser lemmas](research/receipts/xi-g3-parser-lemmas.md) · [blast fragment](research/receipts/xi-g2-blast-fragment.md).

## Evidence that survives change

A theorem does not become false because a file was reformatted. Nor does an unchanged theorem automatically justify a newly assembled binary.

Tekmerion distinguishes three kinds of dependency edges:

| Dependency | Meaning | Invalidation |
| --- | --- | --- |
| Semantic | Evidence relies on the meaning of a dependency | Semantic digest changes |
| Subject | Evidence concerns a particular artefact's bytes | Byte digest changes |
| Attestation | A checker or authority accepted evidence | Attestation dependency's bytes change |

The store derives identities from content and retains superseded nodes in an immutable dependency graph. A current-head map identifies active versions. `Store::status` computes effective severity over the recorded transitive pin closure, rather than confusing the latest change event with the current validity of an admission.

The result distinguishes evidence that needs a new proof, evidence that no longer covers the current artefact, and evidence whose recorded acceptance needs refreshing.

Hashes establish identity, not truth. The lifecycle engine cannot account for dependencies that were never recorded. Complete dependency closure is therefore an explicit assurance obligation, not a property that hashing alone can establish.

See the [reassembly example](examples/reassembly.rs), [assurance charter](research/06-TNPS-CHARTER.md), [assumption ledger](research/assumptions.json) and [defeater ledger](research/defeater-ledger.json).

## Quickstart

Use the development branch for the experiments and formalisation described above. For the release described here, use the `v0.5.7` tag or the [crate](https://crates.io/crates/tekmerion). `main` holds the published history; `v0.5.7` is the current release tag, and `staging` is ahead of it.

```sh
git clone https://gitea.com/riaandebeer/tekmerion.git
cd tekmerion
git switch staging
cargo test --locked
```

### Check a real certificate without a solver

The repository includes an 8-bit addition-commutativity certificate. The fixture checker parses and checks the certificate, then prints the proposition and its digest.

```sh
cargo run --locked --example native_fixtures -- \
  check tests/fixtures/native/add_comm_8.cert
```

No SAT solver or HOL Light installation is required for this check. See [`examples/native_fixtures.rs`](examples/native_fixtures.rs) for certificate generation with an external solver and the checking entry point.

### Check the formal foundations

With Lean 4.29.1 installed, run the two-step core-only build from the repository root:

```sh
cd verification/tnps
lean -o G1.olean G1.lean
LEAN_PATH=. lean Tnps.lean
```

The development uses no Mathlib dependency. The recorded output and axiom audit are in [`compile.log`](verification/tnps/compile.log).

### Exercise evidence revocation and adversarial controls

From the repository root:

```sh
cargo run --locked --example reassembly
cargo test --locked --features fault-injection
cargo run --locked --bin mutate
cargo run --locked --bin mutate_lifecycle
```

The mutation campaigns deliberately disable refusal or lifecycle controls and ask whether the tests detect their removal. A passing test suite is evidence about tested behaviour, not a proof of soundness. The larger HOL Light experiments require their pinned external environment; start with the commands and prerequisites in the relevant [experiment receipts](research/receipts/).

## Research

Tekmerion treats negative results, failed controls and unresolved assumptions as part of the evidence record.

| Read this | To understand |
| --- | --- |
| [Research verdict](research/00-VERDICT.md) | The programme, corrected claims and research questions |
| [Prior art](research/01-PRIOR-ART.md) and [novelty register](research/04-NOVELTY-REGISTER.md) | What is established elsewhere and what remains a hypothesis |
| [Experiments](research/02-EXPERIMENTS.md) and [receipts](research/receipts/) | Methods, comparators, controls and observed results |
| [Five claims, separated](research/CLAIMS.md) and [evaluation tiers](research/protocols/evaluation-tiers.md) | What is asserted, what evidence it needs, its current status, and its tier |
| [Assurance frontier](research/07-ASSURANCE-FRONTIER.md) | Comparative dimensions and evidence still needed |
| [Logical core](research/08-TNPS-SEMANTICS.md) and [formal development](verification/tnps/) | Definitions, proof rules and metatheory |
| [Issuance gates](research/15-issuance-gates.md) | The fifteen conditions required before a result may carry the certified label |
| [Fault model](research/14-fault-model.md) | Modelled failures, exclusions and residual risk |
| [Open obligations](TODO.md) | Outstanding work, acceptance criteria and blockers |

The research record preserves historical results. Measurements belong to their recorded commits and configurations, not automatically to every later branch head. The [changelog](CHANGELOG.md) is the release history; frozen experiments and their receipts are the evidence for individual claims.

The immediate research priorities are executable refinement, sealed held-out evaluation, independently checked proof dependencies, and a native machine-code theorem. No overall frontier ranking or qualification against aerospace assurance standards is claimed.

## Independent scrutiny

The most useful contributions are counterexamples, independent reproductions, soundness arguments and adversarial tests. In particular, evidence of an invalid acceptance, a mismatched statement or artefact, an unrecorded dependency, or a supposedly equivalent mutant that changes semantics is more valuable than another passing example.

When reporting a result, include the commit, toolchain, exact command, relevant input digest, observed outcome and the expected outcome. For performance claims, also identify the workload and accounting boundary.

## Licence

Apache-2.0 OR MIT, at your option.

### Provenance and trust base (machine-checked)

- **Ported vs structural is enforced, not asserted.** A token-level, layout-invariant detector
  (`src/tools/provenance.rs`; HOL comments removed, split on whitespace/punctuation) classifies
  every accepted answer by its ordered-token overlap with the task's own upstream proof:
  **138 structural, 78 ported, 72 mixed** (ambiguous), 0 unknown; ledger `construction` **244 generated / 44 transplanted / 0 unrecorded** on the current 288-row ledger (`research/axis-a/coverage-summary.json` fields `provenance` and `construction`; the 266-row XCII.593 snapshot was 120 structural / 78 ported / 68 mixed, 222 generated / 44 transplanted)
  ([`xcii37`](research/receipts/xcii37-verification.md), [`xcii65`](research/receipts/xcii65-shift-close.md)). "Structural" here means **text-structural**:
  no long common token run with the upstream proof. It is **not** a proof-DAG independence claim;
  DAG corroboration exists for only 13 tasks (ports at exactly 1.0, `arm.bignum_sqr_4_8` at 0.34).
  The ledger carries a `provenance` column and `axis_a_ledger` re-derives it from the audit's
  recorded token measurements. Ported acceptance is benchmark evidence, not autonomous synthesis.
  The twelve XCII.55 scan closes are a short canonical induction whose ordered-token coverage sits at
  0.98–0.995 because the statement and the available lemmas force essentially the same derivation; under
  the current rule they are labelled `mixed`/`ported` (four and eight), and a future "convergent" class
  would have to be calibrated before they could be called structural. The x86 `bignum_madd` close was a
  disclosed port in XCII.58; it is now re-emitted by `emit_x86` and sealed `checked` (XCII.438/XCII.440),
  and the ledger counts it `generated`/`structural`, but it remains a **templated** close: its
  `PASS_CLOSE_TACTIC` is one routine-specific hand-authored text, so `independently_constructed` is
  **false**. The four shift closes (two `shl_small`, XCII.65; two `shr_small`, XCII.67) were superseded by generated closes
  (`construction` = `generated`) whose ordered-token coverage is 0.975–0.988 (still `mixed`),
  because the statement and the prelude lemmas force the same word-level facts. `arm.bignum_add`
  is the first **generic variable-length** arithmetic close, generated from the decoded plan,
  with the single-limb transition proved inline; `arm.bignum_sub` closed in **XCII.88**
  through the same shared `arith_close_arm` path, solver-free, and was admitted in **XCII.89**. No
  `construction = transplanted:*` row is counted in the generated text-structural count.
- **Correction of record (XCII.37).** The XCII.36 `optneg` closes were line-regrouped so the old
  line detector saw own-run 4; the token detector measures ~0.99 ordered-token coverage, so they
  are **ported**, not structural. The old line detector also missed short verbatim copies (22
  previously `structural` rows are token-ports). `arm.bignum_sqr_4_8` remains **structural**
  (ordered-token coverage 0.8752); `arm.bignum_mul_4_8` moves from `mixed` to **structural**
  (0.5448). The full old-vs-new list is `research/receipts/xcii37-reclassifications.csv`.
- **Four axes, measured separately** ([`xcii21`](research/receipts/xcii21-axiom-mask-audit.md), [`xcii25`](research/receipts/xcii25-dependency-closed-replay.md)):
  1. benchmark acceptance — **279/898** ledger accepted rows (Counter 1), with **278/279**
     documented official-evaluator `OK` runs (Counter 2; only the sealed 256th row
     `x86.bignum_madd` is outside it); the historical 255-row population was 255/255;
  2. no target-specific cheat — **255/255** on the historical 255-row exact axiom audit
     (none depends on a `…_CORRECT`/`…_CORE_CORRECT` axiom); the 256th sealed
     `CheckedVerdict` carries mask `[1,2,3]`;
  3. **dependency-closed proof** — the current evidence dimensions record
     `dependency_closed=yes` for **279/279** accepted rows; the historical XCII.25
     genuine-session replay covers **255/255** prior answers, with axiom mask exactly
     `{ETA_AX, SELECT_AX, INFINITY_AX}` and zero hypotheses
     (XCII.25/30/34/44/46/54/56/59/255/314/321; the 141 artifacts changed by the reduced
     dependency-addressed default were re-replayed and identity-rebound in XCII.314, and
     XCII.321 replayed the promoted `muladd10` default, so the current-identity set is
     255/255 for that historical replay; the replay set is held equal to the accepted set
     by `tests/xcii30_identity.rs`); 23 post-256 rows were admitted through official-eval
     `OK` + dependency-closed replay and the 256th is a sealed `CheckedVerdict`;
  4. generated text-structural synthesis — **127/898** on the 279-row ledger [the
     historical 255-row census was **115/255**] (the measured token class is 129
     structural, less the disclosed structural-provenance port `arm.bignum_mul_4_8` and
     the templated x86 `bignum_madd` close; see
     [`xcii37`](research/receipts/xcii37-verification.md) and
     [`xcii65`](research/receipts/xcii65-shift-close.md)). The 256th (`x86.bignum_madd`)
     is a checked emitter answer but a templated close, not independent synthesis.
  In the benchmark's cheated `ml_files` environment **0/255** of the historical 255-row
  audit are strictly closed; that is a property of the harness, not of the proofs — the
  same answers close against the genuine library. Never collapse these four numbers.
- **Adjudication-time binding (separate from the four axes).** A `bound-observation/v1` record
  binds one admitted capture to its artifact, statement, answer, ISA semantics, dependency
  closure, frozen target manifest, the exact engine binaries and the HOL entry/library/script
  digests actually loaded, the construction recipe, the actual `verdict.transcript`, and the
  authoritative adjudication event (`capture.log.gz`) whose `CheckedVerdict.answer_sha256` and
  manifest `answer_fed` digest equal the certificate bytes. The proof identity is layered:
  `K_proof = H(artifact, statement, certificate, semantics,
  dependencies, target_manifest, kernel)` (the **engine is not a `K_proof` input**),
  `K_construction = H(engine, configuration)`, `K_observation = H(K_proof, K_construction,
  observation_sha256, transcript_sha256, verdict)` and `K_collection = H(domain, n, MerkleRoot)`
  over the ordered log. The full historical 255-task pass (XCII.364) processed every task then accepted: **222 admitted / 33 refused** (101 arm + 121 x86). Recomputing the 222 records under the split keys and the
  certificate binding gives `K_proof` 222, `K_construction` 222 and `K_observation` 222 without
  re-running a proof; strict admission of the records re-hashes every component, the captured
  transcript and the adjudication event, and admits **222 / 0**. Substituting the answer bytes and
  recomputing every record hash while retaining the old successful transcript is refused with
  `adjudication:answer_sha256-mismatch`. The records name three historical adjudicator identities
  (`15976e51…` 184, `4b0a23a1…` 30, `c9420d10…` 8) and the live `target/debug/adjudicate` is
  `1b46916d…` (rebuilt after every capture), so its live bytes are reported separately
  (`engine_live_bytes mismatch = 222, unknown = 0`) and do not move `K_proof`. The three
  historical adjudicator identities above are **not** retrievable; separately, the adjudicator
  behind the XCII.440 `madd` capture (`54a47815…`) *is* preserved as a tracked
  14,837,688-byte `.xz` and restored by `tools/restore_historical_adjudicator.sh` (XCII.473);
  the two emitter identities (`c31578c0…` arm,
  `1f7170b5…` x86) and the current capture driver are preserved under
  `.bench/historical-binaries/` and recorded in `research/axis-a/construction-binaries.csv`.
  With the recorded emitter binaries restored, `currently_reproducible` for that historical
  255-row pass is **211 yes / 44 no / 0 unknown**.
  The x86 constructor dispatch is structural (default `X86_MK_EXEC_RULE`, one retry with
  `X86_MK_CORE_EXEC_RULE` when the first transcript contains the `can't find bytes_loaded`
  signature); **108** admitted x86 tasks needed that retry and **13** did not. The 33 refusals are
  all tasks requiring a theorem or tactic defined in the target's own upstream proof file
  (forbidden), including the three ARM p384 `_alt` Montgomery closes that reference an undefined
  `mmlemma`. The four Windows-ABI `ge/gt/le/lt` comparisons were repaired by binding them to the
  Win64 `.obj` (the emitted answer already entered at `pc+0xe`) and now admit. There is **0**
  remaining Windows or no-emission-route refusal. Of the 44 audited answers the emitter no longer reproduces, **29**
  were re-adjudicated from the current emission and admitted under the current-artifact claim
  E11.60.1 (the historical replay row is unchanged) and **15** still need a target-local helper.
  For that historical 255-row pass `currently_reproducible` is **211 yes / 44 no / 0 unknown**;
  it is **222/255**, never 255/255. On the current 279-row evidence dimensions
  `currently_admissible=yes` is **279/279** and `currently_reproducible` is **233 yes /
  46 no / 0 unknown** (`research/CLAIMS.md`).
  Receipts:
  [`xcii364-bound-adjudication.md`](research/receipts/xcii364-bound-adjudication.md),
  [`xcii364-evidence-repairs.md`](research/receipts/xcii364-evidence-repairs.md),
  [`xcii364-evidence-layering.md`](research/receipts/xcii364-evidence-layering.md).
