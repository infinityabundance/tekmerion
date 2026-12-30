# T11.142 closure — mentorship 2026-12-30 (goal-directed premise selection, corrected 17-target audit, tomont_p384 admission)

- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base `e640f0e9`; intake `4f4718d1`; bridge work `f6bc5b42`; audit `83093439`; admission/ripple `c1797921`.
- **Date (Coordinated Universal Time, UTC):** 2026-12-30.
- **Scope:** close the T11.142 items that met their acceptance criteria with actual outputs, record the exact blockers for the rest, and preserve every open substantive research objective.

**Abbreviations:** CMUL means constant-multiply modulo; HOL means Higher Order Logic; OCaml means Objective Caml; P256/P384/P521 mean the NIST prime fields; SHA-256 means Secure Hash Algorithm 256-bit; UTC means Coordinated Universal Time; x86 means the Intel x86-64 instruction set family; TOMONT means Montgomery conversion; TCB means trusted computing base; DSFB means residual-directed discovery as defined in the repository receipts.

## Completed items

### T11.142.1 — Explanation-producing goal-directed premise selection (met acceptance with exact P521 blocker)

- `tools/bridge_cmul.ml` SHA-256 `39923eb77e0af6f40f904208d0226eba275edcdd387f14c8347d6693775a3ddf` implements dependency-carrying exact propagation and support-history replay in `cmr_q_prove_all`: direct kernel-checked contradiction when propagation finds one; otherwise reduced-premise replay through the existing certificate solver; equality negation via both directions; integer rounding support; saved/restored `cmr_contra_ref`; full-context fail-closed fallback; deterministic caps (8 elimination passes, 32 numeric iterations, 64-premise reduced cap). No new solver, no routine literals, no `CHEAT_TAC`.
- New selftest `tests/t11_142_1_goal_directed_selftest.sh` **27/0** (orchestrator re-ran), existing `bridge_cmul_cert_selftest.sh` **79/0**, `bridge_cmul_quot_selftest.sh` **170/0**, `simplex_zero_skip_selftest.sh` **384/0** (all re-run by the orchestrator).
- Measured all four CMUL controls under unchanged 4 GiB / 900 s caps, all `===CLOSED===`; inner elapsed baseline → after: p256 63.812 → 61.793 s; p256_alt 66.970 → 66.027 s; p384_alt 61.526 → 60.833 s; p521_alt **457.699 → 431.250 s** (−5.8%), tactic CPU 396.866 → 372.402 s, pivots 385,919 → 356,872; full-fallback frequency 49.7/40.4/29.9/26.7% → 16.1/12.4/9.1/9.2%; refusal counts unchanged. Measurement artifacts under `research/receipts/t11_142_1_measurements/`.
- **Exact blocker:** P521 capture 431.250 s vs unchanged 150 s official budget; remaining cost is the 192 refused speculative queries that still require the full premise bundle and successful queries whose reduced support exceeds the 64-premise cap. Per the directive, the official evaluator was **not** re-run because the development capture was not credibly near budget. Receipt `research/receipts/t11_142_1_goal_directed_premise_selection.md`.

### T11.142.4 — Corrected 17-target held-out population audit (met acceptance)

- Metadata-only audit of exactly the 17 specified held-out CMUL/TOMONT targets; all 17 matched exactly in `coverage.csv`, 0 missing/substituted. Classes: **14 clean-by-record** (record-based only; `historical_isolation_proven=0` for all 17), **17 guard-refused** (T11.138 baseline/frozen refusals; 7 also T11.139 transfer-attempt guard refusals), **3 development-exposed** (`arm.bignum_tomont_p521`, `x86.bignum_cmul_p384`, `x86.bignum_cmul_p521`, all active-reserve members), 0 proof-exposed, 0 previously-evaluated; 0 unresolved record-based. No target opened/decoded/executed/probed; no preregistration written. Active reserve 31 tasks (`research/axis-a/sealed-reserve.json` SHA-256 `8f82dd71…`) and spent set 9 ids (`sealed-reserve-spent.json` `c6d65b63…`) preserved; proof-consultations log empty. T11.118.20 independently generated witness-family protocol recorded as clean-by-construction route; stop for owner authorisation before protected execution. Receipt `research/receipts/t11_142_4_protected_population_audit_17.md`.

### T11.142.5 — Sanctioned admission of the successful spent P384 TOMONT proofs (x86 admitted; ARM exact blocker)

- x86 `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`: fresh sealed `CheckedVerdict` via `admit_candidates` (hyp=0, frees=0, mask 1,2,3; conclusion `45a966b1…`; answer `ff0aa6f7…`; object `4db531ab…`; self-contained 0 unbound); full sanctioned check passed all 1 candidate; decision-0043 isolated official evaluator receipt written at `research/receipts/t11_139_official_eval/x86__bignum_tomont_p384__BIGNUM_TOMONT_P384_CORRECT.json` with judge `OK` and `PROFILE x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT 50.254 OK`. Sanctioned `--apply` admitted the row: coverage **287 → 288/898** (`coverage.csv` SHA-256 `fdc493e6fea76ef45158550d60781093be2334d427c7cb09a8a992357da56609`), strict self-containment **254 → 255** self-contained accepted + 33 pending repair. Decision 0058 preserved: spent status/historical outcome preserved and the target never regains blind-evaluation eligibility.
- ARM `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`: full sanctioned check (capture timeout 2400 s) produced a fresh `CheckedVerdict` with only the decision-0043 receipt missing; the isolated official evaluator produced an **empty judge file** within the benchmark's 120 s per-problem timeout and no `PROFILE … OK` line. **Not admitted**; no receipt written; exact blocker is evaluator runtime budget (historical kernel capture ~2000 s). No requirement was weakened.
- Full-suite validation after the admission: **4809 passed / 2 failed / 9 ignored** (582 result lines); both failures were the sealed-freeze determinism tests because `frozen.json` predated the extended expected-statement/artifact-binding tables. A sanctioned refreeze sets `research/sealed/frozen.json` SHA-256 to `8b3faa5222e7e74f042cfabe374ca76b468235886076a0bbd06b71097bdf4599` (`freeze_sealed_engine --verify` and `frozen_artifact verify` OK), the rehearsal record was refreshed, and both tests now pass **9/0** and **5/0**; targeted reruns after the refreeze: evidence_lifecycle 26/0, t11_118_18 4/0, t11_131_2b 12/0, t11_131_7d 10/0, t11_131_8g 133/0.
- Receipts: `research/receipts/t11_142_5_admission_and_repair.md`, `research/receipts/t11_142_6_validation.md`, measurements in `t11_142_5_measurements/` and `t11_142_6_measurements/`.

## Remaining open items (honest, not archived)

- **T11.142.2** Compositional Montgomery/Karatsuba closure: not started beyond the existing certified recogniser; next exact step remains staging interleaved product/montreds identities, now with product atoms and the T11.142.1 premise-selection machinery available.
- **T11.142.3** Production autonomous discovery (T11.127.15): still not production-wired; receives the T11.142.1 records as a first workload and the T11.142.4 audit as the candidate assessment.
- **T11.142.6** 16 repairable self-containment rows not repaired; emission census stale (288-row re-emission needed; `emission_census` emits one task per invocation).
- **T11.142.7** Mechanised Lean next theorem (`prodEnc_blast_valid_iff`) and G2/G3 refinement: not started this cycle.
- **T11.142.8** Literature/priority retention and the open objectives remain; no scope expansion.

## Anchors

```text
sha256(research/sealed/frozen.json) = 8b3faa5222e7e74f042cfabe374ca76b468235886076a0bbd06b71097bdf4599
sha256(tools/bridge_cmul.ml)        = 39923eb77e0af6f40f904208d0226eba275edcdd387f14c8347d6693775a3ddf
sha256(coverage.csv)                = fdc493e6fea76ef45158550d60781093be2334d427c7cb09a8a992357da56609
coverage                            = 288 accepted / 898; 254+1 self-contained accepted + 33 pending repair
freeze_sealed_engine --verify        = verify=ok
frozen_artifact verify               = verify=ok artifacts=2 store=research/sealed/artifacts
```
