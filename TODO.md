# TODO — Tekmerion (active open work)

Status: `[ ]` todo · `[~]` in progress · `[!]` blocked (done items are archived)

Rule: an item is done when its acceptance criterion is met with a receipt, not when it
looks finished. This file contains only active open work (T11.118–T11.125).

- Full open backlog by milestone: `research/todo-open/`
- Finished work archive by milestone: `research/todo-archive/`
- Generated index (every id -> status, source, receipt/evidence):
  `research/todo-index.md` / `research/todo-index.json`
- Size lint: `python3 tools/todo_lint.py` (fails above 100 KB)

## T11.118 — Provenance audit, self-containment, routing redo, snapshots and canonicalisation


New asks from the latest review messages.  Priority: provenance/self-containment
audit and the `tomont` routing redo first; then snapshots/canonicalisation,
bound synthesis, production integration, and no new standalone prototypes
without production wiring.

*Progress note (2026-12-22; receipt
`research/receipts/t11_118_canonicalisation_wiring_and_worker_scaling.md`,
decision `research/decisions/0036-no-new-standalone-prototype-until-wired.md`):*
native work landed for `.9` (typed product-lattice adapter wired into shared
`MontConstructionCore`; additive v4 `MontOutputContract` report; rule recorded),
`.11` (certified canonicalisation/equivalence with replayable certificates,
knowledge-policy fence and additive `--canonical-preflight` emit flag; metrics
and tests), `.12` (1 GiB per-worker default, core-aware worker plan, real bounded
4-worker selftest recorded) and `.18` (additive private-witness entry-point
reachability audit plus committed `--plan-only` rehearsal record). Remaining
exact blockers: emitter decoded-program adapter/frozen parity for `.9`/`.16`,
active OCaml T11.135.1 WIP for `.13`, and no protected evaluation/spend for
`.19`/`.20`/`.21`. Checkboxes stay open until each acceptance is fully met.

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
  target the rising width exponent and enlarged closeable family.  Measure
  before/after operation and wall time at widths 4–9+.  *Acceptance:* real
  width-parametric lemma/constructor conversion with measured scaling;
  pushed/mirrored.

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
  reductions; full lifecycle benchmarking on real machine-code obligations;
  further protected evaluation only after private production-path validation;
  sustained coverage progression toward 898/898.  *Acceptance:* each as concrete
  checked integration/measurement or named blocker; no prototype-only claim;
  pushed/mirrored.

- [ ] **T11.118.20 (P1) Cross-family transfer and compounding-knowledge
  experiments.** Freeze constructor/primitives after private witnesses; evaluate
  on fresh development population varying registers, schedules, widths, modulus
  structures, arithmetic families, deliberately incorrect implementations and
  exact production entry point; measure kernel success, new handwritten text,
  reused primitives, DSFB obstructions, time/memory, false acceptance/contract
  strengthening, and matched-budget ablations A–E (structural / +exact / +DSFB
  selection / +certified derivation / +reuse).  *Acceptance:* preregistered
  experiment protocol + measured results or honest blocker; pushed/mirrored.

- [ ] **T11.118.21 (P1) Continue the remaining T11.116/T11.117 queue after the
  routing redo.** Do not silently drop open items: T11.116.26–30 (898 closure,
  service convergence, compounding experiment, G3, frontier ladder), T11.117.3–14/.16
  (cold prereg, kernel-state fingerprint, fork cgroup/session gaps, cache
  boundary/firing control, generator line provenance, mutation testing,
  prediction, attempt budget, Wilson intervals, double kernel, red-team,
  frozen-spec verdict bundle, cache transparency).  *Acceptance:* work continues
  sequentially with evidence; no fake completion.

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
  *Progress (orchestrator verification/publication pending):* native
  `rehearsal_path_guard` module/CLI canonicalises relative/absolute/symlink/`..`
  paths and fails closed with typed refusals (`rehearsed-run-mismatch`,
  `root-mismatch`, `reserved-path`, `driver-mismatch`, `outside-repository`);
  `sealed_spend_gate::evaluate_plan_only_target` calls the guard before launch.
  4 new tests pass; evidence in
  `research/receipts/t11_120_guards_census_metrics_adversarial.md`. Shell/OCaml
  drivers were not modified; the guard is enforced in the native production
  preflight path.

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
  *Progress (orchestrator verification/publication pending):* native
  `dev_row_freeze_census` module/CLI reads only committed dev metadata/queries/
  objects, verifies frozen emitter digests, and runs the frozen emitter
  `--plan-only` over all 55 rows; 3 new tests cover fresh, drifted, input-drift,
  missing/renamed-input and frozen-mismatch cases. Current committed census
  report: 44 reemitted, 11 drifted (`cmul` n6/n9 arm+x86, `montmul` n4..n9,
  `madd` n4; exact reasons in
  `research/receipts/t11_120-measurements/dev_row_freeze_census.json`), so
  `--check` honestly exits 1 until T11.120.6/generator drift is repaired.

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
  *Progress (orchestrator verification/publication pending):* native
  `math_dependency_metrics` module/CLI derives `L_math = 279/81 = 3.444444`,
  26 three-inventory certified primitives, `279/26 = 10.730769` obligations per
  primitive, strict self-contained coverage `246/898 = 27.394209%`, routine-
  specific text `3` over 7 official records, unfamiliar `5/5` over 5 dev
  records, and aggregate effort `380.649014` s / `10.017921` sessions per
  accepted obligation (construction-linked sample `199.479000` s over 5 rows).
  Two new tests pass; deterministic reports in
  `research/axis-a/math-dependency-compression-metrics.{json,md}` and receipt.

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
  *Progress (orchestrator verification/publication pending):* native
  `adversarial_path_matrix` module/CLI exercises 12 categories x 6 paths
  (cold, warm/reused, snapshot-restored, canonicalised, parallel,
  API-mediated/structured) = 72/72 refused; report in
  `research/axis-a/adversarial-path-matrix.{json,md}`; hook manifest
  `research/protocols/adversarial-corpus-release-gate.json` and native
  `--release-gate` refuse missing/disabled/tampered paths (3 new tests pass).
  The dedicated reference API route is additionally exercised on the forged
  verdict via `claim.assess`; broader API coverage is named in report
  limitations.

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
  **Progress (2026-12-22):** `src/tools/dev_row_freeze_census.rs` extended
  (schema `/2`, `extends=T11.120.7`) with per-row compatibility dimensions
  (constructible under original specification, reproducible under original
  engine, compatible with current engine, independently checkable, eligible
  for evidence reuse) with exact reasons, construction-record/sealed-manifest
  inputs, source digests and compatibility counts; new tests in
  `tests/t11_121_122_semantics_targets_plan.rs`; report under
  `research/receipts/t11_121_122-measurements/`; receipt
  `research/receipts/t11_121_122_semantics_targets_plan.md`. Honest limits:
  only the 5 committed construction records provide original-engine and
  independent-verdict evidence; other rows report `unknown` with exact reasons.
  Checkbox remains open pending orchestrator verification/publication.

- [ ] **T11.121.7 (P1) Expand the concrete semantic model beyond 6/48 sampled
  rows.** Extend the instruction/concrete model to support more ARM/x86
  mnemonics and memory forms so mutation testing and DSFB candidate
  falsification gain leverage; keep unsupported rows explicit and honest.
  *Acceptance:* supported-set expansion, score table/tests/receipt;
  pushed/mirrored.
  **Progress (2026-12-22):** ARM straight-line concrete model expanded
  (`ldrb`/`strb`, `lsl`/`lsr`, `extr`, `umull`, `cset`/`csetm`, `cneg`/`cinv`,
  `mvn`, `clz`, shifted add/sub, register-indexed and pre/post-index writeback
  memory, SP base, logical-not immediate) with new spec templates
  (`sqr`, `sqrmod`, `half`); new `concrete_model_coverage` tool reports
  before/after supported-set and score table; branch/loop rows and x86 remain
  explicit refusals. New tests and receipt in
  `research/receipts/t11_121_122_semantics_targets_plan.md`. Checkbox open.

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
  **Progress (2026-12-22):** new native `priority_order_ledger` tool/report
  (`research/axis-a/priority-order-ledger.json/.md`) maps all 9 directions and
  the 2 continuous foundations to tasks/evidence/named blockers and records
  the mathematical-verdict-first / resource-failure-is-not-mathematical-failure
  principles; deterministic check plus tests in
  `tests/t11_121_122_semantics_targets_plan.rs`; receipt
  `research/receipts/t11_121_122_semantics_targets_plan.md`. Checkbox open.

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
  **Native foundations progress (worktree; items remain open):** added
  `src/tools/memory_efficiency/` + `src/bin/memory_efficiency.rs` + schema
  `schemas/tekmerion.memory-efficiency.v1.json` + `tests/t11_123_memory_efficiency.rs`
  + `research/receipts/t11_123_memory_foundations.md` +
  `research/receipts/t11_123_17-literature-ledger.md` +
  `research/receipts/t11_123_measurements/`. Implemented/measured natively:
  .3 canonical persistent DAG (sharing/snapshot/certified transforms), .4
  liveness/bounded live state, .10 modeled space certificates (not emitted-proof
  wired), .11 Rust DAG scheduler (emitted OCaml order blocked by .9 WIP), .15
  deterministic scaling benchmark, .16 constructor/regression gates + recorded
  anchors. .17 ledger records verified sources, failed fetches and honest status.
  Partials/blockers: .5 existing sparse/tiered benches reused, not duplicated;
  .6/.7 native prototype only; .8 HOL Light profiling requires authorized run;
  .9 active WIP untouched; .12 reflective arithmetic requires formal HOL proof;
  .13 existing `src/native/check.rs` inspected, maximal-sharing second kernel +
  HOL agreement not feasible here; .14 protected upstream proofs not opened.
  Keep all boxes open; orchestrator verifies and publishes.
  **Part 2 native progress (worktree; items remain open):** added
  `src/tools/memory_efficiency/{arithmetic,symbolic,replay,shared_kernel}.rs`,
  wired their deterministic measurements into the existing `memory_efficiency`
  report/CLI and Markdown renderer, added
  `tests/t11_123_memory_efficiency_part2.rs`,
  `research/receipts/t11_123_memory_efficiency_part2.md` and
  `research/receipts/t11_123_measurements/part2/`. Implemented/measured
  natively: .5 adaptive sparse/dense exact matrices (row-vector and SoA), checked
  `i128` promotion to `BigInt`, delayed rational normalisation, Bareiss
  fraction-free determinant/solve, modular CRT reconstruction verified against
  the exact determinant, scratch reuse, and independent verification through the
  existing linear/compact certificate checkers; .6 shared `CanonicalDag`
  expressions, lazy/explicit shared substitutions, memoised certified
  normalisation, bounded equality saturation, factored forms, compact weighted
  relationships, semantic evaluation equivalence, and a measured existing
  `arith_derive::expr::Expr::subst` repeated-expansion hotspot (reported, not
  edited); .7 frontier vs retained five-rule certificate replay agreeing with
  `native::check`, dependency-aware step ordering with space certificates,
  compact arithmetic certificate replay, and `proof_object` frontier/retained
  replay on valid and spliced fixtures through the public API; .13
  non-authoritative hash-consed shared-term kernel prototype checking the same
  five-rule `Certificate` calculus with corpus agreement against `native::check`
  and sharing/bounded-interning measurements (bitblast/LRAT reuse the existing
  primitives; not on the verdict path, no trusted-base/admission change, no
  decision record proposed). Exact blockers re-verified: .8 HOL Light profiling
  needs an authorized HOL run; .9 active WIP untouched; .12 reflective arithmetic
  needs a formal HOL soundness proof; .14 protected upstream proofs remain
  unopened. Stock-HOL agreement for .13 remains open. Keep all boxes open;
  orchestrator verifies and publishes.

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

  **Native progress (worktree; items remain open):** added native Rust modules,
  CLIs, additive schemas and tests `src/tools/certificate_families.rs`,
  `src/tools/assumption_closure.rs`, `src/tools/memory_regression_gate.rs`,
  `src/tools/memory_aware_planner.rs`, `src/tools/memory_reduction_ledger.rs`,
  `tests/t11_124_*.rs`, receipt
  `research/receipts/t11_124_certificates_gates_planner_integration.md` and raw
  outputs under `research/receipts/t11_124_measurements/`. Implemented/measured
  natively: .8 ten-family stage ledger plus generic exact linear-carry transfer
  for ADD/SUB/CMUL across widths 2..9 and multiple bases with negative refusals
  (nonlinear/inequality/machine-correspondence stages identified per family;
  prototypes only, not wired into the HOL verdict path); .11 fail-closed
  memory regression gate (>2x baseline, malformed/missing instrumentation,
  source-digest checks), available-row ledger peaks, honest exact coverage of
  the 246 self-contained rows (0 measured, 246 unavailable with blockers),
  memory per theorem, near-linear width/instruction/relationship scaling tests
  and certificate-tightness summaries from committed data; .12 deterministic
  information-density metrics (ppm/exact counts, measured vs predicted
  provenance) and exact-integer planner J(d) with identical-assurance and
  missing-metric refusals plus tie-break/ordering tests; .13 multiplier
  integration ledger with path validation, anchored ladder from nine completed
  kernel-checked measured runs (primary bar 397,303,808 bytes), and exact
  committed 898/898 tracking (279 accepted, 246 strict self-contained; 898 not
  met); .4 native generic transitive variable-sharing relevant-assumption
  closure over linear forms and committed linear-bound fixtures plus a
  synthetic 46-assumption stress case (46->6) with production OCaml bridge
  wiring blocked by active T11.135.1 WIP. Exact blockers: .1/.5/.6/.7 blocked
  by active T11.135.1 root-elimination/decide-outside WIP in protected
  `tools/bridge_fwd_mont.ml` and the absence of a completed authoritative
  development `tomont_p384` kernel verdict (latest recorded state ends in
  `FWD_UNCERTIFIABLE_ATOM`; no HOL/proof build in this brief); .9 native
  streaming/liveness replay prototypes exist (T11.123 part 2 and
  `certificate_ir` streaming replay) but production architectural-multiplier
  integration is not wired; .10 requires a formal HOL compact-checker
  soundness proof and executable-refinement integration, not claimed here. No
  OCaml WIP, protected path, answer text or Python file was touched; no new
  dependency. Keep all boxes open; orchestrator verifies and publishes.

---

## T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19)


Bounded certificate execution is now the main direction: establish mathematical
primitives once, instantiate them across arithmetic families, and give
snapshots/canonicalisation/generalisation/DSFB/memory-aware execution a common
certificate representation. This revision is a roadmap update; the next
substantive milestone must be a completed authoritative proof with a fraction
of the previous memory and evidence that the improvement transfers.

*Progress note (worktree; receipt
`research/receipts/t11_125_quotient_calculus_and_certificate_ir.md`):* native
Rust modules, CLIs, schema and tests now exist for .1 (exact quotient/remainder,
truncation, high-word product, bilateral congruence, Barrett reciprocal and
conditional-correction certificates), .2 (instance/structural/parametric/
compositional telescope reuse at widths 2..9 with compact-family transfer),
.3 (compact certificate IR/DAG with all eight node variants, fail-closed
validator, canonical serialization, schema and sharing measurements) and .5
(streaming replay with bounded live state and documented exact HOL-reflective
checker blocker). Known limitations: concrete/symbolic algebraic checks only,
not universal HOL kernel theorems; no authoritative verdict path change.
Checkboxes stay open. Exact blockers: .4 is blocked by active T11.135.1
root-elimination/decide-outside WIP and protected `tools/bridge_fwd_mont.ml`
(no completed authoritative `tomont_p384` kernel verdict; latest recorded
T11.135.1 progress ends in `FWD_UNCERTIFIABLE_ATOM`); .6 production integration
into snapshots/canonicalisation/generalisation/residual-directed discovery
(DSFB)/dependency invalidation/memory-aware planning and 898/898 coverage
tracking is not done.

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
  Progress (native worktree): `src/tools/proof_tree_metrics.rs` +
  `t11_127 proof-tree-metrics` tracker/schema/tests derive actual committed
  `t11_135_1` counters (33/32/40-41/34), fail closed on malformed/inconsistent
  counters, and report rising trees as `tree_rising`; raw outputs and receipt
  under `research/receipts/t11_127_measurements/`. `doctrine_progress` outputs
  were left unchanged to keep existing fixtures green; box open pending
  orchestrator verification/publication.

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
  Progress (native worktree): decision `0038`, declaration
  `research/construction-boundary.json`, schema
  `tekmerion.construction-boundary/1`, native checker and tests freeze 11
  primitives, require discovery logs for discovered capabilities and refuse
  undeclared/domain-specific primitives; forward-Montgomery bridge hand-written
  lines/telescoping advice recorded wrong-side with removal plan; OCaml WIP not
  edited. Box open pending orchestrator verification/publication.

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
  Progress (native worktree): `src/tools/theory_exploration.rs` anti-unifies 16
  self-generated width-2..9 certificates, checks the width-generic telescope
  conjecture by exact symbolic base/step induction, files a discovery-logged
  lemma and measures reuse (steps and certificate bytes reduced); literature
  fetched from arXiv API and recorded honestly. Box open pending orchestrator
  verification/publication.

- [ ] **T11.127.5 (P0) System-generated corpus independent of human routines.**
  Generate programs from the instruction grammar (random adds/subs with
  carries, selects, masks, shifts, compositions), derive each spec from the
  exact arithmetic oracle rather than human judgement, keep generated and
  private corpora separate, and raise difficulty as capability improves.
  *Acceptance:* generator/corpus/provenance ledger/tests + measurements;
  pushed/mirrored.
  Progress (native worktree): `src/tools/instruction_corpus.rs` deterministic
  SplitMix64 grammar generator with exact arithmetic oracle, generated/private
  separation, capability-scaled difficulty and provenance ledger; sample report
  emitted under `research/receipts/t11_127_measurements/`; protected paths not
  opened. Box open pending orchestrator verification/publication.

- [ ] **T11.127.6 (P0) Measurable-progress proof search.** Treat construction
  as search over primitives (simulate, linearise, eliminate, round, split,
  apply library lemma, induct), guided by free binary atoms, rank deficiency,
  obstruction witnesses, residual degree and memory. Turn obstructions into
  subgoals rather than dead ends; measure discovered fraction (steps from
  discovered strategies/lemmas vs declared primitives), library growth/reuse,
  and transfer to sealed closures on unseen families. *Acceptance:* search
  prototype/metrics/tests + measured results or exact blocker; pushed/mirrored.
  Progress (native worktree): `src/tools/progress_search.rs` search prototype
  implements all seven primitives with guidance metrics, obstruction-to-subgoal
  handling, discovered fraction, library growth/reuse and synthetic unseen
  `sub_borrow_conservation` transfer; sealed-closure transfer recorded as an
  exact blocker (protected targets not probed). Box open pending orchestrator
  verification/publication.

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
  Progress (native worktree): `src/tools/conditional_select.rs` +
  `schemas/tekmerion.conditional-select.v1.json` + `t11_127 conditional-select`
  + `tests/t11_127_part2_select.rs` + committed decoded fixtures under
  `tests/fixtures/t11_127_part2/`. Symbolic induction lemma (`val R = if b then
  X else D`) checked with base/step flags and 18 concrete instances (widths
  2..9,12); binary-product four-inequality linearisation checked for 8 cases
  and refused on non-binary/out-of-range/tampered inputs; compression over
  decoded fixtures compresses 2 chains (lengths 4,3; 5 intermediate carries
  cancelled) and 1 select, and refuses 5 split flags beyond the explicit <=4
  cap; telescope certificate bytes 1,781. OCaml wiring into
  `fwd_linearise_decoded` is blocked by active T11.135.1 WIP
  (`tools/bridge_fwd_mont.ml` not touched). Receipt
  `research/receipts/t11_127_select_obstructions_propagation_metrics.md`; box
  open pending orchestrator verification/publication.

- [ ] **T11.127.8 (P0) Domain-aware DSFB obstruction classification.** Classify
  residual obstructions by the mathematical information needed to eliminate
  them: linear underdetermination, range ambiguity, binary ambiguity, integer
  ambiguity, modular ambiguity, quotient ambiguity, nonlinear ambiguity,
  iterative ambiguity, conditional ambiguity; map each class to candidate
  resolution and let residuals guide both search and calculus choice. Integrate
  with DSFB/defeater ledgers and separate rational obstructions from true
  domain obstructions. *Acceptance:* classifier/ledger integration/tests +
  measured discovery or exact blocker; pushed/mirrored.
  Progress (native worktree): `src/tools/obstruction_domains.rs` + schema/CLI
  + `tests/t11_127_part2_obstruction_domains.rs`. Nine classes with candidate
  resolutions; deterministic fail-closed classifier (unknown token/feature and
  malformed input refused); rational (`linear_underdetermination`) separated
  from domain classes; all 9 classes tested synthetically; additive
  `defeater_ledger_addendum` entries (committed ledger file not edited). Over
  committed fixtures: 54 items classified (8 rational, 46 domain), 23 skipped
  as non-obstructions; counts binary 32, iterative 5, linear 8, range 4,
  nonlinear 2, modular 1, quotient 1, conditional 1, integer 0 (integer not
  observed over committed fixtures, covered by synthetic test). Box open.

- [ ] **T11.127.9 (P0) Unified certified constraint-propagation engine.**
  Propagate newly established facts incrementally to a fixed point or exact
  obstruction across binary, integer/divisibility, interval, affine, modular,
  polynomial, quotient and conditional domains; every propagated fact carries
  a compact independently checkable derivation; eliminate determined
  variables before expensive analysis and integrate with DSFB. *Acceptance:*
  generic propagation/calculus/tests + measured reduction or exact blocker;
  pushed/mirrored.
  Progress (native worktree): `src/tools/constraint_propagation.rs` + schema/CLI
  + `tests/t11_127_part2_propagation.rs`. Exact certified fixed-point engine
  over 8 domains with independently checkable derivation rules
  (`certificate_ir::IrNodeKind` mapping, `quotient_calculus` floor-division
  certificates), DSFB classification hook on exact obstructions, fail-closed
  malformed/uncertifiable-step refusal and derivation tamper refusal.
  Synthetic hard system: 22 declared constraints -> 60 facts, 38 derived,
  4 iterations, 12 determined variables eliminated, 0 remaining affine
  constraints; 8 domain obstruction cases classified with hook agreement.
  Synthetic prototype only, not HOL wiring; box open.

- [ ] **T11.127.10 (P0) Mathematical liveness as an invariant and memory-aware
  schedule.** Distinguish foundational immutable state, established task
  state, speculative state and replay frontier; define live dependency
  frontier L_pi(t) and peak live state M_pi = max_t sum_{v in L_pi(t)} s(v);
  investigate schedules minimising peak live state while controlling
  recomputation and preserving dependency order; connect to graph pebbling and
  register allocation; demonstrate lifetime properties with repeated tests.
  *Acceptance:* liveness/scheduler prototype/report/tests or exact blockers;
  pushed/mirrored.
  Progress (native worktree): `src/tools/memory_efficiency/liveness.rs` extended
  with four state classes, frontier formula checks, repeated-run invariance
  and report builder + schema/CLI + tests
  `tests/t11_127_part2_liveness_amplification.rs`. Four-class fixture 6 nodes /
  104 bytes: class totals foundational 8, established 56, speculative 32,
  replay 8; peak live 72 bytes, formula/frontier/replay checks hold, 8
  repeated runs single digest. Schedule comparison on
  `unbalanced_branch_pair(1,8,4,16)`: declaration peak 40 -> scheduled 32
  (200,000 ppm reduction, exact scheduler; Sethi-Ullman/greedy 40). Structural
  node-byte accounting only; no HOL integration claimed. Box open.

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
  Progress (native worktree): honest plan/blocker recorded (no fabricated
  measurement): controlled admissible populations varying width, instruction
  count, relationship density, coefficient size, dependency depth and
  speculative count require large repeated controlled runs and a completed
  equivalent workload denominator; the incomplete 22.82 GiB run is not used as
  a denominator. Existing structural hooks (`memory_efficiency` bench scaling,
  `liveness`) provide the measurement substrate but population and growth-fit
  measurement are not yet performed. Box open.

- [ ] **T11.127.13 (P0) Coverage leverage and production integration.** Tie
  every new primitive to the coverage frontier; compute prospective marginal
  leverage L(c)=Delta accepted/C_engineering on admissible workloads with
  capability interactions accounted for; document additional required
  capabilities and translate improvements into strict authoritative admissions
  toward 898/898. *Acceptance:* leverage report + prospective evaluation/tests
  + admission progress or exact blocker; pushed/mirrored.
  Progress (native worktree): honest plan/blocker recorded: prospective
  leverage L(c)=Delta accepted/C_engineering toward 898/898 requires
  end-to-end strict admissions on admissible workloads and the active
  T11.135.1/protected-target boundaries; no new admission or leverage number
  is claimed here. Native primitives and schemas exist for later attribution;
  box open.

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
  Progress (native worktree): honest plan/blocker recorded: separating
  implementation-isolated from end-to-end architectural comparisons requires
  extending the existing measurement gate with identical-workload/policy vs
  architectural-comparison classes and physical/managed/representation/
  execution/certificate/assurance/provenance/reproducibility dimensions;
  current native work adds structural metrics and a regression gate only and
  does not claim the extended gate is implemented. Box open.
  Progress (native worktree): `src/tools/amplification_metrics.rs` + schema/CLI
  + tests in `tests/t11_127_part2_liveness_amplification.rs`. Deterministic
  structural metrics from committed memory-efficiency report, memory ledger
  (40 declared boundaries: 5 workloads x 8) and DSFB benchmark plus a small
  declared fixture; regression gate rejects replay regression and limit
  breach. Measured: sharing 180,374,644 ppm (2047 expanded vs 11 unique nodes;
  stored 1759 vs expanded 317,279 bytes); allocation amplification 5,462,732
  ppm (1759/322); replay amplification 1,260,914 ppm (28,160/22,333 model
  bytes), replay retention amplification 62,036,111 ppm; committed boundary
  max 48,123,870 ppm; failure retention 0 bytes; discovery work 8,600,000 ppm
  (172 evaluations / 20 useful). Explicitly structural accounting, not process
  RSS. Box open.

## T11.128 — Evidence algebra, assurance standards and timeless laws (review intake 2026-12-20)

- [ ] **T11.128.1 (P0) Formal algebra of mathematical assurance.** Formally
  specify operations on evidence beyond Γ⊢P: reuse, compose, compress without
  losing mathematical meaning, applicability after change, migrate to another
  verification foundation, recover after corruption, weaken assumptions,
  independently reconstruct; give each formal semantics and mechanically
  established soundness properties; concentrate original research here.
  *Acceptance:* formal specification/soundness proofs or exact blockers +
  prototype/tests/receipt; pushed/mirrored.
  Progress (native worktree): `src/tools/assurance_algebra.rs` + schema/CLI/tests + decision 0040; 9/9 invariant checks, exhaustive finite-model checks (16 formulas, 5120 rule checks, 256 statements), invalid-promoted=0. Blocker: executable fragment checks, not formal HOL proof. Box open.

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
  Progress (native worktree): decision 0039, DOCTRINE §8, checklist/baseline and `src/tools/doctrine_laws.rs` checker/tests; actual `--check`: laws=6 capabilities=7 entries=4 todo_items=93 grandfathered=93 new_declared=0 problems=0. Box open.

- [ ] **T11.128.3 (P0) DSSE, in-toto and SARIF as first-class projections of one
  canonical evidence model.** Implement typed adapters/schemas from canonical
  proof/assumption/defeater/dependency evidence to authenticated DSSE
  envelopes, in-toto statements and SARIF findings; preserve one authoritative
  mathematical state with multiple interoperable representations; ensure
  deterministic round-trip/lossless projection and no independent reporting
  subsystems. *Acceptance:* canonical model + adapters/schemas/tests/receipt;
  pushed/mirrored.
  Progress (native worktree): `src/tools/evidence_projection.rs` + canonical model/DSSE/in-toto/SARIF schemas + CLI/tests (`tests/t11_128_projections.rs`: 4 passed). Measured: 3 projections lossless/deterministic (`all_lossless_deterministic=true`), 21/21 malformed/tamper/unknown-field cases refused; DSSE uses real HMAC-SHA-256 over PAE with declared fixture key, unsigned/invalid signatures refused. Blocker: declared fixture HMAC only, no external PKI; not on verdict path. Box open.

- [ ] **T11.128.4 (P0) Tekmerion in-toto predicate namespace.** Define and
  validate predicate types `formal-proof/v1`, `checker-soundness/v1`,
  `assumption-closure/v1`, `defeater-status/v1`, `semantic-equivalence/v1`,
  `resource-bound/v1`, `evidence-applicability/v1`, `assurance-closure/v1`,
  `evidence-invalidation/v1` with canonical JSON schema, digest fields
  (theorem/certificate/semantics/checker/assumption/defeater/dependency/SARIF)
  and namespace control. *Acceptance:* schemas/validators/tests/receipt;
  pushed/mirrored.
  Progress (native worktree): `src/tools/in_toto_predicates.rs` + 9 predicate schemas + report schema + CLI/tests (`tests/t11_128_predicates.rs`: 3 passed). Measured: 9/9 predicate documents valid under their schemas, 14/14 namespace/field/digest refusal cases refused; fixed namespace `https://tekmerion.dev/predicates/`, namespace control fail-closed. Box open.

- [ ] **T11.128.5 (P0) Formalised assurance acceptance gate.** Require all
  applicable conditions: cryptographic authenticity/authorised signer; exact
  artifact digest integrity; independent proof replay; semantic correspondence
  to the actual artifact; assumption closure; defeater closure; dependency
  applicability; policy compliance; freshness/non-revocation. Formally verify
  that no transition lets untrusted, incomplete, conditional or expired
  evidence become an unconditional assurance verdict; adversarial tests.
  *Acceptance:* formal policy/soundness proof or exact blocker + gate/tests/
  receipt; pushed/mirrored.
  Progress (native worktree): `src/tools/assurance_gate.rs` + schema/CLI/tests; 9 conditions, 19 adversarial cases refused, 512 states/9216 transitions/0 violations, real HMAC-SHA-256 test-fixture verification. Blocker: external PKI absent; prototype, not mechanised parser proof. Box open.

- [ ] **T11.128.6 (P0) Extended assurance stack with distinct failure modes.**
  P0: SLSA build provenance, Sigstore/private PKI identity/trust, reproducible
  builds, Merkle evidence DAG, independent proof replay. P1: SACM, SPDX/
  CycloneDX inventories, transparency logs, TUF, RFC3161 timestamps. Enforce
  each as a policy-participating mechanism, not a standards collection.
  *Acceptance:* architecture/adapters/policy/tests or exact blocker;
  pushed/mirrored.
  Progress (native worktree): `src/tools/assurance_stack.rs` + schema/CLI/tests (`tests/t11_128_assurance_stack.rs`: 3 passed). Measured: 10 policy-participating mechanisms (5 P0/5 P1), 54 distinct failure codes, valid stack accepted, 49/49 adversarial cases refused as expected, live-external mode refused with 5 exact blockers (`ExternalSlsaBuilderUnavailable`, `ExternalSigstoreUnavailable`, `ExternalTransparencyLogUnavailable`, `ExternalTufRepositoryUnavailable`, `ExternalRfc3161TsaUnavailable`). Local Merkle inclusion/root, native replay, digest and HMAC fixture checks real; external services absent. Box open.

- [ ] **T11.128.7 (P0) Continuous cryptographic mathematical assurance.** On
  dependency change, issue authenticated invalidation records, identify
  affected downstream claims, preserve independently unaffected proofs, and
  issue replacement attestations after successful reverification; demonstrate
  with a dependency-change simulation and policy gate. Target: Proven,
  Authenticated, Traceable, Reproducible, Independently verifiable,
  Continuously applicable. *Acceptance:* prototype/simulation/policy/tests/
  receipt; pushed/mirrored.
  Progress (native worktree): `src/tools/assurance_continuity.rs` + schema/CLI/tests; certificate_ir closure: 6 claims, 3+2 affected, 3+4 unaffected preserved, 2 chained invalidations, 5 replacement attestations, 9 tamper refusals. Blocker: prototype/test-fixture HMAC, no external PKI. Box open.

- [ ] **T11.128.8 (P0) Executable checker refinement boundary extended.**
  Extend executable correspondence to `RustAccept(b) => exists c, Decode(b)=c
  and Valid(c)` covering malformed input, integer promotion, dependency
  validation, resource exhaustion and verdict serialization; prioritise
  verified procedures outside the existing trusted kernel; no unverified
  native computation replacing kernel acceptance and no TCB expansion.
  *Acceptance:* refinement statement/proof or exact blocker + tests/receipt;
  pushed/mirrored.
  Progress (native worktree): `src/tools/checker_refinement.rs` + report/verdict schemas + CLI/tests (`tests/t11_128_refinement.rs`: 4 passed). Measured: 29 obligations (4 accept paths validated by authoritative `native::check`, 25 reject paths never accepted), verdict serialization 11/11 checks passed, deterministic verdicts; accepts map to decoded `Certificate` validated by `native::check`, no TCB expansion. Blocker: formal Lean/HOL refinement proof of Rust parser/checker not produced (`verification/tnps/README.md` G2/G3 open; `verification/tnps/Ale04.lean` model has no checked correspondence to Rust). Box open.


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
  *Progress (stages A/B):* native `tekmerion explain --branch-dump <path>`
  classifies the 12 residual branch-53 `bitval` atoms, carry components,
  select-flag rows and exact carry-column left-nullspace combinations
  (`research/receipts/t11_134_14-branch53-obstruction-explainer.md`). Exact
  iterative row elimination reduces branch-53 residual binary bad bitvals
  `12 -> 6 -> 0` (criterion met; branch still has one non-binary bad atom).
  Generic bounded binary-row elimination with kernel certificate replay was
  wired into the existing over-limit refusal path (no new axiom, no target/
  modulus/literal/atom-name special case, `fwd_split_limit = 4` and
  fail-closed refusal unchanged); add/sub chain fixtures lengths 2-9 with and
  without select pass (`BRIDGE_FWD_CERT_OK checks=270 failures=0`). The
  development `tomont_p384` run now passes branch 53 and reaches 59 branch
  entries / 58 completions with zero exceptions before the documented 2800 s
  inner timeout; no kernel verdict yet. Private witness `dev_real_p384` remains
  kernel-checked. Remaining: `FWD_WC_TEL_2`/`FWD_WC_TEL_3` removal is blocked by
  the pending Python structural test `tests/test_bridge_fwd_cert.py` (T11.131.8;
  no `.py` edits permitted here), and a longer bounded run or further
  generalisation is needed for a `tomont_p384` verdict. Receipt:
  `research/receipts/t11_134_14-branch53-bridge-experiment.md`.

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
  *Progress:* offline joint-binary elimination (`--mode joint`) over all 18
  binary columns plus exact 2^32 quotient/remainder and low-half mask rows
  reaches 0 bad binary atoms and a divisible constant in every active
  select-flag split case on branch 53, branch 19 and run7 (full modular closure
  remains open: synthetic quotient/remainder atoms remain). Atom 63 was
  handled in the old live run by the non-bitval 0..1 fallback split; the new
  bridge derives its low-half row generically. General elimination now runs
  before split planning at root and every split point; `FWD_WC_TEL_2/3` were
  removed; selftest `checks=276 failures=0`. Rooted elimination dropped the
  development `tomont_p384` run from 59 branches to 33 branches / 32
  completions / 40 split nodes and ended in `FWD_SPLIT_LIMIT: refusing to
  split 5 residual binary atoms (limit 4)` at 2458.5 s (no verdict yet; peak
  4.26 GB). A cap/basis-filter WIP fix is committed at `5611422e` (decision
  0033, row cap `fwd_elim_max_added` 32 -> 64 with filtered basis admission);
  the branch-33 development run recorded in
  `research/receipts/t11_135_1-measurements/branch33_fix_run1_exception.txt`
  ended with `FWD_UNCERTIFIABLE_ATOM: 1 of 1 residual quotient atoms not
  decidable to 0/1; atoms: &(val sum_s160)` range `4294967295..4294967296`
  (`branch33_fix_dev_run.out`: outer_branches=33 branch_completions=32
  split_nodes=41 max_binary_atoms_per_branch=34 run_rc=5 verdict_checked=False;
  selftest `checks=285 failures=0` in `branch33_fix_selftest.out`). The full
  `t11_135_1-branch33-fix` receipt remains to be completed and orchestrator
  re-verification is pending. Receipt:
  `research/receipts/t11_135_1-root-elimination.md`.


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
