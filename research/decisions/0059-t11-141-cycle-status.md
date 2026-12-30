# 0059 — T11.141 cycle status: exact zero-skipping, evaluator budget, scalar routing residual, exposure audit and post-spend admission

- **Status:** Accepted (cycle record; no new trust boundary or acceptance authority)
- **Date:** 2026-12-30
- **Author:** T11.141 cycle (orchestrator, with bounded subagent receipts)
- **Related:**
  - `TODO.md` T11.141 (archived in `research/todo-archive/T11.141.md`)
  - `research/receipts/t11_141_closure.md`
  - `research/receipts/t11_141_1_simplex_zero_skipping.md`
  - `research/receipts/t11_141_2_retime_refreeze.md`, `research/receipts/t11_141_2_official_eval_timeout.md`
  - `research/receipts/t11_141_3_scalar_karatsuba_production.md`
  - `research/receipts/t11_141_4_protected_population_audit.md`
  - `research/receipts/t11_141_5_spent_policy_and_tomont_admission.md`, decision 0058
  - `research/receipts/t11_141_6_formal_soundness_reflection_status.md`
  - `research/receipts/t11_141_7_autonomous_discovery_status.md`
  - `research/receipts/t11_141_8_self_containment_repair_census.md`
  - `research/receipts/t11_141_9_final_validation.md`
  - Decisions 0036, 0042, 0043, 0057, 0058

**Abbreviations:** CMUL means constant-multiply modulo; HOL means Higher Order Logic; SHA-256 means Secure Hash Algorithm 256-bit; TOMONT means Montgomery conversion; UTC means Coordinated Universal Time; x86 means the Intel x86-64 instruction set family; G2/G3 are trust-base gaps 2 (parser refinement) and 3 (Rust executable refinement); DSFB is residual-directed discovery as defined in the repository receipts.

## Decisions recorded

1. **Exact zero-skipping is the accepted baseline for the three exact certificate solvers.** `cmr_cert_lp_feasible`, `fwd_cert_lp_feasible` and `blc_cert_lp_feasible` collect the nonzero columns of the normalised pivot row once per pivot and skip exact-zero arithmetic and divisions, preserving exact tableau semantics, pivot order, Bland's rule, iteration limits, right-hand-side handling and independent certificate replay. Differential validation 384/0 and OCaml measurements are in `t11_141_1_simplex_zero_skipping.md` (real 1.85–1.91× on P384/P521-like systems; honest 0.91–0.94× on dense controls). The deeper incremental exact-solving research is retained, not retired.
2. **The unchanged 150 s official evaluator budget is a research target, not a negotiable parameter.** The re-timed P521 CMUL answer (`e130318a…`) still judged `TIMEOUT` at 150.026 s; it is **not admitted** and coverage remains 287/898. The measured capture is 507.222 s inner / 529.276 s outer (down from 757.496/776.593, −33.0%/−31.8%). Do not re-run the official evaluator until a capture is credibly near or below 150 s.
3. **Karatsuba is an algorithm, not an instruction pattern, and a certified product-reconstruction interface replaces the vector gate.** `classify_mont_karatsuba` now requires certified product reconstruction (scalar widening basis, sign-magnitude cross, signed differences, carries; vector partial basis also certified) rather than vector instructions; the scalar route emits sound tactics for both permitted unoptimised P256 targets. Kernel captures return `Residual` (`verified_close=false`, subgoals=1) with no `CheckedVerdict`; the next obstruction is staged interleaved product/montreds identities rather than one flat expansion. No kernel closure is claimed.
4. **Exposure classification replaces the unproductive `candidate-clean` label, and guard refusal is not exposure.** On committed historical evidence no proposed target is `protected-clean`: 18-target batch 0 clean / 1 development-exposed / 17 unknown; 57 pool 0/1/56; 162 pool 0 clean / 50 development-exposed / 10 proof-exposed / 9 previously-evaluated (co-occurring) / 112 unknown, with one row already accepted. Absence of an exposure record is `unknown`, not clean. No preregistration; stop for owner authorisation.
5. **Spent-target admission uses an explicit owner-authorised admission-only transition (decision 0058).** The spent manifest `spent` object is now parsed and guarded; `blind_attempt_guard` never consults the allowlist, and a spent target can never regain blind-evaluation eligibility. Both spent P384 TOMONT targets pass policy but lack the full admission prerequisites; neither is admitted.
6. **Formal soundness, discovery and self-containment items close only as bounded status with exact next obligations.** G3 remains open with `ProdEnc`/`Cert.blast` semantic equivalence the next mechanised lemma; the discovery/refinement machinery is not production-wired and needs derived-from-decoded-facts forms plus a causal DSFB ablation; the 33 pending self-containment rows are 16 repairable-pending-admission and 17 needing emitter change and refreeze, with the strict headline unchanged (254 self-contained / 33 pending / 611 unsupported).

## Literature notes

- **Exact rational simplex and zero-skipping:** the equivalence `T'_{ij} = T_{ij} - f_i T_{\ell j}` with exact rational arithmetic means `T_{\ell j}=0` skips are mathematically exact; Bland's rule (Bland, 1977) prevents cycling and is preserved. Fraction-free elimination (Bareiss, 1968) and exact LP iterative refinement (Gleixner, Steffy and Wolter) remain the next scalability candidates after the zero-skip baseline.
- **Signed-difference multiplication:** difference-based Karatsuba with absolute magnitudes and separately tracked signs is established practice (GNU Multiple Precision Arithmetic Library documentation; Toom-Cook signed evaluation), justifying a general certified signed-product interface rather than a routine-specific pattern.
- **Evaluation-population discipline:** adaptive reuse of a holdout contaminates its meaning (Dwork and colleagues); separate development and protected populations are retained, and an 18-target score describes that selected population, not universal coverage.

## Consequences

- Coverage remains **287/898**, strict self-contained **254** with **33** pending repair; no admission, ledger or protected-boundary change.
- Frozen engine remains `research/sealed/frozen.json` SHA-256 `49b48df623928d3be13b8b07e61e5e486988155690d78cb3fb5c82d245a71349` (construction closure `eab1e2a6…`; release emitters unchanged).
- The two highest-value next steps are: (a) stage the interleaved product/montreds identities to close the scalar Karatsuba residual, and (b) instrument the P521 certificate-solving calls to test incremental/reusable exact basis state; both remain within the retained scalability and compositional research obligations.
