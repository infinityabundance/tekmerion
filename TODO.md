# TODO — Tekmerion (active open work)

Status: `[ ]` todo · `[~]` in progress · `[!]` blocked (done items are archived)

Rule: an item is done when its acceptance criterion is met with a receipt, not when it
looks finished. This file contains only active open work (T11.118–T11.138).

- Full open backlog by milestone: `research/todo-open/`
- Finished work archive by milestone: `research/todo-archive/`
- Generated index (every id -> status, source, receipt/evidence):
  `research/todo-index.md` / `research/todo-index.json`
- Size lint: `target/debug/todo_lint --root .` (fails above 100 KB)

## T11.148 — Mentorship 2026-12-30

- [ ] **T11.148.1 (P0) Correction ordering and branch closure.** Prefer none→add/sub→either across candidates with persistent bound caches, fallback, no routine literals; re-time ARM P256/P521; attribute successful-strategy costs; test goal-directed closure targeting final identity/output bounds with fallback. *Acceptance:* impl+tests+measured results or exact blocker+receipt.
  > Doctrine: objective=resource_efficient_reasoning; tbc_impact=unchanged
- [ ] **T11.148.2 (P0) Equality elimination, premises and remaining work.** Extend `cmr_eliminate` with exact provenance (reduce modulo certified equality basis, reconstruct multipliers, replay via rational/HOL machinery, preserve integer cuts, sparse pivots, measure, reuse bases, fallback, transfer bridges); compare premise configs on slow P521; consistent baselines/structured queries; seek x86 P521 acceptance. Complete T11.147.2-.5 (mixed-width, sampling/filtering, ARM TOMONT, countermodels, progress retention, fixed point, experiments, wrapper fix); assurance/291 census/clean suite; preserve 14 targets, rehearse/supersede prereg/stop; retain Karatsuba/Lean/reflective; Python ban; cite literature; docs/push. *Acceptance:* impl+tests+measurements + readiness + published refs + receipt.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged

## T11.147 — Mentorship 2026-12-30 sixth (witness-directed proof search, certified information exchange, ARM TOMONT, progress retention)

Every ask in the two 2026-12-30 further mentorships (pinned `4109ede3`/`e79b2495`) is captured here; each closes only with a receipt and actual command output. Preserve the three admitted ARM CMUL results and the exact fourteen-target population; do not access protected targets.

- [ ] **T11.147.2 (P0) Witness-directed proof search and shared deterministic semantic sampling.** Extend the existing forward-Montgomery sampler into a shared construction capability: resolve the precise `FWD_WC_SIM_ATOM` obstruction, mixed-width evaluation and `word_join` handling; generate deterministic boundary/structured/seeded inputs from actual specification premises; reconstruct products, carries, flags and word operations from decoded semantics; independently validate complete assignments against equations, bounds, guards and semantic relationships; distinguish concrete execution witnesses, integer-abstraction assignments and rational assignments. Filter quotient candidates per strategy envelope (`none`: 0<=r<p; `add`: -p<=r<p; `sub`: 0<=r<2p; `either`: -p<=r<2p), prioritise surviving candidate-strategy combinations, reuse identical certified bounds between strategies, honour current branch assumptions for endpoint conjectures, and preserve deterministic fallback (no sample substitutes for a checked theorem or skips a required proof branch). Connect sampling with exact countermodel extraction, conjecture refinement and DSFB. Run controlled experiments (baseline, sampling-only, countermodel-only, combined) on ARM P256/P384/P521, x86 CMUL controls including `p521_alt`, and ARM TOMONT P256, measuring valid/rejected samples, eliminated candidate-strategy pairs, avoided solver calls/pivots, validation overhead, closure and runtime. Seek sanctioned x86 P521 acceptance under the unchanged evaluator budget and complete ARM TOMONT without increasing the split limit. *Acceptance:* sound shared sampler + filtering implementation + tests + measured controlled experiments + admission/closure or exact blocker + receipt.
  > Doctrine: objective=resource_efficient_reasoning; tbc_impact=unchanged
- [ ] **T11.147.3 (P0) Dependency-driven bounded certified information exchange.** Extend `cmr_q_feedback_pass` into a dependency-driven bounded fixed-point computation across word-level equalities, exact integer relationships, interval bounds, modular congruences, conditional carry/borrow relationships and validated countermodels; activate applicable rules in other domains only when new facts arrive (including from quiet-pass reasoning, branch propagation and exact arithmetic); reuse existing product-lattice/semantic-lifting/certificate machinery; preserve branch-local conditions, theorem dependencies, deterministic limits and kernel validation; research/cite the reduced-product/iterated-reduction framework (Cousot–Cousot–Mauborgne). *Acceptance:* implementation + soundness tests + measured effect on actual constructions + receipt.
  > Doctrine: objective=canonical_mathematical_knowledge; tbc_impact=unchanged
- [ ] **T11.147.4 (P0) Certified progress retention (T11.146.2).** Change the strategy interface so unsuccessful strategies return applicable certified progress (equalities, bounds, congruences, dependencies, validated countermodels) rather than only Theorem-or-None; transfer branch-local facts only as their condition (`Gamma,B |- P` becomes `Gamma |- B ==> P`); connect with snapshots, certificate reuse, mathematical liveness and countermodel revalidation on context strengthening. *Acceptance:* implementation + soundness tests + measured retained-progress effect + receipt.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.147.5 (P0) ARM TOMONT and shared semantics (T11.146.3).** Identify the exact missing simulator expression and resolve mixed-width semantic evaluation/`word_join`; transfer complement, mask-run, shift, join, borrow and bidirectional feedback mechanisms into the shared arithmetic construction path; resolve ARM TOMONT P256 residual condition dependencies via existing implication-row, paired-mask, modular elimination and residual-directed mechanisms without increasing the split limit; seek actual `CheckedVerdict` and sanctioned ARM TOMONT P256 admission; consolidate shared word-operation contracts and semantic-coverage/registry-consistency tests. *Acceptance:* implementation + tests + actual ARM TOMONT construction/admission or exact obstruction + shared-contract tests + receipt.
  > Doctrine: objective=canonical_mathematical_knowledge; tbc_impact=unchanged
- [ ] **T11.147.6 (P0) Assurance, evaluation readiness, retained research and publication.** Complete exact countermodel extraction/validation/cut-aware reuse/query deduplication; complete registered-semantics identity propagation, sixteen sanctioned repair transactions, seventeen unbound-row investigation, authoritative 291-task census and clean full-suite validation. Preserve the exact fourteen-target population; after relevant engine changes validate, refreeze and rehearse the authoritative pipeline on permitted controls; publish the superseding preregistration with corrected retry/stopping rules; stop for owner authorisation. Continue compositional scalar Karatsuba, autonomous discovery, mechanised Lean refinement, reflective arithmetic and scalability; mechanically enforce the Python prohibition; research/cite reduced-product, concrete-witness/invariant inference (Daikon, Houdini), int-blasting and dual-infeasibility literature; keep README/CHANGELOG/TODO/decisions current; push ultra often to main on HF/Gitea/Bitbucket/GitHub. *Acceptance:* assurance/evaluation artifacts + retained research progress + mechanical restriction evidence + cited literature + updated docs/receipts + published main refs.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged

## T11.146 — Mentorship 2026-12-30 fifth (ARM P256 correction/mask/feedback, certified progress retention, retained research and evaluation readiness)

Every ask in the two 2026-12-30 further mentorships (pinned `196686f2`/`98ff8b3d`) is captured here; each closes only with a receipt and actual command output. Preserve the two admitted ARM CMUL results and the exact fourteen-target population; do not access protected targets.

- [ ] **T11.146.2 (P0) Preserve certified mathematical progress across unsuccessful construction strategies.** Change the existing strategy interface so an unsuccessful strategy (`cmr_q_try_quotient_error` returning `None` before `solve_residual`) returns applicable certified progress (equalities, tighter bounds, congruences, dependency information, validated countermodels) rather than only `Theorem or None`; keep branch-local facts conditional and reuse only facts applicable in the receiving context; integrate with the existing snapshot, dependency-tracking, certificate-reuse and mathematical-liveness mechanisms without creating another subsystem; prove soundness/validity of transferred facts independently. *Acceptance:* implementation + soundness tests + measured retained-progress effect on actual constructions + receipt.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.146.3 (P0) Complete forward-Montgomery discovery and shared semantic contracts (T11.145.3/.4).** Extend `FWD_WC_SIM_ATOM` diagnostics to the exact missing expression/operand widths/lookup failure; fix `word_join` and outer-width handling for mixed-width subwords/joins/extensions; distinguish discovery simulation failure from non-entailment (do not terminate other strategies on zero samples; preserve split limit); resolve ARM TOMONT P256 condition dependencies via existing implication-row, paired-mask, modular elimination and residual-directed mechanisms; consolidate exact/conditional/relational word-operation contracts across CMUL and forward-Montgomery; add the five-level semantic-coverage tests and the architecture registry-consistency test preserving deliberate unsupported refusals. *Acceptance:* implementation + tests + actual ARM TOMONT result or exact obstruction + shared-contract/coverage/registry tests + receipt.
  > Doctrine: objective=canonical_mathematical_knowledge; tbc_impact=unchanged
- [ ] **T11.146.4 (P0) Complete countermodels, typed semantics identity propagation and assurance repairs (T11.145.5).** Finish exact countermodel extraction/validation/cut-aware reuse/query deduplication and production conjecture-refinement integration; carry registered semantics identity through downstream evidence validation; complete the sixteen sanctioned self-containment repair transactions with official evaluator receipts; investigate the seventeen unbound rows via general emitter mechanisms; refresh the authoritative 291-task emission census; complete clean full-suite validation. *Acceptance:* sound implementation/tests/measurements + transactions or exact blockers + census + clean full-suite counts or exact blocker + receipt.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.146.5 (P0) Final evaluation readiness (T11.145.6).** Compare development-capture and official-evaluator execution phases on permitted controls; preserve the exact fourteen-target population and previous preparation artifact; after final construction-engine changes validate, refreeze and rehearse the authoritative evaluation pipeline on solved permitted ARM/x86 CMUL/TOMONT controls under the corrected rules (one emission + one cold capture; registered automatic structural retry only; target-specific failure recorded with batch continuing unless infrastructure/freeze/isolation fails; strata scoring); issue the superseding preregistration; consider sanctioned P521 evaluation only when capture time falls below approximately 195 s without changing the official budget; stop for explicit owner authorisation. *Acceptance:* phase comparison + rehearsal on permitted controls + superseding preregistration + preserved boundaries + stop/receipt.
  > Doctrine: objective=explicit_epistemic_boundaries; tbc_impact=unchanged
- [ ] **T11.146.6 (P0) Retained substantive research, mechanical execution restrictions and literature/publication discipline.** Advance compositional scalar Karatsuba, production autonomous discovery/DSFB, mechanised Lean refinement, reflective certificate checking and scalability; enforce the Python prohibition mechanically (not solely by instruction); research and cite word-level rewriting/bit-vector normalisation (Boolector), intervals-meet-congruences (Brauer–King–Kowalewski), int-blasting and lazy modular int-blasting; keep README/CHANGELOG/TODO/decisions current; push ultra often to main on HF/Gitea/Bitbucket/GitHub; no protected access or sealed spend without owner authorisation. *Acceptance:* actual progress/closure on retained obligations + mechanical restriction evidence + cited literature + updated docs/receipts + published main refs.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged

## T11.145 — Mentorship 2026-12-30 fourth (ARM P521 admission, certified compositional word semantics, forward-Montgomery discovery, semantic contracts)

Every ask in the two 2026-12-30 further mentorships (pinned `0936fd21`/`57468dfd`) is captured here; each closes only with a receipt and actual command output. Preserve the exact fourteen-target evaluation population and do not access protected targets.

- [ ] **T11.145.3 (P0) Forward Montgomery discovery and ARM TOMONT P256.** Extend `FWD_WC_SIM_ATOM` diagnostics to identify the precise missing expression, operand widths and lookup failure; investigate the zero-valid-sample obstruction and the 32 residual binary condition atoms (recover certified dependencies, complementary relationships, modular conservation and relevance); add correct `word_join` support and fix the recursive evaluator's outer-width mask handling for mixed-width subwords/joins/extensions using exact-number intermediates where widths require; distinguish discovery-stage simulation failure from mathematical non-entailment so other certified strategies are not terminated solely on zero samples; preserve the split limit (do not raise it); apply existing implication-row, paired-mask, modular elimination and residual-directed mechanisms; seek actual ARM TOMONT construction/admission or exact obstruction. *Acceptance:* diagnostic/extension implementation + tests + actual ARM TOMONT result or exact obstruction + receipt.
  > Doctrine: objective=canonical_mathematical_knowledge; tbc_impact=unchanged
- [ ] **T11.145.4 (P0) Shared certified word-operation contracts and semantic-coverage invariant.** Consolidate evaluator support, certified arithmetic relationships, width conditions and bounds across the existing CMUL and forward-Montgomery bridges as a shared contract (exact, conditional and relational descriptions; no unconditional affine assumption for XOR/SUB without certified AND/borrow); add production semantic-coverage tests distinguishing recognition, evaluability, certifiability, composition and actual construction reachability; establish a permanent registry-consistency test that every operation declared supported by an architecture's production construction registry is reachable through its task parser/routing entrypoint, while deliberately unsupported operations still refuse. Unsupported operations remain explicit and fail closed. *Acceptance:* shared contract + semantic-coverage tests + registry-consistency test + preserved refusals + receipt.
  > Doctrine: objective=canonical_mathematical_knowledge; tbc_impact=unchanged
- [ ] **T11.145.5 (P0) Complete T11.144.2/.3 (countermodels and semantics identity propagation).** Finish exact countermodel extraction/validation/cut-aware reuse/dedup and production conjecture refinement (T11.143.2/.3) using ARM and x86 controls; carry registered semantics identity through downstream evidence validation, complete the sixteen sanctioned self-containment repair transactions with official evaluator receipts, investigate the seventeen unbound rows, refresh the authoritative 291-task census and complete clean full-suite validation. *Acceptance:* sound implementation/tests/measurements and repair transactions or exact blockers + census + clean full-suite counts or exact blocker + receipt.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.145.6 (P0) Evaluation readiness, retained research and literature/publication discipline.** Preserve the exact fourteen-target population and the previous preparation artifact; after the final construction-engine changes complete regression validation, refreeze and rehearse the authoritative evaluation pipeline on solved permitted ARM/x86 CMUL/TOMONT controls under the corrected preregistration rules (one emission + one cold capture; registered automatic structural retry only; target-specific failure recorded with batch continuing unless infrastructure/freeze/isolation fails; strata scoring; stop for owner authorisation). Continue compositional scalar Karatsuba closure, production autonomous discovery, mechanised Lean refinement, reflective certificate checking and scalability; research/cite word-semantics, SMT bit-vector normalisation and dual-infeasibility literature; keep README/CHANGELOG/TODO/decisions current; push ultra often to main on HF/Gitea/Bitbucket/GitHub. *Acceptance:* superseding preregistration/rehearsal on permitted controls + retained research progress + cited literature + updated docs/receipts + published main refs.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged

## T11.144 — Mentorship 2026-12-30 third (ARM development baselines, countermodel completion, semantics identity propagation, evaluation readiness)

Every ask in the two 2026-12-30 further mentorships (pinned `0579745c`/`c68394da`) is captured here; each closes only with a receipt and actual command output. Do not execute the prepared fourteen-target experiment under its current preregistration; do not authorise or access protected targets.

- [ ] **T11.144.2 (P0) Complete exact countermodel extraction, validation and cut-aware reuse (T11.143.2/.3).** Implement Phase-I dual witness extraction including row-sign restoration and normalisation; independently validate recovered assignments against the current exact abstraction and negated goal; implement deterministic bounded context-sensitive witness reuse and identical-query deduplication; implement cut-aware certificate-search avoidance (evaluate cached witness against generated cuts; invoke LP only if the witness is eliminated or cannot be validated); distinguish rational non-entailment, integer non-entailment of the abstraction, executable counterexamples and inconclusive failure; connect valid countermodel information to existing conjecture-refinement/DSFB machinery; measure all four CMUL controls and seek P521 acceptance under the unchanged 150 s official budget only after credible development measurement. *Acceptance:* sound generic implementation + witness validation tests + measured all-four-CMUL results + integration records + official outcome or exact blocker + receipt.
  > Doctrine: objective=resource_efficient_reasoning; tbc_impact=unchanged
- [ ] **T11.144.3 (P0) Complete typed semantics identity propagation and the sixteen repairs.** Carry the sanctioned registered semantics-model identity through every relevant evidence-validation stage including the downstream locked-path digest validation (`re_adjudicate` currently clears `semantics-model-missing` then fails `semantics:bytes-unavailable`); distinguish live-byte verification from registered-identity evidence explicitly and accept the registered variant only for the exact sanctioned loader path, architecture, digest and pinned provenance; do not unlock proof directories, suppress general `bytes-unavailable` refusals or weaken digest bindings. Then have the orchestrator run isolated decision-0043 evaluator checks for the sixteen new self-contained digests, complete sanctioned repair transactions wherever every requirement passes, investigate the seventeen unbound rows through general emitter mechanisms, refresh the authoritative 291-task emission census and complete clean full-suite validation. *Acceptance:* typed identity propagation with fail-closed tests + evaluator/repair transactions or exact blockers + census refresh + clean full-suite counts or exact environmental blocker + receipt.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.144.4 (P0) Finalise the fourteen-target held-out experiment and executable readiness (no execution).** Preserve the existing preparation artifact `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md`; after the final construction-engine change, refreeze, complete authoritative regression validation, and rehearse the exact evaluation pipeline on permitted solved controls covering ARM/x86 and CMUL/TOMONT. Issue a superseding preregistration for exactly the same fourteen clean-by-record targets with: one emission and one logical cold capture per target; the single predetermined automatic structural constructor retry established by T11.139 (`X86_MK_CORE_EXEC_RULE` only on its registered structural failure signature; never for mathematical failure or resource exhaustion); target-specific failures recorded with the batch continuing while host/isolation remain healthy; batch-wide stopping only for infrastructure, freeze, isolation or enforcement failure; exact executable commands, guard mode, manifest bindings and attempt-budget enforcement; primary score of kernel `CheckedVerdict`s out of 14 with architecture/family/modulus strata and separate official-evaluator outcomes; publication of every result; historical-isolation limitation; preserved reserve/spent records. Validate the executable guard, attempt budget and adjudication path on permitted development controls. Stop for explicit owner authorisation before any protected execution. *Acceptance:* superseding preregistration + rehearsal evidence on permitted controls + enforced guards validated + preserved original artifact/reserve + stop/receipt.
  > Doctrine: objective=explicit_epistemic_boundaries; tbc_impact=unchanged
- [ ] **T11.144.5 (P0) Continue substantive mathematical research (T11.142.2/.3/.7) and literature/publication discipline.** Do not abandon compositional scalar Karatsuba construction, production autonomous discovery, mechanised formal refinement, reflective arithmetic or outstanding scalability obligations; use the ARM transfer work and countermodel information to strengthen existing mathematical composition; research and cite relevant literature (dual infeasibility/Farkas witnesses, KLEE counterexample caching, Dutertre–de Moura incremental linear arithmetic, ARM/x86 semantic lifting and architecture-independent composition); keep README/CHANGELOG/TODO/decisions current; push ultra often to main on HF/Gitea/Bitbucket/GitHub; no protected access or sealed spend without owner authorisation. *Acceptance:* actual progress/closure on the retained obligations + cited literature notes + updated docs/receipts + published main refs.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged

## T11.143 — Mentorship 2026-12-30 second (redundant-solve elimination, countermodel extraction and reuse, self-containment allowlist wiring, 14-target preregistration)

Every ask in the 2026-12-30 second mentorships (pinned `f983be79`/`bb17ce11`) is captured here; each closes only with a receipt and actual command output. Preserve the x86 P384 admission and the open T11.142 research obligations; no status-only cycles.

- [ ] **T11.143.2 (P0) Exact countermodel extraction and bounded context-sensitive reuse.** Recover the Farkas separation witness from the final Phase-I artificial-column reduced costs (`r_i = 1 - y_i`, `y_i = 1 - r_i`), undo the RHS row-sign normalisation, normalise by `u_constant < 0` to obtain an exact rational assignment to the original atoms, and independently validate every witness against the original exact linear equations, bounds and negated goal before reuse. Maintain bounded deterministic context-sensitive witness storage; test applicable cached witnesses before speculative endpoint queries; check witnesses against existing bounded integer-cut generation; distinguish rational non-entailment, integer non-entailment of the abstraction, executable counterexamples and inconclusive failures; preserve deterministic fallback so no witness substitutes for a kernel-checked theorem. Measure saved pivots, witness extraction/validation cost, avoided solves, cut interactions, refusal outcomes and total capture time; re-time P521 and pursue official admission only under the unchanged 150 s budget. *Acceptance:* sound generic implementation + witness validation tests + measured all-four-CMUL results + official outcome or exact blocker + receipt.
  > Doctrine: objective=resource_efficient_reasoning; tbc_impact=unchanged
- [ ] **T11.143.3 (P0) Measure speculative-query duplication and connect countermodels to conjecture refinement/DSFB.** Inspect `cmr_q_branch_force` (~4986) and `cmr_q_force_endpoint_pass`; measure identical-query duplication, context changes, unsuccessful candidate categories and cost distributions; implement context-sensitive query deduplication and bounded reuse where justified; connect countermodel/witness information to the existing conjecture-refinement and residual-directed discovery mechanisms; continue incremental exact basis maintenance and equality elimination where measured costs justify it. *Acceptance:* actual duplication measurements + sound dedup/reuse implementation + tests + receipt.
  > Doctrine: objective=canonical_mathematical_knowledge; tbc_impact=unchanged
- [ ] **T11.143.4 (P0) Complete self-containment repairs and assurance obligations.** Extend the established T11.137.7 validated semantics-model hash-only allowlist mechanism (used by `admission_lifecycle`/`admit_candidates`) to `re_adjudicate` without unlocking proof directories, duplicating policy, inventing digests or weakening identity validation; have the orchestrator run the isolated decision-0043 official evaluator for the sixteen new self-contained answer digests; complete the sanctioned repair transactions wherever every requirement passes; investigate the seventeen unbound rows through general emitter mechanisms; refresh the authoritative 291-task emission census and complete clean full-suite validation. *Acceptance:* allowlist wired with fail-closed tests + evaluator/transactions or exact blockers + census refresh + clean full-suite counts or exact environmental blocker + receipt.
  *Progress (2026-12-30; receipt `research/receipts/t11_143_4_re_adjudicate_semantics_allowlist.md`):* shared semantics-model allowlist wired into `re_adjudicate` (tests 5/0, t11_137_7 4/0, admission_lifecycle 9/0); one bounded row cleared `semantics-model-missing` and stopped at downstream locked-path digest (`semantics:bytes-unavailable`) plus decision-0043 receipt blockers. 16 restore transactions not yet completed; census still stale.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.143.6 (P0) Preserve difficult research and literature/publication discipline.** Continue T11.142.2 (compositional scalar Montgomery/Karatsuba), T11.142.3 (production autonomous discovery) and T11.142.7 (mechanised Lean encoder theorem/refinement) using the new countermodel information; research and cite counterexample caching/constraint independence (KLEE, Cadar–Dunbar–Engler 2008), incremental linear arithmetic (Dutertre–de Moura CAV 2006), Farkas/dual infeasibility witnesses and exact LP iterative refinement (Gleixner–Steffy–Wolter); keep README/CHANGELOG/TODO/decisions current; push ultra often to main on HF/Gitea/Bitbucket/GitHub; no protected access or sealed spend without owner authorisation. *Acceptance:* cited literature notes + retained obligations advanced + updated docs/receipts + published main refs.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged

## T11.142 — Mentorship 2026-12-30 (explanation-producing premise selection, compositional Montgomery/Karatsuba, corrected 17-target audit, admissions, repairs, mechanised Lean)

Every ask in the two 2026-12-30 mentorships (pinned `c31ebcd`/`3a847476`) is captured here; each closes only with a receipt and actual command output. Deliver checked mathematics, production closures, measured computational improvements or substantive controlled experimental results; no status-only cycles, no scope expansion, no weakened correctness/evaluation/resource/proof-access conditions.

- [ ] **T11.142.2 (P0) Compositional scalar Montgomery and Karatsuba closure.** Using the permitted unoptimised P256 multiplication/squaring residuals, recover staged independently certified product and Montgomery cancellation relationships from decoded machine semantics; investigate the intermediate conservation invariant `B^k T = S + pM` (T live accumulator state, S accumulated weighted product contributions, M accumulated cancellation digits) and compose local relationships into the global identity `R t = a b + p M` (R=B^n); establish multiplier and input bounds (`0<=ab<=Rp`, `0<=M<R` -> `0<=Rt<2Rp` -> `0<=t<2p`) and the modular congruence; use canonical product atoms `P_ij = a_i b_j` with certified multiplication semantics; recover final correction semantics independently; do not rely on a flat `DESUM_RULE` expansion plus unrestricted arithmetic search and do not assume the invariant as an unproved premise; apply the T11.142.1 premise selection to the residual. *Acceptance:* actual kernel-checked production construction of the permitted scalar Montgomery multiplication and squaring implementations with reusable mathematical mechanisms and independently verified decoded-state correspondence, or exact next obstruction with real progress; tests/receipt.
  > Doctrine: objective=canonical_mathematical_knowledge; tbc_impact=unchanged
- [ ] **T11.142.3 (P0) Production autonomous mathematical discovery (T11.127.15) using the scalar Montgomery obstruction as workload.** Replace self-supplied expected relationship contexts (`karatsuba.relations()`/supplied witnesses) with facts independently recovered from decoded machine transitions and their certified bounds; connect the existing relationship-discovery, signed-product, normal-form, conjecture-refinement and residual-feedback machinery to actual construction decisions; record which candidate relationships were proposed, refused, refined, certified and used; implement the closed-loop construction path and measure it against an appropriately matched conventional baseline; do not create a new discovery subsystem. *Acceptance:* measured discovery-to-construction path with proposed/refused/refined/certified/used records + matched baseline comparison + tests/receipt.
  > Doctrine: objective=canonical_mathematical_knowledge; tbc_impact=unchanged
- [ ] **T11.142.6 (P0) Actual repair and completion of existing assurance obligations.** Perform sanctioned repairs of the sixteen `repairable_pending_admission` self-contained rows and investigate/resolve the seventeen `needs_emitter_change_and_refreeze` rows through general emitter mechanisms (no weakening of fail-closed self-containment/provenance); refresh the stale emission census through the authoritative native mechanism; complete the full no-fail-fast suite under compliant memory conditions. *Acceptance:* actual repaired rows with receipts + native census refresh + clean full-suite counts or exact environmental blocker + receipt.
  *Progress (2026-12-30; receipt `research/receipts/t11_142_6_self_containment_repairs.md`):* sanctioned `self_containment_repair --evidence` refused all 16 rows on missing `evaluator_verdict,evaluator_receipt,admission_channel,admission_receipt`; `re_adjudicate --current-artifact` produced fresh sealed CheckedVerdicts (`hyp=0 frees=0 mask=[1,2,3]`) but refused all 16 on `semantics-model-missing:<arch>/proofs/base.ml`; additional blockers: no decision-0043 evaluator receipt, missing bound observation/construction record, stale census. 0/16 repaired; strict headline unchanged (255 + 33; 288/898). Memory ledger refreshed and `t11_131_8f` 236/0.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.142.7 (P0) Mechanised formal soundness: next Lean theorem and refinement.** Prove the next pure-Lean encoder theorem identified in T11.141.6 (`prodEnc_blast_valid_iff` or the production-encoder justification route), investigating a parameterised production-bitblast justification with its own soundness theorem rather than assuming LRAT certificates transfer unchanged between equisatisfiable encodings; advance actual Rust-to-model G2/G3 refinement obligations through a formally justified translation/execution model; advance the stock-HOL reflective certificate-checker soundness objective; a status report, recompilation of unchanged theorems or another obligation matrix does not count. *Acceptance:* new mechanised theorem(s) or exact mechanised obstruction with Lean source/build output + preserved TCB boundaries + receipt.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged
- [ ] **T11.142.8 (P0) Preserve substantive research and literature/publication discipline.** Retain the difficult compositional induction, reflective checking, executable refinement, mathematical memory scalability and autonomous discovery objectives (do not archive merely because the next obstruction is known); research and cite relevant literature (explanation-producing bound propagation/conflict analysis such as SCIP, SMT proof reconstruction, Dutertre–de Moura DPLL(T) simplex, Montgomery 1985 overlapping multiplication/reduction, equisatisfiable encodings and LRAT certificate non-transferability); keep README/CHANGELOG/TODO/decisions current; push ultra often to main on Hugging Face, Gitea, Bitbucket and GitHub; no protected access or sealed spend without owner authorisation. *Acceptance:* cited literature notes + preserved obligations + updated docs/receipts + published main refs.
  > Doctrine: objective=formal_evidence_lifecycle; tbc_impact=unchanged

## T11.138 — Review intake 2026-12-23 (mission governance, controlled baseline-vs-new experiment, carry_s48 offline asks)

- [ ] **T11.138.1 (P0) Mission, authority and capability governance in AGENTS.md.** Implement the reviewer's governance exactly in `AGENTS.md` §12/§13 (mission, discipline, authority, progress, evaluation populations, priority) and update the sequential directive. *Acceptance:* AGENTS.md sections implemented; sequential directive updated; receipt.
  *Progress (2026-12-24):* landed in `AGENTS.md` §12/§13; receipt `research/receipts/t11_138_governance_and_baseline_vs_new_experiment.md`. Box open.
- [ ] **T11.138.2 (P0) Controlled baseline-vs-new comparison experiment (`3446a71c` vs `aaeec970`).** Build a baseline worktree at `3446a71c`; run both on identical obligations/specs/budgets/caps/proof-access: `dev_real_p384` (verdict/time/memory/counters), `tomont_p384` refusal (counters/reason/residual atoms/time), transfer population `t11_118_20` (plan-only/semantic checks). Record verbatim; quantify derivable-before-branching constraints, eliminated decisions, transfer; name the smallest missing general inference. *Acceptance:* receipt with verbatim tables, derivability/eliminated-decision analysis, transfer check, smallest inference or blocker, tests verbatim.
  *Progress (2026-12-24; `t11_138_governance_and_baseline_vs_new_experiment.md`):* 3000 s `tomont_p384` baseline 35/34/46/max34, 2992.2 s, 4.51 GB, `carry_s48` depth refusal; new 1/0/0/12, 141.0 s, 0.78 GB; `dev_real_p384` checked both 4/4 (176.1 vs 203.8 s); 11 fixtures 8/3/0; 239 carries pruned. Box open.
  *Progress (2026-12-24b–h; `t11_138_*.md`):* inference/modular/parity/implication/mask switch landed; selftest 438/0; `dev_real_p384`/`tomont_p384` checked mask off. Box open.
- [ ] **T11.138.3 (P0) `carry_s48` offline asks from T11.137.8 remain.** (a) keep `rem_32(sum_s37)=0` and set `carry_s48=1` — expect contradiction; (b) dump/solve the top-limb-not-max case with `carry_s48=1` then `0`; record the case condition in every dump. Investigative starting points. *Acceptance:* offline test outputs + dumps/certificates or exact blockers + case-condition field in dumps + receipt.
  *Progress (2026-12-24; receipt `t11_138_governance_and_baseline_vs_new_experiment.md`):* (a) infeasible certificate `0 <= -1/2^64`; rem-only no certificate; carry-only timeout 120 s (not a result); (b) both dumps `case=top_limb_not_max`, fail closed with `rem_32((word_sub (word 0) sum_s21))`. Box open.
- [ ] **T11.138.4 (P0) Architecture extension gate following `e984db0`.** Do not extend the architecture following `e984db0` until the controlled comparison experiment establishes its contribution. Note: `e984db0` is not a valid object in this clone (`git cat-file -t e984db0` fails), so the gate is recorded verbatim for any architecture extension pending the baseline-vs-new experiment result. *Acceptance:* experiment establishes contribution (or exact result/blocker); no architecture extension before that.
  *Progress (2026-12-24):* experiment recorded (receipt `t11_138_governance_and_baseline_vs_new_experiment.md`); no architecture extension performed. Box open.
- [ ] **T11.138.5 (P0) Frozen-engine generalisation runs (highest value).** Use worktree `/tmp/tekmerion-frozen-beee73e9` at `beee73e9` (HF `7992ce72`); record its bridge sha256; no engine edits between runs; settings as `tomont_p384`. Run `bignum_tomont_real_x86_p384` then `bignum_tomont_real_p521`; report verdict/time/memory or exact refusal+dump; name missing inference before changing code. After any fix rerun all four (ARM dev p384, x86 p384, p521, dev_real_p384), regression set, then sealed spend protocol (never probe before preregistration). *Acceptance:* verbatim verdicts/refusals+dumps, named inference, four-run matrix, regression counts or blocker, receipt.
  *Progress (2026-12-24h; `t11_138_generalisation_implications.md`):* frozen bridge `0970dae1…`; frozen x86 checked 127.8 s; frozen p521 refused (`fwd_propagate: iteration limit`; exact rational Farkas fallback named, in main); main four-run checked; 898-row regression in profile receipt (no 898/898; prereg not written); spend not entered. Box open.
- [ ] **T11.138.6 (P0) Implication rows (big-M) for condition atoms.** For each condition c before the solver, probe c and ~c (ASSUME, `fwd_keep_split_tac`, propagate bounds, no certificate solver); for each atom x fixed to v under c/~c, DISCH `c ==> x=v` and derive `bitval c` rows `x-v <= (M-v)(1-b)`, `v-x <= (v-L)(1-b)` from `FWD_BINARY_PRODUCT_SIGNED`/certified bounds; add rows, solve once, split on b only if left over. Multi-atom facts get the same probe scaled by `(1-b)`; dependent conditions probed after earlier rows. *Acceptance:* generic sound implementation + tests + branch/time/memory results or exact refusal + receipt.
  *Progress (2026-12-24h; `t11_138_generalisation_implications.md`):* big-M rows wired; tests 4/4, selftest 438/0; 380 probes (350 ok/30 contra/0 failed), 7264 rows. Box open.
- [ ] **T11.138.7 (P0) Per-goal relevance classification.** On a branch classify each condition atom separately for (a) congruence (`fwd_modular_reduce`) and (b) range (`fwd_prove_w_lt_p`) as irrelevant/eliminable/dependent/necessary. (a) should need no conditions — assert/log exceptions; (b) add implication rows first, split only on atoms still necessary. Current: `tomont_p384` no verdict (66/104 branches at 1800 s); (a) congruence closes without conditions on saved state; (b) range needs implication rows. *Acceptance:* per-branch/goal classification logs + tests + receipt.
  *Progress (2026-12-24h; `t11_138_generalisation_implications.md`):* congruence 194 logs (34 eliminable, 160 necessary exceptions); range log did not fire. Box open.
- [ ] **T11.138.8 (P0) Mask-pair timing and off experiment.** Log `fwd_derive_mask_pairs` time per branch (and failures); test a p384 run with the step disabled (`TEKMERION_FWD_DISABLE_MASK_PAIRS=1`) — it must still close; use the ratchet. *Acceptance:* per-branch timing logs + disabled-run verdict/time + receipt.
  *Progress (2026-12-24h; `t11_138_generalisation_implications.md`):* per-branch timing + `disabled=true`; `dev_real_p384` checked 3/3 (147.3 s); `tomont_p384` checked 191/128 (2392.3 s, cgroup 833,088 KB). Box open.
  *Progress (2026-12-26; `t11_138_pairs_off_validation_and_p384alt.md`):* pairs off by default (env `=0` re-enables); p256 CLOSED; private four checked (tomont_p384 191/128, 2488.0 s); 279/279 frozen; refrozen `3e320999…`/bridge `011aae48…`. Box open.
- [ ] **T11.138.9 (P0) Mentorship asks.** Prove properties without resolving irrelevant conditions; distinguish unresolved vs genuinely independent decisions; exploit arithmetic meaning not Boolean/BDD compression (Bryant 1986); build on `95a84ba`/`77ed3e38`; demonstrate from a fresh invocation; measure eliminated conditions, independent decisions, branches, cost, memory, checked outcomes; generalise beyond P384. *Acceptance:* measurements/report + fresh-invocation demonstration + generalisation evidence or exact blocker + receipt.
- [ ] **T11.138.10 (P0) Complete T11.138 acceptance via frozen evidence and capability-expansion profile.** Compare pre-T11.138 (`3446a71c`/HF `0a044d9`) vs frozen `0a443748` under identical specs/proof-access/budgets using existing infrastructure/frozen corpora (no new subsystem): width, architecture, arithmetic family, implementation structure, composition, soundness; distinguish newly provable vs faster; name missing general capability (not routine-specific repair); no coverage change without criteria. *Acceptance:* receipt with verbatim results/blockers.
  *Progress (2026-12-25; `t11_138_279_regression_kernel_and_13_unsupported.md`):* 898 emission 292/606/0; profile/dev 48/7, cross-family 8/3, 0 false accepts; 279/279 kernel-accounted. Box open.
- [ ] **T11.138.11 (P0) Full read-only 898-row regression corpus on frozen `0a443748` (not CLI suites).** Report per-row checked/refused/errored; IDs of rows that checked before and do not now with first failure; if and only if 898/898 write preregistration for `x86.bignum_tomont_p384` pinned `0a443748` and STOP for owner authorization (no probe/spend). *Acceptance:* results + totals + prereg or blocker.
  *Progress (2026-12-25; `t11_138_279_regression_kernel_and_13_unsupported.md`):* 292 emitted/606 refused/0 errored; 279 preserved (167 identity + 112 fresh CheckedVerdict, 0 lost); 13 unsupported checked; prereg pinned 0a443748 now withdrawn unspent (T11.139). Box open.
- [ ] **T11.138.12 (P0) Keep carry-chain lemma work off the spend engine until after the spend.** Separate branch/deliverable; no bridge/engine edits pending prereg/authorization. *Acceptance:* separation recorded; spend engine untouched.
  *Progress (2026-12-25):* exploration only in `.bench/t11_138_explore/`; no integration; held. Box open.

---

## T11.118 — Provenance audit, self-containment, routing redo, snapshots and canonicalisation


New asks from the latest review messages.  Priority: provenance/self-containment
audit and the `tomont` routing redo first; then snapshots/canonicalisation,
bound synthesis, production integration, and no new standalone prototypes
without production wiring.

*Progress (2026-12-23; receipt `research/receipts/t11_118_11_canonicalisation_sequence_todo.md`):* `.9`/`.11`/`.12`/`.16`/`.18` archived to `research/todo-archive/T11.118.md`; `.9` relabelled preflight/cross-check (not production wiring; recogniser refuses real interleaved routines, shape comes from decoded plan; do NOT build product/reduction splitter — mod-p solve makes it unnecessary or names exact missing fact); `emit.rs` changed, refreeze once before any sealed run after solver work; open `.13` (OCaml WIP), `.19`–`.21` (no spend/blocked).

- [ ] **T11.118.13 (P1) Compositional width-parametric proof construction.**
  Prove per-limb/per-block lemmas once parametric in n (like `DEV_WC_TEL_N`) so
  each width is instantiation+short composition rather than full re-simulation;
  target the rising width exponent and enlarged closeable family; measure
  operation/wall time at widths 4–9+. *Acceptance:* real width-parametric
  conversion with measured scaling; pushed/mirrored.
  *Progress (receipts `t11_118_13_width_parametric.md`, `t11_118_13_hol_width_lemmas.md`, `t11_118_13_lemma_tidy.md`):* width_parametric.rs proves 8 generic + 2 block lemmas by exact polynomial certificates, instantiates widths 4–12,16,24,32; tests pass; 10 hand-supplied HOL statements checked (hyps=0, mask [1,2,3]), 10+5 checks; 0/10 discovery matches. Kernel/bridge blocked by T11.135.1/T11.137.2. Box open.

- [ ] **T11.118.19 (P1) Production convergence priorities from XCII.739–746.**
  Integrate adaptive exact solver into actual arithmetic generation; integrate
  sealed acceleration with cold/warm semantic equivalence/policy compliance;
  add executable soundness G3 coverage for new arithmetic/acceptance paths;
  certified residual-directed discovery (DSFB) candidate generation from admissible semantics; full modular
  cmul production path; memory-layout integration with matched peak-memory
  reductions; lifecycle benchmarking on real machine-code obligations;
  protected evaluation only after private production-path validation;
  coverage progression toward 898/898. *Acceptance:* concrete checked
  integration/measurement or named blocker; no prototype-only claim;
  pushed/mirrored.
  *Progress (2026-12-23; `research/receipts/t11_118_19_production_convergence.md`, `t11_118_19_cmul_registration.md`):* adaptive solver, sealed acceleration, 10 G3 obligations (formal refinement open), DSFB discovery, generic `cmul`, plan-only rehearsal, memory-layout 44,480 ppm, coverage 279/898, tests pass; box open.

- [ ] **T11.118.20 (P1) Transfer and compounding-knowledge experiments within linear carry arithmetic (36 generated tasks in three related families; formerly called cross-family).** Freeze constructors/primitives after private witnesses; evaluate on fresh development population (registers, schedules, widths, modulus structures, deliberately incorrect implementations, exact production entry point); measure kernel success, new handwritten text, reused primitives, DSFB obstructions, time/memory, false acceptance/contract strengthening, and matched-budget ablations A–E. *Acceptance:* preregistered protocol + measured results or honest blocker; pushed/mirrored.
  *Progress (2026-12-23; `t11_118_20_cross_family_transfer.md`):* 36 tasks/3 families; arms A–E 0/18/24/24/24, false accepts 6/0/0/0/0; 2 store-removal false accepts closed generically (0 false accepts); kernel 0; box open.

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


All 2026-12-19 review asks are captured, closed with evidence, pushed and mirrored; overlapping items cross-ref T11.119.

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
  *Progress:* native `rehearsal_path_guard` canonicalises paths and fails closed (5 typed refusals); `sealed_spend_gate::evaluate_plan_only_target` calls it before launch; 4 tests; `research/receipts/t11_120_guards_census_metrics_adversarial.md`; Shell/OCaml drivers unchanged.

- [ ] **T11.120.6 (P0) Regenerate the drifted `cmul` dev row under the current
  contract and re-settle its 100 mutants.** Regenerate the private `cmul` dev
  row (`arm.bignum_cmul_dev_n6`) and its query/object/manifest under the current
  full-reduction guard contract (`a < p_cmul_dev_n6`), re-run the 100-mutant
  campaign, then settle every survivor through emission and the kernel with
  attempt ledgers; update the defect ledger honestly. *Acceptance:* regenerated
  row + 100-mutant results + survivor settlement + tests/receipt;
  pushed/mirrored.

- [ ] **T11.120.7 (P0) Automatic dev-row freeze-drift census check.** Add a
  census/check proving the current freeze re-emits every committed dev row
  (catches legacy-guard drift), tests/report/`--check`.
  *Acceptance:* tool/check/tests/report/receipt; pushed/mirrored.
  *Progress:* `dev_row_freeze_census` (3 tests) checks frozen digests and
  `--plan-only` on 55 rows: 44 reemitted, 11 drifted (`cmul` n6/n9 arm+x86,
  `montmul` n4..n9, `madd` n4; `research/receipts/t11_120-measurements/dev_row_freeze_census.json`);
  `--check` exits 1 until T11.120.6 repairs drift.

- [ ] **T11.120.8 (P0) Repair the 33 pending self-containment rows (review
  priority 1).** Sanctioned generation/admission repair (no raw edits), else
  exact blockers, toward 279; pending until repaired. *Acceptance:*
  plan/tooling/tests, repairs or exact blockers, honest headline, relabelled
  plan, `.bench/` audit, refreeze, receipt.
  *Progress (`t11_120_8_*.md`):* 33 pending, 0 repairable (strict 246; clean-provenance 1 separate); 16 byte-order rows 16/16 kernel `CheckedVerdict`, refreeze + fixture refresh, evaluator rehearsal 16/16 `OK`; admission **blocked** (stale census decision 0034; locked `arm/proofs/base.ml` decision 0002); 17 rows remain (8 p384 lemmas, 2 p521, 2 p256k1, 1 Karatsuba, 2 shift, 2 negmodinv).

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
  *Progress:* `snapshot_trust_boundary`: typed Restore invariant, transitive provenance closure, closure admissibility, dependency-directed invalidation; 10 tests; `research/receipts/t11_120_9_snapshot_provenance_invalidation.md`.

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
  *Progress:* `math_dependency_metrics` derives `L_math = 279/81 = 3.444444`, 26 certified primitives, `279/26 = 10.730769` obligations/primitive, strict coverage `246/898 = 27.394209%`, routine text `3`, private-corpus `5/5`, effort `380.649014` s / `10.017921` sessions per accepted obligation; `research/axis-a/math-dependency-compression-metrics.{json,md}`.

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
  *Review ask (2026-12-23):* feed one of the refusal dumps (decoded
  machine-code rows) to the discovery candidate generator instead of the tiny
  `x=y`/`y=z` fixture; derive semantics from decoded code (named blocker).
  *Acceptance:* measured portfolio/discovery results or precise blockers;
  pushed/mirrored.

- [ ] **T11.120.15 (P0) Adversarial corpus mandatory across every execution
  path.** Make the permanent adversarial corpus a mandatory regression gate for
  every authoritative release and exercise the same cases across cold, warm,
  snapshot-restored, canonicalised, parallel and API-mediated execution paths;
  an invalid result must not be accepted because it enters through a different
  path. *Acceptance:* path-matrix tests/tool/report + release/issuance hook and
  receipt; pushed/mirrored.
  *Progress:* native `adversarial_path_matrix` exercises 12 categories x 6 paths (cold, warm/reused, snapshot-restored, canonicalised, parallel, API-mediated) = 72/72 refused; `research/axis-a/adversarial-path-matrix.{json,md}`. Release-gate hook refuses missing/disabled/tampered paths (3 tests); API route via `claim.assess`; broader coverage is a named limitation.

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
  admissible dependencies and sealed knowledge restrictions. Ten review
  requirements: preserve frozen inputs byte-for-byte; compare RLIMIT_AS vs
  OCaml heap/virtual vs physical RSS/cgroup; drop unnecessary virtual limits and
  use cgroup v2 physical memory with headroom; provision >=128 GiB (e.g. rented
  256+ GiB if authorised, else record exact hardware/credential blocker); record
  RSS/PSS/virtual/cgroup/allocation/GC/time/termination; avoid arbitrary
  ceilings; do not modify proof/constructor/assumptions/knowledge; execute the
  preserved proof; preserve all evidence and report the continuation separately
  without changing the original result or independence; if exhausted, identify
  the mechanism and remediation plan. Preregister/OTS-anchor memory (~200G
  cgroup `memory.max`, `memory.swap.max=0`), GC settings, wall time, follow-ups,
  1 s RSS + phase markers and outcome classes; run the private p384 witness
  first. *Acceptance:* stamped continuation preregistration, environment/
  credentials audit and provisioning result or exact blocker, witness check,
  preserved-proof execution, measurement/verdict or honest resource-limit
  report; pushed/mirrored.
  **Partial / blocked (XCII.775):** OTS-anchored continuation preregistration
  exists at `research/sealed/reserve3/attempt2/reexecution/continuation/`
  (prereg `16252b04…`, `.ots` `af4347cb…`, 200G cgroup-only plan, 6h timeout,
  witness first) but NOT executed: host total **125.45 GiB** (available ~65G)
  is below the 128 GiB minimum/200G cap headroom, and provider CLIs/credentials
  are absent. **Blocker:** authorized >=128 GiB host plus credentials/authorization.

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
  **Partial (XCII.778):** replaced giant `INT_ARITH_TAC` with bounded linear-combination certificate + guard (limit 8) in `tools/bridge_fwd_mont.ml`; selftest + 7 tests pass; `tomont_p384` no longer OOMs (570,793,984 B cgroup peak; witness 454,541,312 B). Remaining: `FWD_REAL: cannot force residual quotient atoms`, other `bridge.ml` `INT_ARITH_TAC` sites, refreeze/re-emit/census.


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


- [ ] **T11.124.7 (P0) Re-emit and re-check the full census with peak memory
  per row through the strict self-containment gate.** After generic fixes,
  re-freeze/re-emit/re-check census rows, record per-row peak memory and
  peak/certificate data, run strict self-containment validation, and update
  the memory ledger/scaling reports. Keep the pinned attempt-2 answer
  byte-identical; do not rewrite frozen sealed evidence; document digest/
  answer changes only. *Acceptance:* full census re-emission/validation report
  or exact authorized blocker; pushed/mirrored.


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

*Progress (`t11_125_quotient_calculus_and_certificate_ir.md`):* native modules/CLIs/schema/tests for `.1` quotient calculus, `.2` telescope reuse 2..9, `.3` certificate IR/DAG, `.5` bounded replay (HOL checker open); concrete/symbolic only, no verdict path. Blockers: `.4` T11.135.1 WIP/no verdict; `.6` production integration. Boxes open.


- [ ] **T11.125.5 (P0) Compact certificate DAG, streaming replay and reflective
  checking.** Measure compact certificate structural sharing; replay streaming
  with bounded live state; investigate/prove a compact checker specification
  inside HOL so discovery stays outside the kernel and authoritative checking
  consumes compact certificates without weakening executable refinement or
  independent adjudication. *Acceptance:* prototype/formal soundness proof +
  measurements/tests or exact blockers; pushed/mirrored.
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* streaming-replay prototype/tests/measurements pass; exact blocker: HOL Light compact-checker specification and soundness proof not mechanised; no reflective HOL checker or authoritative verdict-path change. Box open.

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
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: bounded-certificate IR/generalisation hooks are standalone modules/CLIs not wired into snapshots/canonicalisation/generalisation/liveness/DSFB/dependency invalidation/memory-aware planning; active OCaml bridge WIP; no strict admission or coverage increment measured. Box open.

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
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* current 16 source certificates come from constructed fixture instances, not the system's real elimination row combinations; relabel as generalised from constructed examples, anti-unify real branch-53/other elimination rows (T11.136.12), grow corpus past 5 programs, and HOL replay of the induction check remains open. T11.136.12 (closed; `research/receipts/t11_136_12_theory_exploration_real_rows.md`) implemented the relabel, the real-row corpus (17 documented programs/branch states, 5,162 dump rows, 5,276 real instances), real-row anti-unification, and the discovered power-of-2^64 log; HOL replay of the generic induction schema remains the open blocker. Box open.

- [ ] **T11.127.6 (P0) Measurable-progress proof search.** Treat construction
  as search over primitives (simulate, linearise, eliminate, round, split,
  apply library lemma, induct), guided by free binary atoms, rank deficiency,
  obstruction witnesses, residual degree and memory. Turn obstructions into
  subgoals rather than dead ends; measure discovered fraction (steps from
  discovered strategies/lemmas vs declared primitives), library growth/reuse,
  and transfer to sealed closures on unseen families. *Acceptance:* search
  prototype/metrics/tests + measured results or exact blocker; pushed/mirrored.
  Progress: `src/tools/progress_search.rs` implements all seven primitives with guidance metrics, obstruction-to-subgoal handling, discovered fraction, library growth/reuse and synthetic `sub_borrow_conservation` transfer; sealed-closure transfer is an exact blocker (protected targets unprobed). Box open.
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* measured transfer is synthetic only (`sub_borrow_conservation` fixtures); sealed-closure transfer was not probed; discovered-fraction counts a lemma generalised from constructed examples (relabelled by T11.136.12, `research/receipts/t11_136_12_theory_exploration_real_rows.md`; real-row discovery/relabel closed there); sealed-closure transfer remains an exact blocker (protected targets unprobed). Box open.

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
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: existing parts are not joined into one production loop — `closed_loop.rs` is a residual-driven trait driver over a caller `Prover` with no offline concrete prover; `progress_search.rs` runs on synthetic telescope tasks; `branch_explain` consumes already-linearised saved dumps (not decoded-code simulation); no decoded-code→relations generator wired to a proof/retry loop, no kernel dump replay path, and no intervention-count/invariant ledger for a unified loop. Box open.

- [ ] **T11.127.16 (P1) Successor capabilities and constant-time proofs.** Add tracked items for code generation, search over instruction choices, cycle measurement, and constant-time properties; bring constant-time forward because working proofs exist and crypto libraries require it. *Acceptance:* tracked items/evidence or exact blockers; pushed/mirrored.
  *Progress (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* tracked items exist in backlog; working constant-time evidence exists (`relational_ct.rs`, kernel-checked XCII.697/XCII.710); exact blockers: no active promoted constant-time item, no cycle measurement, caller-supplied latency assumptions, no general verifier/certificate pipeline or coverage row. Box open.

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
  Progress: honest plan/blocker recorded: separating implementation-isolated from end-to-end architectural comparisons requires extending the measurement gate with identical-workload/policy vs architectural classes and eight dimensions; the current amplification metrics report/regression gate is structural only and does not claim the extended gate. Box open.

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
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: universal soundness properties are executable finite-model checks and proof sketches for a declared small fragment, not a mechanised HOL/Lean theorem; no kernel-checked algebra soundness proof. Box open.

- [ ] **T11.128.5 (P0) Formalised assurance acceptance gate.** Require all
  applicable conditions: cryptographic authenticity/authorised signer; exact
  artifact digest integrity; independent proof replay; semantic correspondence
  to the actual artifact; assumption closure; defeater closure; dependency
  applicability; policy compliance; freshness/non-revocation. Formally verify
  that no transition lets untrusted, incomplete, conditional or expired
  evidence become an unconditional assurance verdict; adversarial tests.
  *Acceptance:* formal policy/soundness proof or exact blocker + gate/tests/
  receipt; pushed/mirrored.
  Progress: `assurance_gate.rs` + schema/tests; 9 conditions, 19 adversarial refused, 512 states/9216 transitions/0 violations. Blocker: no external PKI; prototype, not parser proof. Box open.
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: formal policy/soundness proof not mechanised (exhaustive 512-state/9216-transition executable model only) and no external PKI/Fulcio identity; parser/HMAC proof absent. Box open.

- [ ] **T11.128.8 (P0) Executable checker refinement boundary extended.**
  Extend executable correspondence to `RustAccept(b) => exists c, Decode(b)=c
  and Valid(c)` covering malformed input, integer promotion, dependency
  validation, resource exhaustion and verdict serialization; prioritise
  verified procedures outside the existing trusted kernel; no unverified
  native computation replacing kernel acceptance and no TCB expansion.
  *Acceptance:* refinement statement/proof or exact blocker + tests/receipt;
  pushed/mirrored.
  Progress: `checker_refinement.rs` + schemas + 4 tests; 29 obligations (4 accept validated, 25 reject refused), serialization 11/11; no TCB expansion. Blocker: formal Lean/HOL proof open (`verification/tnps/README.md` G2/G3). Box open.
  *Review blocker (2026-12-23; audit `t11_125_127_128_completion_audit.md`):* exact blocker: no mechanised Lean/HOL refinement proof connecting Rust `Certificate::parse` + `native::check` to the Lean model (`verification/tnps/README.md` G2/G3 open); executable obligation matrix only. Box open.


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
  obstruction explainer first.** Classify branch 53's 12 residual `bitval`
  atoms, verify cancelling combinations, run T11.127.1 offline first; wire
  general binary elimination, remove `FWD_WC_TEL_2`/`FWD_WC_TEL_3`, validate
  chains 2-9 + witness, run dev `tomont_p384` capped; report verdict/blocker.
  *Progress (`t11_134_14-branch53-bridge-experiment.md`):* bitvals 12->6->0;
  bounded elimination wired (`checks=270 failures=0`); dev `tomont_p384`
  timeout 59 entries; `dev_real_p384` checked.

## T11.130 — CLI observability follow-ups (2026-12-20)


---

## T11.135 — Root elimination, parity fixes and review intake 2026-12-22

- [~] **T11.135.1 (P0) Root and per-split elimination for development
  tomont_p384.** Offline joint elimination over every binary atom (carries
  first, select flags last), requiring 0 bad binary atoms and constant
  divisible by p in each select-flag split case. Add exact quota/remainder
  rows/bounds for the 32-bit split (`q = sum div 2^32`, `r = sum mod 2^32`)
  and identify atom 63 (`word_and 4294967295 sum_s157`, bounds 0..1) with an
  exact low-half mask row. Re-run branch 53 and branch 19 dumps. Move generic
  elimination ahead of every split at root and each split point in
  `tools/bridge_fwd_mont.ml`, split only on select flags where appropriate, and
  record outer branches, max binary atoms per branch and total split nodes.
  Remove `FWD_WC_TEL_2`/`FWD_WC_TEL_3`; change
  `tests/t11_131_8d_batch/bridge_fwd_cert.rs` assertions from identifier
  presence to behaviour (short chains close, no target/modulus/atom special
  cases). Run dev `tomont_p384` under `tools/cap.sh` (one proof build at a
  time) and report actual kernel verdict or exact blocker. *Acceptance:*
  offline basis/rows + general implementation/tests + dev verdict or exact
  blocker + measurement/receipt; pushed/mirrored.
  *Progress (`t11_135_1-root-elimination.md` etc):* root/per-split elim, TEL
  removal, offset rewrite, rem/quo columns, dumps (`checks=343 failures=0`);
  dev_real checked; dev tomont refusal; mod-p closure wired.


- [ ] **T11.135.4 (P1) Branch-tree execution model for ETA.** Feed the estimator the outer branch count, branching rate per split and binary atoms remaining per branch; calibrate on actual/interrupted runs; keep cold-start honest. *Acceptance:* estimator/schema/tests/receipt; pushed/mirrored.

- [ ] **T11.135.5 (P1) Widen preemption differential tests; honest cross-platform claims.** Run controlled/pure paths over committed, malformed and red-team certificates; cancel at every checkpoint (never accepted/refused); audit the 41 Unix-only files, guard fallbacks, correct wording. *Acceptance:* tests/audit/receipt; pushed/mirrored.

---

## T11.139 — Owner decision 2026-12-25 (mulx/adcx/adox, AMONTSQR binding, withdrawn prereg, Python prevention)

Owner 2026-12-25: withdraw earlier prereg unspent; leave `x86.bignum_tomont_p384_alt` held-out. Preserve 279-row gate and proof-access; Python refused by committed PATH shim. Later owner directive conditionally authorised ONE sealed attempt under superseding prereg `42a436f2`, freeze `4d3458d8`, closure `ff05e56c`; executed as T11.139.40 (CheckedVerdict `hyp=0 frees=0 mask=[1,2,3]`, receipt `t11_139_final_spend.md`).











