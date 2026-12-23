# TODO — Tekmerion (active open work)

Status: `[ ]` todo · `[~]` in progress · `[!]` blocked (done items are archived)

Rule: an item is done when its acceptance criterion is met with a receipt, not when it
looks finished. This file contains only active open work (T11.118–T11.137).

- Full open backlog by milestone: `research/todo-open/`
- Finished work archive by milestone: `research/todo-archive/`
- Generated index (every id -> status, source, receipt/evidence):
  `research/todo-index.md` / `research/todo-index.json`
- Size lint: `python3 tools/todo_lint.py` (fails above 100 KB)

## T11.136 — Final review intake 2026-12-23 (all outstanding review asks)

Priority order: hold new feature work until the development `tomont_p384` target has a verdict or exact reproduced blocker; complete the existing TODO and these review asks sequentially. Each item is done only with a receipt and actual command output.

- [ ] **T11.136.1 (P0) Two-value offset rewrite before elimination and quotient/remainder columns.** Rewrite every integer atom whose certified range spans exactly two consecutive values `[a,a+1]` as `lo + b` before elimination (using the quotient-calculus certificate where applicable), so `b` enters the same general elimination as carries and split budget/branches are not spent first; split only if `b` does not cancel. Include quotient and remainder columns (`rem_32`, `quo_32`), not only binary columns, in root/per-split elimination; test offline on the branch-33 dump (only `rem_32(sum_s157)`/`quo_32(sum_s157)` left offline) before a live run. *Acceptance:* generic implementation/tests + offline dump result + receipt.
  *Progress:* landed; details in `t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`; box open.
- [ ] **T11.136.2 (P0) Default refusal dumps, fresh private witness, and live development target.** Make every bridge refusal write a bounded refusal dump by default (safe path guard, no protected paths). Run the fresh private witness `dev_real_p384` first (no verdict since telescopes were removed), then development `tomont_p384` with timeout well above 2800 s under `tools/cap.sh`; record actual kernel verdict or exact blocker. Also correct partial-run tree reporting: 33 vs 59 are branches reached by incomplete runs, not totals; per-branch time rose roughly 48 s -> 74 s and no collapse occurred. *Acceptance:* implementation/tests + actual run outputs + receipt; no partial-total comparison.
  *Progress:* landed; details in `t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`; box open.
- [ ] **T11.136.3 (P0) Port-closure small fixes and explanations.** Fix the two undefined-acronym `DSFB` receipt-lint offenders (`CHANGELOG.md`, `SOUNDNESS.md`) so root `receipt_lint .` is clean; record the full-suite total after repairs (not only targeted counts); explain `protected_changed=True` in coverage-frontier-metamorphic receipt (distinguish deliberate test mutation from real protected-path modification). *Acceptance:* lint 0, full-suite total, explanatory receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.4 (P0) OTS target mismatches and stamped snapshots.** Identify the two target mismatches (`research/axis-a/sealed-reserve.json.ots`, `research/sealed/reserve-populations-v4-eligibility.json.ots`), recover the exact stamped file versions from git history as read-only snapshots, verify each matches its anchor, and require later changes in new separately stamped files; explain preregistration impact. *Acceptance:* snapshot files/check/tests/receipt.
  *Progress:* landed; details in `t11_136_4_6_10_ots_prereg_reachability.md`; box open.
- [ ] **T11.136.5 (P0) Repair the 11 drifted dev rows before citing scaling.** Regenerate/settle `montmul` n4..n9, `cmul` n6/n9 (arm+x86), and `madd` n4 through sanctioned tooling so the dev-row census reaches 55/55 reemitted (or name exact blockers); do not cite stale montmul scaling until repaired. *Acceptance:* census check, regenerated rows, tests/receipt.
  *Progress:* 48/55 reemitted; blockers in `t11_136_5_9_dev_rows_and_cgroup_workers.md` and T11.137.3; box open.
- [ ] **T11.136.6 (P0) Freeze attempt-2 preregistration history.** The attempt-2 builder and expected fixture must use digests recorded at the time, not today's source files; restore the historical expected hash/digests and ensure future source edits cannot move the past preregistration. *Acceptance:* builder/fixture/tests/receipt.
  *Progress:* landed; details in `t11_136_4_6_10_ots_prereg_reachability.md`; box open.
- [ ] **T11.136.7 (P0) Fixture refresh requires a written reason per file.** Add a native refresh command/tool requiring a non-empty written reason for every refreshed fixture, use it for the five refreshed fixtures with their reasons recorded, and fail closed without reasons. *Acceptance:* tool/tests/process docs/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.8 (P0) Trust-guard change audit and refusal rerun.** Explain why the preregistration hash moved (`sealed_clean_capture.rs`/`library_trust_guard.rs`): record exact change or confirm no trust-guard edit, give a line for any `library_trust_guard` change, and rerun the tests proving sealed trust refusal still holds. *Acceptance:* audit/diff/tests/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.9 (P0) Cgroup per-child worker memory limits, not RLIMIT_AS.** Replace the 1 GiB per-worker `RLIMIT_AS` isolation with validated cgroup v2 per-child `memory.max`/`memory.swap.max=0` enforcement (or exact validated mechanism), allow heavy jobs to request higher caps under the aggregate budget, and keep fail-closed isolation. *Acceptance:* implementation/tests/measured peak/receipt.
  *Progress:* landed; details in `t11_136_5_9_dev_rows_and_cgroup_workers.md`; box open.
- [ ] **T11.136.10 (P0) Reachability excludes spent ids; rehearse untouched p521.** Exclude spent/development-exposed targets (`arm.bignum_tomont_p384`) from reserve entrypoint eligibility; add a private same-shape rehearsal record for untouched `arm.bignum_tomont_p521` without protected probing; update tests/receipt. *Acceptance:* audit/tests/rehearsal/receipt.
  *Progress:* landed; details in `t11_136_4_6_10_ots_prereg_reachability.md`; box open.
- [ ] **T11.136.11 (P0) Rename unfamiliar-implementation success to private-corpus success.** Update metric/report/schema/tests/docs so `private_corpus_success` is used and outside sealed success remains 0; remove any implied external generalisation claim. *Acceptance:* report/tests/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.12 (P0) Theory-exploration discovery labelling and real branch combinations.** Relabel `weighted_carry_telescope` as "generalised from constructed examples", not discovered; anti-unify real elimination row combinations from branch 53 and other branches instead of fixtures; if power-of-2^64 weighting emerges, log it as discovered; grow the corpus well past 5 programs before making transfer claims; record HOL replay as the blocker for using the native induction check as a kernel theorem. *Acceptance:* report/log/corpus/tests/receipt.
- [ ] **T11.136.13 (P0) Remove stale construction-boundary entries.** `FWD_WC_TEL_2`/`FWD_WC_TEL_3` are already removed from the bridge; update `research/construction-boundary.json`, checker/tests and receipt so stale violations are resolved, not pending. *Acceptance:* boundary check/tests/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.14 (P0) Decision 0036 compliance audit for recent modules.** Audit T11.118–T11.128 standalone modules against the no-new-prototype rule; record for each either production wiring evidence or exact blocker/integration plan in a checked ledger/decision update. *Acceptance:* ledger/check/tests/receipt.
  *Progress:* landed; details in `t11_136_3_7_8_11_13_14_governance_fixes.md`; box open.
- [ ] **T11.136.15 (P0) Full-suite confirmation and receipt totals.** After all repairs, run the full capped offline Rust suite once and record exact total passed/failed/ignored plus any remaining limitation; update the closure receipt. *Acceptance:* actual full-suite output/receipt.

## T11.137 — Review intake 2026-12-23 (modular closure, montmul widths, no-Python frozen oracles)

Every ask in the 2026-12-23 review is captured here; each closes only with a receipt and actual command output.

- [ ] **T11.137.1 (P0) Two-value rewrite, witness and remaining 7 bad atoms.** Already landed: two-value offset rewrite and witness `dev_real_p384` (~338 MiB, < 3 min); previous blocker `carry_s48` removed; the run now stops at the `carry_s48`/4-level split limit (~1.52 GiB). The remaining dump has 7 bad atoms: 4 carries (`carry_s48`, `carry_s47`, `carry_s35`, `carry_s34`), 2 32-bit halves of one value, and input `val a_3`. Input atoms can never be settled by case split; all 7 must cancel. *Acceptance:* generic cancellation of all 7 without splitting input atoms + offline dump result + live run verdict or exact blocker + receipt.
- [ ] **T11.137.2 (P0) Modular-closure linear solve mod p before splits.** Run the modular-closure linear solve modulo prime p on the refusal dump offline first: if the residual lies in the row span mod p, the multipliers are a kernel-checkable certificate with no splits; if not, name the exact missing fact for the self-fishing loop. If it works, put modular closure before every split. *Acceptance:* offline span-membership result (multipliers or exact missing fact) + generic implementation/tests + receipt.
- [ ] **T11.137.3 (P0) Investigate montmul dev-width regression n4..n9.** All six `montmul` dev widths n4..n9 are now refused with "decoded plan has no sound close" (n4/n6 reason `montgomery-word-no-nprime-multiply`; n5/n7/n8/n9 reason `montgomery-word-limb-count`), though widths 4..9 were kernel-checked last week. Find which change narrowed the recogniser (lost capability). *Acceptance:* commit evidence/root cause + generic sound restoration with tests and dev-row freeze census effect, or exact blocker + receipt.
- [ ] **T11.137.4 (P0) No-Python exception for frozen gate oracles.** The no-Python rule must make an exception for committed frozen gate oracles (read-only, only while still runnable), while keeping the Rust-only ban for creating/editing/relying on new Python and every other Python invocation, and preserving frozen oracles for provenance. *Acceptance:* AGENTS.md rule 11 amended unambiguously + receipt.
- [ ] **T11.137.5 (P0) Maintain priority order.** Keep the priority order T11.118, T11.120, T11.122, T11.123, T11.124, T11.125, T11.127, T11.128. *Acceptance:* queue/TODO order and progress reports reflect the order; work stays sequential.

---

## T11.118 — Provenance audit, self-containment, routing redo, snapshots and canonicalisation


New asks from the latest review messages.  Priority: provenance/self-containment
audit and the `tomont` routing redo first; then snapshots/canonicalisation,
bound synthesis, production integration, and no new standalone prototypes
without production wiring.

*Progress (2026-12-22; receipt `research/receipts/t11_118_canonicalisation_wiring_and_worker_scaling.md`, decision 0036):* `.9` product-lattice adapter/v4 contract, `.11` canonicalisation/policy fence/`--canonical-preflight`, `.12` 1 GiB worker default + 4-worker selftest, `.18` private-witness reachability/`--plan-only` rehearsal. Blockers: emitter parity (`.9`/`.16`), OCaml WIP (`.13`), no spend (`.19`–`.21`); boxes open.

- [ ] **T11.118.9 (P0) No new standalone prototype until wired into production
  and demonstrably useful.** Adopt and enforce the rule: no new prototype until
  an existing one is wired into the emitter and either closes a row or speeds a
  real sealed capture.  Immediate integration targets: port product-lattice
  recognition into the Rust arithmetic-derive IR and connect it to the
  `montmul`/`montsqr` route; migrate `bridge_fwd_mont.ml`/`bridge_cmul.ml` to
  shared calculus or record deliberate separation; derive v4 eligibility fields
  and emission from the same `MontOutputContract` so definitions cannot diverge.
  *Acceptance:* production wiring + kernel/row-speed demonstration or precise
  blocker, rule documented/enforced in process, tests; pushed/mirrored.
  *Progress (2026-12-23; receipt `research/receipts/t11_118_9_production_wiring.md`):* emitter montmul/montsqr routes use the product-lattice adapter and shared `MontOutputContract`; `--lattice-preflight` additive; v4 validates via `derive_v4_mont_contract`; OCaml separation recorded; blocker: mixed product/reduction recognition needs a product-phase splitter.

- [ ] **T11.118.11 (P0) Certified canonicalisation and proof-preserving
  equivalence recognition.** Canonicalise machine semantics/register names/
  equivalent instructions, algebraic expressions, weighted sums/products/
  carries, relational systems/bases, reduction identities/residues, bounds,
  DSFB obstruction spaces, obligations, certificates and construction graphs;
  use hash-consing/e-graphs/equality saturation/congruence closure/polynomial/
  normal forms/graph canonicalisation with proof-producing rewrites and
  DSFB-guided search; sealed policy must prevent canonicalisation becoming a
  retrieval channel for prohibited target knowledge.  Measure structural reuse
  and correspondence-checking cost.  *Acceptance:* checked canonicalisation
  prototype + equivalence tests + metrics/receipt; pushed/mirrored.

- [ ] **T11.116.12/118.12 (P1) Recalibrate per-worker memory and scale workers to
  cores.** Re-set per-worker reservation from measured peak RSS plus margin
  (~1G rather than 4G) under the 16G aggregate budget so workers scale with
  cores; measure real sealed-clean throughput and memory, keep isolation.
  *Acceptance:* measured worker scaling/peak RSS/isolation tests; pushed/mirrored.

- [ ] **T11.118.13 (P1) Compositional width-parametric proof construction.**
  Prove per-limb/per-block lemmas once parametric in n (like `DEV_WC_TEL_N`) so
  each width is instantiation+short composition rather than full re-simulation;
  target the rising width exponent and enlarged closeable family; measure
  operation/wall time at widths 4–9+. *Acceptance:* real width-parametric
  conversion with measured scaling; pushed/mirrored.

- [ ] **T11.118.16 (P0) Production integration and shared typed construction
  context.** Converge standalone tools (product-lattice, adaptive exact solver,
  incremental DSFB, caches, snapshot/canonicalisation) into the production
  Rust/OCaml construction path through a shared typed construction context owning
  canonical semantics, exact workspace, dependency graph, residual state and
  permitted cache capabilities; standalone tools become consumers.  Acceptance
  criterion: at least one fresh/unfamiliar implementation through the exact
  production entry point to kernel-checked result or typed refusal, with no new
  routine-specific proof text; measure accepted coverage and marginal cost.
  *Acceptance:* concrete integration + end-to-end evidence or precise blocker;
  pushed/mirrored.
  *Progress (receipt `t11_118_16_construction_context.md`):* context
  `src/tools/construction_context.rs` owns canonical semantics/workspace/graph/
  residual/capabilities; consumers: product-lattice adapter, adaptive exact solver,
  `tools/sparse_linear_cert.rs`, `tools/incremental_dsfb.rs`; fresh p521 plan
  accepted, no-store typed-refused (`montgomery-no-result-store`); 5 tests; no kernel claim.

- [ ] **T11.118.18 (P0) Eligibility requires exact frozen production entry-point
  reachability.** Strengthen reserve eligibility to require a demonstrated
  same-shape private witness through the exact frozen production entry point/
  jail/spend driver, not just mathematical construction machinery; use private
  witnesses only, never probe protected targets before preregistration.
  *Acceptance:* eligibility rule/tooling/tests + rehearsal evidence; pushed/mirrored.

- [ ] **T11.118.19 (P1) Production convergence priorities from XCII.739–746.**
  Integrate adaptive exact solver into actual arithmetic generation; integrate
  sealed acceleration with cold/warm semantic equivalence/policy compliance;
  add executable soundness G3 coverage for new arithmetic/acceptance paths;
  certified DSFB candidate generation from admissible semantics; full modular
  cmul production path; memory-layout integration with matched peak-memory
  reductions; lifecycle benchmarking on real machine-code obligations;
  protected evaluation only after private production-path validation;
  coverage progression toward 898/898. *Acceptance:* concrete checked
  integration/measurement or named blocker; no prototype-only claim;
  pushed/mirrored.

- [ ] **T11.118.20 (P1) Cross-family transfer and compounding-knowledge experiments.** Freeze constructors/primitives after private witnesses; evaluate on fresh development population (registers, schedules, widths, modulus structures, arithmetic families, deliberately incorrect implementations, exact production entry point); measure kernel success, new handwritten text, reused primitives, DSFB obstructions, time/memory, false acceptance/contract strengthening, and matched-budget ablations A–E. *Acceptance:* preregistered protocol + measured results or honest blocker; pushed/mirrored.

- [ ] **T11.118.21 (P1) Continue the remaining T11.116/T11.117 queue after the
  Do not silently drop open items: T11.116.26–30 (898 closure, service
  convergence, compounding experiment, G3, frontier ladder), T11.117.3–14/.16
  (cold prereg, kernel-state fingerprint, fork cgroup/session gaps, cache
  boundary/firing control, generator line provenance, mutation testing,
  prediction, attempt budget, Wilson intervals, double kernel, red-team,
  frozen-spec verdict bundle, cache transparency). *Acceptance:* sequential
  evidence; no fake completion.

---

## T11.120 — Review intake, 2026-12-19 (post-XCII.770/771/772 review asks)


Every explicit ask from the two 2026-12-19 review messages is captured here and
must be closed with evidence, pushed and mirrored. Overlapping items cross-ref
the existing T11.119 entries rather than dropping either statement.

- [ ] **T11.120.2 (P0) Witness families rather than single witnesses.** For
  each eligible family, write several private implementations using different
  algorithms — Montgomery multiplication by R², shift-and-fold over the
  special form, and interleaved reduction — and require eligibility to close
  every variant within a preregistered resource budget. *Acceptance:* family
  variants generated/committed, all run under preregistered budgets, per-
  variant results and eligibility rule recorded; pushed/mirrored.

- [ ] **T11.120.3 (P1) Rehearsed-path equals run-path guard.** Eliminate the
  recurring path mismatch (the copied driver `ROOT` resolving to `.bench/`):
  add absolute/canonical path resolution and a preflight assertion/test that
  the rehearsed path and the executed path are identical before launch.
  *Acceptance:* guard/tool test and receipt; pushed/mirrored.
  *Progress:* native `rehearsal_path_guard` canonicalises paths and fails closed with five typed refusals; `sealed_spend_gate::evaluate_plan_only_target` calls it before launch. 4 tests pass; `research/receipts/t11_120_guards_census_metrics_adversarial.md`. Shell/OCaml drivers unchanged; guard enforced in the native preflight path.

- [ ] **T11.120.6 (P0) Regenerate the drifted `cmul` dev row under the current
  contract and re-settle its 100 mutants.** Regenerate the private `cmul` dev
  row (`arm.bignum_cmul_dev_n6`) and its query/object/manifest under the current
  full-reduction guard contract (`a < p_cmul_dev_n6`), re-run the 100-mutant
  campaign, then settle every survivor through emission and the kernel with
  attempt ledgers; update the defect ledger honestly. *Acceptance:* regenerated
  row + 100-mutant results + survivor settlement + tests/receipt;
  pushed/mirrored.

- [ ] **T11.120.7 (P0) Automatic dev-row freeze-drift census check.** Add a
  census/check proving the current freeze can re-emit every committed dev row
  (catching row/engine drift such as the legacy-guard mismatch automatically),
  with permanent tests and report/`--check`. *Acceptance:* tool/check/tests/
  report/receipt; pushed/mirrored.
  *Progress:* native `dev_row_freeze_census` verifies frozen emitter digests and runs `--plan-only` over all 55 committed rows; 3 tests. Report: 44 reemitted, 11 drifted (`cmul` n6/n9 arm+x86, `montmul` n4..n9, `madd` n4; `research/receipts/t11_120-measurements/dev_row_freeze_census.json`), so `--check` exits 1 until T11.120.6/generator drift is repaired.

- [ ] **T11.120.8 (P0) Repair the 33 pending self-containment rows (review
  priority 1).** Repair/replace through sanctioned generation/admission tooling
  (no raw answer/ledger edits; exact blockers where not yet repairable) so
  strict admissions can grow back toward 279, while keeping the 33 rows
  explicitly pending until repaired. *Acceptance:* repair plan/tooling/tests,
  repaired rows or exact blockers, strict headline updated honestly;
  pushed/mirrored.

- [ ] **T11.120.9 (P0) Production snapshot trust boundary, provenance closure
  and dependency-directed invalidation (review priorities 2 & 7; formalizes
  T11.119.9).** Implement `Restore(s,c)=Ok(v) => Valid(v) & Applicable(v,c) &
  Admissible(v,c)` with private-constructor validated snapshot types and no
  unchecked deserialization; propagate provenance transitively through every
  mathematical object (`P(v)=P_local(v) ∪ ⋃ P(u_i)`) including relationships,
  bounds, certificates, canonicalisation, DSFB, lemmas and snapshots; enforce
  knowledge-policy admissibility on the full dependency closure while keeping
  mathematical validity and knowledge admissibility separate; and investigate
  fine-grained dependency-directed invalidation that preserves unaffected work
  only when equivalence/dependency conditions are independently established.
  Move toward the production/Rust boundary where feasible or record the exact
  blocker. *Acceptance:* spec/invariant, implementation/tests, provenance-
  closure policy checks, invalidation design/prototype or blocker, measured
  checks/receipt; pushed/mirrored.

- [ ] **T11.120.10 (P1) Certified canonicalisation expansion (review priority
  3).** Expand certified canonicalisation/admissible structural reuse across
  additional mathematical forms, with exact certificates and transfer tests.
  *Acceptance:* implemented checked canonicalisation extensions + tests/receipt
  or precise blockers; pushed/mirrored.

- [ ] **T11.120.11 (P1) Template replacement programme (review priority 4).**
  For each target template family (Montgomery mul/sqr, almost-Montgomery,
  P521, P256K1, Karatsuba, MADD/CMADD, carry/exit-frame, modular loops), track
  four stages — inventory (done in XCII.770), generalise, replace, validate
  transfer. Replacement requires its own admissible mathematical derivation and
  provenance; merely rewriting a historically exposed template in Rust does not
  establish independence. *Acceptance:* per-family stage ledger, at least one
  end-to-end general derivation/replacement with provenance and transfer
  validation or exact blocker; pushed/mirrored.

- [ ] **T11.120.12 (P1) Mathematical dependency-compression metrics.** Publish
  the metrics alongside 898/898: \`L_math = N_supported_obligations /
  N_specialised_construction_rules\`, routine-specific proof text, specialised
  mathematical rules, general certified primitives, obligations per primitive,
  unfamiliar-implementation success, construction effort per obligation, and
  strictly admissible coverage, with desired trajectories and honest
  denominators. *Acceptance:* deterministic derived metric tool/report/tests/
  docs; pushed/mirrored.
  *Progress:* native `math_dependency_metrics` derives `L_math = 279/81 = 3.444444`, 26 certified primitives, `279/26 = 10.730769` obligations/primitive, strict coverage `246/898 = 27.394209%`, routine-specific text `3`, private-corpus `5/5`, and effort `380.649014` s / `10.017921` sessions per accepted obligation. tests pass; `research/axis-a/math-dependency-compression-metrics.{json,md}`.

- [ ] **T11.120.13 (P0) Certified generalisation and integrated bound synthesis
  (review priorities 5 & 6; extends T11.119.11).** Extend exact certified bound
  synthesis to integer/congruence/nonlinear/inductive reasoning integrated with
  DSFB, incremental relational constraints, canonicalisation and persistent
  snapshots; add certified generalisation across families. *Acceptance:* checked
  extensions/tests/receipt or precise blockers per extension; pushed/mirrored.

- [ ] **T11.120.14 (P1) Integrated DSFB discovery and capability-portfolio
  execution (review priorities 8 & 9; overlaps T11.119.10/13).** Advance
  integrated DSFB discovery and execute the frozen capability portfolio on
  admissible development populations, measuring predicted vs observed unlocks.
  *Acceptance:* measured portfolio/discovery results or precise blockers;
  pushed/mirrored.

- [ ] **T11.120.15 (P0) Adversarial corpus mandatory across every execution
  path.** Make the permanent adversarial corpus a mandatory regression gate for
  every authoritative release and exercise the same cases across cold, warm,
  snapshot-restored, canonicalised, parallel and API-mediated execution paths;
  an invalid result must not be accepted because it enters through a different
  path. *Acceptance:* path-matrix tests/tool/report + release/issuance hook and
  receipt; pushed/mirrored.
  *Progress:* native `adversarial_path_matrix` exercises 12 categories x 6 paths (cold, warm/reused, snapshot-restored, canonicalised, parallel, API-mediated) = 72/72 refused; `research/axis-a/adversarial-path-matrix.{json,md}`. Release-gate hook refuses missing/disabled/tampered paths (3 tests pass); API route exercised via `claim.assess`, broader coverage named as a limitation.

- [ ] **T11.120.16 (P0) Keep executable Rust–Lean refinement (G3), verdict
  integrity and independent evaluation continuously advanced (continuous
  foundation; overlaps T11.119.14/15).** Close concrete refinement obligations
  for new arithmetic/acceptance paths, keep verdict integrity gates current,
  and pursue independent sealed validation only after private production-path
  reachability/rehearsal; record concrete progress or named blockers.
  *Acceptance:* refinement obligations/progress, verdict-integrity evidence,
  preregistered independent evaluation or exact blocker; pushed/mirrored.

- [ ] **T11.120.17 (P1) Combined six-component unfamiliar-population demo.**
  Demonstrate snapshots, canonicalisation, generalisation, DSFB, provenance
  enforcement and permanent adversarial tests together on a substantial
  unfamiliar mathematical population, reporting honest negative results and
  ablations. *Acceptance:* preregistered protocol + measured integrated demo or
  precise blocker; pushed/mirrored.

---

## T11.121 — Resource-corrected continuation, memory diagnosis and bounded-live-state programme (review intake 2026-12-19)


Every requirement from the resource-corrected-continuation and memory-efficiency
review messages is captured here. Original XCII.773 evidence/outcome is preserved;
resource exhaustion is never treated as mathematical refutation.

- [ ] **T11.121.1 (P0) Resource-corrected continuation for attempt-2 pinned proof
  (separate preregistered investigation).** Preserve the original XCII.773
  experiment and evidence untouched; reopen as a separately preregistered
  resource-corrected continuation seeking an authoritative kernel verdict on the
  exact frozen engine, answer `7ea3fd16…`, theorem statement, artifact,
  admissible dependencies and sealed knowledge restrictions. Include all ten
  review requirements: preserve every frozen input byte-for-byte; investigate
  `RLIMIT_AS` vs OCaml heap/virtual address-space vs physical RSS/cgroup
  enforcement; remove unnecessary virtual-address restrictions and use cgroup v2
  physical-memory enforcement with sufficient host headroom; provision a
  sufficiently large execution environment (preferably 128 GiB RAM or more,
  e.g. a rented 256+ GiB machine if available and authorized — otherwise record
  the exact hardware/credential blocker honestly); record RSS, PSS, virtual
  memory, cgroup memory, allocation rates, GC statistics, elapsed time and
  termination causes; avoid arbitrary ceilings that prevent adjudication; do
  not modify proof/constructor/assumptions/knowledge to obtain success; execute
  the preserved proof for a verdict; preserve all original and continuation
  evidence and report the continuation separately without retroactively
  changing the original result or misclassifying independence; if resources
  still exhaust, identify the actual mechanism and an evidence-driven
  remediation plan. Preregister and OTS-anchor the memory limit (~200G cgroup
  `memory.max`, `memory.swap.max=0`), GC settings (defaults first; optional
  lower `OCAMLRUNPARAM` `o` as a separately preregistered run), wall time
  (several hours), any follow-up run, 1 s RSS + per-phase markers and outcome
  classes before running. Run the private p384 witness on the same machine
  first to confirm setup. *Acceptance:* stamped continuation preregistration,
  environment/credentials audit and provisioning result or exact blocker,
  witness check, preserved-proof execution, measurement/verdict or honest
  resource-limit continuation report; pushed/mirrored.
  **Partial / blocked (XCII.775):** OTS-anchored continuation preregistration
  created at `research/sealed/reserve3/attempt2/reexecution/continuation/`
  (prereg `16252b04…`, `.ots` `af4347cb…`, 200G cgroup-only plan, defaults then
  optional lower `o`, 6h timeout, 1s RSS/PSS/virtual/GC/per-phase, witness
  first) but NOT executed: audit found host total **125.45 GiB** (available
  ~65G), below the 128 GiB minimum and far below 200G cap/600G 3× headroom;
  provider CLIs (`aws`, `gcloud`, `az`, `hcloud`, `doctl`, `terraform`, etc.)
  and credentials are absent. No rental/purchase was made. **Blocker:** an
  authorized >=128 GiB (preferably 256+ GiB with headroom) host plus
  credentials/authorization is required before the continuation can run.

- [ ] **T11.121.4 (P0) Bounded-live-state proof construction programme.**
  Investigate and implement the leading memory-efficiency mechanisms with
  evidence: hash-consed immutable mathematical DAGs (with certified
  correspondence), representation-amplification measurement
  `A_i = memory_after/memory_before` at boundaries, proof liveness
  `last(v)` and peak live state
  `M_peak = max_t sum_{v in L(t)} size(v)`, memory-aware topological
  scheduling, discarding dead assumptions/intermediate state, named large
  numerals, linear-combination certificates instead of general arithmetic
  decision procedures, reference-counted/arena lifetimes, bounded proof-state
  retention, streaming certificate checking, compositional proof segmentation
  and native exact certificates. Establish the 2×/10×/50×/100× peak-memory
  targets with honest measured progress and the shared representation across
  snapshots/canonicalisation/generalisation/hash-consing/liveness/incremental/
  DSFB/dependency-invalidation. *Acceptance:* measured mechanism analysis,
  prototype/implementation/tests/report and remediation plan or precise
  blockers; pushed/mirrored.

- [ ] **T11.121.5 (P0) Admissible memory-scaling development population and
  witness families.** Do not use the spent protected target for iterative
  optimisation; build an admissible development population of increasingly
  difficult arithmetic implementations and measure peak-memory scaling versus
  instruction count, limb width, expression expansion, relationship count and
  dependencies. Implement witness families with several algorithms (Montgomery
  multiplication by R², shift-and-fold over the special form, interleaved
  reduction); require closing every variant within a preregistered resource
  budget, use the family to validate generic constructor fixes, then test
  untouched reserve ids `arm.bignum_tomont_p521` and `x86.bignum_tomont_p384`
  with a preregistered memory budget. *Acceptance:* population/variants + 
  measured scaling + generic fix validation + reserve prereg/result or exact
  blockers; pushed/mirrored.

- [ ] **T11.121.6 (P0) Permanent semantic compatibility census for every
  committed development row (extends T11.120.7).** For every engine revision
  and committed dev row establish: constructible under its original
  specification, reproducible under its original engine, compatible with the
  current engine, independently checkable, and eligible for evidence reuse,
  with automatic drift detection and exact per-row reasons. *Acceptance:*
  deterministic tool/check/tests/report/receipt; pushed/mirrored.
  **Progress:** `src/tools/dev_row_freeze_census.rs` (schema `/2`) adds per-row compatibility dimensions with exact reasons, construction-record/sealed-manifest inputs and source digests; tests in `tests/t11_121_122_semantics_targets_plan.rs`, receipt `research/receipts/t11_121_122_semantics_targets_plan.md`. Only the 5 committed construction records provide original-engine/independent-verdict evidence; other rows report `unknown`. Checkbox open.

- [ ] **T11.121.7 (P1) Expand the concrete semantic model beyond 6/48 sampled
  rows.** Extend the instruction/concrete model to support more ARM/x86
  mnemonics and memory forms so mutation testing and DSFB candidate
  falsification gain leverage; keep unsupported rows explicit and honest.
  *Acceptance:* supported-set expansion, score table/tests/receipt;
  pushed/mirrored.
  **Progress:** ARM straight-line model expanded (`ldrb`/`strb`, shifts, `extr`, `umull`, `cset`/`csetm`, `cneg`/`cinv`, `mvn`, `clz`, shifted add/sub, indexed/writeback memory, SP base) with `sqr`/`sqrmod`/`half` templates and a `concrete_model_coverage` before/after report; branch/loop and x86 remain refusals. Receipt `research/receipts/t11_121_122_semantics_targets_plan.md`; checkbox open.

- [ ] **T11.121.8 (P0) Production snapshot integration as a research objective.**
  The prototype restore/cold ratio (~0.99) demonstrates no speedup yet and no
  HOL kernel-state serialization; integrate production snapshots with real
  mathematical-state reuse and measure honestly (cross-ref T11.119.9 /
  T11.120.9). *Acceptance:* production integration/prototype with measured
  restore/cold and HOL serialization blocker/result or exact blocker;
  pushed/mirrored.

- [ ] **T11.121.9 (P0) Updated priority order and continuous foundations.**
  Track the revised order explicitly: 1 production snapshots, 2 certified
  canonicalisation, 3 bounded-live-state construction, 4 repair 33 pending
  rows, 5 certified generalisation, 6 integrated bound synthesis, 7
  dependency-directed invalidation, 8 DSFB production integration, 9
  capability-portfolio execution; G3 executable refinement and independent
  adjudication remain continuous. *Acceptance:* each direction has a tracked
  task, evidence or named blocker; get the mathematical verdict first and
  optimise memory afterwards; never confuse resource failure with mathematical
  failure.
  **Progress:** native `priority_order_ledger` (`research/axis-a/priority-order-ledger.json/.md`) maps 9 directions and 2 continuous foundations to tasks/evidence/blockers and records the verdict-first principle; tests in `tests/t11_121_122_semantics_targets_plan.rs`; checkbox open.

---

## T11.122 — Work within the existing 125.45 GiB machine; memory efficiency as first-class (review intake 2026-12-19)


External hardware provisioning is NOT a prerequisite. The existing 125.45 GiB
machine is the engineering constraint; the 200 GiB ceiling is an unvalidated
proposal, not an established requirement. Capture and execute every requirement.
Order of work from the review: free/identify the host memory holder and establish
the safe exclusive-host budget; run the per-phase `tomont_p384` diagnosis; fix
the constructor generically (never a branch for this one target); validate on
the private witness family; then spend one untouched `tomont` reserve id as the
sealed test. If the diagnosis shows the pinned answer levels off below ~100G,
also run the exclusive-host attempt-2 continuation. Getting the mathematical
verdict remains separate from optimising memory:

- [ ] **T11.122.3 (P0) Bounded-live-state and representation-efficiency
  programme with 2×/10×/50×/100× targets.** Implement/demonstrate asymptotic
  reductions without weakening correctness/sealed integrity/adjudication:
  hash-consed immutable mathematical DAGs, certified canonicalisation, sparse
  exact arithmetic, mathematical liveness `last(v)`/peak live-state and
  dependency-aware reclamation, phase-scoped allocation, bounded proof-state
  retention, streaming certificate checking, compositional proof segmentation,
  compact native Rust certificates, elimination of repeated symbolic expansion
  and memory-aware execution scheduling; ensure improvements survive the whole
  Rust-to-HOL pipeline and do not merely relocate amplification. Measure
  2×/10×/50×/100× peak-memory targets on matched equivalent obligations with
  honest negative results. Deeply research term sharing/proof compression/
  certifying algorithms/graph pebbling/compiler liveness/memory-aware
  scheduling/OCaml runtime in local receipts and public literature with
  verified citations. *Acceptance:* per-mechanism implementation/prototype or
  measured defect, matched baselines/regression gates, literature note, tests/
  receipt; pushed/mirrored.
  **Progress (2026-12-22):** `memory_efficiency` report extended with
  `target_ladder`: measured matched-equivalent pairs, 2x/10x/50x/100x achieved
  vs not achieved, per-mechanism status, matched regression gates, and
  `rust_to_hol_pipeline=not-measured` / no HOL memory claim; schema extended
  additively and baseline regenerated; report regenerated under
  `research/receipts/t11_123_measurements/`; tests in
  `tests/t11_121_122_semantics_targets_plan.rs`; receipt
  `research/receipts/t11_121_122_semantics_targets_plan.md`. Checkbox open.

- [ ] **T11.122.4 (P0) Resource-corrected continuation within the existing-host
  safe budget.** Replace the external-hardware prerequisite: use the justified
  exclusive-host safe cap (up to ~100G if validated) on the existing machine
  with cgroup-only enforcement, swap off, witness-first, frozen proof/engine/
  knowledge unchanged, separately preregistered and OTS-anchored; preserve the
  original XCII.773 outcome. If diagnosis shows the pinned answer levels off
  below ~100G, execute the attempt-2 exclusive-host re-execution as well. If it
  still exhausts, record the exact mechanism and evidence-driven remediation. *Acceptance:*
  revised locally feasible prereg/OTS, execution result/verdict or honest
  resource-limit, separate classification; pushed/mirrored.

- [ ] **T11.122.5 (P1) Housekeeping: upgrade the 7 pending OTS timestamps and
  run the fresh full test suite before calling batches final.** Run
  `.bench/ots-venv/bin/ots upgrade` on the 7 pending anchors (record actual
  outcomes; pending/non-confirmed claims remain honest), and run full Rust +
  Python discovery + derived checks fresh with actual outputs in the receipt.
  *Acceptance:* OTS upgrade logs/status, fresh full test outputs; pushed/
  mirrored.

- [ ] **T11.122.6 (P0) Remove hardware procurement as an execution blocker.**
  Reopen T11.121.1 from hardware-blocked to the existing-host exclusive mode
  above; keep the OTS-anchored plan but do not let 200G/128G rental become a
  dependency. Record explicitly that better algorithms reduce requirements for
  all 898 obligations. *Acceptance:* revised decision/prereg/continuation plan
  tied to T11.122.1–.4; pushed/mirrored.
  **Partial (XCII.776):** decision 0027 records the existing-host budget and
  removes hardware procurement as a prerequisite; the OTS-anchored 200G
  continuation prereg remains immutable and must be superseded by a separately
  registered existing-host plan (T11.122.4) after exclusive-host blockers are
  resolved.
  **Progress (2026-12-22):** decision 0037
  (`research/decisions/0037-existing-host-exclusive-continuation-protocol.md`)
  and `research/sealed/reserve3/attempt2/reexecution/continuation-existing-host/plan.json`
  tie continuation to the measured existing-host reserve-policy safe cap
  (8 GiB reserve; snapshot MemAvailable 102.445 GiB -> 94 GiB), witness-first,
  cgroup-only, swap-off, prereg/OTS protocol, preserving XCII.773 separately
  and stating that better algorithms reduce requirements for all 898
  obligations. Not executed: exclusive-host audit refuses on active swap and
  competitor gates; new preregistration/OTS not created; exact blocker
  recorded. Checkbox open.

- [ ] **T11.122.7 (P1) Provenance/third-headline follow-through.** Keep the
  third headline (**1/898** post-lock clean-provenance self-contained) separate
  and grow it via clean constructions; no change to the 279 historical / 246
  strict headline without sanctioned repair. *Acceptance:* tracked in
  dashboard/receipts; pushed/mirrored.

---

## T11.123 — Radical Mathematical Memory Efficiency Programme (review intake 2026-12-19)


Stock HOL Light is a fact, not a preference: the official evaluator runs stock
HOL Light, so kernel/HOL improvements are a separate track and never make an
emitted benchmark answer cheaper under the official check. Stage 0 (find the
cause by measurement) comes first; every later measurement depends on it. The
existing 125.45 GiB workstation is sufficient; no hardware procurement as a
solution; 898/898 remains non-negotiable. Memory efficiency must reinforce
snapshots, canonicalisation, generalisation, incremental exact computation,
DSFB, dependency-directed invalidation, provenance, sealed knowledge and
independent adjudication. Capture every requirement and execute sequentially:

- [ ] **T11.123.3 (P0) Persistent canonical immutable mathematical DAG.**
  Investigate/implement where justified: hash-consing, structural interning,
  certified canonicalisation, compact typed node identifiers, shared immutable
  subexpressions, content-addressed mathematical objects, efficient structural
  equality, copy-on-write state, persistent dependency graphs, weak or bounded
  interning to prevent retention leaks, compact snapshot representations;
  avoid repeatedly allocating equivalent objects; establish semantic
  equivalence through certified transformations, not assumed from hash identity.
  *Acceptance:* measured mechanism/prototype + certified correspondence/tests,
  or exact blocker; pushed/mirrored.

- [ ] **T11.123.4 (P0) Mathematical liveness analysis and bounded-live-state
  construction.** Compiler liveness, register allocation and graph pebbling for
  mathematical objects: `last(v) = max_{u:v in deps(u)} position(u)`, peak live
  state `M_peak=max_t sum_{v in L(t)} size(v)`, minimum live dependency
  frontier; dependency-directed reclamation, phase-scoped arenas, bounded
  proof-state retention, explicit ownership/lifetime boundaries, streaming
  transformations, memory-aware topological scheduling, bounded caches and safe
  release of completed branches. Optimise peak live state, not merely total
  allocation. *Acceptance:* measured mechanism/prototype + tests/report;
  pushed/mirrored.

- [ ] **T11.123.5 (P0) Compact exact arithmetic.** Measured combination of:
  sparse exact matrices, adaptive sparse/dense representations, checked native
  integer arithmetic with promotion, compact arbitrary-precision integers,
  delayed rational normalisation, fraction-free elimination, modular arithmetic
  with exact reconstruction and verification, incremental factorisation, block
  decomposition, scratch-buffer reuse, allocation-efficient arithmetic kernels,
  cache-aware layouts and structure-of-arrays where beneficial; choose by
  measured workload characteristics; preserve exactness and independent
  certificate checking. *Acceptance:* implementations/prototypes + benchmarks/
  tests or exact blockers; pushed/mirrored.

- [ ] **T11.123.6 (P0) Eliminate symbolic expression explosion.** Factored and
  sparse representations; lazy and explicit substitutions; shared symbolic
  environments; certified rewriting; memoised normalisation; compact weighted
  arithmetic relationships; generalised arithmetic identities; controlled
  equality saturation; incremental symbolic execution; compositional
  state-transition reasoning. Do not expand expressions merely to simplify them
  again; avoid exponential/superlinear duplication wherever a compact
  equivalent exists. *Acceptance:* measured hotspot fixes/tests/report;
  pushed/mirrored.

- [ ] **T11.123.7 (P0) Redesign proof construction and certificate replay.**
  Proof segmentation, explicit mathematical interface theorems, streaming
  certificate replay, dependency-aware certificate ordering, compact arithmetic
  certificates, reusable certified primitives, incremental adjudication,
  proof-producing normalisation, memory-aware proof scheduling and
  bounded-live-state checking; preserve theorem statement, machine
  correspondence, assumptions and authoritative acceptance semantics; do not
  silently replace kernel adjudication with unverified native computation.
  *Acceptance:* implementation/prototype + tests/report or exact blocker;
  pushed/mirrored.

- [ ] **T11.123.8 (P0) Profile HOL Light itself; respect stock HOL Light.**
  Profile actual term representation, theorem construction, substitutions,
  rewriting, tactic execution, arithmetic conversions, proof-state retention and
  OCaml runtime behaviour; determine whether dominant inefficiencies arise from
  emitted proof scripts, OCaml bridges, tactic algorithms, HOL Light term
  construction, repeated normalisation, retained references or subsystem
  boundary representation expansion. Prefer proof-producing improvements
  outside the trusted kernel; any kernel-affecting change needs explicit
  soundness analysis, formal refinement, versioning and independent validation.
  Stock HOL Light remains the official evaluator; a faster HOL Light is a
  separate track, never a substitute for cheaper benchmark answers under the
  official check. *Acceptance:* profile/findings + safe improvements or exact
  blockers; pushed/mirrored.

- [ ] **T11.123.9 (P0) Emitter bounded-live-state, sharing and arithmetic fixes.**
  Name each instruction result with a fresh abbreviation so symbolic state
  holds names not nested expressions; compute register/flag liveness from the
  decoded program and drop dead facts after last use so memory depends on live
  values, not routine length; never expand abbreviations across the whole goal;
  target conversions at specific subterm positions and keep terms shared
  between steps. Replace general arithmetic decision procedures on large terms
  with explicit linear-combination certificates checked in cost linear in the
  certificate; keep big constants as named numerals (`p_384`, `C=2^128+2^96−
  2^32+1`) with small precomputed multiplication lemmas; never expand a full
  product polynomial; prove per limb using the parametric carry telescope
  (`DEV_WC_TEL_N`) and per-limb lemmas so memory grows linearly with width.
  Tune OCaml GC settings last (`OCAMLRUNPARAM o` can cut peak up to ~2× at CPU
  cost; not the root fix). This changes emitted answers: refreeze, re-emit and
  re-check the whole census through strict self-containment, compare memory
  peaks across all 246 self-contained rows; keep pinned attempt-2 answer
  unchanged; next sealed run on `arm.bignum_tomont_p521` or
  `x86.bignum_tomont_p384` carries preregistered 1–2 GB memory budget.
  *Acceptance:* measured fixes + generic constructor tests + witness-family/
  census validation or exact blocker; pushed/mirrored.
  **Partial (XCII.778):** replaced the giant forward-Montgomery `INT_ARITH_TAC`
  with a bounded explicit linear-combination certificate + guard (limit 8) in
  `tools/bridge_fwd_mont.ml`; 40-check OCaml selftest + 7 Python tests pass;
  development `tomont_p384` no longer OOMs (22.8 GiB-class blow-up → cgroup
  peak 570,793,984 B, max live 488,969,632 B, gate pass), private witness still
  checks with same conclusion (cgroup peak 454,541,312 B). Remaining: residual
  quotient atom forcing failure `FWD_REAL: cannot force residual quotient
  atoms`, other `tools/bridge.ml` direct `INT_ARITH_TAC` call sites, and
  refreeze/re-emit/full census validation under separate authorization.

- [ ] **T11.123.10 (P0) Space certificates for every emitted proof (frontier).**
  Carry a certified upper bound on memory needed to check each emitted proof,
  derived from liveness analysis, term-size bounds and abbreviation structure;
  admission requires measured peak <= certified bound. This makes
  bounded-live-state checking a theorem-like property, not only a benchmark
  number; target tightness within 2× (measured peak at least half certified
  bound). *Acceptance:* bound derivation/tool/proof-carrying emission + tests/
  report or exact blocker; pushed/mirrored.

- [ ] **T11.123.11 (P0) Pebbling-optimal proof scheduling (frontier).** Treat the
  proof as a graph of theorem dependencies and compute the evaluation order
  minimising peak live theorems (register allocation applied to proof state /
  graph pebbling); make the emitter actually emit the script in that order.
  *Acceptance:* scheduler + emitted-order integration + matched measurements/
  tests or exact blocker; pushed/mirrored.

- [ ] **T11.123.12 (P0) Reflective arithmetic inside stock HOL Light (frontier).**
  Prove a compact normaliser for ring and modular arithmetic correct once
  inside HOL; each arithmetic obligation runs that verified procedure instead of
  building a huge term and rewriting it. No kernel change; works under the
  official evaluator; deepest fix for arithmetic-normalisation blow-up.
  *Acceptance:* formal soundness proof + integration + measured improvement or
  exact blocker; pushed/mirrored.

- [ ] **T11.123.13 (P0) Second memory kernel with maximal sharing (frontier).**
  Tekmerion kernel with maximal sharing, hash-consed terms and arena lifetimes
  checking the same certificates as stock HOL Light; admit a row only when both
  kernels agree. Provides frontier memory profile plus independent checking;
  preserve trusted-base/decision gates and explicit soundness analysis.
  *Acceptance:* kernel/prototype + agreement tests + soundness analysis or exact
  blocker; pushed/mirrored.

- [ ] **T11.123.14 (P0) Beat human proofs on cost (frontier).** Use upstream
  proofs' own time and memory under stock HOL Light as reference and aim to
  verify the same theorems with less memory and less time. Keep Decision 0002
  intact: run upstream only inside the jail; extract only resource numbers,
  never proof text; log each run as its own exposure class; never increment
  proof-consultation exposure. *Acceptance:* preregistered resource comparison
  protocol + measured numbers or exact blocker; pushed/mirrored.

- [ ] **T11.123.15 (P0) Permanent memory-scaling benchmark and publication
  axis.** Admissible development populations spanning limb widths, instruction
  counts, relationship counts, expression depths, coefficient bit lengths,
  dependency graph complexity, independent/coupled carry chains, modular
  reduction/inversion, Montgomery conversion/multiplication/squaring, sparse/
  dense systems, nonlinear and inductive obligations; matched workloads,
  reproducible configs, ablations and statistically defensible measurements;
  distinguish constant-factor from asymptotic improvements. Publish memory per
  theorem, growth with width and space-certificate tightness across the whole
  census; memory becomes a frontier dimension. *Acceptance:* benchmark corpus/
  protocol + deterministic reports/tests; pushed/mirrored.

- [ ] **T11.123.16 (P0) Targets, constructor bounds and permanent acceptance
  gates.** Keep the 2×/5×/10×/25×/50×/100× peak-memory ladder anchored to
  completed runs (private witness baseline ~0.39 GB, then each fixed target's
  own baseline after its first complete run); never compare incomplete
  resource-limited executions with completed ones. Frontier targets: memory
  roughly linear in width; space-certificate tightness within 2×; every row
  checkable on a 16 GB laptop. Each constructor declares a memory bound (live
  values × term-size bound × instruction count); exceeding it is a constructor
  defect caught on the private corpus before any reserve run; census records
  peak memory per row and a regression fails if any row's peak more than
  doubles; scaling tests near-linear. Preserve correctness, exact arithmetic,
  theorem/artifact binding, self-containment, provenance, sealed
  noninterference, independent adjudication, G3 executable refinement,
  deterministic reproducibility and permanent adversarial refusal behaviour;
  add regression gates preventing eliminated inefficiencies from returning.
  *Acceptance:* bound declarations/census gates/tests/report; pushed/mirrored.

- [ ] **T11.123.17 (P0) Research depth, discipline and order.** Deeply research
  hash-consing/maximal sharing, persistent functional data structures, term
  graph rewriting, proof compression, certifying algorithms, reflection/
  verified decision procedures, graph pebbling/space complexity, compiler
  liveness, register allocation, memory-aware DAG scheduling, streaming
  verification, sparse exact linear algebra, OCaml GC/allocation profiling,
  memory-efficient theorem proving, incremental computation and compact
  symbolic execution; verified citations, no fabricated references; seek
  frontier improvements rather than reproducing existing approaches. Stage 0
  diagnosis comes first; after it the six tracks (emitter bounded-live-state/
  sharing/arithmetic, space certificates, pebbling scheduling, reflective
  arithmetic in stock HOL Light, second memory kernel, human-proof cost
  comparison/publication axis) can proceed sequentially under AGENTS.md's
  one-subagent rule. Capture every requirement in TODO, implement/integrate/
  benchmark/independently validate/document, do not mark prototypes as
  production or theoretical gains as measured, never weaken sealed mode, and
  preserve all previous evidence. *Acceptance:* literature note + ordered task
  ledger + progress receipts; pushed/mirrored.
  **Native progress (items remain open):** added `src/tools/memory_efficiency/` + `src/bin/memory_efficiency.rs`, schema `tekmerion.memory-efficiency.v1.json`, `tests/t11_123_memory_efficiency.rs`, receipts `t11_123_memory_foundations.md`, `t11_123_17-literature-ledger.md`, `t11_123_measurements/`. Measured `.3` DAG, `.4` liveness, `.10` space certificates, `.11` scheduler, `.15` scaling, `.16` gates, `.17` literature. Blockers: `.8` HOL profiling, `.9` WIP, `.12` HOL proof, `.14` protected proofs. All boxes open.
  **Part 2 native progress:** added `memory_efficiency/{arithmetic,symbolic,replay,shared_kernel}.rs`, CLI, `tests/t11_123_memory_efficiency_part2.rs`, receipt `t11_123_memory_efficiency_part2.md`, `t11_123_measurements/part2/`. Measured `.5` exact matrices/rationals/Bareiss/CRT, `.6` `CanonicalDag`/substitutions/saturation, `.7` replay/space certs, `.13` non-authoritative shared-term kernel (not verdict path). Blockers: `.8` HOL run, `.9` WIP, `.12` HOL proof, `.14` protected proofs, `.13` stock-HOL agreement. All boxes open.

---

## T11.124 — Close the forward-Montgomery gap and make bounded certificates universal (review intake 2026-12-19)


Stage 0 found one named cause (failed `INT_ARITH_TAC` probe over 46 assumptions)
and T11.123.9 reduced the development `tomont_p384` peak from 24.70 GB to
570.79 MB, but the run now stops on `FWD_REAL: cannot force residual quotient
atoms`. Rational LP cannot prove integer-quotient branches; integer rounding
and deciding outside the kernel are required. The reviewer's order is:
(1) integer rounding + decide outside, closing `tomont_p384` as a development
row with a kernel-checked verdict; (2) find the 20 GiB reference holder;
(3) apply guard/certificate path to every bridge route; (4) re-emit the full
census with peak memory per row through the strict gate. Capture every
requirement:

- [ ] **T11.124.1 (P0) Integer rounding and decide outside; close development
  `tomont_p384`.** Find each residual quotient's exact integer range by exact
  interval reasoning over decoded bounds outside HOL; decide whether the atom
  is 0/1 outside the kernel; emit one kernel-checked certificate for the true
  branch (never probe with a failing proof). Add integer rounding inside the
  certificate: derive `a*x <= b` with integer coefficients and round to
  `a*x <= floor(b)` via a Chvátal–Gomory-style kernel step (e.g. a single
  kernel step from `x < y + 1` to `x <= y`); each rounding step must be linear
  to check so memory stays bounded. Refuse uncertifiable atoms explicitly;
  never fall back to an open-ended decision procedure. Add tests across
  query/equality/inequality/quotient/rounding cases; run private p384 witness
  and development `tomont_p384` (under decision 0028/authorized dev cap only)
  to a kernel-checked verdict if possible, measuring peak memory/allocations
  and ledger gate. *Acceptance:* generic rounding+decide-outside implementation,
  tests, development run result/closed verdict or exact next blocker, receipt;
  pushed/mirrored.
  **Progress (XCII.780):** added derived `FWD_INT_LT_SUC_LE`, bounded
  Chvátal–Gomory rounding replay, exact integer interval propagation and
  decide-outside in `tools/bridge_fwd_mont.ml`; `fwd_try_force_atom` now emits
  at most one certificate and refuses uncertifiable atoms explicitly with
  `FWD_UNCERTIFIABLE_ATOM`. 69-check OCaml selftest + 9 Python tests pass;
  private p384 witness still checked (cgroup peak 466,337,792 B); development
  `tomont_p384` markers 532→382, cgroup peak 556,765,184 B, max live 443,809,128 B,
  failing-proof probes 150→0, ledger gate pass. Next blocker: 75/75 residual
  quotient atoms are not singleton 0/1 (32 free binary carry atoms 0..1 and 43
  non-binary word/input atoms); need branch/case handling of free binary atoms
  and/or generic decoded normalisation before a verdict. Receipt
  `t11_124_1-fwd-rounding-decide.md`; keep open.

- [ ] **T11.124.4 (P0) Filter relevant assumptions and decide outside the
  kernel.** For every bridge goal, select only hypotheses sharing variables
  with the goal (transitively through dependencies); usually a handful, not
  46. Keep the decision outside HOL and emit one certificate for the true
  branch; never run a general decision procedure as an oracle that must fail
  to return a verdict. Add measurement of assumption closure size and first
  successful branch. *Acceptance:* implementation/tests + measured closure
  reduction; pushed/mirrored.

- [ ] **T11.124.5 (P0) Make the guard permanent in every bridge, with explicit
  resource guarantees/classified refusal.** Apply the bounded assumption
  threshold guard and certificate path to all bridge routes, including the
  remaining direct `INT_ARITH_TAC` sites in `tools/bridge.ml` (approx lines
  1914, 1922, 3383, 3458, 3478, 4548, 4598, 4611, 6008), not just
  forward-Montgomery. Refuse above threshold fail-closed; no silent fallback
  to the expensive algorithm. Classify refusals explicitly and guarantee that
  a bounded path cannot reintroduce the original memory explosion. Add
  tests/static checks for every route. *Acceptance:* all routes routed/guarded,
  refusal classes/tests, equivalence/census validation plan or exact blocker;
  pushed/mirrored.

- [ ] **T11.124.6 (P0) Verify bounded-path measurements and full run.**
  Independently verify the 43× memory reduction (24,696,061,952 B →
  570,793,984 B cgroup peak; live heap 21,548,603,688 B → 488,969,632 B;
  runtime 110.928 s killed → 61.791 s) and resolve the 1200 s timeout issue so
  the development proof can complete instead of timing out without hitting
  the cap. Establish an authoritative kernel-checked verdict and peak memory
  per row; target sub-gigabyte / <1 GB execution where feasible. Do not
  compare incomplete resource-limited runs with completed runs. *Acceptance:*
  reproducible measurements + completed verdict or exact blocker/receipt;
  pushed/mirrored.

- [ ] **T11.124.7 (P0) Re-emit and re-check the full census with peak memory
  per row through the strict self-containment gate.** After generic fixes,
  re-freeze/re-emit/re-check census rows, record per-row peak memory and
  peak/certificate data, run strict self-containment validation, and update
  the memory ledger/scaling reports. Keep the pinned attempt-2 answer
  byte-identical; do not rewrite frozen sealed evidence; document digest/
  answer changes only. *Acceptance:* full census re-emission/validation report
  or exact authorized blocker; pushed/mirrored.

- [ ] **T11.124.8 (P0) Generalise bounded certificates across arithmetic
  families.** Make the bounded linear certificate a shared primitive for
  ADD/SUB carry/borrow conservation, CMUL weighted scalar relationships,
  CMADD/MADD product/accumulation, MUL/SQR product-lattice identities, TOMONT
  conversion, DEMONT reduction/output, MONTMUL cancellation, MONTSQR
  symmetric products, and modular quotient/remainder relationships where
  linear; identify nonlinear/inequality/machine-correspondence parts requiring
  their own certified constructions. *Acceptance:* family-stage ledger +
  at least one generic implementation/transfer validation or exact blockers;
  pushed/mirrored.

- [ ] **T11.124.9 (P0) Streaming and liveness-aware certificate replay; integrate
  certificates with architectural multipliers.** Replay certificates with
  bounded live state, release dead premises at last use, and make certificate
  objects reusable/canonicalisable/snapshottable/incrementally extendable/
  generalisable with explicit provenance and dependency invalidation. Ensure
  streaming/snapshot/canonicalisation do not retain unnecessary state or
  unbounded caches. *Acceptance:* integration prototype/measurements/tests or
  exact blockers; pushed/mirrored.

- [ ] **T11.124.10 (P0) Verified reflective checkers (frontier).** Establish a
  compact certificate-checker specification inside HOL once
  (`Check(A,b,q,c,λ) ⇒ Valid(A,b,q,c)`), run the checker on concrete
  certificates, and keep discovery outside the trusted kernel. Preserve
  executable-refinement (G3) obligations and independent adjudication; no
  unverified native computation replacing kernel acceptance. *Acceptance:*
  formal soundness proof + executable checker integration + measured memory/
  tests or exact blocker; pushed/mirrored.

- [ ] **T11.124.11 (P0) Permanent memory/scaling regression gates and census
  metrics.** Record peak memory per row, assert a regression gate for any
  row's peak >2× baseline, add near-linear width/instruction/relationship
  scaling tests, and publish memory per theorem, growth with width and
  certificate tightness across the census. Ensure gates cover all 246
  self-contained rows and fail closed on instrumentation mismatch. *Acceptance:*
  gates/tool/report/tests; pushed/mirrored.

- [ ] **T11.124.12 (P1) Mathematical information density and predictive
  memory-aware discovery.** Track bytes per unique node, allocated bytes per
  retained node, memory per established relationship, intermediate terms per
  final certificate, structural sharing ratio, unnecessary retained objects
  (target ~0), repeated normalisation work (target ~0), peak memory per
  completed proof and adjudicated coverage. Use memory ledger to predict
  likely memory of proof plans and select DSFB derivations by
  `J(d)=αT(d)+βM_peak(d)+γA(d)+δS(d)` subject to identical assurance; turn
  memory ledger into a predictive execution planner. *Acceptance:* metrics/
  planner prototype + matched workload/report/tests or exact blockers;
  pushed/mirrored.

- [ ] **T11.124.13 (P1) Integrate all multipliers and prioritise production
  memory reductions.** Integrate snapshots, certified canonicalisation,
  generalisation, hash-consing, liveness analysis, incremental computation,
  DSFB, dependency-directed invalidation and memory-aware mathematical
  planning over a common representation. Prioritise verified production
  improvements over standalone prototypes: one completed 10× reduction beats
  ten prototypes. Keep the 5×/10×/25×/50×/100× ladder anchored to completed
  runs (private witness ~0.39 GB is the bar; target sub-gigabyte execution),
  require authoritative kernel verdicts, and translate memory efficiency into
  accelerating the non-negotiable 898/898 objective. *Acceptance:* integrated
  implementation/measured progress + 898/898 tracking receipt; pushed/
  mirrored.

  **Native progress (items remain open):** added `certificate_families`, `assumption_closure`, `memory_regression_gate`, `memory_aware_planner`, `memory_reduction_ledger` + tests/receipt `t11_124_certificates_gates_planner_integration.md`. Measured `.8` ten families/transfer widths 2..9, `.11` fail-closed gate (246-row gap), `.12` density/`J(d)`, `.13` ladder 397,303,808 B and 279 accepted/246 strict, `.4` closure 46->6. Blockers: `.1`/`.5`/`.6`/`.7` WIP/verdict, `.9` wiring, `.10` HOL proof. All boxes open.

---

## T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19)


Bounded certificate execution is now the main direction: establish mathematical
primitives once, instantiate them across arithmetic families, and give
snapshots/canonicalisation/generalisation/DSFB/memory-aware execution a common
certificate representation. This revision is a roadmap update; the next
substantive milestone must be a completed authoritative proof with a fraction
of the previous memory and evidence that the improvement transfers.

*Progress (`t11_125_quotient_calculus_and_certificate_ir.md`):* native modules/CLIs/schema/tests for `.1` quotient calculus, `.2` telescope reuse widths 2..9, `.3` compact certificate IR/DAG (8 variants, validator, canonical sharing), `.5` bounded streaming replay (HOL reflective checker open). Concrete/symbolic checks only; no verdict-path change. Blockers: `.4` active T11.135.1 WIP/no verdict; `.6` production integration/coverage. Boxes open.

- [ ] **T11.125.1 (P0) Shared certified quotient calculus.** Establish once and
  reuse across arithmetic families: floor and ceiling identities, truncation
  error, reciprocal approximation (e.g. Barrett), high-word multiplication,
  quotient-error bounds, correction-count derivation
  (`q-k <= qhat <= q => 0 <= x-qhat*p < (k+1)*p`, at most k conditional
  subtractions), conditional correction, radix decomposition and congruence
  preservation. Compact mathematical constructions, not enormous symbolic
  expansions; exact certificates and independent checking. *Acceptance:*
  generic calculus + proofs/checker + tests and transfer to at least one
  arithmetic family; pushed/mirrored.

- [ ] **T11.125.2 (P0) Certificate generalisation across four reuse levels.**
  Instance -> structural (register/schedule transfer) -> parametric (limb
  widths/constants/admissible moduli) -> compositional (combine independently
  established constructions). Establish the general weighted-carry telescoping
  identity once (`ca_i+b_i+k_i=r_i+B*k_{i+1} => cA+D+k0=R+B^n*kn`), instantiate
  per machine-specific limb width and independently verify each instantiation;
  reduce discovery cost, certificate size, intermediate theorems, symbolic
  expansion, kernel allocation and routine-specific machinery. *Acceptance:*
  level-stage ledger + parametric/compositional implementation/transfer tests
  or exact blockers; pushed/mirrored.

- [ ] **T11.125.3 (P0) Shared certificate intermediate representation and DAG.**
  Define a compact certificate IR with node variants at least
  `LinearCombination`, `Inequality`, `QuotientBound`, `Congruence`,
  `ProductIdentity`, `RangePreservation`, `Instantiation`, `Composition`;
  nodes reference existing mathematical objects by compact identifiers rather
  than recursively duplicating contents; the authoritative checker validates
  each node's mathematical consequence, applicability and dependency closure.
  Use it as the common foundation for snapshots, canonicalisation,
  generalisation, DSFB and memory-aware execution; measure structural sharing.
  *Acceptance:* schema/checker/compact-dag implementation + tests and measured
  sharing/size; pushed/mirrored.

- [ ] **T11.125.4 (P0) Completed bounded-certificate execution verdict and
  measured memory.** Close the remaining quotient-integer-rounding/decide-
  outside gap and obtain a completed authoritative kernel verdict with measured
  peak memory, not a prototype; verify quotient-atom range computation and
  Chvatal-Gomory-style rounding, no failing-proof oracle, filtered relevant
  assumptions, permanent guard in every bridge, and classified refusal with no
  silent fallback. *Acceptance:* completed verdict + measured memory + tests/
  receipt or exact blocker; pushed/mirrored.

- [ ] **T11.125.5 (P0) Compact certificate DAG, streaming replay and reflective
  checking.** Measure compact certificate structural sharing; replay streaming
  with bounded live state; investigate/prove a compact checker specification
  inside HOL so discovery stays outside the kernel and authoritative checking
  consumes compact certificates without weakening executable refinement or
  independent adjudication. *Acceptance:* prototype/formal soundness proof +
  measurements/tests or exact blockers; pushed/mirrored.

- [ ] **T11.125.6 (P0) Production integration and coverage acceleration.**
  Integrate bounded certificates with snapshots, canonicalisation,
  generalisation, liveness, DSFB, dependency invalidation and memory-aware
  planning; avoid standalone prototypes; translate memory efficiency into new
  strict admissions toward 898/898; prioritise production measurements over
  roadmap expansion. Focus on asymptotic memory efficiency (a 10× constant
  win that retains exponential growth eventually fails). *Acceptance:*
  *Acceptance:*
  end-to-end production improvement + coverage tracking receipt or exact
  blockers; pushed/mirrored.

## T11.126 — Linearise word operations and carry rows; mathematical transactions and evidence discipline (review intake 2026-12-19)

The 75 residual quotient atoms are uncertifiable because their values depend on
inputs; do not branch on 32 binary carry atoms (2^32 cases). Define every atom
with generic exact equations the linear system can use so the final identity
holds symbolically for every input. Carry case splitting is at most a bounded
last resort (2–4 splits) and refused beyond.

---

## T11.127 — Carry-chain elimination, discovered construction level, theory exploration and evidence-driven search (review intake 2026-12-20)

The latest review says: hold off lifting the split limit and do not add a
bounded over-limit split fallback yet. The missing experiment is eliminating
binary carry atoms by general row-combination linear algebra before splitting,
and proving capabilities are discovered rather than human-supplied.

- [ ] **T11.127.1 (P0) Branch-53/root carry-chain elimination experiment.**
  Step 0: dump and classify branch 53's 12 residual `bitval` atoms from
  `branch19_dump.txt`/`run11_dump.txt` (`rows_acc`/`tbl_ref`): record defining
  instruction (`adds`/`adcs`, `subs`/`sbcs`, `cmp`, `csel`/`cset`, mask) and
  uses; link each carry-out to next carry-in; test the expectation of one/two
  6-limb chains plus a select flag. Step 1: restrict rows to the 12 carry
  columns, compute an integer basis of the left null space (exact Hermite/Smith
  normal form), apply combinations that cancel carry columns, count remaining
  atoms, round combined rows. Do this offline first using the
  `check53leaves.py`/`dfs53.py` pattern and test at the root before the first
  outer split. If 12 atoms drop to 2 or fewer, wire a general
  "eliminate binary atoms by linear algebra before splitting" step into the
  bridge, with certificate replay of the found multipliers. Remove
  `FWD_WC_TEL_2`, `FWD_WC_TEL_3` and any chain-specific code; no target,
  modulus, literal, or atom-name special case; keep `fwd_split_limit=4` and
  fail-closed refusal. Validate selftest fixtures for add/sub chains of length
  2–9 with/without final select, private witness family, then development
  `tomont_p384`; aim for binary atoms per branch <=2, far fewer outer branches,
  kernel-checked verdict in minutes at ~1 GiB or less. *Acceptance:*
  offline+production implementation/tests + dev verdict or exact blocker +
  measurement/gate/receipt; pushed/mirrored.

- [ ] **T11.127.2 (P0) Track the proof tree, not only closed branches.**
  Extend `tools/doctrine_progress.py` and reports with outer branches,
  maximum atoms per branch, total split nodes and elimination effectiveness;
  verify metrics fall as elimination works and add check/tests; do not let a
  rising tree look like progress. *Acceptance:* tracked metrics/tests/receipt;
  pushed/mirrored.
  Progress: `src/tools/proof_tree_metrics.rs` + schema/tests derive committed `t11_135_1` counters (33/32/40-41/34), fail closed on inconsistent counters and report `tree_rising`; `research/receipts/t11_127_measurements/`. `doctrine_progress` left unchanged to keep fixtures green; box open.

- [ ] **T11.127.3 (P0) Declared construction-boundary decision record.**
  Write a decision record distinguishing allowed written-once knowledge
  (kernel, instruction semantics, primitive inference rules, general
  algorithms with no domain content: exact linear algebra, LP, integer
  rounding, unification/anti-unification, induction schema, search) from
  disallowed human-supplied knowledge (family-specific strategies/templates,
  particular-operation lemmas shaped by a known proof). Freeze the primitive
  set; require every capability beyond it to carry a discovery log; define a
  "discovered" construction level. Record the forward-Montgomery bridge's
  hand-written lines and telescoping advice as the wrong side of this line and
  plan removal of chain-specific code. *Acceptance:* decision + boundary
  schema/check/tests + receipt; pushed/mirrored.
  Progress: decision `0038`, declaration `research/construction-boundary.json`, schema `tekmerion.construction-boundary/1`, checker/tests freeze 11 primitives, require discovery logs and refuse undeclared/domain-specific primitives; forward-Montgomery bridge lines recorded wrong-side with removal plan; OCaml WIP not edited. Box open.

- [ ] **T11.127.4 (P0) Theory exploration and library learning.** Collect the
  system's own successful certificates across instances (chains of length
  2..9 from self-generated programs), anti-unify their shared shape (e.g.
  power-of-2^64 weighting and cancelled intermediate atoms) into a conjecture,
  prove the conjecture using the generic induction schema, file lemmas with a
  discovery log, and use library lemmas as first-class steps in later searches.
  Compare against QuickSpec/Hipster, DreamCoder and LEGO-Prover with actual
  cited sources; keep sealed provenance and no human-proof leakage. *Acceptance:*
  prototype/library/schema/tests + measured lemma reuse or exact blocker;
  pushed/mirrored.
  Progress: `src/tools/theory_exploration.rs` anti-unifies 16 self-generated width-2..9 certificates, checks the width-generic telescope conjecture by symbolic base/step induction, files a discovery-logged lemma and measures reuse (steps and certificate bytes reduced); arXiv sources recorded. Box open.

- [ ] **T11.127.5 (P0) System-generated corpus independent of human routines.**
  Generate programs from the instruction grammar (random adds/subs with
  carries, selects, masks, shifts, compositions), derive each spec from the
  exact arithmetic oracle rather than human judgement, keep generated and
  private corpora separate, and raise difficulty as capability improves.
  *Acceptance:* generator/corpus/provenance ledger/tests + measurements;
  pushed/mirrored.
  Progress: `src/tools/instruction_corpus.rs` deterministic SplitMix64 grammar generator with exact arithmetic oracle, generated/private separation, capability-scaled difficulty and provenance ledger; sample under `research/receipts/t11_127_measurements/`; protected paths unopened. Box open.

- [ ] **T11.127.6 (P0) Measurable-progress proof search.** Treat construction
  as search over primitives (simulate, linearise, eliminate, round, split,
  apply library lemma, induct), guided by free binary atoms, rank deficiency,
  obstruction witnesses, residual degree and memory. Turn obstructions into
  subgoals rather than dead ends; measure discovered fraction (steps from
  discovered strategies/lemmas vs declared primitives), library growth/reuse,
  and transfer to sealed closures on unseen families. *Acceptance:* search
  prototype/metrics/tests + measured results or exact blocker; pushed/mirrored.
  Progress: `src/tools/progress_search.rs` implements all seven primitives with guidance metrics, obstruction-to-subgoal handling, discovered fraction, library growth/reuse and synthetic `sub_borrow_conservation` transfer; sealed-closure transfer is an exact blocker (protected targets unprobed). Box open.

- [ ] **T11.127.7 (P0) Generic conditional-select and binary-product handling.**
  Prove once by induction on n a limb-wise select lemma (select by flag b over
  n limbs gives val R = if b then X else D); split only on chain-out/select
  flags (at most 4, within `fwd_split_limit`); linearise a product b*v exactly
  with z >= 0, z <= v, z <= (2^64-1)*b, z >= v - (2^64-1)*(1-b). Add a
  chain-compression pass to `fwd_linearise_decoded` that builds the carry
  dataflow graph, finds maximal carry/borrow chains, replaces each with a
  telescope instance of its length, replaces recognised limb selects with the
  select lemma, allows splits only on remaining chain-out/select flags, and
  refuses beyond 4. *Acceptance:* generic implementation/tests/measurements or
  exact blocker; pushed/mirrored.
  Progress: `src/tools/conditional_select.rs`, schema/CLI/tests `tests/t11_127_part2_select.rs` and fixtures `tests/fixtures/t11_127_part2/`. Select lemma verified (18 instances, widths 2..9,12); binary-product linearisation 8 cases; fixture cancels 2 chains/1 select, refuses >4 splits; certificate 1,781 B. OCaml wiring blocked by WIP. Receipt `t11_127_select_obstructions_propagation_metrics.md`; box open.

- [ ] **T11.127.8 (P0) Domain-aware DSFB obstruction classification.** Classify
  residual obstructions by the mathematical information needed to eliminate
  them: linear underdetermination, range ambiguity, binary ambiguity, integer
  ambiguity, modular ambiguity, quotient ambiguity, nonlinear ambiguity,
  iterative ambiguity, conditional ambiguity; map each class to candidate
  resolution and let residuals guide both search and calculus choice. Integrate
  with DSFB/defeater ledgers and separate rational obstructions from true
  domain obstructions. *Acceptance:* classifier/ledger integration/tests +
  measured discovery or exact blocker; pushed/mirrored.
  Progress: `src/tools/obstruction_domains.rs` + schema/CLI + `tests/t11_127_part2_obstruction_domains.rs`. Nine fail-closed classes; rational separated; `defeater_ledger_addendum` (committed ledger unedited). Fixtures: 54 classified (8 rational, 46 domain), 23 skipped. Box open.

- [ ] **T11.127.9 (P0) Unified certified constraint-propagation engine.**
  Propagate newly established facts incrementally to a fixed point or exact
  obstruction across binary, integer/divisibility, interval, affine, modular,
  polynomial, quotient and conditional domains; every propagated fact carries
  a compact independently checkable derivation; eliminate determined
  variables before expensive analysis and integrate with DSFB. *Acceptance:*
  generic propagation/calculus/tests + measured reduction or exact blocker;
  pushed/mirrored.
  Progress: `src/tools/constraint_propagation.rs` + schema/CLI + `tests/t11_127_part2_propagation.rs`. Certified fixed point over 8 domains with checkable derivations, DSFB hook, fail-closed refusal; synthetic 22 constraints -> 60 facts, 12 variables eliminated. Prototype only; box open.

- [ ] **T11.127.10 (P0) Mathematical liveness as an invariant and memory-aware
  schedule.** Distinguish foundational immutable state, established task
  state, speculative state and replay frontier; define live dependency
  frontier L_pi(t) and peak live state M_pi = max_t sum_{v in L_pi(t)} s(v);
  investigate schedules minimising peak live state while controlling
  recomputation and preserving dependency order; connect to graph pebbling and
  register allocation; demonstrate lifetime properties with repeated tests.
  *Acceptance:* liveness/scheduler prototype/report/tests or exact blockers;
  pushed/mirrored.
  Progress: `src/tools/memory_efficiency/liveness.rs` extended with four state classes, frontier checks, repeated-run invariance, schema/CLI and `tests/t11_127_part2_liveness_amplification.rs`. Fixture 6 nodes/104 bytes: foundational 8, established 56, speculative 32, replay 8; peak live 72 bytes; 8 runs single digest. Schedule comparison `unbalanced_branch_pair(1,8,4,16)`: peak 40 -> 32 (200,000 ppm; Sethi-Ullman/greedy 40). Structural accounting only; box open.

- [ ] **T11.127.11 (P1) Permanent computational amplification metrics.**
  Track structural (total/unique nodes), allocation (allocated/peak live),
  replay (checker work/certificate operations), representation (kernel size/
  compact IR size), failure retention (post-failure live minus pre-attempt),
  discovery (candidate work/useful relationships), and certificate
  amplification (intermediate proof/final evidence); make replay amplification
  visible and gate regressions. *Acceptance:* metrics/report/tests;
  pushed/mirrored.

- [ ] **T11.127.12 (P1) Memory-complexity research programme.** Build
  controlled admissible populations independently varying arithmetic width,
  instruction count, relationship density, coefficient size, dependency depth
  and speculative construction count; estimate empirical M(n) ≈ a n^k + b
  growth and reduce growth rate/asymptotics; evaluate 2x/5x/10x/25x/50x/100x
  ambitions only on completed equivalent workloads (not the incomplete 22.82
  GiB run as denominator). *Acceptance:* population/growth measurement/report/
  tests + measured result or exact blocker; pushed/mirrored.
  Progress: honest plan/blocker recorded (no fabricated measurement): controlled populations varying width, instruction count, relationship density, coefficient size, dependency depth and speculative count need repeated runs and a completed equivalent-workload denominator; the incomplete 22.82 GiB run is not a denominator. Existing hooks (`memory_efficiency` scaling, `liveness`) are substrate only. Box open.

- [ ] **T11.127.13 (P0) Coverage leverage and production integration.** Tie
  every new primitive to the coverage frontier; compute prospective marginal
  leverage L(c)=Delta accepted/C_engineering on admissible workloads with
  capability interactions accounted for; document additional required
  capabilities and translate improvements into strict authoritative admissions
  toward 898/898. *Acceptance:* leverage report + prospective evaluation/tests
  + admission progress or exact blocker; pushed/mirrored.
  Progress: honest plan/blocker recorded: prospective leverage `L(c)=Delta accepted/C_engineering` requires end-to-end strict admissions on admissible workloads and the active T11.135.1/protected-target boundaries; no admission or leverage number claimed. Native primitives exist for later attribution; box open.

- [ ] **T11.127.15 (P0) Closed-loop autonomous construction engine.** Join the existing parts (refusal -> propose facts -> test -> prove -> retry) into one unattended loop with nobody intervening. Parts: relations found by running the decoded code (not hand-enumerated), an intervention count per target measuring independence, and loop invariants. Acceptance replay: remove hand-supplied rules, run the saved dumps, and count how many the engine recovers with no human input. *Acceptance:* implementation/tests + measured replay/compression/recovery/receipt; pushed/mirrored.

- [ ] **T11.127.16 (P1) Successor capabilities and constant-time proofs.** Add tracked items for code generation, search over instruction choices, cycle measurement, and constant-time properties; bring constant-time forward because working proofs exist and crypto libraries require it. *Acceptance:* tracked items/evidence or exact blockers; pushed/mirrored.

- [ ] **T11.127.14 (P1) Separate implementation-isolated from end-to-end
  architectural comparisons.** Extend the measurement gate to distinguish
  controlled identical-workload/identical-policy implementation comparisons
  from end-to-end architectural comparisons (same theorem/assurance, different
  algorithms/certificates/strategies); require physical, managed, mathematical
  representation, execution, certificate, assurance, provenance and
  reproducibility dimensions; reject invalid comparisons automatically. Do
  not require identical intermediate representations where that would block
  evaluating better algorithms; never compare different theorem semantics.
  *Acceptance:* gate/schema/report/tests; pushed/mirrored.
  Progress: honest plan/blocker recorded: separating implementation-isolated from end-to-end architectural comparisons requires extending the measurement gate with identical-workload/policy vs architectural classes and eight dimensions; current native work adds structural metrics and a regression gate only and does not claim the extended gate. Box open.
  Progress: `src/tools/amplification_metrics.rs` + schema/CLI + tests in `tests/t11_127_part2_liveness_amplification.rs`. Deterministic structural metrics from committed memory-efficiency report, memory ledger (40 boundaries: 5 workloads x 8) and DSFB benchmark; regression gate rejects replay regression/limit breach. Measured: sharing 180,374,644 ppm (2047 expanded vs 11 unique nodes; 1759 vs 317,279 bytes); allocation 5,462,732 ppm (1759/322); replay 1,260,914 ppm (28,160/22,333 model bytes); replay retention 62,036,111 ppm; boundary max 48,123,870 ppm; failure retention 0 bytes; discovery 8,600,000 ppm (172/20). Structural accounting, not RSS. Box open.

## T11.128 — Evidence algebra, assurance standards and timeless laws (review intake 2026-12-20)

- [ ] **T11.128.1 (P0) Formal algebra of mathematical assurance.** Formally
  specify operations on evidence beyond Γ⊢P: reuse, compose, compress without
  losing mathematical meaning, applicability after change, migrate to another
  verification foundation, recover after corruption, weaken assumptions,
  independently reconstruct; give each formal semantics and mechanically
  established soundness properties; concentrate original research here.
  *Acceptance:* formal specification/soundness proofs or exact blockers +
  prototype/tests/receipt; pushed/mirrored.
  Progress: `src/tools/assurance_algebra.rs` + schema/CLI/tests + decision 0040; 9/9 invariant checks, 16 formulas/5120 rule checks/256 statements, invalid-promoted=0. Blocker: executable fragment checks, not formal HOL proof. Box open.

- [ ] **T11.128.2 (P0) Adopt the six timeless architectural laws and seven
  foundational capabilities.** Update doctrine/decision 0031 with: mathematics
  must outlive implementation; trust must be reconstructable; knowledge must
  be cumulative; nothing unverified may silently acquire verified status;
  complexity must justify its existence; assurance machinery must itself be
  subject to assurance. Cover soundness, semantic correspondence, canonical
  mathematical knowledge, formal evidence lifecycle, recoverable foundations,
  resource-efficient reasoning, explicit epistemic boundaries; require every
  future TODO addition to advance one objective without expanding the TCB.
  *Acceptance:* doctrine/decision/checklist/check/receipt; pushed/mirrored.
  Progress: decision 0039, DOCTRINE §8, checklist/baseline and `src/tools/doctrine_laws.rs`; `--check`: laws=6 capabilities=7 entries=4 todo_items=93 grandfathered=93 new_declared=0 problems=0. Box open.

- [ ] **T11.128.3 (P0) DSSE, in-toto and SARIF as first-class projections of one
  canonical evidence model.** Implement typed adapters/schemas from canonical
  proof/assumption/defeater/dependency evidence to authenticated DSSE
  envelopes, in-toto statements and SARIF findings; preserve one authoritative
  mathematical state with multiple interoperable representations; ensure
  deterministic round-trip/lossless projection and no independent reporting
  subsystems. *Acceptance:* canonical model + adapters/schemas/tests/receipt;
  pushed/mirrored.
  Progress: `src/tools/evidence_projection.rs` + canonical/DSSE/in-toto/SARIF schemas + `tests/t11_128_projections.rs` (4 passed). Measured: 3 projections lossless/deterministic, 21/21 malformed/tamper/unknown-field cases refused; DSSE HMAC-SHA-256 over PAE with fixture key, unsigned/invalid refused. Blocker: fixture HMAC only, no external PKI; not on verdict path. Box open.

- [ ] **T11.128.4 (P0) Tekmerion in-toto predicate namespace.** Define and
  validate predicate types `formal-proof/v1`, `checker-soundness/v1`,
  `assumption-closure/v1`, `defeater-status/v1`, `semantic-equivalence/v1`,
  `resource-bound/v1`, `evidence-applicability/v1`, `assurance-closure/v1`,
  `evidence-invalidation/v1` with canonical JSON schema, digest fields
  (theorem/certificate/semantics/checker/assumption/defeater/dependency/SARIF)
  and namespace control. *Acceptance:* schemas/validators/tests/receipt;
  pushed/mirrored.
  Progress: `src/tools/in_toto_predicates.rs` + 9 predicate schemas + `tests/t11_128_predicates.rs` (3 passed). Measured: 9/9 documents valid, 14/14 namespace/field/digest refusals; fixed namespace `https://tekmerion.dev/predicates/`, namespace control fail-closed. Box open.

- [ ] **T11.128.5 (P0) Formalised assurance acceptance gate.** Require all
  applicable conditions: cryptographic authenticity/authorised signer; exact
  artifact digest integrity; independent proof replay; semantic correspondence
  to the actual artifact; assumption closure; defeater closure; dependency
  applicability; policy compliance; freshness/non-revocation. Formally verify
  that no transition lets untrusted, incomplete, conditional or expired
  evidence become an unconditional assurance verdict; adversarial tests.
  *Acceptance:* formal policy/soundness proof or exact blocker + gate/tests/
  receipt; pushed/mirrored.
  Progress: `src/tools/assurance_gate.rs` + schema/CLI/tests; 9 conditions, 19 adversarial cases refused, 512 states/9216 transitions/0 violations, HMAC-SHA-256 fixture verification. Blocker: external PKI absent; prototype, not mechanised parser proof. Box open.

- [ ] **T11.128.6 (P0) Extended assurance stack with distinct failure modes.**
  P0: SLSA build provenance, Sigstore/private PKI identity/trust, reproducible
  builds, Merkle evidence DAG, independent proof replay. P1: SACM, SPDX/
  CycloneDX inventories, transparency logs, TUF, RFC3161 timestamps. Enforce
  each as a policy-participating mechanism, not a standards collection.
  *Acceptance:* architecture/adapters/policy/tests or exact blocker;
  pushed/mirrored.
  Progress: `src/tools/assurance_stack.rs` + schema/CLI/tests (`tests/t11_128_assurance_stack.rs`: 3 passed). Measured: 10 policy mechanisms (5 P0/5 P1), 54 failure codes, valid stack accepted, 49/49 adversarial cases refused, live-external mode refused with 5 exact blockers (SLSA builder, Sigstore, transparency log, TUF, RFC3161 TSA unavailable). Local Merkle/replay/digest/HMAC checks real; external services absent. Box open.

- [ ] **T11.128.7 (P0) Continuous cryptographic mathematical assurance.** On
  dependency change, issue authenticated invalidation records, identify
  affected downstream claims, preserve independently unaffected proofs, and
  issue replacement attestations after successful reverification; demonstrate
  with a dependency-change simulation and policy gate. Target: Proven,
  Authenticated, Traceable, Reproducible, Independently verifiable,
  Continuously applicable. *Acceptance:* prototype/simulation/policy/tests/
  receipt; pushed/mirrored.
  Progress: `src/tools/assurance_continuity.rs` + schema/CLI/tests; certificate_ir closure: 6 claims, 3+2 affected, 3+4 unaffected preserved, 2 chained invalidations, 5 replacement attestations, 9 tamper refusals. Blocker: fixture HMAC, no external PKI. Box open.

- [ ] **T11.128.8 (P0) Executable checker refinement boundary extended.**
  Extend executable correspondence to `RustAccept(b) => exists c, Decode(b)=c
  and Valid(c)` covering malformed input, integer promotion, dependency
  validation, resource exhaustion and verdict serialization; prioritise
  verified procedures outside the existing trusted kernel; no unverified
  native computation replacing kernel acceptance and no TCB expansion.
  *Acceptance:* refinement statement/proof or exact blocker + tests/receipt;
  pushed/mirrored.
  Progress: `src/tools/checker_refinement.rs` + schemas + `tests/t11_128_refinement.rs` (4 passed). Measured: 29 obligations (4 accept paths validated by `native::check`, 25 reject paths never accepted), serialization 11/11, deterministic verdicts; decoded `Certificate` validated by `native::check`, no TCB expansion. Blocker: formal Lean/HOL refinement proof not produced (`verification/tnps/README.md` G2/G3 open). Box open.


## T11.131 — Rust port of all Python tooling (review intake 2026-12-20)

The user directive is explicit: Python was prototyping only and everything in
Python must be ported to Rust. No new Python is permitted; T11.130 must be
implemented in Rust. Port in dependency order, preserve behaviour/exit codes/
schemas, add Rust tests, and remove Python only after its callers are ported.


## T11.132 — Rust consolidation acceptance, frozen Python oracles and CLI maturity (review intake 2026-12-21)

Scope rule: no new research axis. Finish native Rust consolidation with
behavioural parity, keep assurance-boundary reference oracles, establish
Python-independent gates, benchmark the consolidated system, then direct the
resulting leverage to formal soundness closure and 898/898 coverage.


## T11.134 — Execution reuse safety, flight-recorder hardening and branch-53 first use (review intake 2026-12-21)

Review finding: reusing a verdict decides the verdict without running the old
kernel, and Kanon disallows a cache that decides a verdict. No new command
surface expansion; these are P0/P1 acceptance checks against existing
implementation first.



- [~] **T11.134.14 (P0) Run the tomont_p384 branch-53 experiment with the
  obstruction explainer first.** Point `tekmerion explain`/obstruction
  diagnostics at branch 53's committed dump (`branch19_dump.txt`/
  `run11_dump.txt` or the current branch-53 artefact), classify the 12 residual
  `bitval` atoms and carry chain, compute exact linear combinations
  cancelling carry columns, and check whether the explainer proposes the row
  combination that cancels the carries and select flag. Then execute the
  T11.127.1 experiment offline before first outer split, wire general
  binary-atom elimination before splitting if successful, remove
  `FWD_WC_TEL_2`/`FWD_WC_TEL_3` chain code, validate add/sub fixture chains of
  length 2-9 plus private witness family, and run development `tomont_p384`
  under `tools/cap.sh` with one proof build at a time; report actual kernel
  verdict or exact blocker. *Acceptance:* explainer evidence + offline basis/
  rows + general implementation/tests + dev verdict or exact blocker +
  measurement/receipt; pushed/mirrored.
  *Progress (stages A/B; receipt `t11_134_14-branch53-bridge-experiment.md`):* explainer classifies branch-53 atoms/columns; iterative elimination reduces bad bitvals `12 -> 6 -> 0`; generic bounded elimination with certificate replay is wired into the over-limit refusal path (`checks=270 failures=0`). Dev `tomont_p384` reached 59 entries/58 completions before timeout, no verdict; `dev_real_p384` kernel-checked.

## T11.130 — CLI observability follow-ups (2026-12-20)


---

## T11.135 — Root elimination, parity fixes and review intake 2026-12-22

- [~] **T11.135.1 (P0) Root and per-split elimination for development
  tomont_p384.** Run the explainer offline over every binary atom together
  (the 12 carries, downstream reduction carries and select-pair columns),
  eliminating carries first and select flags last; require in each case of a
  select-flag split 0 bad binary atoms and a constant divisible by p. Add exact
  quota/remainder rows and bounds for the 32-bit split
  (`q = sum div 2^32`, `r = sum mod 2^32`) and identify atom 63
  (`word_and 4294967295 sum_s157`, bounds 0..1) with an exact low-half mask
  row. Re-run on branch 53 and branch 19 dumps (joint elimination including
  select pairs). Then move the generic elimination ahead of every split at the
  root and at each split point in `tools/bridge_fwd_mont.ml` (it currently
  runs only in the over-limit refusal path), split only on select flags where
  appropriate, and record outer branches, maximum binary atoms per branch and
  total split nodes in progress reports. Run development `tomont_p384` under
  `tools/cap.sh` (one proof build at a time) and report actual kernel verdict
  or exact blocker. Once general elimination replaces them, remove
  `FWD_WC_TEL_2`/`FWD_WC_TEL_3` and change `tests/t11_131_8d_batch/bridge_fwd_cert.rs`
  assertions from identifier presence to behaviour (short chains still close,
  no target/modulus/atom special cases). *Acceptance:* offline basis/rows +
  general implementation/tests + dev verdict or exact blocker +
  measurement/receipt; pushed/mirrored.
  *Progress (receipts `t11_135_1-root-elimination.md`, `t11_135_1-branch33-fix.md`, `t11_136_1_2_offset_rewrite_quotient_elimination_runs.md`):* root/per-split elimination, `FWD_WC_TEL_2/3` removal, adjacent-range, offset rewrite, rem/quo columns and refusal dumps in (`checks=339 failures=0`). `dev_real_p384` checked (174.2 s); dev `tomont_p384` run3 `verdict_checked=False`, rc=5 at `FWD_SPLIT_LIMIT` depth 4 (3285.9 s); no full dev verdict.


- [ ] **T11.135.4 (P1) Branch-tree execution model for ETA.** Feed the
  estimator the outer branch count seen so far, branching rate per split and
  binary atoms remaining per branch so the dominant remaining dependency is
  the proof tree itself and ETA is meaningful for `tomont_p384`; calibrate on
  actual runs including interrupted/resource-exhausted outcomes and keep
  cold-start honest. *Acceptance:* estimator/schema/tests/calibration receipt;
  pushed/mirrored.

- [ ] **T11.135.5 (P1) Widen preemption differential tests and make
  cross-platform claims honest.** Run controlled and pure paths over every
  committed, malformed and red-team certificate; cancel at every checkpoint in
  turn and require no run ever returns accepted or refused; audit the 41 files
  still using Unix-only code, document/guard non-Unix fallbacks without
  claiming unverified cross-platform support, and correct cross-platform
  wording in subsequent receipts/docs. *Acceptance:* tests/audit/receipt;
  pushed/mirrored.

---
