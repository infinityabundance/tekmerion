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

- [ ] **T11.121.7 (P1) Expand the concrete semantic model beyond 6/48 sampled
  rows.** Extend the instruction/concrete model to support more ARM/x86
  mnemonics and memory forms so mutation testing and DSFB candidate
  falsification gain leverage; keep unsupported rows explicit and honest.
  *Acceptance:* supported-set expansion, score table/tests/receipt;
  pushed/mirrored.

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

---

## T11.125 — Certified quotient calculus, shared certificate IR and TODO architecture (review intake 2026-12-19)


Bounded certificate execution is now the main direction: establish mathematical
primitives once, instantiate them across arithmetic families, and give
snapshots/canonicalisation/generalisation/DSFB/memory-aware execution a common
certificate representation. This revision is a roadmap update; the next
substantive milestone must be a completed authoritative proof with a fraction
of the previous memory and evidence that the improvement transfers.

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

- [ ] **T11.127.5 (P0) System-generated corpus independent of human routines.**
  Generate programs from the instruction grammar (random adds/subs with
  carries, selects, masks, shifts, compositions), derive each spec from the
  exact arithmetic oracle rather than human judgement, keep generated and
  private corpora separate, and raise difficulty as capability improves.
  *Acceptance:* generator/corpus/provenance ledger/tests + measurements;
  pushed/mirrored.

- [ ] **T11.127.6 (P0) Measurable-progress proof search.** Treat construction
  as search over primitives (simulate, linearise, eliminate, round, split,
  apply library lemma, induct), guided by free binary atoms, rank deficiency,
  obstruction witnesses, residual degree and memory. Turn obstructions into
  subgoals rather than dead ends; measure discovered fraction (steps from
  discovered strategies/lemmas vs declared primitives), library growth/reuse,
  and transfer to sealed closures on unseen families. *Acceptance:* search
  prototype/metrics/tests + measured results or exact blocker; pushed/mirrored.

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

- [ ] **T11.127.8 (P0) Domain-aware DSFB obstruction classification.** Classify
  residual obstructions by the mathematical information needed to eliminate
  them: linear underdetermination, range ambiguity, binary ambiguity, integer
  ambiguity, modular ambiguity, quotient ambiguity, nonlinear ambiguity,
  iterative ambiguity, conditional ambiguity; map each class to candidate
  resolution and let residuals guide both search and calculus choice. Integrate
  with DSFB/defeater ledgers and separate rational obstructions from true
  domain obstructions. *Acceptance:* classifier/ledger integration/tests +
  measured discovery or exact blocker; pushed/mirrored.

- [ ] **T11.127.9 (P0) Unified certified constraint-propagation engine.**
  Propagate newly established facts incrementally to a fixed point or exact
  obstruction across binary, integer/divisibility, interval, affine, modular,
  polynomial, quotient and conditional domains; every propagated fact carries
  a compact independently checkable derivation; eliminate determined
  variables before expensive analysis and integrate with DSFB. *Acceptance:*
  generic propagation/calculus/tests + measured reduction or exact blocker;
  pushed/mirrored.

- [ ] **T11.127.10 (P0) Mathematical liveness as an invariant and memory-aware
  schedule.** Distinguish foundational immutable state, established task
  state, speculative state and replay frontier; define live dependency
  frontier L_pi(t) and peak live state M_pi = max_t sum_{v in L_pi(t)} s(v);
  investigate schedules minimising peak live state while controlling
  recomputation and preserving dependency order; connect to graph pebbling and
  register allocation; demonstrate lifetime properties with repeated tests.
  *Acceptance:* liveness/scheduler prototype/report/tests or exact blockers;
  pushed/mirrored.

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

- [ ] **T11.127.13 (P0) Coverage leverage and production integration.** Tie
  every new primitive to the coverage frontier; compute prospective marginal
  leverage L(c)=Delta accepted/C_engineering on admissible workloads with
  capability interactions accounted for; document additional required
  capabilities and translate improvements into strict authoritative admissions
  toward 898/898. *Acceptance:* leverage report + prospective evaluation/tests
  + admission progress or exact blocker; pushed/mirrored.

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

## T11.128 — Evidence algebra, assurance standards and timeless laws (review intake 2026-12-20)

- [ ] **T11.128.1 (P0) Formal algebra of mathematical assurance.** Formally
  specify operations on evidence beyond Γ⊢P: reuse, compose, compress without
  losing mathematical meaning, applicability after change, migrate to another
  verification foundation, recover after corruption, weaken assumptions,
  independently reconstruct; give each formal semantics and mechanically
  established soundness properties; concentrate original research here.
  *Acceptance:* formal specification/soundness proofs or exact blockers +
  prototype/tests/receipt; pushed/mirrored.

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

- [ ] **T11.128.3 (P0) DSSE, in-toto and SARIF as first-class projections of one
  canonical evidence model.** Implement typed adapters/schemas from canonical
  proof/assumption/defeater/dependency evidence to authenticated DSSE
  envelopes, in-toto statements and SARIF findings; preserve one authoritative
  mathematical state with multiple interoperable representations; ensure
  deterministic round-trip/lossless projection and no independent reporting
  subsystems. *Acceptance:* canonical model + adapters/schemas/tests/receipt;
  pushed/mirrored.

- [ ] **T11.128.4 (P0) Tekmerion in-toto predicate namespace.** Define and
  validate predicate types `formal-proof/v1`, `checker-soundness/v1`,
  `assumption-closure/v1`, `defeater-status/v1`, `semantic-equivalence/v1`,
  `resource-bound/v1`, `evidence-applicability/v1`, `assurance-closure/v1`,
  `evidence-invalidation/v1` with canonical JSON schema, digest fields
  (theorem/certificate/semantics/checker/assumption/defeater/dependency/SARIF)
  and namespace control. *Acceptance:* schemas/validators/tests/receipt;
  pushed/mirrored.

- [ ] **T11.128.5 (P0) Formalised assurance acceptance gate.** Require all
  applicable conditions: cryptographic authenticity/authorised signer; exact
  artifact digest integrity; independent proof replay; semantic correspondence
  to the actual artifact; assumption closure; defeater closure; dependency
  applicability; policy compliance; freshness/non-revocation. Formally verify
  that no transition lets untrusted, incomplete, conditional or expired
  evidence become an unconditional assurance verdict; adversarial tests.
  *Acceptance:* formal policy/soundness proof or exact blocker + gate/tests/
  receipt; pushed/mirrored.

- [ ] **T11.128.6 (P0) Extended assurance stack with distinct failure modes.**
  P0: SLSA build provenance, Sigstore/private PKI identity/trust, reproducible
  builds, Merkle evidence DAG, independent proof replay. P1: SACM, SPDX/
  CycloneDX inventories, transparency logs, TUF, RFC3161 timestamps. Enforce
  each as a policy-participating mechanism, not a standards collection.
  *Acceptance:* architecture/adapters/policy/tests or exact blocker;
  pushed/mirrored.

- [ ] **T11.128.7 (P0) Continuous cryptographic mathematical assurance.** On
  dependency change, issue authenticated invalidation records, identify
  affected downstream claims, preserve independently unaffected proofs, and
  issue replacement attestations after successful reverification; demonstrate
  with a dependency-change simulation and policy gate. Target: Proven,
  Authenticated, Traceable, Reproducible, Independently verifiable,
  Continuously applicable. *Acceptance:* prototype/simulation/policy/tests/
  receipt; pushed/mirrored.

- [ ] **T11.128.8 (P0) Executable checker refinement boundary extended.**
  Extend executable correspondence to `RustAccept(b) => exists c, Decode(b)=c
  and Valid(c)` covering malformed input, integer promotion, dependency
  validation, resource exhaustion and verdict serialization; prioritise
  verified procedures outside the existing trusted kernel; no unverified
  native computation replacing kernel acceptance and no TCB expansion.
  *Acceptance:* refinement statement/proof or exact blocker + tests/receipt;
  pushed/mirrored.

## T11.129 — AI consumer capabilities and service-contract extensions (review intake 2026-12-20)

These extend existing T11.115/T11.116 service-roadmap items and the
six-operation contract (`reason`/`check`/`discover`/`generalize`/`retrieve`/
`inspect`); avoid duplicate milestones.

- [ ] **T11.129.1 (P0) Proof-carrying answers.** Verify individual mathematical
  claims in an answer, attach compact resolvable evidence references, emit an
  assurance manifest distinguishing established/conditional/empirical/
  unresolved, bind answer spans to formal propositions, and detect when edits
  invalidate bindings. *Acceptance:* API/schema/prototype/tests + measured
  verification or exact blocker; pushed/mirrored.

- [ ] **T11.129.2 (P0) Certified counterfactual reasoning.** Answer what
  changes if an assumption is removed, a parameter changes, a relationship is
  false, or under what conditions the opposite holds; represent alternative
  worlds and reuse unchanged verified relationships through snapshots and
  transactions rather than re-exploring each world. *Acceptance:* prototype/
  semantics/tests + measured reuse or exact blocker; pushed/mirrored.

- [ ] **T11.129.3 (P0) Verifiable reasoning checkpoints.** Accept incomplete
  derivations with explicit holes, report which steps are sound and which
  depend on unresolved steps, emit minimal repair obligations Γ⊢P2⇒P3, use
  DSFB to propose bridging relationships, and support dependency-aware batch
  checking where independent downstream branches remain usable. *Acceptance:*
  prototype/schema/tests + measured step reuse or exact blocker; pushed/
  mirrored.

- [ ] **T11.129.4 (P0) Mathematical context compression for external AI.**
  Produce compact checkpoints lossless with respect to declared mathematical
  state (verified theorem refs, dependency frontier, open obligations,
  assumptions) that an external model can retrieve to resume without
  reconstructing established mathematics; support cross-conversation/model/
  agent use subject to permissions and knowledge policy; measure tokens saved,
  retrieval accuracy (<100 ms target), mathematical fidelity and avoided
  recomputation. *Acceptance:* format/API/prototype/tests + measured metrics or
  exact blocker; pushed/mirrored.

- [ ] **T11.129.5 (P0) Strongest certified answer available.** When Γ⊢P cannot
  be established, search for useful nearby results: Γ∧A'⊢P (strongest minimal
  additional assumptions) and Γ⊢P' (useful weaker conclusions), rank by
  strength/assumptions/relevance, and never claim global optimality unless
  proved. *Acceptance:* contract/prototype/tests + measured negotiation or
  exact blocker; pushed/mirrored.

- [ ] **T11.129.6 (P0) Semantic ambiguity resolution.** Given underspecified
  natural-language mathematics/software requirements, produce candidate formal
  interpretations, find concrete discriminating inputs (e.g. -7 divided by 3:
  truncation -2 vs floor -3), and ask the smallest necessary question instead
  of silently selecting semantics. *Acceptance:* prototype/schema/tests +
  worked examples or exact blocker; pushed/mirrored.

- [ ] **T11.129.7 (P1) Mathematical value-of-information query planning.** Rank
  unresolved obligations by expected unlock value/cost across the reasoning
  graph (heuristic V(q)=sum_i w_i Pr(q unlocks O_i)/ExpectedCost(q)); plan
  cross-task user-facing queries and keep predicted unlocks explicitly separate
  from certified dependency implications. *Acceptance:* planner/prototype/
  tests + measured ranking or exact blocker; pushed/mirrored.

- [ ] **T11.129.8 (P1) Multi-agent mathematical reconciliation.** Given
  independently generated derivations from multiple agents, establish logical
  equivalence, genuine contradiction, assumption differences, combinability,
  and unresolved obligations distinguishing conclusions through formal
  reconciliation rather than linguistic consensus. *Acceptance:* prototype/
  protocol/tests + worked reconciliation or exact blocker; pushed/mirrored.

- [ ] **T11.129.9 (P0) Six-operation contract integration and latency targets.**
  Map the extensions onto reason/check/discover/generalize/retrieve/inspect
  and measure actual against aspirational targets: retrieve known fact <50 ms,
  cached evidence applicability <50 ms, simple exact arithmetic verification
  <100 ms, small derivation <500 ms, common counterexample <1 s, context
  checkpoint retrieval <100 ms, default compact response <500 tokens, zero
  invalid proof acceptance. *Acceptance:* contract/benchmark/report/tests or
  exact blockers; pushed/mirrored.

## T11.130 — CLI experience and execution observability (review intake 2026-12-20)

**Implementation language: Rust only.** The Python reference prototype is not
to be extended for this programme. Build native Rust modules/binaries (using
existing Rust authority binaries and repo evidence data); no new Python and no
runtime dependency on Python. Port any Python API logic needed for the CLI
into Rust as part of the porting programme T11.131.

- [ ] **T11.130.1 (P0) Live execution interface bound to real engine events.**
  Display only authoritative engine events (no artificial progress bars or
  fabricated percentages): phases (load semantics, resolve dependencies,
  construct certificate, discharge obligations, independent verification,
  commit evidence), outer branches discharged, elapsed, ETA/uncertainty, live
  heap, peak RSS and current mathematical activity. *Acceptance:* event model/
  renderer/tests + demonstration or exact blocker; pushed/mirrored.

- [ ] **T11.130.2 (P0) Versioned typed execution event protocol.** Implement
  schema-versioned events (event, run_id, sequence, phase, obligation_id,
  elapsed_ms, progress completed/total/unit, eta lower/upper/confidence,
  resources live_heap_bytes), NDJSON/JSON streaming, stable exit codes,
  structured error classifications, correlation IDs, recovery instructions,
  schema discovery, and strict stdout-result/stderr-diagnostics separation.
  *Acceptance:* protocol/schemas/emitter/tests + replay validation;
  pushed/mirrored.

- [ ] **T11.130.3 (P0) Intelligent runtime estimation subsystem.** Estimate
  remaining duration with explicit uncertainty using historical durations,
  problem structure, dependency graph critical path, construction throughput,
  cache availability, resource contention, search-space evolution and prior
  obstruction patterns; persist local execution profiles; support statuses
  learning/low/moderate/high confidence/indeterminate/unavailable and improve
  calibration on subsequent runs. *Acceptance:* estimator/profiles/tests +
  measured calibration or exact blocker; pushed/mirrored.

- [ ] **T11.130.4 (P0) CLI visual language, accessibility and quality of life.**
  Understated braille spinner, completion transitions, live sparklines,
  collapsible execution trees, obstruction indicators, concurrent worker
  indicators; terminal-width adaptation, shell autocomplete, contextual help/
  examples, TTY detection, clean CI output, NO_COLOR, ASCII fallback, reduced-
  motion mode, configurable verbosity, typo correction/suggestions, project-
  local config, named profiles, environment doctor, historical stats,
  interactive proof-dependency exploration, searchable diagnostics, HTML report
  export, optional notifications/themes; avoid startup animations, ASCII
  banners, mandatory dashboards, network telemetry and overhead visual effects.
  *Acceptance:* CLI/renderer/options/tests + terminal/CI transcript;
  pushed/mirrored.

- [ ] **T11.130.5 (P0) Authoritative mathematical observability telemetry.**
  Expose only engine-authoritative metrics: obligations discharged, active
  construction branches, impossible branches eliminated, reusable lemmas
  discovered, cache hit rate, speculative transactions rolled back, state
  reclaimed, unresolved obstructions and independent checker verdict; bounded/adaptive
  event queue with no abandoned-state retention. *Acceptance:* telemetry/
  bounded-memory tests + measured overhead or exact blocker; pushed/mirrored.

- [ ] **T11.130.6 (P0) Execution control and resilience.** Graceful Ctrl+C at a
  consistent boundary, checkpoint/resume, pause/inspect safe points, explicit
  memory/CPU/time budgets, stall detection, automatic diagnostics, detached
  execution, reattachment, deterministic replay of recorded events, dry-run
  verification plan/dependencies, cache explanation (reuse/invalidation),
  run comparison and optional completion notification. *Acceptance:* control/
  journal/resume/replay prototype/tests + failure-injection tests or exact
  blocker; pushed/mirrored.

- [ ] **T11.130.7 (P0) Completion reports with explicit verdict semantics.**
  Concise reports for verified, disproved, unsupported, inconclusive,
  interrupted, resource-exhausted and internal-error outcomes; failure to
  construct a proof is never presented as a mathematical disproof; verified
  report includes obligations, independent checker verdict, unresolved
  assumptions/defeaters, certificate integrity, evidence persistence, duration,
  peak memory, cache reuse and receipt hash. *Acceptance:* report renderer/
  schemas/tests + real/recorded run transcript; pushed/mirrored.

- [ ] **T11.130.8 (P0) Interactive coverage dashboard and analytics.** Provide
  coverage progress (baseline 279/898) with filtering by arithmetic family,
  architecture, obstruction class, proof method and certificate status;
  identify the capability unlocking the most unsupported rows; support
  `coverage --watch`, proof-dependency exploration, searchable diagnostics and
  optional HTML export. *Acceptance:* dashboard/CLI/tests + measured lookup or
  exact blocker; pushed/mirrored.

- [ ] **T11.130.9 (P0) First-class CLI and agent command surface.** Implement
  commands/flags `verify <target>` with `--format ndjson|json`, `--verbose`,
  `--quiet`, `--memory-limit`, `--timeout`; `runs list|inspect|resume`;
  `explain <obstruction-id>`; `capabilities --format json`; `coverage
  --watch`; `doctor`; shell completion; one event source feeding both human and
  machine output, correlation IDs and actionable recovery. *Acceptance:* CLI/
  schema/command tests + example transcripts; pushed/mirrored.

- [ ] **T11.130.10 (P0) Renderer-independent observability architecture.**
  One authoritative execution event source with multiple presentation layers;
  core verification must never depend on the terminal renderer, a rendering
  failure must not invalidate mathematics, and animations must not alter
  verdicts. Evaluate Rust libraries under dependency policy (`indicatif`,
  `console`, optional `ratatui`, `crossterm`, `tracing`, `serde`/`serde_json`,
  `clap`, `miette`, `unicode-width`), defaulting to a polished non-TUI CLI with
  optional interactive dashboard. *Acceptance:* architecture/interface/tests +
  measured isolation or exact blocker; pushed/mirrored.

- [ ] **T11.130.11 (P0) Non-negotiable observability acceptance criteria.**
  Verify: instrumented vs uninstrumented produces equivalent mathematical
  verdicts; bounded telemetry memory/no abandoned-state retention; <1%
  overhead on representative long workloads verified by benchmark; adaptive
  refresh 8–12 Hz; authoritative progress distinguishes completed, discovered,
  estimated and indeterminate work; deterministic replay reconstructs reported
  state; stdout/stderr separation; reliable terminal restoration after
  interrupt/panic/exit; explicit verdict classes; no TCB expansion by
  telemetry/presentation. *Acceptance:* test harness/benchmarks/pty/replay/
  semantic-equivalence report or exact blockers; pushed/mirrored.

- [ ] **T11.130.12 (P1) Observability implementation phases I–VI.** Execute and
  track: I typed events/lifecycle/resource telemetry/structured output/exit
  codes; II polished CLI/animations/progress/diagnostics/reports; III runtime
  estimation/profiles/critical-path/stall detection; IV safe interruption/
  checkpoint/resume/journal/inspection; V interactive dashboard/dependency/
  coverage/regression; VI hardening benchmarks/pseudo-terminal tests/replay/
  cross-platform/semantic equivalence. *Acceptance:* phase-by-phase progress/
  tests/measurements/receipt; pushed/mirrored.

## T11.131 — Rust port of all Python tooling (review intake 2026-12-20)

The user directive is explicit: Python was prototyping only and everything in
Python must be ported to Rust. No new Python is permitted; T11.130 must be
implemented in Rust. Port in dependency order, preserve behaviour/exit codes/
schemas, add Rust tests, and remove Python only after its callers are ported.

- [ ] **T11.131.0 (P0) Complete Python inventory and porting ledger.** Enumerate
  every Python file in the repository (tools/, dev/, tests/, root scripts),
  classify by subsystem, callers, tests, CLI/API contracts and target Rust
  module/binary; generate a compact machine-readable inventory and progress
  tracker that fails if an unclassified Python file exists. Record migration
  order and no-new-Python rule. *Acceptance:* inventory/ledger/check + tests +
  receipt; pushed/mirrored.

- [ ] **T11.131.1 (P0) Rust shared tooling foundation.** Extend the Rust tooling
  layer (JSON number/object helpers, canonical/sorted JSON, CSV, SHA-256,
  argv/CLI parsing, error/exit-code model, subprocess helper, path-confine/
  refusal rules, deterministic time/state) enough to replace Python stdlib
  patterns used by the reference API/CLI without external crates (or only
  already-vendored/cached crates subject to dependency policy). *Acceptance:*
  shared modules/tests + offline build; pushed/mirrored.

- [ ] **T11.131.2 (P0) Port the reference API and CLI surface to Rust.** Port
  `tools/tekmerion_api.py` operations/schemas/exit codes/canonical envelope and
  its developer dependencies (`tools/claim_assessment.py`,
  `tools/evidence_dimensions.py`, `dev/failure_store/store.py`,
  `tools/supersession.py`, coverage lookup, failure/obstruction analysis) to a
  Rust binary/library with behavioral parity tests against recorded Python
  outputs (generated before removal), including stable errors and path
  confinement. No Python at runtime. *Acceptance:* parity tests + binary/CLI +
  receipt; pushed/mirrored.

- [ ] **T11.131.3 (P0) Port measurement, memory ledger and gate tooling.** Port
  `memory_ledger.py`, `tomont_memory_diagnosis.py`, `rss_sampler.py` (where
  used), `mem_policy.py`, `lifecycle_perf_receipt.py`,
  `performance_ambitions_report.py`, `marginal_cost.py`, `research_dashboard.py`,
  `doctrine_progress.py`, `coverage_frontier*.py`, `ots_status.py` and their
  check/report modes to Rust with parity and check tests; remove Python after
  callers migrate. *Acceptance:* ported binaries + parity/check tests + receipt;
  pushed/mirrored.

- [ ] **T11.131.4 (P0) Port evidence store, transaction and benchmark tooling.**
  Port `evidence_store.py`, `mathematical_transaction.py`,
  `failed_construction_benchmark.py` and related evidence/benchmark utilities to
  Rust; preserve lossless compressed content-addressed round-trip (using
  available codecs or reviewed dependency/system codec), integrity/corruption
  tests, bounded state and scaling measurements. *Acceptance:* Rust
  implementation/parity/codec tests + measurements/receipt; pushed/mirrored.

- [ ] **T11.131.5 (P0) Port TODO/commit/receipt and governance tooling.** Port
  `todo_split.py`, `todo_index.py`, `todo_lint.py`, `receipt_lint.py`,
  `commit_subject_check.py`, `commit_attribution.py`, `hf_mirror_map.py`,
  `hf_direct_sync.py` and remaining repository governance scripts to Rust;
  preserve CI/git-hook usage and update hooks/docs. *Acceptance:* ported
  binaries + tests + hooks/receipt; pushed/mirrored.

- [ ] **T11.131.6 (P0) Port corpus, mutation, red-team and sealed-evaluation
  tooling.** Port `dev_corpus_*.py`, `template_provenance.py`, `redteam_*.py`,
  `mutation_*.py`, `sampled_mutation.py`, `sealed_*.py`, `reserve_populations.py`,
  `reserve_scope.py`, `reserve_v4_metadata.py`, `attempt_*.py`,
  `answer_*.py`, `clean_provenance_status.py`, `self_containment_*.py`,
  `frozen_artifact.py`, `emission_census.py`, `variant_*_manifest.py`,
  `classify_sealed_targets.py`, `select_sealed_targets.py`,
  `extract_sealed_queries.py`, `make_sealed_manifest.py`,
  `freeze_sealed_engine.py` and related assurance scripts to Rust; keep sealed
  evidence untouched and parity tests. *Acceptance:* ported modules/tests/
  receipts; pushed/mirrored.

- [ ] **T11.131.7 (P1) Port remaining arithmetic/proof/experiment Python
  scripts and dev prototypes.** Port `modular_arith.py`, `product_lattice*.py`,
  `instruction_sim_cache.py`, `lemma_cache.py`, `engine_prediction.py`,
  `concrete_counterexample.py`, `linear_bound_cert.py`, `math_state_snapshot.py`,
  `tiered_exact_arith_bench.py`, `sparse_linear_bench.py`,
  `incremental_dsfb_bench.py`, `bounded_parallel_bench.py`,
  `mont_calculus_metrics.py`, `scalar_calculus_metrics.py`, `carry_mask_replay.py`,
  `n25519_reduce_replay.py`, `proof_dag_build.py`, `conservation_digests.py`,
  `go_addmulvvw_*.py`, `acceleration_policy.py`, `attempt_budget.py`,
  `session_budget.py`, `rate_*.py`, `failure_memory.py`, `hand_choices.py`,
  `current_evidence.py`, `pending_repair_ledger.py`, `sealed_report.py`, and
  remaining Python tools under `dev/` (`assurance_lifecycle`,
  `todo_tracker`, `research_scheduler`, `invariant_placement`,
  `dsfb_discovery`, `e2e_demo`, `failure_store`, demos). *Acceptance:* ported
  modules/tests/parity + receipt; pushed/mirrored.

- [ ] **T11.131.8 (P0) Port Python tests and remove Python runtime/tooling.**
  Port Python test suites (`tests/*.py`, `dev/test_*.py` etc.) to Rust tests or
  retired where superseded by Rust parity tests; convert shell hooks/scripts
  that invoke Python to Rust binaries; then delete Python modules only after a
  dependency scan proves no live callers; add a lint/CI gate refusing new
  `.py` files and Python invocations in production scripts. *Acceptance:* zero
  production Python runtime dependencies + passing Rust tests + deletion
  ledger/receipt; pushed/mirrored.

- [ ] **T11.131.9 (P0) Port verification and regression gates.** For each
  ported subsystem compare Rust vs Python outputs byte-for-byte on fixtures
  (generated while Python still exists), preserve deterministic ordering,
  refusal classes and exit codes; benchmark parity; run full Rust test suite
  with `tools/cap.sh` and offline cargo settings. *Acceptance:* parity matrix/
  benchmarks/tests/receipt; pushed/mirrored.

---
