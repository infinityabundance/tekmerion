# 0057 — T11.140: sanctioned admission to 287/898, certified signed-product recovery and memory-priority consolidation

- **Status:** Accepted
- **Date:** 2026-12-29
- **Author:** T11.140 documentation and orchestration finalisation
- **Related:**
  - `TODO.md` T11.140 (items T11.140.1–T11.140.8)
  - `research/receipts/t11_140_candidate_and_population_audit.md`
  - `research/receipts/t11_140_signed_product_recovery.md`
  - `research/receipts/t11_140_memory_priority_consolidation.md`
  - `research/receipts/t11_139_official_eval/x86__bignum_cmul_p384_alt__BIGNUM_CMUL_P384_ALT_CORRECT.json`
  - `.bench/t11_140_admission_apply/apply.out` and `.bench/t11_140_admission_apply/apply_result.json`
  - `.bench/t11_140_official_eval/x86__bignum_cmul_p521_alt__BIGNUM_CMUL_P521_ALT_CORRECT/` and `.bench/s2n-bignum-bench/eval-20261229_160231/`
  - `src/tools/arith_derive/{signed_product.rs,normal_forms.rs,relationship_discovery.rs,mod.rs}`, `tools/bridge_signed.ml`, `tools/bridge_signed_check.ml`
  - `research/todo-archive/T11.121.md`, `research/todo-archive/T11.122.md`, `research/todo-archive/T11.123.md`, `research/todo-archive/T11.124.md`, `research/todo-archive/T11.125.md`
  - Decisions 0002, 0036, 0042, 0043, 0050, 0054, 0056

**Abbreviations:** ARM means Advanced RISC Machine; CMUL means constant-multiply modulo; HOL means Higher Order Logic; KB means kilobyte; SHA-256 means Secure Hash Algorithm 256-bit; x86 means the Intel x86-64 instruction set family; CMUL task identifiers use the benchmark naming `x86.bignum_cmul_p384_alt` and `x86.bignum_cmul_p521_alt`.

## Context

T11.140 covers four coupled deliverables: the sanctioned admission outcome for the two
closed but unsupported CMUL candidates (T11.140.1), the evaluation-population audit and
preregistration readiness (T11.140.2), general certified signed-product recovery with
Karatsuba as the first application (T11.140.3), and the research-priority consolidation of
historical memory obligations (T11.140.7). The supporting receipts are
`research/receipts/t11_140_candidate_and_population_audit.md`,
`research/receipts/t11_140_signed_product_recovery.md` and
`research/receipts/t11_140_memory_priority_consolidation.md`.

## Decision

1. **Sanctioned admission of `cmul_p384_alt` to 287/898 and honest refusal of
   `cmul_p521_alt` from an official-evaluator timeout.** The candidate audit found only two
   closed-but-unsupported ordinary candidates:
   `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` and
   `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT`. The sanctioned check-only path
   completed fresh expected-statement derivation, frozen release-emitter double emission,
   answer self-containment, sealed kernel capture and staging for both; its only recorded
   blocker was the missing decision-0043 official-evaluator receipt. The orchestrator then
   ran the isolated official evaluator and the sanctioned transactional `--apply`, without
   hand edits. For `cmul_p384_alt`, the apply output is `=== admitted 1`, coverage moved
   from 286 to **287 of 898** rows, `research/axis-a/coverage.csv` SHA-256 is
   `0cbebbf2f67722227df297587e0714b644adc76f90348820b59bb0b85d37c797`, and the official
   evaluator receipt is `research/receipts/t11_139_official_eval/x86__bignum_cmul_p384_alt__BIGNUM_CMUL_P384_ALT_CORRECT.json`
   (SHA-256 `d7541459eab14efbcda1cf6f74183b0a94eed52ffd4a0a094ad5ab38f1653696`, verdict
   `OK`, judge evidence `research/receipts/t11_139_official_eval/evidence/x86__bignum_cmul_p384_alt__BIGNUM_CMUL_P384_ALT_CORRECT/judge.txt`
   content `OK`, SHA-256 `565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3`).
   For `cmul_p521_alt`, the construction had closed and the sanctioned check had already passed the kernel (`status=checked`,
   `hyp=0`, `frees=0`, `mask=1,2,3`, constructor `X86_MK_CORE_EXEC_RULE`, conclusion SHA-256
   `51eeaa535629976d63ac85cd7d312719e4481a2d49a15058aabc068f6c9ca23d`, capture 757.697 s
   and peak 531,416 KB), but the isolated official evaluator returned judge content
   `TIMEOUT` at `.bench/s2n-bignum-bench/eval-20261229_160231/x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT.judge.txt`
   (SHA-256 `ab5b50c3846ccfef52997e6e153b187022cde34b543019aa4feaf1f732feff50`) with
   `PROFILE x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT 150.000 TIMEOUT` in
   `.bench/s2n-bignum-bench/eval-20261229_160231/ml_files_x86_bignum_cmul_p521_alt.run.outlog`
   (SHA-256 `8fa262a838809d970564cfd23cd07a980311b155789b1a15390a8ce8555df1c8`); the bwrap
   and combine logs are under `.bench/t11_140_official_eval/x86__bignum_cmul_p521_alt__BIGNUM_CMUL_P521_ALT_CORRECT/`
   (combine syntax check PASSED; run stdout SHA-256 `9808e65d3489cf43db6705533161229739f946013d503984eb2cfc5d08169bf3`,
   run stderr SHA-256 `2eb458bf923f7c8a610487ccf7615f09cdb2adc6fec737cf50bdccaa9b24952d`).
   There is no decision-0043 OK receipt, so `cmul_p521_alt` is **not admitted** and remains
   `unsupported`. The timeout is a resource-bounded evaluator outcome, not an answer
   failure, and no evidence was edited, truncated, re-run or substituted to change either
   outcome. No other closed ordinary candidate exists; the 290/898 target was not reached.

2. **Shared certified signed-product recovery and Karatsuba forms (T11.140.3).** The new
   production module `src/tools/arith_derive/signed_product.rs` introduces first-class
   `ConditionalNegationForm`, `SignedDifferenceForm`, `SignedProductForm` and
   `KaratsubaReconstructionForm` types and `ArithmeticNormalForm`/`CertifiedNormalForm`,
   `RelationshipClass::SignedProduct`, `RelationshipCandidate::SignedProduct` and
   `VerificationEvidence::CertifiedSignedProduct` integration. The forms are wired through
   the existing `normal_forms` and `relationship_discovery` architecture and the existing
   exact linear-span verifier; there is no separate solver, no routine-specific Karatsuba
   tactic, and no target, modulus, register or atom-name literal in the generic module.
   Four new generic zero-hypothesis ring lemmas were added to `tools/bridge_signed.ml`
   (`BRIDGE_SIGNED_PRODUCT_EXPANSION`, `BRIDGE_SIGN_FACTOR_LINEAR`,
   `BRIDGE_SIGN_XOR_FACTOR`, `BRIDGE_KARATSUBA_RECONSTRUCTION`); the checker reports 17
   `hyps=0` lines and `RUN rc=0`, and the new `tools/bridge_signed.ml` SHA-256 is
   `9a8eeec8a3f0994b8488cfe7a011961b3bf5d9b3e028b9b2ed102f764314a959`
   (`tools/bridge_signed_check.ml` SHA-256
   `dc5747d28dc85a5494f9d2a31f5e4f5636e2b7a6441d040675a562f31aa9385e`). The shared forms
   cross-certify across two different shapes in the abstract test contexts (64-bit
   rectangular multiplication and a 32-bit Montgomery-style product/reduction context).
   The honest measured capability expansion is **0 new emitted production rows**: the
   permitted unoptimised `arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT` and
   `arm.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_UNOPT_CORRECT` objects are still refused
   with the exact reason `montgomery-karatsuba-no-vector-product`, while the supported
   word-carry `montmul_p256_alt` fixture still returns `rc=0`. Production wiring of the
   emitter route to recover scalar signed differences, sign masks, conditional negations
   and product monomials remains the named blocker; the 48-row estimate remains a research
   hypothesis, not an acceptance result. Integration tests pass 9/0, module unit tests
   3/0; the one out-of-scope coverage test that hard-coded `official_accepted = 286` was
   reconciled to the live 287 ledger. A native refreeze updates `research/sealed/frozen.json`
   from `840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107` to
   `3be2d50367f5fd26ff5207bd4663db863c91232fe06aeb69d6b42d1ab4866a78`
   (construction-source closure
   `c673388eb3dedee1f7c52d3f5206c8964ae530b1fcc684a4ce3729a5da6bd03b`; release emitters
   unchanged `8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75` and
   `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f`;
   `freeze_sealed_engine --verify` reports `verify=ok` and `frozen_artifact verify`
   reports `verify=ok artifacts=2`).

3. **Memory-priority consolidation (T11.140.7).** The audit classified all 41 open items in
   T11.121–T11.126 as 15 `superseded_archive`, 5 `retain_resource_safety`,
   9 `retain_scalability` and 12 `retain_open` (15 + 5 + 9 + 12 = 41). The 15 superseded
   historical items — T11.121.9, T11.122.6, T11.123.3, T11.123.4, T11.123.5, T11.123.6,
   T11.123.7, T11.123.10, T11.123.15, T11.123.17, T11.124.1, T11.124.6, T11.124.8,
   T11.124.12 and T11.125.4 — are now archived in their milestone archive files with
   `Archive-record:` lines citing the consolidation receipt. Archiving closes only the
   historical obligation: the prototype components (DAG, liveness, exact arithmetic,
   symbolic, replay, space certificates, benchmark, memory-aware planner) are not
   production-wired and must not be reported as completed production capability. Five
   permanent resource-safety invariants remain in force and are not archived: T11.121.6
   (permanent semantic compatibility census), T11.122.7 (provenance/third-headline
   boundary), T11.123.16 (constructor bounds and permanent acceptance gates), T11.124.5
   (permanent guard in every bridge) and T11.124.11 (permanent memory/scaling regression
   gate). Nine scalability items remain open and are prioritised by current measured
   evidence, with **T11.124.13 first**, followed by T11.121.4/T11.122.3, T11.125.6,
   T11.124.4, T11.124.9, T11.123.9, T11.121.5 and T11.123.11. The remaining 12 items stay
   open with exact named blockers (T11.121.1, T11.121.7, T11.121.8, T11.122.4, T11.122.5,
   T11.123.8, T11.123.12, T11.123.13, T11.123.14, T11.124.7, T11.124.10 and T11.125.5).
   The historical memory blow-up is measured as resolved on the sealed/development
   `tomont_p384` runs (for example the 24,696,061,952 B cgroup peak reduced to
   570,793,984 B and completed CheckedVerdicts at 569,468 KB and 569,660 KB), but this is
   not a claim that all scalability or production integration work is complete.

4. **Evaluation-population shortfall and preserved sealed reserve (T11.140.2).** The
   population audit screened the 612 `unsupported` rows against the authoritative policy
   sets: 233 rows carry a held-out marker, 311 remain after policy screening, 162 have a
   canonical task id and local object, 81 are least-referenced, and 57 are policy-eligible
   and unassessed beyond the generic census/registry fixtures. The exposure ledger covers
   91 targets and records **0 `candidate-clean`** targets; absence of an exposure record is
   treated as unknown, not clean. Therefore no clean 18-target batch exists today, the
   shortfall against 18 is 18, and the illustrative 18-target batch drawn deterministically
   from the 57-row pool is explicitly **not preregistered** and must not be presented as an
   independent-synthesis population. No target was probed and no preregistration or sealed
   spend occurred. The active sealed reserve remains **31 ids** (file SHA-256
   `8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3`) and the spent set
   remains **9 ids** (file SHA-256
   `c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431`), both untouched.
   Any future batch requires a clean eligible population, an exposure assessment, an
   immutable preregistration under the recorded stopping conditions, and explicit owner
   authorisation before any spend.

## Verification and documentation

The documentation and finalisation keep `TODO.md`, `README.md`, `CHANGELOG.md`, the ordered
archive files, the generated `research/todo-index.{json,md}` files and this decision aligned
with the T11.140 receipts (`t11_140_candidate_and_population_audit.md`,
`t11_140_signed_product_recovery.md`, `t11_140_memory_priority_consolidation.md`,
`t11_140_test_reconciliation.md`, `t11_140_final_validation.md`,
`t11_140_closure.md`). T11.140.1, T11.140.2 (audit/stop clause), T11.140.3
(implementation plus exact blocker), T11.140.5, T11.140.7 and T11.140.8 (publication
verified: Gitea/Bitbucket `efda1cd5…`, GitHub mirror `321f2396…`, Hugging Face
`cdf89fcc…`) and T11.140.4 (phase-cost measurements and cause analysis, receipt
`t11_140_4_cmul_phase_costs.md`) and T11.140.6 (compositional integration evidence,
receipt `t11_140_6_compositional_integration.md`) are archived in
`research/todo-archive/T11.140.md`; all eight T11.140 items are closed. The live ledger and derived reports were reconciled to 287/898, the
committed tests and fixtures were reconciled to live values (`287` accepted, `611`
unsupported, `254` self-contained, `33` pending repair, `L_math=3.543210`), the 254-row
`xcii772` sampled-mutation evidence was regenerated natively, and live-count constants,
help strings and working-tree snapshot reading in `marginal_cost` were updated where the
287-row state required it. The final capped 16 GiB offline no-fail-fast suite is **581
targets, 4,801 passed, 0 failed, 9 ignored** (`cap.sh` sampled group peak 1,481,396 KiB;
65 GiB available; no cap fired), with 25/25 native checks returning RC 0
(`research/receipts/t11_140_final_validation.md`).

## Honest limits

- `cmul_p521_alt` is kernel-closed but not official-evaluator-accepted: the isolated
  evaluator reached its 150 s timeout and emitted `TIMEOUT`. Only the judge and the
  recorded profile line establish that; there is no OK receipt and no admission.
- Signed-product recovery is a certified mathematical/architecture capability, not a
  coverage advance: the emitter route still refuses the permitted scalar unoptimised
  Montgomery objects with `montgomery-karatsuba-no-vector-product`, and 0 new production
  rows were emitted. The shared forms were tested on two abstract shapes; a literal
  shared-operand Karatsuba square was not added as a separate form shape because role
  validation requires distinct role atoms.
- Archived memory items cover prototypes with tests/measurements only; production
  integration, emitted-script liveness/sharing, OCaml GC tuning and whole-census peak
  memory remain in the retained scalability queue. The T11.123.10 space certificate is a
  modeled bound, not a process memory or HOL memory bound, and is not attached to emitted
  proofs.
- The 162-row policy pool and the 57-row least-referenced subset are not certified clean;
  candidate-clean is 0, and the illustrative batch has no preregistration or independent
  claim. The sealed reserve remains preserved and untouched.
- The isolated official-evaluator logs, admission transaction and apply result live under
  `.bench/`; the receipted digests and repository receipts are the durable evidence cited
  in this decision. No evidence was tampered with to change either admission outcome.
